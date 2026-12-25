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
    Object { name, body, float: None, model: None }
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
    Camera { name: name.into(), follow, position: position.into(), look_at: look_at.into(), fov_deg }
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
fn person(name: &str, x: f64, z: f64) -> Named<CharacterDesc> {
    let value = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(x, DECK, z) };
    Named { name: name.into(), value }
}

fn walk(at: f64, x: f64, z: f64) -> Event {
    let input = CharacterInput { walk: DVec3::new(x, 0.0, z), jump: false };
    Event::Walk { at, character: "sailor".into(), input }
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
    // Fore, aft, into the starboard side, into the port side: 6 s each, then 34 s of standing.
    let ways = [(0.0, -1.4), (0.0, 1.4), (1.4, 0.0), (-1.4, 0.0), (0.0, 1.4), (1.4, 0.0), (0.0, -1.4)];
    people.events = (0..7u8)
        .zip(ways)
        .flat_map(|(i, (x, z))| {
            let start = 20.0 + 40.0 * f64::from(i);
            [walk(start, x, z), walk(start + 6.0, 0.0, 0.0)]
        })
        .collect();

    // Falling crates come to rest against these people. Each scene starts at another moment of the sea, which
    // decides where the stacks fall. The sailor stands where a review of P2 found trouble, the other where a
    // crate stays against them for minutes.
    let beside_crates = [
        (39.0, (4.0, 0.3), (0.0, 0.0)),
        (65.0, (2.75, 0.3), (4.5, -0.3)),
        (52.0, (3.0, 0.0), (5.5, 0.0)),
        (0.0, (3.0, 0.0), (4.5, -0.3)),
    ];
    let beside_crates = beside_crates.map(|(start, sailor, other)| {
        let sea = format!("m1_from_{start}s.sea.ron");
        let objects = std::iter::once(ship("../test-hull", level)).chain(crates(DECK, 2.0, 0.0)).collect();
        let mut scene = scene(&sea, 300.0, objects);
        scene.characters = vec![person("sailor", sailor.0, sailor.1), person("leaned_on", other.0, other.1)];
        (sea, sea_from(start), scene)
    });

    let mut objects = with_crates(ship("test-hull", level), DECK, -8.0);
    objects.push(target("target-hull"));
    let mut full = scene("m1.sea.ron", 30.0, objects);
    full.characters.push(person("sailor", 0.0, 6.0));
    full.events = vec![walk(8.0, 0.0, -1.4), walk(13.0, 1.4, 0.0), walk(16.0, 0.0, 0.0)];
    full.events.extend((0..6u8).map(|i| fire_at(10.0 + 3.0 * f64::from(i), 0.0, f64::from(i) * 80.0 - 200.0)));
    full.cameras.push(camera(
        "both",
        Follow::FollowPosition("hull".into()),
        [30.0, 22.0, 75.0],
        [30.0, 0.0, 0.0],
        50.0,
    ));
    full.cameras.push(camera("below", Follow::FollowPose("hull".into()), [0.0, -2.5, 24.0], [0.0, -5.0, 0.0], 70.0));
    full.shots = ["both", "outside", "deck", "below"].map(|camera| Shot { at: 10.05, camera: camera.into() }).into();

    let mut files = vec![
        (
            "test-hull.model.ron".into(),
            text("The test hull. Its .glb doesn't exist: draw the colliders.", 3, &hull_model("test-hull", None)),
        ),
        (
            "target-hull.model.ron".into(),
            text("The test hull with a 6 x 6 m plank, 5 cm thick, on its port rail.", 3, &target_model()),
        ),
        ("m1.scenario.ron".into(), text("The whole Milestone 1 scene.", 2, &full)),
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
    for (i, (sea_file, sea, scene)) in beside_crates.into_iter().enumerate() {
        files.push((["gates/", &sea_file].concat(), text("m1.sea.ron, but it starts later.", 2, &sea)));
        let name = format!("gates/people_beside_crates_{}.scenario.ron", i + 1);
        files.push((name, text("Gate 8: crates fall against someone and stay there.", 2, &scene)));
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
