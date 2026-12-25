//! Skin, eyes, hair and cloth. Owned by the Characters lane.
//!
//! Load a man made by `tools/characters` as any other glTF scene. Each of his materials says in its
//! extras what it is, and is swapped for the right one here as soon as he is spawned. Nothing depends
//! on the light he stands in.

mod kinds;
mod mesh;
mod mips;
mod surface;
mod swatches;

use bevy::{
    asset::embedded_asset, gltf::GltfMaterialExtras, pbr::ExtendedMaterial, platform::collections::HashMap, prelude::*,
};
use kinds::Kind;
use surface::{Cloth, Eye, Hair, Skin};

pub struct CharacterPlugin;

/// How much work each man is. Set it before he is spawned.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CharacterDetail {
    /// Bevy's own material, for comparison.
    Plain,
    /// For the Low tier and for men far away: no pores, threads, second shine or light through skin.
    Low,
    #[default]
    High,
}

type Extended<E> = ExtendedMaterial<StandardMaterial, E>;

/// One man's sheets are shared by his detail levels, and men of one kind share all of them.
#[derive(Resource, Default)]
struct Made {
    skin: HashMap<AssetId<StandardMaterial>, Handle<Extended<Skin>>>,
    eye: HashMap<AssetId<StandardMaterial>, Handle<Extended<Eye>>>,
    hair: HashMap<AssetId<StandardMaterial>, Handle<Extended<Hair>>>,
    cloth: HashMap<AssetId<StandardMaterial>, Handle<Extended<Cloth>>>,
    pores: Option<Handle<Image>>,
}

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "common.wesl");
        embedded_asset!(app, "skin.wesl");
        embedded_asset!(app, "eye.wesl");
        embedded_asset!(app, "hair.wesl");
        embedded_asset!(app, "cloth.wesl");
        app.init_resource::<CharacterDetail>()
            .init_resource::<Made>()
            .add_plugins((
                MaterialPlugin::<Extended<Skin>>::default(),
                MaterialPlugin::<Extended<Eye>>::default(),
                MaterialPlugin::<Extended<Hair>>::default(),
                MaterialPlugin::<Extended<Cloth>>::default(),
            ))
            .add_systems(Startup, surface::load_common)
            .add_systems(Update, (dress, forget).chain());
    }

    fn finish(&self, app: &mut App) {
        if app.is_plugin_added::<crate::shaders::DumpShaders>() {
            app.add_systems(Update, swatches::show);
        }
    }
}

/// Swaps the materials of newly spawned men.
#[allow(clippy::too_many_arguments)]
fn dress(
    mut commands: Commands,
    new: Query<(Entity, &GltfMaterialExtras, &MeshMaterial3d<StandardMaterial>, &Mesh3d), Added<GltfMaterialExtras>>,
    detail: Res<CharacterDetail>,
    mut made: ResMut<Made>,
    mut standard: ResMut<Assets<StandardMaterial>>,
    mut skins: ResMut<Assets<Extended<Skin>>>,
    mut eyes: ResMut<Assets<Extended<Eye>>>,
    mut hairs: ResMut<Assets<Extended<Hair>>>,
    mut cloths: ResMut<Assets<Extended<Cloth>>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if *detail == CharacterDetail::Plain {
        return;
    }
    let high = *detail == CharacterDetail::High;
    let made = &mut *made;
    for (entity, extras, material, mesh) in &new {
        // Other models have extras too. Theirs aren't ours to judge.
        let Some(kind) = Kind::read(&extras.value) else { continue };
        let id = material.id();
        let Some(base) = standard.get(id).cloned() else { continue };
        for picture in [&base.base_color_texture, &base.normal_map_texture, &base.metallic_roughness_texture] {
            if let Some(mut image) = picture.as_ref().and_then(|p| images.get_mut(p)) {
                mips::add(&mut image, (kind == Kind::Hair).then_some(surface::HAIR_CUTOFF));
            }
        }
        let mut on = commands.entity(entity);
        match kind {
            Kind::Skin { sheet_mm } => {
                let pores = made.pores.get_or_insert_with(|| images.add(surface::pores())).clone();
                let handle =
                    made.skin.entry(id).or_insert_with(|| skins.add(surface::skin(base, sheet_mm, pores, high)));
                on.insert(MeshMaterial3d(handle.clone()));
            }
            Kind::Eye { iris } => {
                let handle = made.eye.entry(id).or_insert_with(|| eyes.add(surface::eye(base, iris, high)));
                on.insert(MeshMaterial3d(handle.clone()));
            }
            Kind::Hair => {
                if let Some(mut mesh) = meshes.get_mut(mesh) {
                    mesh::add_strand_directions(&mut mesh);
                }
                let handle = made.hair.entry(id).or_insert_with(|| hairs.add(surface::hair(base, high)));
                on.insert(MeshMaterial3d(handle.clone()));
            }
            Kind::Cloth { sheen, sheet_cm, threads_per_cm, thin } => {
                let handle = made
                    .cloth
                    .entry(id)
                    .or_insert_with(|| cloths.add(surface::cloth(base, sheen, sheet_cm * threads_per_cm, thin, high)));
                on.insert(MeshMaterial3d(handle.clone()));
            }
            Kind::Tears => {
                if let Some(mut wet) = standard.get_mut(id) {
                    surface::tears(&mut wet);
                }
                continue;
            }
            Kind::Mouth => continue,
        }
        on.remove::<MeshMaterial3d<StandardMaterial>>();
    }
}

/// Lets go of materials when the model they came from is unloaded.
fn forget(mut gone: MessageReader<AssetEvent<StandardMaterial>>, mut made: ResMut<Made>) {
    for event in gone.read() {
        if let AssetEvent::Removed { id } = event {
            made.skin.remove(id);
            made.eye.remove(id);
            made.hair.remove(id);
            made.cloth.remove(id);
        }
    }
}
