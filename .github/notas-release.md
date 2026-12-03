Convierte piezas 3D en mallas Voronoi listas para imprimir. Todo se procesa en tu ordenador.
*Turns 3D parts into print-ready Voronoi meshes. Everything runs on your computer.*

## Novedades en v0.1.5 / What's new

- **Fuentes incluidas**: la aplicación ya no descarga tipos de letra de internet; se ve igual sin conexión.
- **Versión web con varios núcleos**: en navegadores que lo permiten va unas 2 veces más rápida, con el mismo resultado.
- **Newsletter**: un apartado con enlace para apuntarse (se abre en el navegador; la aplicación no envía nada).
- *Bundled fonts: the app no longer downloads typefaces from the internet and looks the same offline.*
- *Multi-core web version: about 2 times faster in browsers that allow it, with the same result.*
- *Newsletter: a section with a sign-up link (it opens in your browser; the app sends nothing).*

## Novedades en v0.1.4

- **Celdas según el detalle con tope**: la celda grande ya no crece sin límite; en piezas pequeñas con «más contraste» no salen agujeros enormes. Si se llega al máximo de celdas, crecen los agujeros y el tubo mantiene su grosor.
- **Bases planas limpias**: desaparecen las rayas y bultos que salían en caras planas (por ejemplo, la base de una figura).
- **Zonas finas** (orejas, aletas): el canto queda perfilado por un tubo, sin pinchos ni salientes.
- **Sin tubos acabados en el aire.**
- *Detail-based cells with a size cap: no huge holes on small parts with "more contrast". If the cell limit is reached, holes grow and the tube keeps its thickness.*
- *Clean flat faces: no more stripes and bumps on flat bases.*
- *Thin areas (ears, fins): the edge is outlined by a tube, with no spikes.*
- *No dangling tube ends.*

## Descarga / Download

| Sistema / System | Fichero / File |
|---|---|
| Windows 10/11 (64 bits) | `mallavoronoi-windows-x64.exe` |
| macOS (Intel y Apple Silicon) | `mallavoronoi-macos.zip` |
| Linux (64 bits) | `mallavoronoi-linux-x64.tar.gz` |

## Cómo abrirlo

- **Windows**: doble clic en el `.exe`. Como no está firmado, Windows puede mostrar
  "Windows protegió su PC": pulsa *Más información* > *Ejecutar de todas formas*.
- **macOS**: descomprime el `.zip` y abre `mallavoronoi` con **clic derecho > Abrir**
  (la primera vez; macOS avisa porque no está firmado por Apple).
- **Linux**: `tar xzf mallavoronoi-linux-x64.tar.gz && ./mallavoronoi`

### Qué pasa al abrirlo

Se abren **dos cosas**:

1. Una **ventana de terminal** (la ventana negra del programa). Es el motor:
   **no la cierres mientras uses la aplicación**.
2. Una **pestaña en tu navegador** con la aplicación (`http://localhost:5000`).
   Todo se procesa en tu ordenador; no hace falta conexión.

**Para salir, cierra las dos**: la pestaña del navegador y la ventana de terminal.

## How to open it

- **Windows**: double-click the `.exe`. It is not signed, so Windows may show
  "Windows protected your PC": click *More info* > *Run anyway*.
- **macOS**: unzip and open `mallavoronoi` with **right-click > Open**
  (first time only; macOS warns because it is not signed by Apple).
- **Linux**: `tar xzf mallavoronoi-linux-x64.tar.gz && ./mallavoronoi`

### What happens when you open it

**Two things** open:

1. A **terminal window** (the program's black window). It is the engine:
   **keep it open while you use the app**.
2. A **tab in your browser** with the app (`http://localhost:5000`).
   Everything runs on your computer; no connection needed.

**To quit, close both**: the browser tab and the terminal window.

---

Más información / More info: https://norbertrovira.com/MallaVoronoi · Licencia GPL-3.0-or-later.
