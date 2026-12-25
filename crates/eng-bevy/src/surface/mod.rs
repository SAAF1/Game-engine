//! Wear, dirt and water on scanned surfaces, see the README beside this file.
//!
//! The cooker marks a material with `extras.surface`. Here it gets a shader that varies every piece,
//! wears its edges, darkens its corners and wets it. Other materials stay as Bevy made them.

use crate::models::SceneStatus;
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    gltf::GltfMaterialExtras,
    light::TransmittedShadowReceiver,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use serde::Deserialize;

/// How wet everything is: 0 is dry, 0.5 damp after spray, 1 streaming with puddles.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Wetness(pub f32);

impl Wetness {
    fn share(self) -> f32 {
        if self.0.is_finite() { self.0.clamp(0.0, 1.0) } else { 0.0 }
    }
}

pub struct SurfacePlugin;

impl Plugin for SurfacePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "surface.wesl");
        app.init_resource::<Wetness>()
            .init_resource::<Made>()
            .add_plugins(MaterialPlugin::<SurfaceMaterial>::default())
            .add_systems(Update, (dress, soak));
    }
}

pub(crate) type SurfaceMaterial = ExtendedMaterial<StandardMaterial, Surface>;

/// The `look` part of a `.surface.json` file, as the cooker copies it into the model.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SurfaceLook {
    variation: f32,
    wear: f32,
    wear_color: [f32; 3],
    grime: f32,
    soak: f32,
    patina: f32,
    patina_color: [f32; 3],
    /// How much of the light passes through, for cloth.
    translucent: f32,
    /// Hides that the picture repeats, for ground. Costs a second look at every picture.
    untile: bool,
    /// Metres that one repeat of the picture runs along the grain, in each texture direction. Zero without grain.
    grain: [f32; 2],
}

#[derive(Deserialize)]
struct Extras {
    surface: Option<SurfaceLook>,
}

fn read(extras: &str) -> Result<Option<SurfaceLook>, serde_json::Error> {
    serde_json::from_str::<Extras>(extras).map(|extras| extras.surface)
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct Surface {
    #[uniform(100)]
    terms: SurfaceTerms,
}

#[derive(ShaderType, Clone, Debug)]
struct SurfaceTerms {
    wear_color: Vec3,
    wear: f32,
    variation: f32,
    grime: f32,
    soak: f32,
    wetness: f32,
    patina_color: Vec3,
    patina: f32,
    untile: u32,
    grain: Vec2,
}

impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("surface.wesl")).with_source("embedded"))
    }
}

/// The surface material made for each material of a model, so that parts keep sharing them.
#[derive(Resource, Default)]
struct Made(HashMap<AssetId<StandardMaterial>, Handle<SurfaceMaterial>>);

type NewPart = (Entity, &'static MeshMaterial3d<StandardMaterial>, &'static GltfMaterialExtras);

fn dress(
    parts: Query<NewPart, Added<GltfMaterialExtras>>,
    plain: Res<Assets<StandardMaterial>>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
    mut made: ResMut<Made>,
    wetness: Res<Wetness>,
    mut status: ResMut<SceneStatus>,
    mut commands: Commands,
) {
    for (entity, material, extras) in &parts {
        let look = match read(&extras.value) {
            Ok(Some(look)) => look,
            Ok(None) => continue,
            Err(error) => {
                *status = SceneStatus::Failed(format!("a model's surface settings can't be read: {error}"));
                continue;
            }
        };
        let Some(base) = plain.get(&material.0) else { continue };
        let handle = made.0.entry(material.0.id()).or_insert_with(|| {
            let terms = SurfaceTerms {
                wear_color: look.wear_color.into(),
                wear: look.wear,
                variation: look.variation,
                grime: look.grime,
                soak: look.soak,
                wetness: wetness.share(),
                patina_color: look.patina_color.into(),
                patina: look.patina,
                untile: look.untile.into(),
                grain: look.grain.into(),
            };
            let base = StandardMaterial { diffuse_transmission: look.translucent, ..base.clone() };
            surfaces.add(ExtendedMaterial { base, extension: Surface { terms } })
        });
        if look.translucent > 0.0 {
            // Without this, Bevy lets sunlight shine through from behind even where something stands in its way.
            commands.entity(entity).insert(TransmittedShadowReceiver);
        }
        commands.entity(entity).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(handle.clone()));
    }
}

fn soak(wetness: Res<Wetness>, mut surfaces: ResMut<Assets<SurfaceMaterial>>) {
    if wetness.is_changed() {
        for (_, material) in surfaces.iter_mut() {
            material.extension.terms.wetness = wetness.share();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wetness_stays_within_its_range() {
        assert_eq!([-1.0, 0.4, 7.0, f32::NAN].map(|w| Wetness(w).share()), [0.0, 0.4, 1.0, 0.0]);
    }

    #[test]
    fn reads_what_the_cooker_writes() {
        let look = r#""variation":0.3,"wear":0.5,"wearColor":[0.4,0.3,0.2],"grime":0.6,"soak":0.7,"patina":0.1,"patinaColor":[0,0,0],"translucent":0,"grain":[0,1.5],"untile":false"#;
        let read_look = read(&format!(r#"{{"surface":{{{look}}},"other":1}}"#)).unwrap().unwrap();
        assert_eq!((read_look.wear, read_look.wear_color[0]), (0.5, 0.4));
        assert!(read(&format!(r#"{{"surface":{{{}}}}}"#, look.replace("0.5", "\"a lot\""))).is_err());
        assert!(read(r#"{"other":1}"#).unwrap().is_none());
        assert!(read(&format!(r#"{{"surface":{{{look},"shine":1}}}}"#)).is_err());
    }
}
