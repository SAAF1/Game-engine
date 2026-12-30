//! Turns a scenario and its [`Frame`]s into Bevy entities: models, or collision shapes without one.

use crate::{
    character::Person,
    models::{Model, SceneStatus, Slice},
    shapes,
    walls::{self, Hides, Hulls},
};
use bevy::image::{CompressedImageFormatSupport, CompressedImageFormats};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use eng_assets::AssetManifest;
use eng_core::{DQuat, DVec3, Pose};
use eng_ocean::SeaState;
use eng_physics::{Layer, Shape};
use eng_sim::{Follow, Frame, Paint, Scenario, SimApi};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What doesn't change while a scenario plays. Insert it before the app starts.
#[derive(Resource)]
pub struct SceneData {
    pub scenario: Scenario,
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
        Ok(Self { scenario, sea: sim.sea().cloned(), models, files, stand_ins })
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
            .add_systems(Startup, spawn_scene.run_if(resource_exists::<SceneData>))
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

#[cfg(feature = "dev")]
impl Thing {
    pub(crate) fn name(&self) -> &str {
        let (Thing::Object(name) | Thing::Character(name)) = self;
        name
    }
}

#[derive(Resource, Default)]
struct Balls {
    look: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    drawn: HashMap<u64, Entity>,
}

#[allow(clippy::too_many_arguments)]
fn spawn_scene(
    mut commands: Commands,
    data: Res<SceneData>,
    assets: Res<AssetServer>,
    textures: Option<Res<CompressedImageFormatSupport>>,
    mut status: ResMut<SceneStatus>,
    mut balls: ResMut<Balls>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.85, ..default() })
    };
    let (hull, prop, person) = (paint(0.62, 0.47, 0.32), paint(0.75, 0.6, 0.4), paint(0.8, 0.3, 0.25));
    let iron = paint(0.08, 0.08, 0.09);

    // PCs read BC textures and Macs ASTC. Without graphics, as in tests, it doesn't matter.
    let bc = textures.as_ref().is_none_or(|t| t.0.contains(CompressedImageFormats::BC));
    for object in &data.scenario.objects {
        let thing =
            commands.spawn((Thing::Object(object.name.clone()), Transform::default(), Visibility::default())).id();
        if let Some(file) = data.files.get(&object.name) {
            let manifest = &data.models[&object.name];
            let model = Scenario::beside(file, manifest.gltf_for(bc));
            commands.spawn((Model::load(&assets, &model, manifest.lods.clone()), ChildOf(thing)));
            continue;
        }
        let shape = match &object.body.shape {
            Shape::FromModel => {
                data.models.get(&object.name).and_then(|m| m.colliders.as_ref()).unwrap_or(&Shape::FromModel)
            }
            shape => shape,
        };
        let own = object.paint.map(|Paint { color: [r, g, b], roughness, metallic }| {
            let base_color = Color::srgb(r, g, b);
            materials.add(StandardMaterial { base_color, perceptual_roughness: roughness, metallic, ..default() })
        });
        let look = own.as_ref().unwrap_or(if object.body.layer == Layer::Hull { &hull } else { &prop });
        let (parts, problems) = shapes::meshes(shape);
        for (mesh, at) in parts {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look.clone()), at, ChildOf(thing)));
        }
        for problem in problems {
            *status = SceneStatus::Failed(format!("part of `{}`: {problem}", object.name));
        }
    }

    for character in &data.scenario.characters {
        if let Some(file) = data.files.get(&character.name) {
            let thing = commands
                .spawn((Thing::Character(character.name.clone()), Transform::default(), Visibility::default()))
                .id();
            let manifest = &data.models[&character.name];
            let model = Scenario::beside(file, manifest.gltf_for(bc));
            commands.spawn((
                Model::load_person(&assets, &model, manifest.lods.clone()),
                Person(character.name.clone()),
                ChildOf(thing),
            ));
            continue;
        }
        let body = character.value;
        let middle = (body.height - 2.0 * body.radius) as f32;
        let mesh = meshes.add(Capsule3d::new(body.radius as f32, middle));
        // A character's position is at the feet.
        let up = Transform::from_xyz(0.0, body.height as f32 / 2.0, 0.0);
        commands
            .spawn((Thing::Character(character.name.clone()), Transform::default(), Visibility::default()))
            .with_child((Mesh3d(mesh), MeshMaterial3d(person.clone()), up));
    }

    balls.look = Some((meshes.add(Sphere::new(1.0)), iron));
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
    for (thing, mut transform, mut shown, left_out) in &mut things {
        let (now, person) = match thing {
            Thing::Object(name) => (objects.get(name), false),
            Thing::Character(name) => (people.get(name), true),
        };
        let Some(now) = now else { continue };
        let gone = matches!(thing, Thing::Object(name) if frame.0.gone.contains(name));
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

fn place_balls(mut commands: Commands, frame: Res<CurrentFrame>, origin: Res<Origin>, mut balls: ResMut<Balls>) {
    let Balls { look: Some((mesh, material)), drawn, .. } = &mut *balls else { return };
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
                let entity = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), at)).id();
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
