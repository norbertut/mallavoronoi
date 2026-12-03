# MallaVoronoi: desarrollo

## Arquitectura

Un binario Rust que hace dos cosas: aplicación web local (servidor en
`127.0.0.1` con el frontend embebido) y línea de comandos. Ambas usan el mismo
proceso (`src/pipeline.rs`).

| Módulo | Qué hace |
|---|---|
| `src/main.rs` | CLI: `serve` (por defecto), `tubes`, `stats`, `curves`, `info`, `convert` |
| `src/server.rs` | Servidor web (tiny_http): `/process`, `/preview/<id>`, `/download/<id>` |
| `src/pipeline.rs` | Proceso completo malla -> malla Voronoi, con `Options` |
| `src/presets.rs` | Valores de las opciones del formulario y por defecto |
| `src/io.rs` | Lectura/escritura STL, PLY, OBJ, OFF |
| `src/threemf.rs` | Lectura y escritura 3MF (ZIP/ZIP64 y XML propios) |
| `src/mesh.rs` | Malla indexada: área, volumen, aristas, soldado, subdivisión |
| `src/sampling.rs` | Semillas sobre la superficie + relajación de Lloyd |
| `src/voronoi.rs` | Celdas Voronoi sobre la malla -> curvas |
| `src/tubes.rs` | Campo de distancia, marching tetrahedra, proyección, acabado |
| `src/smooth.rs` | Suavizado Taubin y Laplaciano |
| `src/decimate.rs` | Reducción de caras por error cuadrático |
| `src/stats.rs` | Métricas: grosor, agujeros, anillos de corte |
| `src/kdtree.rs`, `src/rng.rs` | KD-tree y generador aleatorio reproducible |
| `src/lang.rs`, `src/clock.rs` | Mensajes ES/EN y cronómetro (también compilan para el navegador) |
| `wasm/` | Versión web: el motor como módulo WebAssembly (interfaz mínima, sin wasm-bindgen) |
| `web/` | `build.sh` monta la web estática en `web/dist`; `_headers` para Cloudflare Pages |
| `build.rs` | Mete `static/` dentro del binario |
| `static/` | Frontend: `index.html`, `app.js`, `viewer.js` (visor WebGL2 propio), `i18n.js` (textos ES/EN) |

Dependencias: `rayon` (paralelismo), `tiny_http` (servidor), `miniz_oxide`
(deflate). Todo Rust puro: compila igual en Windows, macOS y Linux.

## Versión web (WebAssembly)

La misma página funciona de dos formas, según `<meta name="mv-backend">` en
`static/index.html`:

- `server` (por defecto): aplicación de escritorio; procesa el servidor local.
- `wasm`: versión web; procesa el navegador con el motor compilado a
  WebAssembly (`wasm/`), en un Web Worker (`static/worker.js`) para que la
  página no se congele. El fichero no sale del ordenador del usuario.

`bash web/build.sh` compila `wasm/` dos veces y monta `web/dist` (unos 2 MB):
`index.html` en modo `wasm`, `static/` (con las fuentes) y los dos motores:

- `static/mallavoronoi-mt.wasm` (`--target wasm32-wasip1-threads`, Rust
  estable): varios núcleos. Necesita memoria compartida (`SharedArrayBuffer`),
  que el navegador solo da si la página llega con las cabeceras COOP/COEP
  (`web/_headers`; por eso todo lo que carga la página es del mismo dominio).
  `static/worker.js` da las pocas funciones WASI que usa la biblioteca
  estándar (reloj, aleatorios, `fd_write` para los pánicos) y `thread-spawn`:
  cada hilo de rayon es otro Web Worker con el mismo módulo y la misma
  memoria. Los workers de los hilos se crean antes de procesar (mientras el
  motor trabaja, su worker está bloqueado y no podría crearlos), y el módulo
  del hilo principal se instancia el primero: el primero en cargarse
  inicializa la memoria y es el único que apunta su TLS al bloque estático
  (si no, rayon falla con «cannot access a Thread Local Storage value»).
  Memoria de hasta 4 GB (`.cargo/config.toml`).
- `static/mallavoronoi.wasm` (`--target wasm32-unknown-unknown`): un núcleo,
  sin requisitos. Se usa si el otro no se puede cargar.

Para probarla en local con las cabeceras: `python web/servir.py` (puerto 5006).
`?hilos=N` en la dirección fija el número de hilos (1 = motor de un núcleo).

Interfaz del módulo (`wasm/src/lib.rs`): `mv_alloc` / `mv_free`, `mv_process`
(fichero + opciones `clave=valor&...` con las mismas claves que el formulario),
`mv_result_ptr` / `mv_result_len` (0 fichero, 1 vista previa, 2 JSON o error)
y, solo en el de varios núcleos, `mv_init_threads(n)`. Si un hilo falla, el
hilo principal se queda esperando: el hilo avisa a la página por un
`BroadcastChannel` y la página termina el worker.

Diferencias con la aplicación:

- Hasta 4 hilos: el cilindro estándar tarda ~14-17 s (un núcleo, ~32 s; la
  aplicación, ~9 s con 16 hilos). Con más hilos va más lento (8: ~15-19 s;
  16: ~18-25 s): se estorban, probablemente en el reservador de memoria de
  wasi-libc, que tiene un solo cerrojo. El resultado es idéntico byte a byte
  con 1, 4 y 16 hilos, y la memoria apenas cambia (~1 GB).
- Memoria: ~1,05 GB con las opciones estándar y ~1,45 GB con «más agujeros»
  (antes 1,8 y 2,5 GB). El tamaño del archivo de entrada apenas cuenta: la
  malla intermedia (~6,7M de caras) depende del número de celdas. Aunque
  wasm32 admite 4 GB, según el navegador y la RAM del equipo puede fallar a
  partir de ~2 GB. El pico está en la primera pasada de la reducción
  (`decimate.rs`): se guardan solo los candidatos bajo el umbral (como
  pareja de vértices) y cada estructura se libera en cuanto deja de hacer
  falta. La web oculta "Sin reducir".
- La página avisa de que es más lenta y enlaza a la descarga de la aplicación.

### Publicación en Cloudflare Pages

- Proyecto `mallavoronoi` (`https://mallavoronoi.pages.dev`), dominio
  `mallavoronoi.norbertrovira.com`. Lo publica el trabajo `publicar-web` de
  GitHub Actions en cada push a `main`.
- Secretos del repositorio: `CLOUDFLARE_API_TOKEN` (clave de Cloudflare con
  solo "Cloudflare Pages: Edit", sin caducidad ni filtro de IP) y
  `CLOUDFLARE_ACCOUNT_ID`. Si la clave se revoca o se pierde: crear otra igual
  en dash.cloudflare.com > My Profile > API Tokens y sustituir el secreto.

## Idiomas

- Web en español e inglés: cada texto lleva `data-i18n="clave"` y sus dos
  versiones están en `static/i18n.js`. Idioma: `?lang=` > elección guardada >
  idioma del navegador. Números con coma decimal en español y punto en inglés.
- El servidor responde los errores en el idioma del campo `lang` del
  formulario (o `?lang=`, o Accept-Language). Los detalles del motor están en
  español; los habituales se traducen en `Lang::detail` (`src/server.rs`).
- La CLI y la documentación técnica están en español; `README.en.md` en inglés.

## Pipeline

1. **Cargar y subdividir** hasta que la arista media sea ~1/6 del lado de celda.
   Después se parten las aristas que siguen siendo largas, de la más larga a
   la más corta (si se llega al tope de caras, las zonas planas no se quedan
   sin partir). Tras cada paso se giran las aristas entre triángulos
   coplanarios hasta cumplir Delaunay: las caras planas de muchos STL son un
   abanico de triángulos aguja y, sin este giro, las fronteras Voronoi salían
   en zigzag (rayas y bultos en la base plana de un perro tumbado).
2. **Semillas**: muestreo uniforme por área con distancia mínima (Poisson
   aproximado) + 5 iteraciones de Lloyd. RNG con semilla fija: mismo
   resultado en cualquier ordenador.
3. **Curvas Voronoi**: cada vértice pertenece a la celda de su semilla más
   cercana; las caras con 3 celdas distintas son vértices Voronoi; cada par de
   celdas vecinas da una curva (con el centroide de su frontera como punto
   intermedio). Solo cuentan las semillas cuya normal no sea casi opuesta a
   la del vértice (más de 120°): en una lámina fina, como una oreja, la cara
   de delante y la de detrás tienen celdas distintas y la frontera cae en el
   canto, que queda perfilado por un tubo. Antes las celdas cruzaban el canto,
   lo mordían y el tubo que lo cruzaba quedaba como un saliente. Cada celda
   queda además de una sola pieza: los trozos sueltos (islas que salían en
   zonas finas, con contornos que quedaban como lazos colgando o pinchos) y
   las celdas de menos de 2 diámetros² pasan a las celdas vecinas. Al final se quitan las curvas
   con un extremo suelto (que no toca otra curva de una celda común ni el
   borde de la malla): serían tubos acabados en el aire.
4. **Tubos**: campo de distancia con signo a los segmentos de las curvas en una
   rejilla dispersa (bloques de 8^3 voxels, voxel = 0,3 r), extraido con
   marching tetrahedra.
5. **Acabado**: proyección de los vértices a la superficie exacta + Taubin
   (3 rondas), suavizado orgánico (Laplaciano, 40 pasadas) y reducción de caras
   (por defecto hasta 2M).

## Decisiones técnicas

- **Distancia a segmentos, no a puntos.** La distancia a puntos da formas de
  "gotas"; a segmentos da tubos de sección circular.
- **Rejilla dispersa.** Una rejilla densa no cabe en memoria a la resolución
  necesaria. Cada punto de la rejilla se evalua con la lista de segmentos de su
  bloque, así su valor es identico desde cualquier bloque vecino: sin grietas.
- **Marching tetrahedra, no marching cubes.** Marching cubes tiene casos
  ambiguos que pueden dejar agujeros; tetrahedra siempre da malla cerrada.
- **Mínimo exacto dentro de cada curva.** Un mínimo suave dentro de una misma
  polilinea deja bultos en los codos.
- **Uniones por ángulo.** El mínimo suave clásico entre curvas hincha donde las
  superficies coinciden (los extremos de 3 curvas que se unen son esferas
  superpuestas) y deja una bola en cada unión. Solo se mezcla donde las normales
  difieren 60 grados o más (la axila). Ancho del redondeo: 2 r (1 r da agujeros
  poligonales; 3 r, membranas).
- **Proyección a la superficie exacta.** La interpolación lineal deja un patron
  de "escamas" de baja frecuencia que el suavizado no quita ni con 80 pasadas.
  Se proyecta cada vértice con pasos de Newton usando la normal del campo.
- **Suavizado orgánico.** La geometría exacta de cápsulas se ve "mecánica" en
  codos y uniones; un Laplaciano fuerte la redondea (y adelgaza: el radio por
  defecto lo compensa). `--organic 0` deja la geometría exacta.
- **Reducción por pasadas.** Con un montículo de prioridad tardaba 24 s; por
  pasadas con umbral de coste y recorriendo la memoria en orden, 1,4 s.
- **Conectividad calculada una vez.** Recalcularla en cada pasada de suavizado
  disparaba el tiempo con muchas celdas (29 s -> 5 s).
- **3MF sin soldar vértices.** Ya viene indexado; soldar pegaría objetos que se
  tocan y quitar caras de área cero abriria agujeros.

## Celdas según el detalle (`adaptive.rs`)

Opción «Tamaño de las celdas: según el detalle» (`cellSize=adaptive`,
`--adaptive` en la CLI). Celdas pequeñas en zonas finas y curvas, grandes en
las lisas, con el **mismo grosor de tubo** en toda la pieza.

1. **Mapa de detalle**: rejilla de media celda; en cada casilla se suman las
   normales (ponderadas por área) de un entorno de unas 1,5 celdas.
   Detalle = 1 − |suma| / área. Detecta a la vez curvatura, piezas finas
   (patas, orejas) y paredes delgadas (las dos caras se anulan), sin lanzar
   rayos. Se suaviza dos pasadas y se satura en 0,35.
   Esa escala diluye el relieve pequeño de una cara (ojos, nariz, dientes)
   en la superficie que lo rodea, así que se mide también a escala fina:
   casillas de un cuarto de celda, ángulo medio de dispersión de las normales
   (en vez de 1 − cos, que apenas responde a curvaturas moderadas), una
   pasada de suavizado y saturación en 0,28. Manda el mayor de los dos.
2. **Lado absoluto por cara**, ligado al tubo: de la celda mínima (3
   diámetros, `MIN_DIAMETERS`; más pequeña el agujero se tapa) con detalle
   máximo a la celda máxima (2 veces la estándar, `DEFAULT_MAX`; 3 con «más
   contraste», `cellSize=adaptive_strong`) en zona lisa, interpolando en
   escala logarítmica.
3. **Número de celdas**: sale de esos lados (suma de área / lado²), no es
   fijo. Antes se repartía un número fijo y, con la celda mínima limitada,
   todo el contraste agrandaba las grandes: en una pieza de 11 cm con «más
   contraste» salían agujeros de 2–3 cm. Si se pasa del tope de celdas,
   todas crecen por igual.
4. **Semillas** con densidad 1/lado² (radio de rechazo variable) y Lloyd
   ponderado por 1/lado⁴ (la densidad que en una teselación centroidal da
   ese lado).
5. **Malla**: se subdivide para la celda mínima; los puntos de cada curva van
   cada `lado_mínimo / 6`.
6. **Grosor**: el elegido en mm (o el de las celdas uniformes en la CLI sin
   `--tube`), igual en toda la pieza.

Probado con el perro tumbado a 11 y 45 cm (renders en las notas privadas):
sin zonas macizas y sin agujeros enormes en los costados.

## Grosor del tubo en mm

Para impresión 3D el grosor es lo que importa, así que el formulario lo pide
en mm (0,8 / 1 / 1,5) y el número de celdas sale del área de la pieza:
lado de celda estándar = `diámetro / (2 × radius_frac)` ≈ 4,7 diámetros (la
proporción calibrada con el cilindro de 5 cm, que sigue dando ~640 celdas y
~1,05 mm). «Menos / más agujeros» multiplica ese lado con las mismas
proporciones de antes (372 : 641 : 894 celdas). En la CLI: `--tube D`.

Topes (`pipeline::MAX_CELLS` = 15 000 en la aplicación, `WEB_MAX_CELLS` =
1200 en la web): la memoria crece ~1 GB por cada 1000 celdas (6,6 GB con
6450). Si se llega al tope, el tubo mantiene su grosor, los agujeros salen
más grandes y la página lo avisa.
El tope de la aplicación también protege de modelos en metros o pulgadas.

## Varias piezas

Cada pieza conexa se procesa por separado y en su sitio (`pipeline::run`):
celdas y objetivo de caras repartidos por área; piezas con menos de 12 celdas
se dejan sin tocar; en 3MF sale un objeto por pieza. Al leer 3MF se ignoran
modificadores y volúmenes negativos (Bambu/Orca: `model_settings.config`;
PrusaSlicer: `Slic3r_PE_model.config`). La subdivisión parte además las aristas
largas (mallas de CAD con triángulos muy desiguales).

## Métricas y calibración

`mallavoronoi stats <malla> --rings`:

- **Grosor** = 4V/A (en un tubo V = pi r^2 L, A = 2 pi r L).
- **Agujeros** = género de la superficie (Euler).
- **Anillos** (cilindro con eje Z): cortes entre el 25 y el 75% de la altura;
  agujeros por anillo, hueco medio y CV del hueco (menor = más uniforme).

Cilindro de prueba con las opciones estándar (`tests/calibracion.rs`):
grosor 1,04 mm, ~34 agujeros por anillo, hueco medio ~3,05 mm, CV ~0,34,
~7 s, 2M caras, cerrado y de una pieza.

## Tests

```bash
cargo test --release                 # rápidos
cargo test --release -- --ignored    # calibración (~10 s)
```

`tests/fixtures/cilindro.stl` es el único modelo del repositorio. El test de
malla grande busca un escaneado fuera del repo (variable `MALLAVORONOI_MODELOS`)
y se salta si no está.

## Plataformas

- **Windows sin Visual Studio**: usar el toolchain GNU de Rust (trae su propio
  linker; Visual Studio Build Tools ocupa ~5 GB):
  ```powershell
  winget install --id Rustlang.Rustup -e
  # abrir terminal nueva
  rustup set default-host x86_64-pc-windows-gnu
  rustup toolchain uninstall stable-x86_64-pc-windows-msvc
  cargo build --release   # instala la versión de rust-toolchain.toml
  ```
  Sin `set default-host`, rustup instala MSVC y el enlazado falla con "you may
  need to install Visual Studio build tools".
- **macOS / Linux**: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`.
- **macOS**: sin firma de Apple sale el aviso de "desarrollador no
  identificado"; se abre con clic derecho > Abrir.

## Compilación automática y releases

`.github/workflows/compilar.yml`:

- En cada push a `main` y en cada pull request: formato, clippy (sin avisos),
  tests y calibración en Linux, y compilación de los tres sistemas (los
  ejecutables quedan como artefactos de la ejecución durante 14 días).
- Al subir una etiqueta `vX.Y.Z`: además crea la release con
  `mallavoronoi-windows-x64.exe`, `mallavoronoi-macos.zip` (binario universal
  Intel + Apple Silicon) y `mallavoronoi-linux-x64.tar.gz` (estático, musl).
  Las notas salen de `.github/notas-release.md`.
- Enlaces fijos a la última versión (para la web):
  `https://github.com/norbertut/mallavoronoi/releases/latest/download/<fichero>`.

Publicar una versión:

```bash
# 1. Subir la versión en Cargo.toml (p. ej. 0.2.0) y hacer commit + push a main
# 2. Esperar a que el flujo de main termine en verde (pestaña Actions)
git tag v0.2.0
git push origin v0.2.0      # la etiqueta debe coincidir con Cargo.toml
```

Los ejecutables no están firmados: Windows muestra SmartScreen la primera vez y
macOS pide clic derecho > Abrir. Firmarlos requiere certificados de pago
(Apple Developer ~99 EUR/año; firma de código Windows, aparte).

## Hoja de ruta

- [x] **Releases**: GitHub Actions compila Windows, Linux y macOS (Intel y
      Apple Silicon) y publica los ejecutables en cada versión (v0.1.0, v0.1.1).
- [x] **Versión web (WASM)**: `wasm/` + `static/worker.js` + `web/build.sh`.
      Probada en local: cilindro en ~36 s con un núcleo, misma malla que la
      aplicación. GitHub Actions monta `web/dist` en cada cambio (artefacto
      `mallavoronoi-web`).
- [x] **Varios núcleos en la web**: `wasm32-wasip1-threads` (Rust estable),
      Web Workers con memoria compartida y cabeceras COOP/COEP. Hasta 4 hilos,
      unas 2 veces más rápida.
- [ ] Que la web aproveche más de 4 hilos (probar otro reservador de memoria
      con cachés por hilo).
- [x] **Publicación web** en `https://mallavoronoi.norbertrovira.com`
      (Cloudflare Pages, proyecto `mallavoronoi`; CNAME en la zona DNS de OVH
      `mallavoronoi` -> `mallavoronoi.pages.dev.`). Se actualiza sola en cada
      push a `main`. Enlazar desde `norbertrovira.com/MallaVoronoi` (enlace,
      no iframe).
- [x] Validar el 3MF exportado: Norbert lo ha abierto bien en 3D Builder y
      OrcaSlicer.
- [x] **Celdas según el detalle** (ver sección propia). Ajuste fino
      pendiente con más modelos.
- [x] **Tope a la celda grande en «según el detalle»**: tamaños absolutos
      ligados al tubo (ver la sección de celdas según el detalle).
- [x] Fuentes de la marca embebidas (woff2 en `static/fonts/`, dentro del
      ejecutable y de la web; sin depender de Google Fonts).
