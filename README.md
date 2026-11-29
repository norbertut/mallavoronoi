# MallaVoronoi

*[Read in English](README.en.md)*

Convierte una pieza 3D en una malla Voronoi: una red de tubos con agujeros
orgánicos, de una sola pieza y cerrada (watertight), lista para imprimir en 3D.

Un solo ejecutable, sin instalar nada. Todo se procesa en tu ordenador: tus
archivos no salen de el.

![Interfaz de MallaVoronoi](docs/img/web.jpg)

Una herramienta de [Norbert Rovira](https://norbertrovira.com).

## Usar en el navegador

Sin descargar nada: <https://mallavoronoi.norbertrovira.com> (más lenta que
la aplicación; para piezas grandes, mejor descargarla).

## Descarga

Última versión (sin instalar nada):

- [Windows (64 bits)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-windows-x64.exe)
- [macOS (Intel y Apple Silicon)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-macos.zip)
- [Linux (64 bits)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-linux-x64.tar.gz)

Como no están firmados, la primera vez Windows puede avisar ("Más información >
Ejecutar de todas formas") y en macOS hay que abrirlo con clic derecho > Abrir.
Todas las versiones: [Releases](https://github.com/norbertut/mallavoronoi/releases).

## Uso

### Aplicación (lo normal)

Abre el ejecutable (`mallavoronoi.exe` en Windows). Se abren **dos cosas**:
una **ventana de terminal** (el motor: no la cierres mientras la uses) y una
**pestaña en tu navegador** con la aplicación, en
`http://localhost:5000`:

1. Sube tu modelo (STL, 3MF, OBJ, PLY u OFF).
2. Elige las opciones.
3. Revisa el resultado en el visor 3D y descárgalo.

La interfaz está en español o inglés (ES | EN en la cabecera; por defecto
sigue el idioma del navegador, o se fuerza con `?lang=en`). **Para salir, cierra
las dos**: la pestaña del navegador y la ventana de terminal.

| Opción | Valores |
|---|---|
| Número de agujeros | menos / estándar / más |
| Tamaño de las celdas | uniforme / según el detalle (más pequeñas en zonas finas y curvas, mismo grosor de tubo) / según el detalle con más contraste |
| Grosor de los tubos | 0,8 / 1 / 1,5 mm, igual sea cual sea el tamaño de la pieza (el número de celdas sale del área) |
| Acabado | orgánico (uniones redondeadas) / suave / geométrico |
| Tamaño del archivo | pequeño (1M caras) / normal (2M) / grande (4M) / sin reducir |
| Formato de salida | STL (por defecto) / 3MF (unas 4 veces más pequeño) / PLY |

### Línea de comandos

```bash
mallavoronoi tubes modelo.stl resultado.stl
mallavoronoi tubes modelo.3mf resultado.3mf --seeds 900 --faces 1000000 --stats
mallavoronoi serve --port 8080 --no-browser
mallavoronoi            # sin argumentos = aplicación web
```

`mallavoronoi --help` muestra todas las opciones.

## Formatos

- Entrada: STL (ascii y binario), 3MF (Fusion, Bambu Studio, PrusaSlicer,
  OrcaSlicer, Cura...), OBJ, PLY (ascii y binario), OFF.
- Salida: STL binario, 3MF y PLY binario.

## Cómo funciona

1. Reparte semillas sobre la superficie y las relaja (relajación de Lloyd)
   para que los agujeros salgan uniformes.
2. Calcula las celdas Voronoi sobre la malla; sus bordes son curvas.
3. Crea un campo de distancia a esas curvas (tubos) con uniones redondeadas
   y extrae la superficie con marching tetrahedra, que siempre da una malla
   cerrada.
4. Ajusta los vértices a la superficie exacta, suaviza y reduce las caras
   hasta el tamaño elegido.

Detalles y decisiones técnicas: [docs/DESARROLLO.md](docs/DESARROLLO.md).

## Compilar desde el código

Hace falta [Rust](https://rustup.rs); la versión la fija `rust-toolchain.toml`.

```bash
cargo build --release              # ejecutable en target/release/
cargo test --release               # tests
cargo test --release -- --ignored  # calibración (lento)
bash web/build.sh                  # versión web (WebAssembly) en web/dist
```

En Windows sin Visual Studio, ver "Plataformas" en `docs/DESARROLLO.md`.

## Licencia

GPL-3.0-or-later. Puedes usar, estudiar, modificar y redistribuir este
programa; si distribuyes una versión modificada, debe ser también GPL y con
su código fuente. Ver [LICENSE](LICENSE).
