//! Malla triangular indexada y operaciones basicas: area, volumen, aristas
//! unicas, centros de triangulo, soldado de vertices duplicados, subdivision
//! 1->4 y limpieza de piezas sueltas.

use std::collections::HashMap;

pub type Vec3 = [f64; 3];

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
}

#[inline]
pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn scale(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
pub fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}
#[inline]
pub fn dist(a: Vec3, b: Vec3) -> f64 {
    norm(sub(a, b))
}

impl Mesh {
    pub fn new(vertices: Vec<Vec3>, faces: Vec<[u32; 3]>) -> Self {
        Mesh { vertices, faces }
    }

    /// Construye una malla a partir de una "sopa" de triangulos (STL):
    /// suelda vertices identicos y descarta caras degeneradas.
    pub fn from_triangle_soup(tris: &[[Vec3; 3]]) -> Self {
        let mut m = Mesh::default();
        let mut index: HashMap<[u64; 3], u32> = HashMap::with_capacity(tris.len() / 2 + 1);
        m.faces.reserve(tris.len());
        for t in tris {
            let mut f = [0u32; 3];
            for (k, p) in t.iter().enumerate() {
                let key = vertex_key(*p);
                f[k] = *index.entry(key).or_insert_with(|| {
                    m.vertices.push(*p);
                    (m.vertices.len() - 1) as u32
                });
            }
            m.faces.push(f);
        }
        m.remove_degenerate_faces();
        m
    }

    /// Suelda vertices con coordenadas identicas
    /// y quita caras degeneradas. Necesario para PLY/OBJ con vertices repetidos.
    pub fn weld(&mut self) {
        let mut index: HashMap<[u64; 3], u32> = HashMap::with_capacity(self.vertices.len());
        let mut remap = vec![0u32; self.vertices.len()];
        let mut verts = Vec::with_capacity(self.vertices.len());
        for (i, p) in self.vertices.iter().enumerate() {
            remap[i] = *index.entry(vertex_key(*p)).or_insert_with(|| {
                verts.push(*p);
                (verts.len() - 1) as u32
            });
        }
        self.vertices = verts;
        for f in &mut self.faces {
            for v in f.iter_mut() {
                *v = remap[*v as usize];
            }
        }
        self.remove_degenerate_faces();
    }

    /// Quita caras con indices repetidos o area nula.
    pub fn remove_degenerate_faces(&mut self) {
        let verts = &self.vertices;
        self.faces.retain(|f| {
            if f[0] == f[1] || f[1] == f[2] || f[0] == f[2] {
                return false;
            }
            let [a, b, c] = f.map(|i| verts[i as usize]);
            norm(cross(sub(b, a), sub(c, a))) > 0.0
        });
    }

    pub fn triangle(&self, f: usize) -> [Vec3; 3] {
        self.faces[f].map(|i| self.vertices[i as usize])
    }

    pub fn face_area(&self, f: usize) -> f64 {
        let [a, b, c] = self.triangle(f);
        0.5 * norm(cross(sub(b, a), sub(c, a)))
    }

    pub fn area(&self) -> f64 {
        (0..self.faces.len()).map(|f| self.face_area(f)).sum()
    }

    pub fn triangle_center(&self, f: usize) -> Vec3 {
        let [a, b, c] = self.triangle(f);
        scale(add(add(a, b), c), 1.0 / 3.0)
    }

    /// Aristas unicas (i < j), ordenadas.
    pub fn edges_unique(&self) -> Vec<[u32; 2]> {
        use rayon::prelude::*;
        let mut e: Vec<[u32; 2]> = self
            .faces
            .par_iter()
            .flat_map_iter(|f| {
                (0..3).map(move |k| {
                    let (a, b) = (f[k], f[(k + 1) % 3]);
                    if a < b { [a, b] } else { [b, a] }
                })
            })
            .collect();
        e.par_sort_unstable();
        e.dedup();
        e
    }

    pub fn mean_edge_length(&self) -> f64 {
        let e = self.edges_unique();
        if e.is_empty() {
            return 0.0;
        }
        let total: f64 = e
            .iter()
            .map(|[a, b]| dist(self.vertices[*a as usize], self.vertices[*b as usize]))
            .sum();
        total / e.len() as f64
    }

    /// Caja envolvente (min, max).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.vertices {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }

    /// Cerrada (cada arista compartida por exactamente 2 caras) y con
    /// orientacion consistente (cada arista dirigida aparece una sola vez).
    pub fn is_watertight(&self) -> bool {
        let mut directed: HashMap<(u32, u32), u32> = HashMap::with_capacity(self.faces.len() * 3);
        for f in &self.faces {
            for k in 0..3 {
                *directed.entry((f[k], f[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
        directed
            .iter()
            .all(|(&(a, b), &n)| n == 1 && directed.get(&(b, a)) == Some(&1))
    }

    /// Volumen con signo (teorema de la divergencia). Positivo si las normales
    /// apuntan hacia fuera. Solo tiene sentido en mallas cerradas.
    pub fn volume(&self) -> f64 {
        (0..self.faces.len())
            .map(|f| {
                let [a, b, c] = self.triangle(f);
                dot(a, cross(b, c)) / 6.0
            })
            .sum()
    }

    /// Subdivision 1->4 por puntos medios de arista.
    pub fn subdivide(&self) -> Mesh {
        let mut verts = self.vertices.clone();
        let mut mid: HashMap<(u32, u32), u32> = HashMap::with_capacity(self.faces.len() * 3 / 2);
        let mut midpoint = |a: u32, b: u32, verts: &mut Vec<Vec3>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            *mid.entry(key).or_insert_with(|| {
                let p = scale(add(verts[a as usize], verts[b as usize]), 0.5);
                verts.push(p);
                (verts.len() - 1) as u32
            })
        };
        let mut faces = Vec::with_capacity(self.faces.len() * 4);
        for &[a, b, c] in &self.faces {
            let ab = midpoint(a, b, &mut verts);
            let bc = midpoint(b, c, &mut verts);
            let ca = midpoint(c, a, &mut verts);
            faces.push([a, ab, ca]);
            faces.push([ab, b, bc]);
            faces.push([ca, bc, c]);
            faces.push([ab, bc, ca]);
        }
        Mesh::new(verts, faces)
    }
}

impl Mesh {
    /// Separa la malla en piezas conexas (caras que comparten vertices), en
    /// el orden en que aparece su primera cara. Cada pieza tiene sus propios
    /// vertices.
    pub fn split_components(&self) -> Vec<Mesh> {
        let n = self.vertices.len();
        let mut parent: Vec<u32> = (0..n as u32).collect();
        fn find(p: &mut [u32], mut x: u32) -> u32 {
            while p[x as usize] != x {
                p[x as usize] = p[p[x as usize] as usize];
                x = p[x as usize];
            }
            x
        }
        for f in &self.faces {
            let a = find(&mut parent, f[0]);
            for &v in &f[1..] {
                let b = find(&mut parent, v);
                if a != b {
                    parent[b as usize] = a;
                }
            }
        }
        let mut piece_of_root: HashMap<u32, usize> = HashMap::new();
        let mut pieces: Vec<Mesh> = Vec::new();
        let mut remap: Vec<u32> = vec![u32::MAX; n];
        for f in &self.faces {
            let root = find(&mut parent, f[0]);
            let k = *piece_of_root.entry(root).or_insert_with(|| {
                pieces.push(Mesh::default());
                pieces.len() - 1
            });
            let piece = &mut pieces[k];
            let face = f.map(|v| {
                if remap[v as usize] == u32::MAX {
                    remap[v as usize] = piece.vertices.len() as u32;
                    piece.vertices.push(self.vertices[v as usize]);
                }
                remap[v as usize]
            });
            piece.faces.push(face);
        }
        pieces
    }

    /// Anade otra malla al final (sus indices se desplazan).
    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.faces
            .extend(other.faces.iter().map(|f| f.map(|v| v + base)));
    }

    /// Se queda con la pieza conexa con mas caras y quita vertices sin usar.
    /// Devuelve cuantas piezas se han quitado.
    pub fn keep_largest_component(&mut self) -> usize {
        let n = self.vertices.len();
        let mut parent: Vec<u32> = (0..n as u32).collect();
        fn find(p: &mut [u32], mut x: u32) -> u32 {
            while p[x as usize] != x {
                p[x as usize] = p[p[x as usize] as usize];
                x = p[x as usize];
            }
            x
        }
        for f in &self.faces {
            let a = find(&mut parent, f[0]);
            for &v in &f[1..] {
                let b = find(&mut parent, v);
                if a != b {
                    parent[b as usize] = a;
                }
            }
        }
        let mut count: HashMap<u32, usize> = HashMap::new();
        let roots: Vec<u32> = self.faces.iter().map(|f| find(&mut parent, f[0])).collect();
        for &r in &roots {
            *count.entry(r).or_insert(0) += 1;
        }
        let Some((&best, _)) = count
            .iter()
            .max_by_key(|&(r, c)| (*c, std::cmp::Reverse(*r)))
        else {
            return 0;
        };
        let removed = count.len() - 1;
        let mut i = 0;
        self.faces.retain(|_| {
            i += 1;
            roots[i - 1] == best
        });
        self.remove_unused_vertices();
        removed
    }

    /// Quita vertices que no usa ninguna cara y reindexa.
    pub fn remove_unused_vertices(&mut self) {
        let mut remap = vec![u32::MAX; self.vertices.len()];
        let mut verts = Vec::new();
        for f in &mut self.faces {
            for v in f.iter_mut() {
                if remap[*v as usize] == u32::MAX {
                    remap[*v as usize] = verts.len() as u32;
                    verts.push(self.vertices[*v as usize]);
                }
                *v = remap[*v as usize];
            }
        }
        self.vertices = verts;
    }
}

/// Clave exacta de un vertice (bits de f64; -0.0 normalizado a 0.0).
fn vertex_key(p: Vec3) -> [u64; 3] {
    p.map(|x| (if x == 0.0 { 0.0 } else { x }).to_bits())
}

/// Prepara la malla para el Voronoi (arista objetivo = cell_side / 6):
/// 1. subdivision 1->4 de toda la malla mientras la arista media sea mayor
///    que el objetivo;
/// 2. despues, parte solo las aristas que sigan midiendo mas del doble del
///    objetivo. Las mallas de CAD y de slicers mezclan triangulos diminutos
///    (detalles) con triangulos enormes (zonas planas): la arista media sale
///    pequena y sin este paso las zonas planas se quedaban con muy pocos
///    vertices (tubos largos y rectos en vez de celdas). Se parten primero
///    las mas largas, por si se llega al tope de caras;
/// 3. tras cada paso, giro de aristas en las zonas planas (ver
///    `flip_coplanar_delaunay`) para no arrastrar triangulos aguja.
pub fn ensure_resolution(mesh: Mesh, num_seeds: usize, max_faces: usize) -> Mesh {
    let cell_side = (mesh.area() / num_seeds.max(1) as f64).sqrt();
    let target_edge = cell_side / 6.0;
    let mut mesh = mesh;
    // Cada subdivision parte a la mitad la arista media. Los niveles se
    // calculan antes de girar aristas para no cambiar la resolucion.
    let mut avg_edge = mesh.mean_edge_length();
    mesh.flip_coplanar_delaunay();
    while avg_edge > target_edge && mesh.faces.len() * 4 <= max_faces {
        mesh = mesh.subdivide();
        mesh.flip_coplanar_delaunay();
        avg_edge *= 0.5;
    }
    // Partir primero las aristas mas largas: si se llega al tope de caras,
    // que no se queden sin partir los triangulos grandes (caras planas con
    // pocos triangulos) mientras se refina lo que ya era fino.
    let longest = mesh
        .edges_unique()
        .iter()
        .map(|[a, b]| dist(mesh.vertices[*a as usize], mesh.vertices[*b as usize]))
        .fold(0.0, f64::max);
    let mut h = longest;
    while h > 2.0 * target_edge && mesh.faces.len() < max_faces {
        h = (h * 0.5).max(2.0 * target_edge);
        mesh.split_long_edges(h, max_faces);
        mesh.flip_coplanar_delaunay();
    }
    mesh
}

/// Coseno maximo del angulo entre normales para considerar dos caras
/// coplanarias al girar su arista (~0,5 grados).
const FLIP_COPLANAR_COS: f64 = 0.99996;
/// Giros maximos por cara (por si los redondeos hicieran ciclar).
const FLIP_MAX_PER_FACE: usize = 30;

impl Mesh {
    /// Gira las aristas entre caras coplanarias que no cumplen Delaunay
    /// (angulos opuestos que suman mas de 180 grados). En una zona plana no
    /// cambia la forma, pero cambia los triangulos aguja (caras planas de
    /// muchos modelos, en abanico) por triangulos bien proporcionados. Con
    /// agujas, la subdivision deja aristas largas y estrechas y las fronteras
    /// Voronoi salen en zigzag: bultos y tramos sueltos en esas caras.
    /// Algoritmo de Lawson con cola: al girar una arista se revisan las
    /// cuatro de alrededor. Devuelve cuantas aristas ha girado.
    pub fn flip_coplanar_delaunay(&mut self) -> usize {
        let v = &self.vertices;
        let faces = &mut self.faces;
        let mut edge: HashMap<(u32, u32), u32> = HashMap::with_capacity(faces.len() * 3);
        for (i, f) in faces.iter().enumerate() {
            for k in 0..3 {
                edge.insert((f[k], f[(k + 1) % 3]), i as u32);
            }
        }
        let cot = |o: Vec3, p: Vec3, q: Vec3| {
            let (e1, e2) = (sub(p, o), sub(q, o));
            dot(e1, e2) / norm(cross(e1, e2)).max(1e-300)
        };
        let mut queue: Vec<(u32, u32)> = edge.keys().filter(|(a, b)| a < b).copied().collect();
        let max_flips = faces.len() * FLIP_MAX_PER_FACE;
        let mut flips = 0;
        while let Some((a, b)) = queue.pop() {
            if flips >= max_flips {
                break;
            }
            let (Some(&fi), Some(&gi)) = (edge.get(&(a, b)), edge.get(&(b, a))) else {
                continue;
            };
            let (fi, gi) = (fi as usize, gi as usize);
            if fi == gi {
                continue;
            }
            let (f, g) = (faces[fi], faces[gi]);
            let (Some(&c), Some(&d)) = (
                f.iter().find(|&&x| x != a && x != b),
                g.iter().find(|&&x| x != a && x != b),
            ) else {
                continue;
            };
            if c == d || edge.contains_key(&(c, d)) || edge.contains_key(&(d, c)) {
                continue;
            }
            let (pa, pb, pc, pd) = (v[a as usize], v[b as usize], v[c as usize], v[d as usize]);
            // Orientacion de f como (a, b, c): normal de la cara tal cual.
            let n1 = cross(sub(pb, pa), sub(pc, pa));
            let n2 = cross(sub(pa, pb), sub(pd, pb));
            let (l1, l2) = (norm(n1), norm(n2));
            if l1 < 1e-300 || l2 < 1e-300 || dot(n1, n2) < FLIP_COPLANAR_COS * l1 * l2 {
                continue;
            }
            // Delaunay: cot(angulo en c) + cot(angulo en d) >= 0.
            if cot(pc, pa, pb) + cot(pd, pb, pa) >= -1e-9 {
                continue;
            }
            // Las caras nuevas deben mirar hacia el mismo lado
            // (cuadrilatero convexo).
            let m1 = cross(sub(pa, pc), sub(pd, pc));
            let m2 = cross(sub(pb, pd), sub(pc, pd));
            if dot(m1, n1) <= 0.0 || dot(m2, n1) <= 0.0 {
                continue;
            }
            faces[fi] = [c, a, d];
            faces[gi] = [d, b, c];
            edge.remove(&(a, b));
            edge.remove(&(b, a));
            for (x, y, z) in [
                (c, a, fi),
                (a, d, fi),
                (d, c, fi),
                (d, b, gi),
                (b, c, gi),
                (c, d, gi),
            ] {
                edge.insert((x, y), z as u32);
            }
            queue.extend([(c, a), (a, d), (d, b), (b, c)]);
            flips += 1;
        }
        flips
    }
}

impl Mesh {
    /// Parte las aristas mas largas que `max_edge` por su punto medio hasta
    /// que ninguna lo sea (o se llegue a `max_faces`). Cada cara se divide en
    /// 2, 3 o 4 segun cuantas aristas largas tenga; como el punto medio de
    /// una arista es el mismo para sus dos caras, la malla sigue cerrada.
    pub fn split_long_edges(&mut self, max_edge: f64, max_faces: usize) {
        let max2 = max_edge * max_edge;
        loop {
            let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
            let long = |a: u32, b: u32, v: &[Vec3]| {
                let d = sub(v[a as usize], v[b as usize]);
                dot(d, d) > max2
            };
            let mut faces = Vec::with_capacity(self.faces.len());
            let mut split_any = false;
            for &[a, b, c] in &self.faces {
                let la = long(a, b, &self.vertices);
                let lb = long(b, c, &self.vertices);
                let lc = long(c, a, &self.vertices);
                if !(la || lb || lc) {
                    faces.push([a, b, c]);
                    continue;
                }
                split_any = true;
                let mut m = |x: u32, y: u32, verts: &mut Vec<Vec3>| -> u32 {
                    let key = if x < y { (x, y) } else { (y, x) };
                    *mid.entry(key).or_insert_with(|| {
                        verts.push(scale(add(verts[x as usize], verts[y as usize]), 0.5));
                        (verts.len() - 1) as u32
                    })
                };
                // Girar la cara para tratar los casos con una sola forma.
                match (la, lb, lc) {
                    (true, true, true) => {
                        let (ab, bc, ca) = (
                            m(a, b, &mut self.vertices),
                            m(b, c, &mut self.vertices),
                            m(c, a, &mut self.vertices),
                        );
                        faces.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
                    }
                    _ => {
                        // Rotar (a,b,c) hasta que la primera arista sea larga y,
                        // si hay dos, que sean la primera y la segunda.
                        let rots = [
                            (a, b, c, la, lb, lc),
                            (b, c, a, lb, lc, la),
                            (c, a, b, lc, la, lb),
                        ];
                        let &(p, q, r, l1, l2, _) = rots
                            .iter()
                            .find(|t| t.3 && (t.4 || !t.5))
                            .expect("hay al menos una arista larga");
                        let pq = m(p, q, &mut self.vertices);
                        if l1 && l2 {
                            let qr = m(q, r, &mut self.vertices);
                            faces.extend([[pq, q, qr], [p, pq, qr], [p, qr, r]]);
                        } else {
                            faces.extend([[p, pq, r], [pq, q, r]]);
                        }
                    }
                }
            }
            self.faces = faces;
            if !split_any || self.faces.len() >= max_faces {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tetraedro con normales hacia fuera.
    pub fn tetra() -> Mesh {
        Mesh::new(
            vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        )
    }

    #[test]
    fn tetra_basics() {
        let m = tetra();
        assert!(m.is_watertight());
        assert!((m.volume() - 1.0 / 6.0).abs() < 1e-12);
        assert_eq!(m.edges_unique().len(), 6);
    }

    #[test]
    fn subdivide_preserves_area_and_closure() {
        let m = tetra();
        let s = m.subdivide();
        assert_eq!(s.faces.len(), 16);
        assert_eq!(s.vertices.len(), 4 + 6);
        assert!((s.area() - m.area()).abs() < 1e-12);
        assert!((s.volume() - m.volume()).abs() < 1e-12);
        assert!(s.is_watertight());
    }

    #[test]
    fn el_giro_de_aristas_quita_las_agujas_de_una_cara_plana() {
        // Abanico de agujas: un rectangulo plano largo triangulado desde una
        // esquina (como las caras planas de muchos STL).
        let mut verts: Vec<Vec3> = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        verts.extend((0..=10).rev().map(|i| [i as f64, 1.0, 0.0]));
        let n = verts.len();
        verts.push([5.0, 0.5, -1.0]);
        let mut faces: Vec<[u32; 3]> = (1..n as u32 - 1).map(|i| [0, i, i + 1]).collect();
        // Piramide por debajo para cerrar la malla.
        faces.extend((0..n as u32).map(|i| [(i + 1) % n as u32, i, n as u32]));
        let mut m = Mesh::new(verts, faces);
        let worst = |m: &Mesh| {
            (0..m.faces.len())
                .filter(|&f| m.faces[f].iter().all(|&i| m.vertices[i as usize][2] == 0.0))
                .map(|f| {
                    let [a, b, c] = m.triangle(f);
                    let e = [dist(a, b), dist(b, c), dist(c, a)];
                    e.iter().cloned().fold(0.0, f64::max)
                        / e.iter().cloned().fold(f64::MAX, f64::min)
                })
                .fold(0.0, f64::max)
        };
        let (area, vol) = (m.area(), m.volume());
        let antes = worst(&m);
        assert!(m.flip_coplanar_delaunay() > 0);
        assert!(m.is_watertight());
        assert!((m.area() - area).abs() < 1e-9 && (m.volume() - vol).abs() < 1e-9);
        // Los lados del cono no se tocan (no son coplanarios).
        assert!(m.faces.iter().filter(|f| f.contains(&(n as u32))).count() == n);
        assert!(worst(&m) < antes * 0.6, "{} -> {}", antes, worst(&m));
    }

    #[test]
    fn soup_is_welded() {
        let m = tetra();
        let soup: Vec<[Vec3; 3]> = (0..m.faces.len()).map(|f| m.triangle(f)).collect();
        let w = Mesh::from_triangle_soup(&soup);
        assert_eq!(w.vertices.len(), 4);
        assert!(w.is_watertight());
    }

    #[test]
    fn degenerate_faces_removed() {
        let mut m = tetra();
        m.faces.push([0, 0, 1]);
        m.vertices.push([2., 0., 0.]); // colineal con 0 y 1
        m.faces.push([0, 1, 4]);
        m.remove_degenerate_faces();
        assert_eq!(m.faces.len(), 4);
    }

    #[test]
    fn split_long_edges_cierra_y_limita() {
        // Caja muy alargada: triangulos enormes en las caras largas.
        let v = vec![
            [0., 0., 0.],
            [100., 0., 0.],
            [100., 1., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [100., 0., 1.],
            [100., 1., 1.],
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
        let mut m = Mesh::new(v, f);
        let (a0, v0) = (m.area(), m.volume());
        m.split_long_edges(2.0, 1_000_000);
        assert!(m.is_watertight());
        assert!((m.area() - a0).abs() < 1e-9 && (m.volume() - v0).abs() < 1e-9);
        let longest = m
            .edges_unique()
            .iter()
            .map(|[a, b]| dist(m.vertices[*a as usize], m.vertices[*b as usize]))
            .fold(0.0, f64::max);
        assert!(longest <= 2.0, "arista mas larga {longest}");
    }

    #[test]
    fn ensure_resolution_reaches_target() {
        let m = ensure_resolution(tetra(), 430, 2_000_000);
        let cell = (m.area() / 430.0).sqrt();
        assert!(m.mean_edge_length() <= cell / 6.0);
        assert!(m.is_watertight());
    }
}
