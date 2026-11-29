# MallaVoronoi: guía para Claude

Herramienta que convierte mallas 3D en mallas Voronoi imprimibles. Rust,
un solo binario con app web local + CLI. Repositorio público (GPL-3.0).

## Leer primero

- `docs/DESARROLLO.md`: arquitectura, pipeline, decisiones técnicas,
  métricas y hoja de ruta (casillas). Marcar ahí lo que se termine.
- **Notas privadas** (fuera de git, sincronizadas por Synology):
  `../mallavoronoi-privado/LEEME.md`. Ahí está el contexto que no va al
  repositorio público: historia del proyecto, métodos descartados, modelos de
  referencia y datos de calibración. Si existe, leerlo antes de cambiar el
  pipeline.
- El desarrollo sigue en varios ordenadores: lo público va al repo; lo privado,
  a `../mallavoronoi-privado/`. Nada importante solo en local.

## Reglas

- Todo en español de España (código comentado, documentación, commits, textos
  de la web). La documentación y los textos de la web, **siempre con tildes**
  (los comentarios del código pueden ir sin ellas).
- La web es bilingue: cualquier texto nuevo de la interfaz va en `static/i18n.js`
  en español y en inglés (y con `data-i18n` en el HTML). Si cambias el README,
  actualiza también `README.en.md`.
- El frontend (`static/`) sigue la guía de estilo NormakeR de Norbert (su
  ruta está en `../mallavoronoi-privado/LEEME.md`). Respetarla en cualquier
  cambio de la web: grafito #131418 + naranja #FF914D, texto naranja sobre
  claro en #C24E10, Orbitron solo para marca y cifras, Barlow Semi Condensed
  para textos, JetBrains Mono para etiquetas y medidas.
- Este repositorio es público: no subir modelos de terceros ni datos
  personales, ni referencias a otras herramientas con las que se compara.
  Eso va a la carpeta privada.
- La página (`static/`) sirve para la aplicación (modo `server`) y para la
  versión web (modo `wasm`): si cambias `app.js`, prueba los dos.
- Antes de commit: `cargo fmt`, `cargo clippy --release --all-targets` sin
  avisos y `cargo test --release`.
- En el Bash de Claude Code `set -e` no detiene la cadena: encadenar con `&&`.

## Comandos

```bash
cargo run --release                                   # app web
cargo run --release -- tubes tests/fixtures/cilindro.stl out.stl --stats
cargo test --release
cargo test --release -- --ignored                     # calibración
bash web/build.sh                                     # versión web en web/dist
```
