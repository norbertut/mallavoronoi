//! Curvas Voronoi sobre la superficie de la malla.
//!
//! 1. Semillas repartidas sobre la superficie.
//! 2. Cada vertice pertenece a la celda de su semilla mas cercana.
//! 3. Caras cuyos 3 vertices son de 3 celdas distintas = vertices Voronoi
//!    (su centroide).
//! 4. Cada par de celdas vecinas define un borde: sus vertices Voronoi mas el
//!    centroide de los puntos medios de las aristas frontera del par
//!    ("midpoint enrichment", proyectado al vertice de malla mas cercano).
//! 5. Ordenar por vecino mas cercano, cortar saltos, recortar puntas y
//!    simplificar a un punto cada ~cell_side/6.

use crate::kdtree::KdTree;
use crate::mesh::{Mesh, Vec3, add, dist, dot, norm, scale, sub};
use crate::rng::Rng;
use crate::sampling;
use std::collections::HashMap;

pub struct VoronoiCurves {
    pub paths: Vec<Vec<Vec3>>,
    pub seeds: Vec<Vec3>,
    pub cell_side: f64,
}

/// `lloyd`: iteraciones de relajacion de Lloyd de las semillas (0 = sin
/// relajar; mas = agujeros mas uniformes).
pub fn generate_curves(
    mesh: &Mesh,
    num_seeds: usize,
    rng_seed: u64,
    lloyd: usize,
) -> VoronoiCurves {
    let mut rng = Rng::new(rng_seed);
    let mut seeds = sampling::sample_surface_even(mesh, num_seeds, &mut rng);
    if seeds.len() < 10.max(num_seeds / 2) {
        seeds = sampling::sample_surface(mesh, num_seeds, &mut rng);
    }
    sampling::lloyd_relax(mesh, &mut seeds, lloyd);
    let cell_side = (mesh.area() / seeds.len().max(1) as f64).sqrt();
    curves_from_seeds(mesh, seeds, cell_side, cell_side / 6.0)
}

/// Curvas Voronoi de unas semillas ya colocadas. `cell_side` es el lado de
/// celda de referencia (para descartar curvas diminutas) y `spacing` la
/// distancia entre puntos de cada curva.
pub fn curves_from_seeds(
    mesh: &Mesh,
    seeds: Vec<Vec3>,
    cell_side: f64,
    spacing: f64,
) -> VoronoiCurves {
    let empty = |seeds| VoronoiCurves {
        paths: Vec::new(),
        seeds,
        cell_side,
    };
    if seeds.is_empty() {
        return empty(seeds);
    }

    // Celda de cada vertice.
    let seed_tree = KdTree::new(&seeds);
    let cell: Vec<u32> = mesh
        .vertices
        .iter()
        .map(|v| seed_tree.nearest(*v).0 as u32)
        .collect();

    // Pares de celdas en orden de aparicion (resultado reproducible).
    let mut pair_index: HashMap<(u32, u32), usize> = HashMap::new();
    let mut pair_points: Vec<Vec<Vec3>> = Vec::new();
    let mut pair_keys: Vec<(u32, u32)> = Vec::new();
    let mut slot = |key: (u32, u32), pair_points: &mut Vec<Vec<Vec3>>| -> usize {
        *pair_index.entry(key).or_insert_with(|| {
            pair_points.push(Vec::new());
            pair_keys.push(key);
            pair_points.len() - 1
        })
    };

    // Vertices Voronoi: caras con 3 celdas distintas.
    for f in 0..mesh.faces.len() {
        let mut c = mesh.faces[f].map(|v| cell[v as usize]);
        if c[0] == c[1] || c[1] == c[2] || c[0] == c[2] {
            continue;
        }
        c.sort_unstable();
        let center = mesh.triangle_center(f);
        for (a, b) in [(c[0], c[1]), (c[0], c[2]), (c[1], c[2])] {
            let s = slot((a, b), &mut pair_points);
            pair_points[s].push(center);
        }
    }
    if pair_points.is_empty() {
        return empty(seeds);
    }

    // Centroide de los puntos medios de las aristas frontera de cada par.
    let mut mid_sum: HashMap<(u32, u32), (Vec3, usize)> = HashMap::new();
    for [a, b] in mesh.edges_unique() {
        let (ca, cb) = (cell[a as usize], cell[b as usize]);
        if ca == cb {
            continue;
        }
        let key = (ca.min(cb), ca.max(cb));
        let m = scale(
            add(mesh.vertices[a as usize], mesh.vertices[b as usize]),
            0.5,
        );
        let e = mid_sum.entry(key).or_insert(([0.0; 3], 0));
        e.0 = add(e.0, m);
        e.1 += 1;
    }

    let vert_tree = KdTree::new(&mesh.vertices);
    let mut paths = Vec::with_capacity(pair_points.len());
    for (s, mut pts) in pair_points.into_iter().enumerate() {
        if let Some(&(sum, n)) = mid_sum.get(&pair_keys[s]) {
            let centroid = scale(sum, 1.0 / n as f64);
            pts.push(mesh.vertices[vert_tree.nearest(centroid).0]);
        }
        if pts.len() < 2 {
            continue;
        }
        let path = order_nearest_neighbor(&pts);
        let path = cut_big_jumps(path);
        let path = trim_spikes(path);
        let length = polyline_length(&path);
        if length < spacing * 0.3 {
            continue;
        }
        paths.push(simplify(&path, length, spacing));
    }

    VoronoiCurves {
        paths,
        seeds,
        cell_side,
    }
}

/// Recorrido por vecino mas cercano desde el primer punto: entre los 15 mas
/// cercanos se toma el primero no usado; si todos estan usados se corta.
fn order_nearest_neighbor(pts: &[Vec3]) -> Vec<Vec3> {
    let k = pts.len().min(15);
    let mut used = vec![false; pts.len()];
    let mut order = vec![0usize];
    used[0] = true;
    let mut by_dist: Vec<usize> = (0..pts.len()).collect();
    for _ in 1..pts.len() {
        let last = pts[*order.last().unwrap()];
        by_dist.sort_by(|&a, &b| dist(pts[a], last).total_cmp(&dist(pts[b], last)));
        match by_dist[..k].iter().find(|&&i| !used[i]) {
            Some(&i) => {
                used[i] = true;
                order.push(i);
            }
            None => break,
        }
    }
    order.into_iter().map(|i| pts[i]).collect()
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2.0
    }
}

/// Si hay saltos > 5x la mediana, quedarse con el tramo con mas puntos.
fn cut_big_jumps(path: Vec<Vec3>) -> Vec<Vec3> {
    let diffs: Vec<f64> = path.windows(2).map(|w| dist(w[0], w[1])).collect();
    if diffs.len() <= 2 {
        return path;
    }
    let med = median(&diffs);
    if med <= 0.0 {
        return path;
    }
    let jumps: Vec<usize> = (0..diffs.len()).filter(|&i| diffs[i] > med * 5.0).collect();
    if jumps.is_empty() {
        return path;
    }
    // cuts = [-1] + jumps + [len-1]; tramo = path[cuts[i]+1 ..= cuts[i+1]]
    let mut cuts: Vec<i64> = vec![-1];
    cuts.extend(jumps.iter().map(|&j| j as i64));
    cuts.push(path.len() as i64 - 1);
    let mut best: &[Vec3] = &path;
    let mut best_len = 0;
    for w in cuts.windows(2) {
        let seg = &path[(w[0] + 1) as usize..=(w[1] as usize)];
        if seg.len() > best_len {
            best_len = seg.len();
            best = seg;
        }
    }
    best.to_vec()
}

/// Quita extremos que giran mas de ~107 grados (cos < -0.3).
fn trim_spikes(mut path: Vec<Vec3>) -> Vec<Vec3> {
    let sharp = |p0: Vec3, p1: Vec3, p2: Vec3| {
        let (v1, v2) = (sub(p1, p0), sub(p2, p1));
        let (l1, l2) = (norm(v1), norm(v2));
        l1 > 0.0 && l2 > 0.0 && dot(v1, v2) / (l1 * l2) < -0.3
    };
    while path.len() >= 4 && sharp(path[0], path[1], path[2]) {
        path.remove(0);
    }
    while path.len() >= 4 {
        let n = path.len();
        if !sharp(path[n - 3], path[n - 2], path[n - 1]) {
            break;
        }
        path.pop();
    }
    path
}

pub fn polyline_length(path: &[Vec3]) -> f64 {
    path.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Se queda con `n_keep` puntos repartidos a lo largo de la curva, sin
/// puntos repetidos consecutivos.
fn simplify(path: &[Vec3], length: f64, spacing: f64) -> Vec<Vec3> {
    let n_keep = ((length / spacing) as usize).max(2);
    let last = (path.len() - 1) as f64;
    let mut out: Vec<Vec3> = Vec::with_capacity(n_keep);
    let mut prev = usize::MAX;
    for k in 0..n_keep {
        let i = (last * k as f64 / (n_keep - 1) as f64) as usize;
        if i != prev {
            out.push(path[i]);
            prev = i;
        }
    }
    out
}

/// Exporta las curvas como OBJ con lineas (para inspeccionarlas en un
/// visor 3D).
pub fn curves_to_obj(paths: &[Vec<Vec3>]) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let mut vi = 1;
    for path in paths {
        for p in path {
            writeln!(s, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]).unwrap();
        }
        let idx: Vec<String> = (vi..vi + path.len()).map(|i| i.to_string()).collect();
        writeln!(s, "l {}", idx.join(" ")).unwrap();
        vi += path.len();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_keeps_longest_segment() {
        let p: Vec<Vec3> = [0., 1., 2., 3., 100., 101.]
            .iter()
            .map(|&x| [x, 0., 0.])
            .collect();
        let out = cut_big_jumps(p);
        assert_eq!(out.len(), 4);
        assert_eq!(out[3][0], 3.0);
    }

    #[test]
    fn spike_is_trimmed() {
        // El primer punto va hacia atras: punta.
        let p: Vec<Vec3> = vec![
            [1., 0., 0.],
            [0., 0., 0.],
            [1., 0.1, 0.],
            [2., 0.2, 0.],
            [3., 0.3, 0.],
        ];
        let out = trim_spikes(p);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0], [0., 0., 0.]);
    }

    #[test]
    fn simplify_has_no_duplicates_and_keeps_ends() {
        let p: Vec<Vec3> = vec![[0., 0., 0.], [1., 0., 0.], [2., 0., 0.]];
        let out = simplify(&p, 2.0, 0.3);
        assert_eq!(out, p);
        let out = simplify(&p, 2.0, 1.5);
        assert_eq!(out, vec![p[0], p[2]]);
    }
}
