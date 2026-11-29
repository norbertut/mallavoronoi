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

/// Diametro del tubo en mm para "fino" / "estandar" / "grueso" (formulario
/// web). El numero de celdas sale de este grosor y del area de la pieza: la
/// celda estandar mide `diametro / (2 * DEFAULT_RADIUS_FRAC)`, unos 4,7
/// diametros, la proporcion calibrada con el cilindro.
pub const TUBE_MM_THIN: f64 = 0.8;
pub const TUBE_MM_STANDARD: f64 = 1.0;
pub const TUBE_MM_THICK: f64 = 1.5;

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

/// Diametro del tubo (mm) para el valor `thick` del formulario.
pub fn tube_mm_for(thick: &str) -> f64 {
    match thick {
        "thin" => TUBE_MM_THIN,
        "thick" => TUBE_MM_THICK,
        _ => TUBE_MM_STANDARD,
    }
}

/// Multiplicador del lado de celda para el valor `holes` del formulario,
/// con las mismas proporciones de celdas que `cells_for` (372 : 641 : 894).
pub fn hole_scale_for(holes: &str) -> f64 {
    (DEFAULT_CELLS as f64 / cells_for(holes) as f64).sqrt()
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
        assert_eq!(tube_mm_for("standard"), TUBE_MM_STANDARD);
        assert_eq!(hole_scale_for("standard"), 1.0);
        assert!(hole_scale_for("less") > 1.0 && hole_scale_for("more") < 1.0);
    }
}
