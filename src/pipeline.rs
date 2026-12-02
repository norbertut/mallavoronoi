//! Proceso completo malla -> malla Voronoi. Lo usan la CLI y el servidor web,
//! asi los dos dan exactamente el mismo resultado.
//!
//! Si la entrada tiene varias piezas separadas (varios objetos de un 3MF, o
//! un STL con varias piezas), cada una se procesa por separado y en su sitio:
//! - las celdas se reparten segun el area de cada pieza, asi el tamano de
//!   agujero es el mismo en todas;
//! - el objetivo de caras tambien se reparte por area;
//! - las piezas demasiado pequenas (menos de `MIN_CELLS_PER_PIECE` celdas)
//!   se dejan sin tocar.

use crate::clock::Timer;
use crate::mesh::{self, Mesh};
use crate::rng::Rng;
use crate::tubes::{self, Blend, Reduction, RefineOpts, TubeParams};
use crate::{adaptive, presets, voronoi};
use std::ops::Range;

/// Limite de caras al subdividir la entrada (por pieza).
pub const MAX_SUBDIVIDED_FACES: usize = 2_000_000;

/// Por debajo de estas celdas una pieza no se procesa (no caben agujeros).
pub const MIN_CELLS_PER_PIECE: usize = 12;

/// Tope de celdas en la aplicacion: ~1 GB de memoria por cada 1000 celdas
/// (6,6 GB con 6450). Tambien evita millones de celdas con modelos en
/// metros o pulgadas.
pub const MAX_CELLS: usize = 15_000;

/// Tope de celdas en la version web (memoria de wasm32, ~2 GB).
pub const WEB_MAX_CELLS: usize = 1_200;

#[derive(Debug, Clone)]
pub struct Options {
    /// Celdas Voronoi en total (se reparten entre las piezas por area).
    pub cells: usize,
    /// Semilla del generador aleatorio (mismo valor = mismo resultado).
    pub rng: u64,
    /// Iteraciones de relajacion de Lloyd.
    pub lloyd: usize,
    /// Radio del tubo como fraccion de cell_side.
    pub radius_frac: f64,
    /// Lado del voxel como fraccion del radio (None = por defecto).
    pub voxel_frac: Option<f64>,
    /// Ancho del redondeo de uniones como fraccion del radio (None = defecto).
    pub blend_frac: Option<f64>,
    pub blend_mode: Option<Blend>,
    pub refine: RefineOpts,
    /// Celdas segun el detalle: diferencia maxima de lado entre la celda mas
    /// pequena y la mas grande (None = celdas uniformes).
    pub adaptive: Option<f64>,
    /// Con celdas adaptativas, la celda mas pequena no baja de este numero
    /// de diametros de tubo (el tubo es igual en toda la pieza).
    pub adapt_min: f64,
    /// Diametro del tubo en mm. Si esta, manda: el numero de celdas sale del
    /// area de la pieza (y `cells` no se usa).
    pub tube_mm: Option<f64>,
    /// Con `tube_mm`: multiplicador del lado de celda (menos / mas agujeros).
    pub hole_scale: f64,
    /// Tope de celdas; si se alcanza, las celdas crecen (el tubo no cambia).
    pub max_cells: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            cells: presets::DEFAULT_CELLS,
            rng: 1,
            lloyd: presets::DEFAULT_LLOYD,
            radius_frac: presets::DEFAULT_RADIUS_FRAC,
            voxel_frac: None,
            blend_frac: None,
            blend_mode: None,
            refine: RefineOpts::default(),
            adaptive: None,
            adapt_min: adaptive::MIN_DIAMETERS,
            tube_mm: None,
            hole_scale: 1.0,
            max_cells: MAX_CELLS,
        }
    }
}

/// Una pieza dentro de la malla de salida (rangos contiguos).
#[derive(Debug, Clone)]
pub struct Part {
    pub vertices: Range<usize>,
    pub faces: Range<usize>,
    /// false = pieza demasiado pequena, se ha dejado como estaba.
    pub processed: bool,
}

pub struct Output {
    /// Todas las piezas juntas, en su sitio.
    pub mesh: Mesh,
    pub parts: Vec<Part>,
    pub curves: usize,
    /// Parametros de la pieza mas grande (para informar).
    pub params: TubeParams,
    pub loose_removed: usize,
    pub t_voronoi: f64,
    pub t_total: f64,
    /// Celdas usadas en total.
    pub cells: usize,
    /// Se alcanzo `max_cells`: los agujeros salen mas grandes de lo normal.
    pub cells_capped: bool,
}

impl Output {
    pub fn untouched(&self) -> usize {
        self.parts.iter().filter(|p| !p.processed).count()
    }

    /// Grosor medio del tubo (4V/A) de las piezas procesadas; las que se han
    /// dejado sin tocar no cuentan.
    pub fn tube_diameter(&self) -> f64 {
        let (mut area, mut volume) = (0.0, 0.0);
        for p in self.parts.iter().filter(|p| p.processed) {
            for f in p.faces.clone() {
                let [a, b, c] = self.mesh.triangle(f);
                area += self.mesh.face_area(f);
                volume += crate::mesh::dot(a, crate::mesh::cross(b, c)) / 6.0;
            }
        }
        if area > 0.0 { 4.0 * volume / area } else { 0.0 }
    }
}

struct PieceResult {
    mesh: Mesh,
    /// Celdas usadas (con celdas segun el detalle salen del mapa de detalle).
    cells: usize,
    /// Se alcanzo el tope de celdas de la pieza.
    capped: bool,
    curves: usize,
    params: TubeParams,
    loose_removed: usize,
    t_voronoi: f64,
}

fn run_piece(
    input: Mesh,
    cells: usize,
    rng: u64,
    max_cells: usize,
    opts: &Options,
    refine: &RefineOpts,
) -> Result<PieceResult, String> {
    let t = Timer::start();
    let (c, ref_side, used, capped) = match opts.adaptive {
        Some(max_rel) => adaptive_curves(input, cells, rng, max_cells, opts, max_rel),
        None => {
            let m = mesh::ensure_resolution(input, cells, MAX_SUBDIVIDED_FACES);
            let c = voronoi::generate_curves(&m, cells, rng, opts.lloyd);
            let side = c.cell_side;
            (c, side, cells, false)
        }
    };
    if c.paths.is_empty() {
        return Err(
            "No se generaron curvas Voronoi (malla demasiado pequena o degenerada).".into(),
        );
    }
    let t_voronoi = t.secs();
    // Con grosor en mm el tubo es exactamente ese, aunque se haya llegado
    // al tope de celdas (entonces crecen los agujeros, no el tubo).
    let r = match opts.tube_mm {
        Some(d) => d / 2.0,
        None => ref_side * opts.radius_frac,
    };
    let mut p = TubeParams::for_radius(r);
    if let Some(v) = opts.voxel_frac {
        p.voxel = v * r;
    }
    if let Some(k) = opts.blend_frac {
        p.blend = k * r;
    }
    if let Some(mode) = opts.blend_mode {
        p.mode = mode;
    }
    let (mesh, loose_removed) = tubes::build_tubes_refined(&c.paths, &p, refine);
    if mesh.faces.is_empty() {
        return Err("La malla resultante esta vacia.".into());
    }
    Ok(PieceResult {
        mesh,
        cells: used,
        capped,
        curves: c.paths.len(),
        params: p,
        loose_removed,
        t_voronoi,
    })
}

/// Curvas con celdas segun el detalle (ver `adaptive`). `cells` son las
/// celdas uniformes (fijan la celda estandar y el tubo); las celdas reales
/// salen del mapa de detalle: lado entre `adapt_min` diametros de tubo y
/// `max_rel` veces la celda estandar. Devuelve las curvas, el lado de
/// referencia del tubo (el estandar, igual en toda la pieza), las celdas
/// usadas y si se llego a `max_cells`.
fn adaptive_curves(
    input: Mesh,
    cells: usize,
    rng: u64,
    max_cells: usize,
    opts: &Options,
    max_rel: f64,
) -> (voronoi::VoronoiCurves, f64, usize, bool) {
    let area = input.area();
    let cell_side = (area / cells.max(1) as f64).sqrt();
    let diameter = opts.tube_mm.unwrap_or(2.0 * opts.radius_frac * cell_side);
    let min_side = (opts.adapt_min * diameter).min(cell_side);
    let max_side = max_rel.max(1.0) * cell_side;
    // Resolucion suficiente para las celdas mas pequenas.
    let fine = (area / (min_side * min_side)) as usize;
    let m = mesh::ensure_resolution(input, fine, MAX_SUBDIVIDED_FACES);
    let t = adaptive::detail_level(&m, cell_side);
    let mut sides = adaptive::sides_from_detail(&t, min_side, max_side);
    let mut n = adaptive::cell_count(&m, &sides);
    // Tope de memoria: si hay demasiado detalle, todas las celdas crecen
    // (el tubo no cambia).
    let capped = n > max_cells as f64;
    if capped {
        let k = (n / max_cells as f64).sqrt();
        sides.iter_mut().for_each(|s| *s *= k);
        n = max_cells as f64;
    }
    let count = (n.round() as usize).max(MIN_CELLS_PER_PIECE);
    let mut seeds = adaptive::sample_seeds(&m, &sides, count, &mut Rng::new(rng));
    adaptive::lloyd_weighted(&m, &sides, &mut seeds, opts.lloyd);
    let spacing = adaptive::side_percentile(&m, &sides, 0.02) / 6.0;
    let biggest = sides.iter().copied().fold(0.0, f64::max);
    let used = seeds.len();
    (
        voronoi::curves_from_seeds(&m, seeds, cell_side, spacing, biggest, diameter),
        cell_side,
        used,
        capped,
    )
}

pub fn run(input: Mesh, opts: &Options) -> Result<Output, String> {
    let t = Timer::start();
    let pieces = input.split_components();
    let areas: Vec<f64> = pieces.iter().map(Mesh::area).collect();
    let total_area: f64 = areas.iter().sum();
    if pieces.is_empty() || total_area <= 0.0 {
        return Err("La malla esta vacia.".into());
    }

    // Con grosor en mm, las celdas salen del area: celda estandar de
    // `diametro / (2 * radius_frac)` de lado.
    let wanted = match opts.tube_mm {
        Some(d) => {
            let side = d / (2.0 * opts.radius_frac) * opts.hole_scale;
            ((total_area / (side * side)).round() as usize).max(MIN_CELLS_PER_PIECE)
        }
        None => opts.cells,
    };
    let total_cells = wanted.min(opts.max_cells);

    let mut out = Mesh::default();
    let mut parts = Vec::with_capacity(pieces.len());
    let (mut curves, mut loose_removed, mut t_voronoi) = (0, 0, 0.0);
    let (mut used_cells, mut capped) = (0, total_cells < wanted);
    let mut main: Option<(f64, TubeParams)> = None;
    for (i, (piece, area)) in pieces.into_iter().zip(&areas).enumerate() {
        let share = area / total_area;
        let cells = (total_cells as f64 * share).round() as usize;
        let v0 = out.vertices.len();
        let f0 = out.faces.len();
        let processed = cells >= MIN_CELLS_PER_PIECE;
        if processed {
            let mut refine = opts.refine;
            if let Reduction::Faces(n) = refine.reduction {
                refine.reduction = Reduction::Faces(((n as f64 * share) as usize).max(1000));
            }
            // La primera pieza usa la semilla tal cual: con una sola pieza el
            // resultado es el mismo que antes de separar en piezas.
            let max_cells = ((opts.max_cells as f64 * share) as usize).max(MIN_CELLS_PER_PIECE);
            let rng = opts.rng.wrapping_add(i as u64);
            let r = run_piece(piece, cells, rng, max_cells, opts, &refine)?;
            used_cells += r.cells;
            capped |= r.capped;
            curves += r.curves;
            loose_removed += r.loose_removed;
            t_voronoi += r.t_voronoi;
            if main.as_ref().is_none_or(|(a, _)| area > a) {
                main = Some((*area, r.params));
            }
            out.append(&r.mesh);
        } else {
            out.append(&piece);
        }
        parts.push(Part {
            vertices: v0..out.vertices.len(),
            faces: f0..out.faces.len(),
            processed,
        });
    }
    let Some((_, params)) = main else {
        return Err(format!(
            "Ninguna pieza es lo bastante grande para el numero de agujeros elegido \
             (minimo {MIN_CELLS_PER_PIECE} celdas por pieza). Prueba con mas agujeros."
        ));
    };
    Ok(Output {
        mesh: out,
        parts,
        curves,
        params,
        loose_removed,
        t_voronoi,
        t_total: t.secs(),
        cells: used_cells,
        cells_capped: capped,
    })
}

/// Serializa la salida. En 3MF cada pieza va como un objeto separado; en
/// STL y PLY todas juntas (esos formatos no distinguen objetos).
pub fn encode(out: &Output, ext: &str, name: &str) -> std::io::Result<Vec<u8>> {
    if ext.trim_start_matches('.').eq_ignore_ascii_case("3mf") {
        let ranges: Vec<(Range<usize>, Range<usize>)> = out
            .parts
            .iter()
            .map(|p| (p.vertices.clone(), p.faces.clone()))
            .collect();
        crate::threemf::to_3mf_parts(&out.mesh, &ranges, name)
    } else {
        crate::io::to_bytes(&out.mesh, ext)
    }
}

/// Traduce el formulario a opciones del pipeline.
pub fn options_from_form(field: impl Fn(&str) -> Option<String>) -> Options {
    let text = |k: &str| field(k).unwrap_or_default().trim().to_string();
    let mut o = Options {
        // El grosor del tubo (mm) manda; los agujeros fijan el tamano de
        // celda respecto al tubo.
        tube_mm: Some(presets::tube_mm_for(&text("thick"))),
        hole_scale: presets::hole_scale_for(&text("holes")),
        adaptive: match text("cellSize").as_str() {
            "adaptive" => Some(adaptive::DEFAULT_MAX),
            "adaptive_strong" => Some(adaptive::STRONG_MAX),
            _ => None,
        },
        ..Options::default()
    };
    o.refine.organic_iters = match field("finish").as_deref() {
        Some("soft") => 20,
        Some("exact") => 0,
        _ => RefineOpts::default().organic_iters,
    };
    o.refine.reduction = match field("fileSize").as_deref() {
        Some("small") => Reduction::Faces(1_000_000),
        Some("large") => Reduction::Faces(4_000_000),
        Some("full") => Reduction::None,
        _ => Reduction::Faces(tubes::DEFAULT_TARGET_FACES),
    };
    o
}

/// Caras maximas de la vista previa del navegador.
pub const PREVIEW_FACES: usize = 250_000;

/// Version ligera para el visor: u32 n_vertices, u32 n_caras, f32 x3 por
/// vertice, u32 x3 por cara (little-endian).
pub fn preview_bytes(mesh: &crate::mesh::Mesh) -> Vec<u8> {
    let small;
    let m = if mesh.faces.len() > PREVIEW_FACES {
        small = crate::decimate::decimate(mesh.clone(), PREVIEW_FACES);
        &small
    } else {
        mesh
    };
    let mut out = Vec::with_capacity(8 + m.vertices.len() * 12 + m.faces.len() * 12);
    out.extend_from_slice(&(m.vertices.len() as u32).to_le_bytes());
    out.extend_from_slice(&(m.faces.len() as u32).to_le_bytes());
    for v in &m.vertices {
        for x in v {
            out.extend_from_slice(&(*x as f32).to_le_bytes());
        }
    }
    for f in &m.faces {
        for i in f {
            out.extend_from_slice(&i.to_le_bytes());
        }
    }
    out
}

/// Resumen del resultado en JSON (lo usan el servidor y la version web).
pub fn summary_json(out: &Output, id: &str, filename: &str, nbytes: usize) -> String {
    let (lo, hi) = out.mesh.bounds();
    format!(
        "{{\"id\": \"{id}\", \"filename\": \"{filename}\", \"faces\": {faces}, \
         \"bytes\": {nbytes}, \"seconds\": {secs:.1}, \"cells\": {cells}, \
         \"pieces\": {pieces}, \"untouched\": {untouched}, \"capped\": {capped}, \
         \"tube_mm\": {tube_mm:.3}, \"size_mm\": [{:.1}, {:.1}, {:.1}]}}",
        hi[0] - lo[0],
        hi[1] - lo[1],
        hi[2] - lo[2],
        faces = out.mesh.faces.len(),
        secs = out.t_total,
        pieces = out.parts.len(),
        untouched = out.untouched(),
        cells = out.cells,
        capped = out.cells_capped,
        tube_mm = out.tube_diameter(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tubes::build_tubes;

    /// Dos esferas-capsula separadas (una grande y una diminuta).
    fn two_pieces() -> Mesh {
        let p = TubeParams::for_radius(4.0);
        let mut m = build_tubes(&[vec![[0.0, 0.0, 0.0], [30.0, 0.0, 0.0]]], &p);
        let tiny = build_tubes(
            &[vec![[0.0, 40.0, 0.0], [0.5, 40.0, 0.0]]],
            &TubeParams::for_radius(0.5),
        );
        m.append(&tiny);
        m
    }

    #[test]
    fn piezas_separadas_se_conservan() {
        let input = two_pieces();
        assert_eq!(input.split_components().len(), 2);
        let opts = Options {
            cells: 60,
            refine: RefineOpts {
                reduction: Reduction::None,
                ..RefineOpts::default()
            },
            ..Options::default()
        };
        let out = run(input, &opts).unwrap();
        assert_eq!(out.parts.len(), 2);
        assert!(out.parts[0].processed);
        assert!(!out.parts[1].processed, "la diminuta no se procesa");
        assert_eq!(out.untouched(), 1);
        assert_eq!(
            out.mesh.split_components().len(),
            2,
            "no se pierde ninguna pieza"
        );
        assert!(out.mesh.is_watertight());
        // La pieza diminuta sigue en su sitio.
        let (lo, hi) = out.mesh.bounds();
        assert!(hi[1] > 39.0 && lo[0] < 0.0);
    }

    #[test]
    fn celdas_adaptativas_dan_malla_cerrada() {
        let p = TubeParams::for_radius(4.0);
        let mut input = build_tubes(&[vec![[0.0, 0.0, 0.0], [30.0, 0.0, 0.0]]], &p);
        input.append(&build_tubes(
            &[vec![[34.0, 0.0, 0.0], [60.0, 0.0, 0.0]]],
            &TubeParams::for_radius(1.0),
        ));
        let mut opts = options_from_form(|k| (k == "cellSize").then(|| "adaptive".to_string()));
        assert!(opts.adaptive.is_some());
        let strong =
            options_from_form(|k| (k == "cellSize").then(|| "adaptive_strong".to_string()));
        assert_eq!(strong.adaptive, Some(adaptive::STRONG_MAX));
        opts.tube_mm = None;
        opts.cells = 120;
        opts.refine.reduction = Reduction::None;
        let out = run(input, &opts).unwrap();
        assert!(out.curves > 0);
        assert!(out.mesh.is_watertight());
    }

    #[test]
    fn ninguna_pieza_suficiente_es_error() {
        let tiny = build_tubes(
            &[vec![[0.0, 0.0, 0.0], [0.5, 0.0, 0.0]]],
            &TubeParams::for_radius(0.5),
        );
        let opts = Options {
            cells: 5,
            ..Options::default()
        };
        assert!(run(tiny, &opts).is_err());
    }
}
