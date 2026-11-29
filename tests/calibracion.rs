//! Calibracion de los valores por defecto. Lento: solo con
//!   cargo test --release -- --ignored
//!
//! Con el cilindro de prueba y las opciones "estandar" se espera:
//! grosor ~1,04 mm (4V/A), ~34 agujeros por anillo de corte, hueco medio
//! ~3,05 mm y CV del hueco ~0,34. Si cambias el pipeline y esto falla, revisa
//! `src/presets.rs`.

use mallavoronoi::{io, pipeline, stats};
use std::path::Path;

#[test]
#[ignore]
fn cilindro_estandar_dentro_de_lo_calibrado() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cilindro.stl");
    let out = pipeline::run(io::load(&p).unwrap(), &pipeline::Options::default()).unwrap();
    let s = stats::compute(&out.mesh, true);
    let rings = s.rings.clone().unwrap();
    println!("{s}");
    assert!(s.watertight && s.pieces == 1);
    assert!(
        (1.00..=1.10).contains(&s.tube_diameter),
        "grosor {}",
        s.tube_diameter
    );
    assert!(
        (32.0..=40.0).contains(&rings.holes_mean),
        "anillo {}",
        rings.holes_mean
    );
    assert!(
        (2.5..=3.2).contains(&rings.gap_mean),
        "hueco {}",
        rings.gap_mean
    );
    assert!(rings.gap_cv < 0.41, "CV {}", rings.gap_cv);
}
