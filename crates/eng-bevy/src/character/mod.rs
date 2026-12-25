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
pub use surface::CharacterLook;
use surface::{Cloth, Eye, Hair, Skin};

pub struct CharacterPlugin;

/// How much work each man is. `Low` and `High` may change while he is on screen; `Plain` only before he is spawned.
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

/// The new material, and what the old one said about itself.
type Swapped<E> = (Kind, Handle<Extended<E>>);

/// One man's sheets are shared by his detail levels, and men of one kind share all of them.
#[derive(Resource, Default)]
struct Made {
    skin: HashMap<AssetId<StandardMaterial>, Swapped<Skin>>,
    eye: HashMap<AssetId<StandardMaterial>, Swapped<Eye>>,
    hair: HashMap<AssetId<StandardMaterial>, Swapped<Hair>>,
    cloth: HashMap<AssetId<StandardMaterial>, Swapped<Cloth>>,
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
            .init_resource::<CharacterLook>()
            .init_resource::<Made>()
            .add_plugins((
                MaterialPlugin::<Extended<Skin>>::default(),
                MaterialPlugin::<Extended<Eye>>::default(),
                MaterialPlugin::<Extended<Hair>>::default(),
                MaterialPlugin::<Extended<Cloth>>::default(),
            ))
            .add_systems(Startup, surface::load_common)
            .add_systems(Update, (dress, retune, forget).chain());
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
    look: Res<CharacterLook>,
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
            Kind::Skin { .. } => {
                let pores = made.pores.get_or_insert_with(|| images.add(surface::pores())).clone();
                let (_, new) =
                    made.skin.entry(id).or_insert_with(|| (kind, skins.add(skin(kind, base, pores, &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Eye { .. } => {
                let (_, new) = made.eye.entry(id).or_insert_with(|| (kind, eyes.add(eye(kind, base, &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Hair => {
                if let Some(mut mesh) = meshes.get_mut(mesh) {
                    mesh::add_strand_directions(&mut mesh);
                }
                let (_, new) =
                    made.hair.entry(id).or_insert_with(|| (kind, hairs.add(surface::hair(base, &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Cloth { .. } => {
                let (_, new) =
                    made.cloth.entry(id).or_insert_with(|| (kind, cloths.add(cloth(kind, base, &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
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

fn skin(kind: Kind, base: StandardMaterial, pores: Handle<Image>, look: &CharacterLook, high: bool) -> Extended<Skin> {
    let Kind::Skin { sheet_mm } = kind else { unreachable!("kept with its own kind") };
    surface::skin(base, sheet_mm, pores, look, high)
}

fn eye(kind: Kind, base: StandardMaterial, look: &CharacterLook, high: bool) -> Extended<Eye> {
    let Kind::Eye { iris } = kind else { unreachable!("kept with its own kind") };
    surface::eye(base, iris, look, high)
}

fn cloth(kind: Kind, base: StandardMaterial, look: &CharacterLook, high: bool) -> Extended<Cloth> {
    let Kind::Cloth { sheen, sheet_cm, threads_per_cm, thin } = kind else { unreachable!("kept with its own kind") };
    surface::cloth(base, sheen, sheet_cm * threads_per_cm, thin, look, high)
}

/// Makes every material again when [`CharacterLook`] or [`CharacterDetail`] changes.
#[allow(clippy::too_many_arguments)]
fn retune(
    detail: Res<CharacterDetail>,
    look: Res<CharacterLook>,
    made: Res<Made>,
    standard: Res<Assets<StandardMaterial>>,
    mut skins: ResMut<Assets<Extended<Skin>>>,
    mut eyes: ResMut<Assets<Extended<Eye>>>,
    mut hairs: ResMut<Assets<Extended<Hair>>>,
    mut cloths: ResMut<Assets<Extended<Cloth>>>,
) {
    if !(look.is_changed() || detail.is_changed()) || *detail == CharacterDetail::Plain {
        return;
    }
    let high = *detail == CharacterDetail::High;
    fn again<E: bevy::pbr::MaterialExtension>(
        made: &HashMap<AssetId<StandardMaterial>, Swapped<E>>,
        standard: &Assets<StandardMaterial>,
        all: &mut Assets<Extended<E>>,
        make: impl Fn(Kind, StandardMaterial) -> Extended<E>,
    ) {
        for (id, (kind, new)) in made {
            if let (Some(base), Some(mut old)) = (standard.get(*id), all.get_mut(new)) {
                *old = make(*kind, base.clone());
            }
        }
    }
    if let Some(pores) = &made.pores {
        again(&made.skin, &standard, &mut skins, |kind, base| skin(kind, base, pores.clone(), &look, high));
    }
    again(&made.eye, &standard, &mut eyes, |kind, base| eye(kind, base, &look, high));
    again(&made.hair, &standard, &mut hairs, |_, base| surface::hair(base, &look, high));
    again(&made.cloth, &standard, &mut cloths, |kind, base| cloth(kind, base, &look, high));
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
