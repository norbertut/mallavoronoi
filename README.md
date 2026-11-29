# MallaVoronoi

*[Read in English](README.en.md)*

Convierte una pieza 3D en una malla Voronoi: una red de tubos con agujeros
organicos, de una sola pieza y cerrada (watertight), lista para imprimir en 3D.

Un solo ejecutable, sin instalar nada. Todo se procesa en tu ordenador: tus
archivos no salen de el.

![Interfaz de MallaVoronoi](docs/img/web.jpg)

Una herramienta de [Norbert Rovira](https://norbertrovira.com).

## Descarga

Ultima version (sin instalar nada):

- [Windows (64 bits)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-windows-x64.exe)
- [macOS (Intel y Apple Silicon)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-macos.zip)
- [Linux (64 bits)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-linux-x64.tar.gz)

Como no estan firmados, la primera vez Windows puede avisar ("Mas informacion >
Ejecutar de todas formas") y en macOS hay que abrirlo con clic derecho > Abrir.
Todas las versiones: [Releases](https://github.com/norbertut/mallavoronoi/releases).

## Uso

### Aplicacion (lo normal)

Abre el ejecutable (`mallavoronoi.exe` en Windows). Se abre el navegador en
`http://localhost:5000`:

1. Sube tu modelo (STL, 3MF, OBJ, PLY u OFF).
2. Elige las opciones.
3. Revisa el resultado en el visor 3D y descargalo.

La interfaz esta en espanol o ingles (ES | EN en la cabecera; por defecto
sigue el idioma del navegador, o se fuerza con `?lang=en`). Para salir, cierra
la ventana de la consola.

| Opcion | Valores |
|---|---|
| Numero de agujeros | menos / estandar / mas |
| Grosor de los tubos | fino / estandar (~1 mm en una pieza de 5 cm) / grueso |
| Acabado | organico (uniones redondeadas) / suave / geometrico |
| Tamano del archivo | pequeno (1M caras) / normal (2M) / grande (4M) / sin reducir |
| Formato de salida | STL (por defecto) / 3MF (unas 4 veces mas pequeno) / PLY |

### Linea de comandos

```bash
mallavoronoi tubes modelo.stl resultado.stl
mallavoronoi tubes modelo.3mf resultado.3mf --seeds 900 --faces 1000000 --stats
mallavoronoi serve --port 8080 --no-browser
mallavoronoi            # sin argumentos = aplicacion web
```

`mallavoronoi --help` muestra todas las opciones.

## Formatos

- Entrada: STL (ascii y binario), 3MF (Fusion, Bambu Studio, PrusaSlicer,
  OrcaSlicer, Cura...), OBJ, PLY (ascii y binario), OFF.
- Salida: STL binario, 3MF y PLY binario.

## Como funciona

1. Reparte semillas sobre la superficie y las relaja (relajacion de Lloyd)
   para que los agujeros salgan uniformes.
2. Calcula las celdas Voronoi sobre la malla; sus bordes son curvas.
3. Crea un campo de distancia a esas curvas (tubos) con uniones redondeadas
   y extrae la superficie con marching tetrahedra, que siempre da una malla
   cerrada.
4. Ajusta los vertices a la superficie exacta, suaviza y reduce las caras
   hasta el tamano elegido.

Detalles y decisiones tecnicas: [docs/DESARROLLO.md](docs/DESARROLLO.md).

## Compilar desde el codigo

Hace falta [Rust](https://rustup.rs); la version la fija `rust-toolchain.toml`.

```bash
cargo build --release              # ejecutable en target/release/
cargo test --release               # tests
cargo test --release -- --ignored  # calibracion (lento)
```

En Windows sin Visual Studio, ver "Plataformas" en `docs/DESARROLLO.md`.

## Licencia

GPL-3.0-or-later. Puedes usar, estudiar, modificar y redistribuir este
programa; si distribuyes una version modificada, debe ser tambien GPL y con
su codigo fuente. Ver [LICENSE](LICENSE).
