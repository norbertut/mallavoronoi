//! Pruebas de E/S con las mallas reales de tests/fixtures.

use mallavoronoi::{io, mesh};
use std::path::Path;

fn fixture(name: &str) -> mesh::Mesh {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    io::load(&p).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn cilindro_carga_cerrado() {
    let m = fixture("cilindro.stl");
    assert!(m.faces.len() > 100);
    assert!(
        m.is_watertight(),
        "el cilindro de prueba deberia ser cerrado"
    );
    assert!(m.volume() > 0.0, "normales hacia fuera");
}

#[test]
fn cilindro_subdivision_y_roundtrip() {
    let m = fixture("cilindro.stl");
    let s = mesh::ensure_resolution(m.clone(), 430, 2_000_000);
    let cell = (s.area() / 430.0).sqrt();
    assert!(s.mean_edge_length() <= cell / 6.0);
    assert!(s.is_watertight());
    assert!((s.area() - m.area()).abs() / m.area() < 1e-9);

    for ext in ["stl", "ply"] {
        let dir = std::env::temp_dir().join(format!("mv_test_{}.{ext}", std::process::id()));
        io::save(&s, &dir).unwrap();
        let back = io::load(&dir).unwrap();
        std::fs::remove_file(&dir).ok();
        assert_eq!(back.faces.len(), s.faces.len(), "{ext}");
        assert!(back.is_watertight(), "{ext}");
        assert!((back.area() - s.area()).abs() / s.area() < 1e-5, "{ext}");
    }
}

#[test]
fn malla_grande_opcional_carga() {
    // Malla grande (escaneado real) que no esta en el repositorio. Se busca
    // en la variable MALLAVORONOI_MODELOS o en ../mallavoronoi-privado/modelos;
    // si no esta, el test se salta.
    let dir = std::env::var("MALLAVORONOI_MODELOS").map_or_else(
        |_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../mallavoronoi-privado/modelos"),
        std::path::PathBuf::from,
    );
    let p = dir.join("escaneado_3dmakerfest.stl");
    if !p.exists() {
        eprintln!("(saltado: no esta {})", p.display());
        return;
    }
    let m = io::load(&p).unwrap();
    assert!(m.faces.len() > 100_000);
    assert!(m.area() > 0.0);
}
