"""Prints the licences of every package that is built into the Windows program, as those licences ask."""
import json, pathlib, subprocess, sys

told = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"], check=True, capture_output=True).stdout)
packages = {p["id"]: p for p in told["packages"]}
nodes = {n["id"]: n for n in told["resolve"]["nodes"]}
root = told["resolve"]["root"]
found, todo = set(), [root]
while todo:
    one = todo.pop()
    if one in found:
        continue
    found.add(one)
    todo += [d["pkg"] for d in nodes[one]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]  # neither build nor test
out = ["axiom-texture is built with these packages. Each is here under its own licence.\n"]
for p in sorted((packages[i] for i in found - {root}), key=lambda p: p["name"]):
    out.append("=" * 100 + f"\n{p['name']} {p['version']}   {p['license']}   {p['repository'] or ''}\n")
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(("license", "licence", "copying", "notice", "copyright", "unlicense")))
    out += [f"--- {f.name}\n{f.read_text(encoding='utf-8', errors='replace').strip()}\n" for f in files]
sys.stdout.reconfigure(encoding="utf-8")
print("\n".join(out))
