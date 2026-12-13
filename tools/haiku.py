"""Audita os vínculos com Haiku sem alterar a árvore ou executar código upstream."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def manifest():
    data = tomllib.loads((ROOT / "upstream/haiku.toml").read_text())
    covered = set()
    for name, port in data["ports"].items():
        for field in ("revision", "source", "symbols", "local", "tests", "delta"):
            if not port.get(field):
                raise ValueError(f"{name} sem {field}")
        for path in port["local"] + port["tests"]:
            if not (ROOT / path).is_file():
                raise ValueError(f"{name} sem arquivo {path}")
        covered.update(port["local"])
    for sha in [data["baseline"], *(p["revision"] for p in data["ports"].values())]:
        if not re.fullmatch("[0-9a-f]{40}", sha):
            raise ValueError(f"Revisão inválida {sha}")
    # Apenas código do sistema. Ferramentas e testes não precisam de um porte.
    rust = set()
    for directory, subdirs, files in os.walk(ROOT):
        subdirs[:] = [d for d in subdirs if not d.startswith(".") and d != "target"]
        folder = Path(directory).relative_to(ROOT)
        if "src" in folder.parts:
            rust.update((folder / f).as_posix() for f in files if f.endswith(".rs"))
    if missing := rust - covered:
        raise ValueError(f"Sem vínculo com o Haiku ou adaptação documentada: {sorted(missing)}")
    return data


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True).rstrip("\n")


def changes(repo, start, end, paths):
    # Renomeações aparecem como remoção + adição para expor também o novo caminho.
    return git(repo, "diff", "--no-renames", "--name-status", start, end, "--", *paths).splitlines()


def report(repo, target, data):
    end = git(repo, "rev-parse", "--verify", "--end-of-options", target + "^{commit}")
    print(f"Haiku {end}")
    mapped = set()
    for name, port in data["ports"].items():
        start = port["revision"]
        for path in port["source"]:
            git(repo, "cat-file", "-e", f"{start}:{path}")
            mapped.add(path)
        diff = changes(repo, start, end, port["source"])
        print(f"{name}  {start[:12]}  {len(diff)} arquivo(s) alterado(s)")
        if diff:
            print(*diff, sep="\n")
            print("  Rust", *port["local"])
            print("  Testes", *port["tests"])
            print("  Diferenças", port["delta"])
    for row in changes(repo, data["baseline"], end, data["watch"]):
        if row.split("\t", 1)[1] not in mapped:
            print("Sem mapeamento", row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", nargs="?", help="clone local do Haiku")
    parser.add_argument("--to", default="HEAD", help="referência Git de destino")
    parser.add_argument("--revisions", action="store_true", help="listar revisões necessárias ao CI")
    args = parser.parse_args()
    try:
        data = manifest()
        if args.revisions:
            print(data["baseline"])
            for sha in sorted({p["revision"] for p in data["ports"].values()} - {data["baseline"]}):
                print(sha)
        elif args.repo:
            report(args.repo, args.to, data)
        else:
            print(f'{len(data["ports"])} componentes com origem e testes registrados')
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Falha na auditoria do Haiku: {error}\n")
