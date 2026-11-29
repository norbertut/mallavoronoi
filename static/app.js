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

  // Al cambiar de idioma: textos dinamicos y formato de numeros.
  document.addEventListener("langchange", () => {
    renderFile();
    renderResult();
    renderError();
    button.textContent = t(isBusy ? "btn_busy" : "btn_generate");
  });

  let timer = null;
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
      const t0 = Date.now();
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
      const body = new FormData(form);
      body.append("lang", I18N.lang);
      const resp = await fetch("/process", { method: "POST", body });
      const data = await resp.json().catch(() => ({ error: t("err_unexpected") }));
      if (!resp.ok || data.error) throw new Error(data.error || t("err_process"));

      if (viewer) {
        const prev = await fetch("/preview/" + data.id + "?lang=" + I18N.lang);
        if (!prev.ok) throw new Error(t("err_preview"));
        viewer.load(await prev.arrayBuffer());
        show(help, true);
      } else {
        ovEmpty.querySelector(".big").dataset.i18n = "nowebgl_big";
        ovEmpty.lastElementChild.dataset.i18n = "nowebgl_small";
        ovEmpty.querySelector(".big").textContent = t("nowebgl_big");
        ovEmpty.lastElementChild.textContent = t("nowebgl_small");
        show(ovEmpty, true);
      }

      last = data;
      download.href = "/download/" + data.id;
      download.setAttribute("download", data.filename);
      renderResult();
      show(result, true);
    } catch (err) {
      // fetch lanza TypeError cuando no hay servidor (programa cerrado).
      setError(err instanceof TypeError ? { key: "err_connection" } : err.message);
      show(ovEmpty, true);
    } finally {
      busy(false);
    }
  });
})();
