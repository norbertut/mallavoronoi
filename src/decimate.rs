//! Reduccion de caras por colapso de aristas con error cuadratico
//! (Garland-Heckbert, como "Quadric Edge Collapse" de MeshLab).
//!
//! Por pasadas en vez de con monticulo: en cada pasada se calcula el coste de
//! todas las aristas en paralelo, se fija un umbral (cuantil del coste) y se
//! colapsan las aristas por debajo del umbral recorriendolas en el orden de
//! memoria (= orden espacial), sin tocar dos veces el mismo vertice.
//! - Con monticulo: 24 s en el cilindro (millones de entradas caducadas).
//! - Por pasadas recorriendo en orden de coste: 10 s (saltos por toda la
//!   memoria en cada colapso).
//! - Con umbral y orden de memoria: acceso secuencial, mucho mas rapido.
//!
//! Mantiene la malla cerrada y manifold (se comprueba contra el estado actual
//! antes de cada colapso):
//! - condicion de enlace: los dos extremos solo comparten los 2 vertices
//!   opuestos (si no, el colapso pegaria dos superficies);
//! - ningun triangulo vecino se da la vuelta ni queda degenerado;
//! - ningun vertice queda con menos de 3 vecinos.

use crate::mesh::{Mesh, Vec3, add, cross, dist, dot, norm, scale, sub};
use rayon::prelude::*;

/// Fraccion maxima de aristas (las mas baratas) que entra en una pasada.
const PASS_FRACTION: f64 = 0.5;

/// Cuadrica simetrica 4x4 guardada como 10 coeficientes.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    /// Plano n.x + d = 0 con peso w.
    fn plane(n: Vec3, d: f64, w: f64) -> Self {
        let [a, b, c] = n;
        Quadric([
            a * a * w,
            a * b * w,
            a * c * w,
            a * d * w,
            b * b * w,
            b * c * w,
            b * d * w,
            c * c * w,
            c * d * w,
            d * d * w,
        ])
    }
    fn add(&self, o: &Quadric) -> Quadric {
        let mut r = [0.0; 10];
        for (k, x) in r.iter_mut().enumerate() {
            *x = self.0[k] + o.0[k];
        }
        Quadric(r)
    }
    fn error(&self, p: Vec3) -> f64 {
        let q = &self.0;
        let [x, y, z] = p;
        q[0] * x * x
            + 2.0 * q[1] * x * y
            + 2.0 * q[2] * x * z
            + 2.0 * q[3] * x
            + q[4] * y * y
            + 2.0 * q[5] * y * z
            + 2.0 * q[6] * y
            + q[7] * z * z
            + 2.0 * q[8] * z
            + q[9]
    }
    /// Punto de error minimo, si el sistema 3x3 esta bien condicionado.
    fn optimum(&self) -> Option<Vec3> {
        let q = &self.0;
        let m = [[q[0], q[1], q[2]], [q[1], q[4], q[5]], [q[2], q[5], q[7]]];
        let b = [-q[3], -q[6], -q[8]];
        let det3 = |a: &[[f64; 3]; 3]| {
            a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
                - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
        };
        let det = det3(&m);
        let tr = (m[0][0] + m[1][1] + m[2][2]).abs();
        if det.abs() <= 1e-10 * tr.powi(3).max(1e-300) {
            return None;
        }
        // Regla de Cramer.
        let col = |k: usize| {
            let mut a = m;
            for i in 0..3 {
                a[i][k] = b[i];
            }
            det3(&a) / det
        };
        Some([col(0), col(1), col(2)])
    }
}

#[derive(Clone, Copy)]
struct Candidate {
    cost: f64,
    a: u32,
    b: u32,
    target: Vec3,
}

fn candidate(pos: &[Vec3], quad: &[Quadric], a: u32, b: u32) -> Candidate {
    let q = quad[a as usize].add(&quad[b as usize]);
    let (pa, pb) = (pos[a as usize], pos[b as usize]);
    let mid = scale(add(pa, pb), 0.5);
    // Optimo de la cuadrica solo si no se aleja de la arista.
    let mut target = match q.optimum() {
        Some(x) if dist(x, mid) <= dist(pa, pb) => x,
        _ => mid,
    };
    let mut cost = q.error(target);
    for p in [pa, pb, mid] {
        let e = q.error(p);
        if e < cost {
            cost = e;
            target = p;
        }
    }
    Candidate {
        cost: cost.max(0.0),
        a,
        b,
        target,
    }
}

/// Estado mutable de una pasada.
struct State<'m> {
    pos: &'m mut [Vec3],
    quad: &'m mut [Quadric],
    faces: &'m mut [[u32; 3]],
    face_alive: Vec<bool>,
    vfaces: Vec<Vec<u32>>,
}

impl State<'_> {
    /// Comprueba contra el estado actual que colapsar a-b en `target` no
    /// rompe la malla. En una malla cerrada el numero de vecinos de un
    /// vertice es su numero de caras, asi que no hace falta construir listas
    /// de vecinos (era lo que mas tardaba).
    fn can_collapse(&self, a: u32, b: u32, target: Vec3) -> bool {
        let fa = &self.vfaces[a as usize];
        let fb = &self.vfaces[b as usize];
        // Tras el colapso, a tendria deg(a) + deg(b) - 4 vecinos: minimo 3.
        if fa.len() + fb.len() < 7 {
            return false;
        }
        // Condicion de enlace: exactamente 2 vecinos comunes.
        let mut common = [u32::MAX; 2];
        let mut ncommon = 0;
        for &f in fa {
            for &w in &self.faces[f as usize] {
                if w == a || w == b || common[..ncommon].contains(&w) {
                    continue;
                }
                if fb.iter().any(|&g| self.faces[g as usize].contains(&w)) {
                    if ncommon == 2 {
                        return false;
                    }
                    common[ncommon] = w;
                    ncommon += 1;
                }
            }
        }
        if ncommon != 2 {
            return false;
        }
        // Los vertices opuestos pierden un vecino: que les queden al menos 3.
        if common.iter().any(|&c| self.vfaces[c as usize].len() <= 3) {
            return false;
        }
        // Ningun triangulo se da la vuelta ni queda degenerado.
        for v in [a, b] {
            for &f in &self.vfaces[v as usize] {
                let tri = self.faces[f as usize];
                if tri.contains(&a) && tri.contains(&b) {
                    continue; // desaparece
                }
                let p = tri.map(|w| self.pos[w as usize]);
                let n_old = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                let q = tri.map(|w| {
                    if w == a || w == b {
                        target
                    } else {
                        self.pos[w as usize]
                    }
                });
                let n_new = cross(sub(q[1], q[0]), sub(q[2], q[0]));
                let (lo, ln) = (norm(n_old), norm(n_new));
                if ln <= 1e-12 * (lo + 1e-300) || dot(n_old, n_new) < 0.2 * lo * ln {
                    return false;
                }
            }
        }
        true
    }

    /// Colapsa b en a (a queda en `target`). Devuelve caras eliminadas.
    fn collapse(&mut self, a: u32, b: u32, target: Vec3) -> usize {
        let mut removed = 0;
        let bf = std::mem::take(&mut self.vfaces[b as usize]);
        for f in bf {
            let tri = self.faces[f as usize];
            if tri.contains(&a) {
                self.face_alive[f as usize] = false;
                removed += 1;
                for w in tri {
                    if w != b {
                        self.vfaces[w as usize].retain(|&g| g != f);
                    }
                }
            } else {
                for w in self.faces[f as usize].iter_mut() {
                    if *w == b {
                        *w = a;
                    }
                }
                self.vfaces[a as usize].push(f);
            }
        }
        self.pos[a as usize] = target;
        self.quad[a as usize] = self.quad[a as usize].add(&self.quad[b as usize]);
        removed
    }
}

fn edges_par(faces: &[[u32; 3]]) -> Vec<[u32; 2]> {
    let mut e: Vec<[u32; 2]> = faces
        .par_iter()
        .flat_map_iter(|f| {
            // En una malla cerrada cada arista sale en dos caras, una en cada
            // sentido: basta con la de a < b (la mitad de memoria). El dedup
            // cubre mallas que no sean del todo cerradas.
            (0..3).filter_map(move |k| {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                (a < b).then_some([a, b])
            })
        })
        .collect();
    e.par_sort_unstable();
    e.dedup();
    e
}

/// Una pasada. `ratio` es la fraccion estimada de candidatos que acaban
/// colapsando (se actualiza con lo observado). Devuelve caras quitadas.
fn pass(
    pos: &mut Vec<Vec3>,
    quad: &mut Vec<Quadric>,
    faces: &mut Vec<[u32; 3]>,
    target_faces: usize,
    ratio: &mut f64,
) -> usize {
    // Memoria: con 6-7M de caras esta pasada es el pico de todo el proceso
    // (en la version web el limite es de unos 2 GB). Por eso solo se guardan
    // los candidatos bajo el umbral y cada estructura se libera en cuanto
    // deja de hacer falta. El resultado es el mismo que guardandolo todo.
    let (face_alive, faces_left) = {
        let cands = {
            let edges = edges_par(faces);
            if edges.is_empty() {
                return 0;
            }
            let costs: Vec<f64> = edges
                .par_iter()
                .map(|&[a, b]| candidate(pos, quad, a, b).cost)
                .collect();
            // Umbral: tantos candidatos como hagan falta para llegar al
            // objetivo en esta pasada (segun `ratio`), sin pasar de
            // PASS_FRACTION.
            let needed = (faces.len().saturating_sub(target_faces)).div_ceil(2);
            let want = (needed as f64 / *ratio).ceil() as usize;
            let k = want
                .min((edges.len() as f64 * PASS_FRACTION) as usize)
                .clamp(1, edges.len() - 1);
            let threshold = {
                let mut sel = costs.clone();
                *sel.select_nth_unstable_by(k, f64::total_cmp).1
            };
            // Solo la pareja de vertices, en el mismo orden que las aristas
            // (orden de memoria). El destino se recalcula al usarla: da lo
            // mismo porque sus vertices no cambian en esta pasada (`locked`).
            edges
                .par_iter()
                .zip(costs.par_iter())
                .filter(|(_, c)| **c <= threshold)
                .map(|(e, _)| *e)
                .collect::<Vec<[u32; 2]>>()
        };

        let n = pos.len();
        let mut deg = vec![0u32; n];
        for f in faces.iter() {
            for &v in f {
                deg[v as usize] += 1;
            }
        }
        let mut vfaces: Vec<Vec<u32>> = deg
            .iter()
            .map(|&d| Vec::with_capacity(d as usize + 4))
            .collect();
        drop(deg);
        for (fi, f) in faces.iter().enumerate() {
            for &v in f {
                vfaces[v as usize].push(fi as u32);
            }
        }
        let nf = faces.len();
        let mut st = State {
            pos,
            quad,
            faces,
            face_alive: vec![true; nf],
            vfaces,
        };
        // Un vertice que ya se movio (o desaparecio) en esta pasada tiene
        // costes caducados: espera a la siguiente.
        let mut locked = vec![false; n];
        let mut faces_left = nf;
        let (mut considered, mut collapsed) = (0usize, 0usize);
        for &[a, b] in &cands {
            if faces_left <= target_faces {
                break;
            }
            considered += 1;
            if locked[a as usize] || locked[b as usize] {
                continue;
            }
            let c = candidate(st.pos, st.quad, a, b);
            if !st.can_collapse(c.a, c.b, c.target) {
                continue;
            }
            faces_left -= st.collapse(c.a, c.b, c.target);
            collapsed += 1;
            locked[c.a as usize] = true;
            locked[c.b as usize] = true;
        }
        if considered > 0 {
            *ratio = (collapsed as f64 / considered as f64).clamp(0.05, 1.0);
        }
        (st.face_alive, faces_left)
    };
    let nf = face_alive.len();
    let n = pos.len();

    // Compactar: caras vivas y vertices usados (con su cuadrica).
    let mut k = 0;
    faces.retain(|_| {
        k += 1;
        face_alive[k - 1]
    });
    let mut remap = vec![u32::MAX; n];
    let mut new_pos = Vec::with_capacity(n);
    let mut new_quad = Vec::with_capacity(n);
    for f in faces.iter_mut() {
        for v in f.iter_mut() {
            if remap[*v as usize] == u32::MAX {
                remap[*v as usize] = new_pos.len() as u32;
                new_pos.push(pos[*v as usize]);
                new_quad.push(quad[*v as usize]);
            }
            *v = remap[*v as usize];
        }
    }
    *pos = new_pos;
    *quad = new_quad;
    nf - faces_left
}

/// Reduce la malla hasta `target_faces` caras (o hasta donde se pueda sin
/// romperla). Devuelve una malla nueva compacta.
/// Toma la malla en propiedad para no duplicarla en memoria.
pub fn decimate(mesh: Mesh, target_faces: usize) -> Mesh {
    if target_faces >= mesh.faces.len() {
        return mesh;
    }
    let Mesh {
        vertices: mut pos,
        mut faces,
    } = mesh;
    let mut quad = vec![Quadric::default(); pos.len()];
    for f in &faces {
        let p = f.map(|v| pos[v as usize]);
        let c = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let l = norm(c);
        if l > 0.0 {
            let nrm = scale(c, 1.0 / l);
            // Peso = area: los triangulos grandes mandan mas.
            let q = Quadric::plane(nrm, -dot(nrm, p[0]), 0.5 * l);
            for &v in f {
                quad[v as usize] = quad[v as usize].add(&q);
            }
        }
    }
    let mut ratio = 0.25;
    while faces.len() > target_faces {
        if pass(&mut pos, &mut quad, &mut faces, target_faces, &mut ratio) == 0 {
            break; // no se puede reducir mas sin romper la malla
        }
    }
    Mesh::new(pos, faces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tubes::{TubeParams, build_tubes};
    use std::f64::consts::PI;

    #[test]
    fn halves_a_capsule_and_keeps_it_closed() {
        let paths = vec![vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]];
        let m = build_tubes(&paths, &TubeParams::for_radius(1.0));
        let d = decimate(m.clone(), m.faces.len() / 2);
        assert!(d.faces.len() <= m.faces.len() / 2 + 2);
        assert!(d.is_watertight());
        let expected = PI * 10.0 + 4.0 / 3.0 * PI;
        assert!((d.volume() - expected).abs() / expected < 0.05);
    }

    #[test]
    fn quarter_of_a_junction_stays_closed() {
        let c = [0.0, 0.0, 0.0];
        let paths = vec![
            vec![c, [5.0, 0.0, 0.0]],
            vec![c, [-2.5, 4.3, 0.0]],
            vec![c, [-2.5, -4.3, 0.0]],
        ];
        let m = build_tubes(&paths, &TubeParams::for_radius(0.7));
        let d = decimate(m.clone(), m.faces.len() / 4);
        assert!(d.is_watertight());
        assert!(d.faces.len() <= m.faces.len() / 4 + 2);
    }

    #[test]
    fn quadric_optimum_is_corner_of_three_planes() {
        let q = Quadric::plane([1.0, 0.0, 0.0], -1.0, 1.0)
            .add(&Quadric::plane([0.0, 1.0, 0.0], -2.0, 1.0))
            .add(&Quadric::plane([0.0, 0.0, 1.0], -3.0, 1.0));
        let x = q.optimum().unwrap();
        assert!(dist(x, [1.0, 2.0, 3.0]) < 1e-12);
        assert!(q.error(x).abs() < 1e-12);
    }
}
