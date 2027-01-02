//! Turns a scenario and its [`Frame`]s into Bevy entities: models, or collision shapes without one.

use crate::{
    character::Person,
    holes::{Missing, OfPieces},
    let_go::{Bends, Ends, bend, place_ends, read_bends},
    models::{Late, Model, SceneStatus, Slice},
    ropes::{Ropes, place_ropes},
    shapes,
    walls::{self, Hides, Hulls},
};
use bevy::ecs::system::SystemParam;
use bevy::image::{CompressedImageFormatSupport, CompressedImageFormats};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use eng_assets::{AssetManifest, PieceList};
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
    /// Pieces that are not drawn, by object name.
    missing: HashMap<String, Missing>,
    /// How many pieces the models have, of objects that can lose some, by object name.
    pieces: HashMap<String, u32>,
}

impl SceneData {
    /// `path` is the scenario file `sim` was loaded from. Models are found beside it. A missing model file
    /// is an error, unless `allow_stand_ins`.
    pub fn new(sim: &impl SimApi, path: &Path, allow_stand_ins: bool) -> Result<Self, String> {
        let scenario = sim.scenario().clone();
        let (mut models, mut files, mut stand_ins) = (HashMap::default(), HashMap::default(), Vec::new());
        let mut pieces = HashMap::default();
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
                    manifest.check_pieces(&manifest_file).map_err(|e| e.to_string())?;
                    let falls_apart = scenario.objects.iter().any(|o| o.name == *thing && o.pieces.is_some());
                    if falls_apart && let Some(count) = count(manifest, &manifest_file)? {
                        pieces.insert(thing.clone(), count);
                    }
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
        Ok(Self {
            scenario,
            path: path.to_owned(),
            sea: sim.sea().cloned(),
            models,
            files,
            stand_ins,
            missing: default(),
            pieces,
        })
    }

    /// Draws the models made of pieces without these: `stone/57`, or `wall:stone/57` for the object `wall` alone. To look at a hole without breaking anything.
    pub fn take_out(mut self, pieces: &[String]) -> Result<Self, String> {
        let mut found = vec![false; pieces.len()];
        if pieces.is_empty() {
            return Ok(self);
        }
        for (thing, file) in &self.files {
            let Some(list) = &self.models[thing].pieces else { continue };
            let list = PieceList::load(&Scenario::beside(file, list)).map_err(|e| e.to_string())?;
            let missing = self.missing.entry(thing.clone()).or_default();
            for (name, found) in pieces.iter().zip(&mut found) {
                let name = name.strip_prefix(thing.as_str()).and_then(|name| name.strip_prefix(':')).unwrap_or(name);
                if let Some(number) = list.number(name) {
                    missing.0.insert(number);
                    *found = true;
                }
            }
        }
        match pieces.iter().zip(found).find(|(_, found)| !found) {
            Some((name, _)) => Err(format!("no model has a piece called `{name}`")),
            None => Ok(self),
        }
    }

    fn of_pieces(&self, object: &str) -> OfPieces {
        OfPieces {
            count: self.pieces.get(object).copied().unwrap_or_default(),
            out: self.missing.get(object).map(|missing| missing.0.clone()).unwrap_or_default(),
        }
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

/// How many pieces a model is made of. `None` if it isn't made of any.
fn count(manifest: &AssetManifest, file: &Path) -> Result<Option<u32>, String> {
    let Some(list) = &manifest.pieces else { return Ok(None) };
    let list = PieceList::load(&Scenario::beside(file, list)).map_err(|e| e.to_string())?;
    Ok(Some(list.pieces.len() as u32))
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
///
/// **Weak spot:** water, smoke, screen effects, and how finely models and people are drawn expect exactly one of these.
/// With two, some stop and some follow only the first. That will change, for split screen and for people who see
/// different things. So nothing new may count on one: take the view as an input and keep what is remembered for each
/// view. See "Known weak spots" in `docs/LATER.md`.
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
            .init_resource::<Ropes>()
            .init_resource::<Bends>()
            .init_resource::<Ends>()
            .configure_sets(Update, (SceneSet::Camera, SceneSet::Draw).chain())
            .add_systems(PreStartup, |mut commands: Commands| commands.init_resource::<Plain>())
            .add_systems(Startup, spawn_scene.run_if(resource_exists::<SceneData>))
            .add_systems(
                Update,
                (come_and_go, crate::holes::lose, crate::torn::tear, crate::worn_look::dress, relieve)
                    .chain()
                    .run_if(resource_exists::<SceneData>)
                    .after(SceneSet::Camera)
                    .before(SceneSet::Draw),
            )
            .add_systems(
                Update,
                (
                    (follow.run_if(resource_exists::<SceneData>), place_camera).chain().in_set(SceneSet::Camera),
                    (place_things, place_balls, (read_bends, (bend, place_ropes, place_ends)).chain())
                        .in_set(SceneSet::Draw),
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

/// A part of a collision shape that is drawn.
#[derive(Component)]
struct Part;

/// Which part of a thing made of pieces it is.
#[derive(Component)]
pub(crate) struct Solid(pub u32);

/// What the collision shape of a thing is drawn with.
#[derive(Component)]
pub(crate) struct Look(pub Handle<StandardMaterial>);

/// Puts things and people into the scene.
#[derive(SystemParam)]
struct Painter<'w, 's> {
    commands: Commands<'w, 's>,
    assets: Res<'w, AssetServer>,
    textures: Option<Res<'w, CompressedImageFormatSupport>>,
    plain: Res<'w, Plain>,
    frame: Option<Res<'w, CurrentFrame>>,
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
    fn object(
        &mut self,
        object: &Object,
        model: Option<(&AssetManifest, &Path)>,
        pieces: Option<OfPieces>,
        late: bool,
    ) -> Entity {
        let thing = (Thing::Object(object.name.clone()), Transform::default(), Visibility::default());
        let thing = self.commands.spawn(thing).id();
        if let Some((manifest, file)) = model {
            let model = Model::load(&self.assets, &self.gltf(file, manifest), manifest.lods.clone());
            let pieces = pieces.unwrap_or_default();
            let missing = Missing(pieces.out.clone());
            self.commands.spawn((model, missing, pieces, ChildOf(thing))).insert_if(Late, || late);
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
        // See `torn.rs`.
        let frame = self.frame.as_ref().map(|frame| &frame.0);
        let worn = frame.filter(|frame| !frame.worn.is_empty()).and_then(|frame| {
            frame.worn.iter().find(|(name, _)| frame.text(**name) == Some(&object.name)).map(|(_, worn)| worn)
        });
        let hidden = |number| worn.is_some_and(|worn| worn.iter().any(|worn| worn.parts.contains(&number)));
        let (parts, problems) = shapes::numbered(shape, hidden);
        self.commands.entity(thing).insert(Look(look.clone()));
        let parts = parts.into_iter().map(|(mesh, at, number)| {
            let part = (Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(look.clone()), at, Part, ChildOf(thing));
            let part = self.commands.spawn(part).id();
            if let Some(number) = number {
                self.commands.entity(part).insert(Solid(number));
            }
            part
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

    /// Something that came while the scene ran. Nothing waits for its model. What came off a model made of pieces is that
    /// model again without all others: its space is the same, see `holes.rs`.
    fn born(&mut self, data: &SceneData, made: &HashMap<Name, Made>, born: &Born) -> Option<Entity> {
        let frame = self.frame.as_ref().map(|frame| &frame.0);
        let from = frame.and_then(|frame| made.get(&frame.pieces.get(&born.name)?.first()?.made_in)).cloned();
        let manifest = born.model.as_deref();
        let model = |model: &Option<String>| {
            let file = data.manifest_file(model.as_ref()?);
            Some((manifest?, file)).filter(|(manifest, file)| Scenario::beside(file, &manifest.gltf_path).is_file())
        };
        let (thing, stand_ins, drawn) = match &born.what {
            eng_sim::Thing::Object(object) => {
                let whole = || from.as_ref().map(|from| (&*from.manifest, from.file.clone()));
                let model = model(&object.model).or_else(whole);
                let pieces = from.as_ref().or_else(|| made.get(&born.name)).map(|made| made.pieces.clone());
                let drawn = model.as_ref().map(|(manifest, file)| (*manifest, &**file));
                let thing = self.object(object, drawn, pieces, true);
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
        let thing = painter.object(object, drawn, Some(data.of_pieces(&object.name)), false);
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

/// The pictures that [`come_and_go`] made or changed, and after what.
#[derive(Default)]
struct Drawn {
    born: HashMap<Name, (Entity, Arc<Born>)>,
    /// Of the scenario's things, those with another body.
    changed: HashMap<Name, Arc<Born>>,
    /// The models made of pieces that something can come off. What is gone stays here, for what came off it may be there.
    made: HashMap<Name, Made>,
}

/// A model made of pieces, and where it lies.
#[derive(Clone)]
struct Made {
    manifest: Arc<AssetManifest>,
    file: PathBuf,
    pieces: OfPieces,
}

impl Drawn {
    /// Those of the scenario. They never change.
    fn from_scenario(data: &SceneData) -> HashMap<Name, Made> {
        let made = data.pieces.keys().map(|object| {
            let manifest = Arc::new(data.models[object].clone());
            (Name::made(object), Made { manifest, file: data.files[object].clone(), pieces: data.of_pieces(object) })
        });
        made.collect()
    }

    /// Something born that can fall apart too.
    fn keep(made: &mut HashMap<Name, Made>, data: &SceneData, born: &Born) {
        let (eng_sim::Thing::Object(object), Some(manifest)) = (&born.what, &born.model) else { return };
        let (Some(model), Some(_), false) = (&object.model, &object.pieces, made.contains_key(&born.name)) else {
            return;
        };
        let file = data.manifest_file(model);
        match count(manifest, &file) {
            Ok(Some(count)) => {
                let pieces = OfPieces { count, ..default() };
                made.insert(born.name, Made { manifest: manifest.clone(), file, pieces });
            }
            Ok(None) => {}
            Err(problem) => warn!("{problem}"),
        }
    }
}

type Pictures<'w, 's> = (
    Query<'w, 's, (Entity, &'static Thing, Option<&'static Children>)>,
    Query<'w, 's, (), With<Model>>,
    Query<'w, 's, (), With<Part>>,
);

/// Draws an object's new shape in place of the old one. Marks on it stay. One with a model keeps that.
fn redraw(painter: &mut Painter, data: &SceneData, (things, models, parts): &Pictures, born: &Born) {
    let eng_sim::Thing::Object(object) = &born.what else { return };
    let one = things.iter().find(|(_, thing, _)| matches!(thing, Thing::Object(name) if *name == object.name));
    let Some((thing, _, children)) = one else { return };
    let children = || children.into_iter().flatten().copied();
    if children().any(|child| models.contains(child)) {
        return;
    }
    children().filter(|child| parts.contains(*child)).for_each(|part| painter.commands.entity(part).despawn());
    let manifest = born.model.as_deref().or_else(|| data.models.get(&object.name));
    let (_, problems) = painter.shape(object, manifest, thing);
    problems.iter().for_each(|problem| warn!("{problem}"));
}

/// Draws what comes while the scene runs, takes away what goes, and draws anew what has another body. What the scenario
/// itself has is only hidden when it goes, and so is all that is put away: it may come back, with the marks on it.
fn come_and_go(
    mut painter: Painter,
    (data, frame): (Res<SceneData>, Res<CurrentFrame>),
    pictures: Pictures,
    mut read: Local<Option<u64>>,
    mut drawn: Local<Drawn>,
) {
    let Drawn { born: drawn, changed: others, made } = &mut *drawn;
    if read.is_none() {
        *made = Drawn::from_scenario(&data);
    }
    let mut come = |painter: &mut Painter, drawn: &mut HashMap<_, _>, born: &Arc<Born>| {
        Drawn::keep(made, &data, born);
        if let Some(entity) = painter.born(&data, made, born) {
            drawn.insert(born.name, (entity, born.clone()));
        }
    };
    match frame.0.since(*read) {
        Since::Changes(changes) => {
            // Only the last body of each is drawn, and at once if it came just now.
            let last: HashMap<Name, &Arc<Born>> = changes
                .iter()
                .filter_map(|change| if let Change::Changed(born) = change { Some((born.name, born)) } else { None })
                .collect();
            let mut new = HashSet::new();
            for change in changes {
                match change {
                    Change::Came(born) => {
                        new.insert(born.name);
                        come(&mut painter, drawn, last.get(&born.name).copied().unwrap_or(born));
                    }
                    Change::Went(name) => {
                        if let Some((entity, _)) = drawn.remove(name) {
                            painter.commands.entity(entity).despawn();
                        }
                    }
                    Change::Changed(born) if Arc::ptr_eq(born, last[&born.name]) && !new.contains(&born.name) => {
                        redraw(&mut painter, &data, &pictures, born);
                        match drawn.get_mut(&born.name) {
                            Some((_, before)) => *before = born.clone(),
                            None => drop(others.insert(born.name, born.clone())),
                        }
                    }
                    // Hidden while the frame doesn't have it, see `place_things`.
                    Change::Changed(_) | Change::Away(_) | Change::Back(_) => {}
                }
            }
        }
        // Also after starting again, when another thing may have the same name.
        Since::All { there, .. } => {
            let there: HashMap<Name, &Arc<Born>> = there.iter().map(|born| (born.name, born)).collect();
            drawn.retain(|name, (entity, before)| {
                let now = there.get(name).copied();
                if now.is_some_and(|now| Arc::ptr_eq(now, before)) {
                    return true;
                }
                let alike = now.filter(|now| match (&now.what, &before.what) {
                    (eng_sim::Thing::Object(a), eng_sim::Thing::Object(b)) => {
                        (&a.name, &a.model) == (&b.name, &b.model)
                    }
                    _ => false,
                });
                if let Some(now) = alike {
                    redraw(&mut painter, &data, &pictures, now);
                    *before = now.clone();
                } else {
                    painter.commands.entity(*entity).despawn();
                }
                alike.is_some()
            });
            others.retain(|name, _| {
                let changed = there.contains_key(name);
                if !changed && let Some(object) = data.scenario.objects.iter().find(|o| Name::made(&o.name) == *name) {
                    let what = eng_sim::Thing::Object(Box::new(object.clone()));
                    redraw(&mut painter, &data, &pictures, &Born { name: *name, what, model: None, source: None });
                }
                changed
            });
            let (mut new, made): (Vec<_>, Vec<_>) = there.into_values().partition(|born| born.name.is_born());
            for born in made {
                if others.get(&born.name).is_none_or(|before| !Arc::ptr_eq(before, born)) {
                    redraw(&mut painter, &data, &pictures, born);
                    others.insert(born.name, born.clone());
                }
            }
            new.retain(|born| !drawn.contains_key(&born.name));
            new.sort_unstable_by_key(|born| born.name);
            new.into_iter().for_each(|born| come(&mut painter, drawn, born));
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
    let Some(camera) = active.and_then(|a| data.scenario.cameras.iter().find(|c| c.name == a.0)) else { return };
    *eye = seen(camera, &frame.0);
}

/// Where a camera of the scenario is at the moment of `frame`, and which way it looks.
pub fn seen(camera: &eng_sim::Camera, frame: &Frame) -> Eye {
    let object = |name: &str| frame.objects.iter().find(|o| o.name == name).map(|o| o.value).unwrap_or_default();
    let view = camera.view(frame.time);
    let base = match &camera.follow {
        Follow::World => Pose::IDENTITY,
        Follow::FollowPosition(name) => Pose { rotation: DQuat::IDENTITY, ..object(name) },
        Follow::FollowPose(name) => object(name),
    };
    let looking = Transform::default().looking_to((view.look_at - view.position).as_vec3(), Vec3::Y);
    Eye {
        position: base.point_to_world(view.position),
        rotation: base.rotation * looking.rotation.as_dquat(),
        fov_deg: view.fov_deg,
    }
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

    /// Draws what comes and goes in this run, but nothing else.
    fn painted(sim: &eng_sim::Sim, file: &Path) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Mesh>().init_asset::<StandardMaterial>();
        app.insert_resource(SceneData::new(sim, file, true).unwrap());
        app.init_resource::<SceneStatus>().init_resource::<Crowd>().init_resource::<Origin>().init_resource::<Plain>();
        app.add_systems(Startup, spawn_scene).add_systems(Update, (come_and_go, relieve, place_things).chain());
        app
    }

    #[test]
    fn what_comes_is_drawn_and_what_goes_isnt() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/land.scenario.ron");
        let load = || eng_sim::Sim::load(&file).unwrap();
        let mut sim = load();
        let mut app = painted(&sim, &file);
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
            let mut object = Object { name: name.into(), ..scene.objects[1].clone() };
            object.body.pose.position.x += 5.0 * name.len() as f64;
            eng_sim::Event::Add { at: sim.time(), object: object.into(), joints: Vec::new() }
        };
        let vanish = |sim: &eng_sim::Sim, name: &str| eng_sim::Event::Vanish {
            at: sim.time(),
            object: name.into(),
            drop: false,
        };
        let order = |sim: &mut eng_sim::Sim, events: Vec<eng_sim::Event>| {
            events.into_iter().for_each(|event| sim.order(event).unwrap());
            sim.step().unwrap();
        };
        let mut guest = eng_sim::Person { name: "guest".into(), ..scene.characters[0].clone() };
        guest.value.position.x -= 5.0;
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

    /// The children of a thing that aren't parts of its shape, those that are, and whether it is shown.
    fn picture(app: &mut App, sim: &eng_sim::Sim, name: &str) -> (usize, Vec<Entity>, bool) {
        app.insert_resource(CurrentFrame(sim.frame().clone()));
        app.update();
        let world = app.world_mut();
        let mut things = world.query::<(&Thing, &Visibility, &Children)>();
        let (_, shown, children) = things.iter(world).find(|(thing, ..)| thing.name() == name).unwrap();
        let (parts, others): (Vec<_>, Vec<_>) = children.iter().partition(|child| world.get::<Part>(*child).is_some());
        (others.len(), parts, *shown != Visibility::Hidden)
    }

    #[test]
    fn a_mark_stays_on_what_is_put_away_or_gets_another_body() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/land.scenario.ron");
        let load = || eng_sim::Sim::load(&file).unwrap();
        let mut sim = load();
        let mut app = painted(&sim, &file);
        app.add_plugins(crate::marks::MarkPlugin);
        let mut barrel = Object { name: "barrel".into(), ..sim.scenario().objects[1].clone() };
        barrel.body.pose.position.x += 20.0;
        sim.order(eng_sim::Event::Add { at: sim.time(), object: barrel.into(), joints: Vec::new() }).unwrap();
        sim.step().unwrap();
        app.insert_resource(CurrentFrame(sim.frame().clone()));
        app.update();
        // One of the scenario's, and one that came.
        let names = ["crate", "barrel"];
        let hit = |name: &str| Hit {
            time: 0.0,
            object: name.into(),
            point: DVec3::Z * 0.5,
            normal: DVec3::Z,
            path: DVec3::NEG_Z,
            radius: 0.1,
        };
        app.insert_resource(Hits(names.map(hit).into()));
        let steps =
            |sim: &mut eng_sim::Sim, late: bool| (0..if late { 40 } else { 1 }).for_each(|_| sim.step().unwrap());
        // A picture may also come later than the short lists reach.
        for late in [false, true] {
            for name in names {
                let (marks, before, shown) = picture(&mut app, &sim, name);
                assert_eq!((marks, before.len(), shown), (1, before.len().max(1), true), "{name}");
                sim.order(eng_sim::Event::Away { at: sim.time(), object: name.into(), holder: None, place: None })
                    .unwrap();
                steps(&mut sim, late);
                assert_eq!(picture(&mut app, &sim, name), (1, before.clone(), false), "{name}");
                let place = Pose { position: DVec3::new(0.0, 9.0, 30.0), ..Default::default() };
                let (at, object) = (sim.time(), name.into());
                sim.order(eng_sim::Event::Back { at, object, place: Some(place), motion: None }).unwrap();
                steps(&mut sim, late);
                assert_eq!(picture(&mut app, &sim, name), (1, before.clone(), true), "{name}");

                let half = |x| (Pose { position: DVec3::X * x, ..Default::default() }, Shape::Sphere { radius: 0.3 });
                let shape = Shape::Compound { parts: vec![half(-0.5), half(0.0), half(0.5)] };
                let (float, lost_ladders, pieces) = (None, Vec::new(), Vec::new());
                let (center_of_mass, lost_joints) = (None, Vec::new());
                let to =
                    eng_sim::NewBody { shape, mass: 20.0, center_of_mass, float, lost_ladders, lost_joints, pieces };
                sim.order(eng_sim::Event::Change { at: sim.time(), object: name.into(), to: to.into() }).unwrap();
                steps(&mut sim, late);
                let (marks, parts, shown) = picture(&mut app, &sim, name);
                assert_eq!((marks, parts.len(), shown), (1, 3, true), "{name}");
                assert!(before.iter().all(|part| !parts.contains(part)));
                sim.order(eng_sim::Event::Away { at: sim.time(), object: name.into(), holder: None, place: None })
                    .unwrap();
                steps(&mut sim, late);
                let place = Pose { position: DVec3::new(40.0, 1.0, name.len() as f64 * 5.0), ..Default::default() };
                let (at, object) = (sim.time(), name.into());
                sim.order(eng_sim::Event::Back { at, object, place: Some(place), motion: None }).unwrap();
                steps(&mut sim, late);
            }
        }
        // From the beginning everything has its first body again.
        let (_, parts, _) = picture(&mut app, &load(), "crate");
        assert_eq!(parts.len(), 1);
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
