# MallaVoronoi

*[Leer en español](README.md)*

Turns a 3D part into a Voronoi mesh: a network of tubes with organic holes,
as a single closed (watertight) part, ready for 3D printing.

A single executable, nothing to install. Everything runs on your computer:
your files never leave it.

![MallaVoronoi interface](docs/img/web.jpg)

A tool by [Norbert Rovira](https://norbertrovira.com).

## Usage

### App (the usual way)

Open the executable (`mallavoronoi.exe` on Windows). Your browser opens at
`http://localhost:5000`:

1. Upload your model (STL, 3MF, OBJ, PLY or OFF).
2. Choose the options.
3. Check the result in the 3D viewer and download it.

The interface is in English or Spanish (ES | EN in the header; it follows
your browser language by default, or force it with `?lang=en`). To quit,
close the console window.

| Option | Values |
|---|---|
| Number of holes | fewer / standard / more |
| Tube thickness | thin / standard (~1 mm on a 5 cm part) / thick |
| Finish | organic (rounded joints) / soft / geometric |
| File size | small (1M faces) / normal (2M) / large (4M) / full resolution |
| Output format | STL (default) / 3MF (about 4 times smaller) / PLY |

### Command line

```bash
mallavoronoi tubes model.stl result.stl
mallavoronoi tubes model.3mf result.3mf --seeds 900 --faces 1000000 --stats
mallavoronoi serve --port 8080 --no-browser
mallavoronoi            # no arguments = web app
```

`mallavoronoi --help` lists every option (the command line is in Spanish).

## Formats

- Input: STL (ASCII and binary), 3MF (Fusion, Bambu Studio, PrusaSlicer,
  OrcaSlicer, Cura...), OBJ, PLY (ASCII and binary), OFF.
- Output: binary STL, 3MF and binary PLY.

## How it works

1. Spreads seeds over the surface and relaxes them (Lloyd relaxation) so the
   holes come out even.
2. Computes the Voronoi cells on the mesh; their borders become curves.
3. Builds a distance field around those curves (tubes) with rounded joints and
   extracts the surface with marching tetrahedra, which always gives a closed
   mesh.
4. Snaps the vertices to the exact surface, smooths, and reduces the faces to
   the chosen size.

Technical details and design decisions (in Spanish):
[docs/DESARROLLO.md](docs/DESARROLLO.md).

## Building from source

You need [Rust](https://rustup.rs); `rust-toolchain.toml` pins the version.

```bash
cargo build --release              # executable in target/release/
cargo test --release               # tests
cargo test --release -- --ignored  # calibration (slow)
```

## License

GPL-3.0-or-later. You may use, study, modify and redistribute this program;
if you distribute a modified version, it must also be GPL and come with its
source code. See [LICENSE](LICENSE).
