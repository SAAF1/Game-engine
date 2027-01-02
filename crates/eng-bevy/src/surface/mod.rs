//! Wear, dirt and water on scanned surfaces, see the README beside this file.
//!
//! The cooker marks a material with `extras.surface`. Here it gets a shader that varies every piece,
//! wears its edges, darkens its corners and wets it. Other materials stay as Bevy made them.

pub(crate) mod noise;
mod sails;
mod soaked;
mod wet;

pub(crate) use soaked::{News, Shown, Soaked, dry};
pub(crate) use wet::{HowWet, WetPlaces};
pub use wet::{MakeWet, PlacesSeen};

use crate::{
    cinema::{Rain, Roofs, follow_roofs},
    indoors::seen::worked_out,
    models::{Arrivals, SceneStatus},
    smoke::{FLASHES, add_flashes},
};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    gltf::GltfMaterialExtras,
    light::TransmittedShadowReceiver,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline, MeshPipelineKey},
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
fn how_wet(wetness: Wetness, rain: Option<Rain>) -> f32 {
    let dry = 1.0 - rain.unwrap_or_default().share();
    wetness.share().max(1.0 - dry * dry * dry.sqrt())
}

/// Where the lumps come from that wear, dirt and water follow. Anything but the default is only for measuring.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceNoise {
    /// Read from small blocks that are filled once, see [`noise`]. One read gives lumps of four sizes.
    #[default]
    Stored,
    /// A read for each size.
    OneBySize,
    /// The same lumps, worked out in every pixel.
    WorkedOut,
    /// None: every surface has the same middling wear everywhere.
    Constant,
}

/// What surfaces do about the light of rooms, see `indoors/volume.wesl`. Anything but the default is only for measuring.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum RoomWork {
    #[default]
    All,
    /// All of it for each dot, instead of looking up what `indoors/seen.rs` found.
    EachDot,
    /// Looking it up where it was found for one dot of nine, instead of one of four.
    Ninth,
}

pub struct SurfacePlugin;

impl Plugin for SurfacePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "surface.wesl");
        embedded_asset!(app, "thin.wesl");
        embedded_asset!(app, "vertex.wesl");
        embedded_asset!(app, "depth.wesl");
        crate::drops::add(app);
        add_flashes(app);
        soaked::build(app);
        app.init_resource::<Wetness>()
            .init_resource::<WetPlaces>()
            .init_resource::<HowWet>()
            .init_resource::<PlacesSeen>()
            .add_message::<MakeWet>()
            .init_resource::<SurfaceNoise>()
            .init_resource::<RoomWork>()
            .init_resource::<Made>()
            .add_plugins(MaterialPlugin::<SurfaceMaterial>::default())
            .add_systems(Startup, load_thin)
            .add_systems(
                PostUpdate,
                (wet::soak, wet::remember).chain().after(TransformSystems::Propagate).after(follow_roofs),
            )
            .add_systems(PostUpdate, (show_roofs.after(follow_roofs), show_soaked))
            .add_systems(
                Update,
                (dress, change_work.run_if(resource_changed::<SurfaceNoise>.or_else(resource_changed::<RoomWork>))),
            );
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
    coats: Option<Coats>,
}

/// What lies on a surface, out of a `.coat.json` file, as the cooker copies it into the model.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
struct Coats {
    /// The lowest place of the thing, in metres on the model.
    foot: f32,
    list: Vec<Coat>,
}

/// See `assets/coats/README.md`.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Coat {
    color: [f32; 3],
    roughness: f32,
    metal: f32,
    hides: f32,
    levels: f32,
    patchy: f32,
    size: f32,
    soft: f32,
    r#where: Where,
    amount: f32,
    /// The place in the list of the coat it lies on, or -1.
    on: i32,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Where {
    all: f32,
    edges: f32,
    joints: f32,
    foot: f32,
    high: f32,
    runs: f32,
    up: f32,
    down: f32,
}

/// At most so many lie on one thing.
const MOST_COATS: usize = 4;

fn read(extras: &str) -> Result<Option<(SurfaceLook, Coats)>, serde_json::Error> {
    let Extras { surface, coats } = serde_json::from_str(extras)?;
    let coats = coats.unwrap_or_default();
    if coats.list.len() > MOST_COATS {
        return Err(serde::de::Error::custom(format!("{} coats, and at most {MOST_COATS} fit", coats.list.len())));
    }
    Ok(surface.map(|look| (look, coats)))
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(SurfaceKey)]
pub(crate) struct Surface {
    noise: SurfaceNoise,
    rooms: RoomWork,
    #[uniform(100)]
    terms: SurfaceTerms,
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    block: Handle<Image>,
    #[texture(104, dimension = "3d")]
    rough: Handle<Image>,
    /// Rain and how wet it is, see [`WetPlaces`]. All surfaces share it, so that none of them changes when it does.
    #[storage(103, read_only)]
    places: Handle<ShaderBuffer>,
    /// How high the roofs are that keep light from above off, see [`Roofs`]. One layer for each.
    #[texture(105, dimension = "2d_array", sample_type = "float", filterable = false)]
    roofs: Option<Handle<Image>>,
    /// How wet an object is in every spot, see [`Soaked`].
    #[texture(106, dimension = "3d")]
    soaked: Option<Handle<Image>>,
    /// See [`FLASHES`].
    #[storage(120, read_only)]
    flashes: Handle<ShaderBuffer>,
}

/// Chooses the shader.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SurfaceKey {
    noise: SurfaceNoise,
    rooms: RoomWork,
}

impl From<&Surface> for SurfaceKey {
    fn from(surface: &Surface) -> Self {
        Self { noise: surface.noise, rooms: surface.rooms }
    }
}

#[derive(ShaderType, Clone, Debug)]
struct SurfaceTerms {
    wear_color: Vec3,
    wear: f32,
    variation: f32,
    grime: f32,
    soak: f32,
    patina_color: Vec3,
    patina: f32,
    untile: u32,
    grain: Vec2,
    coat_count: u32,
    foot: f32,
    coats: [CoatTerms; MOST_COATS],
}

/// A [`Coat`] as the shader reads it.
#[derive(ShaderType, Clone, Copy, Debug, Default)]
struct CoatTerms {
    color: Vec3,
    roughness: f32,
    there: Vec4,
    also: Vec4,
    metal: f32,
    hides: f32,
    levels: f32,
    patchy: f32,
    size: f32,
    soft: f32,
    amount: f32,
    lies_on: f32,
}

impl From<&Coat> for CoatTerms {
    fn from(coat: &Coat) -> Self {
        let Where { all, edges, joints, foot, high, runs, up, down } = coat.r#where;
        Self {
            color: coat.color.into(),
            roughness: coat.roughness,
            there: Vec4::new(all, edges, joints, foot),
            also: Vec4::new(runs, up, down, high),
            metal: coat.metal,
            hides: coat.hides,
            levels: coat.levels,
            patchy: coat.patchy,
            size: coat.size,
            soft: coat.soft,
            amount: coat.amount,
            lies_on: coat.on as f32,
        }
    }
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
        if let Some(fragment) = &mut descriptor.fragment {
            match key.bind_group_data.noise {
                SurfaceNoise::Stored => {}
                SurfaceNoise::OneBySize => fragment.shader_defs.push("NOISE_BY_SIZE".into()),
                SurfaceNoise::WorkedOut => fragment.shader_defs.push("WORKED_OUT_NOISE".into()),
                SurfaceNoise::Constant => fragment.shader_defs.push("CONSTANT_NOISE".into()),
            }
            let solid =
                key.mesh_key.intersection(MeshPipelineKey::BLEND_RESERVED_BITS) == MeshPipelineKey::BLEND_OPAQUE;
            if solid && worked_out(key.mesh_key) && key.bind_group_data.rooms != RoomWork::EachDot {
                fragment.shader_defs.push("SEEN_ROOMS".into());
                if key.bind_group_data.rooms == RoomWork::Ninth {
                    fragment.shader_defs.push("NINTH_OF_ROOMS".into());
                }
            }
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

type NewPart =
    (Entity, &'static MeshMaterial3d<StandardMaterial>, &'static GltfMaterialExtras, Option<&'static Mesh3d>);

fn dress(
    parts: Query<NewPart, Added<GltfMaterialExtras>>,
    (plain, mut surfaces): (Res<Assets<StandardMaterial>>, ResMut<Assets<SurfaceMaterial>>),
    (mut made, mut meshes): (ResMut<Made>, ResMut<Assets<Mesh>>),
    (noise, rooms): (Res<SurfaceNoise>, Res<RoomWork>),
    (blocks, places, roofs): (Res<noise::Blocks>, Res<WetPlaces>, Option<Res<Roofs>>),
    (mut status, mut arrivals, soaked): (ResMut<SceneStatus>, ResMut<Arrivals>, Res<Soaked>),
    mut commands: Commands,
) {
    let mut cloth = Vec::new();
    for (entity, material, extras, mesh) in &parts {
        let (look, coats) = match read(&extras.value) {
            Ok(Some(both)) => both,
            Ok(None) => continue,
            Err(error) => {
                arrivals.fail(&mut status, format!("a model's surface settings can't be read: {error}"));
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
                patina_color: look.patina_color.into(),
                patina: look.patina,
                untile: look.untile.into(),
                grain: look.grain.into(),
                coat_count: coats.list.len() as u32,
                foot: coats.foot,
                coats: std::array::from_fn(|i| coats.list.get(i).map(CoatTerms::from).unwrap_or_default()),
            };
            let base = StandardMaterial { diffuse_transmission: look.translucent, ..base.clone() };
            let (block, rough) = (noise::LUMPS, blocks.rough.clone());
            let (places, roofs) = (places.buffer.clone(), roofs.as_ref().map(|roofs| roofs.picture()));
            let soaked = soaked.shown.as_ref().map(|shown| shown.picture.clone());
            let extension =
                Surface { noise: *noise, rooms: *rooms, terms, block, rough, places, roofs, soaked, flashes: FLASHES };
            surfaces.add(ExtendedMaterial { base, extension })
        });
        if look.translucent > 0.0 {
            // Without this, Bevy lets sunlight shine through from behind even where something stands in its way.
            commands.entity(entity).insert(TransmittedShadowReceiver);
            cloth.extend(mesh.map(|mesh| mesh.id()));
        }
        commands.entity(entity).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(handle.clone()));
    }
    sails::mark(cloth, &mut meshes);
}

/// The picture is another one after an object with a roof came or went.
fn show_roofs(
    roofs: Option<Res<Roofs>>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
    mut shown: Local<Option<AssetId<Image>>>,
) {
    let Some(picture) = roofs.map(|roofs| roofs.picture()) else { return };
    if shown.replace(picture.id()) != Some(picture.id()) {
        surfaces.iter_mut().for_each(|(_, surface)| surface.extension.roofs = Some(picture.clone()));
    }
}

/// The picture is another one when something else is wet. It stays when everything has dried.
fn show_soaked(
    soaked: Res<Soaked>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
    mut shown: Local<Option<AssetId<Image>>>,
) {
    let Some(now) = &soaked.shown else { return };
    if shown.replace(now.picture.id()) != Some(now.picture.id()) {
        surfaces.iter_mut().for_each(|(_, surface)| surface.extension.soaked = Some(now.picture.clone()));
    }
}

/// Gives every surface a new material, because one that is already drawn keeps its shader.
fn change_work(
    (noise, rooms): (Res<SurfaceNoise>, Res<RoomWork>),
    mut parts: Query<&mut MeshMaterial3d<SurfaceMaterial>>,
    mut surfaces: ResMut<Assets<SurfaceMaterial>>,
) {
    let mut others = HashMap::new();
    for mut part in &mut parts {
        let other = others.entry(part.id()).or_insert_with(|| {
            let mut other = surfaces.get(&part.0)?.clone();
            let surface = &mut other.extension;
            if (surface.noise, surface.rooms) == (*noise, *rooms) {
                return None;
            }
            (surface.noise, surface.rooms) = (*noise, *rooms);
            Some(surfaces.add(other))
        });
        if let Some(other) = other {
            part.0 = other.clone();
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
        let (read_look, none) = read(&format!(r#"{{"surface":{{{look}}},"other":1}}"#)).unwrap().unwrap();
        assert!(none.list.is_empty());
        assert_eq!((read_look.wear, read_look.wear_color[0]), (0.5, 0.4));
        assert!(read(&format!(r#"{{"surface":{{{}}}}}"#, look.replace("0.5", "\"a lot\""))).is_err());
        assert!(read(r#"{"other":1}"#).unwrap().is_none());
        assert!(read(&format!(r#"{{"surface":{{{look},"shine":1}}}}"#)).is_err());

        let coat = r#"{"color":[0.1,0.2,0.3],"roughness":0.9,"metal":0,"hides":1,"levels":0.5,"patchy":0.4,"size":0.3,"soft":0.2,"where":{"all":0,"edges":1,"joints":0,"foot":0.5,"high":0.6,"runs":0,"up":0,"down":0},"amount":0.5,"on":-1}"#;
        let with = |list: &str| read(&format!(r#"{{"surface":{{{look}}},"coats":{{"foot":-1.5,"list":[{list}]}}}}"#));
        let (_, coats) = with(coat).unwrap().unwrap();
        assert_eq!((coats.foot, coats.list[0].r#where.high, coats.list[0].on), (-1.5, 0.6, -1));
        assert!(with(&coat.replace("soft", "hard")).is_err());
        assert!(with(&[coat; MOST_COATS + 1].join(",")).is_err());
    }
}
