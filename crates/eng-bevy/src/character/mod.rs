//! Skin, eyes, hair and cloth. Owned by the Characters lane.
//!
//! Load a man made by `tools/characters` as any other glTF scene. Each of his materials says in its
//! extras what it is, and is swapped for the right one here as soon as he is spawned. Nothing depends
//! on the light he stands in.

pub(crate) mod aside;
mod gaze;
mod kinds;
mod looks;
mod mesh;
mod mips;
mod moves;
mod person;
mod surface;
mod swatches;

use crate::surface::HowWet;
use bevy::{
    asset::embedded_asset,
    gltf::GltfMaterialExtras,
    pbr::ExtendedMaterial,
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
pub use gaze::Gaze;
use kinds::{AllDyes, Dyes, Kind};
pub use looks::Looks;
#[cfg(feature = "dev")]
pub(crate) use looks::NotWorn;
pub use moves::Moves;
pub use person::Person;
pub use surface::CharacterLook;
use surface::{Cloth, Eye, Hair, Skin, Small, Strand};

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
    strand: HashMap<AssetId<StandardMaterial>, Swapped<Strand>>,
    cloth: HashMap<AssetId<StandardMaterial>, Swapped<Cloth>>,
    small: HashMap<AssetId<StandardMaterial>, Swapped<Small>>,
    pores: Option<Handle<Image>>,
    /// Pictures that need smaller copies, and whether they are cut out.
    pictures: HashMap<AssetId<Image>, bool>,
    /// Hair, which needs to know which way it runs.
    strands: HashSet<AssetId<Mesh>>,
    /// Single hairs, which come as lines and are drawn as ribbons.
    lines: HashSet<AssetId<Mesh>>,
}

/// Loads what reads a scene's lamps, for shaders outside this module. They must not depend on people being drawn too.
pub(crate) fn load_lamps(app: &mut App) {
    bevy::shader::load_shader_library!(app, "common.wesl");
}

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        crate::smoke::add_flashes(app);
        embedded_asset!(app, "common.wesl");
        embedded_asset!(app, "dyes.wesl");
        embedded_asset!(app, "skin.wesl");
        embedded_asset!(app, "eye.wesl");
        embedded_asset!(app, "strands.wesl");
        embedded_asset!(app, "shine.wesl");
        embedded_asset!(app, "ribbon.wesl");
        embedded_asset!(app, "strand.wesl");
        embedded_asset!(app, "strand_depth.wesl");
        embedded_asset!(app, "hair.wesl");
        embedded_asset!(app, "hair_depth.wesl");
        embedded_asset!(app, "cloth.wesl");
        embedded_asset!(app, "small.wesl");
        app.init_resource::<CharacterDetail>()
            .init_resource::<CharacterLook>()
            .init_resource::<Made>()
            .add_plugins((
                MaterialPlugin::<Extended<Skin>>::default(),
                MaterialPlugin::<Extended<Eye>>::default(),
                MaterialPlugin::<Extended<Hair>>::default(),
                MaterialPlugin::<Extended<Strand>>::default(),
                MaterialPlugin::<Extended<Cloth>>::default(),
                MaterialPlugin::<Extended<Small>>::default(),
            ))
            .add_plugins((gaze::plugin, looks::plugin, aside::plugin, moves::plugin, person::plugin))
            .add_systems(Startup, surface::load_common)
            .add_systems(Update, (get_wet, dress, renew, retune, forget).chain());
    }

    fn finish(&self, app: &mut App) {
        if app.is_plugin_added::<crate::shaders::DumpShaders>() {
            app.add_systems(Update, swatches::show);
        }
    }
}

/// In steps, so that slowly rising wetness doesn't make all materials again for every picture.
fn get_wet(everywhere: Option<Res<HowWet>>, mut look: ResMut<CharacterLook>) {
    let Some(everywhere) = everywhere else { return };
    let wet = (everywhere.get() * 32.0).round() / 32.0;
    if look.wet != wet {
        look.wet = wet;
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
    mut threads: ResMut<Assets<Extended<Strand>>>,
    mut cloths: ResMut<Assets<Extended<Cloth>>>,
    mut smalls: ResMut<Assets<Extended<Small>>>,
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
        let pictures = [&base.base_color_texture, &base.normal_map_texture, &base.metallic_roughness_texture];
        for picture in pictures.into_iter().flatten() {
            if made.pictures.insert(picture.id(), kind == Kind::Hair).is_none()
                && images.get(picture).is_some_and(mips::too_late)
            {
                warn!(
                    "a person will sparkle from afar: load people with `Model::load_person`, which keeps their pictures"
                );
            }
            prepare_picture(&mut images, picture.id(), kind == Kind::Hair);
        }
        let mut on = commands.entity(entity);
        let dyes = || Dyes::read(&extras.value);
        match kind {
            Kind::Skin { .. } => {
                let pores = made.pores.get_or_insert_with(|| images.add(surface::pores())).clone();
                let (_, new) = made.skin.entry(id).or_insert_with(|| {
                    (kind, skins.add(skin(kind, base, pores, [dyes(), Dyes::read_scalp(&extras.value)], &look, high)))
                });
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Eye { .. } => {
                let (_, new) = made.eye.entry(id).or_insert_with(|| (kind, eyes.add(eye(kind, base, &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Hair => {
                made.strands.insert(mesh.id());
                prepare_strands(&mut meshes, mesh.id());
                let (_, new) =
                    made.hair.entry(id).or_insert_with(|| (kind, hairs.add(surface::hair(base, dyes(), &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Strands => {
                made.lines.insert(mesh.id());
                prepare_lines(&mut meshes, mesh.id());
                let (_, new) = made
                    .strand
                    .entry(id)
                    .or_insert_with(|| (kind, threads.add(surface::strand(base, dyes(), &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Cloth { .. } => {
                let (_, new) =
                    made.cloth.entry(id).or_insert_with(|| (kind, cloths.add(cloth(kind, base, dyes(), &look, high))));
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Tears => {
                if let Some(mut wet) = standard.get_mut(id) {
                    surface::tears(&mut wet);
                }
                continue;
            }
            Kind::Small { .. } => {
                let (_, new) = made.small.entry(id).or_insert_with(|| {
                    (kind, smalls.add(small(kind, base, Dyes::read_all(&extras.value), &look, high)))
                });
                on.insert(MeshMaterial3d(new.clone()));
            }
            Kind::Mouth => continue,
        }
        on.remove::<MeshMaterial3d<StandardMaterial>>();
    }
}

/// True if there was something to do.
fn prepare_picture(images: &mut Assets<Image>, id: AssetId<Image>, cutout: bool) -> bool {
    images.get(id).is_some_and(mips::missing)
        && images.get_mut(id).is_some_and(|mut image| mips::add(&mut image, cutout))
}

fn prepare_strands(meshes: &mut Assets<Mesh>, id: AssetId<Mesh>) {
    if meshes.get(id).is_some_and(|mesh| !mesh.contains_attribute(Mesh::ATTRIBUTE_TANGENT))
        && let Some(mut mesh) = meshes.get_mut(id)
    {
        mesh::add_strand_directions(&mut mesh);
    }
}

fn prepare_lines(meshes: &mut Assets<Mesh>, id: AssetId<Mesh>) {
    if meshes.get(id).is_some_and(mesh::is_lines)
        && let Some(mut mesh) = meshes.get_mut(id)
    {
        mesh::make_ribbons(&mut mesh);
    }
}

/// A file that is loaded again replaces what was prepared, without a word. Then it must be prepared again,
/// and the materials must pick up the new pictures.
fn renew(
    mut new_images: MessageReader<AssetEvent<Image>>,
    mut new_meshes: MessageReader<AssetEvent<Mesh>>,
    made: Res<Made>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut look: ResMut<CharacterLook>,
) {
    for event in new_images.read() {
        if let AssetEvent::Added { id } | AssetEvent::Modified { id } = event
            && let Some(&cutout) = made.pictures.get(id)
            && prepare_picture(&mut images, *id, cutout)
        {
            look.set_changed();
        }
    }
    for event in new_meshes.read() {
        if let AssetEvent::Added { id } | AssetEvent::Modified { id } = event
            && made.strands.contains(id)
        {
            prepare_strands(&mut meshes, *id);
        }
        if let AssetEvent::Added { id } | AssetEvent::Modified { id } = event
            && made.lines.contains(id)
        {
            prepare_lines(&mut meshes, *id);
        }
    }
}

fn skin(
    kind: Kind,
    base: StandardMaterial,
    pores: Handle<Image>,
    dyes: [Dyes; 2],
    look: &CharacterLook,
    high: bool,
) -> Extended<Skin> {
    let Kind::Skin { sheet_mm } = kind else { unreachable!("kept with its own kind") };
    surface::skin(base, sheet_mm, pores, dyes, look, high)
}

fn eye(kind: Kind, base: StandardMaterial, look: &CharacterLook, high: bool) -> Extended<Eye> {
    let Kind::Eye { iris } = kind else { unreachable!("kept with its own kind") };
    surface::eye(base, iris, look, high)
}

fn cloth(kind: Kind, base: StandardMaterial, dyes: Dyes, look: &CharacterLook, high: bool) -> Extended<Cloth> {
    let Kind::Cloth { sheen, sheet_cm, threads_per_cm, thin } = kind else { unreachable!("kept with its own kind") };
    surface::cloth(base, sheen, sheet_cm * threads_per_cm, thin, dyes, look, high)
}

fn small(kind: Kind, base: StandardMaterial, dyes: AllDyes, look: &CharacterLook, high: bool) -> Extended<Small> {
    let Kind::Small { sheen, thin } = kind else { unreachable!("kept with its own kind") };
    surface::small(base, sheen, thin, dyes, look, high)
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
    mut threads: ResMut<Assets<Extended<Strand>>>,
    mut cloths: ResMut<Assets<Extended<Cloth>>>,
    mut smalls: ResMut<Assets<Extended<Small>>>,
) {
    if !(look.is_changed() || detail.is_changed()) || *detail == CharacterDetail::Plain {
        return;
    }
    let high = *detail == CharacterDetail::High;
    fn again<E: bevy::pbr::MaterialExtension>(
        made: &HashMap<AssetId<StandardMaterial>, Swapped<E>>,
        standard: &Assets<StandardMaterial>,
        all: &mut Assets<Extended<E>>,
        make: impl Fn(Kind, StandardMaterial, &E) -> Extended<E>,
    ) {
        for (id, (kind, new)) in made {
            if let (Some(base), Some(mut old)) = (standard.get(*id), all.get_mut(new)) {
                let new = make(*kind, base.clone(), &old.extension);
                *old = new;
            }
        }
    }
    if let Some(pores) = &made.pores {
        again(&made.skin, &standard, &mut skins, |kind, base, old| {
            skin(kind, base, pores.clone(), [old.dyes, old.painted], &look, high)
        });
    }
    again(&made.eye, &standard, &mut eyes, |kind, base, _| eye(kind, base, &look, high));
    again(&made.hair, &standard, &mut hairs, |_, base, old| surface::hair(base, old.dyes, &look, high));
    again(&made.strand, &standard, &mut threads, |_, base, old| surface::strand(base, old.dyes, &look, high));
    again(&made.cloth, &standard, &mut cloths, |kind, base, old| cloth(kind, base, old.dyes, &look, high));
    again(&made.small, &standard, &mut smalls, |kind, base, old| small(kind, base, old.dyes, &look, high));
}

/// Lets go of materials when the model they came from is unloaded.
fn forget(
    mut gone: MessageReader<AssetEvent<StandardMaterial>>,
    mut gone_images: MessageReader<AssetEvent<Image>>,
    mut gone_meshes: MessageReader<AssetEvent<Mesh>>,
    mut made: ResMut<Made>,
) {
    for event in gone_images.read() {
        if let AssetEvent::Removed { id } = event {
            made.pictures.remove(id);
        }
    }
    for event in gone_meshes.read() {
        if let AssetEvent::Removed { id } = event {
            made.strands.remove(id);
            made.lines.remove(id);
        }
    }
    for event in gone.read() {
        if let AssetEvent::Removed { id } = event {
            made.skin.remove(id);
            made.eye.remove(id);
            made.hair.remove(id);
            made.strand.remove(id);
            made.cloth.remove(id);
            made.small.remove(id);
        }
    }
}
