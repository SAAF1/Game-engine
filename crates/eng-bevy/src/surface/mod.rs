//! Wear, dirt and water on scanned surfaces, see the README beside this file.
//!
//! The cooker marks a material with `extras.surface`. Here it gets a shader that varies every piece,
//! wears its edges, darkens its corners and wets it. Other materials stay as Bevy made them.

mod wet;

pub use wet::MakeWet;
pub(crate) use wet::WetPlaces;

use crate::{cinema::Rain, models::SceneStatus};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    gltf::GltfMaterialExtras,
    light::TransmittedShadowReceiver,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    platform::collections::HashMap,
    prelude::*,
    render::{
        render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
        storage::ShaderBuffer,
    },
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

/// Rain makes everything at least this wet, a drizzle too if it only lasts.
pub(crate) fn how_wet(wetness: Wetness, rain: Option<Rain>) -> f32 {
    let dry = 1.0 - rain.unwrap_or_default().share();
    wetness.share().max(1.0 - dry * dry * dry.sqrt())
}

/// While true, every surface has the same middling wear everywhere. Only to measure what working out the noise costs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConstantNoise(pub bool);

pub struct SurfacePlugin;

impl Plugin for SurfacePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "surface.wesl");
        embedded_asset!(app, "thin.wesl");
        embedded_asset!(app, "vertex.wesl");
        embedded_asset!(app, "depth.wesl");
        crate::drops::add(app);
        app.init_resource::<Wetness>()
            .init_resource::<WetPlaces>()
            .add_message::<MakeWet>()
            .init_resource::<ConstantNoise>()
            .init_resource::<Made>()
            .add_plugins(MaterialPlugin::<SurfaceMaterial>::default())
            .add_systems(Startup, load_thin)
            .add_systems(PostUpdate, wet::remember.after(TransformSystems::Propagate))
            .add_systems(Update, (dress, soak, change_noise.run_if(resource_changed::<ConstantNoise>)));
    }
}

/// Keeps the file that both vertex shaders import from alive.
#[derive(Resource)]
struct Thin(#[allow(dead_code)] Handle<Shader>);

fn load_thin(assets: Res<AssetServer>, mut commands: Commands) {
    commands.insert_resource(Thin(
        assets.load(AssetPath::from_path_buf(embedded_path!("thin.wesl")).with_source("embedded")),
    ));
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
#[bind_group_data(SurfaceKey)]
pub(crate) struct Surface {
    /// See [`ConstantNoise`].
    constant_noise: bool,
    #[uniform(100)]
    terms: SurfaceTerms,
    /// Rain and wet places, see [`WetPlaces`]. All surfaces share it, so that none of them changes when it does.
    #[storage(101, read_only)]
    places: Handle<ShaderBuffer>,
}

/// Chooses the shader.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SurfaceKey {
    constant_noise: bool,
}

impl From<&Surface> for SurfaceKey {
    fn from(surface: &Surface) -> Self {
        Self { constant_noise: surface.constant_noise }
    }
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
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("vertex.wesl")).with_source("embedded"))
    }
    fn prepass_vertex_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("depth.wesl")).with_source("embedded"))
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!("surface.wesl")).with_source("embedded"))
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.constant_noise
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("CONSTANT_NOISE".into());
        }
        Ok(())
    }
}

/// The surface material made for each material of a model, so that parts keep sharing them.
#[derive(Resource, Default)]
pub(crate) struct Made(HashMap<AssetId<StandardMaterial>, Handle<SurfaceMaterial>>);

impl Made {
    /// Whether anything in the scene has such a surface.
    pub(crate) fn any(&self) -> bool {
        !self.0.is_empty()
    }
}

type NewPart = (Entity, &'static MeshMaterial3d<StandardMaterial>, &'static GltfMaterialExtras);

fn dress(
    parts: Query<NewPart, Added<GltfMaterialExtras>>,
    plain: Res<Assets<StandardMaterial>>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
    mut made: ResMut<Made>,
    (wetness, rain, places): (Res<Wetness>, Option<Res<Rain>>, Res<WetPlaces>),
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
                wetness: how_wet(*wetness, rain.as_deref().copied()),
                patina_color: look.patina_color.into(),
                patina: look.patina,
                untile: look.untile.into(),
                grain: look.grain.into(),
            };
            let base = StandardMaterial { diffuse_transmission: look.translucent, ..base.clone() };
            surfaces.add(ExtendedMaterial {
                base,
                extension: Surface { constant_noise: false, terms, places: places.buffer.clone() },
            })
        });
        if look.translucent > 0.0 {
            // Without this, Bevy lets sunlight shine through from behind even where something stands in its way.
            commands.entity(entity).insert(TransmittedShadowReceiver);
        }
        commands.entity(entity).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(handle.clone()));
    }
}

/// Gives every surface a new material, because one that is already drawn keeps its shader.
fn change_noise(
    noise: Res<ConstantNoise>,
    mut parts: Query<&mut MeshMaterial3d<SurfaceMaterial>>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
) {
    let mut others = HashMap::new();
    for mut part in &mut parts {
        let other = others.entry(part.id()).or_insert_with(|| {
            let mut other = surfaces.get(&part.0).filter(|now| now.extension.constant_noise != noise.0)?.clone();
            other.extension.constant_noise = noise.0;
            Some(surfaces.add(other))
        });
        if let Some(other) = other {
            part.0 = other.clone();
        }
    }
}

fn soak(
    wetness: Res<Wetness>,
    rain: Option<Res<Rain>>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
    mut last: Local<Option<f32>>,
) {
    let wet = how_wet(*wetness, rain.as_deref().copied());
    if *last != Some(wet) {
        *last = Some(wet);
        for (_, material) in surfaces.iter_mut() {
            material.extension.terms.wetness = wet;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wetness_stays_within_its_range() {
        assert_eq!([-1.0, 0.4, 7.0, f32::NAN].map(|w| how_wet(Wetness(w), None)), [0.0, 0.4, 1.0, 0.0]);
    }

    #[test]
    fn rain_makes_wet_but_never_dries() {
        let wet = |wetness: f32, rain: f32| how_wet(Wetness(wetness), Some(Rain(rain)));
        assert_eq!([wet(0.0, 0.0), wet(0.0, 1.0), wet(0.9, 0.1)], [0.0, 1.0, 0.9]);
        assert!(wet(0.0, 0.2) > 0.4 && wet(0.0, 0.2) < wet(0.0, 0.5));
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
