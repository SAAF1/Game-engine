//! What a wave that burst against a ship throws over her rail, as one sheet: up her side, over the cap and down to where
//! [`super::held`] lets it land, as much of it and for as long. The drops that tear from it are those of `splash.rs`.

use super::{
    EveryShader, SeaTerms, WaterMaterial,
    aboard_surface::Refreshed,
    blows::Blows,
    film::Soak,
    held::thrown,
    splash::{NoSplashes, wind_over},
};
use crate::{
    look::{Look, Quality},
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, SceneSet, to_render},
};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use eng_core::DVec3;

/// How many are drawn at once, the nearest ones. The same number is in the shader.
const MOST: usize = 4;
/// Metres from the eye beyond which only its drops are drawn.
const SEEN: f32 = 120.0;
/// Squares along the rail, and along the water's way.
const SQUARES: UVec2 = UVec2::new(56, 36);
/// After the water on deck, before the drops.
const AFTER_DECKS: f32 = 1.1e4;

#[derive(ShaderType, Clone, Copy, Default, Debug)]
struct Spill {
    place: Vec3,
    ago: f32,
    outward: Vec3,
    lasts: f32,
    inward: f32,
    upward: f32,
    falls: f32,
    flight: f32,
    climbed: f32,
    half: f32,
    much: f32,
    seed: f32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct OverRail {
    // The same numbers as in `WaterMaterial`, because the shader shares its functions.
    #[uniform(0)]
    sea: SeaTerms,
    #[texture(4)]
    #[sampler(5)]
    ripples_0: Handle<Image>,
    #[texture(6)]
    ripples_1: Handle<Image>,
    #[texture(7)]
    ripples_2: Handle<Image>,
    #[texture(8)]
    ripples_3: Handle<Image>,
    #[texture(12)]
    streaks: Handle<Image>,
    #[texture(17)]
    lace: Handle<Image>,
    #[uniform(20)]
    spills: [Spill; MOST],
}

fn shader() -> ShaderRef {
    ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("over_rail.wesl")).with_source("embedded"))
}

impl Material for OverRail {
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
        AFTER_DECKS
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
        // Seen from the deck and from the sea.
        descriptor.primitive.cull_mode = None;
        // Rain hides what is far. Without a depth of its own, water before the sky would be as far as the sky.
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        Ok(())
    }
}

pub fn build(app: &mut App) {
    embedded_asset!(app, "over_rail.wesl");
    app.add_plugins(MaterialPlugin::<OverRail>::default()).add_systems(
        Update,
        spill.after(Soak).after(Refreshed).in_set(SceneSet::Draw).run_if(resource_exists::<SceneData>),
    );
}

/// Where in the sheet each corner is, from 0 to 1 along the rail and from the first water to the last, and which sheet.
fn mesh() -> Mesh {
    let corners = (0..MOST as u32).flat_map(|spill| {
        (0..=SQUARES.y).flat_map(move |y| {
            (0..=SQUARES.x).map(move |x| [x as f32 / SQUARES.x as f32, y as f32 / SQUARES.y as f32, spill as f32])
        })
    });
    let row = SQUARES.x + 1;
    let indices = (0..MOST as u32).flat_map(|spill| {
        (0..SQUARES.element_product()).flat_map(move |i| {
            let first = spill * row * (SQUARES.y + 1) + i / SQUARES.x * row + i % SQUARES.x;
            [0, row, 1, 1, row, row + 1].map(|i| first + i)
        })
    });
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.collect::<Vec<[f32; 3]>>())
        .with_inserted_indices(Indices::U32(indices.collect()))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn spill(
    mut commands: Commands,
    data: Res<SceneData>,
    (blows, frame, origin): (Res<Blows>, Res<CurrentFrame>, Res<Origin>),
    (look, off, every): (Option<Res<Look>>, Res<NoSplashes>, Option<Res<EveryShader>>),
    (mut meshes, mut materials, seas): (ResMut<Assets<Mesh>>, ResMut<Assets<OverRail>>, Res<Assets<WaterMaterial>>),
    water: Query<(&super::Water, &MeshMaterial3d<WaterMaterial>)>,
    camera: Query<&Transform, With<SceneCamera>>,
    mut drawn: Local<Option<(Entity, Handle<OverRail>)>>,
    mut shown: Query<&mut Visibility>,
) {
    let Ok(eye) = camera.single() else { return };
    let now = frame.0.time;
    let wind = wind_over(&data).as_dvec2();
    let mut near = Vec::new();
    if !off.0 && look.is_none_or(|look| look.quality != Quality::Low) {
        for (name, blows) in &blows.0 {
            let Some(ship) = frame.0.objects.iter().find(|o| o.name == *name) else { continue };
            let ship = &ship.value;
            for blow in blows {
                let (Some(comes), Some(pour)) = (blow.comes(wind), thrown(blow, wind)) else { continue };
                let ago = now - blow.time - comes.after;
                if !(-comes.after..comes.lasts + 1.35 * comes.flight).contains(&ago) || pour.deep <= 0.0 {
                    continue;
                }
                let edge = blow.edge();
                let place = DVec3::new(edge.x, blow.stood + blow.rail.max(0.0), edge.y);
                let place = to_render(ship.point_to_world(place), &origin);
                let far = place.distance(eye.translation);
                if far > SEEN {
                    continue;
                }
                let volume = pour.deep * std::f64::consts::PI / 2.0 * pour.half.x * pour.half.y;
                let outward = ship.rotation * DVec3::new(blow.faces.x, 0.0, blow.faces.y);
                let lands = (pour.middle - edge).length();
                let spill = Spill {
                    place,
                    ago: ago as f32,
                    outward: outward.with_y(0.0).normalize_or(DVec3::X).as_vec3(),
                    lasts: comes.lasts as f32,
                    inward: (lands / comes.flight) as f32,
                    upward: comes.upward as f32,
                    falls: comes.falls as f32,
                    flight: comes.flight as f32,
                    climbed: comes.after as f32,
                    half: comes.half as f32,
                    much: (volume / (2.0 * comes.half)) as f32,
                    seed: blow.seed.rem_euclid(101.0) as f32,
                };
                near.push((far, spill));
            }
        }
    }
    if every.is_some() {
        // Halfway over a rail, 8 m ahead.
        let place = eye.translation + 8.0 * eye.forward();
        let outward = eye.forward().with_y(0.0).normalize_or(Vec3::X);
        near.push((
            8.0,
            Spill {
                place,
                outward,
                ago: 0.4,
                lasts: 0.8,
                inward: 3.0,
                upward: 2.0,
                falls: 1.5,
                flight: 0.8,
                climbed: 0.2,
                half: 2.0,
                much: 1.0,
                seed: 1.0,
            },
        ));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut spills = [Spill::default(); MOST];
    spills.iter_mut().zip(&near).for_each(|(slot, (_, spill))| *slot = *spill);
    if let Some((entity, _)) = &*drawn
        && let Ok(mut visibility) = shown.get_mut(*entity)
    {
        visibility.set_if_neq(if near.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    }
    if near.is_empty() {
        return;
    }
    let sea = water.iter().find(|(water, _)| water.0 == 0).and_then(|(_, material)| seas.get(&material.0));
    let Some(sea) = sea else { return };
    if let Some((_, material)) = &*drawn {
        if let Some(mut material) = materials.get_mut(material) {
            material.sea = sea.sea.clone();
            material.spills = spills;
        }
        return;
    }
    let material = materials.add(OverRail {
        sea: sea.sea.clone(),
        ripples_0: sea.ripples_0.clone(),
        ripples_1: sea.ripples_1.clone(),
        ripples_2: sea.ripples_2.clone(),
        ripples_3: sea.ripples_3.clone(),
        streaks: sea.streaks.clone(),
        lace: sea.lace.clone(),
        spills,
    });
    // The shader places the corners, so Bevy can't know where they are.
    let entity = commands.spawn((
        Mesh3d(meshes.add(mesh())),
        MeshMaterial3d(material.clone()),
        NoFrustumCulling,
        NotShadowCaster,
    ));
    *drawn = Some((entity.id(), material));
}
