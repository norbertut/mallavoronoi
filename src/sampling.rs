//! Muestreo de puntos sobre la superficie.

use crate::mesh::{Mesh, Vec3, add, scale, sub};
use crate::rng::Rng;
use std::collections::HashMap;

/// Relajacion de Lloyd sobre la superficie: cada semilla va al centroide
/// (ponderado por area) de su celda y se vuelve a pegar a la superficie
/// (centro del triangulo mas cercano). Regulariza el tamano de las celdas
/// (agujeros mas uniformes) sin volverlo una cuadricula.
pub fn lloyd_relax(mesh: &Mesh, seeds: &mut [Vec3], iterations: usize) {
    use crate::kdtree::KdTree;
    use rayon::prelude::*;
    if iterations == 0 || seeds.is_empty() {
        return;
    }
    let centers: Vec<Vec3> = (0..mesh.faces.len())
        .map(|f| mesh.triangle_center(f))
        .collect();
    let areas: Vec<f64> = (0..mesh.faces.len()).map(|f| mesh.face_area(f)).collect();
    let surface = KdTree::new(&centers);
    for _ in 0..iterations {
        let tree = KdTree::new(seeds);
        let owner: Vec<usize> = centers.par_iter().map(|c| tree.nearest(*c).0).collect();
        let mut sum = vec![[0.0f64; 3]; seeds.len()];
        let mut w = vec![0.0f64; seeds.len()];
        for (f, &o) in owner.iter().enumerate() {
            sum[o] = add(sum[o], scale(centers[f], areas[f]));
            w[o] += areas[f];
        }
        for (i, s) in seeds.iter_mut().enumerate() {
            if w[i] > 0.0 {
                let c = scale(sum[i], 1.0 / w[i]);
                *s = centers[surface.nearest(c).0];
            }
        }
    }
}

/// Puntos uniformes por area.
pub fn sample_surface(mesh: &Mesh, count: usize, rng: &mut Rng) -> Vec<Vec3> {
    let mut cum = Vec::with_capacity(mesh.faces.len());
    let mut acc = 0.0;
    for f in 0..mesh.faces.len() {
        acc += mesh.face_area(f);
        cum.push(acc);
    }
    if acc <= 0.0 {
        return Vec::new();
    }
    (0..count)
        .map(|_| {
            let r = rng.f64() * acc;
            let f = cum.partition_point(|&c| c <= r).min(cum.len() - 1);
            let [a, b, c] = mesh.triangle(f);
            // Coordenadas baricentricas uniformes (reflejar si caen fuera).
            let (mut u, mut v) = (rng.f64(), rng.f64());
            if u + v > 1.0 {
                u = 1.0 - u;
                v = 1.0 - v;
            }
            add(a, add(scale(sub(b, a), u), scale(sub(c, a), v)))
        })
        .collect()
}

/// Puntos repartidos de forma pareja:
/// sobremuestrea x3 y descarta, en orden, los que quedan a menos de
/// `radius = sqrt(area / (3 * count))` de uno ya aceptado.
pub fn sample_surface_even(mesh: &Mesh, count: usize, rng: &mut Rng) -> Vec<Vec3> {
    let radius = (mesh.area() / (3.0 * count.max(1) as f64)).sqrt();
    let candidates = sample_surface(mesh, count * 3, rng);
    let mut grid: HashMap<[i64; 3], Vec<Vec3>> = HashMap::new();
    let cell = |p: Vec3| p.map(|x| (x / radius).floor() as i64);
    let r2 = radius * radius;
    let mut kept = Vec::with_capacity(count);
    'cand: for p in candidates {
        let c = cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&[c[0] + dx, c[1] + dy, c[2] + dz])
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
        grid.entry(c).or_default().push(p);
        kept.push(p);
        if kept.len() == count {
            break;
        }
    }
    kept
}
