"""Boot isolado. Só o kernel pode confirmar a troca de pilha e o teste de uma página."""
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


def smoke(cmd, ram, output):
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
            match = re.fullmatch(
                r"MELKOR KERNEL mib=(\d+) regions=[1-9]\d* free=(\d+) "
                r"root=([0-9a-f]+) frame=([0-9a-f]+) probe=4096\n", trace)
            if not match or not ram * 0.75 <= int(match[1]) <= ram or not 0 < int(match[2]) <= int(match[1]):
                raise RuntimeError("Mapa ou diagnóstico do kernel inesperado")
            root, frame = (int(n, 16) for n in match.group(3, 4))
            if root == frame or any(n < 0x100000 or n % 4096 for n in (root, frame)):
                raise RuntimeError("Endereços físicos inválidos")
            regs = qmp("human-monitor-command", **{"command-line": "info registers"})
            values = {name: int(value, 16) for name, value in re.findall(
                r"\b(CR3|CR0|EFER|RIP|RSP)=([a-fA-F0-9]+)", regs)}
            if not (values["CR3"] == root and values["CR0"] & (1 << 16)
                    and values["EFER"] & (1 << 11)
                    and 0xffffffff80001000 <= values["RIP"] < 0xffffffff81000000
                    and 0xffffffff82000000 <= values["RSP"] < 0xffffffff82010000):
                raise RuntimeError(f"Estado inesperado após o salto: {values}")
            state = qmp("human-monitor-command", **{"command-line": f"xp /1gx 0x{root:x}"})
            if not re.fullmatch(r"[a-fA-F0-9]+:\s+0x0+", state.strip()):
                raise RuntimeError("Identidade baixa ainda mapeada")
            print(f'CR3={root:x} RIP={values["RIP"]:x} RSP={values["RSP"]:x} NX WP')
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
    args = parser.parse_args()
    code = Path(os.getenv("OVMF_CODE", "/usr/share/OVMF/OVMF_CODE_4M.fd")).resolve(strict=True)
    template = Path(os.getenv("OVMF_VARS", "/usr/share/OVMF/OVMF_VARS_4M.fd")).resolve(strict=True)
    output = Path(f"target/boot-{args.ram}.png").resolve()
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
            smoke(cmd, args.ram, output)
