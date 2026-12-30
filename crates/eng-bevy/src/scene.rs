//! Turns a scenario and its [`Frame`]s into Bevy entities: models, or collision shapes without one.

use crate::{
    character::Person,
    models::{Late, Model, SceneStatus, Slice},
    shapes,
    walls::{self, Hides, Hulls},
};
use bevy::ecs::system::SystemParam;
use bevy::image::{CompressedImageFormatSupport, CompressedImageFormats};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use eng_assets::AssetManifest;
use eng_core::{DQuat, DVec3, Pose};
use eng_ocean::SeaState;
use eng_physics::{Layer, Shape};
use eng_sim::{Born, Change, Follow, Frame, Name, Object, Paint, Scenario, SimApi, Since};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// What doesn't change while a scenario plays. Insert it before the app starts.
#[derive(Resource)]
pub struct SceneData {
    pub scenario: Scenario,
    /// Its file.
    path: PathBuf,
    /// `None` for a scene on land.
    pub sea: Option<SeaState>,
    /// Manifests by object name.
    pub models: HashMap<String, AssetManifest>,
    /// The manifest files of `models`, also by object name. Without those in `stand_ins`.
    files: HashMap<String, PathBuf>,
    /// Objects whose model file is missing, drawn as their collision shape instead.
    pub stand_ins: Vec<String>,
}

impl SceneData {
    /// `path` is the scenario file `sim` was loaded from. Models are found beside it. A missing model file
    /// is an error, unless `allow_stand_ins`.
    pub fn new(sim: &impl SimApi, path: &Path, allow_stand_ins: bool) -> Result<Self, String> {
        let scenario = sim.scenario().clone();
        let (mut models, mut files, mut stand_ins) = (HashMap::default(), HashMap::default(), Vec::new());
        for camera in &scenario.cameras {
            if let Follow::FollowPosition(name) | Follow::FollowPose(name) = &camera.follow
                && !scenario.objects.iter().any(|o| o.name == *name)
            {
                return Err(format!("camera `{}` follows `{name}`, which doesn't exist", camera.name));
            }
        }
        let objects = scenario.objects.iter().map(|object| (&object.name, &object.model));
        let people = scenario.characters.iter().map(|person| (&person.name, &person.model));
        for (thing, model) in objects.chain(people) {
            if let (Some(name), Some(manifest)) = (model, sim.model(thing)) {
                let manifest_file = Scenario::beside(path, format!("{name}.model.ron"));
                let file = Scenario::beside(&manifest_file, &manifest.gltf_path);
                if file.is_file() {
                    files.insert(thing.clone(), manifest_file);
                } else if allow_stand_ins {
                    stand_ins.push(thing.clone());
                } else {
                    // People who downloaded this can't do anything with an option.
                    let help = if cfg!(feature = "dev") {
                        "`--stand-ins` draws its collision shape"
                    } else {
                        "Please unpack the download again, with everything in it"
                    };
                    return Err(format!("the model of `{thing}` is missing: {}. {help}", file.display()));
                }
                models.insert(thing.clone(), manifest.clone());
            }
        }
        Ok(Self { scenario, path: path.to_owned(), sea: sim.sea().cloned(), models, files, stand_ins })
    }

    fn manifest_file(&self, model: &str) -> PathBuf {
        Scenario::beside(&self.path, format!("{model}.model.ron"))
    }

    pub(crate) fn report_stand_ins(&self) {
        if !self.stand_ins.is_empty() {
            println!("drawn as collision shapes, model missing: {}", self.stand_ins.join(", "));
        }
    }
}

/// The moment being drawn. Whoever owns the simulation replaces it.
#[derive(Resource, Default)]
pub struct CurrentFrame(pub Frame);

/// Something a projectile hit, in the space of the object it hit.
#[derive(Clone, Debug)]
pub struct Hit {
    pub time: f64,
    pub object: String,
    pub point: DVec3,
    pub normal: DVec3,
    /// The way the projectile flew, with length 1.
    pub path: DVec3,
    /// Of the projectile.
    pub radius: f64,
}

/// Every hit so far, oldest first. Effects can remember how many they have already shown.
#[derive(Resource, Clone, Debug, Default)]
pub struct Hits(pub Vec<Hit>);

/// World position of Bevy's (0, 0, 0). Bevy works in `f32`, so this stays within a kilometre of the
/// camera. It moves in whole kilometres and therefore rarely, which keeps shadow edges still.
#[derive(Resource, Default)]
pub struct Origin(pub DVec3);

const ORIGIN_STEP: f64 = 1000.0;

/// Where the camera is and which way it looks, in the world.
#[derive(Resource, Reflect, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[reflect(Resource)]
pub struct Eye {
    pub position: DVec3,
    pub rotation: DQuat,
    pub fov_deg: f64,
}

impl Default for Eye {
    fn default() -> Self {
        Self { position: DVec3::ZERO, rotation: DQuat::IDENTITY, fov_deg: 50.0 }
    }
}

/// What [`Eye`] follows. Without this resource, whoever moves `Eye` has full control.
#[derive(Resource, Reflect, Clone, Debug, PartialEq)]
#[reflect(Resource)]
pub struct ActiveCamera(pub String);

/// Marks the Bevy camera that shows what [`Eye`] sees.
#[derive(Component)]
pub struct SceneCamera;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SceneSet {
    /// Moves [`Eye`], the camera and [`Origin`].
    Camera,
    /// Places everything else relative to [`Origin`].
    Draw,
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CurrentFrame>()
            .init_resource::<Hits>()
            .init_resource::<Crowd>()
            .init_resource::<Origin>()
            .init_resource::<Eye>()
            .init_resource::<Balls>()
            .configure_sets(Update, (SceneSet::Camera, SceneSet::Draw).chain())
            .add_systems(PreStartup, |mut commands: Commands| commands.init_resource::<Plain>())
            .add_systems(Startup, spawn_scene.run_if(resource_exists::<SceneData>))
            .add_systems(
                Update,
                (come_and_go, relieve)
                    .run_if(resource_exists::<SceneData>)
                    .after(SceneSet::Camera)
                    .before(SceneSet::Draw),
            )
            .add_systems(
                Update,
                (
                    (follow.run_if(resource_exists::<SceneData>), place_camera).chain().in_set(SceneSet::Camera),
                    (place_things, place_balls).in_set(SceneSet::Draw),
                ),
            );
    }
}

/// World position to Bevy position.
pub fn to_render(world: DVec3, origin: &Origin) -> Vec3 {
    (world - origin.0).as_vec3()
}

/// Which part of the scenario an entity shows.
#[derive(Component)]
pub(crate) enum Thing {
    Object(String),
    Character(String),
}

#[cfg(any(test, feature = "dev"))]
impl Thing {
    pub(crate) fn name(&self) -> &str {
        let (Thing::Object(name) | Thing::Character(name)) = self;
        name
    }
}

/// The balls that are drawn.
#[derive(Resource, Default)]
struct Balls(HashMap<u64, Entity>);

/// What things without a model are drawn with.
#[derive(Resource)]
struct Plain {
    hull: Handle<StandardMaterial>,
    prop: Handle<StandardMaterial>,
    person: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    ball: Handle<Mesh>,
}

impl FromWorld for Plain {
    fn from_world(world: &mut World) -> Self {
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let mut paint = |r, g, b| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(r, g, b),
                perceptual_roughness: 0.85,
                ..default()
            })
        };
        let (hull, prop, person) = (paint(0.62, 0.47, 0.32), paint(0.75, 0.6, 0.4), paint(0.8, 0.3, 0.25));
        let iron = paint(0.08, 0.08, 0.09);
        Self { hull, prop, person, iron, ball: world.resource_mut::<Assets<Mesh>>().add(Sphere::new(1.0)) }
    }
}

/// Drawn until the [`Late`] model beside it can be.
#[derive(Component)]
struct StandsIn;

/// Puts things and people into the scene.
#[derive(SystemParam)]
struct Painter<'w, 's> {
    commands: Commands<'w, 's>,
    assets: Res<'w, AssetServer>,
    textures: Option<Res<'w, CompressedImageFormatSupport>>,
    plain: Res<'w, Plain>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

impl Painter<'_, '_> {
    /// PCs read BC textures and Macs ASTC. Without graphics, as in tests, it doesn't matter.
    fn gltf(&self, file: &Path, manifest: &AssetManifest) -> PathBuf {
        let bc = self.textures.as_ref().is_none_or(|t| t.0.contains(CompressedImageFormats::BC));
        Scenario::beside(file, manifest.gltf_for(bc))
    }

    /// `model` is its manifest and where that lies, if it can be drawn. Nothing waits for one that is `late`.
    fn object(&mut self, object: &Object, model: Option<(&AssetManifest, &Path)>, late: bool) -> Entity {
        let thing = (Thing::Object(object.name.clone()), Transform::default(), Visibility::default());
        let thing = self.commands.spawn(thing).id();
        if let Some((manifest, file)) = model {
            let model = Model::load(&self.assets, &self.gltf(file, manifest), manifest.lods.clone());
            self.commands.spawn((model, ChildOf(thing))).insert_if(Late, || late);
        }
        thing
    }

    /// Draws the collision shape of an object, and returns what of it can't be drawn.
    fn shape(
        &mut self,
        object: &Object,
        manifest: Option<&AssetManifest>,
        thing: Entity,
    ) -> (Vec<Entity>, Vec<String>) {
        let shape = match &object.body.shape {
            Shape::FromModel => manifest.and_then(|m| m.colliders.as_ref()).unwrap_or(&Shape::FromModel),
            shape => shape,
        };
        let own = object.paint.map(|Paint { color: [r, g, b], roughness, metallic }| {
            let base_color = Color::srgb(r, g, b);
            self.materials.add(StandardMaterial { base_color, perceptual_roughness: roughness, metallic, ..default() })
        });
        let plain = if object.body.layer == Layer::Hull { &self.plain.hull } else { &self.plain.prop };
        let look = own.unwrap_or_else(|| plain.clone());
        let (parts, problems) = shapes::meshes(shape);
        let parts = parts.into_iter().map(|(mesh, at)| {
            let part = (Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(look.clone()), at, ChildOf(thing));
            self.commands.spawn(part).id()
        });
        let parts = parts.collect();
        (parts, problems.into_iter().map(|problem| format!("part of `{}`: {problem}", object.name)).collect())
    }

    fn person(&mut self, person: &eng_sim::Person, model: Option<(&AssetManifest, &Path)>, late: bool) -> Entity {
        let thing = (Thing::Character(person.name.clone()), Transform::default(), Visibility::default());
        let thing = self.commands.spawn(thing).id();
        if let Some((manifest, file)) = model {
            let model = Model::load_person(&self.assets, &self.gltf(file, manifest), manifest.lods.clone());
            let person = Person(person.name.clone());
            self.commands.spawn((model, person, ChildOf(thing))).insert_if(Late, || late);
        }
        thing
    }

    fn capsule(&mut self, person: &eng_sim::Person, thing: Entity) -> Entity {
        let body = person.value;
        let middle = (body.height - 2.0 * body.radius) as f32;
        let mesh = self.meshes.add(Capsule3d::new(body.radius as f32, middle));
        // A character's position is at the feet.
        let up = Transform::from_xyz(0.0, body.height as f32 / 2.0, 0.0);
        self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(self.plain.person.clone()), up, ChildOf(thing))).id()
    }

    /// Something that came while the scene ran. Nothing waits for its model.
    fn born(&mut self, data: &SceneData, born: &Born) -> Option<Entity> {
        let manifest = born.model.as_deref();
        let model = |model: &Option<String>| {
            let file = data.manifest_file(model.as_ref()?);
            Some((manifest?, file)).filter(|(manifest, file)| Scenario::beside(file, &manifest.gltf_path).is_file())
        };
        let (thing, stand_ins, drawn) = match &born.what {
            eng_sim::Thing::Object(object) => {
                let model = model(&object.model);
                let thing = self.object(object, model.as_ref().map(|(manifest, file)| (*manifest, &**file)), true);
                let (parts, problems) = self.shape(object, manifest, thing);
                problems.iter().for_each(|problem| warn!("{problem}"));
                (thing, parts, model.is_some())
            }
            eng_sim::Thing::Person(person) => {
                let model = model(&person.model);
                let thing = self.person(person, model.as_ref().map(|(manifest, file)| (*manifest, &**file)), true);
                (thing, vec![self.capsule(person, thing)], model.is_some())
            }
            // See `place_balls`.
            eng_sim::Thing::Ball => return None,
        };
        if drawn {
            for part in stand_ins {
                self.commands.entity(part).insert(StandsIn);
            }
        }
        Some(thing)
    }
}

fn spawn_scene(mut painter: Painter, data: Res<SceneData>, mut status: ResMut<SceneStatus>) {
    let SceneData { scenario, models, files, .. } = &*data;
    let model = |name: &String| Some((models.get(name)?, files.get(name)?.as_path()));
    for object in &scenario.objects {
        let drawn = model(&object.name);
        let thing = painter.object(object, drawn, false);
        if drawn.is_none() {
            let (_, problems) = painter.shape(object, models.get(&object.name), thing);
            if let Some(problem) = problems.into_iter().next_back() {
                *status = SceneStatus::Failed(problem);
            }
        }
    }
    for person in &scenario.characters {
        let drawn = model(&person.name);
        let thing = painter.person(person, drawn, false);
        if drawn.is_none() {
            painter.capsule(person, thing);
        }
    }
}

/// Draws what comes while the scene runs, and takes away what goes. What the scenario itself has is only hidden.
fn come_and_go(
    mut painter: Painter,
    (data, frame): (Res<SceneData>, Res<CurrentFrame>),
    mut read: Local<Option<u64>>,
    mut drawn: Local<HashMap<Name, (Entity, Arc<Born>)>>,
) {
    let come = |painter: &mut Painter, drawn: &mut HashMap<_, _>, born: &Arc<Born>| {
        if let Some(entity) = painter.born(&data, born) {
            drawn.insert(born.name, (entity, born.clone()));
        }
    };
    match frame.0.since(*read) {
        Since::Changes(changes) => {
            for change in changes {
                match change {
                    Change::Came(born) => come(&mut painter, &mut drawn, born),
                    Change::Went(name) => {
                        if let Some((entity, _)) = drawn.remove(name) {
                            painter.commands.entity(entity).despawn();
                        }
                    }
                }
            }
        }
        // Also after starting again, when another thing may have the same name.
        Since::All { there, .. } => {
            let there: HashMap<Name, &Arc<Born>> = there.iter().map(|born| (born.name, born)).collect();
            drawn.retain(|name, (entity, born)| {
                let same = there.get(name).is_some_and(|there| Arc::ptr_eq(there, born));
                if !same {
                    painter.commands.entity(*entity).despawn();
                }
                same
            });
            let mut new: Vec<_> = there.into_values().filter(|born| !drawn.contains_key(&born.name)).collect();
            new.sort_unstable_by_key(|born| born.name);
            new.into_iter().for_each(|born| come(&mut painter, &mut drawn, born));
        }
    }
    *read = Some(frame.0.step);
}

/// Takes away what stands in for a model in the picture in which that is first drawn.
fn relieve(
    mut commands: Commands,
    stand_ins: Query<(Entity, &ChildOf), With<StandsIn>>,
    things: Query<&Children>,
    models: Query<(&Model, Has<Late>)>,
) {
    for (stand_in, above) in &stand_ins {
        let beside = things.get(above.parent()).into_iter().flatten();
        if beside.filter_map(|child| models.get(*child).ok()).any(|(model, late)| !late && model.finest().is_some()) {
            commands.entity(stand_in).despawn();
        }
    }
}

fn follow(data: Res<SceneData>, frame: Res<CurrentFrame>, active: Option<Res<ActiveCamera>>, mut eye: ResMut<Eye>) {
    let Some(view) = active.and_then(|a| data.scenario.cameras.iter().find(|c| c.name == a.0)) else { return };
    let object = |name: &str| frame.0.objects.iter().find(|o| o.name == name).map(|o| o.value).unwrap_or_default();
    let (follow, view) = (&view.follow, view.view(frame.0.time));
    let base = match follow {
        Follow::World => Pose::IDENTITY,
        Follow::FollowPosition(name) => Pose { rotation: DQuat::IDENTITY, ..object(name) },
        Follow::FollowPose(name) => object(name),
    };
    let looking = Transform::default().looking_to((view.look_at - view.position).as_vec3(), Vec3::Y);
    *eye = Eye {
        position: base.point_to_world(view.position),
        rotation: base.rotation * looking.rotation.as_dquat(),
        fov_deg: view.fov_deg,
    };
}

fn place_camera(
    eye: Res<Eye>,
    mut origin: ResMut<Origin>,
    mut camera: Query<(&mut Transform, &mut Projection), With<SceneCamera>>,
) {
    let near = (eye.position / ORIGIN_STEP).round() * ORIGIN_STEP;
    // A little slack, so a camera halfway between two steps doesn't switch back and forth.
    if (eye.position - origin.0).abs().max_element() > ORIGIN_STEP * 0.6 {
        origin.0 = near;
    }
    for (mut transform, mut projection) in &mut camera {
        transform.translation = to_render(eye.position, &origin);
        transform.rotation = eye.rotation.as_quat();
        if let Projection::Perspective(lens) = &mut *projection {
            lens.fov = (eye.fov_deg as f32).to_radians();
        }
    }
}

/// Farther than anyone sees.
const HORIZON: f32 = 100_000.0;

/// Metres. A camera this near to the middle of someone's body or head would cut him open.
const INSIDE: f32 = 0.5;

/// Whether an eye is so near to someone that he would be drawn from within.
fn within(eye: Vec3, feet: Vec3, turned: Quat) -> bool {
    let up = turned * Vec3::Y;
    let nearest = feet + up * (eye - feet).dot(up).clamp(0.3, 1.65);
    eye.distance_squared(nearest) < INSIDE * INSIDE
}

/// Whether people that nobody sees cost anything.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum Crowd {
    #[default]
    OnlySeen,
    /// Those below deck on far ships move as well, if only a few dots of them can show through a port, or just their
    /// shadows. Until 28 December 2026. To measure the difference.
    ThroughAnyGap,
    /// Bevy looks at every joint of the others in each picture and leaves it as it is. Until 28 December 2026. To measure
    /// the difference.
    JointsInTheWay,
    /// Only those seen move, but Bevy keeps all meshes of the others up to date. To measure the difference.
    HiddenUpToDate,
    /// Those whom a ship's planks hide move as well, see [`crate::walls`]. To measure the difference.
    BehindPlanksToo,
    /// Those in view too small to tell move in every picture as well. To measure the difference.
    SmallToo,
    /// Every man moves, with all his detail levels, as it was until 27 December 2026. To measure the difference.
    AllUpToDate,
    /// Men [`far`] away stand still at their coarsest level, in one pose, without joints. A trial, to measure what cheap
    /// far men would save.
    FarStandStill,
    /// Those men aren't drawn at all. The most that such a trial can save.
    OnlyNear,
}

/// Whether someone is more than 15 m from the eye, for the trials [`Crowd::FarStandStill`] and [`Crowd::OnlyNear`].
pub(crate) fn far(eye: Vec3, feet: Vec3) -> bool {
    eye.distance_squared(feet + Vec3::Y * 0.9) > 15.0 * 15.0
}

/// A [`Thing`] that isn't drawn at all, to measure what it costs.
#[derive(Component)]
pub(crate) struct LeftOut;

/// Hides people while neither they nor their shadows can be in the picture, and leaves them where they are: everything
/// that moves with a man, about sixty bones, then costs nothing. The planks of a ship
/// hide him too, see [`crate::walls`]. The view is taken a little wider, so that he is in place and moving before he
/// comes into it. Someone whom the camera is inside of is hidden as well, always.
#[allow(clippy::type_complexity)]
pub(crate) fn place_things(
    (frame, origin, status, crowd): (Res<CurrentFrame>, Res<Origin>, Res<SceneStatus>, Res<Crowd>),
    mut things: Query<(&Thing, &mut Transform, &mut Visibility, Has<LeftOut>)>,
    cameras: Query<(&Transform, &Projection), (With<SceneCamera>, Without<Thing>)>,
    suns: Query<&GlobalTransform, With<DirectionalLight>>,
    lamps: Query<(&PointLight, &GlobalTransform)>,
    spots: Query<(), With<SpotLight>>,
    (hiding, mut hulls): (Query<(&Thing, &Hides), Without<LeftOut>>, Option<ResMut<Hulls>>),
) {
    let _time = crate::stats::time(0);
    let objects: HashMap<_, _> = frame.0.objects.iter().map(|now| (&now.name, now.value)).collect();
    let people: HashMap<_, _> = frame.0.characters.iter().map(|now| (&now.name, now.value)).collect();
    // Nothing here knows which way such a lamp shines, and a model is only complete once it has loaded.
    let any_way = !spots.is_empty();
    let view = match cameras.single() {
        Ok((eye, Projection::Perspective(lens)))
            if !any_way && *status == SceneStatus::Ready && *crowd != Crowd::AllUpToDate =>
        {
            let looks = walls::Eye::new(eye.translation, lens.fov);
            let looks = if *crowd == Crowd::ThroughAnyGap { walls::Eye { dots: None, ..looks } } else { looks };
            Some((looks, Slice::new(&(*eye).into(), lens, 0.0, HORIZON)))
        }
        _ => None,
    };
    let ships = hiding.iter().filter_map(|(thing, hides)| {
        let Thing::Object(name) = thing else { return None };
        let now = objects.get(name)?;
        Some((hides, to_render(now.position, &origin), now.rotation.as_quat()))
    });
    let planks = view.is_some() && !matches!(*crowd, Crowd::BehindPlanksToo | Crowd::AllUpToDate);
    let mut around = hulls.as_mut().filter(|_| planks).map(|hulls| hulls.around(ships)).unwrap_or_default();
    let everyone = frame.0.characters.iter().map(|now| (to_render(now.value.position, &origin), now.value.rotation));
    walls::ask_ahead(&mut around, everyone.map(|(at, turned)| (at, turned.as_quat())));
    let eye = cameras.single().ok().map(|(eye, _)| eye.translation);
    // Those whose light can be in the picture. Outside of it nobody sees whose shadow is missing.
    let lamps: Vec<(Vec3, f32)> = lamps
        .iter()
        .filter(|(lamp, _)| lamp.shadow_maps_enabled)
        .map(|(lamp, place)| (place.translation(), lamp.range))
        .filter(|(at, reach)| view.as_ref().is_some_and(|(_, view)| view.reached(*at, *reach, Vec3::ZERO)))
        .collect();
    let mut seen = |feet: Vec3, turned: Quat| {
        if eye.is_some_and(|eye| within(eye, feet, turned)) {
            return false;
        }
        let Some((eye, view)) = &view else { return true };
        let (middle, radius) = (feet + Vec3::Y * 0.9, 2.5 + 0.1 * eye.at.distance(feet));
        let inside = view.reached(middle, radius, Vec3::ZERO);
        let shadows = suns.iter().map(|sun| *sun.forward()).filter(|light| view.reached(middle, radius, *light));
        let lamps = lamps.iter().filter(|(at, reach)| at.distance(middle) < reach + radius).map(|(at, _)| *at);
        let shines = shadows.clone().next().is_some() || lamps.clone().next().is_some();
        (inside || shines) && !walls::hidden(&mut around, feet, turned, *eye, inside, (shadows, lamps))
    };
    let gone: HashSet<&String> = frame.0.gone.iter().collect();
    for (thing, mut transform, mut shown, left_out) in &mut things {
        let (now, person) = match thing {
            Thing::Object(name) => (objects.get(name), false),
            Thing::Character(name) => (people.get(name), true),
        };
        // Someone who has left. A thing that has gone is still in the list, unless it came while the scene ran.
        let Some(now) = now else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        let gone = matches!(thing, Thing::Object(name) if gone.contains(name));
        let place = to_render(now.position, &origin);
        let too_far = || *crowd == Crowd::OnlyNear && eye.is_some_and(|eye| far(eye, place));
        if left_out || gone || person && (!seen(place, now.rotation.as_quat()) || too_far()) {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        }
        shown.set_if_neq(Visibility::Inherited);
        transform.translation = place;
        transform.rotation = now.rotation.as_quat();
    }
}

fn place_balls(
    mut commands: Commands,
    frame: Res<CurrentFrame>,
    origin: Res<Origin>,
    mut balls: ResMut<Balls>,
    plain: Option<Res<Plain>>,
) {
    let Some(plain) = plain else { return };
    let drawn = &mut balls.0;
    drawn.retain(|id, entity| {
        let alive = frame.0.projectiles.iter().any(|p| p.id == *id);
        if !alive {
            commands.entity(*entity).despawn();
        }
        alive
    });
    for ball in &frame.0.projectiles {
        let at =
            Transform::from_translation(to_render(ball.position, &origin)).with_scale(Vec3::splat(ball.radius as f32));
        match drawn.get(&ball.id) {
            Some(entity) => {
                commands.entity(*entity).insert(at);
            }
            None => {
                let entity = commands.spawn((Mesh3d(plain.ball.clone()), MeshMaterial3d(plain.iron.clone()), at)).id();
                drawn.insert(ball.id, entity);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use eng_sim::{CameraKey, Named, SimApi, fake::FakeSim};
    use std::path::Path;

    #[test]
    fn a_camera_moves_along_its_path() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/fake.scenario.ron");
        let mut data = SceneData::new(&FakeSim::load(&file).unwrap(), &file, true).unwrap();
        let camera = &mut data.scenario.cameras[0];
        let name = camera.name.clone();
        camera.follow = Follow::World;
        camera.path = [(0.0, 0.0, 40.0), (2.0, 10.0, 60.0)]
            .map(|(at, x, fov_deg)| CameraKey {
                at,
                position: DVec3::X * x,
                look_at: DVec3::new(x, 0.0, -9.0),
                fov_deg,
            })
            .into();
        let mut world = World::new();
        world.insert_resource(data);
        world.insert_resource(ActiveCamera(name));
        world.init_resource::<Eye>();
        let mut at = |time| {
            world.insert_resource(CurrentFrame(Frame { time, ..Default::default() }));
            world.run_system_once(follow).unwrap();
            let eye = world.resource::<Eye>();
            (eye.position.x, eye.fov_deg)
        };
        assert_eq!((at(0.0), at(1.0), at(9.0)), ((0.0, 40.0), (5.0, 50.0), (10.0, 60.0)));
    }

    #[test]
    fn what_comes_is_drawn_and_what_goes_isnt() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/land.scenario.ron");
        let load = || eng_sim::Sim::load(&file).unwrap();
        let mut sim = load();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Mesh>().init_asset::<StandardMaterial>();
        app.insert_resource(SceneData::new(&sim, &file, true).unwrap());
        app.init_resource::<SceneStatus>().init_resource::<Crowd>().init_resource::<Origin>().init_resource::<Plain>();
        app.add_systems(Startup, spawn_scene).add_systems(Update, (come_and_go, relieve, place_things).chain());
        let mut shown = |sim: &eng_sim::Sim| {
            app.insert_resource(CurrentFrame(sim.frame().clone()));
            app.update();
            // Bevy frees a mesh in the picture after the last one that used it.
            app.update();
            let world = app.world_mut();
            let mut things = world.query::<(&Thing, &Visibility, &Children)>();
            let shown = things.iter(world).filter(|(_, shown, _)| **shown != Visibility::Hidden);
            let mut names: Vec<String> = shown.map(|(thing, ..)| thing.name().to_owned()).collect();
            names.sort();
            (names.join(" "), world.resource::<Assets<Mesh>>().len(), things.iter(world).count())
        };
        let before = shown(&sim);
        assert_eq!(before.0, "crate dropped field walker");
        let scene = sim.scenario().clone();
        let add = |sim: &eng_sim::Sim, name: &str| {
            let object = Object { name: name.into(), ..scene.objects[1].clone() };
            eng_sim::Event::Add { at: sim.time(), object: object.into() }
        };
        let vanish = |sim: &eng_sim::Sim, name: &str| eng_sim::Event::Vanish { at: sim.time(), object: name.into() };
        let order = |sim: &mut eng_sim::Sim, events: Vec<eng_sim::Event>| {
            events.into_iter().for_each(|event| sim.order(event).unwrap());
            sim.step().unwrap();
        };
        let guest = eng_sim::Person { name: "guest".into(), ..scene.characters[0].clone() };
        let guest = eng_sim::Event::AddPerson { at: sim.time(), person: guest.into() };
        let events = vec![add(&sim, "barrel"), guest];
        order(&mut sim, events);
        assert_eq!(shown(&sim).0, "barrel crate dropped field guest walker");
        // Another one of the same name, in a step that no picture shows.
        let events = vec![vanish(&sim, "barrel"), vanish(&sim, "walker"), add(&sim, "barrel"), add(&sim, "box")];
        order(&mut sim, events);
        (0..5).for_each(|_| sim.step().unwrap());
        assert_eq!(shown(&sim).0, "barrel box crate dropped field guest");
        // Later than the short lists reach.
        let events = vec![vanish(&sim, "box"), vanish(&sim, "crate"), vanish(&sim, "guest")];
        order(&mut sim, events);
        (0..50).for_each(|_| sim.step().unwrap());
        assert_eq!(shown(&sim).0, "barrel dropped field");
        let events = vec![vanish(&sim, "barrel")];
        order(&mut sim, events);
        // Nothing is left over, but for what the scenario has itself.
        let after = shown(&sim);
        assert_eq!((after.0.as_str(), after.1, after.2), ("dropped field", before.1, before.2));
        // From the beginning.
        assert_eq!(shown(&load()), before);
    }

    #[test]
    fn nobody_is_drawn_from_within() {
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let at = |x: f32, y: f32, lean: f32| within(eye, Vec3::new(x, y, 0.0), Quat::from_rotation_z(lean));
        assert!(at(0.0, 0.0, 0.0) && at(0.4, 0.0, 0.0) && at(0.0, 0.9, 0.0));
        assert!(!at(0.6, 0.0, 0.0) && !at(0.0, 2.0, 0.0) && !at(0.0, -0.7, 0.0));
        // His feet are beside the camera, but he leans into it.
        assert!(!at(0.8, 0.0, 0.0) && at(0.8, 0.0, 0.5));
    }

    /// Nobody may vanish while his shadow still falls into the picture.
    #[test]
    fn only_people_out_of_the_picture_with_their_shadows_are_put_aside() {
        let mut world = World::new();
        world.init_resource::<Origin>();
        world.insert_resource(SceneStatus::Ready);
        world.init_resource::<Crowd>();
        let lens = PerspectiveProjection { fov: 1.0, aspect_ratio: 1.6, ..default() };
        // Looks along -z.
        world.spawn((SceneCamera, Transform::from_xyz(0.0, 1.7, 0.0), Projection::Perspective(lens)));
        // Its light goes to the right and down.
        let sun = Transform::default().looking_to(Vec3::new(1.0, -0.2, 0.0), Vec3::Y);
        let sun = world.spawn((DirectionalLight::default(), GlobalTransform::from(sun))).id();
        let places = [("before", 0.0, -20.0), ("behind", 0.0, 20.0), ("left", -40.0, -20.0), ("right", 40.0, -20.0)];
        let characters = places.map(|(name, x, z)| {
            world.spawn((Thing::Character(name.into()), Transform::default(), Visibility::default()));
            let value = Pose { position: DVec3::new(x, 0.0, z), ..Default::default() };
            Named { name: name.into(), value }
        });
        world.insert_resource(CurrentFrame(Frame { characters: characters.into(), ..Default::default() }));
        let shown = |world: &mut World| {
            world.run_system_once(place_things).unwrap();
            let mut things = world.query::<(&Thing, &Visibility)>();
            let shown = things.iter(world).filter(|(_, visibility)| **visibility != Visibility::Hidden);
            let mut names: Vec<_> = shown.map(|(thing, _)| thing.name().to_owned()).collect();
            names.sort();
            names
        };
        assert_eq!(shown(&mut world), ["before", "left"]);
        world.despawn(sun);
        assert_eq!(shown(&mut world), ["before"]);
        // Everybody loads in place.
        world.insert_resource(SceneStatus::Loading);
        assert_eq!(shown(&mut world).len(), 4);
    }
}
