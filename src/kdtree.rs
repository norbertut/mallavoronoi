//! KD-tree estatico 3D para vecino mas cercano.

use crate::mesh::Vec3;

pub struct KdTree {
    points: Vec<Vec3>,
    /// Indices permutados: cada subarbol es un rango contiguo con la mediana
    /// en el centro (arbol implicito).
    order: Vec<u32>,
    axis: Vec<u8>,
}

impl KdTree {
    pub fn new(points: &[Vec3]) -> Self {
        let mut order: Vec<u32> = (0..points.len() as u32).collect();
        let mut axis = vec![0u8; points.len()];
        build(points, &mut order, &mut axis, 0);
        KdTree {
            points: points.to_vec(),
            order,
            axis,
        }
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Indice del punto mas cercano a `q` y su distancia al cuadrado.
    pub fn nearest(&self, q: Vec3) -> (usize, f64) {
        assert!(!self.points.is_empty(), "KdTree vacio");
        let mut best = (usize::MAX, f64::INFINITY);
        self.search(q, 0, self.order.len(), &mut best);
        best
    }

    /// Como `nearest`, pero solo entre los puntos que cumplen `ok`. `None`
    /// si ninguno la cumple.
    pub fn nearest_where(&self, q: Vec3, ok: &impl Fn(usize) -> bool) -> Option<(usize, f64)> {
        let mut best = (usize::MAX, f64::INFINITY);
        self.search_where(q, 0, self.order.len(), ok, &mut best);
        (best.0 != usize::MAX).then_some(best)
    }

    fn search_where(
        &self,
        q: Vec3,
        lo: usize,
        hi: usize,
        ok: &impl Fn(usize) -> bool,
        best: &mut (usize, f64),
    ) {
        if lo >= hi {
            return;
        }
        let mid = lo + (hi - lo) / 2;
        let idx = self.order[mid] as usize;
        let p = self.points[idx];
        let d2 = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2);
        if (d2 < best.1 || (d2 == best.1 && idx < best.0)) && ok(idx) {
            *best = (idx, d2);
        }
        let ax = self.axis[mid] as usize;
        let diff = q[ax] - p[ax];
        let (near, far) = if diff < 0.0 {
            ((lo, mid), (mid + 1, hi))
        } else {
            ((mid + 1, hi), (lo, mid))
        };
        self.search_where(q, near.0, near.1, ok, best);
        if diff * diff <= best.1 {
            self.search_where(q, far.0, far.1, ok, best);
        }
    }

    fn search(&self, q: Vec3, lo: usize, hi: usize, best: &mut (usize, f64)) {
        if lo >= hi {
            return;
        }
        let mid = lo + (hi - lo) / 2;
        let idx = self.order[mid] as usize;
        let p = self.points[idx];
        let d2 = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2);
        // Empate: el indice menor (resultado estable).
        if d2 < best.1 || (d2 == best.1 && idx < best.0) {
            *best = (idx, d2);
        }
        let ax = self.axis[mid] as usize;
        let diff = q[ax] - p[ax];
        let (near, far) = if diff < 0.0 {
            ((lo, mid), (mid + 1, hi))
        } else {
            ((mid + 1, hi), (lo, mid))
        };
        self.search(q, near.0, near.1, best);
        if diff * diff <= best.1 {
            self.search(q, far.0, far.1, best);
        }
    }
}

fn build(points: &[Vec3], order: &mut [u32], axis: &mut [u8], depth: usize) {
    if order.len() <= 1 {
        if let Some(a) = axis.first_mut() {
            *a = (depth % 3) as u8;
        }
        return;
    }
    // Eje de mayor extension: arbol mas equilibrado en mallas alargadas.
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for &i in order.iter() {
        let p = points[i as usize];
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let ax = (0..3)
        .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
        .unwrap();
    let mid = order.len() / 2;
    order.select_nth_unstable_by(mid, |&a, &b| {
        points[a as usize][ax].total_cmp(&points[b as usize][ax])
    });
    axis[mid] = ax as u8;
    let (left, rest) = order.split_at_mut(mid);
    let (al, arest) = axis.split_at_mut(mid);
    build(points, left, al, depth + 1);
    build(points, &mut rest[1..], &mut arest[1..], depth + 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn matches_brute_force() {
        let mut rng = Rng::new(7);
        let pts: Vec<Vec3> = (0..2000)
            .map(|_| [rng.f64() * 10.0, rng.f64() * 3.0, rng.f64()])
            .collect();
        let tree = KdTree::new(&pts);
        for _ in 0..500 {
            let q = [
                rng.f64() * 12.0 - 1.0,
                rng.f64() * 4.0 - 0.5,
                rng.f64() * 2.0 - 0.5,
            ];
            let (i, d2) = tree.nearest(q);
            let (bi, bd2) = pts
                .iter()
                .enumerate()
                .map(|(i, p)| (i, crate::mesh::dist(*p, q).powi(2)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            assert!((d2 - bd2).abs() < 1e-12, "{i} vs {bi}");
            // Solo indices pares.
            let (j, e2) = tree.nearest_where(q, &|k| k % 2 == 0).unwrap();
            let be2 = pts
                .iter()
                .enumerate()
                .filter(|(k, _)| k % 2 == 0)
                .map(|(_, p)| crate::mesh::dist(*p, q).powi(2))
                .fold(f64::INFINITY, f64::min);
            assert!(j % 2 == 0 && (e2 - be2).abs() < 1e-12);
        }
        assert!(tree.nearest_where([0.0; 3], &|_| false).is_none());
    }
}
