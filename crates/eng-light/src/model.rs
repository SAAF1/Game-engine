//! The surfaces of a cooked model, as far as light cares.

use crate::bvh::Triangle;
use glam::{Mat4, Vec3};
use std::path::Path;

/// What each surface of the library throws back on average, measured from the cooked pictures.
const LIBRARY: [(&str, [f32; 3]); 8] = [
    ("canvas", [0.699, 0.631, 0.519]),
    ("copper", [0.064, 0.025, 0.013]),
    ("deck", [0.169, 0.145, 0.105]),
    ("iron", [0.033, 0.034, 0.026]),
    ("painted", [0.453, 0.432, 0.416]),
    ("rope", [0.256, 0.160, 0.071]),
    ("spar", [0.275, 0.174, 0.109]),
    ("tarred", [0.015, 0.013, 0.013]),
];

pub struct Model {
    pub triangles: Vec<Triangle>,
    /// By material.
    pub albedos: Vec<Vec3>,
    /// Kept apart, because they move.
    pub sails: Vec<Triangle>,
}

impl Model {
    /// The coarsest detail level: its planks touch, so no light leaks between them. Ropes are too thin to matter.
    pub fn load(file: &Path) -> Result<Self, String> {
        let gltf = gltf::Gltf::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let blob = gltf.blob.as_deref().ok_or("expected a .glb file")?;
        let albedos = gltf
            .materials()
            .map(|material| {
                let factor = material.pbr_metallic_roughness().base_color_factor();
                let name = material.name().unwrap_or("").trim_start_matches("surface:").to_owned();
                let known = LIBRARY.iter().find(|(surface, _)| name.split('/').next() == Some(surface));
                Vec3::from(known.map_or([1.0; 3], |known| known.1)) * Vec3::from_slice(&factor[..3])
            })
            .collect();
        let (mut triangles, mut sails) = (Vec::new(), Vec::new());
        for node in gltf.nodes() {
            let name = node.name().unwrap_or("");
            let wanted = name.ends_with("_LOD2") || name.ends_with("_plain");
            let Some(mesh) = node.mesh().filter(|_| wanted && !name.starts_with("rope")) else { continue };
            let place = Mat4::from_cols_array_2d(&node.transform().matrix());
            let list = if name.starts_with("canvas") { &mut sails } else { &mut triangles };
            for part in mesh.primitives() {
                let reader = part.reader(|_| Some(blob));
                let corners: Vec<Vec3> = reader
                    .read_positions()
                    .ok_or("a mesh without positions")?
                    .map(|p| place.transform_point3(p.into()))
                    .collect();
                let index: Vec<u32> = reader.read_indices().ok_or("a mesh without indices")?.into_u32().collect();
                let material = part.material().index().unwrap_or(0) as u16;
                list.extend(
                    index
                        .chunks_exact(3)
                        .map(|t| Triangle { corners: [t[0], t[1], t[2]].map(|i| corners[i as usize]), material }),
                );
            }
        }
        if triangles.is_empty() {
            return Err(format!("{}: nothing to light", file.display()));
        }
        Ok(Self { triangles, albedos, sails })
    }
}
