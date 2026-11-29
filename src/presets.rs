//! Valores de las opciones del formulario web (y de la CLI por defecto).
//!
//! Calibrado con el cilindro de prueba (`tests/fixtures/cilindro.stl`, 5 cm):
//! con "estandar" el tubo sale de ~1,05 mm (4V/A), unos 37 agujeros por
//! anillo de corte y CV del hueco ~0,36. Ver `tests/calibracion.rs`.

/// Celdas Voronoi para "menos" / "estandar" / "mas" agujeros.
pub const CELLS_LESS: usize = 372;
pub const DEFAULT_CELLS: usize = 641;
pub const CELLS_MORE: usize = 894;

/// Radio del tubo como fraccion del lado de celda para "fino" / "estandar"
/// / "grueso" (proporcion 0,58 : 1 : 1,5).
pub const RADIUS_FRAC_THIN: f64 = 0.062;
pub const DEFAULT_RADIUS_FRAC: f64 = 0.107;
pub const RADIUS_FRAC_THICK: f64 = 0.16;

/// Iteraciones de relajacion de Lloyd por defecto (CV del hueco 0,44 -> 0,36).
pub const DEFAULT_LLOYD: usize = 5;

/// Celdas para el valor `holes` del formulario: "less", "standard", "more".
pub fn cells_for(holes: &str) -> usize {
    match holes {
        "less" => CELLS_LESS,
        "more" => CELLS_MORE,
        _ => DEFAULT_CELLS,
    }
}

/// Radio para el valor `thick` del formulario: "thin", "standard", "thick".
pub fn radius_frac_for(thick: &str) -> f64 {
    match thick {
        "thin" => RADIUS_FRAC_THIN,
        "thick" => RADIUS_FRAC_THICK,
        _ => DEFAULT_RADIUS_FRAC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valores_del_formulario() {
        assert_eq!(cells_for("standard"), DEFAULT_CELLS);
        assert!(cells_for("less") < DEFAULT_CELLS && cells_for("more") > DEFAULT_CELLS);
        assert_eq!(radius_frac_for("otra cosa"), DEFAULT_RADIUS_FRAC);
        assert!(radius_frac_for("thin") < DEFAULT_RADIUS_FRAC);
        assert!(radius_frac_for("thick") > DEFAULT_RADIUS_FRAC);
    }
}
