//! What a material says about itself. Written by `tools/characters` into the glTF material's extras.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Kind {
    Skin {
        /// Width of the whole sheet, measured on the skin.
        sheet_mm: f32,
    },
    Eye {
        /// Middle and radius of the iris, in texture coordinates.
        iris: [f32; 3],
    },
    /// Hair as cards.
    Hair,
    /// Hair as single strands. The mesh holds their middle lines, with `TEXCOORD_0` how far along and the
    /// radius in millimetres. Hairs with face shapes come as ready ribbons, see `mesh::make_ribbons`.
    Strands,
    Cloth {
        /// Fuzz that catches light at the edges, 0 to 1.
        sheen: f32,
        sheet_cm: f32,
        threads_per_cm: f32,
        /// Share of light that comes through from behind.
        #[serde(default)]
        thin: f32,
    },
    Tears,
    Mouth,
    /// All of a man who is small in the picture. What he is made of where, `small.wesl` reads from the corners.
    Small {
        /// Fuzz at the edges of all his cloth.
        #[serde(default)]
        sheen: f32,
        /// Share of light that comes through his thin cloth.
        #[serde(default)]
        thin: f32,
    },
}

impl Kind {
    pub fn read(extras: &str) -> Option<Self> {
        serde_json::from_str(extras).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_workshop_writes() {
        let cloth = r#"{"kind":"cloth","sheen":0.4,"sheet_cm":131.2,"threads_per_cm":14}"#;
        assert_eq!(
            Kind::read(cloth),
            Some(Kind::Cloth { sheen: 0.4, sheet_cm: 131.2, threads_per_cm: 14.0, thin: 0.0 })
        );
        assert_eq!(Kind::read(r#"{"kind":"hair"}"#), Some(Kind::Hair));
        assert_eq!(Kind::read(r#"{"kind":"strands"}"#), Some(Kind::Strands));
        let small = r#"{"kind":"small","sheen":0.35,"thin":0.15}"#;
        assert_eq!(Kind::read(small), Some(Kind::Small { sheen: 0.35, thin: 0.15 }));
    }

    #[test]
    fn leaves_other_models_alone() {
        assert_eq!(Kind::read(r#"{"kind":"rope"}"#), None);
        assert_eq!(Kind::read(r#"{"made_by":"someone"}"#), None);
        assert_eq!(Kind::read("not json"), None);
    }
}
