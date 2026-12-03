"""Sirve web/dist en local con las cabeceras de web/_headers (COOP/COEP para
el motor de varios nucleos), como Cloudflare Pages.
Uso: python web/servir.py [puerto]   (por defecto 5006)
"""
import fnmatch
import functools
import http.server
import pathlib
import sys

DIST = pathlib.Path(__file__).resolve().parent / "dist"


def leer_cabeceras():
    reglas, actual = [], None
    for linea in (DIST / "_headers").read_text(encoding="utf-8").splitlines():
        if not linea.strip() or linea.lstrip().startswith("#"):
            continue
        if not linea[0].isspace():
            actual = (linea.strip(), [])
            reglas.append(actual)
        elif actual:
            k, _, v = linea.strip().partition(":")
            actual[1].append((k.strip(), v.strip()))
    return reglas


REGLAS = leer_cabeceras()


class Manejador(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "application/javascript",
                      ".woff2": "font/woff2"}

    def end_headers(self):
        ruta = self.path.split("?")[0]
        for patron, cabeceras in REGLAS:
            if fnmatch.fnmatch(ruta, patron):
                for k, v in cabeceras:
                    if k.lower() != "content-type":
                        self.send_header(k, v)
        super().end_headers()


if __name__ == "__main__":
    puerto = int(sys.argv[1]) if len(sys.argv) > 1 else 5006
    h = functools.partial(Manejador, directory=str(DIST))
    print(f"Sirviendo {DIST} en http://127.0.0.1:{puerto}")
    http.server.ThreadingHTTPServer(("127.0.0.1", puerto), h).serve_forever()
