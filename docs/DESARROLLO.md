# MallaVoronoi: desarrollo

## Arquitectura

Un binario Rust que hace dos cosas: aplicacion web local (servidor en
`127.0.0.1` con el frontend embebido) y linea de comandos. Ambas usan el mismo
proceso (`src/pipeline.rs`).

| Modulo | Que hace |
|---|---|
| `src/main.rs` | CLI: `serve` (por defecto), `tubes`, `stats`, `curves`, `info`, `convert` |
| `src/server.rs` | Servidor web (tiny_http): `/process`, `/preview/<id>`, `/download/<id>` |
| `src/pipeline.rs` | Proceso completo malla -> malla Voronoi, con `Options` |
| `src/presets.rs` | Valores de las opciones del formulario y por defecto |
| `src/io.rs` | Lectura/escritura STL, PLY, OBJ, OFF |
| `src/threemf.rs` | Lectura y escritura 3MF (ZIP/ZIP64 y XML propios) |
| `src/mesh.rs` | Malla indexada: area, volumen, aristas, soldado, subdivision |
| `src/sampling.rs` | Semillas sobre la superficie + relajacion de Lloyd |
| `src/voronoi.rs` | Celdas Voronoi sobre la malla -> curvas |
| `src/tubes.rs` | Campo de distancia, marching tetrahedra, proyeccion, acabado |
| `src/smooth.rs` | Suavizado Taubin y Laplaciano |
| `src/decimate.rs` | Reduccion de caras por error cuadratico |
| `src/stats.rs` | Metricas: grosor, agujeros, anillos de corte |
| `src/kdtree.rs`, `src/rng.rs` | KD-tree y generador aleatorio reproducible |
| `build.rs` | Mete `static/` dentro del binario |
| `static/` | Frontend: `index.html`, `app.js`, `viewer.js` (visor WebGL2 propio), `i18n.js` (textos ES/EN) |

Dependencias: `rayon` (paralelismo), `tiny_http` (servidor), `miniz_oxide`
(deflate). Todo Rust puro: compila igual en Windows, macOS y Linux.

## Idiomas

- Web en espanol e ingles: cada texto lleva `data-i18n="clave"` y sus dos
  versiones estan en `static/i18n.js`. Idioma: `?lang=` > eleccion guardada >
  idioma del navegador. Numeros con coma decimal en espanol y punto en ingles.
- El servidor responde los errores en el idioma del campo `lang` del
  formulario (o `?lang=`, o Accept-Language). Los detalles del motor estan en
  espanol; los habituales se traducen en `Lang::detail` (`src/server.rs`).
- La CLI y la documentacion tecnica estan en espanol; `README.en.md` en ingles.

## Pipeline

1. **Cargar y subdividir** hasta que la arista media sea ~1/6 del lado de celda.
2. **Semillas**: muestreo uniforme por area con distancia minima (Poisson
   aproximado) + 5 iteraciones de Lloyd. RNG con semilla fija: mismo
   resultado en cualquier ordenador.
3. **Curvas Voronoi**: cada vertice pertenece a la celda de su semilla mas
   cercana; las caras con 3 celdas distintas son vertices Voronoi; cada par de
   celdas vecinas da una curva (con el centroide de su frontera como punto
   intermedio).
4. **Tubos**: campo de distancia con signo a los segmentos de las curvas en una
   rejilla dispersa (bloques de 8^3 voxels, voxel = 0,3 r), extraido con
   marching tetrahedra.
5. **Acabado**: proyeccion de los vertices a la superficie exacta + Taubin
   (3 rondas), suavizado organico (Laplaciano, 40 pasadas) y reduccion de caras
   (por defecto hasta 2M).

## Decisiones tecnicas

- **Distancia a segmentos, no a puntos.** La distancia a puntos da formas de
  "gotas"; a segmentos da tubos de seccion circular.
- **Rejilla dispersa.** Una rejilla densa no cabe en memoria a la resolucion
  necesaria. Cada punto de la rejilla se evalua con la lista de segmentos de su
  bloque, asi su valor es identico desde cualquier bloque vecino: sin grietas.
- **Marching tetrahedra, no marching cubes.** Marching cubes tiene casos
  ambiguos que pueden dejar agujeros; tetrahedra siempre da malla cerrada.
- **Minimo exacto dentro de cada curva.** Un minimo suave dentro de una misma
  polilinea deja bultos en los codos.
- **Uniones por angulo.** El minimo suave clasico entre curvas hincha donde las
  superficies coinciden (los extremos de 3 curvas que se unen son esferas
  superpuestas) y deja una bola en cada union. Solo se mezcla donde las normales
  difieren 60 grados o mas (la axila). Ancho del redondeo: 2 r (1 r da agujeros
  poligonales; 3 r, membranas).
- **Proyeccion a la superficie exacta.** La interpolacion lineal deja un patron
  de "escamas" de baja frecuencia que el suavizado no quita ni con 80 pasadas.
  Se proyecta cada vertice con pasos de Newton usando la normal del campo.
- **Suavizado organico.** La geometria exacta de capsulas se ve "mecanica" en
  codos y uniones; un Laplaciano fuerte la redondea (y adelgaza: el radio por
  defecto lo compensa). `--organic 0` deja la geometria exacta.
- **Reduccion por pasadas.** Con un monticulo de prioridad tardaba 24 s; por
  pasadas con umbral de coste y recorriendo la memoria en orden, 1,4 s.
- **Conectividad calculada una vez.** Recalcularla en cada pasada de suavizado
  disparaba el tiempo con muchas celdas (29 s -> 5 s).
- **3MF sin soldar vertices.** Ya viene indexado; soldar pegaria objetos que se
  tocan y quitar caras de area cero abriria agujeros.

## Varias piezas

Cada pieza conexa se procesa por separado y en su sitio (`pipeline::run`):
celdas y objetivo de caras repartidos por area; piezas con menos de 12 celdas
se dejan sin tocar; en 3MF sale un objeto por pieza. Al leer 3MF se ignoran
modificadores y volumenes negativos (Bambu/Orca: `model_settings.config`;
PrusaSlicer: `Slic3r_PE_model.config`). La subdivision parte ademas las aristas
largas (mallas de CAD con triangulos muy desiguales).

## Metricas y calibracion

`mallavoronoi stats <malla> --rings`:

- **Grosor** = 4V/A (en un tubo V = pi r^2 L, A = 2 pi r L).
- **Agujeros** = genero de la superficie (Euler).
- **Anillos** (cilindro con eje Z): cortes entre el 25 y el 75% de la altura;
  agujeros por anillo, hueco medio y CV del hueco (menor = mas uniforme).

Cilindro de prueba con las opciones estandar (`tests/calibracion.rs`):
grosor 1,04 mm, ~34 agujeros por anillo, hueco medio ~3,05 mm, CV ~0,34,
~7 s, 2M caras, cerrado y de una pieza.

## Tests

```bash
cargo test --release                 # rapidos
cargo test --release -- --ignored    # calibracion (~10 s)
```

`tests/fixtures/cilindro.stl` es el unico modelo del repositorio. El test de
malla grande busca un escaneado fuera del repo (variable `MALLAVORONOI_MODELOS`)
y se salta si no esta.

## Plataformas

- **Windows sin Visual Studio**: usar el toolchain GNU de Rust (trae su propio
  linker; Visual Studio Build Tools ocupa ~5 GB):
  ```powershell
  winget install --id Rustlang.Rustup -e
  # abrir terminal nueva
  rustup set default-host x86_64-pc-windows-gnu
  rustup toolchain uninstall stable-x86_64-pc-windows-msvc
  cargo build --release   # instala la version de rust-toolchain.toml
  ```
  Sin `set default-host`, rustup instala MSVC y el enlazado falla con "you may
  need to install Visual Studio build tools".
- **macOS / Linux**: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`.
- **macOS**: sin firma de Apple sale el aviso de "desarrollador no
  identificado"; se abre con clic derecho > Abrir.

## Compilacion automatica y releases

`.github/workflows/compilar.yml`:

- En cada push a `main` y en cada pull request: formato, clippy (sin avisos),
  tests y calibracion en Linux, y compilacion de los tres sistemas (los
  ejecutables quedan como artefactos de la ejecucion durante 14 dias).
- Al subir una etiqueta `vX.Y.Z`: ademas crea la release con
  `mallavoronoi-windows-x64.exe`, `mallavoronoi-macos.zip` (binario universal
  Intel + Apple Silicon) y `mallavoronoi-linux-x64.tar.gz` (estatico, musl).
  Las notas salen de `.github/notas-release.md`.
- Enlaces fijos a la ultima version (para la web):
  `https://github.com/norbertut/mallavoronoi/releases/latest/download/<fichero>`.

Publicar una version:

```bash
# 1. Subir la version en Cargo.toml (p. ej. 0.2.0) y hacer commit + push a main
# 2. Esperar a que el flujo de main termine en verde (pestana Actions)
git tag v0.2.0
git push origin v0.2.0      # la etiqueta debe coincidir con Cargo.toml
```

Los ejecutables no estan firmados: Windows muestra SmartScreen la primera vez y
macOS pide clic derecho > Abrir. Firmarlos requiere certificados de pago
(Apple Developer ~99 EUR/ano; firma de codigo Windows, aparte).

## Hoja de ruta

- [ ] **Releases**: GitHub Actions compila Windows, Linux y macOS (Intel y
      Apple Silicon) y publica los ejecutables en cada version.
- [ ] **Version web (WASM)**: compilar el motor a WebAssembly para usarlo en el
      navegador sin descargar nada (mas lento y con limite de memoria: valorar
      ocultar "sin reducir").
- [ ] **Publicacion web**: Cloudflare Pages en un subdominio
      (p. ej. `mallavoronoi.norbertrovira.com`) con las cabeceras COOP/COEP para
      usar varios nucleos; enlazado desde `norbertrovira.com/MallaVoronoi`
      (enlace, no iframe: dentro de un iframe se pierden esas cabeceras).
- [ ] Validar el 3MF exportado abriendolo en un slicer.
- [ ] Fuentes de la marca embebidas (ahora vienen de Google Fonts; sin internet
      se usan las del sistema).
