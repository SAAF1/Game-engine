//! Cooked models: loading, knowing when they are ready, and choosing a detail level.

use crate::{
    character::Person,
    look::{Look, Quality},
    scene::{SceneCamera, SceneSet},
};
use bevy::{
    asset::{AssetPath, RecursiveDependencyLoadState, RenderAssetUsages, UntypedAssetLoadFailedEvent},
    camera::{
        primitives::Aabb,
        visibility::{CascadesVisibleEntities, VisibilitySystems, VisibleEntities},
    },
    ecs::entity::EntityHashMap,
    gltf::GltfLoaderSettings,
    light::{CascadeShadowConfig, SimulationLightSystems},
    prelude::*,
    world_serialization::WorldInstanceReady,
};
use eng_assets::Lod;
use std::{any::TypeId, path::Path};

/// Whether everything in the scene can be drawn. Pictures must wait for this, not for a number of frames.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum SceneStatus {
    #[default]
    Loading,
    Ready,
    /// What went wrong and in which file.
    Failed(String),
}

/// Put this on an entity to draw a glTF file as its child, one detail level at a time.
#[derive(Component)]
#[require(Transform, Visibility)]
pub struct Model {
    file: Handle<Gltf>,
    lods: Vec<Lod>,
    parts: Option<Parts>,
}

struct Parts {
    /// Every mesh, with a flag per detail level that shows it.
    meshes: Vec<(Entity, Vec<bool>)>,
    /// A sphere around the model, in its own space.
    center: Vec3,
    radius: f32,
    /// What the camera sees.
    level: Option<usize>,
    /// A bit for each level that the camera or a shadow map draws.
    drawn: u8,
}

/// On every mesh of a model with detail levels, so that each pass can pick those of its own level.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
struct Detail {
    /// A bit for each level that shows this mesh.
    levels: u8,
    /// The level the camera sees, and the coarsest there is.
    seen: usize,
    last: usize,
    /// As small as a person or smaller.
    small: bool,
}

/// Metres from the middle to the farthest corner. A person has about 1.1.
const SMALL: f32 = 2.0;

/// The detail level for a shadow map that covers `reach` metres. Never finer than what is `seen`: that would only cost.
/// For ships, the map for close-ups has to match the outline exactly. Further away the coarsest does.
fn shadow_level(quality: Quality, reach: f32, small: bool, seen: usize, last: usize) -> usize {
    if small {
        // Each person counts in every map, and looks the same: compared at arm's length and at 3 m.
        return (if reach <= 3.0 { 1 } else { last }).max(seen).min(last);
    }
    let near = if quality == Quality::Low { 25.0 } else { 100.0 };
    let wanted = match reach {
        _ if reach <= 3.0 => 0,
        _ if reach <= near => 1,
        _ => 2,
    };
    wanted.max(seen).min(last)
}

impl Model {
    /// `file` may be anywhere on disk. An empty `lods` draws the whole file.
    pub fn load(assets: &AssetServer, file: &Path, lods: Vec<Lod>) -> (Self, Visibility) {
        // Textures live on the graphics card only. Meshes stay, because their sizes are asked for later.
        // If the graphics device is lost, the textures come back empty: load the models again.
        Self::open(assets, file, lods, RenderAssetUsages::RENDER_WORLD)
    }

    /// Like [`Model::load`], for people: `character` still has to work on their pictures.
    pub fn load_person(assets: &AssetServer, file: &Path, lods: Vec<Lod>) -> (Self, Visibility) {
        Self::open(assets, file, lods, RenderAssetUsages::default())
    }

    fn open(assets: &AssetServer, file: &Path, lods: Vec<Lod>, pictures: RenderAssetUsages) -> (Self, Visibility) {
        // Bevy would look for a relative path in its own `assets` folder.
        let full = std::path::absolute(file).unwrap_or_else(|_| file.to_owned());
        let settings = move |s: &mut GltfLoaderSettings| s.load_materials = pictures;
        // Only the file. Asking for its scene here as well would make Bevy read everything a second time and
        // replace the meshes and images while they are in use, with anything prepared in them.
        let file = assets.load_builder().with_settings(settings).load(AssetPath::from_path_buf(full));
        (
            Self { file, lods, parts: None },
            // Until a detail level is chosen. All of them at once would be wrong.
            Visibility::Hidden,
        )
    }

    /// The meshes of the finest detail level, or `None` while the model is loading.
    pub(crate) fn finest(&self) -> Option<impl Iterator<Item = Entity> + '_> {
        Some(self.parts.as_ref()?.meshes.iter().filter(|(_, shown)| shown[0]).map(|(mesh, _)| *mesh))
    }

    /// The detail level being drawn, 0 being the finest.
    pub fn level(&self) -> Option<usize> {
        self.parts.as_ref()?.level
    }
}

/// Set this when the camera jumps. Detail is then chosen afresh instead of depending on the view before.
#[derive(Resource, Default)]
pub struct CameraCut(pub bool);

pub struct ModelPlugin;

impl Plugin for ModelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SceneStatus>()
            .add_observer(find_parts)
            .init_resource::<CameraCut>()
            .add_systems(PreUpdate, (add_scenes, check_status))
            .add_systems(Update, choose_levels.after(SceneSet::Draw))
            .add_systems(
                PostUpdate,
                pick_levels
                    .after(VisibilitySystems::CheckVisibility)
                    .after(SimulationLightSystems::CheckLightVisibility),
            );
    }
}

/// Puts the scene in place once the file it is part of has arrived.
fn add_scenes(
    mut commands: Commands,
    waiting: Query<(Entity, &Model), Without<WorldAssetRoot>>,
    files: Res<Assets<Gltf>>,
    assets: Res<AssetServer>,
    mut status: ResMut<SceneStatus>,
) {
    for (entity, model) in &waiting {
        let Some(file) = files.get(&model.file) else { continue };
        match file.scenes.first() {
            Some(scene) => {
                commands.entity(entity).insert(WorldAssetRoot(scene.clone()));
            }
            None => {
                let path = assets.get_path(&model.file).map(|p| p.to_string()).unwrap_or_default();
                *status = SceneStatus::Failed(format!("{path} contains no scene"));
            }
        }
    }
}

pub(crate) fn check_status(
    models: Query<&Model>,
    assets: Res<AssetServer>,
    mut failures: MessageReader<UntypedAssetLoadFailedEvent>,
    mut status: ResMut<SceneStatus>,
) {
    if matches!(*status, SceneStatus::Failed(_)) {
        return;
    }
    // Any file at all: Bevy only logs a missing texture and draws the model without it.
    if let Some(failure) = failures.read().next() {
        *status = SceneStatus::Failed(format!("{}: {}", failure.path, failure.error));
        return;
    }
    let mut now = SceneStatus::Ready;
    for model in &models {
        match assets.get_recursive_dependency_load_state(&model.file) {
            Some(RecursiveDependencyLoadState::Failed(error)) => {
                now = SceneStatus::Failed(error.to_string());
                break;
            }
            None => {
                now = SceneStatus::Failed("Bevy refused a model's path. Use `eng_bevy::bevy_plugins()`".into());
                break;
            }
            _ => {}
        }
        if model.parts.is_none() || !assets.is_loaded_with_dependencies(&model.file) {
            now = SceneStatus::Loading;
        }
    }
    status.set_if_neq(now);
}

/// Runs once per model, when its entities exist.
#[allow(clippy::type_complexity)]
fn find_parts(
    ready: On<WorldInstanceReady>,
    mut models: Query<&mut Model>,
    nodes: Query<(Option<&Name>, &Transform, Option<&Children>, Option<&Aabb>, Has<Mesh3d>)>,
    mut status: ResMut<SceneStatus>,
    assets: Res<AssetServer>,
) {
    let Ok(mut model) = models.get_mut(ready.entity) else { return };
    let levels = model.lods.len();
    let mut found: Vec<Vec<bool>> = model.lods.iter().map(|lod| vec![false; lod.nodes.len()]).collect();
    let mut meshes = Vec::new();
    let mut boxes = Vec::new();
    let mut todo: Vec<(Entity, Transform, Vec<bool>)> = nodes
        .get(ready.entity)
        .ok()
        .and_then(|(_, _, children, _, _)| children)
        .into_iter()
        .flatten()
        .map(|&child| (child, Transform::IDENTITY, vec![levels == 0; levels.max(1)]))
        .collect();
    while let Some((entity, parent, mut shown)) = todo.pop() {
        let Ok((name, local, children, bounds, has_mesh)) = nodes.get(entity) else { continue };
        for (level, lod) in model.lods.iter().enumerate() {
            if let Some(name) = name
                && let Some(i) = lod.nodes.iter().position(|n| n == name.as_str())
            {
                found[level][i] = true;
                shown[level] = true;
            }
        }
        let place = parent * *local;
        if has_mesh {
            meshes.push((entity, shown.clone()));
            if let Some(bounds) = bounds {
                let corner = |sign: Vec3| place * (Vec3::from(bounds.center) + Vec3::from(bounds.half_extents) * sign);
                boxes.extend((0..8).map(|i| {
                    corner(Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) * 2.0 - Vec3::ONE)
                }));
            }
        }
        todo.extend(children.into_iter().flatten().map(|&child| (child, place, shown.clone())));
    }

    let missing: Vec<_> = model
        .lods
        .iter()
        .zip(&found)
        .flat_map(|(lod, found)| lod.nodes.iter().zip(found).filter(|(_, found)| !**found).map(|(name, _)| name))
        .collect();
    if !missing.is_empty() || meshes.is_empty() {
        let file = assets.get_path(&model.file).map(|p| p.to_string()).unwrap_or_default();
        let what =
            if meshes.is_empty() { "contains no meshes".into() } else { format!("has no nodes named {missing:?}") };
        *status = SceneStatus::Failed(format!("{file} {what}"));
        return;
    }
    let (low, high) =
        boxes.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &corner| (low.min(corner), high.max(corner)));
    let (center, radius) =
        if boxes.is_empty() { (Vec3::ZERO, 1.0) } else { ((low + high) / 2.0, (high - low).length() / 2.0) };
    model.parts = Some(Parts { meshes, center, radius, level: None, drawn: 0 });
}

fn choose_levels(
    camera: Query<(&Transform, &Projection), With<SceneCamera>>,
    places: TransformHelper,
    mut models: Query<(Entity, &mut Model, Has<Person>)>,
    mut cut: ResMut<CameraCut>,
    suns: Query<&CascadeShadowConfig>,
    look: Option<Res<Look>>,
    mut commands: Commands,
) {
    let quality = look.map(|look| look.quality).unwrap_or_default();
    let Ok((eye, projection)) = camera.single() else { return };
    let fov = if let Projection::Perspective(lens) = projection { lens.fov } else { 1.0 };
    let cut = std::mem::take(&mut cut.0);
    let mut men = Vec::new();
    for (entity, model, _) in models.iter().filter(|(.., person)| *person) {
        let Some(parts) = &model.parts else { continue };
        let Ok(place) = places.compute_global_transform(entity) else { continue };
        let away = place.transform_point(parts.center) - eye.translation;
        // One behind the camera leaves the finest level to those in the picture.
        if away.dot(*eye.forward()) > -parts.radius * place.scale().max_element() {
            men.push((entity, away.length(), parts.level.filter(|_| !cut)));
        }
    }
    let floors = finest_for_men(men);
    for (entity, mut model, person) in &mut models {
        let Model { lods, parts: Some(parts), .. } = &mut *model else { continue };
        let Ok(place) = places.compute_global_transform(entity) else { continue };
        let distance = place.transform_point(parts.center).distance(eye.translation);
        let radius = parts.radius * place.scale().max_element();
        let small = radius < SMALL;
        let height = screen_height(radius, distance, fov);
        let limits: Vec<f32> = lods.iter().map(|lod| lod.min_screen_height).collect();
        let level = choose(&limits, height, parts.level.filter(|_| !cut));
        let last = lods.len().saturating_sub(1);
        let floor = if person { floors.get(&entity).copied().unwrap_or(COARSEST_FLOOR) } else { 0 };
        let level = level.max(floor).min(last);
        let shadows =
            suns.iter().flat_map(|maps| &maps.bounds).map(|&reach| shadow_level(quality, reach, small, level, last));
        let drawn = shadows.fold(1 << level, |drawn, level| drawn | 1 << level);
        if parts.level != Some(level) || parts.drawn != drawn {
            commands.entity(entity).insert(Visibility::Inherited);
            (parts.level, parts.drawn) = (Some(level), drawn);
            for (mesh, shown) in &parts.meshes {
                let levels = shown.iter().enumerate().fold(0, |bits, (level, shown)| bits | (*shown as u8) << level);
                let now = if levels & drawn != 0 { Visibility::Inherited } else { Visibility::Hidden };
                commands.entity(*mesh).insert((now, Detail { levels, seen: level, last, small }));
            }
        }
    }
}

/// Every level that any pass needs is visible as far as Bevy knows. This leaves each pass only its own.
fn pick_levels(
    details: Query<&Detail>,
    look: Option<Res<Look>>,
    mut cameras: Query<&mut VisibleEntities>,
    mut suns: Query<(&CascadeShadowConfig, &mut CascadesVisibleEntities)>,
) {
    let quality = look.map(|look| look.quality).unwrap_or_default();
    // Things without detail levels belong everywhere.
    let belongs = |mesh: Entity, level: &dyn Fn(&Detail) -> usize| {
        details.get(mesh).map_or(true, |detail| detail.levels & 1 << level(detail) != 0)
    };
    for mut seen in &mut cameras {
        if let Some(meshes) = seen.entities.get_mut(&TypeId::of::<Mesh3d>()) {
            meshes.retain(|mesh| belongs(*mesh, &|detail| detail.seen));
        }
    }
    for (maps, mut casters) in &mut suns {
        for view in casters.entities.values_mut() {
            for (meshes, &reach) in view.iter_mut().zip(&maps.bounds) {
                meshes.entities.retain(|mesh| {
                    belongs(*mesh, &|detail| shadow_level(quality, reach, detail.small, detail.seen, detail.last))
                });
            }
        }
    }
}

/// The finest level any man past the first three may have.
const COARSEST_FLOOR: usize = 2;

/// The finest level each man may have, however large he is in the picture: the nearest any, the next two the second,
/// all others the third. Five men side by side would otherwise cost five times the finest.
/// `men`: distance, and the level each has now. He keeps his place until another is a tenth nearer.
fn finest_for_men(mut men: Vec<(Entity, f32, Option<usize>)>) -> EntityHashMap<usize> {
    let rank = |&(_, distance, level): &(Entity, f32, Option<usize>)| {
        distance * [0.81, 0.9].get(level.unwrap_or(COARSEST_FLOOR)).copied().unwrap_or(1.0)
    };
    // By entity as well, so that men equally far away don't take turns.
    men.sort_by(|a, b| rank(a).total_cmp(&rank(b)).then(a.0.cmp(&b.0)));
    let floors = [0, 1, 1].into_iter().chain(std::iter::repeat(COARSEST_FLOOR));
    men.iter().zip(floors).map(|((man, ..), floor)| (*man, floor)).collect()
}

/// How much of the picture's height a ball covers, where 1 is all of it.
fn screen_height(radius: f32, distance: f32, fov: f32) -> f32 {
    if distance <= radius { f32::INFINITY } else { radius / (distance * (fov / 2.0).tan()) }
}

/// The first level whose limit is met, or the last one. A level is kept until the size is 10% past
/// its limit, so that a ship bobbing at the edge doesn't flicker.
fn choose(limits: &[f32], height: f32, current: Option<usize>) -> usize {
    let pick = |height: f32| limits.iter().position(|&l| height >= l).unwrap_or(limits.len().saturating_sub(1));
    match current {
        Some(current) if (pick(height * 1.1)..=pick(height / 1.1)).contains(&current) => current,
        _ => pick(height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_falls_with_size_and_holds_near_a_limit() {
        let limits = [0.5, 0.2, 0.05];
        assert_eq!([0.9, 0.3, 0.1, 0.01].map(|h| choose(&limits, h, None)), [0, 1, 2, 2]);
        assert_eq!((choose(&limits, 0.48, Some(0)), choose(&limits, 0.48, Some(1))), (0, 1));
        assert_eq!((choose(&limits, 0.44, Some(0)), choose(&limits, 0.56, Some(1))), (1, 0));
        assert_eq!(choose(&[], 0.3, None), 0);
    }

    #[test]
    fn shadows_use_coarser_levels_but_never_finer_ones_than_seen() {
        let level = |reach, seen| shadow_level(Quality::Medium, reach, false, seen, 2);
        assert_eq!([2.0, 20.0, 71.0, 250.0].map(|reach| level(reach, 0)), [0, 1, 1, 2]);
        assert_eq!([2.0, 20.0, 71.0, 250.0].map(|reach| level(reach, 2)), [2, 2, 2, 2]);
        // The camera going from the finest level to the next changes no shadow but a close-up's.
        assert_eq!([20.0, 71.0, 250.0].map(|reach| level(reach, 0)), [20.0, 71.0, 250.0].map(|reach| level(reach, 1)));
        assert_eq!(shadow_level(Quality::Low, 150.0, false, 0, 2), 2);
        assert_eq!(shadow_level(Quality::Medium, 250.0, false, 0, 0), 0, "a model without levels");
    }

    #[test]
    fn people_cast_the_shadows_of_coarser_levels() {
        for quality in [Quality::Low, Quality::Medium] {
            let level = |reach| shadow_level(quality, reach, true, 0, 2);
            assert_eq!([2.0, 20.0, 71.0, 250.0].map(level), [1, 2, 2, 2]);
        }
        assert_eq!(shadow_level(Quality::Medium, 2.0, true, 0, 0), 0, "a model without levels");
    }

    #[test]
    fn only_the_nearest_man_gets_the_finest_level() {
        let man = |i| Entity::from_raw_u32(i).unwrap();
        let floors = |men: &[(f32, Option<usize>)]| {
            let list = men.iter().enumerate().map(|(i, &(distance, level))| (man(i as u32), distance, level)).collect();
            let floors = finest_for_men(list);
            (0..men.len() as u32).map(|i| floors[&man(i)]).collect::<Vec<_>>()
        };
        assert_eq!(floors(&[(3.0, None), (1.0, None), (2.0, None), (4.0, None), (5.0, None)]), [1, 0, 1, 2, 2]);
        assert_eq!(floors(&[(1.0, Some(0)), (0.95, Some(1))]), [0, 1], "a little nearer isn't enough");
        assert_eq!(floors(&[(1.0, Some(0)), (0.85, Some(1))]), [1, 0]);
        let (a, b) = ((man(1), 1.0, None), (man(2), 1.0, None));
        assert_eq!(finest_for_men(vec![a, b]), finest_for_men(vec![b, a]), "equally far away: always the same one");
        assert!(floors(&[]).is_empty());
    }

    #[test]
    fn a_ball_that_fills_the_picture() {
        assert!((screen_height(1.0, 1.0 / 0.5f32.tan(), 1.0) - 1.0).abs() < 1e-6);
        assert_eq!(screen_height(2.0, 1.0, 1.0), f32::INFINITY);
    }
}
