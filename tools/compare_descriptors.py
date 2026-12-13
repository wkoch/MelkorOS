"""Compara os descritores x86-64 com os construtores revisados do Haiku."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from haiku import ROOT, manifest

SOURCE = "src/system/kernel/arch/x86/64/descriptors.cpp"
SHA256 = "60ae976cd927d9392900e92410834dad89a132f89c44cd830ff822ea9226e6a3"

PRELUDE = """
#include <cstdint>
#include <cstdio>
#include <cstddef>
constexpr uint16_t KERNEL_CODE_SELECTOR = 8;
"""

DRIVER = """
int main() {
    for (uint64_t i = 0; i < 256; ++i) {
        const uintptr_t addr = 0xffffffff81ff0000ULL + 257 * i;
        TSSDescriptor tss(addr, 103);
        const auto& low = tss.GetLower();
        const auto& high = tss.GetUpper();
        const auto gate = InterruptDescriptor::Generate(i);
        const uintptr_t handler = uintptr_t(isr_array + i);
        std::fwrite(&low, sizeof low, 1, stdout);
        std::fwrite(&high, sizeof high, 1, stdout);
        std::fwrite(&handler, sizeof handler, 1, stdout);
        std::fwrite(&gate, sizeof gate, 1, stdout);
    }
    return std::ferror(stdout) ? 1 : 0;
}
"""


def compare(repo):
    rev = manifest()["ports"]["exceptions"]["revision"]
    raw = subprocess.check_output(["git", "-C", repo, "show", f"{rev}:{SOURCE}"])
    if hashlib.sha256(raw).hexdigest() != SHA256:
        sys.exit("descriptors.cpp mudou. Revise o código e os trechos antes de ajustar o hash.")
    source = raw.decode()

    def extract(start, stop):
        index = source.index(start)
        return source[index:source.index(stop, index)]

    # Omitir inicialização global e instruções privilegiadas. O endereço de
    # cada stub é representado por um elemento alinhado do próprio Haiku.
    cpp = "".join([
        PRELUDE,
        extract("enum class DescriptorType", "class UserTLSDescriptor"),
        extract("enum class InterruptDescriptorType", "class InterruptDescriptorTable"),
        extract("class InterruptServiceRoutine", "extern const InterruptServiceRoutine"),
        "const InterruptServiceRoutine isr_array[256] = {};\n",
        extract("constexpr bool\nis_code_segment", "void\nTSSDescriptor::LoadTSS"),
        extract("constexpr\nInterruptDescriptor::InterruptDescriptor", "void\nInterruptDescriptorTable::Load"),
        extract("InterruptDescriptor\nInterruptDescriptor::Generate", "//\t#pragma mark - Exception handlers"),
        DRIVER,
    ])
    with tempfile.TemporaryDirectory() as temp:
        oracle = Path(temp, "descriptors")
        subprocess.run(["c++", "-std=c++17", "-O2", "-x", "c++", "-", "-o", oracle],
                       input=cpp, text=True, check=True)
        result = subprocess.run(
            ["cargo", "test", "--locked", "-p", "melkor-kernel", "--lib",
             "--", "--ignored", "--exact", "tests::haiku_descriptors"],
            env={**os.environ, "HAIKU_DESCRIPTORS": str(oracle)}, cwd=ROOT,
            stdout=subprocess.PIPE, text=True)
        print(result.stdout, end="")
        result.check_returncode()
        if "1 passed" not in result.stdout:
            sys.exit("A comparação dos descritores não foi executada.")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Uso: python3 tools/compare_descriptors.py <clone-local-do-haiku>")
    compare(sys.argv[1])
