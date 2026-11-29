//! Lectura de 3MF: un ZIP con modelos XML dentro.
//!
//! Contempla lo que generan Fusion, PrusaSlicer y Bambu Studio:
//! - objetos con `<mesh>` (vertices + triangulos);
//! - objetos con `<components>` que apuntan a otros objetos, tambien en
//!   otros ficheros del ZIP (`p:path`, extension de produccion de Bambu);
//! - transformaciones en componentes y en `<build><item>`;
//! - unidades (`unit="millimeter"`, `inch`, ...), todo se pasa a mm.
//!
//! El ZIP y el XML se leen a mano; solo se usa `miniz_oxide` (Rust puro)
//! para descomprimir deflate.

use crate::mesh::{Mesh, Vec3};
use std::collections::HashMap;
use std::io;

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("3MF: {}", msg.into()))
}

// ------------------------------------------------------------------ ZIP

fn u16le(d: &[u8], o: usize) -> io::Result<usize> {
    d.get(o..o + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
        .ok_or_else(|| bad("ZIP truncado"))
}

fn u32le(d: &[u8], o: usize) -> io::Result<usize> {
    d.get(o..o + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .ok_or_else(|| bad("ZIP truncado"))
}

fn u64le(d: &[u8], o: usize) -> io::Result<usize> {
    d.get(o..o + 8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize)
        .ok_or_else(|| bad("ZIP truncado"))
}

/// Entradas del ZIP: nombre -> contenido descomprimido.
fn read_zip(data: &[u8]) -> io::Result<HashMap<String, Vec<u8>>> {
    // Fin del directorio central: firma PK\x05\x06, buscando desde el final.
    let min = data.len().saturating_sub(22 + 65535);
    let eocd = (min..data.len().saturating_sub(21))
        .rev()
        .find(|&i| data[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .ok_or_else(|| bad("no es un ZIP valido"))?;
    let mut entries = u16le(data, eocd + 10)?;
    let mut cd_offset = u32le(data, eocd + 16)?;
    // ZIP64 (Fusion lo usa siempre): los campos valen 0xFFFF.. y los datos
    // reales estan en el registro ZIP64, indicado por el localizador que va
    // justo antes del fin de directorio.
    if (entries == 0xFFFF || cd_offset == 0xFFFF_FFFF)
        && eocd >= 20
        && data[eocd - 20..eocd - 16] == [0x50, 0x4b, 0x06, 0x07]
    {
        let rec = u64le(data, eocd - 20 + 8)?;
        if data.get(rec..rec + 4) != Some(&[0x50, 0x4b, 0x06, 0x06]) {
            return Err(bad("registro ZIP64 corrupto"));
        }
        entries = u64le(data, rec + 32)?;
        cd_offset = u64le(data, rec + 48)?;
    }
    let mut files = HashMap::new();
    let mut p = cd_offset;
    for _ in 0..entries {
        if data.get(p..p + 4) != Some(&[0x50, 0x4b, 0x01, 0x02]) {
            return Err(bad("directorio del ZIP corrupto"));
        }
        let method = u16le(data, p + 10)?;
        let mut csize = u32le(data, p + 20)?;
        let mut usize_ = u32le(data, p + 24)?;
        let nlen = u16le(data, p + 28)?;
        let elen = u16le(data, p + 30)?;
        let clen = u16le(data, p + 32)?;
        let mut local = u32le(data, p + 42)?;
        let name = String::from_utf8_lossy(
            data.get(p + 46..p + 46 + nlen)
                .ok_or_else(|| bad("ZIP truncado"))?,
        )
        .to_string();
        // Campo extra ZIP64 (id 0x0001): tamanos y desplazamiento de 64 bits,
        // solo los que valen 0xFFFFFFFF en la cabecera y en este orden.
        let mut e = p + 46 + nlen;
        let extra_end = e + elen;
        while e + 4 <= extra_end {
            let (id, size) = (u16le(data, e)?, u16le(data, e + 2)?);
            if id == 0x0001 {
                let mut q = e + 4;
                for field in [&mut usize_, &mut csize, &mut local] {
                    if *field == 0xFFFF_FFFF {
                        *field = u64le(data, q)?;
                        q += 8;
                    }
                }
            }
            e += 4 + size;
        }
        p += 46 + nlen + elen + clen;
        // Solo interesan los modelos, las relaciones y la configuracion del
        // slicer (tipos de parte: modificadores, volumenes negativos...).
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".model") || lower.ends_with(".rels") || lower.ends_with(".config")) {
            continue;
        }
        if data.get(local..local + 4) != Some(&[0x50, 0x4b, 0x03, 0x04]) {
            return Err(bad(format!("cabecera local corrupta en {name}")));
        }
        let start = local + 30 + u16le(data, local + 26)? + u16le(data, local + 28)?;
        let raw = data
            .get(start..start + csize)
            .ok_or_else(|| bad(format!("{name} truncado")))?;
        let content = match method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, usize_.max(1) * 2 + 1024)
                .map_err(|e| bad(format!("no se pudo descomprimir {name}: {e:?}")))?,
            m => return Err(bad(format!("compresion {m} no soportada en {name}"))),
        };
        files.insert(name.trim_start_matches('/').to_string(), content);
    }
    Ok(files)
}

// ------------------------------------------------------------------ XML

/// Etiqueta XML minima: nombre local (sin prefijo) y atributos.
struct Tag<'a> {
    name: &'a str,
    attrs: Vec<(&'a str, &'a str)>,
    closing: bool,
    self_closing: bool,
}

impl<'a> Tag<'a> {
    /// Valor de un atributo por nombre local (`p:path` -> `path`).
    fn attr(&self, local: &str) -> Option<&'a str> {
        self.attrs
            .iter()
            .find(|(k, _)| k.rsplit(':').next() == Some(local))
            .map(|(_, v)| *v)
    }
}

fn local_name(n: &str) -> &str {
    n.rsplit(':').next().unwrap_or(n)
}

/// Recorre las etiquetas del documento (ignora texto, comentarios, `<?..?>`).
fn for_each_tag<'a>(xml: &'a str, mut f: impl FnMut(Tag<'a>) -> io::Result<()>) -> io::Result<()> {
    let b = xml.as_bytes();
    let mut i = 0;
    while let Some(off) = xml[i..].find('<') {
        let start = i + off + 1;
        if xml[start..].starts_with("!--") {
            i = xml[start..].find("-->").map_or(b.len(), |e| start + e + 3);
            continue;
        }
        let end = match xml[start..].find('>') {
            Some(e) => start + e,
            None => break,
        };
        i = end + 1;
        let body = &xml[start..end];
        if body.starts_with('?') || body.starts_with('!') {
            continue;
        }
        let closing = body.starts_with('/');
        let self_closing = body.ends_with('/');
        let body = body.trim_start_matches('/').trim_end_matches('/');
        let name_end = body
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(body.len());
        let name = local_name(&body[..name_end]);
        let mut attrs = Vec::new();
        let mut rest = &body[name_end..];
        while let Some(eq) = rest.find('=') {
            let key = rest[..eq].trim();
            let after = rest[eq + 1..].trim_start();
            let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
                break;
            };
            let Some(close) = after[1..].find(q) else {
                break;
            };
            attrs.push((key, &after[1..1 + close]));
            rest = &after[close + 2..];
        }
        f(Tag {
            name,
            attrs,
            closing,
            self_closing,
        })?;
    }
    Ok(())
}

// ------------------------------------------------------------------ modelo

/// Transformacion afin 3MF: 12 numeros, filas m00 m01 m02 / m10.. / m20.. /
/// traslacion. Un punto (fila) se transforma como p * M.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Xf([f64; 12]);

const IDENTITY: Xf = Xf([1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.]);

impl Xf {
    fn parse(s: Option<&str>) -> io::Result<Xf> {
        let Some(s) = s else { return Ok(IDENTITY) };
        let v: Vec<f64> = s
            .split_ascii_whitespace()
            .map(|t| t.parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| bad(format!("transformacion invalida: {s}")))?;
        let arr: [f64; 12] = v.try_into().map_err(|_| {
            bad(format!(
                "transformacion con numero de valores incorrecto: {s}"
            ))
        })?;
        Ok(Xf(arr))
    }
    fn apply(&self, p: Vec3) -> Vec3 {
        let m = &self.0;
        [
            p[0] * m[0] + p[1] * m[3] + p[2] * m[6] + m[9],
            p[0] * m[1] + p[1] * m[4] + p[2] * m[7] + m[10],
            p[0] * m[2] + p[1] * m[5] + p[2] * m[8] + m[11],
        ]
    }
    /// Primero `self`, despues `then`.
    fn then(&self, then: &Xf) -> Xf {
        let a = &self.0;
        let b = &then.0;
        let mut r = [0.0; 12];
        for row in 0..3 {
            for col in 0..3 {
                r[row * 3 + col] = (0..3).map(|k| a[row * 3 + k] * b[k * 3 + col]).sum();
            }
        }
        let t = then.apply([a[9], a[10], a[11]]);
        r[9..12].copy_from_slice(&t);
        Xf(r)
    }
}

struct Component {
    object: String,
    path: Option<String>,
    xf: Xf,
}

#[derive(Default)]
struct Object {
    vertices: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    components: Vec<Component>,
}

struct ModelFile {
    unit: f64,
    objects: HashMap<String, Object>,
    items: Vec<Component>,
}

fn unit_scale(unit: &str) -> f64 {
    match unit {
        "micron" => 0.001,
        "centimeter" => 10.0,
        "inch" => 25.4,
        "foot" => 304.8,
        "meter" => 1000.0,
        _ => 1.0, // millimeter (por defecto)
    }
}

fn parse_model(xml: &str) -> io::Result<ModelFile> {
    let mut mf = ModelFile {
        unit: 1.0,
        objects: HashMap::new(),
        items: Vec::new(),
    };
    let mut current: Option<(String, Object)> = None;
    let num = |t: &Tag, k: &str| -> io::Result<f64> {
        t.attr(k)
            .and_then(|v| v.trim().parse().ok())
            .ok_or_else(|| bad(format!("<{}> sin {k} valido", t.name)))
    };
    let idx = |t: &Tag, k: &str| -> io::Result<u32> {
        t.attr(k)
            .and_then(|v| v.trim().parse().ok())
            .ok_or_else(|| bad(format!("<{}> sin {k} valido", t.name)))
    };
    for_each_tag(xml, |t| {
        match (t.name, t.closing) {
            ("model", false) => mf.unit = unit_scale(t.attr("unit").unwrap_or("millimeter")),
            ("object", false) => {
                let id = t.attr("id").ok_or_else(|| bad("<object> sin id"))?;
                // Los soportes modelados no forman parte de la pieza.
                let kind = t.attr("type").unwrap_or("model");
                let obj = Object::default();
                if kind == "support" || kind == "solidsupport" {
                    current = Some((format!("#ignorado#{id}"), obj));
                } else {
                    current = Some((id.to_string(), obj));
                }
                if t.self_closing
                    && let Some((id, o)) = current.take()
                {
                    mf.objects.insert(id, o);
                }
            }
            ("object", true) => {
                if let Some((id, o)) = current.take() {
                    mf.objects.insert(id, o);
                }
            }
            ("vertex", false) => {
                if let Some((_, o)) = current.as_mut() {
                    o.vertices
                        .push([num(&t, "x")?, num(&t, "y")?, num(&t, "z")?]);
                }
            }
            ("triangle", false) => {
                if let Some((_, o)) = current.as_mut() {
                    o.triangles
                        .push([idx(&t, "v1")?, idx(&t, "v2")?, idx(&t, "v3")?]);
                }
            }
            ("component", false) => {
                if let Some((_, o)) = current.as_mut() {
                    o.components.push(Component {
                        object: t
                            .attr("objectid")
                            .ok_or_else(|| bad("<component> sin objectid"))?
                            .to_string(),
                        path: t
                            .attr("path")
                            .map(|p| p.trim_start_matches('/').to_string()),
                        xf: Xf::parse(t.attr("transform"))?,
                    });
                }
            }
            ("item", false) => mf.items.push(Component {
                object: t
                    .attr("objectid")
                    .ok_or_else(|| bad("<item> sin objectid"))?
                    .to_string(),
                path: t
                    .attr("path")
                    .map(|p| p.trim_start_matches('/').to_string()),
                xf: Xf::parse(t.attr("transform"))?,
            }),
            _ => {}
        }
        Ok(())
    })?;
    Ok(mf)
}

/// Fichero de modelo principal segun `_rels/.rels` (o el nombre estandar).
fn root_model(files: &HashMap<String, Vec<u8>>) -> String {
    if let Some(rels) = files.get("_rels/.rels") {
        let xml = String::from_utf8_lossy(rels);
        let mut found = None;
        let _ = for_each_tag(&xml, |t| {
            if t.name == "Relationship" && t.attr("Type").is_some_and(|ty| ty.ends_with("/3dmodel"))
            {
                found = t
                    .attr("Target")
                    .map(|s| s.trim_start_matches('/').to_string());
            }
            Ok(())
        });
        if let Some(f) = found
            && files.contains_key(&f)
        {
            return f;
        }
    }
    "3D/3dmodel.model".to_string()
}

/// Partes que no se imprimen segun la configuracion del slicer
/// (modificadores, volumenes negativos, bloqueadores/forzadores de soporte).
#[derive(Default)]
struct NonModelParts {
    /// Bambu Studio / Orca Slicer (`Metadata/model_settings.config`):
    /// (id del objeto, id de la parte = objectid del componente).
    components: std::collections::HashSet<(String, String)>,
    /// PrusaSlicer (`Metadata/Slic3r_PE_model.config`): rangos de triangulos
    /// (incluidos) de cada objeto.
    triangles: HashMap<String, Vec<(u32, u32)>>,
}

impl NonModelParts {
    fn read(files: &HashMap<String, Vec<u8>>) -> NonModelParts {
        let mut n = NonModelParts::default();
        if let Some(cfg) = files.get("Metadata/model_settings.config") {
            let xml = String::from_utf8_lossy(cfg);
            let mut object: Option<String> = None;
            let _ = for_each_tag(&xml, |t| {
                match (t.name, t.closing) {
                    ("object", false) => object = t.attr("id").map(str::to_string),
                    ("object", true) => object = None,
                    ("part", false) => {
                        let sub = t.attr("subtype").unwrap_or("normal_part");
                        if let (Some(o), Some(id)) = (&object, t.attr("id"))
                            && sub != "normal_part"
                        {
                            n.components.insert((o.clone(), id.to_string()));
                        }
                    }
                    _ => {}
                }
                Ok(())
            });
        }
        if let Some(cfg) = files.get("Metadata/Slic3r_PE_model.config") {
            let xml = String::from_utf8_lossy(cfg);
            let mut object: Option<String> = None;
            let mut volume: Option<(u32, u32)> = None;
            let _ = for_each_tag(&xml, |t| {
                match (t.name, t.closing) {
                    ("object", false) => object = t.attr("id").map(str::to_string),
                    ("object", true) => object = None,
                    ("volume", false) => {
                        let num = |k: &str| t.attr(k).and_then(|v| v.parse().ok());
                        volume = num("firstid").zip(num("lastid"));
                    }
                    ("volume", true) => volume = None,
                    ("metadata", false)
                        if t.attr("type") == Some("volume")
                            && t.attr("key") == Some("volume_type") =>
                    {
                        if let (Some(o), Some(r), Some(v)) = (&object, volume, t.attr("value"))
                            && v != "ModelPart"
                        {
                            n.triangles.entry(o.clone()).or_default().push(r);
                        }
                    }
                    _ => {}
                }
                Ok(())
            });
        }
        n
    }

    fn skip_component(&self, object: &str, part: &str) -> bool {
        self.components
            .contains(&(object.to_string(), part.to_string()))
    }

    fn skip_triangle(&self, object: &str, t: usize) -> bool {
        self.triangles.get(object).is_some_and(|rs| {
            rs.iter()
                .any(|&(a, b)| (a as usize..=b as usize).contains(&t))
        })
    }
}

/// Lee un 3MF y junta en una malla todos los objetos colocados en la cama
/// (`<build><item>`), con sus transformaciones. Ignora los modificadores y
/// volumenes negativos de los proyectos de Bambu Studio, Orca Slicer y
/// PrusaSlicer.
pub fn parse_3mf(data: &[u8]) -> io::Result<Mesh> {
    let files = read_zip(data)?;
    let root = root_model(&files);
    let mut models: HashMap<String, ModelFile> = HashMap::new();
    for (name, content) in &files {
        if name.to_ascii_lowercase().ends_with(".model") {
            let xml =
                std::str::from_utf8(content).map_err(|_| bad(format!("{name} no es UTF-8")))?;
            models.insert(name.clone(), parse_model(xml)?);
        }
    }
    let root_mf = models
        .get(&root)
        .ok_or_else(|| bad(format!("falta el modelo principal {root}")))?;
    let unit = root_mf.unit;
    let skip = NonModelParts::read(&files);

    let mut vertices: Vec<Vec3> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    #[allow(clippy::too_many_arguments)]
    fn add(
        models: &HashMap<String, ModelFile>,
        skip: &NonModelParts,
        root: &str,
        file: &str,
        id: &str,
        xf: &Xf,
        depth: usize,
        vertices: &mut Vec<Vec3>,
        faces: &mut Vec<[u32; 3]>,
    ) -> io::Result<()> {
        if depth > 32 {
            return Err(bad("componentes anidados demasiado profundos (ciclo?)"));
        }
        let Some(obj) = models.get(file).and_then(|m| m.objects.get(id)) else {
            return Err(bad(format!("objeto {id} no encontrado en {file}")));
        };
        let base = vertices.len() as u32;
        let n = obj.vertices.len() as u32;
        vertices.extend(obj.vertices.iter().map(|p| xf.apply(*p)));
        let in_root = file == root;
        for (ti, t) in obj.triangles.iter().enumerate() {
            if in_root && skip.skip_triangle(id, ti) {
                continue;
            }
            if t.iter().any(|&i| i >= n) {
                return Err(bad(format!(
                    "triangulo con indice fuera de rango en objeto {id}"
                )));
            }
            faces.push([t[0] + base, t[1] + base, t[2] + base]);
        }
        for c in &obj.components {
            if in_root && skip.skip_component(id, &c.object) {
                continue;
            }
            let child_file = c.path.as_deref().unwrap_or(file);
            add(
                models,
                skip,
                root,
                child_file,
                &c.object,
                &c.xf.then(xf),
                depth + 1,
                vertices,
                faces,
            )?;
        }
        Ok(())
    }
    for item in &root_mf.items {
        let file = item.path.as_deref().unwrap_or(&root);
        add(
            &models,
            &skip,
            &root,
            file,
            &item.object,
            &item.xf,
            0,
            &mut vertices,
            &mut faces,
        )?;
    }
    if faces.is_empty() {
        return Err(bad("no contiene ninguna malla colocada en la cama"));
    }
    if unit != 1.0 {
        for v in &mut vertices {
            *v = [v[0] * unit, v[1] * unit, v[2] * unit];
        }
    }
    // 3MF ya viene indexado: no se sueldan vertices (pegaria objetos que se
    // tocan y vertices distintos que coinciden en f32) y solo se quitan las
    // caras con un indice repetido. Las de area cero se conservan: quitarlas
    // abriria agujeros en una malla cerrada.
    faces.retain(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2]);
    Ok(Mesh::new(vertices, faces))
}

// ------------------------------------------------------------------ escritura

/// CRC-32 (IEEE) de una entrada del ZIP; los slicers lo comprueban.
fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *e = c;
        }
        t
    });
    !data.iter().fold(!0u32, |c, &b| {
        t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8)
    })
}

/// ZIP con entradas comprimidas (deflate). Sin ZIP64: cada entrada y el
/// total deben quedar por debajo de 4 GB (una malla de 2M caras da ~50 MB).
fn write_zip(entries: &[(&str, &[u8])], level: u8) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, content) in entries {
        let comp = miniz_oxide::deflate::compress_to_vec(content, level);
        if content.len() > u32::MAX as usize || out.len() + comp.len() > u32::MAX as usize {
            return Err(bad("malla demasiado grande para 3MF sin ZIP64"));
        }
        let crc = crc32(content);
        let offset = out.len() as u32;
        let fixed = |sig: &[u8; 4], central: bool| {
            let mut h = sig.to_vec();
            if central {
                h.extend_from_slice(&20u16.to_le_bytes()); // version made by
            }
            h.extend_from_slice(&20u16.to_le_bytes()); // version needed
            h.extend_from_slice(&0u16.to_le_bytes()); // flags
            h.extend_from_slice(&8u16.to_le_bytes()); // deflate
            h.extend_from_slice(&0u32.to_le_bytes()); // hora/fecha
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            h.extend_from_slice(&(content.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // extra
            h
        };
        out.extend_from_slice(&fixed(b"PK\x03\x04", false));
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&comp);
        central.extend_from_slice(&fixed(b"PK\x01\x02", true));
        central.extend_from_slice(&[0; 10]); // comentario, disco, attrs internos (2+2+2) y externos (4)
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    Ok(out)
}

/// Escribe la malla como 3MF (un objeto, en milimetros).
pub fn to_3mf(mesh: &Mesh, name: &str) -> io::Result<Vec<u8>> {
    to_3mf_parts(mesh, &[(0..mesh.vertices.len(), 0..mesh.faces.len())], name)
}

/// Escribe la malla como 3MF con un objeto por pieza. Cada pieza es un rango
/// contiguo de vertices y de caras (las caras solo usan vertices de su
/// rango). Coordenadas con la precision de f32 (como en STL).
pub fn to_3mf_parts(
    mesh: &Mesh,
    parts: &[(std::ops::Range<usize>, std::ops::Range<usize>)],
    name: &str,
) -> io::Result<Vec<u8>> {
    use std::fmt::Write;
    let esc: String = name
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | '&' | '"' | '\''))
        .collect();
    let mut xml = String::with_capacity(mesh.vertices.len() * 48 + mesh.faces.len() * 44 + 1024);
    xml.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"es-ES\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n\
         <metadata name=\"Application\">MallaVoronoi</metadata>\n\
         <resources>\n",
    );
    for (k, (vr, fr)) in parts.iter().enumerate() {
        let label = if parts.len() > 1 {
            format!("{esc} {}", k + 1)
        } else {
            esc.clone()
        };
        let _ = writeln!(
            xml,
            "<object id=\"{}\" type=\"model\" name=\"{label}\"><mesh><vertices>",
            k + 1
        );
        for v in &mesh.vertices[vr.clone()] {
            let _ = writeln!(
                xml,
                "<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",
                v[0] as f32, v[1] as f32, v[2] as f32
            );
        }
        xml.push_str("</vertices><triangles>\n");
        let base = vr.start as u32;
        for f in &mesh.faces[fr.clone()] {
            if f.iter()
                .any(|&i| (i as usize) < vr.start || (i as usize) >= vr.end)
            {
                return Err(bad("pieza con caras fuera de su rango de vertices"));
            }
            let _ = writeln!(
                xml,
                "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>",
                f[0] - base,
                f[1] - base,
                f[2] - base
            );
        }
        xml.push_str("</triangles></mesh></object>\n");
    }
    xml.push_str("</resources>\n<build>\n");
    for k in 0..parts.len() {
        let _ = writeln!(xml, "<item objectid=\"{}\"/>", k + 1);
    }
    xml.push_str("</build>\n</model>\n");

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>\
        </Types>\n";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" \
        Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\
        </Relationships>\n";
    // Nivel 3: buen equilibrio entre tamano y tiempo para ~150 MB de XML.
    write_zip(
        &[
            ("[Content_Types].xml", content_types.as_bytes()),
            ("_rels/.rels", rels.as_bytes()),
            ("3D/3dmodel.model", xml.as_bytes()),
        ],
        3,
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn crc32_de_referencia() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn exportar_y_volver_a_leer() {
        let paths = vec![vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]];
        let m = crate::tubes::build_tubes(&paths, &crate::tubes::TubeParams::for_radius(1.0));
        let back = parse_3mf(&to_3mf(&m, "prueba <1>").unwrap()).unwrap();
        assert_eq!(back.faces.len(), m.faces.len());
        assert!(back.is_watertight());
        assert!((back.volume() - m.volume()).abs() / m.volume() < 1e-5);
    }

    /// ZIP minimo con entradas deflate (para tests).
    pub fn make_zip(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, content) in entries {
            let comp = miniz_oxide::deflate::compress_to_vec(content.as_bytes(), 6);
            let offset = out.len() as u32;
            let mut local = vec![0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0];
            local.extend_from_slice(&0u32.to_le_bytes()); // crc (no se comprueba)
            local.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            local.extend_from_slice(&(content.len() as u32).to_le_bytes());
            local.extend_from_slice(&(name.len() as u16).to_le_bytes());
            local.extend_from_slice(&0u16.to_le_bytes());
            local.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&local);
            out.extend_from_slice(&comp);
            let mut c = vec![0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0];
            c.extend_from_slice(&0u32.to_le_bytes());
            c.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            c.extend_from_slice(&(content.len() as u32).to_le_bytes());
            c.extend_from_slice(&(name.len() as u16).to_le_bytes());
            c.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            c.extend_from_slice(&offset.to_le_bytes());
            c.extend_from_slice(name.as_bytes());
            central.extend_from_slice(&c);
        }
        let cd_offset = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0]);
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out
    }

    const TETRA_MESH: &str = r#"<mesh><vertices>
        <vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/>
        <vertex x="0" y="1" z="0"/><vertex x="0" y="0" z="1"/></vertices>
        <triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
        <triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles></mesh>"#;

    #[test]
    fn simple_con_transformacion_y_unidad() {
        let model = format!(
            r#"<?xml version="1.0"?><model unit="centimeter" xmlns="x">
            <resources><object id="1" type="model">{TETRA_MESH}</object></resources>
            <build><item objectid="1" transform="2 0 0 0 2 0 0 0 2 10 0 0"/></build></model>"#
        );
        let zip = make_zip(&[("3D/3dmodel.model", &model)]);
        let m = parse_3mf(&zip).unwrap();
        assert!(m.is_watertight());
        // Escala 2 y cm -> mm (x10): arista 20 mm, volumen 20^3/6.
        assert!((m.volume() - 8000.0 / 6.0).abs() < 1e-6, "{}", m.volume());
        let (lo, _) = m.bounds();
        assert!((lo[0] - 100.0).abs() < 1e-9);
    }

    #[test]
    fn componentes_en_otro_fichero_como_bambu() {
        let root = r#"<model unit="millimeter" xmlns:p="p">
            <resources><object id="2" type="model"><components>
              <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
              <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 5 0 0"/>
            </components></object></resources>
            <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 100 100 0"/></build></model>"#;
        let obj = format!(
            r#"<model unit="millimeter"><resources><object id="1" type="model">{TETRA_MESH}</object></resources></model>"#
        );
        let rels = r#"<Relationships><Relationship Target="/3D/3dmodel.model" Id="r0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
        let zip = make_zip(&[
            ("_rels/.rels", rels),
            ("3D/3dmodel.model", root),
            ("3D/Objects/object_1.model", &obj),
        ]);
        let m = parse_3mf(&zip).unwrap();
        assert_eq!(m.faces.len(), 8);
        assert!((m.volume() - 2.0 / 6.0).abs() < 1e-9);
        let (lo, hi) = m.bounds();
        assert!((lo[0] - 100.0).abs() < 1e-9 && (hi[0] - 106.0).abs() < 1e-9);
    }

    #[test]
    fn varias_piezas_y_modificadores() {
        // Dos piezas en un 3MF de salida -> dos objetos al releer, en su sitio.
        let a = crate::tubes::build_tubes(
            &[vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]],
            &crate::tubes::TubeParams::for_radius(1.0),
        );
        let mut m = a.clone();
        let (v0, f0) = (m.vertices.len(), m.faces.len());
        let mut b = a.clone();
        for v in &mut b.vertices {
            v[1] += 20.0;
        }
        m.append(&b);
        let parts = [(0..v0, 0..f0), (v0..m.vertices.len(), f0..m.faces.len())];
        let zip = to_3mf_parts(&m, &parts, "pieza").unwrap();
        let back = parse_3mf(&zip).unwrap();
        assert_eq!(back.faces.len(), m.faces.len());
        assert_eq!(back.split_components().len(), 2);

        // Proyecto tipo Bambu/Orca: la parte 2 es un modificador -> se ignora.
        let root = r#"<model unit="millimeter" xmlns:p="p"><resources>
            <object id="5" type="model"><components>
              <component p:path="/3D/Objects/o.model" objectid="1"/>
              <component p:path="/3D/Objects/o.model" objectid="2" transform="1 0 0 0 1 0 0 0 1 50 0 0"/>
            </components></object></resources>
            <build><item objectid="5"/></build></model>"#;
        let obj = format!(
            r#"<model unit="millimeter"><resources><object id="1" type="model">{TETRA_MESH}</object><object id="2" type="model">{TETRA_MESH}</object></resources></model>"#
        );
        let cfg = r#"<config><object id="5"><part id="1" subtype="normal_part"/><part id="2" subtype="modifier_part"/></object></config>"#;
        let zip = make_zip(&[
            ("3D/3dmodel.model", root),
            ("3D/Objects/o.model", &obj),
            ("Metadata/model_settings.config", cfg),
        ]);
        let m = parse_3mf(&zip).unwrap();
        assert_eq!(m.faces.len(), 4, "el modificador no se carga");

        // Proyecto tipo PrusaSlicer: triangulos 4-7 son un volumen negativo.
        let mesh2 = TETRA_MESH.replace("</triangles>", r#"<triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles>"#);
        let root = format!(
            r#"<model unit="millimeter"><resources><object id="1" type="model">{mesh2}</object></resources><build><item objectid="1"/></build></model>"#
        );
        let cfg = r#"<config><object id="1"><volume firstid="0" lastid="3"><metadata type="volume" key="volume_type" value="ModelPart"/></volume><volume firstid="4" lastid="7"><metadata type="volume" key="volume_type" value="NegativeVolume"/></volume></object></config>"#;
        let zip = make_zip(&[
            ("3D/3dmodel.model", &root),
            ("Metadata/Slic3r_PE_model.config", cfg),
        ]);
        assert_eq!(
            parse_3mf(&zip).unwrap().faces.len(),
            4,
            "el volumen negativo no se carga"
        );
    }

    #[test]
    fn composicion_de_transformaciones() {
        let a = Xf([0., 1., 0., -1., 0., 0., 0., 0., 1., 1., 0., 0.]); // giro 90 + x+1
        let b = Xf([1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 5., 0.]); // y+5
        let p = [1.0, 0.0, 0.0];
        assert_eq!(a.then(&b).apply(p), b.apply(a.apply(p)));
    }

    #[test]
    fn errores_claros() {
        assert!(parse_3mf(b"no es un zip").is_err());
        let zip = make_zip(&[("3D/3dmodel.model", "<model><resources/><build/></model>")]);
        assert!(parse_3mf(&zip).is_err());
    }
}
