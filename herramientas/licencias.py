"""Genera TERCEROS.txt con los componentes que van dentro del .exe y sus licencias."""
import glob, json, os, re, subprocess, sys

os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
T = "x86_64-pc-windows-msvc"
run = lambda *a: subprocess.run(["cargo", *a], check=True, capture_output=True, text=True, encoding="utf-8").stdout
tree = run("tree", "--target", T, "-e", "normal", "--features", "instalador", "--prefix", "none", "--format", "{p}")
used = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
pk = [p for p in json.loads(run("metadata", "--format-version", "1", "--filter-platform", T))["packages"]
      if (p["name"], "v" + p["version"]) in used and p["name"] != "colibri"]
pk.sort(key=lambda p: (p["name"], p["version"]))
OK = {"MIT", "Apache-2.0", "Unicode-3.0", "Unlicense", "Zlib", "CC0-1.0", "BSL-1.0", "ISC", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "OFL-1.1", "Ubuntu-font-1.0", "BSD-1-Clause"}
texts, missing = {}, []
for p in pk:
    alts = re.split(r" OR |/", (p["license"] or "?").replace("(", "").replace(")", ""))
    if not any(set(a.split(" AND ")) <= OK for a in alts):
        sys.exit(f"Revisar licencia: {p['name']} {p['license']}")
    d = os.path.dirname(p["manifest_path"])
    fs = [f for f in glob.glob(d + "/*") + glob.glob(d + "/fonts/*.txt") if os.path.isfile(f)
          and ("fonts" in f[len(d):] or re.match(r"(?i)(un)?licen[sc]e|copying|notice|copyright", os.path.basename(f)))]
    if not fs:
        missing.append(p)
    for f in fs:
        t = "\n".join(l.rstrip() for l in open(f, encoding="utf-8", errors="replace").read().strip().splitlines())
        texts.setdefault(t, []).append(f"{p['name']} {p['version']}")
o = ["COMPONENTES DE TERCEROS", "Generado con herramientas/licencias.py", ""]
o += [f"{p['name']} {p['version']}  |  {p['license']}  |  {p['repository'] or ''}" for p in pk]
o += ["", "Sin archivo de licencia en su paquete. Se usan con la licencia indicada arriba; cuando ofrecen", "Apache-2.0, con esa, cuyo texto completo figura más abajo:", ", ".join(p["name"] for p in missing)]
for t, w in texts.items():
    o += ["", "=" * 90, ", ".join(sorted(set(w))), "=" * 90, t]
open("TERCEROS.txt", "w", encoding="utf-8", newline="\n").write("\n".join(o) + "\n")
print(len(pk), "componentes,", len(texts), "textos")
