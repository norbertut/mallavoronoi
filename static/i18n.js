// Textos de la interfaz en espanol e ingles.
// Idioma: ?lang=es|en > eleccion guardada > idioma del navegador.
"use strict";

const I18N = (function () {
  const TEXT = {
    es: {
      title: "MallaVoronoi · Norbert Rovira",
      meta_desc: "MallaVoronoi: convierte tus piezas 3D en una malla Voronoi lista para imprimir. Todo se procesa en tu ordenador.",
      hero_eyebrow: "MallaVoronoi · Herramienta para impresión 3D",
      hero_title: "Convierte tu pieza en una malla Voronoi",
      hero_text: "Sube tu modelo, elige cuántos agujeros y qué grosor, previsualiza el resultado y descarga una malla cerrada, lista para imprimir. Todo se procesa en tu ordenador.",
      step1: "Sube tu modelo",
      drop_main: "Arrastra aquí tu archivo o haz clic para elegirlo",
      drop_formats: "STL, 3MF, OBJ, PLY u OFF",
      step2: "Ajusta",
      holes_label: "Número de agujeros",
      holes_less: "Menos agujeros",
      holes_standard: "Estándar",
      holes_more: "Más agujeros",
      thick_label: "Grosor de los tubos",
      thick_thin: "0,8 mm",
      thick_standard: "1 mm (estándar)",
      thick_thick: "1,5 mm",
      thick_hint: "El grosor es el mismo sea cual sea el tamaño de la pieza: una pieza grande tiene muchas más celdas que una pequeña.",
      cells_label: "Tamaño de las celdas",
      cells_uniform: "Uniforme",
      cells_adaptive: "Según el detalle",
      cells_adaptive_strong: "Según el detalle, más contraste",
      cells_hint: "Según el detalle: celdas más pequeñas en las zonas finas y curvas (orejas, patas, dedos) y más grandes en las lisas, con el mismo grosor de tubo. Con más contraste, el relieve (ojos, dientes) se marca más y las zonas lisas quedan muy abiertas.",
      finish_label: "Acabado",
      finish_organic: "Orgánico",
      finish_soft: "Suave",
      finish_exact: "Geométrico",
      finish_hint: "Orgánico redondea mucho uniones y codos; suave, solo un poco; geométrico deja los tubos rectos.",
      size_label: "Tamaño del archivo",
      size_small: "Pequeño (1 millón de caras)",
      size_normal: "Normal (2 millones de caras)",
      size_large: "Grande (4 millones de caras)",
      size_full: "Sin reducir",
      format_label: "Formato de salida",
      format_3mf: "3MF (comprimido, unas 4 veces más pequeño)",
      format_ply: "PLY (la mitad de tamaño)",
      step3: "Genera y previsualiza",
      btn_generate: "Generar malla Voronoi",
      btn_busy: "Generando…",
      preview: "Vista previa",
      viewer_help: "Arrastra para girar · rueda para acercar · doble clic para centrar",
      empty_big: "Aquí verás el resultado",
      empty_small: "Podrás girarlo y revisarlo antes de descargarlo.",
      busy_big: "Generando la malla…",
      busy_small: "Suele tardar entre 5 y 20 segundos.",
      busy_small_web: "En la versión web puede tardar uno o dos minutos.",
      inst_title_win: "Descargando para Windows. Así se abre:",
      inst_win_1: "Abre el archivo descargado, mallavoronoi-windows-x64.exe. No hace falta instalar nada.",
      inst_win_2: "Si Windows muestra «Windows protegió su PC», pulsa «Más información» y después «Ejecutar de todas formas». Avisa porque el programa no está firmado.",
      inst_title_mac: "Descargando para macOS. Así se abre:",
      inst_mac_1: "Descomprime mallavoronoi-macos.zip (doble clic).",
      inst_mac_2: "La primera vez, haz clic derecho sobre «mallavoronoi» y elige «Abrir» (dos veces). macOS avisa porque el programa no está firmado por Apple.",
      inst_title_linux: "Descargando para Linux. Así se abre:",
      inst_linux_1: "Descomprime el archivo: tar xzf mallavoronoi-linux-x64.tar.gz",
      inst_linux_2: "Ejecútalo desde una terminal: ./mallavoronoi",
      inst_common_3: "Se abrirán dos cosas: una ventana de terminal (la ventana negra del programa) y una pestaña en tu navegador con la aplicación. No cierres la ventana negra mientras la uses.",
      inst_common_4: "Para salir, cierra la pestaña del navegador y la ventana de terminal.",
      quit_note: "Para salir, cierra esta pestaña y la ventana del programa (la ventana negra).",
      examples_title: "Ejemplos",
      ex_duck: "Pato de goma",
      ex_dog: "Perro",
      ex_modes: "Tamaño de celda: uniforme, según el detalle y más contraste",
      ex_meta_modes: "De izquierda a derecha · 15 cm · tubo de 1 mm",
      ex_meta_duck: "Antes y después · 10,7 cm · opciones estándar",
      ex_meta_dog: "Antes y después · 15 cm · opciones estándar",
      ex_modified: "modificado con MallaVoronoi",
      banner_title: "¿Vas a usarla a menudo? Descarga la aplicación",
      banner_text: "Esta versión web funciona en tu navegador, pero es más lenta y genera como mucho 4 millones de caras. La aplicación es gratuita, más rápida, puede generar la malla a resolución completa y funciona sin conexión.",
      err_wasm_crash: "El navegador no ha podido terminar (posiblemente por falta de memoria). Prueba con «Menos agujeros», cierra otras pestañas o descarga la aplicación, que no tiene este límite.",
      nowebgl_big: "Tu navegador no puede mostrar la vista previa 3D",
      nowebgl_small: "Puedes descargar el resultado igualmente.",
      stat_size: "Medidas",
      stat_tube: "Grosor del tubo",
      stat_faces: "Caras",
      stat_time: "Tiempo",
      download: "Descargar {file} ({mb} MB)",
      pieces_n: "{n} piezas procesadas por separado.",
      untouched_1: "1 pieza demasiado pequeña para tener agujeros: se ha dejado igual.",
      capped_web: "Pieza grande para la versión web: se ha limitado a {cells} celdas, así que los agujeros salen más grandes de lo normal. La aplicación de escritorio admite muchas más.",
      capped_app: "Se ha llegado al máximo de {cells} celdas: los agujeros salen más grandes de lo normal. Comprueba que el modelo está en milímetros.",
      untouched_n: "{u} piezas demasiado pequeñas para tener agujeros: se han dejado igual.",
      newsletter_eyebrow: "Newsletter · Norbert Rovira",
      newsletter_title: "Sigue aprendiendo a diseñar tus propias piezas",
      newsletter_text: "En mi newsletter comparto consejos y recursos sobre Autodesk Fusion e impresión 3D.",
      newsletter_button: "Apuntarme a la newsletter",
      newsletter_note: "Se abre en otra pestaña. MallaVoronoi seguirá abierta.",
      how: "Cómo funciona",
      card1_t: "Tu modelo, tu formato",
      card1_p: "Acepta STL, 3MF (de Fusion, Bambu Studio, OrcaSlicer, PrusaSlicer o Cura), OBJ, PLY y OFF.",
      card2_t: "Malla lista para imprimir",
      card2_p: "El resultado es una sola pieza cerrada, con los agujeros repartidos de forma uniforme y uniones redondeadas.",
      card3_t: "Sin subir nada a internet",
      card3_p: "Todo se calcula en tu ordenador. Tus archivos no salen de él.",
      footer_tag: "Herramienta local para impresión 3D",
      err_no_file: "Elige primero un archivo 3D.",
      err_format: "Formato no soportado: .{ext}. Usa STL, 3MF, OBJ, PLY u OFF.",
      err_unexpected: "Respuesta inesperada del servidor.",
      err_process: "Error al procesar el archivo.",
      err_preview: "No se pudo cargar la vista previa.",
      err_connection: "No se pudo conectar con MallaVoronoi. ¿Sigue abierta la ventana del programa? Ábrelo de nuevo y vuelve a intentarlo."
    },
    en: {
      title: "MallaVoronoi · Norbert Rovira",
      meta_desc: "MallaVoronoi: turn your 3D parts into a print-ready Voronoi mesh. Everything runs on your computer.",
      hero_eyebrow: "MallaVoronoi · 3D printing tool",
      hero_title: "Turn your part into a Voronoi mesh",
      hero_text: "Upload your model, choose how many holes and how thick, preview the result and download a closed mesh, ready to print. Everything runs on your computer.",
      step1: "Upload your model",
      drop_main: "Drag your file here or click to choose it",
      drop_formats: "STL, 3MF, OBJ, PLY or OFF",
      step2: "Adjust",
      holes_label: "Number of holes",
      holes_less: "Fewer holes",
      holes_standard: "Standard",
      holes_more: "More holes",
      thick_label: "Tube thickness",
      thick_thin: "0.8 mm",
      thick_standard: "1 mm (standard)",
      thick_thick: "1.5 mm",
      thick_hint: "The thickness is the same whatever the size of the part: a large part gets many more cells than a small one.",
      cells_label: "Cell size",
      cells_uniform: "Uniform",
      cells_adaptive: "Follow the detail",
      cells_adaptive_strong: "Follow the detail, more contrast",
      cells_hint: "Follow the detail: smaller cells on thin and curved areas (ears, legs, fingers) and larger ones on smooth areas, with the same tube thickness. With more contrast, relief (eyes, teeth) stands out more and smooth areas become very open.",
      finish_label: "Finish",
      finish_organic: "Organic",
      finish_soft: "Soft",
      finish_exact: "Geometric",
      finish_hint: "Organic strongly rounds joints and bends; soft, only slightly; geometric keeps the tubes straight.",
      size_label: "File size",
      size_small: "Small (1 million faces)",
      size_normal: "Normal (2 million faces)",
      size_large: "Large (4 million faces)",
      size_full: "Full resolution",
      format_label: "Output format",
      format_3mf: "3MF (compressed, about 4 times smaller)",
      format_ply: "PLY (half the size)",
      step3: "Generate and preview",
      btn_generate: "Generate Voronoi mesh",
      btn_busy: "Generating…",
      preview: "Preview",
      viewer_help: "Drag to rotate · scroll to zoom · double-click to reset",
      empty_big: "Your result will appear here",
      empty_small: "You can rotate it and check it before downloading.",
      busy_big: "Generating the mesh…",
      busy_small: "It usually takes 5 to 20 seconds.",
      busy_small_web: "In the web version it can take a minute or two.",
      inst_title_win: "Downloading for Windows. To open it:",
      inst_win_1: "Open the downloaded file, mallavoronoi-windows-x64.exe. Nothing to install.",
      inst_win_2: "If Windows shows «Windows protected your PC», click «More info» and then «Run anyway». It warns you because the program is not signed.",
      inst_title_mac: "Downloading for macOS. To open it:",
      inst_mac_1: "Unzip mallavoronoi-macos.zip (double-click).",
      inst_mac_2: "The first time, right-click «mallavoronoi» and choose «Open» (twice). macOS warns you because the program is not signed by Apple.",
      inst_title_linux: "Downloading for Linux. To open it:",
      inst_linux_1: "Extract the file: tar xzf mallavoronoi-linux-x64.tar.gz",
      inst_linux_2: "Run it from a terminal: ./mallavoronoi",
      inst_common_3: "Two things will open: a terminal window (the program's black window) and a tab in your browser with the app. Keep the black window open while you use it.",
      inst_common_4: "To quit, close the browser tab and the terminal window.",
      quit_note: "To quit, close this tab and the program window (the black window).",
      examples_title: "Examples",
      ex_duck: "Rubber duck",
      ex_dog: "Dog",
      ex_modes: "Cell size: uniform, follow the detail and more contrast",
      ex_meta_modes: "Left to right · 15 cm · 1 mm tube",
      ex_meta_duck: "Before and after · 10.7 cm · standard options",
      ex_meta_dog: "Before and after · 15 cm · standard options",
      ex_modified: "modified with MallaVoronoi",
      banner_title: "Using it often? Download the app",
      banner_text: "This web version runs in your browser, but it is slower and makes at most 4 million faces. The app is free, faster, can make the mesh at full resolution and works offline.",
      err_wasm_crash: "The browser could not finish (probably out of memory). Try «Fewer holes», close other tabs or download the app, which has no such limit.",
      nowebgl_big: "Your browser can't show the 3D preview",
      nowebgl_small: "You can still download the result.",
      stat_size: "Size",
      stat_tube: "Tube thickness",
      stat_faces: "Faces",
      stat_time: "Time",
      download: "Download {file} ({mb} MB)",
      pieces_n: "{n} parts processed separately.",
      untouched_1: "1 part too small for holes: left unchanged.",
      capped_web: "Large part for the web version: limited to {cells} cells, so the holes are larger than usual. The desktop app allows many more.",
      capped_app: "The maximum of {cells} cells was reached: the holes are larger than usual. Check that the model is in millimetres.",
      untouched_n: "{u} parts too small for holes: left unchanged.",
      newsletter_eyebrow: "Newsletter · Norbert Rovira",
      newsletter_title: "Keep learning to design your own parts",
      newsletter_text: "In my Spanish-language newsletter, I share tips and resources on Autodesk Fusion and 3D printing.",
      newsletter_button: "Join the newsletter",
      newsletter_note: "Opens in a new tab (in Spanish). MallaVoronoi will stay open.",
      how: "How it works",
      card1_t: "Your model, your format",
      card1_p: "Accepts STL, 3MF (from Fusion, Bambu Studio, OrcaSlicer, PrusaSlicer or Cura), OBJ, PLY and OFF.",
      card2_t: "Print-ready mesh",
      card2_p: "The result is a single closed part, with evenly spread holes and rounded joints.",
      card3_t: "Nothing is uploaded",
      card3_p: "Everything is computed on your computer. Your files never leave it.",
      footer_tag: "Local 3D printing tool",
      err_no_file: "Choose a 3D file first.",
      err_format: "Unsupported format: .{ext}. Use STL, 3MF, OBJ, PLY or OFF.",
      err_unexpected: "Unexpected response from the server.",
      err_process: "Error processing the file.",
      err_preview: "Could not load the preview.",
      err_connection: "Could not connect to MallaVoronoi. Is the program window still open? Start it again and retry."
    }
  };

  function initial() {
    const q = new URLSearchParams(location.search).get("lang");
    if (q && TEXT[q]) return q;
    try {
      const saved = localStorage.getItem("mv-lang");
      if (saved && TEXT[saved]) return saved;
    } catch (e) { /* almacenamiento no disponible */ }
    return (navigator.language || "es").toLowerCase().startsWith("es") ? "es" : "en";
  }

  let lang = initial();

  function t(key, vars) {
    let s = (TEXT[lang] && TEXT[lang][key]) || TEXT.es[key] || key;
    if (vars) for (const k in vars) s = s.replace("{" + k + "}", vars[k]);
    return s;
  }

  function apply() {
    document.documentElement.lang = lang;
    document.title = t("title");
    const meta = document.querySelector('meta[name="description"]');
    if (meta) meta.setAttribute("content", t("meta_desc"));
    document.querySelectorAll("[data-i18n]").forEach(el => { el.textContent = t(el.dataset.i18n); });
    document.querySelectorAll("[data-lang]").forEach(b => b.classList.toggle("active", b.dataset.lang === lang));
    document.dispatchEvent(new CustomEvent("langchange", { detail: lang }));
  }

  function set(l) {
    if (!TEXT[l]) return;
    lang = l;
    try { localStorage.setItem("mv-lang", l); } catch (e) { /* sin almacenamiento */ }
    apply();
  }

  // Numeros: coma decimal en espanol (guia de estilo), punto en ingles.
  function num(x, dec) {
    return x.toLocaleString(lang === "es" ? "es-ES" : "en-US",
      { minimumFractionDigits: dec, maximumFractionDigits: dec });
  }

  document.addEventListener("DOMContentLoaded", () => {
    document.querySelectorAll("[data-lang]").forEach(b => b.addEventListener("click", () => set(b.dataset.lang)));
    apply();
  });

  return { t, set, num, get lang() { return lang; } };
})();
