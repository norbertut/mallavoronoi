Convierte piezas 3D en mallas Voronoi listas para imprimir. Todo se procesa en tu ordenador.
*Turns 3D parts into print-ready Voronoi meshes. Everything runs on your computer.*

## Novedades en v0.1.4 / What's new

- **Celdas según el detalle con tope**: la celda grande ya no crece sin límite; en piezas pequeñas con «más contraste» no salen agujeros enormes. Si se llega al máximo de celdas, crecen los agujeros y el tubo mantiene su grosor.
- **Bases planas limpias**: desaparecen las rayas y bultos que salían en caras planas (por ejemplo, la base de una figura).
- **Zonas finas** (orejas, aletas): el canto queda perfilado por un tubo, sin pinchos ni salientes.
- **Sin tubos acabados en el aire.**
- *Detail-based cells with a size cap: no huge holes on small parts with "more contrast". If the cell limit is reached, holes grow and the tube keeps its thickness.*
- *Clean flat faces: no more stripes and bumps on flat bases.*
- *Thin areas (ears, fins): the edge is outlined by a tube, with no spikes.*
- *No dangling tube ends.*

## Novedades en v0.1.3

- **Grosor del tubo en mm** (0,8 / 1 / 1,5): el mismo sea cual sea el tamaño de la pieza; el número de celdas sale de su área. Las piezas grandes tienen muchas más celdas.
- **Celdas según el detalle**: más pequeñas en zonas finas y en el relieve (ojos, dientes), más grandes en las lisas, con el mismo grosor de tubo. Opción de más contraste.
- **Menos memoria** en la reducción de caras: la web ya no falla con archivos que antes la desbordaban.
- *Tube thickness in mm (0.8 / 1 / 1.5), the same whatever the part size; the number of cells follows from its area.*
- *Cells that follow the detail: smaller on thin areas and relief, larger on smooth ones, same tube thickness. More-contrast option.*
- *Lower memory use when reducing faces.*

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
