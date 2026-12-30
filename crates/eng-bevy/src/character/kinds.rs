//! What a material says about itself. Written by `tools/characters` into the glTF material's extras.

use bevy::{math::Vec4, render::render_resource::ShaderType};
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

/// Only some of the men who share a model wear this part: those between two shares of all men, 0 to 1.
pub fn read_worn(extras: &str) -> Option<[f32; 2]> {
    #[derive(Deserialize)]
    struct Extras {
        worn: [f32; 2],
    }
    serde_json::from_str::<Extras>(extras).ok().map(|extras| extras.worn)
}

/// How many colours there can be to choose from.
const MOST: usize = 8;

/// What men who share a model may wear, for `dyes.wesl`. Without colours everyone looks as the file has him.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct Dyes {
    about: Vec4,
    colors: [Vec4; MOST],
}

/// What each part of a man who is small in the picture may look like, in the order of `small.wesl`.
pub type AllDyes = [Dyes; 7];

#[derive(Deserialize)]
struct Written {
    /// Which choice this is: parts with the same one go together.
    choice: u8,
    /// Average brightness of the picture.
    mean: f32,
    /// How much lighter or darker than the others a man's may be.
    shade: f32,
    /// Linear colours, and how much of the picture's own hue each covers.
    colors: Vec<Vec4>,
}

impl From<Written> for Dyes {
    fn from(written: Written) -> Self {
        let mut colors = [Vec4::ZERO; MOST];
        let count = written.colors.len().min(MOST);
        colors[..count].copy_from_slice(&written.colors[..count]);
        Self { about: Vec4::new(written.choice.into(), count as f32, written.mean, written.shade), colors }
    }
}

impl Dyes {
    pub fn read(extras: &str) -> Self {
        #[derive(Deserialize)]
        struct Extras {
            dyes: Written,
        }
        serde_json::from_str::<Extras>(extras).map(|e| e.dyes.into()).unwrap_or_default()
    }

    /// Of the hair that is painted on his skin.
    pub fn read_scalp(extras: &str) -> Self {
        #[derive(Deserialize)]
        struct Extras {
            scalp: Written,
        }
        serde_json::from_str::<Extras>(extras).map(|e| e.scalp.into()).unwrap_or_default()
    }

    pub fn read_all(extras: &str) -> AllDyes {
        #[derive(Deserialize)]
        struct Extras {
            dyes: Vec<Option<Written>>,
        }
        let mut all = AllDyes::default();
        if let Ok(Extras { dyes }) = serde_json::from_str(extras) {
            all.iter_mut().zip(dyes).for_each(|(one, written)| *one = written.map(Self::from).unwrap_or_default());
        }
        all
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
        assert_eq!(read_worn(cloth), None);
        assert_eq!(read_worn(r#"{"kind":"cloth","worn":[0.3,0.55]}"#), Some([0.3, 0.55]));
        let small = r#"{"kind":"small","sheen":0.35,"thin":0.15}"#;
        assert_eq!(Kind::read(small), Some(Kind::Small { sheen: 0.35, thin: 0.15 }));
    }

    #[test]
    fn reads_what_men_may_wear() {
        let one = r#"{"choice":2,"mean":0.5,"shade":0.1,"colors":[[1,1,1,0],[0.2,0.1,0.1,1]]}"#;
        let dyes = Dyes::read(&format!(r#"{{"kind":"hair","dyes":{one}}}"#));
        assert_eq!(dyes.about, Vec4::new(2.0, 2.0, 0.5, 0.1));
        assert_eq!(dyes.colors[1], Vec4::new(0.2, 0.1, 0.1, 1.0));
        let all = Dyes::read_all(&format!(r#"{{"kind":"small","dyes":[null,{one}]}}"#));
        assert_eq!((all[0], all[1], all[2]), (Dyes::default(), dyes, Dyes::default()));
        assert_eq!(Dyes::read(r#"{"kind":"hair"}"#), Dyes::default());
        assert_eq!(Dyes::read_scalp(&format!(r#"{{"kind":"skin","scalp":{one}}}"#)), dyes);
    }

    #[test]
    fn leaves_other_models_alone() {
        assert_eq!(Kind::read(r#"{"kind":"rope"}"#), None);
        assert_eq!(Kind::read(r#"{"made_by":"someone"}"#), None);
        assert_eq!(Kind::read("not json"), None);
    }
}
