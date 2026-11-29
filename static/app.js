// Logica del formulario: subir, procesar, previsualizar y descargar.
"use strict";

(function () {
  const $ = id => document.getElementById(id);
  const form = $("appform"), input = $("fileupfield"), drop = $("drop"), dropFile = $("dropfile");
  const button = $("fbut"), errorBox = $("error");
  const ovEmpty = $("ov-empty"), ovBusy = $("ov-busy"), elapsed = $("elapsed");
  const result = $("result"), download = $("download"), help = $("viewerhelp");
  const VALID = ["stl", "3mf", "obj", "ply", "off"];

  let viewer = null;
  try { viewer = createViewer($("viewer")); } catch (e) { console.error(e); }

  const es = (x, dec) => x.toLocaleString("es-ES", { minimumFractionDigits: dec, maximumFractionDigits: dec });
  const show = (el, on) => el.classList.toggle("hidden", !on);

  function setError(msg) {
    errorBox.textContent = msg || "";
    show(errorBox, !!msg);
  }

  function setFile(file) {
    if (!file) return;
    const ext = file.name.split(".").pop().toLowerCase();
    if (!VALID.includes(ext)) {
      setError("Formato no soportado: ." + ext + ". Usa STL, 3MF, OBJ, PLY u OFF.");
      return;
    }
    setError("");
    dropFile.textContent = file.name + " · " + es(file.size / 1e6, 1) + " MB";
    drop.classList.add("has-file");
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

  let timer = null;
  function busy(on) {
    button.disabled = on;
    button.textContent = on ? "Generando…" : "Generar malla Voronoi";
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
    const file = input.files && input.files[0];
    if (!file) { setError("Elige primero un archivo 3D."); return; }
    setError("");
    busy(true);
    try {
      const resp = await fetch("/process", { method: "POST", body: new FormData(form) });
      const data = await resp.json().catch(() => ({ error: "Respuesta inesperada del servidor." }));
      if (!resp.ok || data.error) throw new Error(data.error || "Error al procesar el archivo.");

      if (viewer) {
        const prev = await fetch("/preview/" + data.id);
        if (!prev.ok) throw new Error("No se pudo cargar la vista previa.");
        viewer.load(await prev.arrayBuffer());
        show(help, true);
      } else {
        ovEmpty.querySelector(".big").textContent = "Tu navegador no puede mostrar la vista previa 3D";
        ovEmpty.lastElementChild.textContent = "Puedes descargar el resultado igualmente.";
        show(ovEmpty, true);
      }

      const s = data.size_mm;
      $("st-size").textContent = s.map(v => es(v, 0)).join(" × ") + " mm";
      $("st-tube").textContent = es(data.tube_mm, 2) + " mm";
      $("st-faces").textContent = es(data.faces / 1e6, 1) + " M";
      $("st-time").textContent = es(data.seconds, 1) + " s";
      download.href = "/download/" + data.id;
      download.setAttribute("download", data.filename);
      download.textContent = "Descargar " + data.filename + " (" + es(data.bytes / 1e6, 0) + " MB)";
      show(result, true);
    } catch (err) {
      setError(err.message);
      show(ovEmpty, true);
    } finally {
      busy(false);
    }
  });
})();
