// Logica del formulario: subir, procesar, previsualizar y descargar.
// Los textos vienen de i18n.js (I18N.t).
"use strict";

(function () {
  const $ = id => document.getElementById(id);
  const t = (k, v) => I18N.t(k, v);
  const form = $("appform"), input = $("fileupfield"), drop = $("drop"), dropFile = $("dropfile");
  const button = $("fbut"), errorBox = $("error");
  const ovEmpty = $("ov-empty"), ovBusy = $("ov-busy"), elapsed = $("elapsed");
  const result = $("result"), download = $("download"), help = $("viewerhelp");
  const VALID = ["stl", "3mf", "obj", "ply", "off"];

  // Motor: "server" (aplicacion de escritorio, servidor local) o "wasm"
  // (version web: WebAssembly en el navegador). Lo fija la etiqueta
  // <meta name="mv-backend"> de index.html (web/build.sh pone "wasm").
  const BACKEND = (document.querySelector('meta[name="mv-backend"]') || {}).content || "server";
  const IS_WEB = BACKEND === "wasm";
  if (IS_WEB) {
    document.documentElement.classList.add("web-version");
    const full = document.querySelector('#selectFileSize option[value="full"]');
    if (full) full.remove(); // sin reducir: demasiada memoria para el navegador
  }

  let viewer = null;
  try { viewer = createViewer($("viewer")); } catch (e) { console.error(e); }

  const show = (el, on) => el.classList.toggle("hidden", !on);
  let file = null;       // fichero elegido
  let last = null;       // ultimo resultado (para re-pintar al cambiar de idioma)
  let errorKey = null;   // ultimo error de la interfaz {key, vars} o texto del servidor
  let isBusy = false;

  function renderError() {
    let msg = "";
    if (errorKey) msg = typeof errorKey === "string" ? errorKey : t(errorKey.key, errorKey.vars);
    errorBox.textContent = msg;
    show(errorBox, !!msg);
  }
  function setError(e) { errorKey = e; renderError(); }

  function renderFile() {
    if (file) {
      dropFile.textContent = file.name + " · " + I18N.num(file.size / 1e6, 1) + " MB";
      drop.classList.add("has-file");
    } else {
      dropFile.textContent = t("drop_formats");
      drop.classList.remove("has-file");
    }
  }

  function renderResult() {
    if (!last) return;
    const d = last;
    $("st-size").textContent = d.size_mm.map(v => I18N.num(v, 0)).join(" × ") + " mm";
    $("st-tube").textContent = I18N.num(d.tube_mm, 2) + " mm";
    $("st-faces").textContent = I18N.num(d.faces / 1e6, 1) + " M";
    $("st-time").textContent = I18N.num(d.seconds, 1) + " s";
    download.textContent = t("download", { file: d.filename, mb: I18N.num(d.bytes / 1e6, 0) });
    // Aviso de piezas: solo si hay varias o alguna se ha dejado sin tocar.
    const pieces = d.pieces || 1, untouched = d.untouched || 0;
    const note = [];
    if (pieces > 1) note.push(t("pieces_n", { n: pieces - untouched }));
    if (untouched === 1) note.push(t("untouched_1"));
    if (untouched > 1) note.push(t("untouched_n", { u: untouched }));
    if (d.capped) note.push(t(IS_WEB ? "capped_web" : "capped_app", { cells: I18N.num(d.cells, 0) }));
    $("st-note").textContent = note.join(" ");
    show($("st-note"), note.length > 0);
  }

  function setFile(f) {
    if (!f) return;
    const ext = f.name.split(".").pop().toLowerCase();
    if (!VALID.includes(ext)) { setError({ key: "err_format", vars: { ext } }); return; }
    setError(null);
    file = f;
    renderFile();
  }

  input.addEventListener("change", () => setFile(input.files[0]));
  ["dragenter", "dragover"].forEach(ev => drop.addEventListener(ev, e => { e.preventDefault(); drop.classList.add("over"); }));
  ["dragleave", "drop"].forEach(ev => drop.addEventListener(ev, e => { e.preventDefault(); drop.classList.remove("over"); }));
  drop.addEventListener("drop", e => {
    const f = e.dataTransfer.files && e.dataTransfer.files[0];
    if (!f) return;
    const dt = new DataTransfer();
    dt.items.add(f);
    input.files = dt.files;
    setFile(f);
  });

  // Version web: al pulsar una descarga, mostrar como abrir el programa.
  const instHelp = $("installhelp");
  let helpOs = null;
  function renderInstallHelp() {
    if (!instHelp || !helpOs) return;
    $("installtitle").textContent = t("inst_title_" + helpOs);
    const steps = [t("inst_" + helpOs + "_1"), t("inst_" + helpOs + "_2"), t("inst_common_3"), t("inst_common_4")];
    const ol = $("installsteps");
    ol.textContent = "";
    for (const s of steps) {
      const li = document.createElement("li");
      li.textContent = s;
      ol.appendChild(li);
    }
    show(instHelp, true);
  }
  document.querySelectorAll("[data-os]").forEach(a => a.addEventListener("click", () => {
    helpOs = a.dataset.os;
    renderInstallHelp();
  }));
  if ($("installclose")) $("installclose").addEventListener("click", () => { helpOs = null; show(instHelp, false); });

  // Al cambiar de idioma: textos dinamicos y formato de numeros.
  document.addEventListener("langchange", () => {
    renderInstallHelp();
    renderFile();
    renderResult();
    renderError();
    button.textContent = t(isBusy ? "btn_busy" : "btn_generate");
  });

  // --- Motores ---
  async function processServer(file) {
    const body = new FormData(form);
    body.append("lang", I18N.lang);
    const resp = await fetch("/process", { method: "POST", body });
    const data = await resp.json().catch(() => ({ error: t("err_unexpected") }));
    if (!resp.ok || data.error) throw new Error(data.error || t("err_process"));
    let preview = null;
    if (viewer) {
      const prev = await fetch("/preview/" + data.id + "?lang=" + I18N.lang);
      if (!prev.ok) throw new Error(t("err_preview"));
      preview = await prev.arrayBuffer();
    }
    return { data, preview, url: "/download/" + data.id };
  }

  let worker = null;
  let lastBlobUrl = null;
  // ?hilos=N en la direccion fija los hilos del motor (1 = motor de un
  // nucleo); para pruebas. Sin el, worker.js decide.
  const THREADS = parseInt(new URLSearchParams(location.search).get("hilos"), 10) || 0;
  // Si un hilo del motor de varios nucleos falla, el worker queda bloqueado y
  // no puede responder: el hilo avisa por este canal (ver worker.js).
  const crashName = "mallavoronoi-" + Math.random().toString(36).slice(2);
  const crashChannel = "BroadcastChannel" in self ? new BroadcastChannel(crashName) : null;
  function processWasm(file) {
    return new Promise((resolve, reject) => {
      if (!worker) worker = new Worker("/static/worker.js");
      const fd = new FormData(form);
      const opts = new URLSearchParams();
      for (const k of ["holes", "cellSize", "thick", "finish", "fileSize", "outFormat"]) opts.set(k, fd.get(k) || "");
      opts.set("lang", I18N.lang);
      opts.set("ext", file.name.split(".").pop().toLowerCase());
      opts.set("name", file.name.replace(/\.[^.]*$/, "").replace(/[^A-Za-z0-9_-]/g, "_") || "modelo");
      const fail = (msg, crash) => {
        if (crash && worker) { worker.terminate(); worker = null; }
        reject(new Error(crash ? t("err_wasm_crash") : msg));
      };
      worker.onmessage = ev => {
        const m = ev.data;
        if (!m.ok) { fail(m.error, m.crash); return; }
        if (lastBlobUrl) URL.revokeObjectURL(lastBlobUrl);
        lastBlobUrl = URL.createObjectURL(new Blob([m.file], { type: "application/octet-stream" }));
        resolve({ data: JSON.parse(m.json), preview: m.preview, url: lastBlobUrl });
      };
      worker.onerror = () => fail("", true);
      if (crashChannel) crashChannel.onmessage = ev => { console.error(ev.data); fail("", true); };
      file.arrayBuffer().then(buf => worker.postMessage({ file: buf, opts: opts.toString(), channel: crashName, threads: THREADS }, [buf]), reject);
    });
  }

  let timer = null;
  let t0 = Date.now();
  function busy(on) {
    isBusy = on;
    button.disabled = on;
    button.textContent = t(on ? "btn_busy" : "btn_generate");
    show(ovBusy, on);
    if (on) {
      show(ovEmpty, false);
      show(result, false);
      show(help, false);
      if (viewer) viewer.clear();
      t0 = Date.now();
      elapsed.textContent = "0 s";
      timer = setInterval(() => { elapsed.textContent = Math.round((Date.now() - t0) / 1000) + " s"; }, 500);
    } else {
      clearInterval(timer);
    }
  }

  form.addEventListener("submit", async e => {
    e.preventDefault();
    if (!input.files || !input.files[0]) { setError({ key: "err_no_file" }); return; }
    setError(null);
    busy(true);
    try {
      const r = await (IS_WEB ? processWasm(input.files[0]) : processServer(input.files[0]));
      const data = r.data;
      // En la version web el motor no mide el tiempo: lo mide la pagina.
      if (!data.seconds) data.seconds = (Date.now() - t0) / 1000;

      if (viewer && r.preview) {
        viewer.load(r.preview);
        show(help, true);
      } else {
        ovEmpty.querySelector(".big").dataset.i18n = "nowebgl_big";
        ovEmpty.lastElementChild.dataset.i18n = "nowebgl_small";
        ovEmpty.querySelector(".big").textContent = t("nowebgl_big");
        ovEmpty.lastElementChild.textContent = t("nowebgl_small");
        show(ovEmpty, true);
      }

      last = data;
      download.href = r.url;
      download.setAttribute("download", data.filename);
      renderResult();
      show(result, true);
    } catch (err) {
      // fetch lanza TypeError cuando no hay servidor (programa cerrado).
      setError(!IS_WEB && err instanceof TypeError ? { key: "err_connection" } : err.message);
      show(ovEmpty, true);
    } finally {
      busy(false);
    }
  });
})();
