//! Spray at the bow and off breaking crests: cards placed by the shader. Each shows a
//! cluster of drops or mist from the picture that splashes use too, or a thin sheet that a strong wind tears off a crest.
//!
//! Nothing is remembered between pictures. Each card's path follows from a random number, the simulated time and the
//! moment that threw it up, so any picture can be drawn on its own.

use super::{SeaTerms, shader, splash::CLUSTERS};
use crate::look::Quality;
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
const CARDS_PER_BURST: u32 = 220;
/// Cells along a side of each of the two grids that look for breaking crests, and cards for each cell.
const CELLS: u32 = 12;
const CARDS_PER_CELL: u32 = 18;
const CREST_CARDS: u32 = 2 * CELLS * CELLS * CARDS_PER_CELL;
/// Quads of the curl at each side of a bow, along the hull and across.
const CURL: UVec2 = UVec2::new(120, 12);
/// More than any distance in a world.
pub const AFTER_WATER: f32 = 1e6;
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

/// The wave that a moving bow throws to both sides. It is made of foam and stands on the water, whose own height
/// stays the simulation's.
#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct Bow {
    /// The stem at the waterline, in Bevy's space.
    pub place: Vec3,
    /// Metres per second.
    pub speed: f32,
    /// Half the hull's width at the waterline, at the start of the wave, a third and two thirds along, and at its end.
    pub half_width: Vec4,
    /// As (x, z).
    pub ahead: Vec2,
    /// Metres she has sailed, so that the foam's pattern stays with the water.
    pub sailed: f32,
    /// How far aft the wave reaches along the hull.
    pub length: f32,
}

/// Most lumps that are drawn in pieces at once, and cards for each.
pub const MOST_LUMPS: usize = 32;
const CARDS_PER_LUMP: u32 = 160;

/// A lump that tore off a crest, for the shader: all of its pieces follow from this. In Bevy's space.
#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct Torn {
    /// Where it tore off, and seconds since.
    pub place: Vec4,
    /// And how fast the wind takes it along, 1/s.
    pub speed: Vec4,
    /// To one end of its longest side, and the side of a cube with its water, metres.
    pub reach: Vec4,
    /// And a number that makes it different, below 4096.
    pub wind: Vec4,
    /// Seconds from its birth to its landing, and how fast its pieces leave its middle, m/s.
    pub lands: Vec4,
}

#[derive(ShaderType, Clone, Copy, Default, Debug)]
pub struct AllTorn {
    pub lumps: [Torn; MOST_LUMPS],
    pub count: u32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SprayMaterial {
    #[uniform(0)]
    pub sea: SeaTerms,
    #[storage(1, read_only)]
    pub interiors: Handle<ShaderBuffer>,
    #[texture(17)]
    #[sampler(5)]
    pub lace: Handle<Image>,
    #[texture(18)]
    pub clusters: Handle<Image>,
    /// How many of the cards for breaking crests are drawn, the near ones first.
    #[uniform(19)]
    pub crest_cards: u32,
    /// Lumps whose pieces are drawn with those cards instead.
    #[uniform(20)]
    pub torn: AllTorn,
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
    fn depth_bias(&self) -> f32 {
        // Drawn after the wet film on the hull and after see-through water, which both lie behind it. The film would
        // otherwise paint its dark planks over the foam. Bevy adds this to how near the mesh lies, and this one lies at
        // the world's origin, wherever the camera is.
        AFTER_WATER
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

/// At low quality only crests near the camera throw spray.
pub fn crest_cards(quality: Quality, off: bool) -> u32 {
    match quality {
        _ if off => 0,
        Quality::Low => CREST_CARDS / 2,
        Quality::Medium => CREST_CARDS,
    }
}

/// Cards whose corners say which corner and which card they are.
pub fn spray(
    mesh: &mut Assets<Mesh>,
    materials: &mut Assets<SprayMaterial>,
    sea: SeaTerms,
    interiors: Handle<ShaderBuffer>,
    lace: Handle<Image>,
) -> impl Bundle {
    let cards = BURSTS as u32 * CARDS_PER_BURST + CREST_CARDS;
    let corners = (0..cards).flat_map(|card| {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| Vec3::new(x, y, card as f32))
    });
    let indices = (0..cards).flat_map(|card| [0, 1, 2, 0, 2, 3].map(|i| card * 4 + i));
    // Then the curls: how far along, how far across, and minus the side's number.
    let sides = super::hulls::MAX_HULLS as u32 * 2;
    let curls = (0..sides).flat_map(|side| {
        (0..=CURL.x).flat_map(move |along| {
            (0..=CURL.y).map(move |across| {
                let share = UVec2::new(along, across).as_vec2() / CURL.as_vec2();
                Vec3::new(share.x, share.y * 2.0 - 1.0, -1.0 - side as f32)
            })
        })
    });
    let corners = corners.chain(curls);
    let row = CURL.y + 1;
    let curls = (0..sides).flat_map(move |side| {
        (0..CURL.x).flat_map(move |along| {
            (0..CURL.y).flat_map(move |across| {
                let first = cards * 4 + (side * (CURL.x + 1) + along) * row + across;
                [0, 1, row + 1, 0, row + 1, row].map(|i| first + i)
            })
        })
    });
    // Drawn first, because the cards are in front of them more often than behind.
    let indices = curls.chain(indices).collect();
    let cards = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(indices));
    (
        Mesh3d(mesh.add(cards)),
        MeshMaterial3d(materials.add(SprayMaterial {
            sea,
            interiors,
            lace,
            clusters: CLUSTERS,
            crest_cards: CREST_CARDS,
            torn: default(),
        })),
        super::Overlay::Spray,
        NoFrustumCulling,
        NotShadowCaster,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_counts_the_same_cards() {
        let shader = include_str!("water.wesl");
        for line in [
            format!("const CARDS_PER_BURST: u32 = {CARDS_PER_BURST}u;"),
            format!("const BURST_CARDS: u32 = {BURSTS}u * CARDS_PER_BURST;"),
            format!("const CARDS_PER_CELL: u32 = {CARDS_PER_CELL}u;"),
            format!("const CELLS: u32 = {CELLS}u;"),
            format!("const CARDS_PER_LUMP: u32 = {CARDS_PER_LUMP}u;"),
            format!("lumps: array<Torn, {MOST_LUMPS}>,"),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
        assert!(MOST_LUMPS as u32 * CARDS_PER_LUMP <= CREST_CARDS);
    }
}
