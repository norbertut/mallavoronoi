//! Pruebas de semillas y curvas Voronoi con mallas reales.

use mallavoronoi::{io, mesh, rng::Rng, sampling, voronoi};
use std::path::Path;

fn cilindro(seeds: usize) -> mesh::Mesh {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cilindro.stl");
    mesh::ensure_resolution(io::load(&p).unwrap(), seeds, 2_000_000)
}

#[test]
fn semillas_repartidas() {
    let m = cilindro(430);
    let s = sampling::sample_surface_even(&m, 430, &mut Rng::new(1));
    assert_eq!(s.len(), 430);
    let r = (m.area() / (3.0 * 430.0)).sqrt();
    for i in 0..s.len() {
        for j in i + 1..s.len() {
            assert!(mesh::dist(s[i], s[j]) >= r, "semillas demasiado juntas");
        }
    }
}

#[test]
fn curvas_cilindro() {
    let m = cilindro(430);
    let c = voronoi::generate_curves(&m, 430, 1, 0);
    let n = c.paths.len();
    // Superficie cerrada de genero 0: aristas Voronoi = 3(N-2) = 1284.
    assert!((1150..=1350).contains(&n), "{n} curvas");
    for p in &c.paths {
        assert!(p.len() >= 2);
        assert!(p.windows(2).all(|w| w[0] != w[1]), "puntos repetidos");
        let l = voronoi::polyline_length(p);
        assert!(l < c.cell_side * 4.0, "curva demasiado larga: {l}");
    }
}

#[test]
fn curvas_reproducibles() {
    let m = cilindro(250);
    let a = voronoi::generate_curves(&m, 250, 42, 0);
    let b = voronoi::generate_curves(&m, 250, 42, 0);
    assert_eq!(a.paths, b.paths);
    let c = voronoi::generate_curves(&m, 250, 43, 0);
    assert_ne!(a.paths, c.paths);
}
