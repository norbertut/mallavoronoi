//! MallaVoronoi en el navegador. Interfaz minima sin herramientas extra
//! (sin wasm-bindgen): la web (`static/worker.js`) reserva memoria con
//! `mv_alloc`, copia el fichero y las opciones, llama a `mv_process` y lee
//! los resultados con `mv_result_ptr` / `mv_result_len`.
//!
//! Opciones: texto tipo `clave=valor&clave=valor` con las mismas claves que
//! el formulario de la web (`holes`, `cellSize`, `thick`, `finish`, `fileSize`,
//! `outFormat`, `lang`) mas `ext` (extension del fichero) y `name`.
//!
//! Resultados (indice de `mv_result_*`): 0 = fichero de salida, 1 = vista
//! previa, 2 = resumen JSON o, si `mv_process` devuelve 1, el mensaje de
//! error.
//!
//! Se compila de dos formas (`web/build.sh`):
//! - `wasm32-unknown-unknown`: un solo nucleo, sirve en cualquier navegador.
//! - `wasm32-wasip1-threads`: varios nucleos. Memoria compartida entre Web
//!   Workers (necesita las cabeceras COOP/COEP); `static/worker.js` da las
//!   pocas funciones WASI que usa la biblioteca estandar y crea los hilos.
//!   Antes de `mv_process` hay que llamar a `mv_init_threads`.

use mallavoronoi::lang::Lang;
use mallavoronoi::{io, pipeline};
use std::sync::Mutex;

static RESULTS: Mutex<[Vec<u8>; 3]> = Mutex::new([Vec::new(), Vec::new(), Vec::new()]);

/// Reserva `len` bytes en la memoria del modulo y devuelve su direccion.
#[unsafe(no_mangle)]
pub extern "C" fn mv_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Libera memoria reservada con `mv_alloc`.
///
/// # Safety
/// `ptr` y `len` deben venir de una llamada a `mv_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mv_free(ptr: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(ptr, 0, len.max(1)) });
}

fn field<'a>(opts: &'a str, key: &str) -> Option<&'a str> {
    opts.split('&').find_map(|kv| {
        kv.split_once('=')
            .filter(|(k, _)| *k == key)
            .map(|(_, v)| v)
    })
}

fn run(file: &[u8], opts: &str) -> Result<[Vec<u8>; 3], String> {
    let lang = field(opts, "lang")
        .and_then(Lang::parse)
        .unwrap_or(Lang::Es);
    let ext = field(opts, "ext").unwrap_or("stl").to_ascii_lowercase();
    if !io::SUPPORTED_INPUT.contains(&ext.as_str()) {
        return Err(format!(
            "{} .{ext}. {}: {}",
            lang.pick("Formato no soportado:", "Unsupported format:"),
            lang.pick("Formatos válidos", "Valid formats"),
            io::SUPPORTED_INPUT.join(", ")
        ));
    }
    let out_ext = match field(opts, "outFormat") {
        Some("ply") => "ply",
        Some("3mf") => "3mf",
        _ => "stl",
    };
    let name = field(opts, "name").unwrap_or("modelo");
    let mut o = pipeline::options_from_form(|k| field(opts, k).map(str::to_string));
    o.max_cells = pipeline::WEB_MAX_CELLS;

    let mesh = io::load_bytes(file, &ext).map_err(|e| {
        format!(
            "{}: {}",
            lang.pick("No se pudo leer la malla", "Could not read the mesh"),
            lang.detail(&e.to_string())
        )
    })?;
    let out = pipeline::run(mesh, &o).map_err(|e| {
        format!(
            "{}: {}",
            lang.pick("Error al procesar", "Processing error"),
            lang.detail(&e)
        )
    })?;
    let bytes = pipeline::encode(&out, out_ext, name).map_err(|e| e.to_string())?;
    let preview = pipeline::preview_bytes(&out.mesh);
    let filename = format!("{name}_voronoi.{out_ext}");
    let json = pipeline::summary_json(&out, "local", &filename, bytes.len());
    Ok([bytes, preview, json.into_bytes()])
}

/// Procesa el fichero. Devuelve 0 si ha ido bien y 1 si hay error (el
/// mensaje queda en el resultado 2).
///
/// # Safety
/// Los punteros deben apuntar a `len` bytes validos reservados con `mv_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mv_process(
    file_ptr: *const u8,
    file_len: usize,
    opts_ptr: *const u8,
    opts_len: usize,
) -> u32 {
    let file = unsafe { std::slice::from_raw_parts(file_ptr, file_len) };
    let opts = unsafe { std::slice::from_raw_parts(opts_ptr, opts_len) };
    let opts = String::from_utf8_lossy(opts);
    let mut r = RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    match run(file, &opts) {
        Ok(res) => {
            *r = res;
            0
        }
        Err(msg) => {
            *r = [Vec::new(), Vec::new(), msg.into_bytes()];
            1
        }
    }
}

/// Direccion del resultado `k` (0 fichero, 1 vista previa, 2 JSON/error).
#[unsafe(no_mangle)]
pub extern "C" fn mv_result_ptr(k: usize) -> *const u8 {
    let r = RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    r.get(k).map_or(std::ptr::null(), |v| v.as_ptr())
}

/// Longitud del resultado `k`.
#[unsafe(no_mangle)]
pub extern "C" fn mv_result_len(k: usize) -> usize {
    let r = RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    r.get(k).map_or(0, Vec::len)
}

/// Arranca el grupo de hilos de rayon con `n` hilos (solo en la version de
/// varios nucleos). Devuelve 0 si ha ido bien.
#[cfg(target_os = "wasi")]
#[unsafe(no_mangle)]
pub extern "C" fn mv_init_threads(n: usize) -> u32 {
    match rayon::ThreadPoolBuilder::new()
        .num_threads(n.max(1))
        .build_global()
    {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// Libera los resultados guardados (cuando la web ya los ha copiado).
#[unsafe(no_mangle)]
pub extern "C" fn mv_clear() {
    let mut r = RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    *r = [Vec::new(), Vec::new(), Vec::new()];
}
