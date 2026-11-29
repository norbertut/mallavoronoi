// Version web: procesa la malla con el motor compilado a WebAssembly, en un
// hilo aparte para que la pagina no se congele. Interfaz en wasm/src/lib.rs.
"use strict";

let wasm = null;

async function load() {
  if (wasm) return wasm;
  const url = new URL("mallavoronoi.wasm", self.location.href);
  const resp = await fetch(url);
  if (!resp.ok) throw new Error("No se pudo cargar mallavoronoi.wasm (" + resp.status + ")");
  let instance;
  try {
    ({ instance } = await WebAssembly.instantiateStreaming(resp, {}));
  } catch (e) {
    // Servidores que no envian application/wasm: cargar a mano.
    const again = await fetch(url);
    ({ instance } = await WebAssembly.instantiate(await again.arrayBuffer(), {}));
  }
  wasm = instance.exports;
  return wasm;
}

function copyIn(bytes) {
  const ptr = wasm.mv_alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  return ptr;
}

function copyOut(k) {
  const ptr = wasm.mv_result_ptr(k), len = wasm.mv_result_len(k);
  // Copiar: la memoria del modulo puede crecer y dejar la vista invalida.
  return new Uint8Array(wasm.memory.buffer, ptr, len).slice();
}

self.onmessage = async (e) => {
  const { file, opts } = e.data;
  try {
    await load();
    const fileBytes = new Uint8Array(file);
    const optBytes = new TextEncoder().encode(opts);
    const fp = copyIn(fileBytes), op = copyIn(optBytes);
    const status = wasm.mv_process(fp, fileBytes.length, op, optBytes.length);
    wasm.mv_free(fp, fileBytes.length);
    wasm.mv_free(op, optBytes.length);
    const text = new TextDecoder().decode(copyOut(2));
    if (status !== 0) {
      wasm.mv_clear();
      self.postMessage({ ok: false, error: text });
      return;
    }
    const out = copyOut(0), preview = copyOut(1);
    wasm.mv_clear();
    self.postMessage({ ok: true, json: text, file: out.buffer, preview: preview.buffer }, [out.buffer, preview.buffer]);
  } catch (err) {
    // Fallo dentro del modulo (por ejemplo, sin memoria): el modulo queda
    // inservible, se recargara en el siguiente intento.
    wasm = null;
    self.postMessage({ ok: false, error: String(err && err.message || err), crash: true });
  }
};
