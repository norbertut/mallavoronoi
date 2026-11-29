//! Idioma de los mensajes al usuario (espanol / ingles). Lo usan el
//! servidor local y la version web (WebAssembly).

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Option<Lang> {
        match s.trim() {
            "es" => Some(Lang::Es),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    pub fn pick<'a>(self, es: &'a str, en: &'a str) -> &'a str {
        if self == Lang::En { en } else { es }
    }

    /// Traduce los detalles de error mas habituales del motor (que estan en
    /// espanol). Los poco frecuentes se quedan como estan.
    pub fn detail(self, msg: &str) -> String {
        if self == Lang::Es {
            return msg.to_string();
        }
        const KNOWN: &[(&str, &str)] = &[
            (
                "El archivo no contiene una malla triangular valida.",
                "The file does not contain a valid triangle mesh.",
            ),
            (
                "STL no reconocido (ni binario ni ascii).",
                "Unrecognised STL (neither binary nor ASCII).",
            ),
            ("3MF: no es un ZIP valido", "3MF: not a valid ZIP file"),
            (
                "3MF: no contiene ninguna malla colocada en la cama",
                "3MF: no mesh placed on the build plate",
            ),
            ("3MF: ZIP truncado", "3MF: truncated ZIP file"),
            (
                "No se generaron curvas Voronoi (malla demasiado pequena o degenerada).",
                "No Voronoi curves were generated (mesh too small or degenerate).",
            ),
            (
                "La malla resultante esta vacia.",
                "The resulting mesh is empty.",
            ),
            (
                "Ninguna pieza es lo bastante grande para el numero de agujeros elegido",
                "No part is large enough for the chosen number of holes",
            ),
        ];
        KNOWN
            .iter()
            .find(|(es, _)| msg.contains(es))
            .map_or_else(|| msg.to_string(), |(es, en)| msg.replace(es, en))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idioma_de_los_mensajes() {
        assert_eq!(Lang::parse("en"), Some(Lang::En));
        assert_eq!(Lang::parse("fr"), None);
        assert_eq!(Lang::En.pick("hola", "hello"), "hello");
        assert_eq!(Lang::Es.pick("hola", "hello"), "hola");
        assert_eq!(
            Lang::En.detail("3MF: no es un ZIP valido"),
            "3MF: not a valid ZIP file"
        );
        assert_eq!(Lang::En.detail("otro error raro"), "otro error raro");
    }
}
