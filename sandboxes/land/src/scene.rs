//! What the files in `scene/` say. `tests/files.rs` writes them.

use eng_assets::{AssetManifest, GroundFile};
use eng_core::*;
use eng_physics::*;
use eng_sim::*;

/// Top of the floor. The ground around the house is at 0, so the doorway is one step up.
pub const FLOOR: f64 = 0.2;
/// Half the outside of the house, metres. The door is in the middle of the +Z side.
pub const HOUSE: DVec3 = DVec3::new(4.0, 1.6, 3.0);
/// Half the width of the doorway, and its height above the floor.
pub const DOOR: (f64, f64) = (0.55, 2.1);
const WALL: f64 = 0.125;

/// Places the walker passes, as x and z: over the hills, round the crates, through the door, to a corner.
pub const PATH: [(f64, f64); 5] = [(-20.0, 34.0), (-6.0, 16.0), (0.0, 7.0), (0.0, 0.5), (-2.4, -1.4)];
/// Walking speed, m/s.
pub const SPEED: f64 = 1.5;
/// When the walk begins, seconds.
const START: f64 = 1.0;

/// 200 m x 160 m of hills in cells of 1 m, level around the house.
pub fn ground() -> HeightGround {
    HeightGround::rectangle(201, 161, 1.0, |x, z| {
        let hills = 3.0 * (x / 17.0 + 0.6).sin() * (z / 21.0).cos() + 0.5 * (x / 5.0 - z / 7.0).sin() + 1.0;
        let out = ((x.hypot(z) - 8.0) / 14.0).clamp(0.0, 1.0);
        hills * out * out * (3.0 - 2.0 * out)
    })
}

/// Floor, walls with a doorway, and a flat roof.
fn house() -> Shape {
    let DVec3 { x, y, z } = HOUSE;
    let (door, door_height) = DOOR;
    let top = FLOOR + 2.0 * y;
    let part = |low: [f64; 3], high: [f64; 3]| {
        let (low, high) = (DVec3::from(low), DVec3::from(high));
        let pose = Pose { position: (low + high) / 2.0, ..Pose::IDENTITY };
        (pose, Shape::Box { half: ((high - low) / 2.0).as_vec3() })
    };
    let wall = 2.0 * WALL;
    Shape::Compound {
        parts: vec![
            part([-x, -0.5, -z], [x, FLOOR, z]),
            part([-x, FLOOR, -z], [-x + wall, top, z]),
            part([x - wall, FLOOR, -z], [x, top, z]),
            part([-x, FLOOR, -z], [x, top, -z + wall]),
            part([-x, FLOOR, z - wall], [-door, top, z]),
            part([door, FLOOR, z - wall], [x, top, z]),
            part([-door, FLOOR + door_height, z - wall], [door, top, z]),
            part([-x - 0.3, top, -z - 0.3], [x + 0.3, top + 0.2, z + 0.3]),
        ],
    }
}

/// `land.model.ron`. It has no `.glb`, so pictures show the collision shapes.
pub fn model(ground: GroundFile) -> AssetManifest {
    AssetManifest {
        gltf_path: "land.glb".into(),
        gltf_path_astc: None,
        lods: Vec::new(),
        colliders: Some(house()),
        ground: Some(ground),
        center_of_mass: None,
        float: None,
        interior_mask: None,
        sockets: Vec::new(),
    }
}

/// `land.scenario.ron`.
pub fn scenario() -> Scenario {
    let ground = ground();
    let on = |x: f64, z: f64, up: f64| DVec3::new(x, ground.height(x, z).unwrap_or(0.0) + up, z);
    let object = |name: &str, model: Option<&str>, kind, layer, shape, position, mass| Object {
        name: name.into(),
        body: BodyDesc {
            kind,
            layer,
            shape,
            pose: Pose { position, ..Pose::IDENTITY },
            motion: Motion::default(),
            mass,
            center_of_mass: None,
            friction: 0.8,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        model: model.map(Into::into),
    };
    let mut objects =
        vec![object("land", Some("land"), BodyKind::Static, Layer::World, Shape::FromModel, DVec3::ZERO, 0.0)];
    // Three crates in a heap beside the door. The top one falls onto it while someone comes near, and one more rolls
    // about on the hill.
    let crates =
        [("left", 2.4, 5.2, 0.4), ("right", 3.3, 5.3, 0.4), ("falling", 2.8, 5.2, 14.0), ("hill", -9.0, 14.0, 1.5)];
    for (name, x, z, up) in crates {
        let shape = Shape::Box { half: Vec3::splat(0.4) };
        objects.push(object(name, None, BodyKind::Dynamic, Layer::Prop, shape, on(x, z, up), 20.0));
    }

    let mut events = Vec::new();
    let mut walk = |at: f64, walk: DVec3| {
        let input = CharacterInput { walk, ..CharacterInput::default() };
        events.push(Event::Walk { at, character: "walker".into(), input });
    };
    let mut time = START;
    for pair in PATH.windows(2) {
        let way = DVec3::new(pair[1].0 - pair[0].0, 0.0, pair[1].1 - pair[0].1);
        walk(time, way.normalize() * SPEED);
        time += way.length() / SPEED;
    }
    walk(time, DVec3::ZERO);

    // What the walker sees, once per second.
    let end = time;
    let at_time = |time: f64| {
        let mut left = (time - START).max(0.0) * SPEED;
        for pair in PATH.windows(2) {
            let (from, to) = (DVec3::new(pair[0].0, 0.0, pair[0].1), DVec3::new(pair[1].0, 0.0, pair[1].1));
            let length = from.distance(to);
            if left <= length {
                return from.lerp(to, left / length);
            }
            left -= length;
        }
        DVec3::new(PATH[4].0, 0.0, PATH[4].1)
    };
    let eye = |place: DVec3| {
        let inside = place.x.abs() < HOUSE.x && place.z.abs() < HOUSE.z;
        let floor = if inside { FLOOR } else { on(place.x, place.z, 0.0).y };
        DVec3 { y: floor + 1.7, ..place }
    };
    let duration = (end + 3.0).ceil();
    let eyes = (0..=duration as u32).map(|second| {
        let at = f64::from(second);
        let position = eye(at_time(at));
        // Three seconds ahead. At the end, back towards the door.
        let ahead = at_time(at + 3.0);
        let look_at = if at + 3.0 > end { DVec3::new(0.5, 1.4, HOUSE.z) } else { eye(ahead) - DVec3::Y * 0.2 };
        CameraKey { at, position, look_at, fov_deg: 65.0 }
    });
    let eyes: Vec<_> = eyes.collect();

    let camera = |name: &str, position: DVec3, look_at: DVec3, fov_deg: f64| Camera {
        name: name.into(),
        follow: Follow::World,
        position,
        look_at,
        fov_deg,
        path: Vec::new(),
    };
    let (x, z) = PATH[0];
    Scenario {
        seed: 1,
        duration,
        sea: None,
        objects,
        characters: vec![Person {
            name: "walker".into(),
            value: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: on(x, z, 0.02) },
            model: None,
        }],
        events,
        cameras: vec![
            camera("hills", DVec3::new(-26.0, 9.0, 34.0), DVec3::new(0.0, 1.0, 0.0), 60.0),
            camera("door", DVec3::new(-3.5, 1.9, 10.5), DVec3::new(0.3, 1.3, HOUSE.z), 60.0),
            camera("inside", DVec3::new(3.2, FLOOR + 1.7, -2.3), DVec3::new(-1.0, 1.1, 2.0), 60.0),
            Camera { path: eyes, ..camera("eyes", on(x, z, 1.7), DVec3::ZERO, 65.0) },
        ],
        shots: [(8.0, "hills"), (24.5, "door"), (31.0, "inside")]
            .map(|(at, camera)| Shot { at, camera: camera.into() })
            .into(),
        light: Light::Morning,
    }
}
