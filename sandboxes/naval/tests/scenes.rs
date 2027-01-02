//! Writes the Milestone 1 scenes from the fixed definitions, and checks that the files still match.
//! After changing something here: `cargo test -p naval --test scenes -- --ignored`

use eng_assets::*;
use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use eng_sim::*;
use naval::{PLANK_HALF, PLANK_MIDDLE};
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
        pieces: None,
        lods: Vec::new(),
        colliders: Some(Shape::Compound { parts }),
        ground: None,
        center_of_mass: Some(DVec3::new(0.0, -5.0, 0.0)),
        float: Some(HullFloat {
            columns: HullFloat::box_columns(min, max, 5, 12),
            // One number damps both heave and roll. At 0.4 both are at 12 to 13% of critical. Real hulls sit
            // at roughly 5 to 10% in roll and 20 to 40% in heave, so this is between the two. More would hide
            // roll: 0.8 gives the least roll of all in the test sea, 8 degrees against 11.
            drag_vertical: 0.4,
            drag_horizontal: 0.15,
            slices: None,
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
        holes: Vec::new(),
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
    Object {
        name,
        body,
        float: None,
        model: None,
        ladders: Vec::new(),
        push: None,
        loose: None,
        paint: None,
        pieces: None,
    }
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

/// The test sea with waves twice as high that come more from the side, from `start` seconds into its life. The test sea
/// alone hardly slides a crate on the test hull.
fn rough_from(start: f64) -> SeaState {
    let mut sea = sea_from(start);
    for wave in &mut sea.waves {
        wave.amplitude *= 2.0;
        wave.heading_deg -= 40.0;
    }
    sea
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

/// Starting here, it moves the test hull at least as much as the test sea did while waves only pushed her up. Compared
/// were tilt, roll, pitch, height, and sideways and upward acceleration on deck, over 1, 2, 5 and 10 minutes. Not
/// everything is harder: she pitches less fast. The `lifted_*` scenes still test that.
fn rough() -> SeaState {
    rough_from(96.0)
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
        sea: Some(sea.into()),
        materials: None,
        objects,
        joints: Vec::new(),
        characters: Vec::new(),
        enclosures: Vec::new(),
        day: None,
        events: Vec::new(),
        cameras: vec![
            camera("outside", ship(), [45.0, 18.0, -45.0], [0.0, 0.0, 0.0], 50.0),
            camera("deck", aboard(), [4.5, 3.0, 14.0], [0.0, 1.2, -4.0], 60.0),
        ],
        shots: ["outside", "deck"].map(|camera| Shot { at: 5.0, camera: camera.into() }).into(),
        light: Light::Noon,
        lamps: vec![],
        look: None,
    }
}

/// `y` and `z` are centimetres from the middle of the plank.
fn fire_at(at: f64, y: f64, z: f64) -> Event {
    Event::LaunchAt {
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
    Person { name: name.into(), value, speed: 1.4, model: None, stands: None }
}

fn walk(at: f64, x: f64, z: f64) -> Event {
    let input = CharacterInput { walk: DVec3::new(x, 0.0, z), ..Default::default() };
    Event::Walk { at, character: "sailor".into(), input }
}

const FINAL: &str = "The Milestone 1 scene: two brigs, crates, a broadside and people, in a gentle sea.
// `film` is the camera for the short video: cargo xtask video scenarios/m1.scenario.ron --camera film --seconds 25";
const STRESS: &str = "The Milestone 1 scene in the full test sea, which is rough for a ship of 30 m.";

/// The test sea is made for the 56 m hull and rolls the brig to 12 degrees. In this one it is 6.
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

    let man = |name: &str, x, y, z| {
        let value = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(x, y, z) };
        Person {
            name: name.into(),
            value,
            speed: 1.4,
            stands: None,
            model: Some("../assets/cooked/public_man/public_man".into()),
        }
    };
    scene.characters = vec![
        man("walker", 1.0, 1.7, -4.0),
        man("helm", 0.0, 1.75, 11.0),
        // On the lower deck, for the view inside the dry hull.
        man("below", 0.0, -0.45, 4.0),
    ];
    let walk = |at: f64, z: f64| {
        let input = CharacterInput { walk: DVec3::new(0.0, 0.0, z), jump: false, ..Default::default() };
        Event::Walk { at, character: "walker".into(), input }
    };
    scene.events = vec![walk(8.0, 1.4), walk(13.0, 0.0), walk(25.0, -1.4), walk(30.0, 0.0)];
    // Her six starboard gun ports, one after another.
    let sockets = AssetManifest::load(&folder().join("scenarios").join(format!("{model}.model.ron"))).unwrap().sockets;
    let ports = [-7.0, -4.0, -1.0, 0.2, 3.0, 6.0].into_iter().enumerate().map(|(i, z)| {
        let name = format!("cannon_starboard_{:02}", i + 1);
        (sockets.iter().find(|socket| socket.name == name).unwrap().pose.position, z)
    });
    scene.events.extend((0..6u8).zip(ports).map(|(i, (muzzle, z))| Event::LaunchAt {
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
        camera("deck", aboard("brig"), [1.9, 4.6, 14.6], [-0.3, 1.6, -4.0], 62.0),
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

fn files() -> Vec<(String, String)> {
    let ship = |model: &str, pose| hull("hull", model, pose);
    let level = at(0.0, DECK, 0.0);
    let with_crates =
        |hull: Object, deck: f64, z: f64| std::iter::once(hull).chain(crates(deck, 1.0, z)).collect::<Vec<_>>();

    // Dropped from 30 cm too high, so that settling is tested too.
    let calm = scene(
        "../../../scenarios/calm.sea.ron",
        30.0,
        with_crates(ship("test-hull", at(0.0, DECK + 0.3, 0.0)), DECK + 0.3, -8.0),
    );

    // 20 degrees about the length of the ship. Written out, because sine differs in the last digit between systems.
    let tilt = DQuat::from_xyzw(0.0, 0.0, 0.17364817766693033, 0.984807753012208);
    let tilted = Pose { rotation: tilt, ..level };
    let heel = scene("../../../scenarios/calm.sea.ron", 90.0, vec![ship("test-hull", tilted)]);

    // Where the stacks stand decides how they topple, and one lucky topple proves nothing. So there are four.
    // A crate may not go overboard here, and in three of four places forward of the middle one does, or does after a tiny
    // nudge. These four keep all of them, and so do the places next to them. See `gates.rs`, which nudges them.
    let waves_in = |sea: &str, z| scene(sea, 60.0, with_crates(ship("test-hull", level), DECK, z));

    let target = |model: &str| hull("target", model, at(TARGET_X, DECK, 0.0));
    let mut volley = scene("m1_rough.sea.ron", 110.0, vec![ship("test-hull", level), target("target-hull")]);
    // Ten rows of ten, spread over the plank. The times drift through the wave periods and the steps.
    volley.events = (0..100u8)
        .map(|i| {
            // Whole centimetres, divided last, keep the numbers in the file short.
            let spread = |n: u8| f64::from(n) * 50.0 - 225.0;
            fire_at((500.0 + f64::from(i) * 103.0) / 100.0, spread(i / 10), spread(i % 10))
        })
        .collect();

    // One walks about and stops in different places, one stands against the side, one between the crate stacks.
    let mut people = scene("m1_rough.sea.ron", 300.0, with_crates(ship("test-hull", level), DECK, -8.0));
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
    // decides where the stacks fall. One person each, because they would shield each other. Of 507 such scenes these are
    // among the hardest for their place: two by the sides, four further in. Crates get 2 to 5 cm into people.
    // A nudged crate changes none of that.
    let rough_places = [
        ("leaned_on_1", 14.0, -2.75, -0.3),
        ("leaned_on_2", 28.0, -4.5, -0.3),
        ("leaned_on_3", 49.0, -5.5, 0.0),
        ("leaned_on_4", 91.0, 2.75, 0.3),
        ("knocked_1", 14.0, -5.5, -0.3),
        ("knocked_2", 28.0, -3.75, 0.3),
    ];
    let beside_crates = |sea: &str, x, z| {
        let objects = std::iter::once(ship("test-hull", level)).chain(crates(DECK, 2.0, 0.0)).collect();
        let mut scene = scene(sea, 300.0, objects);
        scene.characters = vec![person("sailor", x, z)];
        scene
    };
    let rough_places = rough_places.map(|(name, start, x, z)| {
        let sea = format!("m1_rough_from_{start}s.sea.ron");
        let scene = beside_crates(&sea, x, z);
        (name, sea, rough_from(start), scene)
    });

    // Paths from the root of the repo.
    let mut files = vec![
        (
            "sandboxes/naval/scenarios/test-hull.model.ron".into(),
            text("The test hull. Its .glb doesn't exist: draw the colliders.", 3, &hull_model("test-hull", None)),
        ),
        (
            "sandboxes/naval/scenarios/target-hull.model.ron".into(),
            text("The test hull with a 6 x 6 m plank, 5 cm thick, on its port rail.", 3, &target_model()),
        ),
        (
            "sandboxes/naval/scenarios/m1_rough.sea.ron".into(),
            text("m1.sea.ron with waves twice as high, from another side. For gates 4 and 6 to 8.", 2, &rough()),
        ),
        (
            "scenarios/m1_gentle.sea.ron".into(),
            text("m1.sea.ron with waves 0.4 times as high, for the small brig.", 2, &gentle()),
        ),
        ("scenarios/m1.scenario.ron".into(), text(FINAL, 2, &final_scene("m1_gentle.sea.ron"))),
        ("scenarios/m1_stress.scenario.ron".into(), text(STRESS, 2, &final_scene("m1.sea.ron"))),
        (
            "sandboxes/naval/scenarios/calm.scenario.ron".into(),
            text("Gates 4 and 6: hull and crates in calm water.", 2, &calm),
        ),
        (
            "sandboxes/naval/scenarios/heel.scenario.ron".into(),
            text("A hull let go at 20 degrees returns to level.", 2, &heel),
        ),
        (
            "sandboxes/naval/scenarios/volley.scenario.ron".into(),
            text("Gate 7: 100 shots at the plank, both ships moving.", 2, &volley),
        ),
        (
            "sandboxes/naval/scenarios/people.scenario.ron".into(),
            text("Gate 8: standing and walking for 5 minutes in a rough sea.", 2, &people),
        ),
    ];
    let waves = [("1", -21.0), ("2", 8.0), ("3", 14.0), ("4", 20.0)].map(|(n, z)| (n, waves_in("m1_rough.sea.ron", z)));
    let about = "Gates 4 and 6: hull and crates in a rough sea. The four differ in where the crates stand.";
    for (name, sea_file, sea, scene) in rough_places {
        files.push((
            ["sandboxes/naval/scenarios/", &sea_file].concat(),
            text("m1_rough.sea.ron, but it starts at another time.", 2, &sea),
        ));
        let name = format!("sandboxes/naval/scenarios/people_{name}.scenario.ron");
        files.push((name, text("Gate 8: crates fall against someone.", 2, &scene)));
    }
    files.extend(
        waves.map(|(n, scene)| {
            (["sandboxes/naval/scenarios/waves_", n, ".scenario.ron"].concat(), text(about, 2, &scene))
        }),
    );

    // The scenes from before waves pushed ships, played with those forces: see `src/lifted.rs`.
    let test_sea = "../../../scenarios/m1.sea.ron";
    let mut lifted = |name: &str, scene: Scenario| {
        let gates = match name {
            "volley" => "Gate 7: 100 shots at the plank",
            _ if name.starts_with("waves") => "Gates 4 and 6: hull and crates",
            "people" => "Gate 8: standing and walking",
            _ => "Gate 8: crates fall against someone",
        };
        let about = "with the forces of before waves pushed ships. Play it with `cargo xtask sim`.";
        let text = text(&format!("{gates}, {about}"), 2, &scene);
        files.push((format!("sandboxes/naval/scenarios/lifted_{name}.scenario.ron"), text));
    };
    for (name, z) in [("waves_1", -18.0), ("waves_2", -6.0), ("waves_3", 6.0), ("waves_4", 18.0)] {
        lifted(name, waves_in(test_sea, z));
    }
    lifted("volley", Scenario { sea: Some(test_sea.into()), ..volley });
    lifted("people", Scenario { sea: Some(test_sea.into()), ..people });
    let places = [
        ("leaned_on_1", 39.0, 0.0, 0.0),
        ("leaned_on_2", 65.0, 2.75, 0.3),
        ("leaned_on_3", 52.0, 3.0, 0.0),
        ("leaned_on_4", 0.0, 4.5, -0.3),
        ("knocked_1", 52.0, 5.5, 0.0),
        ("knocked_2", 0.0, 3.0, 0.0),
    ];
    for (name, start, x, z) in places {
        lifted(&format!("people_{name}"), beside_crates(&format!("m1_from_{start}s.sea.ron"), x, z));
    }
    for start in [0.0, 39.0, 52.0, 65.0] {
        let sea = text("m1.sea.ron, but it starts later.", 2, &sea_from(start));
        files.push((format!("sandboxes/naval/scenarios/m1_from_{start}s.sea.ron"), sea));
    }
    files
}

/// `depth` is how far lists are split into lines.
fn text(about: &str, depth: usize, value: &impl serde::Serialize) -> String {
    let style = PrettyConfig::new().depth_limit(depth).new_line("\n").extensions(Extensions::IMPLICIT_SOME);
    let body = ron::ser::to_string_pretty(value, style).unwrap();
    let body = body.strip_prefix("#![enable(implicit_some)]\n").unwrap();
    format!(
        "#![enable(implicit_some)]\n// {about}\n// Written by sandboxes/naval/tests/scenes.rs. Change it there.\n{body}\n"
    )
}

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn scene_files_match_the_fixed_definitions() {
    for (name, wanted) in files() {
        // Git may check text files out with Windows line ends.
        let found = std::fs::read_to_string(folder().join(&name)).unwrap_or_default().replace("\r\n", "\n");
        assert!(found == wanted, "{name} differs. Run: cargo test -p naval --test scenes -- --ignored");
    }
}

#[test]
#[ignore = "writes the scene files"]
fn write_the_scene_files() {
    for (name, text) in files() {
        std::fs::write(folder().join(name), text).unwrap();
    }
}
