//! Writes the Milestone 1 scenes from the fixed definitions, and checks that the files still match.
//! After changing something here: `cargo test -p eng-sim --test scenes -- --ignored`

use eng_assets::*;
use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use eng_sim::gates::{PLANK_HALF, PLANK_MIDDLE};
use eng_sim::*;
use ron::extensions::Extensions;
use ron::ser::PrettyConfig;
use std::path::Path;

/// Deck height in calm water, metres.
const DECK: f64 = 4.64;
/// The two ships lie side by side, 46 m of water between them.
const TARGET_X: f64 = 60.0;
/// Where the cannon points out of the starboard side.
const MUZZLE: DVec3 = DVec3::new(7.5, 1.0, 0.0);

fn at(x: f64, y: f64, z: f64) -> Pose {
    Pose { position: DVec3::new(x, y, z), rotation: DQuat::IDENTITY }
}

fn cuboid(x: f64, y: f64, z: f64) -> Shape {
    Shape::Box { half: DVec3::new(x, y, z).as_vec3() }
}

/// 56 x 14 x 9 m with a flat deck, 1.2 m sides and nothing inside. The origin is the middle of the deck.
fn hull_model(name: &str, extra: Option<(Pose, Shape)>) -> AssetManifest {
    let mut parts = vec![
        (at(0.0, -0.15, 0.0), cuboid(7.0, 0.15, 28.0)),
        (at(0.0, -8.85, 0.0), cuboid(7.0, 0.15, 28.0)),
        (at(-6.85, -3.9, 0.0), cuboid(0.15, 5.1, 28.0)),
        (at(6.85, -3.9, 0.0), cuboid(0.15, 5.1, 28.0)),
        (at(0.0, -3.9, -27.85), cuboid(6.7, 5.1, 0.15)),
        (at(0.0, -3.9, 27.85), cuboid(6.7, 5.1, 0.15)),
    ];
    parts.extend(extra);
    let (min, max) = (DVec3::new(-7.0, -9.0, -28.0), DVec3::new(7.0, 0.0, 28.0));
    let inside = |i: usize| {
        let pick = |bit: usize, low: f32, high: f32| if i & bit == 0 { low } else { high };
        Vec3::new(pick(4, -6.8, 6.8), pick(2, -8.8, -0.2), pick(1, -27.8, 27.8))
    };
    AssetManifest {
        gltf_path: format!("{name}.glb").into(),
        gltf_path_astc: None,
        lods: Vec::new(),
        colliders: Some(Shape::Compound { parts }),
        center_of_mass: Some(DVec3::new(0.0, -5.0, 0.0)),
        float: Some(HullFloat {
            columns: HullFloat::box_columns(min, max, 5, 12),
            // One number damps both heave and roll. At 0.4 both are at 12 to 13% of critical. Real hulls sit
            // at roughly 5 to 10% in roll and 20 to 40% in heave, so this is between the two. More would hide
            // roll: 0.8 gives the least roll of all in the test sea, 8 degrees against 11.
            drag_vertical: 0.4,
            drag_horizontal: 0.15,
        }),
        interior_mask: Some(MaskMesh {
            vertices: (0..8).map(inside).collect(),
            triangles: vec![
                [4, 6, 7],
                [4, 7, 5],
                [0, 1, 3],
                [0, 3, 2],
                [2, 3, 7],
                [2, 7, 6],
                [0, 4, 5],
                [0, 5, 1],
                [1, 5, 7],
                [1, 7, 3],
                [0, 2, 6],
                [0, 6, 4],
            ],
        }),
        sockets: vec![Socket {
            name: "cannon_starboard_01".into(),
            // A quarter turn to the right, so that forward (-Z) becomes +X.
            pose: Pose {
                position: MUZZLE,
                rotation: DQuat::from_xyzw(0.0, -std::f64::consts::FRAC_1_SQRT_2, 0.0, std::f64::consts::FRAC_1_SQRT_2),
            },
        }],
    }
}

fn target_model() -> AssetManifest {
    let [x, y, z] = PLANK_HALF;
    hull_model("target-hull", Some((Pose { position: PLANK_MIDDLE.into(), ..Pose::IDENTITY }, cuboid(x, y, z))))
}

fn object(name: String, layer: Layer, shape: Shape, pose: Pose, mass: f64) -> Object {
    let body = BodyDesc {
        kind: BodyKind::Dynamic,
        layer,
        shape,
        pose,
        motion: Motion::default(),
        mass,
        center_of_mass: None,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    };
    Object { name, body, float: None, model: None, push: None }
}

fn hull(name: &str, model: &str, pose: Pose) -> Object {
    let hull = object(name.into(), Layer::Hull, Shape::FromModel, pose, 3.5e6);
    Object { model: Some(model.into()), ..hull }
}

/// Two columns of five, `x` metres to either side of the middle and `z` metres towards the stern.
fn crates(deck: f64, x: f64, z: f64) -> impl Iterator<Item = Object> {
    (0..10u8).map(move |i| {
        let x = if i < 5 { -x } else { x };
        let pose = at(x, deck + 0.4 + 0.8 * f64::from(i % 5), z);
        object(format!("crate_{i:02}"), Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0)
    })
}

/// The test sea as it is `start` seconds into its life.
fn sea_from(start: f64) -> SeaState {
    let mut sea = SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap();
    for wave in &mut sea.waves {
        let frequency = (GRAVITY * std::f64::consts::TAU / wave.wavelength).sqrt();
        wave.phase = (wave.phase - frequency * start) % std::f64::consts::TAU;
    }
    sea
}

fn camera(name: &str, follow: Follow, position: [f64; 3], look_at: [f64; 3], fov_deg: f64) -> Camera {
    Camera { name: name.into(), follow, position: position.into(), look_at: look_at.into(), fov_deg, path: Vec::new() }
}

fn scene(sea: &str, duration: f64, objects: Vec<Object>) -> Scenario {
    let ship = || Follow::FollowPosition("hull".into());
    let aboard = || Follow::FollowPose("hull".into());
    Scenario {
        seed: 1,
        duration,
        sea: sea.into(),
        objects,
        characters: Vec::new(),
        events: Vec::new(),
        cameras: vec![
            camera("outside", ship(), [45.0, 18.0, -45.0], [0.0, 0.0, 0.0], 50.0),
            camera("deck", aboard(), [4.5, 3.0, 14.0], [0.0, 1.2, -4.0], 60.0),
        ],
        shots: ["outside", "deck"].map(|camera| Shot { at: 5.0, camera: camera.into() }).into(),
        light: Light::Noon,
        look: None,
    }
}

/// `y` and `z` are centimetres from the middle of the plank.
fn fire_at(at: f64, y: f64, z: f64) -> Event {
    Event::FireAt {
        at,
        from: "hull".into(),
        offset: MUZZLE,
        target: "target".into(),
        point: DVec3::new(PLANK_MIDDLE[0], (PLANK_MIDDLE[1] * 100.0 + y) / 100.0, z / 100.0),
        speed: 400.0,
        radius: 0.08,
        mass: 14.5,
    }
}

/// Someone 1.8 m tall. The position is where they stand on the deck.
fn person(name: &str, x: f64, z: f64) -> Person {
    let value = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(x, DECK, z) };
    Person { name: name.into(), value, model: None }
}

fn walk(at: f64, x: f64, z: f64) -> Event {
    let input = CharacterInput { walk: DVec3::new(x, 0.0, z), jump: false };
    Event::Walk { at, character: "sailor".into(), input }
}

const FINAL: &str = "The Milestone 1 scene: two brigs, crates, a broadside and people, in a gentle sea.
// STAND-INS: the people are named stand_in_ and drawn as red capsules until the Characters lane's sailor lands.
// `film` is the camera for the short video. Its path needs a renderer that asks `Camera::view`.";
const STRESS: &str = "The Milestone 1 scene in the full test sea, which is rough for a ship of 30 m.";

/// The test sea is made for the 56 m hull and rolls the brig to 32 degrees. In this one it is 16.
fn gentle() -> SeaState {
    let mut sea = SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap();
    // Divided last, to keep the numbers in the file short.
    sea.waves.iter_mut().for_each(|wave| wave.amplitude = wave.amplitude * 40.0 / 100.0);
    sea
}

/// Two of the cooker's test ships, 50 m apart. Heights are above the waterline, where her origin is.
fn final_scene(sea: &str) -> Scenario {
    let model = "../assets/cooked/test_ship/test_ship";
    let brig = |name: &str, x: f64| {
        let ship = hull(name, model, at(x, 0.0, 0.0));
        Object { body: BodyDesc { mass: 344_700.0, ..ship.body }, ..ship }
    };
    let mut objects = vec![brig("brig", 0.0), brig("target", 50.0)];
    // Six on deck and four on top of those, clear of the hatch and the masts.
    let low = [-6.0, 3.0, 6.0].map(|z| (2.02, z));
    let high = [3.0, 6.0].map(|z| (2.84, z));
    for (y, z) in low.into_iter().chain(high) {
        for x in [-2.0, 2.0] {
            let name = format!("crate_{:02}", objects.len() - 2);
            objects.push(object(name, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(x, y, z), 20.0));
        }
    }
    let mut scene = scene(sea, 60.0, objects);

    let stand_in = |name: &str, x, y, z| {
        let value = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(x, y, z) };
        Person { name: format!("stand_in_{name}"), value, model: None }
    };
    scene.characters = vec![
        stand_in("walker", 1.0, 1.7, -4.0),
        stand_in("helm", 0.0, 1.75, 11.0),
        // On the lower deck, for the view inside the dry hull.
        stand_in("below", 0.0, -0.45, 4.0),
    ];
    let walk = |at: f64, z: f64| {
        let input = CharacterInput { walk: DVec3::new(0.0, 0.0, z), jump: false };
        Event::Walk { at, character: "stand_in_walker".into(), input }
    };
    scene.events = vec![walk(8.0, 1.4), walk(13.0, 0.0), walk(25.0, -1.4), walk(30.0, 0.0)];
    // Her six starboard gun ports, one after another.
    let sockets = AssetManifest::load(&folder().join(format!("{model}.model.ron"))).unwrap().sockets;
    let ports = [-7.0, -4.0, -1.0, 0.2, 3.0, 6.0].into_iter().enumerate().map(|(i, z)| {
        let name = format!("cannon_starboard_{:02}", i + 1);
        (sockets.iter().find(|socket| socket.name == name).unwrap().pose.position, z)
    });
    scene.events.extend((0..6u8).zip(ports).map(|(i, (muzzle, z))| Event::FireAt {
        at: (150.0 + 4.0 * f64::from(i)) / 10.0,
        from: "brig".into(),
        offset: muzzle,
        target: "target".into(),
        // Between the target's own ports, on her pale stripe.
        point: DVec3::new(-3.9, 1.9, z),
        speed: 400.0,
        radius: 0.08,
        mass: 14.5,
    }));

    let level = |name: &str| Follow::FollowPosition(name.into());
    let aboard = |name: &str| Follow::FollowPose(name.into());
    scene.cameras = vec![
        camera("both", level("brig"), [8.0, 12.0, 52.0], [23.0, 3.0, 0.0], 48.0),
        camera("waterline", level("brig"), [-16.0, 1.6, -20.0], [0.0, 2.0, -4.0], 50.0),
        camera("deck", aboard("brig"), [-2.6, 4.2, 12.5], [0.3, 1.8, -6.0], 65.0),
        camera("below", aboard("brig"), [0.0, 1.1, 11.0], [0.0, 0.3, -6.0], 70.0),
        camera("crates", aboard("brig"), [0.2, 3.4, -1.0], [-1.5, 2.0, 5.0], 60.0),
        camera("above", level("brig"), [25.0, 70.0, 0.1], [25.0, 0.0, 0.0], 50.0),
        camera("broadside", level("brig"), [-9.0, 8.0, 13.0], [32.0, 1.0, -4.0], 48.0),
        camera("hits", level("target"), [-11.0, 3.2, 4.0], [-3.9, 1.7, -0.5], 60.0),
        camera("far_water", level("brig"), [-6.0, 16.0, 14.0], [-400.0, 0.0, -300.0], 60.0),
        camera("spyglass", level("target"), [-300.0, 6.0, 260.0], [0.0, 3.0, 0.0], 6.0),
    ];
    // While the guns fire. The first ball needs an eighth of a second to cross.
    let shots = [
        ("both", 15.5),
        ("waterline", 12.0),
        ("deck", 11.0),
        ("below", 12.0),
        ("crates", 12.0),
        ("above", 20.0),
        ("broadside", 15.05),
        ("hits", 18.0),
        ("far_water", 20.0),
        ("spyglass", 20.0),
    ];
    scene.shots = shots.map(|(camera, at)| Shot { at, camera: camera.into() }).into();
    scene.cameras.push(film());
    scene
}

/// 25 s: in from far off, along her side at the water, up over the deck, past the helm as she fires, and back out.
fn film() -> Camera {
    let key = |at, position: [f64; 3], look_at: [f64; 3], fov_deg| CameraKey {
        at,
        position: position.into(),
        look_at: look_at.into(),
        fov_deg,
    };
    let path = vec![
        key(0.0, [-55.0, 16.0, -60.0], [10.0, 3.0, 0.0], 45.0),
        key(5.0, [-16.0, 2.6, -22.0], [0.0, 3.0, -2.0], 50.0),
        key(9.0, [-9.0, 7.0, 6.0], [0.0, 2.0, -2.0], 55.0),
        key(13.0, [-7.0, 8.0, 16.0], [14.0, 1.5, -4.0], 55.0),
        key(18.0, [-9.0, 8.0, 13.0], [32.0, 1.0, -4.0], 48.0),
        key(25.0, [6.0, 13.0, 50.0], [23.0, 3.0, 0.0], 48.0),
    ];
    let still = camera("film", Follow::FollowPosition("brig".into()), [-55.0, 16.0, -60.0], [10.0, 3.0, 0.0], 45.0);
    Camera { path, ..still }
}

// ---- Milestone 2: ship and shore. Places are given as the ship sees them: x to starboard, z astern, y up from
// the sea. She heads west-southwest, so that the low sun in the west strikes her starboard side at an angle.

/// A third of a turn. Sine and cosine written out, because the last digit differs between systems.
fn heading() -> DQuat {
    DQuat::from_xyzw(0.0, 0.8660254037844386, 0.0, 0.5)
}

fn seen_from_ship(x: f64, y: f64, z: f64) -> DVec3 {
    let (sin, cos) = (0.8660254037844386, -0.5);
    DVec3::new(cos * x + sin * z, y, cos * z - sin * x)
}

/// Water's edge, metres to port of the ship's course.
const SHORE: f64 = -70.0;

/// Six-sided blocks between a front and a back edge, each a line of points `z, y` at a given x, down to y = -12.
fn ground(edges: &[(f64, [f64; 5])]) -> Shape {
    let along = [-260.0, -130.0, -20.0, 90.0, 260.0];
    let mut parts = Vec::new();
    for pair in edges.windows(2) {
        for i in 0..4 {
            let corner = |(x, heights): &(f64, [f64; 5]), i: usize| DVec3::new(*x, heights[i], along[i]);
            let top = [corner(&pair[0], i), corner(&pair[0], i + 1), corner(&pair[1], i), corner(&pair[1], i + 1)];
            let points = top.iter().chain(&top.map(|p| DVec3::new(p.x, -12.0, p.z))).map(|p| p.as_vec3()).collect();
            parts.push((Pose::IDENTITY, Shape::Hull { points }));
        }
    }
    Shape::Compound { parts }
}

/// Four walls' worth of block, a pitched roof with eaves, and a slip into the water.
fn boathouse() -> Shape {
    let roof = [(3.5, 3.0), (-3.5, 3.0), (0.0, 6.2)];
    let points = roof.iter().flat_map(|&(z, y)| [-5.6, 5.6].map(|x| Vec3::new(x, y, z))).collect();
    let slip = [(5.0, 0.1), (17.0, -2.4)];
    let slip = slip
        .iter()
        .flat_map(|&(x, y)| [(-1.6, y), (1.6, y), (-1.6, y - 0.4), (1.6, y - 0.4)].map(|(z, y)| Vec3::new(x, y, z)));
    Shape::Compound {
        parts: vec![
            (at(0.0, 1.0, 0.0), cuboid(5.0, 2.0, 3.0)),
            (Pose::IDENTITY, Shape::Hull { points }),
            (Pose::IDENTITY, Shape::Hull { points: slip.collect() }),
        ],
    }
}

/// Both ships have the same collisions, balance and floating, so the same run. Only the picture differs.
/// `views` are the cameras that take pictures.
fn ship_and_shore(model: &str, shore_models: bool, views: &[&str]) -> String {
    let fixed = |name: &str, shape: Shape, x: f64, y: f64, z: f64| {
        let pose = Pose { position: seen_from_ship(x, y, z), rotation: heading() };
        let thing = object(name.into(), Layer::World, shape, pose, 0.0);
        Object { body: BodyDesc { kind: BodyKind::Static, ..thing.body }, ..thing }
    };
    // Heights at five places along the shore: below the water, its edge, the top of the beach, a bank, a hill.
    let shore = ground(&[
        (SHORE + 44.0, [-8.0; 5]),
        (SHORE + 16.0, [-3.0; 5]),
        (SHORE, [-0.1, 0.2, 0.0, 0.1, -0.2]),
        (SHORE - 16.0, [2.4, 2.0, 2.2, 2.6, 2.2]),
        (SHORE - 26.0, [5.0, 4.0, 3.2, 4.6, 6.0]),
        (SHORE - 130.0, [22.0, 17.0, 11.0, 15.0, 26.0]),
        (SHORE - 300.0, [30.0, 38.0, 24.0, 20.0, 34.0]),
    ]);

    let speed = 3.5;
    let mass = 344_723.0;
    let ship = hull("ship", model, Pose { position: DVec3::ZERO, rotation: heading() });
    let motion = Motion { linear: seen_from_ship(0.0, 0.0, -speed), angular: DVec3::ZERO };
    // Balances the water's drag of 0.15 per second.
    let push = Push {
        force: DVec3::new(0.0, 0.0, -0.15 * mass * speed),
        at: DVec3::new(0.0, 0.411813, -0.286077),
        sails: Some(sails()),
    };
    let ship = Object { body: BodyDesc { mass, motion, ..ship.body }, push: Some(push), ..ship };

    let mut scene = scene(
        "m2_breeze_wind.sea.ron",
        30.0,
        vec![ship, fixed("shore", shore, 0.0, 0.0, 0.0), fixed("boathouse", boathouse(), SHORE - 13.0, 1.6, 46.0)],
    );
    if shore_models {
        // Pebbles, grass and gear, which only the model has. Too fine to see from the ship.
        if views.contains(&"c_shore") {
            scene.objects.push(fixed("beach", Shape::FromModel, 0.0, 0.0, 0.0));
        }
        for thing in &mut scene.objects[1..] {
            thing.body.shape = Shape::FromModel;
            thing.model = Some(format!("../out/{0}/{0}", thing.name));
        }
    }
    let man = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: seen_from_ship(2.1, 1.7, -5.0) };
    scene.characters =
        vec![Person { name: "man".into(), value: man, model: Some("../assets/cooked/public_man/public_man".into()) }];

    // Half a step at the start turns him from the bow towards view B and the sea.
    let walk = |at: f64, way: DVec3| {
        let input = CharacterInput { walk: way, jump: false };
        Event::Walk { at, character: "man".into(), input }
    };
    scene.events = vec![walk(0.0, seen_from_ship(0.6, 0.0, 0.8)), walk(0.25, DVec3::ZERO)];

    let around = |p: [f64; 3]| seen_from_ship(p[0], p[1], p[2]).to_array();
    let level = || Follow::FollowPosition("ship".into());
    scene.cameras = vec![
        // Low over the water off her starboard bow. Rigged, she is 22 m high and reaches 23 m ahead of her middle.
        camera("a_ship", level(), around([31.0, 2.2, -37.0]), around([0.0, 9.6, -4.0]), 36.0),
        camera("b_deck", Follow::FollowPose("ship".into()), [-1.3, 3.2, 2.6], [1.0, 2.7, -5.0], 60.0),
        camera("c_shore", Follow::World, around([SHORE - 4.0, 2.5, 18.0]), around([SHORE - 5.5, 2.7, 46.0]), 50.0),
    ];
    scene.shots = views.iter().map(|camera| Shot { at: 10.0, camera: camera.to_string() }).collect();
    scene.light = Light::Sunset;
    scene.look = Some("../assets/looks/sea.look.ron".into());

    let mut out = String::new();
    for line in text(SHIP_AND_SHORE, 2, &scene).lines() {
        if let Some((_, swap)) = SWAPS.iter().find(|(start, _)| line.trim_start().starts_with(start)) {
            let indent = &line[..line.len() - line.trim_start().len()];
            swap.lines().for_each(|swap| out += &format!("{indent}// {}\n", swap.trim()));
        }
        out += &format!("{line}\n");
    }
    out
}

/// The eight sails of the detailed brig, 333 m², measured from her model: middle, and area facing starboard, up and
/// ahead. Past her at 3.7 m/s, the wind of 8 m/s from 30 degrees off the stern is left with 5.1 m/s.
fn sails() -> Sails {
    let each = [
        ([-2.9, 6.8, 7.0], [30.9, 4.1, 16.9]),
        ([-1.5, 9.0, -14.2], [33.1, 12.5, 6.1]),
        ([-0.5, 6.7, -8.3], [6.5, 7.8, 35.0]),
        ([-0.5, 13.2, 2.0], [7.5, 7.1, 33.6]),
        ([-1.5, 8.4, -12.6], [29.8, 8.8, 7.5]),
        ([-0.5, 12.0, -8.5], [6.1, 6.2, 27.9]),
        ([-0.4, 18.1, 2.0], [3.7, 3.9, 17.7]),
        ([-0.4, 16.5, -8.4], [3.2, 3.0, 15.1]),
    ];
    let each = each.map(|(at, area)| Sail { at: at.into(), area: area.into() }).into();
    Sails { wind: 5.1, coefficient: 1.17, each }
}

const PLAIN: &str = "../assets/cooked/test_ship/test_ship";
const DETAILED: &str = "../out/detailed_ship/detailed_ship";

const SHIP_AND_SHORE: &str =
    "Milestone 2, ship and shore. The three fixed views, in the light of `light` below or of --light:
// cargo xtask shot scenarios/m2.scenario.ron --light sunset    (then noon, then overcast)
// No stand-ins are left in the detailed ones.";

/// Notes put above the line that starts like this.
const SWAPS: [(&str, &str); 2] = [
    ("sea:", "The wake needs no line: it follows from the ship's speed."),
    (
        "(name: \"ship\"",
        "m2.scenario.ron has the plain ship and a bare shore. m2_detailed.scenario.ron (views A and B) and
        m2_detailed_shore.scenario.ron (view C, with the beach) have the detailed models, which have to be made first:
        `npm run detailed-ship` and `npm run shore` in tools/cooker. Nothing else differs.
        `push` stands in for her sails: it keeps her at 3.5 to 4 m/s.",
    ),
];

/// Mean wind over 10 minutes, 10 m above the water, m/s, and where it blows to, degrees clockwise from north.
/// Both seas follow from these two. She heads 240, so it comes over her starboard quarter, slanting onto the shore.
const WIND_SPEED_10M: f64 = 8.0;
const WIND_HEADING: f64 = 210.0;

/// What that wind raises over 40 km, as a few waves: 0.9 m from trough to crest for the highest third.
fn breeze() -> SeaState {
    let wave = |amplitude: f64, wavelength, off_the_wind: f64, phase| Wave {
        // Waves grow with the square of the wind.
        amplitude: amplitude * (WIND_SPEED_10M / 8.0).powi(2),
        wavelength,
        heading_deg: WIND_HEADING + off_the_wind,
        steepness: 0.8,
        phase,
    };
    SeaState {
        waves: vec![
            wave(0.20, 34.0, -5.0, 0.0),
            wave(0.17, 25.0, 20.0, 1.9),
            wave(0.13, 18.0, -27.0, 4.2),
            wave(0.10, 13.0, 6.0, 0.7),
            wave(0.07, 9.0, 35.0, 2.8),
            wave(0.05, 6.5, -15.0, 5.1),
        ],
        wind: None,
    }
}

/// The same wind for the spectral sea of L7, as text.
fn breeze_as_wind() -> String {
    format!(
        "// The same wind as m2_breeze.sea.ron, for the spectral sea.
// Written by crates/eng-sim/tests/scenes.rs. Change it there.
(wind: Some((
    wind_speed_10m: {WIND_SPEED_10M:?},
    heading_deg: {WIND_HEADING:?},
    fetch: 40000.0,
    seed: 1,
    sharpness: 1.0,
    swell: [(height: 0.4, period: 8.0, heading_deg: 185.0)],
)))
"
    )
}

fn files() -> Vec<(String, String)> {
    let ship = |model: &str, pose| hull("hull", model, pose);
    let level = at(0.0, DECK, 0.0);
    let with_crates =
        |hull: Object, deck: f64, z: f64| std::iter::once(hull).chain(crates(deck, 1.0, z)).collect::<Vec<_>>();

    // Dropped from 30 cm too high, so that settling is tested too.
    let calm =
        scene("../calm.sea.ron", 30.0, with_crates(ship("../test-hull", at(0.0, DECK + 0.3, 0.0)), DECK + 0.3, -8.0));

    // 20 degrees about the length of the ship. Written out, because sine differs in the last digit between systems.
    let tilt = DQuat::from_xyzw(0.0, 0.0, 0.17364817766693033, 0.984807753012208);
    let tilted = Pose { rotation: tilt, ..level };
    let heel = scene("../calm.sea.ron", 90.0, vec![ship("../test-hull", tilted)]);

    // Where the stacks stand decides how they topple, and one lucky topple proves nothing. So there are four.
    let waves = |z| scene("../m1.sea.ron", 60.0, with_crates(ship("../test-hull", level), DECK, z));

    let target = |model: &str| hull("target", model, at(TARGET_X, DECK, 0.0));
    let mut volley = scene("../m1.sea.ron", 110.0, vec![ship("../test-hull", level), target("../target-hull")]);
    // Ten rows of ten, spread over the plank. The times drift through the wave periods and the steps.
    volley.events = (0..100u8)
        .map(|i| {
            // Whole centimetres, divided last, keep the numbers in the file short.
            let spread = |n: u8| f64::from(n) * 50.0 - 225.0;
            fire_at((500.0 + f64::from(i) * 103.0) / 100.0, spread(i / 10), spread(i % 10))
        })
        .collect();

    // One walks about and stops in different places, one stands against the side, one between the crate stacks.
    let mut people = scene("../m1.sea.ron", 300.0, with_crates(ship("../test-hull", level), DECK, -8.0));
    people.characters =
        vec![person("sailor", 0.0, 6.0), person("by_the_side", 6.35, 12.0), person("by_the_crates", 0.0, -8.0)];
    // 6 s of walking each, then 34 s of standing. The directions are the world's, and the ship turns under them.
    let ways = [(0.0, -1.4), (0.0, 1.4), (1.4, 0.0), (-1.4, 0.0), (0.0, 1.4), (1.4, 0.0), (0.0, -1.4)];
    people.events = (0..7u8)
        .zip(ways)
        .flat_map(|(i, (x, z))| {
            let start = 20.0 + 40.0 * f64::from(i);
            [walk(start, x, z), walk(start + 6.0, 0.0, 0.0)]
        })
        .collect();

    // Falling crates hit these people, and some stay there. Each scene starts at another moment of the sea, which
    // decides where the stacks fall. One person each, because they would shield each other.
    let beside_crates = [
        ("leaned_on_1", 39.0, 0.0, 0.0),
        ("leaned_on_2", 65.0, 2.75, 0.3),
        ("leaned_on_3", 52.0, 3.0, 0.0),
        ("leaned_on_4", 0.0, 4.5, -0.3),
        ("knocked_1", 52.0, 5.5, 0.0),
        ("knocked_2", 0.0, 3.0, 0.0),
    ];
    let beside_crates = beside_crates.map(|(name, start, x, z)| {
        let sea = format!("m1_from_{start}s.sea.ron");
        let objects = std::iter::once(ship("../test-hull", level)).chain(crates(DECK, 2.0, 0.0)).collect();
        let mut scene = scene(&sea, 300.0, objects);
        scene.characters = vec![person("sailor", x, z)];
        (name, sea, sea_from(start), scene)
    });

    let mut files = vec![
        (
            "test-hull.model.ron".into(),
            text("The test hull. Its .glb doesn't exist: draw the colliders.", 3, &hull_model("test-hull", None)),
        ),
        (
            "target-hull.model.ron".into(),
            text("The test hull with a 6 x 6 m plank, 5 cm thick, on its port rail.", 3, &target_model()),
        ),
        ("m2.scenario.ron".into(), ship_and_shore(PLAIN, false, &["a_ship", "b_deck", "c_shore"])),
        ("m2_detailed.scenario.ron".into(), ship_and_shore(DETAILED, true, &["a_ship", "b_deck"])),
        ("m2_detailed_shore.scenario.ron".into(), ship_and_shore(DETAILED, true, &["c_shore"])),
        ("m2_breeze_wind.sea.ron".into(), breeze_as_wind()),
        ("m2_breeze.sea.ron".into(), text("A fresh breeze near a shore, about 1 m high.", 2, &breeze())),
        (
            "m1_gentle.sea.ron".into(),
            text("m1.sea.ron with waves 0.4 times as high, for the small brig.", 2, &gentle()),
        ),
        ("m1.scenario.ron".into(), text(FINAL, 2, &final_scene("m1_gentle.sea.ron"))),
        ("m1_stress.scenario.ron".into(), text(STRESS, 2, &final_scene("m1.sea.ron"))),
        ("gates/calm.scenario.ron".into(), text("Gates 4 and 6: hull and crates in calm water.", 2, &calm)),
        ("gates/heel.scenario.ron".into(), text("A hull let go at 20 degrees returns to level.", 2, &heel)),
        ("gates/volley.scenario.ron".into(), text("Gate 7: 100 shots at the plank, both ships moving.", 2, &volley)),
        (
            "gates/people.scenario.ron".into(),
            text("Gate 8: standing and walking for 5 minutes in the test sea.", 2, &people),
        ),
    ];
    let waves = [("1", -18.0), ("2", -6.0), ("3", 6.0), ("4", 18.0)].map(|(n, z)| (n, waves(z)));
    let about = "Gates 4 and 6: hull and crates in the test sea. The four differ in where the crates stand.";
    for (name, sea_file, sea, scene) in beside_crates {
        files.push((["gates/", &sea_file].concat(), text("m1.sea.ron, but it starts later.", 2, &sea)));
        let name = format!("gates/people_{name}.scenario.ron");
        files.push((name, text("Gate 8: crates fall against someone.", 2, &scene)));
    }
    files.extend(waves.map(|(n, scene)| (["gates/waves_", n, ".scenario.ron"].concat(), text(about, 2, &scene))));
    files
}

/// `depth` is how far lists are split into lines.
fn text(about: &str, depth: usize, value: &impl serde::Serialize) -> String {
    let style = PrettyConfig::new().depth_limit(depth).new_line("\n").extensions(Extensions::IMPLICIT_SOME);
    let body = ron::ser::to_string_pretty(value, style).unwrap();
    let body = body.strip_prefix("#![enable(implicit_some)]\n").unwrap();
    format!(
        "#![enable(implicit_some)]\n// {about}\n// Written by crates/eng-sim/tests/scenes.rs. Change it there.\n{body}\n"
    )
}

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios")
}

#[test]
fn scene_files_match_the_fixed_definitions() {
    for (name, wanted) in files() {
        // Git may check text files out with Windows line ends.
        let found = std::fs::read_to_string(folder().join(&name)).unwrap_or_default().replace("\r\n", "\n");
        assert!(found == wanted, "{name} differs. Run: cargo test -p eng-sim --test scenes -- --ignored");
    }
}

#[test]
#[ignore = "writes the scene files"]
fn write_the_scene_files() {
    std::fs::create_dir_all(folder().join("gates")).unwrap();
    for (name, text) in files() {
        std::fs::write(folder().join(name), text).unwrap();
    }
}
