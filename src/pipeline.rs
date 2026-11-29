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

use crate::mesh::{self, Mesh};
use crate::tubes::{self, Blend, Reduction, RefineOpts, TubeParams};
use crate::{presets, voronoi};
use std::ops::Range;
use std::time::Instant;

/// Limite de caras al subdividir la entrada (por pieza).
pub const MAX_SUBDIVIDED_FACES: usize = 2_000_000;

/// Por debajo de estas celdas una pieza no se procesa (no caben agujeros).
pub const MIN_CELLS_PER_PIECE: usize = 12;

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
    curves: usize,
    params: TubeParams,
    loose_removed: usize,
    t_voronoi: f64,
}

fn run_piece(
    input: Mesh,
    cells: usize,
    rng: u64,
    opts: &Options,
    refine: &RefineOpts,
) -> Result<PieceResult, String> {
    let t = Instant::now();
    let m = mesh::ensure_resolution(input, cells, MAX_SUBDIVIDED_FACES);
    let c = voronoi::generate_curves(&m, cells, rng, opts.lloyd);
    if c.paths.is_empty() {
        return Err(
            "No se generaron curvas Voronoi (malla demasiado pequena o degenerada).".into(),
        );
    }
    let t_voronoi = t.elapsed().as_secs_f64();
    let r = c.cell_side * opts.radius_frac;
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
        curves: c.paths.len(),
        params: p,
        loose_removed,
        t_voronoi,
    })
}

pub fn run(input: Mesh, opts: &Options) -> Result<Output, String> {
    let t = Instant::now();
    let pieces = input.split_components();
    let areas: Vec<f64> = pieces.iter().map(Mesh::area).collect();
    let total_area: f64 = areas.iter().sum();
    if pieces.is_empty() || total_area <= 0.0 {
        return Err("La malla esta vacia.".into());
    }

    let mut out = Mesh::default();
    let mut parts = Vec::with_capacity(pieces.len());
    let (mut curves, mut loose_removed, mut t_voronoi) = (0, 0, 0.0);
    let mut main: Option<(f64, TubeParams)> = None;
    for (i, (piece, area)) in pieces.into_iter().zip(&areas).enumerate() {
        let share = area / total_area;
        let cells = (opts.cells as f64 * share).round() as usize;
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
            let r = run_piece(piece, cells, opts.rng.wrapping_add(i as u64), opts, &refine)?;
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
        t_total: t.elapsed().as_secs_f64(),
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
