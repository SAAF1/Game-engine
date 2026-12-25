//! Spray at the bow and off breaking crests: soft cards, placed by the shader.
//!
//! Nothing is remembered between pictures. Each card's path follows from a random number, the simulated time and the
//! moment that threw it up, so any picture can be drawn on its own.

use super::{SeaTerms, shader};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};

/// The same numbers are in the shader.
pub const BURSTS: usize = 16;
const CARDS_PER_BURST: u32 = 72;
const CREST_CARDS: u32 = 144 * 10;
/// No card flies for longer than this, in seconds.
pub const FLIGHT: f64 = 2.0;

/// A bow that struck the water.
#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct Burst {
    /// The stem at the waterline, in Bevy's space, as it was then.
    pub place: Vec3,
    /// 0 to 1.
    pub strength: f32,
    /// How the ship moved, as (x, z).
    pub velocity: Vec2,
    pub ago: f32,
    /// Makes every burst different.
    pub seed: f32,
    /// Half the hull's width a metre above the water, 0 to 3 m behind the stem.
    pub half_width: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SprayMaterial {
    #[uniform(0)]
    pub sea: SeaTerms,
    #[storage(1, read_only)]
    pub interiors: Handle<ShaderBuffer>,
}

impl Material for SprayMaterial {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        descriptor.vertex.shader_defs.push("SPRAY".into());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("SPRAY".into());
        }
        Ok(())
    }
}

/// Cards whose corners say which corner and which card they are.
pub fn spray(
    mesh: &mut Assets<Mesh>,
    materials: &mut Assets<SprayMaterial>,
    sea: SeaTerms,
    interiors: Handle<ShaderBuffer>,
) -> impl Bundle {
    let cards = BURSTS as u32 * CARDS_PER_BURST + CREST_CARDS;
    let corners = (0..cards).flat_map(|card| {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| Vec3::new(x, y, card as f32))
    });
    let indices = (0..cards).flat_map(|card| [0, 1, 2, 0, 2, 3].map(|i| card * 4 + i)).collect();
    let cards = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(indices));
    (
        Mesh3d(mesh.add(cards)),
        MeshMaterial3d(materials.add(SprayMaterial { sea, interiors })),
        NoFrustumCulling,
        NotShadowCaster,
    )
}
