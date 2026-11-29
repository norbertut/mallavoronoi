//! Servidor web local: sirve el frontend (embebido en el binario por
//! build.rs) y procesa mallas en POST /process. Solo escucha en 127.0.0.1.
//!
//! Protocolo:
//! - POST /process, multipart/form-data con `userfile` y opciones
//!   (`holes`, `cellSize`, `thick`, `outFormat` (stl por defecto), `finish`,
//!   `fileSize`). Responde JSON con `id`, `filename`, `faces`, `bytes`,
//!   `seconds`, `cells`, `tube_mm`, `size_mm`.
//! - GET /preview/<id>: malla ligera (<= 250K caras) para el visor web.
//! - GET /download/<id>: el fichero completo (Content-Disposition).
//! - Error: JSON `{"error": "..."}` con codigo 400/404/500.
//!
//! Se guardan los 3 ultimos resultados en memoria.

use crate::lang::Lang;
use crate::{io, pipeline};
use std::io::Read;
use std::sync::Mutex;
use tiny_http::{Header, Method, Request, Response, Server};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/static_files.rs"));
}

/// Tamano maximo de subida.
const MAX_UPLOAD: usize = 512 * 1024 * 1024;

/// Solo se procesa una malla a la vez (cada una usa todos los nucleos y
/// bastante memoria).
static BUSY: Mutex<()> = Mutex::new(());

/// Arranca el servidor en el primer puerto libre a partir de `port`.
/// Devuelve la URL y el servidor ya escuchando.
pub fn bind(port: u16) -> Result<(String, Server), String> {
    for p in port..port.saturating_add(20) {
        if let Ok(s) = Server::http(("127.0.0.1", p)) {
            return Ok((format!("http://localhost:{p}"), s));
        }
    }
    Err(format!(
        "No hay puertos libres entre {port} y {}",
        port + 19
    ))
}

/// Atiende peticiones para siempre (un hilo por peticion).
pub fn serve(server: Server) {
    for req in server.incoming_requests() {
        std::thread::spawn(move || handle(req));
    }
}

/// Abre el navegador por defecto del sistema.
pub fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if r.is_err() {
        println!("No se pudo abrir el navegador; abre {url} a mano.");
    }
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("cabecera valida")
}

fn json_error(code: u16, msg: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut esc = String::with_capacity(msg.len());
    for ch in msg.chars() {
        match ch {
            '"' => esc.push_str("\\\""),
            '\\' => esc.push_str("\\\\"),
            '\n' => esc.push_str("\\n"),
            c if (c as u32) < 0x20 => esc.push(' '),
            c => esc.push(c),
        }
    }
    Response::from_data(format!("{{\"error\": \"{esc}\"}}").into_bytes())
        .with_status_code(code)
        .with_header(header("Content-Type", "application/json; charset=utf-8"))
}

/// Idioma de la peticion: parametro `?lang=` o, si no viene, cabecera
/// Accept-Language (espanol si empieza por "es" o no hay cabecera).
fn lang_of_request(req: &Request) -> Lang {
    let query = req.url().split_once('?').map(|(_, q)| q).unwrap_or("");
    if let Some(l) = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("lang="))
        .and_then(Lang::parse)
    {
        return l;
    }
    let accept = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Accept-Language"))
        .map(|h| h.value.as_str().to_ascii_lowercase())
        .unwrap_or_default();
    if accept.is_empty() || accept.starts_with("es") {
        Lang::Es
    } else {
        Lang::En
    }
}

fn handle(mut req: Request) {
    let url = req.url().split('?').next().unwrap_or("/").to_string();
    let method = req.method().clone();
    let lang = lang_of_request(&req);
    let not_found = || json_error(404, lang.pick("No encontrado", "Not found"));
    let result = match (method, url.as_str()) {
        (Method::Get, "/") => serve_static("/static/index.html").unwrap_or_else(not_found),
        (Method::Get, "/favicon.ico") => {
            serve_static("/static/favicon.svg").unwrap_or_else(not_found)
        }
        (Method::Get, path) if path.starts_with("/static/") => {
            serve_static(path).unwrap_or_else(not_found)
        }
        (Method::Get, path) if path.starts_with("/preview/") => {
            serve_result(&path["/preview/".len()..], false, lang)
        }
        (Method::Get, path) if path.starts_with("/download/") => {
            serve_result(&path["/download/".len()..], true, lang)
        }
        (Method::Post, "/process") => process(&mut req, lang),
        _ => not_found(),
    };
    let _ = req.respond(result);
}

fn serve_static(path: &str) -> Option<Response<std::io::Cursor<Vec<u8>>>> {
    embedded::FILES
        .iter()
        .find(|(p, _, _)| *p == path)
        .map(|(_, data, mime)| {
            Response::from_data(data.to_vec())
                .with_header(header("Content-Type", mime))
                .with_header(header("Cache-Control", "no-cache"))
        })
}

/// Un campo de un formulario multipart.
struct Part<'a> {
    name: String,
    filename: Option<String>,
    data: &'a [u8],
}

/// Primera aparicion de `needle` en `hay` a partir de `from`.
fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    hay.get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn header_param(line: &str, key: &str) -> Option<String> {
    let pat = format!("{key}=\"");
    let start = line.find(&pat)? + pat.len();
    let end = line[start..].find('"')? + start;
    Some(line[start..end].to_string())
}

fn parse_multipart<'a>(body: &'a [u8], boundary: &str) -> Vec<Part<'a>> {
    let delim = format!("--{boundary}");
    let mut parts = Vec::new();
    let Some(mut pos) = find(body, delim.as_bytes(), 0) else {
        return parts;
    };
    loop {
        pos += delim.len();
        if body.get(pos..pos + 2) == Some(b"--") {
            break; // fin
        }
        pos += 2; // \r\n tras el delimitador
        let Some(hdr_end) = find(body, b"\r\n\r\n", pos) else {
            break;
        };
        let headers = String::from_utf8_lossy(&body[pos..hdr_end]).to_string();
        let data_start = hdr_end + 4;
        let next_delim = format!("\r\n{delim}");
        let Some(data_end) = find(body, next_delim.as_bytes(), data_start) else {
            break;
        };
        let disp = headers
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("content-disposition"))
            .unwrap_or("");
        if let Some(name) = header_param(disp, "name") {
            parts.push(Part {
                name,
                filename: header_param(disp, "filename"),
                data: &body[data_start..data_end],
            });
        }
        pos = data_end + 2;
    }
    parts
}

/// Nombre de fichero seguro para la cabecera de descarga.
fn safe_stem(name: &str) -> String {
    let stem = std::path::Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("modelo");
    let s: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "modelo".into() } else { s }
}

fn process(req: &mut Request, lang: Lang) -> Response<std::io::Cursor<Vec<u8>>> {
    let ctype = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Content-Type"))
        .map(|h| h.value.as_str().to_string())
        .unwrap_or_default();
    let Some(boundary) = ctype
        .split(';')
        .find_map(|p| p.trim().strip_prefix("boundary="))
        .map(|b| b.trim_matches('"').to_string())
    else {
        return json_error(
            400,
            lang.pick(
                "Se esperaba un formulario multipart.",
                "A multipart form was expected.",
            ),
        );
    };
    let mut body = Vec::new();
    if let Err(e) = req
        .as_reader()
        .take(MAX_UPLOAD as u64 + 1)
        .read_to_end(&mut body)
    {
        return json_error(
            400,
            &format!(
                "{}: {e}",
                lang.pick("No se pudo leer la subida", "Could not read the upload")
            ),
        );
    }
    if body.len() > MAX_UPLOAD {
        return json_error(
            400,
            lang.pick(
                "Archivo demasiado grande (máximo 512 MB).",
                "File too large (maximum 512 MB).",
            ),
        );
    }
    let parts = parse_multipart(&body, &boundary);
    let field = |k: &str| {
        parts
            .iter()
            .find(|p| p.name == k)
            .map(|p| String::from_utf8_lossy(p.data).to_string())
    };
    // El idioma elegido en la pagina manda sobre el del navegador.
    let lang = field("lang")
        .as_deref()
        .and_then(Lang::parse)
        .unwrap_or(lang);
    let Some(file) = parts
        .iter()
        .find(|p| p.name == "userfile" && p.filename.is_some())
    else {
        return json_error(
            400,
            lang.pick("No se ha enviado ningún archivo.", "No file was sent."),
        );
    };
    let filename = file.filename.clone().unwrap_or_default();
    if filename.is_empty() || file.data.is_empty() {
        return json_error(
            400,
            lang.pick(
                "No se ha seleccionado ningún archivo.",
                "No file was selected.",
            ),
        );
    }
    let ext = std::path::Path::new(&filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !io::SUPPORTED_INPUT.contains(&ext.as_str()) {
        return json_error(
            400,
            &format!(
                "{} .{ext}. {}: {}",
                lang.pick("Formato no soportado:", "Unsupported format:"),
                lang.pick("Formatos válidos", "Valid formats"),
                io::SUPPORTED_INPUT.join(", ")
            ),
        );
    }
    // STL por defecto (el mas compatible); PLY solo si se pide.
    let out_ext = match field("outFormat").as_deref().map(str::to_ascii_lowercase) {
        Some(f) if f == "ply" => "ply",
        Some(f) if f == "3mf" => "3mf",
        _ => "stl",
    };
    let opts = pipeline::options_from_form(field);

    let _turn = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    println!(
        "Procesando {filename} ({:.1} MB): {} celdas, radio {}, reduccion {}...",
        file.data.len() as f64 / 1e6,
        opts.cells,
        opts.radius_frac,
        opts.refine.reduction
    );
    let mesh = match io::load_bytes(file.data, &ext) {
        Ok(m) => m,
        Err(e) => {
            return json_error(
                400,
                &format!(
                    "{}: {}",
                    lang.pick("No se pudo leer la malla", "Could not read the mesh"),
                    lang.detail(&e.to_string())
                ),
            );
        }
    };
    let out = match pipeline::run(mesh, &opts) {
        Ok(o) => o,
        Err(e) => {
            return json_error(
                500,
                &format!(
                    "{}: {}",
                    lang.pick("Error al procesar", "Processing error"),
                    lang.detail(&e)
                ),
            );
        }
    };
    let bytes = match pipeline::encode(&out, out_ext, &safe_stem(&filename)) {
        Ok(b) => b,
        Err(e) => {
            return json_error(
                500,
                &format!("{}: {e}", lang.pick("Error al guardar", "Saving error")),
            );
        }
    };
    let preview = pipeline::preview_bytes(&out.mesh);
    println!(
        "  hecho en {:.1} s: {} caras, {:.1} MB (vista previa {:.1} MB)",
        out.t_total,
        out.mesh.faces.len(),
        bytes.len() as f64 / 1e6,
        preview.len() as f64 / 1e6
    );
    let download = format!("{}_voronoi.{out_ext}", safe_stem(&filename));
    let nbytes = bytes.len();
    let id = store_result(download.clone(), bytes, preview);
    let json = pipeline::summary_json(&out, &id, &download, nbytes);
    Response::from_data(json.into_bytes())
        .with_header(header("Content-Type", "application/json; charset=utf-8"))
}

/// Resultado guardado para la vista previa y la descarga.
struct Stored {
    id: String,
    filename: String,
    file: Vec<u8>,
    preview: Vec<u8>,
}

/// Ultimos resultados (se guardan pocos: cada uno ocupa ~100 MB).
static RESULTS: Mutex<Vec<Stored>> = Mutex::new(Vec::new());
const KEEP_RESULTS: usize = 3;

fn store_result(filename: String, file: Vec<u8>, preview: Vec<u8>) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let id = format!("{:x}{:08x}", COUNTER.fetch_add(1, Ordering::Relaxed), nanos);
    let mut r = RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    r.push(Stored {
        id: id.clone(),
        filename,
        file,
        preview,
    });
    while r.len() > KEEP_RESULTS {
        r.remove(0);
    }
    id
}

/// GET /preview/<id> y /download/<id>.
fn serve_result(id: &str, download: bool, lang: Lang) -> Response<std::io::Cursor<Vec<u8>>> {
    let r = RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = r.iter().find(|s| s.id == id) else {
        return json_error(
            404,
            lang.pick(
                "Resultado no disponible (se guardan los 3 últimos). Vuelve a procesar el modelo.",
                "Result no longer available (only the last 3 are kept). Process the model again.",
            ),
        );
    };
    if download {
        Response::from_data(s.file.clone())
            .with_header(header("Content-Type", "application/octet-stream"))
            .with_header(header(
                "Content-Disposition",
                &format!("attachment; filename=\"{}\"", s.filename),
            ))
    } else {
        Response::from_data(s.preview.clone())
            .with_header(header("Content-Type", "application/octet-stream"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_basico() {
        let b = "XyZ";
        let body = b"--XyZ\r\nContent-Disposition: form-data; name=\"holes\"\r\n\r\nless\r\n\
--XyZ\r\nContent-Disposition: form-data; name=\"userfile\"; filename=\"a b.stl\"\r\n\
Content-Type: application/octet-stream\r\n\r\n\x00\x01\r\n\r\n\r\n--XyZ--\r\n";
        let parts = parse_multipart(body, b);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].name, "holes");
        assert_eq!(parts[0].data, b"less");
        assert_eq!(parts[1].filename.as_deref(), Some("a b.stl"));
        // Datos binarios con saltos de linea dentro: se conservan tal cual.
        assert_eq!(parts[1].data, b"\x00\x01\r\n\r\n");
    }

    #[test]
    fn formulario_a_opciones() {
        let f = |k: &str| match k {
            "holes" => Some("more".to_string()),
            "thick" => Some("thick".to_string()),
            "finish" => Some("exact".to_string()),
            "fileSize" => Some("full".to_string()),
            _ => None,
        };
        let o = pipeline::options_from_form(f);
        assert_eq!(o.tube_mm, Some(crate::presets::TUBE_MM_THICK));
        assert_eq!(o.hole_scale, crate::presets::hole_scale_for("more"));
        assert_eq!(o.refine.organic_iters, 0);
        assert_eq!(o.refine.reduction, crate::tubes::Reduction::None);
    }

    #[test]
    fn nombres_seguros() {
        assert_eq!(safe_stem("mi \"pieza\".stl"), "mi__pieza_");
        assert_eq!(
            safe_stem("escaneado 3dmakerfest.stl"),
            "escaneado_3dmakerfest"
        );
    }
}
