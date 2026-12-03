#!/usr/bin/env bash
# Monta la version web (estatica) en web/dist:
#   index.html                 (la misma pagina, en modo "wasm")
#   static/                    (app.js, i18n.js, viewer.js, worker.js, favicon, fonts/)
#   static/mallavoronoi.wasm   (el motor compilado a WebAssembly, un nucleo)
#   static/mallavoronoi-mt.wasm (varios nucleos, con memoria compartida)
#   _headers                   (cabeceras para Cloudflare Pages / Netlify)
# Se sirve con cualquier alojamiento estatico. Uso: bash web/build.sh
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -p mallavoronoi-wasm --release --target wasm32-unknown-unknown
# Varios nucleos (memoria compartida; ver .cargo/config.toml y static/worker.js).
cargo build -p mallavoronoi-wasm --release --target wasm32-wasip1-threads

rm -rf web/dist
mkdir -p web/dist/static
cp static/app.js static/i18n.js static/viewer.js static/worker.js static/favicon.svg web/dist/static/
cp -r static/img web/dist/static/img
cp -r static/fonts web/dist/static/fonts
cp target/wasm32-unknown-unknown/release/mallavoronoi_wasm.wasm web/dist/static/mallavoronoi.wasm
cp target/wasm32-wasip1-threads/release/mallavoronoi_wasm.wasm web/dist/static/mallavoronoi-mt.wasm
sed 's|<meta name="mv-backend" content="server">|<meta name="mv-backend" content="wasm">|' \
  static/index.html > web/dist/index.html
grep -q 'content="wasm"' web/dist/index.html || { echo "No se pudo poner el modo wasm en index.html"; exit 1; }
cp web/_headers web/dist/_headers

echo "Version web lista en web/dist ($(du -sh web/dist | cut -f1))"
