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
use crate::mesh::{Mesh, Vec3, add, cross, dist, dot, norm, scale, sub};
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
    let tube_d = 2.0 * crate::presets::DEFAULT_RADIUS_FRAC * cell_side;
    curves_from_seeds(mesh, seeds, cell_side, cell_side / 6.0, cell_side, tube_d)
}

/// Curvas Voronoi de unas semillas ya colocadas. `cell_side` es el lado de
/// celda de referencia, `spacing` la distancia entre puntos de cada curva y
/// `max_side` el lado de la celda mas grande (un salto menor dentro de una
/// curva es normal y no la corta). `tube_d` es el diametro del tubo (para
/// quitar los trozos de celda mas pequenos que el tubo).
pub fn curves_from_seeds(
    mesh: &Mesh,
    seeds: Vec<Vec3>,
    cell_side: f64,
    spacing: f64,
    max_side: f64,
    tube_d: f64,
) -> VoronoiCurves {
    let empty = |seeds| VoronoiCurves {
        paths: Vec::new(),
        seeds,
        cell_side,
    };
    if seeds.is_empty() {
        return empty(seeds);
    }

    // Celda de cada vertice, sin celdas diminutas.
    let (seeds, cell) = assign_cells(mesh, seeds, tube_d);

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
    let mut keys = Vec::with_capacity(pair_points.len());
    for (s, mut pts) in pair_points.into_iter().enumerate() {
        let mut mid = None;
        if let Some(&(sum, n)) = mid_sum.get(&pair_keys[s]) {
            let centroid = scale(sum, 1.0 / n as f64);
            let p = mesh.vertices[vert_tree.nearest(centroid).0];
            pts.push(p);
            mid = Some(p);
        }
        if pts.len() < 2 {
            continue;
        }
        let path = order_nearest_neighbor(&pts);
        let path = cut_big_jumps(path, max_side);
        let path = drop_mid_at_ends(trim_spikes(path), mid);
        let length = polyline_length(&path);
        if length < spacing * 0.3 {
            continue;
        }
        paths.push(simplify(&path, length, spacing));
        keys.push(pair_keys[s]);
    }
    let paths = prune_dangling(paths, &keys, &boundary_points(mesh), spacing);

    VoronoiCurves {
        paths,
        seeds,
        cell_side,
    }
}

/// Area minima de una celda, en diametros de tubo al cuadrado.
const MIN_CELL_AREA_D2: f64 = 2.0;
/// Coseno minimo entre la normal de un vertice y la de su semilla (120
/// grados): solo separa caras casi opuestas, como las de una lamina fina.
const SEED_NORMAL_MIN_COS: f64 = -0.5;

/// Celda de cada vertice: la semilla mas cercana con normal compatible
/// (ver `SEED_NORMAL_MIN_COS`), cada celda de una sola pieza. En zonas mas
/// finas que una celda (una oreja) salen islas de otra celda: su contorno
/// queda como un lazo colgando o, si es mas pequeno que el tubo, como un
/// bulto en punta. Los trozos que no son el principal de su celda, y las
/// celdas enteras con menos de `MIN_CELL_AREA_D2` diametros², pasan a las
/// celdas vecinas.
fn assign_cells(mesh: &Mesh, seeds: Vec<Vec3>, tube_d: f64) -> (Vec<Vec3>, Vec<u32>) {
    let n = mesh.vertices.len();
    // Normales de vertice (suma de normales de cara ponderada por area).
    let mut normal = vec![[0.0; 3]; n];
    for f in &mesh.faces {
        let [a, b, c] = f.map(|i| mesh.vertices[i as usize]);
        let nf = cross(sub(b, a), sub(c, a));
        for &v in f {
            normal[v as usize] = add(normal[v as usize], nf);
        }
    }
    for nv in &mut normal {
        let l = norm(*nv);
        if l > 0.0 {
            *nv = scale(*nv, 1.0 / l);
        }
    }
    let vert_tree = KdTree::new(&mesh.vertices);
    let seed_normal: Vec<Vec3> = seeds
        .iter()
        .map(|s| normal[vert_tree.nearest(*s).0])
        .collect();
    // Semilla mas cercana entre las de normal compatible: en una lamina fina
    // (una oreja), la cara de delante y la de detras tienen celdas distintas y
    // la frontera cae en el canto (tubo de contorno). Sin esto, las celdas
    // cruzaban el canto y lo mordian, y el tubo que lo cruzaba quedaba como
    // un saliente.
    let tree = KdTree::new(&seeds);
    let mut cell: Vec<u32> = mesh
        .vertices
        .iter()
        .zip(&normal)
        .map(|(v, nv)| {
            let ok = |k: usize| dot(seed_normal[k], *nv) >= SEED_NORMAL_MIN_COS;
            tree.nearest_where(*v, &ok)
                .unwrap_or_else(|| tree.nearest(*v))
                .0 as u32
        })
        .collect();
    let mut vert_area = vec![0.0; n];
    for f in 0..mesh.faces.len() {
        let a = mesh.face_area(f) / 3.0;
        for &v in &mesh.faces[f] {
            vert_area[v as usize] += a;
        }
    }
    let edges = mesh.edges_unique();
    // Trozos conexos de cada celda (union-find por aristas de la misma celda).
    let mut parent: Vec<u32> = (0..n as u32).collect();
    fn find(p: &mut [u32], mut x: u32) -> u32 {
        while p[x as usize] != x {
            p[x as usize] = p[p[x as usize] as usize];
            x = p[x as usize];
        }
        x
    }
    for &[a, b] in &edges {
        if cell[a as usize] == cell[b as usize] {
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            if ra != rb {
                parent[ra.max(rb) as usize] = ra.min(rb);
            }
        }
    }
    let mut comp_area = vec![0.0; n];
    let root: Vec<u32> = (0..n as u32).map(|v| find(&mut parent, v)).collect();
    for v in 0..n {
        comp_area[root[v] as usize] += vert_area[v];
    }
    // Trozo principal de cada celda (el de mas area).
    let mut main: Vec<u32> = vec![u32::MAX; seeds.len()];
    for v in 0..n {
        let (c, r) = (cell[v] as usize, root[v]);
        if main[c] == u32::MAX || comp_area[r as usize] > comp_area[main[c] as usize] {
            main[c] = r;
        }
    }
    let min_area = MIN_CELL_AREA_D2 * tube_d * tube_d;
    let mut free: Vec<bool> = (0..n)
        .map(|v| {
            let r = root[v];
            r != main[cell[v] as usize] || comp_area[r as usize] < min_area
        })
        .collect();
    if free.iter().all(|&f| f) {
        return (seeds, cell);
    }
    // Los vertices libres toman la celda de un vecino fijo, por capas.
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &[a, b] in &edges {
        if free[a as usize] || free[b as usize] {
            adj[a as usize].push(b);
            adj[b as usize].push(a);
        }
    }
    let mut pending: Vec<usize> = (0..n).filter(|&v| free[v]).collect();
    while !pending.is_empty() {
        let mut fixed_now = Vec::new();
        for &v in &pending {
            if let Some(&u) = adj[v].iter().find(|&&u| !free[u as usize]) {
                fixed_now.push((v, cell[u as usize]));
            }
        }
        if fixed_now.is_empty() {
            break;
        }
        for &(v, c) in &fixed_now {
            cell[v] = c;
            free[v] = false;
        }
        pending.retain(|&v| free[v]);
    }
    (seeds, cell)
}

/// Vertices del borde de una malla abierta (aristas con una sola cara).
fn boundary_points(mesh: &Mesh) -> Vec<Vec3> {
    let mut count: HashMap<(u32, u32), u32> = HashMap::with_capacity(mesh.faces.len() * 3 / 2);
    for f in &mesh.faces {
        for k in 0..3 {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    let mut out: Vec<Vec3> = count
        .into_iter()
        .filter(|&(_, n)| n == 1)
        .flat_map(|((a, b), _)| [mesh.vertices[a as usize], mesh.vertices[b as usize]])
        .collect();
    out.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup();
    out
}

/// Quita las curvas con un extremo suelto: lejos (mas de `tol`) de las demas
/// curvas que comparten una celda con ella (`keys`: par de celdas de cada
/// curva) y del borde de la malla. Exigir la celda comun evita que cuente
/// como union la curva de la otra cara de una zona fina. Ese extremo seria un tubo acabado en
/// punta, sin unir a nada (pasa en zonas muy finas, como la punta de una
/// oreja: la semilla mas cercana en linea recta puede estar en la otra cara
/// y la celda sale troceada). Se repite porque, al quitar una curva, la
/// siguiente de la misma rama puede quedar suelta.
fn prune_dangling(
    mut paths: Vec<Vec<Vec3>>,
    keys: &[(u32, u32)],
    boundary: &[Vec3],
    tol: f64,
) -> Vec<Vec<Vec3>> {
    let mut keys = keys.to_vec();
    let key = |p: Vec3| p.map(|x| (x / tol).floor() as i64);
    let mut fixed: HashMap<[i64; 3], Vec<Vec3>> = HashMap::new();
    for &p in boundary {
        fixed.entry(key(p)).or_default().push(p);
    }
    let near =
        |grid: &HashMap<[i64; 3], Vec<(usize, Vec3)>>, keys: &[(u32, u32)], p: Vec3, own: usize| {
            let (a, b) = keys[own];
            let shares = |i: usize| {
                let (c, d) = keys[i];
                i != own && (c == a || c == b || d == a || d == b)
            };
            let k = key(p);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let c = [k[0] + dx, k[1] + dy, k[2] + dz];
                        if let Some(v) = grid.get(&c)
                            && v.iter().any(|&(i, q)| shares(i) && dist(p, q) <= tol)
                        {
                            return true;
                        }
                        if let Some(v) = fixed.get(&c)
                            && v.iter().any(|&q| dist(p, q) <= tol)
                        {
                            return true;
                        }
                    }
                }
            }
            false
        };
    for _ in 0..50 {
        let mut grid: HashMap<[i64; 3], Vec<(usize, Vec3)>> = HashMap::new();
        for (i, path) in paths.iter().enumerate() {
            for &p in path {
                grid.entry(key(p)).or_default().push((i, p));
            }
        }
        let keep: Vec<bool> = paths
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let (a, b) = (path[0], path[path.len() - 1]);
                // Curva cerrada: sus dos extremos se tocan.
                if dist(a, b) <= tol {
                    return true;
                }
                near(&grid, &keys, a, i) && near(&grid, &keys, b, i)
            })
            .collect();
        if keep.iter().all(|&k| k) {
            break;
        }
        let mut it = keep.iter();
        paths.retain(|_| *it.next().unwrap());
        let mut it = keep.iter();
        keys.retain(|_| *it.next().unwrap());
    }
    paths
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

/// El centroide de la frontera (`mid`) va en medio de la curva. Si queda en
/// un extremo es que cae lejos (dos celdas que se tocan en dos sitios) y
/// dejarlo seria un tubo acabado en el aire: se quita.
fn drop_mid_at_ends(mut path: Vec<Vec3>, mid: Option<Vec3>) -> Vec<Vec3> {
    if let Some(m) = mid
        && path.len() > 2
    {
        if path[path.len() - 1] == m {
            path.pop();
        } else if path[0] == m {
            path.remove(0);
        }
    }
    path
}

/// Si hay saltos > 5x la mediana y mayores que `min_jump`, quedarse con el
/// tramo con mas puntos. Sin `min_jump`, una curva con muchos puntos juntos
/// en sus extremos (las caras de los vertices Voronoi, mas numerosas con
/// mallas finas) tomaba el tramo central por un salto y se cortaba: quedaban
/// tubos acabados en el aire.
fn cut_big_jumps(path: Vec<Vec3>, min_jump: f64) -> Vec<Vec3> {
    let diffs: Vec<f64> = path.windows(2).map(|w| dist(w[0], w[1])).collect();
    if diffs.len() <= 2 {
        return path;
    }
    let med = median(&diffs);
    if med <= 0.0 {
        return path;
    }
    let jumps: Vec<usize> = (0..diffs.len())
        .filter(|&i| diffs[i] > med * 5.0 && diffs[i] > min_jump)
        .collect();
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
        let out = cut_big_jumps(p, 10.0);
        assert_eq!(out.len(), 4);
        assert_eq!(out[3][0], 3.0);
    }

    #[test]
    fn grupos_de_puntos_juntos_no_cortan_la_curva() {
        // Muchos puntos juntos en cada extremo (vertices Voronoi) y un tramo
        // largo en medio: el tramo es normal si es menor que una celda.
        let p: Vec<Vec3> = [0.0, 0.05, 0.1, 0.15, 5.0, 9.9, 9.95, 10.0]
            .iter()
            .map(|&x| [x, 0., 0.])
            .collect();
        assert_eq!(cut_big_jumps(p.clone(), 12.0).len(), p.len());
        assert!(cut_big_jumps(p, 0.0).len() < 8);
    }

    #[test]
    fn el_centroide_no_queda_en_un_extremo() {
        let m = [5.0, 3.0, 0.0];
        let p = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], m];
        assert_eq!(drop_mid_at_ends(p.clone(), Some(m)), p[..2].to_vec());
        let q = vec![[0.0, 0.0, 0.0], m, [1.0, 0.0, 0.0]];
        assert_eq!(drop_mid_at_ends(q.clone(), Some(m)), q);
    }

    #[test]
    fn los_trozos_de_celda_mas_pequenos_que_el_tubo_desaparecen() {
        // Cuadrado plano de 20 x 20 en rejilla de 1: dos celdas grandes
        // (~180) y una mas pequena (~90) pegada al borde de arriba. Con tubo
        // de 7 (minimo 2 x 49 = 98) la pequena desaparece.
        let n = 21;
        let verts: Vec<Vec3> = (0..n * n)
            .map(|i| [(i % n) as f64, (i / n) as f64, 0.0])
            .collect();
        let mut faces = Vec::new();
        for y in 0..n - 1 {
            for x in 0..n - 1 {
                let v = (y * n + x) as u32;
                let n = n as u32;
                faces.push([v, v + 1, v + n + 1]);
                faces.push([v, v + n + 1, v + n]);
            }
        }
        let m = Mesh::new(verts, faces);
        let seeds = vec![[5.0, 10.0, 0.0], [15.0, 10.0, 0.0], [10.0, 19.8, 0.0]];
        let (_, fino) = assign_cells(&m, seeds.clone(), 0.5);
        assert!(fino.contains(&2));
        let (_, grueso) = assign_cells(&m, seeds, 7.0);
        assert!(!grueso.contains(&2));
        assert!(grueso.contains(&0) && grueso.contains(&1));
    }

    #[test]
    fn las_caras_de_una_lamina_fina_tienen_celdas_distintas() {
        // Dos cuadrados paralelos a 0,1 de distancia, con normales opuestas
        // (las dos caras de una lamina). Semilla A arriba en el centro y B
        // abajo, desplazada: los vertices de arriba cercanos a B en linea
        // recta deben seguir siendo de A.
        let n = 11;
        let mut verts: Vec<Vec3> = Vec::new();
        let mut faces = Vec::new();
        for (z, flip) in [(0.0, false), (-0.1, true)] {
            let o = verts.len() as u32;
            verts.extend((0..n * n).map(|i| [(i % n) as f64 * 0.1, (i / n) as f64 * 0.1, z]));
            for y in 0..n - 1 {
                for x in 0..n - 1 {
                    let v = o + (y * n + x) as u32;
                    let n = n as u32;
                    let (t1, t2) = ([v, v + 1, v + n + 1], [v, v + n + 1, v + n]);
                    if flip {
                        faces.push([t1[0], t1[2], t1[1]]);
                        faces.push([t2[0], t2[2], t2[1]]);
                    } else {
                        faces.push(t1);
                        faces.push(t2);
                    }
                }
            }
        }
        let m = Mesh::new(verts, faces);
        let seeds = vec![[0.5, 0.5, 0.0], [0.9, 0.5, -0.1]];
        let (_, cell) = assign_cells(&m, seeds, 0.01);
        assert!(cell[..n * n].iter().all(|&c| c == 0));
        assert!(cell[n * n..].iter().all(|&c| c == 1));
    }

    #[test]
    fn se_quitan_las_ramas_sueltas() {
        // Un triangulo cerrado de tres curvas y una rama de dos curvas que
        // sale de un vertice y acaba en el aire.
        let l = |a: Vec3, b: Vec3| vec![a, scale(add(a, b), 0.5), b];
        let (p, q, r) = ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [5.0, 8.0, 0.0]);
        let (s1, s2) = ([5.0, -5.0, 0.0], [5.0, -10.0, 0.0]);
        let paths = vec![l(p, q), l(q, r), l(r, p), l(q, s1), l(s1, s2)];
        // Celdas: 0 dentro del triangulo, 1-3 fuera; la rama separa 1 y 2.
        let keys = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 2)];
        let out = prune_dangling(paths.clone(), &keys, &[], 0.5);
        assert_eq!(out, paths[..3].to_vec());
        // En el borde de una malla abierta el extremo no esta suelto.
        assert_eq!(prune_dangling(paths.clone(), &keys, &[s2], 0.5), paths);
        // Una curva de otras celdas (la otra cara de una zona fina) que pasa
        // junto al extremo suelto no cuenta como union.
        let mut otra = paths.clone();
        otra.push(l([0.0, -10.2, 0.0], [10.0, -10.2, 0.0]));
        let mut k2 = keys.to_vec();
        k2.push((7, 8));
        let out = prune_dangling(otra.clone(), &k2, &[], 0.5);
        assert!(!out.contains(&otra[4]));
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
