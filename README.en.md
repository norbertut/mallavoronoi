# MallaVoronoi

*[Leer en español](README.md)*

Turns a 3D part into a Voronoi mesh: a network of tubes with organic holes,
as a single closed (watertight) part, ready for 3D printing.

A single executable, nothing to install. Everything runs on your computer:
your files never leave it.

![MallaVoronoi interface](docs/img/web.jpg)

A tool by [Norbert Rovira](https://norbertrovira.com).

## Use it in your browser

Nothing to download: <https://mallavoronoi.norbertrovira.com> (slower than the
app; for large parts, better download it).

## Download

Latest version (nothing to install):

- [Windows (64-bit)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-windows-x64.exe)
- [macOS (Intel and Apple Silicon)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-macos.zip)
- [Linux (64-bit)](https://github.com/norbertut/mallavoronoi/releases/latest/download/mallavoronoi-linux-x64.tar.gz)

They are not signed, so the first time Windows may warn you ("More info > Run
anyway") and on macOS you need to open it with right-click > Open.
All versions: [Releases](https://github.com/norbertut/mallavoronoi/releases).

## Usage

### App (the usual way)

Open the executable (`mallavoronoi.exe` on Windows). **Two things** open: a
**terminal window** (the engine: keep it open while you use the app) and a
**tab in your browser** with the app, at
`http://localhost:5000`:

1. Upload your model (STL, 3MF, OBJ, PLY or OFF).
2. Choose the options.
3. Check the result in the 3D viewer and download it.

The interface is in English or Spanish (ES | EN in the header; it follows
your browser language by default, or force it with `?lang=en`). **To quit,
close both**: the browser tab and the terminal window.

| Option | Values |
|---|---|
| Number of holes | fewer / standard / more |
| Cell size | uniform / follow the detail (smaller on thin and curved areas, same tube thickness) / follow the detail with more contrast |
| Tube thickness | 0.8 / 1 / 1.5 mm, the same whatever the size of the part (the number of cells follows from its area) |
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
bash web/build.sh                  # web version (WebAssembly) in web/dist
```

## License

GPL-3.0-or-later. You may use, study, modify and redistribute this program;
if you distribute a modified version, it must also be GPL and come with its
source code. See [LICENSE](LICENSE).
