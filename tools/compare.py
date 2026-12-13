"""Compara a lógica de intervalos com o trecho C++ revisado e fixado por SHA-256."""
import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path
from haiku import ROOT, manifest

SHA256 = "9b9e9dc43a36e347bd2550a7cb1459ff734de3f1eb1d23c4f9a6744f92b62025"
PATH = "src/system/boot/loader/kernel_args.cpp"

PRELUDE = r"""
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <iostream>
using uint32 = uint32_t;
using uint64 = uint64_t;
using status_t = int;
struct addr_range { uint64 start, size; };
constexpr int B_OK = 0, B_ENTRY_NOT_FOUND = -1;
constexpr uint64 B_PAGE_SIZE = 4096;
#define ROUNDUP(x, n) (((x) + (n) - 1) & ~((n) - 1))
#define ROUNDDOWN(x, n) ((x) & ~((n) - 1))
"""

DRIVER = r"""
int main() {
    uint32 op, n = 0;
    uint64 start, size;
    addr_range rows[32]{};
    while (std::cin >> op >> start >> size) {
        if (op == 2) {
            sort_address_ranges(rows, n);
            std::cout << total_address_ranges_size(rows, n);
            for (uint32 i = 0; i < n; i++)
                std::cout << ' ' << rows[i].start << ' ' << rows[i].size;
            std::cout << '\n';
            n = 0;
        } else if ((op ? remove_address_range : insert_address_range)(
                       rows, &n, 32, start, size) != B_OK) return 1;
    }
}
"""


def compare(repo):
    rev = manifest()["ports"]["ranges"]["revision"]
    raw = subprocess.check_output(["git", "-C", repo, "show", f"{rev}:{PATH}"])
    if hashlib.sha256(raw).hexdigest() != SHA256:
        sys.exit("kernel_args.cpp mudou. Revise o código, a extração e o hash antes de compilar.")
    source = raw.decode()
    operations = source[source.index("static void\nremove_range_index"):source.index("bool\nget_free_address_range")]
    summary = source[source.index('extern "C" uint64\ntotal_address_ranges_size'):source.index("// #pragma mark - kernel args range functions")]
    with tempfile.TemporaryDirectory() as temp:
        oracle = Path(temp, "haiku")
        subprocess.run(["c++", "-std=c++17", "-O2", "-x", "c++", "-", "-o", oracle],
                       input=PRELUDE + operations + summary + DRIVER, text=True, check=True)
        import os
        subprocess.run(["cargo", "test", "--locked", "--test", "haiku", "--", "--ignored"],
                       env={**os.environ, "HAIKU_RANGES": str(oracle)}, cwd=ROOT, check=True)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Uso: python3 tools/compare.py <clone-local-do-haiku>")
    compare(sys.argv[1])
