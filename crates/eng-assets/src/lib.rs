//! The model manifest: written by the cooker, read by simulation, rendering and the water mask.

mod check;
mod ground;
mod pieces;

pub use ground::GroundFile;
pub use pieces::{Fastening, GROUND, HeldBy, Piece, PieceList};

use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// `<name>.model.ron`, written by the cooker. Everything is in the model's own space, metres.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetManifest {
    /// Relative to the manifest.
    pub gltf_path: PathBuf,
    /// The same model with ASTC textures instead of BC7. `None` if it has no textures.
    /// Use [`AssetManifest::gltf_for`] to choose.
    #[serde(default)]
    pub gltf_path_astc: Option<PathBuf>,
    /// The single pieces of a model made of pieces, a [`PieceList`], relative to the manifest. Its corners then carry the
    /// numbers of their pieces, see [`PieceList::number_at`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pieces: Option<PathBuf>,
    /// Most detailed first. Empty means "draw the whole file".
    pub lods: Vec<Lod>,
    /// `None` for models that are only drawn. [`AssetManifest::load`] takes it from `pieces` if it isn't written.
    pub colliders: Option<Shape>,
    /// Ground from a picture of heights. [`AssetManifest::load`] adds it to `colliders` and leaves `None` here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<GroundFile>,
    pub center_of_mass: Option<DVec3>,
    pub float: Option<HullFloat>,
    /// Closed volume that water must not be drawn in.
    pub interior_mask: Option<MaskMesh>,
    /// Where water gets through walls that `colliders` shows as shut, such as ports and scuppers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Hole>,
    /// Named points such as `cannon_starboard_01` or `helm`. Forward is -Z.
    pub sockets: Vec<Socket>,
}

/// Draw only these glTF nodes while the model is at least `min_screen_height` pictures high. 1 fills the picture, and up
/// to 20 is for a big model seen from close by. From inside the ball around it, it counts as endlessly high.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lod {
    pub nodes: Vec<String>,
    pub min_screen_height: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaskMesh {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

impl MaskMesh {
    /// Whether `p` is inside: going straight up from it, more triangles lead out than in. The water's shader uses the
    /// same rule.
    pub fn contains(&self, p: Vec3) -> bool {
        self.crossed(p.x, p.z).filter(|(height, _)| *height > p.y).map(|(_, out)| out).sum::<f32>() != 0.0
    }

    /// The heights at which an upright line goes through it, in no order: 1 where it leads out going up, and -1 where it
    /// leads in.
    pub fn crossed(&self, x: f32, z: f32) -> impl Iterator<Item = (f32, f32)> {
        self.triangles.iter().filter_map(move |triangle| {
            let [a, b, c] = triangle.map(|i| self.vertices[i as usize]);
            let crosses = |a: Vec3, b: Vec3| {
                let (low, high) = if a.z < b.z { (a, b) } else { (b, a) };
                (a.z > z) != (b.z > z) && x < low.x + (z - low.z) / (high.z - low.z) * (high.x - low.x)
            };
            if (crosses(a, b) != crosses(b, c)) == crosses(c, a) {
                return None;
            }
            let n = (b - a).cross(c - a);
            (n.y != 0.0).then(|| (a.y - ((x - a.x) * n.x + (z - a.z) * n.z) / n.y, n.y.signum()))
        })
    }
}

/// A box without walls, in the model's own space. It has to reach from the inside to the outside.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub middle: Vec3,
    pub half: Vec3,
}

impl Hole {
    pub fn check(&self) -> Result<(), String> {
        let good = self.middle.is_finite() && self.half.is_finite() && self.half.cmpgt(Vec3::ZERO).all();
        if good { Ok(()) } else { Err("a hole needs finite numbers and a size above 0".into()) }
    }

    pub fn contains(&self, at: Vec3) -> bool {
        (at - self.middle).abs().cmplt(self.half).all()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Socket {
    pub name: String,
    pub pose: Pose,
}

#[derive(Debug, thiserror::Error)]
#[error("{path}: {message}")]
pub struct AssetError {
    pub path: PathBuf,
    pub message: String,
}

impl AssetManifest {
    /// Reads `<name>.model.ron` and checks what it says. Doesn't look at the glTF file: a simulation
    /// doesn't need it. See [`AssetManifest::check_gltf`].
    pub fn load(path: &Path) -> Result<Self, AssetError> {
        let fail = |message: String| AssetError { path: path.to_owned(), message };
        let text = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
        let mut manifest: Self = ron::from_str(&text).map_err(|e| fail(e.to_string()))?;
        manifest.check().map_err(fail)?;
        if let Some(pieces) = &manifest.pieces {
            // Read even if it has colliders of its own, or its faults would show only when something breaks.
            let list = PieceList::load(&path.parent().unwrap_or(Path::new("")).join(pieces))?;
            manifest.colliders.get_or_insert_with(|| list.shape());
        }
        if let Some(ground) = manifest.ground.take() {
            let ground = (ground.pose, Shape::Ground(ground.read(path)?));
            manifest.colliders = Some(match manifest.colliders.take() {
                None => Shape::Compound { parts: vec![ground] },
                Some(Shape::Compound { mut parts }) => {
                    parts.push(ground);
                    Shape::Compound { parts }
                }
                Some(other) => Shape::Compound { parts: vec![(Pose::IDENTITY, other), ground] },
            });
        }
        Ok(manifest)
    }

    /// The glTF file to draw, relative to the manifest. `bc7`: whether the GPU reads BC textures.
    pub fn gltf_for(&self, bc7: bool) -> &Path {
        match &self.gltf_path_astc {
            Some(astc) if !bc7 => astc,
            _ => &self.gltf_path,
        }
    }
}
