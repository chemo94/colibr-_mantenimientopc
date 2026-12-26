"""Actualiza los enlaces del README con la salida de gh api --paginate --slurp."""
import json
import re
import sys
from pathlib import Path


def seleccionar(paginas):
    versiones = [v for pagina in paginas for v in pagina if not v["draft"] and v["published_at"]]
    for v in sorted(versiones, key=lambda v: (v["published_at"], v["id"]), reverse=True):
        archivos = {a["name"].lower(): a["browser_download_url"] for a in v["assets"]
                    if a["state"] == "uploaded" and a["size"] > 0}
        instalador = archivos.get("colibri-instalador.exe") or archivos.get("colibri-beta-instalador.exe")
        if instalador and "colibri.exe" in archivos:
            return v, instalador, archivos["colibri.exe"]
    raise SystemExit("No hay una publicación con ambos ejecutables. Se conserva el README.")


def actualizar(texto, paginas):
    v, instalador, portable = seleccionar(paginas)
    etiqueta = v["tag_name"]
    if not re.fullmatch(r"[a-zA-Z0-9._+/-]+", etiqueta):
        raise ValueError("Etiqueta incompatible con el formato del README")
    print("Versión seleccionada:", etiqueta)
    inicio, fin = "<!-- descargas:inicio -->", "<!-- descargas:fin -->"
    antes, resto = texto.split(inicio)
    bloque, despues = resto.split(fin)
    for patron, destino in [
        (r"(\[!\[Descargar instalador[^\n]+\)\]\()[^)]+", instalador),
        (r"(\[!\[Descargar versión portable[^\n]+\)\]\()[^)]+", portable),
        (r"(\*\*Versión )[^*]+", etiqueta.removeprefix("v")),
        (r"(\[Notas de la versión\]\()[^)]+", v["html_url"]),
    ]:
        bloque, cantidad = re.subn(patron, lambda m: m[1] + destino, bloque)
        if cantidad != 1:
            raise ValueError(f"Se esperaba una coincidencia para {patron}")
    return antes + inicio + bloque + fin + despues


if __name__ == "__main__":
    ruta = Path("README.md")
    original = ruta.read_bytes().decode("utf-8")
    nuevo = actualizar(original, json.load(sys.stdin))
    if nuevo != original:
        ruta.write_bytes(nuevo.encode("utf-8"))
