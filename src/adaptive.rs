//! Celdas adaptativas: celdas pequenas donde hay detalle y grandes en las
//! zonas lisas, con el mismo grosor de tubo en toda la pieza.
//!
//! 1. Mapa de detalle: en cada zona (rejilla de ~media celda) se suman las
//!    normales de las caras ponderadas por area en un entorno de unas 1,5
//!    celdas. Si apuntan todas igual (zona plana) el detalle es 0; si se
//!    anulan (curva cerrada, pieza fina como una pata u oreja, pared
//!    delgada con las dos caras dentro del entorno) se acerca a 1. Un solo
//!    criterio cubre curvatura y grosor, sin lanzar rayos.
//! 2. El detalle se suaviza (dos pasadas sobre la rejilla). Se calcula
//!    tambien a una escala fina (casillas de un cuarto de celda) con el
//!    angulo de dispersion de las normales, para el relieve pequeno (ojos,
//!    dientes) que a escala gruesa se diluye; manda el mayor de los dos.
//!    Se convierte en tamano relativo de celda `h` entre `1/ratio` y 1.
//! 3. Semillas con densidad proporcional a `1/h^2` (muestreo con radio de
//!    rechazo variable) y relajacion de Lloyd ponderada por `1/h^4` (la
//!    densidad que, en una teselacion centroidal, da celdas de lado `h`).

use crate::kdtree::KdTree;
use crate::mesh::{Mesh, Vec3, add, cross, norm, scale, sub};
use crate::rng::Rng;
use std::collections::HashMap;

/// Diferencia maxima de tamano (lado) entre la celda mas pequena y la mas
/// grande.
pub const DEFAULT_RATIO: f64 = 4.0;

/// Opcion «mas contraste»: celdas pequenas aun mas pequenas y grandes mas
/// grandes (relieve de caras mas marcado, zonas lisas muy abiertas).
pub const STRONG_RATIO: f64 = 6.0;

/// El tubo tiene el mismo grosor en toda la pieza; la celda mas pequena no
/// baja de este numero de diametros de tubo (si no, el agujero se tapa).
pub const MIN_DIAMETERS: f64 = 3.0;

/// Escala gruesa (casillas de media celda): detalle a partir del cual la
/// celda ya es la mas pequena. Detecta sobre todo piezas finas.
const DETAIL_SATURATION: f64 = 0.35;

/// Escala fina (casillas de un cuarto de celda, medida angular): relieve
/// local como ojos, nariz, dientes o surcos, que a escala gruesa se diluye
/// en la superficie que lo rodea.
const FINE_GRID: f64 = 0.25;
const FINE_SATURATION: f64 = 0.28;

/// Tamano relativo de celda por cara, en `[1/ratio, 1]`.
pub fn size_field(mesh: &Mesh, cell_side: f64, ratio: f64) -> Vec<f64> {
    let centers: Vec<Vec3> = (0..mesh.faces.len())
        .map(|f| mesh.triangle_center(f))
        .collect();
    let coarse = detail_map(mesh, &centers, cell_side * 0.5, false, 2);
    let fine = detail_map(mesh, &centers, cell_side * FINE_GRID, true, 1);
    let ramp = |d: f64, sat: f64| {
        let t = (d / sat).min(1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let min_h = 1.0 / ratio.max(1.0);
    coarse
        .iter()
        .zip(&fine)
        .map(|(c, f)| {
            let t = ramp(*c, DETAIL_SATURATION).max(ramp(*f, FINE_SATURATION));
            1.0 + (min_h - 1.0) * t
        })
        .collect()
}

/// Detalle por cara con casillas de lado `g` y entorno 3x3x3. `angular`:
/// angulo medio de dispersion de las normales (normalizado a 90 grados)
/// en vez de `1 - cos`, que realza las curvaturas moderadas.
fn detail_map(mesh: &Mesh, centers: &[Vec3], g: f64, angular: bool, passes: usize) -> Vec<f64> {
    let g = g.max(1e-12);
    let key = |p: Vec3| p.map(|x| (x / g).floor() as i64);

    // Normal ponderada por area (= la mitad del producto vectorial) y area
    // de cada casilla.
    let mut cells: HashMap<[i64; 3], (Vec3, f64)> = HashMap::new();
    for (f, c) in centers.iter().enumerate() {
        let [a, b, cc] = mesh.triangle(f);
        let n = scale(cross(sub(b, a), sub(cc, a)), 0.5);
        let e = cells.entry(key(*c)).or_insert(([0.0; 3], 0.0));
        e.0 = add(e.0, n);
        e.1 += norm(n);
    }

    let neighbors = |k: [i64; 3]| {
        (-1..=1).flat_map(move |dx| {
            (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| [k[0] + dx, k[1] + dy, k[2] + dz]))
        })
    };

    let mut detail: HashMap<[i64; 3], f64> = HashMap::with_capacity(cells.len());
    for k in cells.keys() {
        let (mut n, mut a) = ([0.0; 3], 0.0);
        for q in neighbors(*k) {
            if let Some((nq, aq)) = cells.get(&q) {
                n = add(n, *nq);
                a += aq;
            }
        }
        let c = if a > 0.0 {
            (norm(n) / a).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let d = if angular {
            c.acos() / std::f64::consts::FRAC_PI_2
        } else {
            1.0 - c
        };
        detail.insert(*k, d);
    }

    // Suavizado: media ponderada por area del entorno.
    for _ in 0..passes {
        let mut next = HashMap::with_capacity(detail.len());
        for k in detail.keys() {
            let (mut s, mut w) = (0.0, 0.0);
            for q in neighbors(*k) {
                if let (Some(d), Some((_, a))) = (detail.get(&q), cells.get(&q)) {
                    s += d * a;
                    w += a;
                }
            }
            next.insert(*k, if w > 0.0 { s / w } else { 0.0 });
        }
        detail = next;
    }

    centers
        .iter()
        .map(|c| detail.get(&key(*c)).copied().unwrap_or(0.0))
        .collect()
}

/// Lado de celda real de cada cara para repartir `count` celdas.
pub fn local_sides(mesh: &Mesh, h: &[f64], count: usize) -> Vec<f64> {
    let total: f64 = (0..mesh.faces.len())
        .map(|f| mesh.face_area(f) / (h[f] * h[f]))
        .sum();
    let s = (total / count.max(1) as f64).sqrt();
    h.iter().map(|x| x * s).collect()
}

/// Como `local_sides`, pero ningun lado baja de `min_side` (con un tubo de
/// grosor constante, una celda demasiado pequena se tapa). La escala se
/// reajusta para seguir repartiendo `count` celdas.
pub fn local_sides_min(mesh: &Mesh, h: &[f64], count: usize, min_side: f64) -> Vec<f64> {
    let areas: Vec<f64> = (0..mesh.faces.len()).map(|f| mesh.face_area(f)).collect();
    let cells = |s: f64| -> f64 {
        areas
            .iter()
            .zip(h)
            .map(|(a, x)| a / (x * s).max(min_side).powi(2))
            .sum()
    };
    // Celdas en funcion de la escala: decreciente. Biseccion en log.
    let (mut lo, mut hi) = (1e-9f64, 1.0f64);
    while cells(hi) > count as f64 {
        hi *= 2.0;
    }
    for _ in 0..60 {
        let mid = (lo * hi).sqrt();
        if cells(mid) > count as f64 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    h.iter().map(|x| (x * hi).max(min_side)).collect()
}

/// Semillas con densidad segun el lado local: candidatas por area / lado^2
/// y descarte de las que quedan a menos de `lado/sqrt(3)` de una aceptada.
pub fn sample_seeds(mesh: &Mesh, sides: &[f64], count: usize, rng: &mut Rng) -> Vec<Vec3> {
    let mut cum = Vec::with_capacity(mesh.faces.len());
    let mut acc = 0.0;
    for (f, s) in sides.iter().enumerate() {
        acc += mesh.face_area(f) / (s * s);
        cum.push(acc);
    }
    if acc <= 0.0 {
        return Vec::new();
    }
    let max_r = sides.iter().copied().fold(0.0, f64::max) / 3f64.sqrt();
    let key = |p: Vec3| p.map(|x| (x / max_r).floor() as i64);
    let mut grid: HashMap<[i64; 3], Vec<Vec3>> = HashMap::new();
    let mut kept = Vec::with_capacity(count);
    'cand: for _ in 0..count * 4 {
        let r = rng.f64() * acc;
        let f = cum.partition_point(|&c| c <= r).min(cum.len() - 1);
        let [a, b, c] = mesh.triangle(f);
        let (mut u, mut v) = (rng.f64(), rng.f64());
        if u + v > 1.0 {
            u = 1.0 - u;
            v = 1.0 - v;
        }
        let p = add(a, add(scale(sub(b, a), u), scale(sub(c, a), v)));
        let r2 = sides[f] * sides[f] / 3.0;
        let k = key(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&[k[0] + dx, k[1] + dy, k[2] + dz])
                        && list.iter().any(|q| {
                            let d = sub(p, *q);
                            d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < r2
                        })
                    {
                        continue 'cand;
                    }
                }
            }
        }
        grid.entry(k).or_default().push(p);
        kept.push(p);
        if kept.len() == count {
            break;
        }
    }
    kept
}

/// Lloyd con densidad `1/lado^4`.
pub fn lloyd_weighted(mesh: &Mesh, sides: &[f64], seeds: &mut [Vec3], iterations: usize) {
    use rayon::prelude::*;
    if iterations == 0 || seeds.is_empty() {
        return;
    }
    let centers: Vec<Vec3> = (0..mesh.faces.len())
        .map(|f| mesh.triangle_center(f))
        .collect();
    let weights: Vec<f64> = (0..mesh.faces.len())
        .map(|f| mesh.face_area(f) / sides[f].powi(4))
        .collect();
    let surface = KdTree::new(&centers);
    for _ in 0..iterations {
        let tree = KdTree::new(seeds);
        let owner: Vec<usize> = centers.par_iter().map(|c| tree.nearest(*c).0).collect();
        let mut sum = vec![[0.0f64; 3]; seeds.len()];
        let mut w = vec![0.0f64; seeds.len()];
        for (f, &o) in owner.iter().enumerate() {
            sum[o] = add(sum[o], scale(centers[f], weights[f]));
            w[o] += weights[f];
        }
        for (i, s) in seeds.iter_mut().enumerate() {
            if w[i] > 0.0 {
                *s = centers[surface.nearest(scale(sum[i], 1.0 / w[i])).0];
            }
        }
    }
}

/// Percentil `q` (0..1) del lado local, ponderado por area.
pub fn side_percentile(mesh: &Mesh, sides: &[f64], q: f64) -> f64 {
    let mut v: Vec<(f64, f64)> = sides
        .iter()
        .enumerate()
        .map(|(f, s)| (*s, mesh.face_area(f)))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = v.iter().map(|x| x.1).sum();
    let mut acc = 0.0;
    for (s, a) in &v {
        acc += a;
        if acc >= q * total {
            return *s;
        }
    }
    v.last().map_or(0.0, |x| x.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tubes::{TubeParams, build_tubes};

    #[test]
    fn la_zona_fina_tiene_celdas_mas_pequenas() {
        // Capsula gruesa unida a una fina: la fina debe salir con h menor.
        let thick = build_tubes(
            &[vec![[0.0, 0.0, 0.0], [40.0, 0.0, 0.0]]],
            &TubeParams::for_radius(10.0),
        );
        let mut m = thick;
        let thin = build_tubes(
            &[vec![[45.0, 0.0, 0.0], [80.0, 0.0, 0.0]]],
            &TubeParams::for_radius(1.5),
        );
        m.append(&thin);
        let cell_side = (m.area() / 200.0).sqrt();
        let h = size_field(&m, cell_side, 3.0);
        let mean = |pred: &dyn Fn(Vec3) -> bool| {
            let (mut s, mut n) = (0.0, 0.0);
            for (f, hf) in h.iter().enumerate() {
                if pred(m.triangle_center(f)) {
                    s += hf;
                    n += 1.0;
                }
            }
            s / n
        };
        let h_thick = mean(&|c| c[0] > 10.0 && c[0] < 30.0);
        let h_thin = mean(&|c| c[0] > 55.0 && c[0] < 70.0);
        assert!(h_thin < h_thick * 0.7, "fina {h_thin} vs gruesa {h_thick}");
        assert!(
            h.iter()
                .all(|x| (1.0 / 3.0 - 1e-9..=1.0 + 1e-9).contains(x))
        );
    }
}
