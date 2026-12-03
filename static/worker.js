// Version web: procesa la malla con el motor compilado a WebAssembly, en un
// hilo aparte para que la pagina no se congele. Interfaz en wasm/src/lib.rs.
//
// Dos motores:
// - mallavoronoi-mt.wasm (wasm32-wasip1-threads): varios nucleos. Necesita
//   memoria compartida, es decir, la pagina servida con las cabeceras
//   COOP/COEP (web/_headers). Cada hilo de rayon es otro Web Worker (este
//   mismo fichero con role "thread") que comparte la memoria del modulo.
//   Aqui se dan las pocas funciones WASI que usa la biblioteca estandar.
// - mallavoronoi.wasm (wasm32-unknown-unknown): un nucleo, cualquier
//   navegador. Se usa si el de varios nucleos no se puede cargar.
"use strict";

// Con mas hilos no va mas rapido: en el cilindro estandar (16 nucleos) 1 hilo
// tarda ~32 s, 4 hilos ~14-17 s, 8 hilos ~15-19 s y 16 hilos ~18-25 s (los
// hilos se estorban, probablemente en el reservador de memoria de wasi-libc,
// que tiene un solo cerrojo).
const MAX_THREADS = 4;
let wasm = null;
let crashChannel = null; // BroadcastChannel para avisar a la pagina si un hilo falla
let stderr = "";

// ---------------------------------------------------------------- WASI

function wasiImports(getMemory, spawn) {
  const view = () => new DataView(getMemory().buffer);
  const bytes = (p, n) => new Uint8Array(getMemory().buffer, p, n);
  const dec = new TextDecoder();
  return {
    wasi_snapshot_preview1: {
      random_get(ptr, len) {
        // getRandomValues no acepta memoria compartida: pasar por una copia.
        const tmp = new Uint8Array(len);
        for (let i = 0; i < len; i += 65536) crypto.getRandomValues(tmp.subarray(i, Math.min(len, i + 65536)));
        bytes(ptr, len).set(tmp);
        return 0;
      },
      environ_sizes_get(countPtr, sizePtr) {
        const v = view();
        v.setUint32(countPtr, 0, true);
        v.setUint32(sizePtr, 0, true);
        return 0;
      },
      environ_get() { return 0; },
      clock_time_get(id, _precision, outPtr) {
        const ms = id === 0 ? performance.timeOrigin + performance.now() : performance.now();
        view().setBigUint64(outPtr, BigInt(Math.round(ms * 1e6)), true);
        return 0;
      },
      fd_write(fd, iovs, iovsLen, nwrittenPtr) {
        const v = view();
        let total = 0, text = "";
        for (let i = 0; i < iovsLen; i++) {
          const p = v.getUint32(iovs + 8 * i, true), n = v.getUint32(iovs + 8 * i + 4, true);
          text += dec.decode(bytes(p, n).slice());
          total += n;
        }
        if (fd === 2) { stderr += text; console.error(text); } else console.log(text);
        v.setUint32(nwrittenPtr, total, true);
        return 0;
      },
      proc_exit(code) { throw new Error("proc_exit(" + code + ")"); },
      sched_yield() { return 0; },
    },
    wasi: { "thread-spawn": spawn },
  };
}

// ------------------------------------------------- hilos (role "thread")

async function runThread({ module, memory, channel }) {
  let instance;
  const imports = wasiImports(() => memory, () => -1); // los hilos no crean hilos
  imports.env = { memory };
  instance = await WebAssembly.instantiate(module, imports);
  self.onmessage = (e) => {
    const { tid, arg } = e.data;
    try {
      instance.exports.wasi_thread_start(tid, arg);
    } catch (err) {
      // Un hilo que falla (sin memoria, panico) deja bloqueado al hilo
      // principal: avisar a la pagina para que lo termine todo.
      new BroadcastChannel(channel).postMessage(stderr.trim() || String(err && err.message || err));
    }
  };
  self.postMessage("ready");
}

// ------------------------------------------------------ carga del motor

function fetchModule(name) {
  const url = new URL(name, self.location.href);
  return WebAssembly.compileStreaming(fetch(url)).catch(async () => {
    // Servidores que no envian application/wasm: compilar a mano.
    const resp = await fetch(url);
    if (!resp.ok) throw new Error("No se pudo cargar " + name + " (" + resp.status + ")");
    return WebAssembly.compile(await resp.arrayBuffer());
  });
}

async function loadThreaded(channel, wanted) {
  const n = wanted ? Math.min(wanted, 64) : Math.min(MAX_THREADS, navigator.hardwareConcurrency || 1);
  if (!self.crossOriginIsolated || typeof SharedArrayBuffer === "undefined" || n < 2) return null;
  const module = await fetchModule("mallavoronoi-mt.wasm");
  const memory = new WebAssembly.Memory({ initial: 256, maximum: 65536, shared: true });
  let threads = [], next = 0;
  const spawn = (arg) => {
    if (next >= threads.length) return -6; // EAGAIN
    const tid = next + 1;
    threads[next++].postMessage({ tid, arg });
    return tid;
  };
  // El hilo principal se carga el primero: el primer modulo que se carga
  // inicializa la memoria y es el unico que apunta su TLS al bloque
  // estatico (el de los demas lo fija wasi_thread_start).
  const imports = wasiImports(() => memory, spawn);
  imports.env = { memory };
  const instance = await WebAssembly.instantiate(module, imports);
  const ex = instance.exports;
  ex._initialize();
  // Los Web Workers de los hilos se crean y se cargan antes de empezar:
  // mientras el motor trabaja, este hilo esta bloqueado y no podria.
  threads = await Promise.all(Array.from({ length: n }, () => new Promise((resolve, reject) => {
    const w = new Worker(self.location.href);
    w.onmessage = () => resolve(w);
    w.onerror = (e) => reject(new Error("hilo: " + (e.message || "error")));
    w.postMessage({ role: "thread", module, memory, channel });
  })));
  if (ex.mv_init_threads(n) !== 0) throw new Error("No se pudieron crear los hilos");
  return { ex, memory: () => memory, threads: n };
}

async function loadSingle() {
  const module = await fetchModule("mallavoronoi.wasm");
  const instance = await WebAssembly.instantiate(module, {});
  const ex = instance.exports;
  return { ex, memory: () => ex.memory, threads: 1 };
}

async function load(channel, wanted) {
  if (wasm) return wasm;
  try {
    wasm = await loadThreaded(channel, wanted);
  } catch (err) {
    console.warn("MallaVoronoi: sin varios núcleos, se usa uno.", err);
    wasm = null;
  }
  if (!wasm) wasm = await loadSingle();
  return wasm;
}

// --------------------------------------------------------------- proceso

function copyIn(bytes) {
  const ptr = wasm.ex.mv_alloc(bytes.length);
  new Uint8Array(wasm.memory().buffer, ptr, bytes.length).set(bytes);
  return ptr;
}

function copyOut(k) {
  const ptr = wasm.ex.mv_result_ptr(k), len = wasm.ex.mv_result_len(k);
  // Copiar: la memoria del modulo puede crecer y dejar la vista invalida (y
  // la memoria compartida no se puede transferir a la pagina).
  return new Uint8Array(wasm.memory().buffer, ptr, len).slice();
}

self.onmessage = async (e) => {
  if (e.data.role === "thread") { runThread(e.data); return; }
  const { file, opts, channel, threads } = e.data;
  crashChannel = channel;
  try {
    await load(crashChannel, threads);
    const ex = wasm.ex;
    stderr = "";
    const fileBytes = new Uint8Array(file);
    const optBytes = new TextEncoder().encode(opts);
    const fp = copyIn(fileBytes), op = copyIn(optBytes);
    const status = ex.mv_process(fp, fileBytes.length, op, optBytes.length);
    ex.mv_free(fp, fileBytes.length);
    ex.mv_free(op, optBytes.length);
    const text = new TextDecoder().decode(copyOut(2));
    if (status !== 0) {
      ex.mv_clear();
      self.postMessage({ ok: false, error: text });
      return;
    }
    const out = copyOut(0), preview = copyOut(1);
    ex.mv_clear();
    self.postMessage({ ok: true, json: text, threads: wasm.threads, file: out.buffer, preview: preview.buffer }, [out.buffer, preview.buffer]);
  } catch (err) {
    // Fallo dentro del modulo (por ejemplo, sin memoria): el modulo queda
    // inservible; la pagina termina este worker y lo recarga en el siguiente intento.
    wasm = null;
    self.postMessage({ ok: false, error: stderr.trim() || String(err && err.message || err), crash: true });
  }
};
