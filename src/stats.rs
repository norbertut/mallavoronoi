//! Metricas de una malla Voronoi, para calibrar y detectar regresiones.
//!
//! Generales (cualquier forma):
//! - piezas, cerrada (watertight), area, volumen;
//! - diametro equivalente del tubo = 4 V / A (en un tubo V = pi r^2 L y
//!   A = 2 pi r L). Es el "grosor" de la red;
//! - agujeros = genero topologico de la superficie (Euler: V - E + F = 2 - 2g).
//!   En una red de tubos cerrada cada agujero es un asa.
//!
//! Solo para cilindros (eje Z): se corta la malla con planos horizontales y
//! en cada anillo se miden los huecos entre tubos (arco en mm):
//! - agujeros por anillo, hueco medio y CV del hueco (desviacion / media;
//!   menor = mas uniforme).

use crate::mesh::Mesh;
use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub struct Stats {
    pub faces: usize,
    pub pieces: usize,
    pub watertight: bool,
    pub area: f64,
    pub volume: f64,
    /// 4 V / A.
    pub tube_diameter: f64,
    /// Genero (solo si es cerrada y de una pieza).
    pub holes: Option<i64>,
    pub rings: Option<RingStats>,
}

#[derive(Debug, Clone)]
pub struct RingStats {
    pub n_rings: usize,
    pub holes_min: usize,
    pub holes_max: usize,
    pub holes_mean: f64,
    pub gap_mean: f64,
    pub gap_cv: f64,
}

pub fn count_pieces(mesh: &Mesh) -> usize {
    let n = mesh.vertices.len();
    let mut parent: Vec<u32> = (0..n as u32).collect();
    fn find(p: &mut [u32], mut x: u32) -> u32 {
        while p[x as usize] != x {
            p[x as usize] = p[p[x as usize] as usize];
            x = p[x as usize];
        }
        x
    }
    for f in &mesh.faces {
        let a = find(&mut parent, f[0]);
        for &v in &f[1..] {
            let b = find(&mut parent, v);
            if a != b {
                parent[b as usize] = a;
            }
        }
    }
    let mut roots: Vec<u32> = mesh.faces.iter().map(|f| find(&mut parent, f[0])).collect();
    roots.sort_unstable();
    roots.dedup();
    roots.len()
}

/// Corta con el plano z = h y devuelve los huecos (arco en mm) del anillo.
fn ring_gaps(mesh: &Mesh, h: f64, cx: f64, cy: f64) -> Vec<f64> {
    let mut intervals: Vec<(f64, f64)> = Vec::new();
    let mut radius_sum = 0.0;
    let mut radius_n = 0usize;
    for f in &mesh.faces {
        let p = f.map(|v| mesh.vertices[v as usize]);
        let mut pts = [[0.0f64; 2]; 3];
        let mut k = 0;
        for e in 0..3 {
            let (a, b) = (p[e], p[(e + 1) % 3]);
            let (da, db) = (a[2] - h, b[2] - h);
            if (da < 0.0) != (db < 0.0) && k < 3 {
                let t = da / (da - db);
                pts[k] = [a[0] + t * (b[0] - a[0]) - cx, a[1] + t * (b[1] - a[1]) - cy];
                k += 1;
            }
        }
        if k < 2 {
            continue;
        }
        let ang = |q: [f64; 2]| q[1].atan2(q[0]).rem_euclid(TAU);
        let (mut t0, mut t1) = (ang(pts[0]), ang(pts[1]));
        for q in &pts[..2] {
            radius_sum += (q[0] * q[0] + q[1] * q[1]).sqrt();
            radius_n += 1;
        }
        if t1 < t0 {
            std::mem::swap(&mut t0, &mut t1);
        }
        if t1 - t0 > std::f64::consts::PI {
            // El segmento cruza el angulo 0: dos trozos.
            intervals.push((t1, TAU));
            intervals.push((0.0, t0));
        } else {
            intervals.push((t0, t1));
        }
    }
    if intervals.is_empty() || radius_n == 0 {
        return Vec::new();
    }
    let radius = radius_sum / radius_n as f64;
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in intervals {
        match merged.last_mut() {
            Some(last) if s <= last.1 + 1e-9 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    // Huecos entre tramos de material, incluido el que da la vuelta.
    let min_gap = 0.1 / radius; // ignorar rendijas de menos de 0.1 mm
    let mut gaps = Vec::new();
    for w in merged.windows(2) {
        let g = w[1].0 - w[0].1;
        if g > min_gap {
            gaps.push(g * radius);
        }
    }
    let wrap = merged[0].0 + TAU - merged.last().unwrap().1;
    if wrap > min_gap {
        gaps.push(wrap * radius);
    }
    gaps
}

/// Metricas de anillo en `n` alturas entre el 25% y el 75% de la altura
/// (lejos de las tapas). Eje = Z, centro = centro de la caja en XY.
pub fn ring_stats(mesh: &Mesh, n: usize) -> Option<RingStats> {
    let (lo, hi) = mesh.bounds();
    let (cx, cy) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
    let mut counts = Vec::new();
    let mut all = Vec::new();
    for i in 0..n {
        let t = 0.25 + 0.5 * (i as f64 + 0.5) / n as f64;
        // Pequeno desplazamiento para no caer justo en vertices.
        let h = lo[2] + t * (hi[2] - lo[2]) + 1.234e-7;
        let gaps = ring_gaps(mesh, h, cx, cy);
        counts.push(gaps.len());
        all.extend(gaps);
    }
    if all.is_empty() {
        return None;
    }
    let mean = all.iter().sum::<f64>() / all.len() as f64;
    let var = all.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / all.len() as f64;
    Some(RingStats {
        n_rings: n,
        holes_min: *counts.iter().min().unwrap(),
        holes_max: *counts.iter().max().unwrap(),
        holes_mean: counts.iter().sum::<usize>() as f64 / n as f64,
        gap_mean: mean,
        gap_cv: var.sqrt() / mean,
    })
}

pub fn compute(mesh: &Mesh, rings: bool) -> Stats {
    let pieces = count_pieces(mesh);
    let watertight = mesh.is_watertight();
    let area = mesh.area();
    let volume = mesh.volume();
    let holes = if watertight && pieces == 1 {
        let e = mesh.edges_unique().len() as i64;
        let chi = mesh.vertices.len() as i64 - e + mesh.faces.len() as i64;
        Some((2 - chi) / 2)
    } else {
        None
    };
    Stats {
        faces: mesh.faces.len(),
        pieces,
        watertight,
        area,
        volume,
        tube_diameter: if area > 0.0 { 4.0 * volume / area } else { 0.0 },
        holes,
        rings: if rings { ring_stats(mesh, 9) } else { None },
    }
}

impl std::fmt::Display for Stats {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        writeln!(f, "  caras:            {}", self.faces)?;
        writeln!(
            f,
            "  cerrada:          {} ({} pieza{})",
            if self.watertight { "si" } else { "no" },
            self.pieces,
            if self.pieces == 1 { "" } else { "s" }
        )?;
        writeln!(
            f,
            "  area / volumen:   {:.1} / {:.1}",
            self.area, self.volume
        )?;
        writeln!(f, "  grosor tubo:      {:.3} mm (4V/A)", self.tube_diameter)?;
        match self.holes {
            Some(g) => writeln!(f, "  agujeros:         {g} (genero)")?,
            None => writeln!(
                f,
                "  agujeros:         - (solo en malla cerrada de una pieza)"
            )?,
        }
        if let Some(r) = &self.rings {
            writeln!(
                f,
                "  agujeros/anillo:  {:.1} (min {}, max {}, {} anillos)",
                r.holes_mean, r.holes_min, r.holes_max, r.n_rings
            )?;
            writeln!(f, "  hueco medio:      {:.2} mm", r.gap_mean)?;
            write!(f, "  CV del hueco:     {:.2}", r.gap_cv)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tubes::{TubeParams, build_tubes};

    #[test]
    fn ring_of_tubes_has_one_hole_and_right_diameter() {
        // Un anillo cuadrado de tubos: genero 1.
        let p = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let paths: Vec<Vec<[f64; 3]>> = (0..4).map(|i| vec![p[i], p[(i + 1) % 4]]).collect();
        let m = build_tubes(&paths, &TubeParams::for_radius(1.0));
        let s = compute(&m, false);
        assert_eq!(s.pieces, 1);
        assert_eq!(s.holes, Some(1));
        assert!((s.tube_diameter - 2.0).abs() < 0.25, "{}", s.tube_diameter);
    }
}
