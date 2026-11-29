//! Suavizados de malla:
//! - Taubin (lambda | mu): reparte los triangulos sin encoger.
//! - Laplaciano simple: redondea codos y uniones
//!   pero encoge (los tubos adelgazan).
//!
//! La conectividad (`Adjacency`) se calcula una vez y se reutiliza mientras
//! no cambien las caras: recalcularla en cada llamada era lo que mas tardaba
//! con muchas semillas.

use crate::mesh::{Mesh, Vec3};
use rayon::prelude::*;

/// Vecinos de cada vertice en formato CSR (offsets + lista).
pub struct Adjacency {
    off: Vec<u32>,
    adj: Vec<u32>,
}

impl Adjacency {
    pub fn new(mesh: &Mesh) -> Self {
        let edges = mesh.edges_unique();
        let n = mesh.vertices.len();
        let mut off = vec![0u32; n + 1];
        for [a, b] in &edges {
            off[*a as usize + 1] += 1;
            off[*b as usize + 1] += 1;
        }
        for i in 0..n {
            off[i + 1] += off[i];
        }
        let mut fill = off.clone();
        let mut adj = vec![0u32; edges.len() * 2];
        for [a, b] in &edges {
            adj[fill[*a as usize] as usize] = *b;
            fill[*a as usize] += 1;
            adj[fill[*b as usize] as usize] = *a;
            fill[*b as usize] += 1;
        }
        Adjacency { off, adj }
    }

    fn step(&self, src: &[Vec3], dst: &mut [Vec3], factor: f64) {
        dst.par_iter_mut().enumerate().for_each(|(i, out)| {
            let nb = &self.adj[self.off[i] as usize..self.off[i + 1] as usize];
            let p = src[i];
            if nb.is_empty() {
                *out = p;
                return;
            }
            let mut c = [0.0; 3];
            for &j in nb {
                let q = src[j as usize];
                c[0] += q[0];
                c[1] += q[1];
                c[2] += q[2];
            }
            let inv = 1.0 / nb.len() as f64;
            for k in 0..3 {
                out[k] = p[k] + factor * (c[k] * inv - p[k]);
            }
        });
    }

    /// Laplaciano simple: `iterations` pasadas con `factor` (se usa 0,8).
    pub fn laplacian(&self, vertices: &mut Vec<Vec3>, iterations: usize, factor: f64) {
        let mut b = vertices.clone();
        for _ in 0..iterations {
            self.step(vertices, &mut b, factor);
            std::mem::swap(vertices, &mut b);
        }
    }

    /// `iterations` pasadas de (lambda, mu). Valores clasicos: 0.5 / -0.53.
    pub fn taubin(&self, vertices: &mut [Vec3], iterations: usize, lambda: f64, mu: f64) {
        let mut b = vertices.to_vec();
        for _ in 0..iterations {
            self.step(vertices, &mut b, lambda);
            self.step(&b, vertices, mu);
        }
    }
}

/// Atajo: Laplaciano sobre una malla (calcula la conectividad).
pub fn laplacian(mesh: &mut Mesh, iterations: usize, factor: f64) {
    if iterations > 0 {
        Adjacency::new(mesh).laplacian(&mut mesh.vertices, iterations, factor);
    }
}

/// Atajo: Taubin sobre una malla (calcula la conectividad).
pub fn taubin(mesh: &mut Mesh, iterations: usize, lambda: f64, mu: f64) {
    if iterations > 0 {
        Adjacency::new(mesh).taubin(&mut mesh.vertices, iterations, lambda, mu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tubes::{TubeParams, build_tubes};

    #[test]
    fn taubin_keeps_volume_and_closure() {
        let paths = vec![vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]];
        let mut m = build_tubes(&paths, &TubeParams::for_radius(1.0));
        let v0 = m.volume();
        taubin(&mut m, 20, 0.5, -0.53);
        assert!(m.is_watertight());
        assert!(
            (m.volume() - v0).abs() / v0 < 0.03,
            "{} vs {v0}",
            m.volume()
        );
    }
}
