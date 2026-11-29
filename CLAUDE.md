# MallaVoronoi: guia para Claude

Herramienta que convierte mallas 3D en mallas Voronoi imprimibles. Rust,
un solo binario con app web local + CLI. Repositorio publico (GPL-3.0).

## Leer primero

- `docs/DESARROLLO.md`: arquitectura, pipeline, decisiones tecnicas,
  metricas y hoja de ruta (casillas). Marcar ahi lo que se termine.
- **Notas privadas** (fuera de git, sincronizadas por Synology):
  `../mallavoronoi-privado/LEEME.md`. Ahi esta el contexto que no va al
  repositorio publico: historia del proyecto, metodos descartados, modelos de
  referencia y datos de calibracion. Si existe, leerlo antes de cambiar el
  pipeline.
- El desarrollo sigue en varios ordenadores: lo publico va al repo; lo privado,
  a `../mallavoronoi-privado/`. Nada importante solo en local.

## Reglas

- Todo en espanol de Espana (codigo comentado, documentacion, commits, textos
  de la web).
- La web es bilingue: cualquier texto nuevo de la interfaz va en `static/i18n.js`
  en espanol y en ingles (y con `data-i18n` en el HTML). Si cambias el README,
  actualiza tambien `README.en.md`.
- El frontend (`static/`) sigue la guia de estilo NormakeR de Norbert (su
  ruta esta en `../mallavoronoi-privado/LEEME.md`). Respetarla en cualquier
  cambio de la web: grafito #131418 + naranja #FF914D, texto naranja sobre
  claro en #C24E10, Orbitron solo para marca y cifras, Barlow Semi Condensed
  para textos, JetBrains Mono para etiquetas y medidas.
- Este repositorio es publico: no subir modelos de terceros ni datos
  personales, ni referencias a otras herramientas con las que se compara.
  Eso va a la carpeta privada.
- Antes de commit: `cargo fmt`, `cargo clippy --release --all-targets` sin
  avisos y `cargo test --release`.
- En el Bash de Claude Code `set -e` no detiene la cadena: encadenar con `&&`.

## Comandos

```bash
cargo run --release                                   # app web
cargo run --release -- tubes tests/fixtures/cilindro.stl out.stl --stats
cargo test --release
cargo test --release -- --ignored                     # calibracion
```
