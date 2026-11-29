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
      thick_thin: "Fino",
      thick_standard: "Estándar",
      thick_thick: "Grueso",
      thick_hint: "Estándar: unos 1 mm en una pieza de 5 cm.",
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
      banner_title: "¿Vas a usarla a menudo? Descarga la aplicación",
      banner_text: "Esta versión web funciona en tu navegador, pero va varias veces más lenta y no admite archivos sin reducir. La aplicación es gratuita, mucho más rápida y funciona sin conexión.",
      err_wasm_crash: "El navegador no ha podido terminar (posiblemente por falta de memoria). Prueba con «Tamaño del archivo: Pequeño» o descarga la aplicación.",
      nowebgl_big: "Tu navegador no puede mostrar la vista previa 3D",
      nowebgl_small: "Puedes descargar el resultado igualmente.",
      stat_size: "Medidas",
      stat_tube: "Grosor del tubo",
      stat_faces: "Caras",
      stat_time: "Tiempo",
      download: "Descargar {file} ({mb} MB)",
      pieces_n: "{n} piezas procesadas por separado.",
      untouched_1: "1 pieza demasiado pequeña para tener agujeros: se ha dejado igual.",
      untouched_n: "{u} piezas demasiado pequeñas para tener agujeros: se han dejado igual.",
      how: "Cómo funciona",
      card1_t: "Tu modelo, tu formato",
      card1_p: "Acepta STL, 3MF (de Fusion, Bambu Studio, PrusaSlicer o Cura), OBJ, PLY y OFF.",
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
      thick_thin: "Thin",
      thick_standard: "Standard",
      thick_thick: "Thick",
      thick_hint: "Standard: about 1 mm on a 5 cm part.",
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
      banner_title: "Using it often? Download the app",
      banner_text: "This web version runs in your browser, but it is several times slower and can't make full-resolution files. The app is free, much faster and works offline.",
      err_wasm_crash: "The browser could not finish (probably out of memory). Try «File size: Small» or download the app.",
      nowebgl_big: "Your browser can't show the 3D preview",
      nowebgl_small: "You can still download the result.",
      stat_size: "Size",
      stat_tube: "Tube thickness",
      stat_faces: "Faces",
      stat_time: "Time",
      download: "Download {file} ({mb} MB)",
      pieces_n: "{n} parts processed separately.",
      untouched_1: "1 part too small for holes: left unchanged.",
      untouched_n: "{u} parts too small for holes: left unchanged.",
      how: "How it works",
      card1_t: "Your model, your format",
      card1_p: "Accepts STL, 3MF (from Fusion, Bambu Studio, PrusaSlicer or Cura), OBJ, PLY and OFF.",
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
