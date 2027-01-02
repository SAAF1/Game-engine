//! Cooked models: loading, knowing when they are ready, and choosing a detail level.

use crate::{
    holes::{self, Whole, hidden_level},
    look::{Look, Quality},
    scene::{Crowd, SceneCamera, SceneSet, Thing, far},
};
use bevy::{
    asset::{AssetPath, RecursiveDependencyLoadState, RenderAssetUsages, UntypedAssetLoadFailedEvent},
    camera::{
        primitives::Aabb,
        visibility::{
            CascadesVisibleEntities, CubemapVisibleEntities, NoFrustumCulling, VisibilitySystems, VisibleEntities,
        },
    },
    ecs::entity_disabling::Disabled,
    gltf::GltfLoaderSettings,
    light::{CascadeShadowConfig, Cascades, SimulationLightSystems},
    mesh::skinning::SkinnedMesh,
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

/// On a [`Model`] of something that came while the scene ran. Nothing waits for it: something else stands in until it can be
/// drawn, and only pictures that are kept wait, see [`Arrivals`].
#[derive(Component)]
pub(crate) struct Late;

/// How it goes with what comes while the scene runs.
#[derive(Resource, Default)]
pub(crate) struct Arrivals {
    /// The scene has been [`SceneStatus::Ready`].
    begun: bool,
    /// Something can't be drawn yet.
    pub waiting: bool,
    /// The first thing that went wrong since the scene began. A game goes on without it, but pictures that are kept
    /// would be wrong.
    pub problem: Option<String>,
}

impl Arrivals {
    /// One bad file stops a scene from starting, but never one that runs.
    pub(crate) fn fail(&mut self, status: &mut SceneStatus, problem: String) {
        if self.begun {
            warn!("left out of the picture: {problem}");
            self.problem.get_or_insert(problem);
        } else {
            *status = SceneStatus::Failed(problem);
        }
    }
}

/// What stands in for it stays.
fn give_up(commands: &mut Commands, model: Entity) {
    commands.entity(model).try_remove::<(Model, Late)>().try_insert(Visibility::Hidden);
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
    /// Every mesh, with a flag per detail level that shows it, and whether it is worth drawing for a lamp's shadows.
    meshes: Vec<(Entity, Vec<bool>, bool)>,
    /// Each of `meshes` as the file has it.
    wholes: Vec<Whole>,
    /// Whether the pieces that are missing since it loaded are taken out.
    opened: bool,
    /// A sphere around the model, in its own space.
    center: Vec3,
    radius: f32,
    /// What the camera sees.
    level: Option<usize>,
    /// The level that was wanted a picture ago, and is up to date since then.
    ready: Option<usize>,
    /// A bit for each level that the camera or a shadow map draws.
    drawn: u8,
    /// Of the picture's, in the last one.
    height: f32,
}

impl Model {
    /// Its height as a share of the picture's, in the last one that was drawn.
    pub(crate) fn height(&self) -> Option<f32> {
        self.parts.as_ref().map(|parts| parts.height)
    }

    pub(crate) fn file(&self) -> AssetId<Gltf> {
        self.file.id()
    }

    /// Metres from its middle to its farthest corner, once it has loaded.
    pub(crate) fn radius(&self) -> Option<f32> {
        self.parts.as_ref().map(|parts| parts.radius)
    }

    /// The meshes of its coarsest level, once it has loaded.
    pub(crate) fn coarsest(&self) -> impl Iterator<Item = Entity> {
        let meshes = self.parts.iter().flat_map(|parts| &parts.meshes);
        meshes.filter(|(_, shown, _)| shown.last() == Some(&true)).map(|(mesh, ..)| *mesh)
    }

    /// Whether [`holes::open`] has something to do: once after it has loaded, and when other pieces are missing.
    pub(crate) fn opens(&mut self, changed: bool) -> bool {
        self.parts.as_mut().is_some_and(|parts| !std::mem::replace(&mut parts.opened, true) || changed)
    }

    /// `each` says of a mesh which levels show it from now on, or `None` if nothing changed.
    pub(crate) fn redraw(&mut self, mut each: impl FnMut(Entity, &mut Whole) -> Option<Vec<bool>>) {
        let Some(parts) = &mut self.parts else { return };
        for ((entity, shown, _), whole) in parts.meshes.iter_mut().zip(&mut parts.wholes) {
            let Some(now) = each(*entity, whole) else { continue };
            *shown = now;
            // So that `choose_levels` goes through all of them.
            parts.drawn = u8::MAX;
        }
    }

    /// Every mesh as the file has it, or `None` while the model is loading.
    pub(crate) fn wholes(&self) -> Option<impl Iterator<Item = (Entity, &Whole)>> {
        let parts = self.parts.as_ref()?;
        Some(parts.meshes.iter().map(|(mesh, ..)| *mesh).zip(&parts.wholes))
    }

    /// Of one mesh, on its only level.
    #[cfg(test)]
    pub(crate) fn of_mesh(mesh: Entity) -> Self {
        let mut model = Self::of_height(0.1);
        model.parts.iter_mut().for_each(|parts| parts.meshes.push((mesh, vec![true], false)));
        model
    }

    #[cfg(test)]
    pub(crate) fn of_height(height: f32) -> Self {
        let (center, radius) = (Vec3::ZERO, 1.0);
        let (meshes, wholes) = (Vec::new(), Vec::new());
        let parts =
            Parts { meshes, wholes, opened: false, center, radius, level: None, ready: None, drawn: u8::MAX, height };
        Self { file: Handle::default(), lods: Vec::new(), parts: Some(parts) }
    }
}

/// On every mesh of a model with detail levels, so that each pass can pick those of its own level.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Detail {
    /// A bit for each level that shows this mesh.
    levels: u8,
    /// The level the camera sees, and the coarsest there is.
    seen: usize,
    last: usize,
    /// As small as a person or smaller.
    small: bool,
    /// The coarsest level is made for things a few pixels tall.
    speck: bool,
    /// Whether lamps draw its shadow.
    by_lamp: bool,
}

/// A lamp draws its shadows in up to six directions, so a part of a ship costs six times its triangles. Parts with
/// more than this cast none by lamplight.
const HEAVY: usize = 5_000;
/// The same for what every detail level shares: the insides of hulls and houses, floors and ceilings. Without them a lamp
/// shines through the floor above it.
const HEAVY_WALLS: usize = 20_000;
/// Metres from the middle to the farthest corner. A person has about 1.1.
const SMALL: f32 = 2.0;
/// A level only drawn below this share of the picture's height is a speck.
const SPECK: f32 = 0.05;

/// How many of the coarsest detail levels small things do without, to measure what those save.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct WithoutCoarsest(pub usize);

/// Used in place of the first limits (`min_screen_height`) of small things, to compare with other choices of levels. A
/// level whose limit is infinite is never seen.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct OtherLimits(pub &'static [f32]);

/// How many times larger than its file says a man may still be when a level coarser than the first ones begins.
/// Side by side at 1440 lines nobody sees it, and a huge battle takes 3 ms less.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct CoarserMen(pub f32);

impl Default for CoarserMen {
    fn default() -> Self {
        Self(1.4)
    }
}

/// Shadow maps that nothing is drawn into, one bit each, the nearest first. Only to measure what they cost.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct WithoutMaps(pub u8);

/// Ways to draw less into the shadow maps. All off until they are measured on a real graphics card.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct LessInShadows {
    /// Leaves a mesh out of each map in which its shadow can't reach anything the camera sees with that map.
    pub only_where_seen: bool,
    /// People who are too far away for their finest level cast the coarsest one's shadow, also into the near map.
    pub light_people: bool,
    /// Leaves out what is smaller than about three dots of the map.
    pub no_crumbs: bool,
}

/// The part of the view that one shadow map is for: planes that point inwards, `(normal, distance)`.
pub(crate) struct Slice([(Vec3, f32); 6]);

impl Slice {
    pub(crate) fn new(eye: &GlobalTransform, lens: &PerspectiveProjection, from: f32, to: f32) -> Self {
        let up = (lens.fov / 2.0).tan();
        let (place, right, above, ahead) = (eye.translation(), eye.right(), eye.up(), eye.forward());
        let plane = |normal: Vec3, through: Vec3| (normal, -normal.dot(through));
        let side = |across: Vec3, slope: f32| plane((ahead * slope + across).normalize(), place);
        Self([
            plane(*ahead, place + ahead * from),
            plane(-*ahead, place + ahead * to),
            side(*right, up * lens.aspect_ratio),
            side(-*right, up * lens.aspect_ratio),
            side(*above, up),
            side(-*above, up),
        ])
    }

    /// Whether the shadow of a ball may fall into it. Can say yes too often, never no.
    pub(crate) fn reached(&self, middle: Vec3, radius: f32, light: Vec3) -> bool {
        self.0.iter().all(|(normal, distance)| normal.dot(middle) + distance > -radius || normal.dot(light) > 0.0)
    }
}

/// The detail level for a shadow map that covers `reach` metres. Never finer than what is `seen`: that would only cost.
/// For ships, the map for close-ups has to match the outline exactly. Further away the coarsest does.
fn shadow_level(
    quality: Quality,
    reach: f32,
    (small, speck, light): (bool, bool, bool),
    seen: usize,
    last: usize,
) -> usize {
    if small {
        // Each person counts in every map, and looks the same: compared at arm's length and at 3 m. A speck is too
        // coarse for the map around the camera, where a dot of shadow is about a centimetre.
        let near = if speck && reach <= 20.0 && !(light && seen > 0) { last - 1 } else { last };
        return (if reach <= 3.0 { 1 } else { near }).max(seen).min(last);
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
        Some(self.parts.as_ref()?.meshes.iter().filter(|(_, shown, _)| shown[0]).map(|(mesh, ..)| *mesh))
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
        app.add_plugins((crate::walls::plugin, crate::skins::plugin))
            .init_resource::<SceneStatus>()
            .init_resource::<Arrivals>()
            .add_observer(find_parts)
            .init_resource::<CameraCut>()
            .init_resource::<WithoutCoarsest>()
            .init_resource::<OtherLimits>()
            .init_resource::<CoarserMen>()
            .init_resource::<WithoutMaps>()
            .init_resource::<LessInShadows>()
            .add_systems(PreUpdate, (add_scenes, check_status))
            .add_systems(Update, (rest, holes::open, choose_levels).chain().after(SceneSet::Draw))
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
    (mut status, mut arrivals): (ResMut<SceneStatus>, ResMut<Arrivals>),
) {
    for (entity, model) in &waiting {
        let Some(file) = files.get(&model.file) else { continue };
        match file.scenes.first() {
            Some(scene) => {
                commands.entity(entity).insert(WorldAssetRoot(scene.clone()));
            }
            None => {
                let path = assets.get_path(&model.file).map(|p| p.to_string()).unwrap_or_default();
                arrivals.fail(&mut status, format!("{path} contains no scene"));
                give_up(&mut commands, entity);
            }
        }
    }
}

pub(crate) fn check_status(
    mut commands: Commands,
    models: Query<(Entity, &Model, Has<Late>)>,
    assets: Res<AssetServer>,
    mut failures: MessageReader<UntypedAssetLoadFailedEvent>,
    mut status: ResMut<SceneStatus>,
    mut arrivals: ResMut<Arrivals>,
) {
    if matches!(*status, SceneStatus::Failed(_)) {
        return;
    }
    arrivals.begun |= *status == SceneStatus::Ready;
    // Any file at all: Bevy only logs a missing texture and draws the model without it.
    for failure in failures.read() {
        arrivals.fail(&mut status, format!("{}: {}", failure.path, failure.error));
        if !arrivals.begun {
            return;
        }
    }
    let (mut now, mut waiting) = (SceneStatus::Ready, false);
    for (entity, model, late) in &models {
        let problem = match assets.get_recursive_dependency_load_state(&model.file) {
            Some(RecursiveDependencyLoadState::Failed(error)) => Some(error.to_string()),
            None => Some("Bevy refused a model's path. Use `eng_bevy::bevy_plugins()`".into()),
            _ => None,
        };
        match problem {
            Some(problem) if late && arrivals.begun => {
                arrivals.fail(&mut status, problem);
                give_up(&mut commands, entity);
                continue;
            }
            Some(problem) => {
                now = SceneStatus::Failed(problem);
                break;
            }
            None => {}
        }
        if model.parts.is_none() || !assets.is_loaded_with_dependencies(&model.file) {
            if late {
                waiting = true;
            } else {
                now = SceneStatus::Loading;
            }
        } else if late {
            commands.entity(entity).remove::<Late>();
        }
    }
    status.set_if_neq(now);
    arrivals.waiting = waiting;
}

/// Runs once per model, when its entities exist.
#[allow(clippy::type_complexity)]
fn find_parts(
    ready: On<WorldInstanceReady>,
    mut models: Query<&mut Model>,
    nodes: Query<(Option<&Name>, &Transform, Option<&Children>, Option<&Aabb>, Option<&Mesh3d>)>,
    shapes: Res<Assets<Mesh>>,
    (mut status, mut arrivals): (ResMut<SceneStatus>, ResMut<Arrivals>),
    assets: Res<AssetServer>,
    mut commands: Commands,
) {
    let Ok(mut model) = models.get_mut(ready.entity) else { return };
    let levels = model.lods.len();
    let mut found: Vec<Vec<bool>> = model.lods.iter().map(|lod| vec![false; lod.nodes.len()]).collect();
    let (mut meshes, mut wholes) = (Vec::new(), Vec::new());
    let mut boxes = Vec::new();
    let mut todo: Vec<(Entity, Transform, Vec<bool>, Option<usize>)> = nodes
        .get(ready.entity)
        .ok()
        .and_then(|(_, _, children, _, _)| children)
        .into_iter()
        .flatten()
        .map(|&child| (child, Transform::IDENTITY, vec![levels == 0; levels.max(1)], None))
        .collect();
    while let Some((entity, parent, mut shown, mut under)) = todo.pop() {
        let Ok((name, local, children, bounds, mesh)) = nodes.get(entity) else { continue };
        under = under.or_else(|| hidden_level(name?)).filter(|&level| level < levels);
        for (level, lod) in model.lods.iter().enumerate() {
            if let Some(name) = name
                && let Some(i) = lod.nodes.iter().position(|n| n == name.as_str())
            {
                found[level][i] = true;
                shown[level] = true;
            }
        }
        let place = parent * *local;
        if let Some(mesh) = mesh {
            let corners =
                shapes.get(&mesh.0).map_or(0, |mesh| mesh.indices().map_or(mesh.count_vertices(), |i| i.len()));
            let whole = Whole::new(mesh.0.clone(), &shown, under);
            meshes.push((entity, shown.clone(), lamplit(whole.levels(), corners / 3)));
            wholes.push(whole);
            if let Some(bounds) = bounds {
                let corner = |sign: Vec3| place * (Vec3::from(bounds.center) + Vec3::from(bounds.half_extents) * sign);
                boxes.extend((0..8).map(|i| {
                    corner(Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) * 2.0 - Vec3::ONE)
                }));
            }
        }
        todo.extend(children.into_iter().flatten().map(|&child| (child, place, shown.clone(), under)));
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
        arrivals.fail(&mut status, format!("{file} {what}"));
        give_up(&mut commands, ready.entity);
        return;
    }
    let (low, high) =
        boxes.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &corner| (low.min(corner), high.max(corner)));
    let (center, radius) =
        if boxes.is_empty() { (Vec3::ZERO, 1.0) } else { ((low + high) / 2.0, (high - low).length() / 2.0) };
    model.parts = Some(Parts {
        meshes,
        wholes,
        opened: false,
        center,
        radius,
        level: None,
        ready: None,
        drawn: u8::MAX,
        height: f32::INFINITY,
    });
}

/// A person has about ninety meshes for all his detail levels, and Bevy keeps every one of them up to date in every
/// picture. Those that nothing draws, and all of a hidden person's, are put aside until [`choose_levels`] wants them.
#[allow(clippy::type_complexity)]
fn rest(
    mut commands: Commands,
    crowd: Res<Crowd>,
    idle: Query<(Entity, Ref<Visibility>), (With<Detail>, With<SkinnedMesh>)>,
    resting: Query<Entity, (With<Detail>, With<Disabled>)>,
) {
    if *crowd == Crowd::AllUpToDate {
        for mesh in &resting {
            commands.entity(mesh).remove::<Disabled>();
        }
        return;
    }
    for (mesh, visibility) in &idle {
        // One picture later, or the graphics card would never hear that it is hidden.
        if *visibility == Visibility::Hidden && !visibility.is_changed() {
            commands.entity(mesh).insert(Disabled);
        }
    }
}

#[allow(clippy::type_complexity)]
fn choose_levels(
    (camera, places): (Query<(&Transform, &Projection), With<SceneCamera>>, TransformHelper),
    // What stands in for a late one is drawn until all its files are there.
    mut models: Query<(Entity, &mut Model, Option<&ChildOf>), Without<Late>>,
    placed: Query<&Visibility, With<Thing>>,
    (mut cut, crowd): (ResMut<CameraCut>, Res<Crowd>),
    (suns, lamps): (Query<(&CascadeShadowConfig, &DirectionalLight)>, Query<&PointLight>),
    (look, without, other, less, sooner): (
        Option<Res<Look>>,
        Res<WithoutCoarsest>,
        Res<OtherLimits>,
        Res<LessInShadows>,
        Res<CoarserMen>,
    ),
    mut commands: Commands,
) {
    let _time = crate::stats::time(1);
    let quality = look.map(|look| look.quality).unwrap_or_default();
    let Ok((eye, projection)) = camera.single() else { return };
    let fov = if let Projection::Perspective(lens) = projection { lens.fov } else { 1.0 };
    let cut = std::mem::take(&mut cut.0);
    let lamps = lamps.iter().any(|lamp| lamp.shadow_maps_enabled);
    let all = matches!(*crowd, Crowd::HiddenUpToDate | Crowd::AllUpToDate);
    for (entity, mut model, above) in &mut models {
        let Model { lods, parts: Some(parts), .. } = &mut *model else { continue };
        // Whoever placed him has hidden him, so he needs no level until he is seen again, and then the right one at once.
        if !all && above.and_then(|above| placed.get(above.parent()).ok()).is_some_and(|v| *v == Visibility::Hidden) {
            if parts.drawn != 0 {
                (parts.level, parts.ready, parts.drawn) = (None, None, 0);
                for (mesh, _, by_lamp) in &parts.meshes {
                    let none = Detail { levels: 0, seen: 0, last: 0, small: true, speck: true, by_lamp: *by_lamp };
                    commands.entity(*mesh).insert((Visibility::Hidden, none));
                }
            }
            continue;
        }
        let Ok(place) = places.compute_global_transform(entity) else { continue };
        let distance = place.transform_point(parts.center).distance(eye.translation);
        let radius = parts.radius * place.scale().max_element();
        let small = radius < SMALL;
        let height = screen_height(radius, distance, fov);
        parts.height = height;
        let mut limits: Vec<f32> = lods.iter().map(|lod| lod.min_screen_height).collect();
        if small {
            limits.iter_mut().zip(other.0).for_each(|(limit, other)| *limit = *other);
            limits.truncate(limits.len().saturating_sub(without.0).max(1));
            // Only people have that many.
            if limits.len() > 5 {
                limits.iter_mut().filter(|limit| **limit < 0.45).for_each(|limit| *limit *= sooner.0);
                if *crowd == Crowd::FarStandStill && far(eye.translation, place.translation()) {
                    limits.iter_mut().rev().skip(1).for_each(|limit| *limit = f32::INFINITY);
                }
            }
        }
        let now = parts.level.filter(|_| !cut);
        let wanted = choose(&limits, height, now);
        let level = change(now, parts.ready.replace(wanted), wanted);
        let last = limits.len().saturating_sub(1);
        // The coarsest level has no limit of its own. It starts where the one before ends.
        let speck = last > 0 && limits[last - 1] < SPECK;
        let drawn = [level, wanted].into_iter().fold(0, |drawn, seen| {
            let shadows = suns
                .iter()
                .filter(|(_, sun)| sun.shadow_maps_enabled)
                .flat_map(|(maps, _)| &maps.bounds)
                .map(|&reach| shadow_level(quality, reach, (small, speck, less.light_people), seen, last));
            shadows.fold(drawn | 1 << seen, |drawn, level| drawn | 1 << level)
        }) | (lamps as u8) << last;
        if parts.level != Some(level) || parts.drawn != drawn {
            commands.entity(entity).insert(Visibility::Inherited);
            (parts.level, parts.drawn) = (Some(level), drawn);
            for (mesh, shown, by_lamp) in &parts.meshes {
                let levels = shown.iter().enumerate().fold(0, |bits, (level, shown)| bits | (*shown as u8) << level);
                let now = if levels & drawn != 0 { Visibility::Inherited } else { Visibility::Hidden };
                let mut mesh = commands.entity(*mesh);
                mesh.insert((now, Detail { levels, seen: level, last, small, speck, by_lamp: *by_lamp }));
                if now == Visibility::Inherited {
                    // Its place may be old.
                    mesh.remove::<Disabled>().entry::<Transform>().and_modify(|mut place| place.set_changed());
                }
            }
        }
    }
}

/// Every level that any pass needs is visible as far as Bevy knows. This leaves each pass only its own.
pub(crate) fn pick_levels(
    details: Query<&Detail>,
    (look, without, less): (Option<Res<Look>>, Res<WithoutMaps>, Res<LessInShadows>),
    mut cameras: Query<&mut VisibleEntities>,
    eyes: Query<(&GlobalTransform, &Projection)>,
    bodies: Query<(&GlobalTransform, &Aabb, Has<SkinnedMesh>), Without<NoFrustumCulling>>,
    mut suns: Query<(&CascadeShadowConfig, &GlobalTransform, &Cascades, &mut CascadesVisibleEntities)>,
    mut lamps: Query<&mut CubemapVisibleEntities>,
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
    // A lamp's shadows are soft and near.
    for side in lamps.iter_mut().flat_map(|sides| sides.into_inner().iter_mut()) {
        side.entities.retain(|mesh| {
            details.get(*mesh).map_or(true, |detail| detail.by_lamp && detail.levels & 1 << detail.last != 0)
        });
    }
    for (maps, sun, cascades, mut casters) in &mut suns {
        for (&eye, view) in &mut casters.entities {
            // A map for close-ups comes before the others and isn't counted.
            let others = maps.bounds.iter().filter(|&&reach| reach <= 3.0).count();
            for (i, (meshes, &reach)) in view.iter_mut().zip(&maps.bounds).enumerate() {
                if i.checked_sub(others).is_some_and(|i| without.0 & 1 << i != 0) {
                    meshes.entities.clear();
                }
                let slice = match eyes.get(eye) {
                    Ok((eye, Projection::Perspective(lens))) if less.only_where_seen => {
                        let before = i.checked_sub(1).map(|i| maps.bounds[i] * (1.0 - maps.overlap_proportion));
                        Some(Slice::new(eye, lens, before.unwrap_or(maps.minimum_distance), reach))
                    }
                    _ => None,
                };
                let dot = cascades.cascades.get(&eye).and_then(|maps| maps.get(i)).map_or(0.0, |map| map.texel_size);
                let crumb = if less.no_crumbs { dot * 1.5 } else { 0.0 };
                meshes.entities.retain(|mesh| {
                    if (slice.is_some() || crumb > 0.0)
                        && let Ok((place, bounds, moves)) = bodies.get(*mesh)
                    {
                        let radius = place.radius_vec3a(bounds.half_extents);
                        // Soft edges reach a few dots further, and an arm further than its body at rest.
                        let margin = dot * 8.0 + if moves { 1.0 } else { 0.1 };
                        let middle = place.transform_point(bounds.center.into());
                        let reached = |slice: &Slice| slice.reached(middle, radius + margin, *sun.forward());
                        if radius < crumb || !slice.as_ref().is_none_or(reached) {
                            return false;
                        }
                    }
                    belongs(*mesh, &|detail| {
                        let kind = (detail.small, detail.speck, less.light_people);
                        shadow_level(quality, reach, kind, detail.seen, detail.last)
                    })
                });
            }
        }
    }
}

/// How much of the picture's height a ball covers, where 1 is all of it.
fn screen_height(radius: f32, distance: f32, fov: f32) -> f32 {
    if distance <= radius { f32::INFINITY } else { radius / (distance * (fov / 2.0).tan()) }
}

/// The level to draw now. A new one waits for one picture in which it is only kept up to date: where a moving person's
/// mesh was before, Bevy knows from the second picture on. In the first it takes the bones of any other mesh for his,
/// and smoothing over frames then leaves dark lines round him. After a cut there is nothing to smooth.
fn change(now: Option<usize>, ready: Option<usize>, wanted: usize) -> usize {
    now.filter(|_| ready != Some(wanted)).unwrap_or(wanted)
}

/// Whether a mesh casts shadows by lamplight.
fn lamplit(shown: &[bool], triangles: usize) -> bool {
    let shared = shown.len() > 1 && !shown.contains(&false);
    triangles <= if shared { HEAVY_WALLS } else { HEAVY }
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
    fn nothing_waits_for_the_model_of_what_came_while_it_runs() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Gltf>();
        app.init_resource::<SceneStatus>().init_resource::<Arrivals>().add_systems(Update, check_status);
        let empty = Gltf {
            scenes: vec![],
            named_scenes: default(),
            meshes: vec![],
            named_meshes: default(),
            materials: vec![],
            named_materials: default(),
            nodes: vec![],
            named_nodes: default(),
            skins: vec![],
            named_skins: default(),
            default_scene: None,
            animations: vec![],
            named_animations: default(),
            source: None,
        };
        let file = app.world().resource::<AssetServer>().add(empty);
        let came = app.world_mut().spawn((Model { file: file.clone(), lods: vec![], parts: None }, Late)).id();
        let now = |app: &mut App| {
            app.update();
            let late = app.world().entity(came).contains::<Late>();
            (app.world().resource::<SceneStatus>().clone(), app.world().resource::<Arrivals>().waiting, late)
        };
        assert_eq!(now(&mut app), (SceneStatus::Ready, true, true));
        let own = app.world_mut().spawn(Model { file, lods: vec![], parts: None }).id();
        assert_eq!(now(&mut app).0, SceneStatus::Loading, "one that was there from the beginning");
        for model in [own, came] {
            let parts = Parts {
                meshes: vec![],
                wholes: vec![],
                opened: true,
                center: Vec3::ZERO,
                radius: 1.0,
                level: None,
                ready: None,
                drawn: 0,
                height: 0.0,
            };
            app.world_mut().get_mut::<Model>(model).unwrap().parts = Some(parts);
        }
        assert_eq!(now(&mut app), (SceneStatus::Ready, false, false));
    }

    /// One bad file mustn't end a game that is running.
    #[test]
    fn a_model_that_comes_late_and_cant_be_read_only_leaves_its_stand_in() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Gltf>();
        app.init_resource::<SceneStatus>().init_resource::<Arrivals>().add_systems(Update, check_status);
        app.update();
        assert_eq!(*app.world().resource::<SceneStatus>(), SceneStatus::Ready);
        let file = app.world().resource::<AssetServer>().load("no-such-file.glb");
        app.world_mut().spawn((Model { file, lods: vec![], parts: None }, Late));
        for _ in 0..200 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let world = app.world_mut();
        assert_eq!(*world.resource::<SceneStatus>(), SceneStatus::Ready);
        let arrivals = world.resource::<Arrivals>();
        assert!(!arrivals.waiting && arrivals.problem.as_ref().unwrap().contains("no-such-file"));
        assert_eq!(world.query::<&Model>().iter(world).count(), 0);
    }

    #[test]
    fn a_new_level_is_up_to_date_for_a_picture_before_it_is_drawn() {
        assert_eq!(change(Some(1), Some(1), 1), 1);
        assert_eq!(change(Some(1), Some(1), 2), 1);
        assert_eq!(change(Some(1), Some(2), 2), 2);
        // The first picture, or one after a cut.
        assert_eq!(change(None, None, 2), 2);
        assert_eq!(change(None, Some(1), 2), 2);
    }

    #[test]
    fn shadows_use_coarser_levels_but_never_finer_ones_than_seen() {
        let level = |reach, seen| shadow_level(Quality::Medium, reach, (false, false, false), seen, 2);
        assert_eq!([2.0, 20.0, 71.0, 250.0].map(|reach| level(reach, 0)), [0, 1, 1, 2]);
        assert_eq!([2.0, 20.0, 71.0, 250.0].map(|reach| level(reach, 2)), [2, 2, 2, 2]);
        // The camera going from the finest level to the next changes no shadow but a close-up's.
        assert_eq!([20.0, 71.0, 250.0].map(|reach| level(reach, 0)), [20.0, 71.0, 250.0].map(|reach| level(reach, 1)));
        assert_eq!(shadow_level(Quality::Low, 150.0, (false, false, false), 0, 2), 2);
        assert_eq!(shadow_level(Quality::Medium, 250.0, (false, false, false), 0, 0), 0, "a model without levels");
    }

    #[test]
    fn lamps_leave_out_heavy_parts_but_no_walls() {
        assert!(lamplit(&[false, false, true], HEAVY) && lamplit(&[true], 12), "a model without levels too");
        assert!(!lamplit(&[false, false, true], HEAVY + 1) && lamplit(&[true, true, true], HEAVY + 1), "walls");
    }

    #[test]
    fn people_cast_the_shadows_of_coarser_levels() {
        for quality in [Quality::Low, Quality::Medium] {
            let level = |reach| shadow_level(quality, reach, (true, false, false), 0, 2);
            assert_eq!([2.0, 20.0, 71.0, 250.0].map(level), [1, 2, 2, 2]);
            let with_speck = |reach| shadow_level(quality, reach, (true, true, false), 0, 3);
            assert_eq!([2.0, 14.0, 53.0, 250.0].map(with_speck), [1, 2, 3, 3]);
        }
        assert_eq!(shadow_level(Quality::Medium, 2.0, (true, false, false), 0, 0), 0, "a model without levels");
    }

    #[test]
    fn a_shadow_map_only_holds_what_can_cast_into_its_part_of_the_view() {
        let lens = PerspectiveProjection { fov: 1.0, aspect_ratio: 1.6, ..default() };
        // Looks along -z.
        let far = Slice::new(&GlobalTransform::IDENTITY, &lens, 40.0, 200.0);
        let (steep, low) = (Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, -0.1, -1.0).normalize());
        assert!(!far.reached(Vec3::new(0.0, 0.0, -10.0), 1.0, steep), "a man near the camera, sun overhead");
        assert!(far.reached(Vec3::new(0.0, 0.0, -10.0), 1.0, low), "the same man, his long shadow points away");
        assert!(far.reached(Vec3::new(0.0, 0.0, -60.0), 1.0, steep));
        assert!(far.reached(Vec3::new(0.0, 500.0, -60.0), 1.0, steep), "high above the view");
        assert!(!far.reached(Vec3::new(0.0, -500.0, -60.0), 1.0, steep), "under it");
        assert!(!far.reached(Vec3::new(300.0, 0.0, -60.0), 1.0, steep), "beside it");
        assert!(!far.reached(Vec3::new(0.0, 0.0, -250.0), 1.0, steep), "behind it");
    }

    /// In the same picture in which he comes into sight, he has the level for where he is by then.
    #[test]
    fn nothing_of_a_hidden_man_is_kept_up_to_date_until_he_is_seen_again() {
        let mut world = World::new();
        world.init_resource::<CameraCut>();
        world.init_resource::<Crowd>();
        world.init_resource::<WithoutCoarsest>();
        world.init_resource::<OtherLimits>();
        world.init_resource::<CoarserMen>();
        world.init_resource::<LessInShadows>();
        let eye = world.spawn((SceneCamera, Transform::from_xyz(0.0, 0.0, 3.0), Projection::default())).id();
        let place = world.spawn((Thing::Character("man".into()), Transform::default(), Visibility::Hidden)).id();
        let meshes =
            [0; 3].map(|_| world.spawn((Transform::default(), Visibility::default(), SkinnedMesh::default())).id());
        let mut model = Model::of_height(1.0);
        model.lods = [0.2, 0.02, 0.0].map(|min_screen_height| Lod { nodes: Vec::new(), min_screen_height }).into();
        let own = |level: usize| (0..3).map(|i| i == level).collect();
        model.parts.as_mut().unwrap().meshes = (0..3).map(|level| (meshes[level], own(level), true)).collect();
        world.spawn((model, Transform::default(), Visibility::Hidden, ChildOf(place)));
        let mut schedule = Schedule::default();
        schedule.add_systems((rest, choose_levels).chain());
        // Which meshes are kept up to date after some pictures.
        let mut kept = |shown: Visibility, eye_at: f32, pictures: usize| {
            world.entity_mut(place).insert(shown);
            world.entity_mut(eye).insert(Transform::from_xyz(0.0, 0.0, eye_at));
            for _ in 0..pictures {
                schedule.run(&mut world);
            }
            meshes.map(|mesh| world.get::<Disabled>(mesh).is_none())
        };
        assert_eq!(kept(Visibility::Hidden, 3.0, 3), [false; 3], "never seen yet");
        assert!(kept(Visibility::Inherited, 3.0, 1)[0]);
        assert_eq!(kept(Visibility::Hidden, 3.0, 3), [false; 3]);
        assert_eq!(kept(Visibility::Inherited, 1000.0, 1), [false, false, true], "far away by now");
    }

    #[test]
    fn a_ball_that_fills_the_picture() {
        assert!((screen_height(1.0, 1.0 / 0.5f32.tan(), 1.0) - 1.0).abs() < 1e-6);
        assert_eq!(screen_height(2.0, 1.0, 1.0), f32::INFINITY);
    }
}
