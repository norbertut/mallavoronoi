//! Lectura y escritura de mallas: STL (ascii/binario), PLY (ascii/binario),
//! OBJ, OFF y 3MF (en threemf.rs). Salida: STL binario, 3MF y PLY binario.
//!
//! DAE y 3DS no se soportan.

use crate::mesh::{Mesh, Vec3};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub const SUPPORTED_INPUT: &[&str] = &["stl", "3mf", "ply", "obj", "off"];
pub const SUPPORTED_OUTPUT: &[&str] = &["stl", "3mf", "ply"];

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Carga una malla segun la extension. Siempre devuelve vertices soldados y
/// sin caras degeneradas.
pub fn load(path: &Path) -> io::Result<Mesh> {
    load_bytes(&fs::read(path)?, &extension(path))
}

/// Carga una malla desde memoria; `ext` sin punto ("stl", "ply"...).
pub fn load_bytes(data: &[u8], ext: &str) -> io::Result<Mesh> {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    let mesh = match ext.as_str() {
        "stl" => parse_stl(data)?,
        "ply" => parse_ply(data)?,
        "obj" => parse_obj(&String::from_utf8_lossy(data))?,
        "off" => parse_off(&String::from_utf8_lossy(data))?,
        "3mf" => crate::threemf::parse_3mf(data)?,
        _ => {
            return Err(bad(format!(
                "Formato no soportado: .{ext}. Validos: {}",
                SUPPORTED_INPUT.join(", ")
            )));
        }
    };
    if mesh.faces.is_empty() {
        return Err(bad("El archivo no contiene una malla triangular valida."));
    }
    Ok(mesh)
}

/// Guarda segun la extension (stl o ply).
pub fn save(mesh: &Mesh, path: &Path) -> io::Result<()> {
    fs::write(path, to_bytes(mesh, &extension(path))?)
}

/// Serializa a STL o PLY binario; `ext` sin punto.
pub fn to_bytes(mesh: &Mesh, ext: &str) -> io::Result<Vec<u8>> {
    match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "stl" => Ok(to_stl_binary(mesh)),
        "ply" => Ok(to_ply_binary(mesh)),
        "3mf" => crate::threemf::to_3mf(mesh, "MallaVoronoi"),
        e => Err(bad(format!(
            "Formato de salida no soportado: .{e}. Validos: {}",
            SUPPORTED_OUTPUT.join(", ")
        ))),
    }
}

// ---------------------------------------------------------------- STL

pub fn parse_stl(data: &[u8]) -> io::Result<Mesh> {
    let is_binary = data.len() >= 84 && {
        let n = u32::from_le_bytes(data[80..84].try_into().unwrap()) as usize;
        84 + 50 * n == data.len()
    };
    if is_binary {
        let n = (data.len() - 84) / 50;
        let mut tris = Vec::with_capacity(n);
        for i in 0..n {
            let rec = &data[84 + 50 * i..84 + 50 * (i + 1)];
            let f = |o: usize| f32::from_le_bytes(rec[o..o + 4].try_into().unwrap()) as f64;
            // 12 bytes de normal (ignorada), 3 vertices, 2 bytes de atributo
            tris.push([
                [f(12), f(16), f(20)],
                [f(24), f(28), f(32)],
                [f(36), f(40), f(44)],
            ]);
        }
        return Ok(Mesh::from_triangle_soup(&tris));
    }
    let text = String::from_utf8_lossy(data);
    if !text.trim_start().starts_with("solid") {
        return Err(bad("STL no reconocido (ni binario ni ascii)."));
    }
    let mut tris = Vec::new();
    let mut cur: Vec<Vec3> = Vec::with_capacity(3);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("vertex") => {
                let v = parse_xyz(&mut it)
                    .ok_or_else(|| bad(format!("STL: vertice invalido: {line}")))?;
                cur.push(v);
            }
            Some("endfacet") => {
                if cur.len() >= 3 {
                    for k in 1..cur.len() - 1 {
                        tris.push([cur[0], cur[k], cur[k + 1]]);
                    }
                }
                cur.clear();
            }
            _ => {}
        }
    }
    Ok(Mesh::from_triangle_soup(&tris))
}

pub fn to_stl_binary(mesh: &Mesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(84 + 50 * mesh.faces.len());
    let mut header = [0u8; 80];
    let tag = b"MallaVoronoi";
    header[..tag.len()].copy_from_slice(tag);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(mesh.faces.len() as u32).to_le_bytes());
    for f in 0..mesh.faces.len() {
        let [a, b, c] = mesh.triangle(f);
        let n = crate::mesh::cross(crate::mesh::sub(b, a), crate::mesh::sub(c, a));
        let l = crate::mesh::norm(n);
        let n = if l > 0.0 {
            crate::mesh::scale(n, 1.0 / l)
        } else {
            n
        };
        for v in [n, a, b, c] {
            for x in v {
                out.extend_from_slice(&(x as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&[0, 0]);
    }
    out
}

fn parse_xyz<'a>(it: &mut impl Iterator<Item = &'a str>) -> Option<Vec3> {
    let x = it.next()?.parse().ok()?;
    let y = it.next()?.parse().ok()?;
    let z = it.next()?.parse().ok()?;
    Some([x, y, z])
}

// ---------------------------------------------------------------- PLY

#[derive(Clone, Copy, Debug)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Scalar {
    fn parse(s: &str) -> Option<Scalar> {
        Some(match s {
            "char" | "int8" => Scalar::I8,
            "uchar" | "uint8" => Scalar::U8,
            "short" | "int16" => Scalar::I16,
            "ushort" | "uint16" => Scalar::U16,
            "int" | "int32" => Scalar::I32,
            "uint" | "uint32" => Scalar::U32,
            "float" | "float32" => Scalar::F32,
            "double" | "float64" => Scalar::F64,
            _ => return None,
        })
    }
    fn size(self) -> usize {
        match self {
            Scalar::I8 | Scalar::U8 => 1,
            Scalar::I16 | Scalar::U16 => 2,
            Scalar::I32 | Scalar::U32 | Scalar::F32 => 4,
            Scalar::F64 => 8,
        }
    }
    fn read(self, b: &[u8], big: bool) -> f64 {
        macro_rules! rd {
            ($t:ty, $n:expr) => {{
                let a: [u8; $n] = b[..$n].try_into().unwrap();
                (if big {
                    <$t>::from_be_bytes(a)
                } else {
                    <$t>::from_le_bytes(a)
                }) as f64
            }};
        }
        match self {
            Scalar::I8 => b[0] as i8 as f64,
            Scalar::U8 => b[0] as f64,
            Scalar::I16 => rd!(i16, 2),
            Scalar::U16 => rd!(u16, 2),
            Scalar::I32 => rd!(i32, 4),
            Scalar::U32 => rd!(u32, 4),
            Scalar::F32 => rd!(f32, 4),
            Scalar::F64 => rd!(f64, 8),
        }
    }
}

#[derive(Debug)]
enum Prop {
    Scalar(String, Scalar),
    List(String, Scalar, Scalar),
}

#[derive(Debug)]
struct Element {
    name: String,
    count: usize,
    props: Vec<Prop>,
}

#[derive(PartialEq)]
enum PlyFormat {
    Ascii,
    BinLe,
    BinBe,
}

/// Lector de valores PLY independiente del formato (ascii o binario).
struct PlyReader<'a> {
    data: &'a [u8],
    pos: usize,
    fmt: PlyFormat,
    tokens: Option<std::str::SplitAsciiWhitespace<'a>>,
}

impl<'a> PlyReader<'a> {
    fn value(&mut self, t: Scalar) -> io::Result<f64> {
        if let Some(tok) = self.tokens.as_mut() {
            let s = tok.next().ok_or_else(|| bad("PLY: datos truncados"))?;
            return s
                .parse::<f64>()
                .map_err(|_| bad(format!("PLY: valor invalido '{s}'")));
        }
        let n = t.size();
        if self.pos + n > self.data.len() {
            return Err(bad("PLY: datos truncados"));
        }
        let v = t.read(&self.data[self.pos..], self.fmt == PlyFormat::BinBe);
        self.pos += n;
        Ok(v)
    }
}

pub fn parse_ply(data: &[u8]) -> io::Result<Mesh> {
    let marker = b"end_header";
    let hdr_end = data
        .windows(marker.len())
        .position(|w| w == marker)
        .ok_or_else(|| bad("PLY: falta end_header"))?;
    // El cuerpo empieza tras el salto de linea que sigue a end_header.
    let mut body = hdr_end + marker.len();
    while body < data.len() && data[body] != b'\n' {
        body += 1;
    }
    body += 1;

    let header = String::from_utf8_lossy(&data[..hdr_end]);
    let mut lines = header.lines();
    if lines.next().map(str::trim) != Some("ply") {
        return Err(bad("PLY: cabecera invalida"));
    }
    let mut fmt = None;
    let mut elements: Vec<Element> = Vec::new();
    for line in lines {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.as_slice() {
            ["format", f, ..] => {
                fmt = Some(match *f {
                    "ascii" => PlyFormat::Ascii,
                    "binary_little_endian" => PlyFormat::BinLe,
                    "binary_big_endian" => PlyFormat::BinBe,
                    _ => return Err(bad(format!("PLY: formato desconocido {f}"))),
                })
            }
            ["element", name, count] => elements.push(Element {
                name: name.to_string(),
                count: count.parse().map_err(|_| bad("PLY: cuenta invalida"))?,
                props: Vec::new(),
            }),
            ["property", "list", ct, it, name] => {
                let el = elements
                    .last_mut()
                    .ok_or_else(|| bad("PLY: propiedad sin elemento"))?;
                let ct = Scalar::parse(ct).ok_or_else(|| bad(format!("PLY: tipo {ct}")))?;
                let it = Scalar::parse(it).ok_or_else(|| bad(format!("PLY: tipo {it}")))?;
                el.props.push(Prop::List(name.to_string(), ct, it));
            }
            ["property", t, name] => {
                let el = elements
                    .last_mut()
                    .ok_or_else(|| bad("PLY: propiedad sin elemento"))?;
                let t = Scalar::parse(t).ok_or_else(|| bad(format!("PLY: tipo {t}")))?;
                el.props.push(Prop::Scalar(name.to_string(), t));
            }
            _ => {} // comment, obj_info, lineas vacias
        }
    }
    let fmt = fmt.ok_or_else(|| bad("PLY: falta linea format"))?;
    let body = data.get(body..).unwrap_or(&[]);
    let mut rd = PlyReader {
        data: body,
        pos: 0,
        tokens: None,
        fmt,
    };
    let text;
    if rd.fmt == PlyFormat::Ascii {
        text = std::str::from_utf8(body).map_err(|_| bad("PLY ascii: texto invalido"))?;
        rd.tokens = Some(text.split_ascii_whitespace());
    }

    let mut vertices: Vec<Vec3> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for el in &elements {
        let is_vertex = el.name == "vertex";
        let is_face = el.name == "face";
        if is_vertex {
            vertices.reserve(el.count);
        }
        for _ in 0..el.count {
            let mut p = [0.0; 3];
            for prop in &el.props {
                match prop {
                    Prop::Scalar(name, t) => {
                        let v = rd.value(*t)?;
                        if is_vertex {
                            match name.as_str() {
                                "x" => p[0] = v,
                                "y" => p[1] = v,
                                "z" => p[2] = v,
                                _ => {}
                            }
                        }
                    }
                    Prop::List(name, ct, it) => {
                        let n = rd.value(*ct)? as usize;
                        let mut idx = Vec::with_capacity(n);
                        for _ in 0..n {
                            idx.push(rd.value(*it)? as u32);
                        }
                        let wanted =
                            is_face && (name == "vertex_indices" || name == "vertex_index");
                        if wanted && n >= 3 {
                            for k in 1..n - 1 {
                                faces.push([idx[0], idx[k], idx[k + 1]]);
                            }
                        }
                    }
                }
            }
            if is_vertex {
                vertices.push(p);
            }
        }
    }
    build_indexed(vertices, faces, "PLY")
}

pub fn to_ply_binary(mesh: &Mesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(200 + mesh.vertices.len() * 12 + mesh.faces.len() * 13);
    write!(
        out,
        "ply\nformat binary_little_endian 1.0\ncomment MallaVoronoi\n\
         element vertex {}\nproperty float x\nproperty float y\nproperty float z\n\
         element face {}\nproperty list uchar int vertex_indices\nend_header\n",
        mesh.vertices.len(),
        mesh.faces.len()
    )
    .unwrap();
    for v in &mesh.vertices {
        for x in v {
            out.extend_from_slice(&(*x as f32).to_le_bytes());
        }
    }
    for f in &mesh.faces {
        out.push(3);
        for i in f {
            out.extend_from_slice(&(*i as i32).to_le_bytes());
        }
    }
    out
}

// ---------------------------------------------------------------- OBJ / OFF

pub fn parse_obj(text: &str) -> io::Result<Mesh> {
    let mut vertices: Vec<Vec3> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => vertices.push(
                parse_xyz(&mut it).ok_or_else(|| bad(format!("OBJ: vertice invalido: {line}")))?,
            ),
            Some("f") => {
                let mut idx = Vec::new();
                for tok in it {
                    // "a", "a/b", "a//c", "a/b/c"; indices desde 1, negativos = relativos
                    let first = tok.split('/').next().unwrap_or("");
                    let i: i64 = first
                        .parse()
                        .map_err(|_| bad(format!("OBJ: cara invalida: {line}")))?;
                    let i = if i < 0 {
                        vertices.len() as i64 + i
                    } else {
                        i - 1
                    };
                    if i < 0 {
                        return Err(bad(format!("OBJ: indice fuera de rango: {line}")));
                    }
                    idx.push(i as u32);
                }
                for k in 1..idx.len().saturating_sub(1) {
                    faces.push([idx[0], idx[k], idx[k + 1]]);
                }
            }
            _ => {}
        }
    }
    build_indexed(vertices, faces, "OBJ")
}

pub fn parse_off(text: &str) -> io::Result<Mesh> {
    let mut tok = text
        .lines()
        .map(|l| l.split('#').next().unwrap_or(""))
        .flat_map(str::split_whitespace);
    let head = tok.next().ok_or_else(|| bad("OFF vacio"))?;
    let mut num = |what: &str| -> io::Result<f64> {
        tok.next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| bad(format!("OFF: {what} invalido")))
    };
    // La cabecera puede ser "OFF" o "OFF" pegado a los contadores en la misma linea.
    let nv = if head == "OFF" {
        num("numero de vertices")?
    } else if let Some(rest) = head.strip_prefix("OFF") {
        rest.parse().map_err(|_| bad("OFF: cabecera invalida"))?
    } else {
        return Err(bad("OFF: cabecera invalida"));
    } as usize;
    let nf = num("numero de caras")? as usize;
    let _ne = num("numero de aristas")?;
    let mut vertices = Vec::with_capacity(nv);
    for _ in 0..nv {
        vertices.push([num("x")?, num("y")?, num("z")?]);
    }
    let mut faces = Vec::with_capacity(nf);
    for _ in 0..nf {
        let n = num("tamano de cara")? as usize;
        let mut idx = Vec::with_capacity(n);
        for _ in 0..n {
            idx.push(num("indice")? as u32);
        }
        for k in 1..n.saturating_sub(1) {
            faces.push([idx[0], idx[k], idx[k + 1]]);
        }
        // Colores opcionales al final de la linea: se pierden en el flujo de
        // tokens, asi que OFF con color por cara no se soporta.
    }
    build_indexed(vertices, faces, "OFF")
}

fn build_indexed(vertices: Vec<Vec3>, faces: Vec<[u32; 3]>, fmt: &str) -> io::Result<Mesh> {
    let n = vertices.len() as u32;
    if let Some(f) = faces.iter().find(|f| f.iter().any(|&i| i >= n)) {
        return Err(bad(format!(
            "{fmt}: indice de vertice fuera de rango en cara {f:?}"
        )));
    }
    let mut m = Mesh::new(vertices, faces);
    m.weld();
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Mesh {
        let v = vec![
            [0., 0., 0.],
            [1., 0., 0.],
            [1., 1., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [1., 0., 1.],
            [1., 1., 1.],
            [0., 1., 1.],
        ];
        let f = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        Mesh::new(v, f)
    }

    fn same_geometry(a: &Mesh, b: &Mesh) {
        assert_eq!(a.faces.len(), b.faces.len());
        assert_eq!(a.vertices.len(), b.vertices.len());
        assert!((a.area() - b.area()).abs() < 1e-5);
        assert!((a.volume() - b.volume()).abs() < 1e-5);
        assert!(b.is_watertight());
    }

    #[test]
    fn stl_binary_roundtrip() {
        let m = cube();
        let back = parse_stl(&to_stl_binary(&m)).unwrap();
        same_geometry(&m, &back);
    }

    #[test]
    fn stl_ascii() {
        let txt = "solid t\nfacet normal 0 0 0\nouter loop\nvertex 0 0 0\nvertex 1 0 0\n\
                   vertex 0 1 0\nendloop\nendfacet\nendsolid t\n";
        let m = parse_stl(txt.as_bytes()).unwrap();
        assert_eq!(m.faces.len(), 1);
        assert!((m.area() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn ply_binary_roundtrip() {
        let m = cube();
        let back = parse_ply(&to_ply_binary(&m)).unwrap();
        same_geometry(&m, &back);
    }

    #[test]
    fn ply_ascii_with_extra_props_and_quads() {
        let txt = "ply\nformat ascii 1.0\ncomment x\nelement vertex 4\nproperty float x\n\
                   property float y\nproperty float z\nproperty uchar red\nelement face 1\n\
                   property list uchar int vertex_indices\nend_header\n\
                   0 0 0 255\n1 0 0 255\n1 1 0 255\n0 1 0 255\n4 0 1 2 3\n";
        let m = parse_ply(txt.as_bytes()).unwrap();
        assert_eq!(m.faces.len(), 2);
        assert!((m.area() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn obj_with_slashes_and_negative_indices() {
        let txt = "# c\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\n\
                   f 1/1/1 2/2/1 3/3/1\nf -4//1 -2//1 -1//1\n";
        let m = parse_obj(txt).unwrap();
        assert_eq!(m.faces.len(), 2);
        assert!((m.area() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn off_basic() {
        let txt = "OFF\n# comentario\n4 2 0\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n3 0 1 2\n3 0 2 3\n";
        let m = parse_off(txt).unwrap();
        assert!((m.area() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn out_of_range_index_is_error() {
        assert!(parse_obj("v 0 0 0\nf 1 2 3\n").is_err());
    }
}
