//! Proceso completo malla -> malla Voronoi. Lo usan la CLI y el servidor web,
//! asi los dos dan exactamente el mismo resultado.

use crate::mesh::{self, Mesh};
use crate::tubes::{self, Blend, RefineOpts, TubeParams};
use crate::{presets, voronoi};
use std::time::Instant;

/// Limite de caras al subdividir la entrada.
pub const MAX_SUBDIVIDED_FACES: usize = 2_000_000;

#[derive(Debug, Clone)]
pub struct Options {
    /// Celdas Voronoi reales.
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

pub struct Output {
    pub mesh: Mesh,
    pub curves: usize,
    pub params: TubeParams,
    pub loose_removed: usize,
    pub t_voronoi: f64,
    pub t_total: f64,
}

pub fn run(input: Mesh, opts: &Options) -> Result<Output, String> {
    let t = Instant::now();
    let m = mesh::ensure_resolution(input, opts.cells, MAX_SUBDIVIDED_FACES);
    let c = voronoi::generate_curves(&m, opts.cells, opts.rng, opts.lloyd);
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
    let (mesh, loose_removed) = tubes::build_tubes_refined(&c.paths, &p, &opts.refine);
    if mesh.faces.is_empty() {
        return Err("La malla resultante esta vacia.".into());
    }
    Ok(Output {
        mesh,
        curves: c.paths.len(),
        params: p,
        loose_removed,
        t_voronoi,
        t_total: t.elapsed().as_secs_f64(),
    })
}
