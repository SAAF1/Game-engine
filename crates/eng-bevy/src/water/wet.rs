//! Ground that waves run up. A thin film is drawn over everything that makes up a shore, whatever its own material.
//!
//! It knows how far each of the last waves came, by the same formula that `water.wesl` draws them with
//! (`swash.wesl`). So the stones are dark as far as the water has been, and shine where it has just left.

use super::{
    Prepared, Water, WaterMaterial,
    film::{Near, near_water},
    shore::ShoreTerm,
};
use crate::{
    cinema::Air,
    look::{Look, Quality},
    scene::{SceneSet, Thing},
};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    light::NotShadowCaster,
    prelude::*,
    render::{
        render_resource::{AsBindGroup, ShaderType},
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};

/// How many waves back it looks. The shader's random numbers repeat after 8.
const WAVES: u32 = 6;

pub struct WetPlugin;

impl Plugin for WetPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "wet.wesl");
        app.add_plugins(MaterialPlugin::<WetMaterial>::default()).add_systems(
            Update,
            (dress, follow).chain().after(super::update).in_set(SceneSet::Draw).run_if(resource_exists::<Shore>),
        );
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct WetMaterial {
    #[uniform(0)]
    terms: WetTerms,
    /// The same as the water's, with the sea floor in it.
    #[storage(1, read_only)]
    interiors: Handle<ShaderBuffer>,
}

#[derive(ShaderType, Clone, Default, Debug)]
struct WetTerms {
    shore: ShoreTerm,
    noise_origin: Vec2,
    /// Bevy's height of the sea's middle level.
    level: f32,
    /// How many of the last waves count. With 0 the ground is evenly damp.
    waves: u32,
    /// Haze is drawn before this, so it works out its own.
    air: Air,
}

impl Material for WetMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("wet.wesl")).with_source("embedded"))
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn depth_bias(&self) -> f32 {
        // It lies exactly on the ground.
        1.0
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Only there with a shore.
#[derive(Resource)]
pub struct Shore(Handle<WetMaterial>);

impl Shore {
    pub fn new(materials: &mut Assets<WetMaterial>, interiors: Handle<ShaderBuffer>) -> Self {
        Self(materials.add(WetMaterial { terms: WetTerms::default(), interiors }))
    }
}

/// The film over one mesh.
#[derive(Component)]
struct Film;

type NewGround = (Added<Mesh3d>, Without<Film>);

fn dress(
    mut commands: Commands,
    (prepared, shore): (Res<Prepared>, Res<Shore>),
    new: Query<(Entity, &Mesh3d), NewGround>,
    above: Query<(Option<&Thing>, Option<&ChildOf>, Option<&Transform>)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let waves = prepared.swell.significant;
    let most = prepared.floor.as_ref().map_or(0.0, |(floor, _)| floor.most_run_up(&prepared.swell));
    for (mesh, shape) in &new {
        let mut entity = mesh;
        let mut place = Transform::IDENTITY;
        let found = loop {
            match above.get(entity) {
                Ok((Some(Thing::Object(name)), ..)) => break prepared.ground.iter().find(|(ground, _)| ground == name),
                Ok((None, Some(parent), at)) => {
                    place = at.copied().unwrap_or_default() * place;
                    entity = parent.parent();
                }
                _ => break None,
            }
        };
        let Some((_, pose)) = found else { continue };
        // The sea's middle level is the world's height 0.
        let pose = Transform::from_translation(pose.position.as_vec3()).with_rotation(pose.rotation.as_quat());
        let shape = match near_water(&meshes, shape, &(pose * place), -waves..1.67 * most + 0.5, None) {
            Near::Nothing => continue,
            Near::Part(part) => Mesh3d(meshes.add(*part)),
            Near::Unknown => shape.clone(),
        };
        commands.spawn((Film, shape, MeshMaterial3d(shore.0.clone()), NotShadowCaster, ChildOf(mesh)));
    }
}

/// Keeps up with the water.
fn follow(
    shore: Res<Shore>,
    (look, air): (Option<Res<Look>>, Res<Air>),
    water: Query<(&Water, &MeshMaterial3d<WaterMaterial>)>,
    waters: Res<Assets<WaterMaterial>>,
    mut materials: ResMut<Assets<WetMaterial>>,
) {
    let sea = water.iter().find(|(water, _)| water.0 == 0).and_then(|(_, material)| waters.get(&material.0));
    let (Some(water), Some(mut material)) = (sea, materials.get_mut(&shore.0)) else { return };
    let low = look.is_some_and(|look| look.quality == Quality::Low);
    material.terms = WetTerms {
        shore: water.sea.shore,
        noise_origin: water.sea.noise_origin,
        level: water.sea.level,
        waves: if low { 0 } else { WAVES },
        air: *air,
    };
}
