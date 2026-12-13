"""Confere o diagnóstico do kernel contra registradores e memória lidos pelo QEMU."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import tempfile
import time


KERNEL = range(0xffffffff80001000, 0xffffffff81000000)
STACK = range(0xffffffff82000000, 0xffffffff82010000)
# vetor, código de erro, topo da pilha de exceção
FAULTS = {
    "page": (14, 2, 0xffffffff82022000),
    "opcode": (6, 0, 0xffffffff82022000),
    "double": (8, 0, 0xffffffff82019000),
}


def check_cpu(monitor):
    for _ in range(50):
        regs = monitor("info registers")
        if "HLT=1" in regs:
            break
        time.sleep(0.01)
    else:
        raise RuntimeError("CPU não parou depois do diagnóstico")

    for table, limit in (("GDT", 39), ("IDT", 4095), ("TR", 103)):
        pattern = rf"\b{table}\s*=\s*" + (r"0018\s+" if table == "TR" else "")
        pair = re.search(pattern + r"([0-9a-f]+)\s+([0-9a-f]+)", regs)
        if not pair or int(pair[1], 16) not in KERNEL or int(pair[2], 16) != limit:
            raise RuntimeError(f"Base, seletor ou limite de {table} inválido")
    values = {name: int(value, 16) for name, value in re.findall(
        r"\b(CR3|CR2|CR0|EFER|RIP|RSP|CS|RFL)\s*=\s*([a-fA-F0-9]+)", regs)}
    if not (values["CS"] == 8 and values["RIP"] in KERNEL
            and values["CR0"] & (1 << 16) and values["EFER"] & (1 << 11)
            and not values["RFL"] & (1 << 9)):
        raise RuntimeError(f"Estado inesperado após o salto: {values}")
    state = monitor(f"xp /1gx 0x{values['CR3']:x}")
    if not re.fullmatch(r"[a-fA-F0-9]+:\s+0x0+", state.strip()):
        raise RuntimeError("Identidade baixa ainda mapeada")
    print(f'CR3={values["CR3"]:x} RIP={values["RIP"]:x} RSP={values["RSP"]:x} NX WP GDT TSS IDT')
    return values


def check_fault(kind, trace, cpu, monitor):
    match = re.fullmatch(
        r"MELKOR FAULT vector=(\d+) error=([0-9a-f]+) rip=([0-9a-f]+) "
        r"cs=8 flags=([0-9a-f]+) rsp=([0-9a-f]+) ss=10 cr2=([0-9a-f]+) frame=([0-9a-f]+)\n", trace)
    if not match:
        raise RuntimeError(f"Diagnóstico de exceção ausente para {kind}")
    vector, expected_error, top = FAULTS[kind]
    error, rip, flags, rsp, cr2, frame = (int(item, 16) for item in match.groups()[1:])
    if (int(match[1]), error) != (vector, expected_error):
        raise RuntimeError("Vetor ou código de erro incorreto")
    if frame != top - 56 or not top - 0x8000 <= cpu["RSP"] < frame:
        raise RuntimeError("Quadro ou tratador fora da pilha IST esperada")
    if not flags & 2 or flags & (1 << 9):
        raise RuntimeError("RFLAGS incompatível com o boot sem IRQs")
    if rip not in KERNEL or rsp not in STACK:
        raise RuntimeError("RIP ou RSP salvos fora do kernel")
    if kind == "page" and not cr2 == cpu["CR2"] == STACK.start - 1:
        raise RuntimeError("CR2 não aponta para a guarda da pilha")
    raw = monitor(f"x /7gx 0x{frame:x}")
    words = [int(word, 16) for word in re.findall(r"0x[0-9a-fA-F]+", raw)]
    if words != [vector, error, rip, 8, flags, rsp, 16]:
        raise RuntimeError(f"Diagnóstico diverge do quadro salvo: {raw}")


def check_boot(trace, ram, cpu):
    match = re.fullmatch(
        r"MELKOR KERNEL mib=(\d+) regions=[1-9]\d* free=(\d+) "
        r"root=([0-9a-f]+) frame=([0-9a-f]+) probe=4096\n", trace)
    if not match or not ram * 0.75 <= int(match[1]) <= ram or not 0 < int(match[2]) <= int(match[1]):
        raise RuntimeError("Mapa ou diagnóstico do kernel inesperado")
    root, frame = (int(n, 16) for n in match.group(3, 4))
    if root == frame or any(n < 0x100000 or n % 4096 for n in (root, frame)):
        raise RuntimeError("Endereços físicos inválidos")
    if cpu["CR3"] != root or cpu["RSP"] not in STACK:
        raise RuntimeError("Raiz ou pilha do kernel incorreta")


def smoke(cmd, ram, output, fault):
    with subprocess.Popen(
        cmd + ["-display", "none", "-qmp", "stdio", "-debugcon", "file:trace"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
    ) as vm:
        def qmp(command, **args):
            print(json.dumps({"execute": command, "arguments": args}), file=vm.stdin, flush=True)
            for line in vm.stdout:
                response = json.loads(line)
                if "error" in response:
                    raise RuntimeError(response)
                if "return" in response:
                    return response["return"]
            raise RuntimeError("QEMU encerrou antes da resposta")

        def timeout(*_):
            raise TimeoutError("Tempo total do teste QEMU excedeu 50 s")

        signal.signal(signal.SIGALRM, timeout)
        signal.alarm(50)
        try:
            qmp("qmp_capabilities")
            deadline = time.monotonic() + 40
            while time.monotonic() < deadline and vm.poll() is None:
                trace = Path("trace").read_text(errors="replace")
                if "\n" in trace:
                    break
                time.sleep(0.1)
            else:
                raise RuntimeError("Timeout ou encerramento prematuro no boot")
            print(trace.strip())

            def monitor(line):
                return qmp("human-monitor-command", **{"command-line": line})

            cpu = check_cpu(monitor)
            if fault:
                check_fault(fault, trace, cpu, monitor)
            else:
                check_boot(trace, ram, cpu)
            qmp("screendump", filename="boot.png", format="png")
            shutil.copyfile("boot.png", output)
            qmp("quit")
        finally:
            signal.alarm(0)
            if vm.poll() is None:
                vm.terminate()
                try:
                    vm.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    vm.kill()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("image", type=Path)
    parser.add_argument("ram", type=int)
    parser.add_argument("--interactive", action="store_true")
    parser.add_argument("--fault", choices=FAULTS)
    args = parser.parse_args()
    code = Path(os.getenv("OVMF_CODE", "/usr/share/OVMF/OVMF_CODE_4M.fd")).resolve(strict=True)
    template = Path(os.getenv("OVMF_VARS", "/usr/share/OVMF/OVMF_VARS_4M.fd")).resolve(strict=True)
    output = Path(f"target/boot-{args.ram}.png").resolve()
    if args.fault:
        output = Path(f"target/fault-{args.fault}-{args.ram}.png").resolve()
    cmd = [
        "qemu-system-x86_64", "-machine", "q35", "-m", str(args.ram),
        "-nodefaults", "-device", "VGA", "-no-reboot", "-nic", "none",
        "-drive", f"if=pflash,format=raw,readonly=on,file={code}",
        "-drive", "if=pflash,format=raw,file=vars.fd",
        "-drive", "format=raw,snapshot=on,file=fat:ro:esp",
    ]
    with tempfile.TemporaryDirectory() as temp:
        boot = Path(temp, "esp/EFI/BOOT")
        boot.mkdir(parents=True)
        shutil.copyfile(args.image, boot / "BOOTX64.EFI")
        shutil.copyfile(template, Path(temp, "vars.fd"))
        os.chdir(temp)
        if args.interactive:
            subprocess.run(cmd, check=True)
        else:
            smoke(cmd, args.ram, output, args.fault)
