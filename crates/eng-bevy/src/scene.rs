//! Turns a scenario and its [`Frame`]s into Bevy entities. Collision shapes stand in for models.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use eng_assets::AssetManifest;
use eng_core::{DQuat, DVec3, Pose};
use eng_ocean::SeaState;
use eng_physics::{Layer, Shape};
use eng_sim::{Follow, Frame, Light, Scenario, SimApi};

/// What doesn't change while a scenario plays. Insert it before the app starts.
#[derive(Resource)]
pub struct SceneData {
    pub scenario: Scenario,
    pub sea: SeaState,
    /// Manifests by object name.
    pub models: HashMap<String, AssetManifest>,
}

impl SceneData {
    pub fn new(sim: &impl SimApi) -> Self {
        let scenario = sim.scenario().clone();
        let models =
            scenario.objects.iter().filter_map(|o| Some((o.name.clone(), sim.model(&o.name)?.clone()))).collect();
        Self { scenario, sea: sim.sea().clone(), models }
    }
}

/// The moment being drawn. Whoever owns the simulation replaces it.
#[derive(Resource, Default)]
pub struct CurrentFrame(pub Frame);

/// World position of Bevy's (0, 0, 0). Bevy works in `f32`, so this stays close to the camera.
#[derive(Resource, Default)]
pub struct Origin(pub DVec3);

/// Name of the scenario camera to look through.
#[derive(Resource)]
pub struct ActiveCamera(pub String);

/// Marks the Bevy camera that follows [`ActiveCamera`].
#[derive(Component)]
pub struct SceneCamera;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SceneSet {
    /// Places the camera and moves [`Origin`].
    Camera,
    /// Places everything else relative to [`Origin`].
    Draw,
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CurrentFrame>()
            .init_resource::<Origin>()
            .init_resource::<Balls>()
            .configure_sets(Update, (SceneSet::Camera, SceneSet::Draw).chain().run_if(resource_exists::<SceneData>))
            .add_systems(Startup, spawn_scene.run_if(resource_exists::<SceneData>))
            .add_systems(
                Update,
                (place_camera.in_set(SceneSet::Camera), (place_things, place_balls).in_set(SceneSet::Draw)),
            );
    }
}

/// World position to Bevy position.
pub fn to_render(world: DVec3, origin: &Origin) -> Vec3 {
    (world - origin.0).as_vec3()
}

#[derive(Component)]
enum Thing {
    Object(String),
    Character(String),
}

#[derive(Resource, Default)]
struct Balls {
    look: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    drawn: HashMap<u64, Entity>,
}

fn spawn_scene(
    mut commands: Commands,
    data: Res<SceneData>,
    mut balls: ResMut<Balls>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |r, g, b| {
        materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.85, ..default() })
    };
    let (hull, prop, person, iron) =
        (paint(0.62, 0.47, 0.32), paint(0.75, 0.6, 0.4), paint(0.8, 0.3, 0.25), paint(0.08, 0.08, 0.09));

    for object in &data.scenario.objects {
        let shape = match &object.body.shape {
            Shape::FromModel => data.models.get(&object.name).and_then(|m| m.colliders.as_ref()),
            shape => Some(shape),
        };
        let look = if object.body.layer == Layer::Hull { &hull } else { &prop };
        let thing = commands.spawn((Thing::Object(object.name.clone()), Transform::default(), Visibility::default()));
        let parent = thing.id();
        match shape {
            Some(shape) => draw_shape(&mut commands, &mut meshes, look, parent, shape, Transform::IDENTITY),
            None => warn!("object `{}` has no shape to draw", object.name),
        }
    }

    for character in &data.scenario.characters {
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

    let (direction, lux, color, sky) = match data.scenario.light {
        Light::Noon => {
            (Vec3::new(-0.4, -1.0, 0.3), 10_000.0, Color::srgb(1.0, 0.97, 0.92), Color::srgb(0.5, 0.68, 0.85))
        }
        Light::Morning => {
            (Vec3::new(-1.0, -0.35, 0.2), 6_000.0, Color::srgb(1.0, 0.85, 0.7), Color::srgb(0.7, 0.75, 0.8))
        }
        Light::Sunset => {
            (Vec3::new(1.0, -0.12, 0.2), 4_000.0, Color::srgb(1.0, 0.6, 0.35), Color::srgb(0.85, 0.6, 0.45))
        }
        Light::Overcast => (Vec3::new(-0.2, -1.0, 0.1), 1_500.0, Color::WHITE, Color::srgb(0.7, 0.73, 0.76)),
    };
    commands.insert_resource(ClearColor(sky));
    commands.insert_resource(GlobalAmbientLight { color: sky, brightness: 900.0, ..default() });
    commands.spawn((
        DirectionalLight { illuminance: lux, color, shadow_maps_enabled: true, ..default() },
        Transform::default().looking_to(direction, Vec3::Y),
    ));
}

fn draw_shape(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    look: &Handle<StandardMaterial>,
    parent: Entity,
    shape: &Shape,
    at: Transform,
) {
    let mesh: Mesh = match shape {
        Shape::Box { half } => Cuboid::from_size(*half * 2.0).into(),
        Shape::Sphere { radius } => Sphere::new(*radius).into(),
        Shape::Capsule { half_height, radius } => Capsule3d::new(*radius, half_height * 2.0).into(),
        Shape::Compound { parts } => {
            for (pose, part) in parts {
                let local = Transform::from_translation(pose.position.as_vec3()).with_rotation(pose.rotation.as_quat());
                draw_shape(commands, meshes, look, parent, part, at * local);
            }
            return;
        }
        Shape::Hull { .. } | Shape::Mesh { .. } | Shape::FromModel => {
            warn!("this kind of collision shape can't be drawn yet (task R1)");
            return;
        }
    };
    commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look.clone()), at, ChildOf(parent)));
}

fn place_camera(
    data: Res<SceneData>,
    frame: Res<CurrentFrame>,
    active: Option<Res<ActiveCamera>>,
    mut origin: ResMut<Origin>,
    mut camera: Query<(&mut Transform, &mut Projection), With<SceneCamera>>,
) {
    let Some(view) = active.and_then(|a| data.scenario.cameras.iter().find(|c| c.name == a.0)) else { return };
    let object = |name: &str| frame.0.objects.iter().find(|o| o.name == name).map(|o| o.value).unwrap_or_default();
    let base = match &view.follow {
        Follow::World => Pose::IDENTITY,
        Follow::FollowPosition(name) => Pose { rotation: DQuat::IDENTITY, ..object(name) },
        Follow::FollowPose(name) => object(name),
    };
    let eye = base.point_to_world(view.position);
    let target = base.point_to_world(view.look_at);
    origin.0 = eye;
    for (mut transform, mut projection) in &mut camera {
        *transform = Transform::default().looking_to((target - eye).as_vec3(), (base.rotation * DVec3::Y).as_vec3());
        if let Projection::Perspective(lens) = &mut *projection {
            lens.fov = (view.fov_deg as f32).to_radians();
        }
    }
}

fn place_things(frame: Res<CurrentFrame>, origin: Res<Origin>, mut things: Query<(&Thing, &mut Transform)>) {
    for (thing, mut transform) in &mut things {
        let (list, name) = match thing {
            Thing::Object(name) => (&frame.0.objects, name),
            Thing::Character(name) => (&frame.0.characters, name),
        };
        if let Some(now) = list.iter().find(|n| n.name == *name) {
            transform.translation = to_render(now.value.position, &origin);
            transform.rotation = now.value.rotation.as_quat();
        }
    }
}

fn place_balls(mut commands: Commands, frame: Res<CurrentFrame>, origin: Res<Origin>, mut balls: ResMut<Balls>) {
    let Balls { look: Some((mesh, material)), drawn } = &mut *balls else { return };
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
