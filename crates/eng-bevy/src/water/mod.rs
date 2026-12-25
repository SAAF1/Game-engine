//! The ocean's picture. Owned by the Ocean lane (task O2).
//! For now a flat sheet with a small shader of our own, so the shader checks have something to test.

use crate::scene::{Origin, SceneData, SceneSet, to_render};
use bevy::{
    asset::{embedded_asset, embedded_path},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use eng_core::DVec3;

pub struct WaterPlugin;

type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterSurface>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct WaterSurface {
    /// Linear RGB of the water seen from straight above. The fourth value is unused.
    #[uniform(100)]
    deep: Vec4,
}

impl MaterialExtension for WaterSurface {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(embedded_path!("water.wesl")).with_source("embedded"))
    }
}

#[derive(Component)]
struct Water;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_systems(Startup, spawn.run_if(resource_exists::<SceneData>))
            .add_systems(Update, follow_origin.in_set(SceneSet::Draw));
    }
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<WaterMaterial>>) {
    commands.spawn((
        Water,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(4000.0, 4000.0))),
        MeshMaterial3d(materials.add(WaterMaterial {
            base: StandardMaterial { base_color: Color::BLACK, perceptual_roughness: 0.15, ..default() },
            extension: WaterSurface { deep: Vec4::new(0.01, 0.05, 0.07, 0.0) },
        })),
    ));
}

fn follow_origin(origin: Res<Origin>, mut water: Query<&mut Transform, With<Water>>) {
    for mut transform in &mut water {
        transform.translation = to_render(DVec3::new(origin.0.x, 0.0, origin.0.z), &origin);
    }
}
