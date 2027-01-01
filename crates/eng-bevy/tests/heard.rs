//! What is heard in a video fits what happens in it: how late, on which side, and how loud behind a wall.
//! Written from the plan (docs/specs/SOUND-AND-CONTROLS.md, step 5a) before the code. The same checks measure the sound
//! played here and that of finished videos.

use eng_audio::Sounds;
use eng_bevy::heard::Heard;
use eng_core::{DT, DVec3};
use eng_physics::PhysicsApi;
use eng_sim::{Sim, SimApi};
use std::path::{Path, PathBuf};
use std::process::Command;

const PLAIN: &str = include_str!("../../eng-audio/banks/plain.sounds.ron");
const RATE: f64 = 48_000.0;
const SPEED_OF_SOUND: f64 = 343.0;
/// How long every scene is played, and every video.
const SECONDS: f64 = 3.5;
/// Nothing at all is below the first, and whatever counts as heard is above the second.
const SILENT: f64 = 1e-6;
const HEARD: f64 = 1e-3;
const LEFT: usize = 0;
const RIGHT: usize = 1;
/// A crate let go 0.6 m above the ground lands after 0.35 s. Thrown up this fast, in m/s, it lands after 2 s. So the
/// sound of the first is over when the second lands.
const LET_GO: f64 = 0.0;
const THROWN_UP: f64 = 9.5;

/// The left and the right ear, 48,000 times a second.
type Clip = Vec<[f32; 2]>;
/// Plays a scene for a camera and maybe the ears of a person: here, or as a finished video.
type Record = fn(&Scene, &str, Option<&str>) -> Clip;
type Place = (f64, f64, f64);

/// The files of a scene, in a folder of its own.
struct Scene {
    folder: PathBuf,
    scenario: PathBuf,
}

impl Scene {
    /// Tests run side by side, so no two may use the same `name`.
    fn new(name: &str, scenario: &str, bank: &str, surfaces: &[(&str, &str)], weather: Option<&str>) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("heard").join(name);
        if folder.exists() {
            std::fs::remove_dir_all(&folder).unwrap();
        }
        let scene = Self { scenario: folder.join("test.scenario.ron"), folder };
        std::fs::create_dir_all(scene.sounds()).unwrap();
        let surfaces: String = surfaces.iter().map(|(object, of)| format!("\"{object}\": \"{of}\", ")).collect();
        std::fs::write(&scene.scenario, scenario).unwrap();
        std::fs::write(scene.sounds().join("test.sounds.ron"), bank).unwrap();
        std::fs::write(scene.sounds().join("test.surfaces.ron"), format!("{{{surfaces}}}")).unwrap();
        if let Some(weather) = weather {
            std::fs::write(scene.sounds().join("test.weather.ron"), weather).unwrap();
        }
        scene
    }

    fn sounds(&self) -> PathBuf {
        self.folder.join("sounds")
    }

    fn sim(&self) -> Sim {
        Sim::load(&self.scenario).unwrap()
    }

    fn heard(&self, camera: &str, person: Option<&str>) -> Result<Heard, String> {
        Heard::record(self.sim(), Sounds::load(&self.sounds()).unwrap(), camera, person)
    }

    /// When the simulation says that something lands.
    fn lands(&self, object: &str) -> f64 {
        let mut sim = self.sim();
        let place = sim.scenario().objects.iter().position(|o| o.name == object).unwrap();
        let body = sim.bodies()[place];
        for _ in 0..steps() {
            sim.step().unwrap();
            if sim.physics().contacts().iter().any(|c| c.started && [c.a, c.b].contains(&body)) {
                return sim.time();
            }
        }
        panic!("the {object} never lands");
    }
}

fn steps() -> usize {
    (SECONDS / DT).round() as usize
}

fn thing(name: &str, kind: &str, half: Place, middle: Place, up: f64) -> String {
    let (layer, mass) = if kind == "Static" { ("World", 0.0) } else { ("Prop", 200.0) };
    format!(
        r#"(name: "{name}", float: None, model: None, body: (kind: {kind}, layer: {layer}, mass: {mass:?},
        shape: Box(half: {half:?}), pose: (position: {middle:?}, rotation: (0.0, 0.0, 0.0, 1.0)),
        motion: (linear: (0.0, {up:?}, 0.0), angular: (0.0, 0.0, 0.0)),
        center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false)),
        "#
    )
}

fn ground(name: &str, half: Place, middle: Place) -> String {
    thing(name, "Static", half, middle, 0.0)
}

/// A crate of 200 kg and 1 m, 0.6 m above the ground.
fn falling(name: &str, x: f64, z: f64, up: f64) -> String {
    thing(name, "Dynamic", (0.5, 0.5, 0.5), (x, 1.1, z), up)
}

fn camera(name: &str, follow: &str, position: Place, look_at: Place) -> String {
    format!("(name: \"{name}\", follow: {follow}, position: {position:?}, look_at: {look_at:?}, fov_deg: 60.0),\n")
}

/// `people` are their names and where they stand.
fn scenario(objects: &[String], people: &[(&str, Place)], cameras: &[String]) -> String {
    let person = |(name, at): &(&str, Place)| {
        format!("(name: \"{name}\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: {at:?})),")
    };
    let people: String = people.iter().map(person).collect();
    let (objects, cameras) = (objects.concat(), cameras.concat());
    format!(
        "#![enable(implicit_some)]\n(seed: 1, duration: 10.0, events: [], shots: [],
        objects: [{objects}],\ncharacters: [{people}],\ncameras: [{cameras}])"
    )
}

/// One metal crate falls 10 m to the left of the first camera, and later one 171.5 m to its right. The person stands
/// 10 m from the far one and 171.5 m from the near one.
fn two_crates(name: &str, more: &[(&str, &str)]) -> Scene {
    let objects = [
        ground("near floor", (15.0, 1.0, 15.0), (-5.0, -1.0, 0.0)),
        ground("far floor", (15.0, 1.0, 15.0), (170.0, -1.0, 0.0)),
        falling("near crate", NEAR.x, NEAR.z, LET_GO),
        falling("far crate", FAR.x, FAR.z, THROWN_UP),
    ];
    let cameras = [
        camera("ahead", "World", (0.0, 1.7, 0.0), (0.0, 1.7, -1.0)),
        camera("back", "World", (0.0, 1.7, 0.0), (0.0, 1.7, 1.0)),
        camera("to -x", "World", (-10.0, 1.7, 10.0), (-11.0, 1.7, 10.0)),
        camera("to +x", "World", (-10.0, 1.7, 10.0), (-9.0, 1.7, 10.0)),
        // In the same place as the first one.
        camera("follows", "FollowPosition(\"far floor\")", (-170.0, 2.7, 0.0), (-170.0, 2.7, -1.0)),
    ];
    let scenario = scenario(&objects, &[("listener", (161.5, 0.05, 3.0))], &cameras);
    let surfaces = [("near floor", "stone"), ("far floor", "stone"), ("near crate", "metal"), ("far crate", "metal")];
    Scene::new(name, &scenario, PLAIN, &[&surfaces[..], more].concat(), None)
}

const NEAR: DVec3 = DVec3::new(-10.0, 0.0, 0.0);
const FAR: DVec3 = DVec3::new(171.5, 0.0, 0.0);

/// Who listens to the two crates, where their ears are, and on which side each crate is, unless it is ahead or behind.
struct Case {
    camera: &'static str,
    person: Option<&'static str>,
    ears: DVec3,
    near: Option<usize>,
    far: Option<usize>,
}

const MIDDLE: DVec3 = DVec3::new(0.0, 1.7, 0.0);
const ASIDE: DVec3 = DVec3::new(-10.0, 1.7, 10.0);
/// The ears are at 0.94 of someone's height.
const PERSON: DVec3 = DVec3::new(161.5, 0.94 * 1.8, 3.0);

const AHEAD: Case = Case { camera: "ahead", person: None, ears: MIDDLE, near: Some(LEFT), far: Some(RIGHT) };
const BACK: Case = Case { camera: "back", person: None, ears: MIDDLE, near: Some(RIGHT), far: Some(LEFT) };
const TURNED: Case = Case { camera: "to -x", person: None, ears: ASIDE, near: Some(RIGHT), far: None };
const TURNED_BACK: Case = Case { camera: "to +x", person: None, ears: ASIDE, near: Some(LEFT), far: None };
const FOLLOWS: Case = Case { camera: "follows", ..AHEAD };
const LISTENER: Case = Case { person: Some("listener"), ears: PERSON, ..AHEAD };
const LISTENER_BACK: Case = Case { person: Some("listener"), ears: PERSON, ..BACK };

/// From a moment on, for so many seconds.
fn part(clip: &[[f32; 2]], from: f64, seconds: f64) -> &[[f32; 2]] {
    let first = (from * RATE).round() as usize;
    &clip[first..first + (seconds * RATE).round() as usize]
}

/// The average level in these ears.
fn level(clip: &[[f32; 2]], ears: &[usize]) -> f64 {
    let sum: f64 = clip.iter().flat_map(|both| ears.iter().map(|ear| f64::from(both[*ear]).powi(2))).sum();
    (sum / (clip.len() * ears.len()) as f64).sqrt()
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// When the sound of something that landed then begins. Also finds one that is a little too early.
fn begins(clip: &[[f32; 2]], landed: f64) -> f64 {
    let from = landed - 3.0 * DT;
    let heard: Vec<f32> = part(clip, from, 1.0).iter().map(|[left, right]| left.abs().max(right.abs())).collect();
    let peak = heard.iter().copied().fold(0.0, f32::max);
    assert!(f64::from(peak) > HEARD, "nobody hears what landed at {landed:.2} s: {peak}");
    from + heard.iter().position(|v| *v > 0.1 * peak).unwrap() as f64 / RATE
}

/// Each crate is heard as late as its distance says, and louder in the ear on its side.
fn check_time_and_side(name: &str, record: Record, cases: &[Case]) {
    let scene = two_crates(name, &[]);
    for Case { camera, person, ears, near, far } in cases {
        let clip = record(&scene, camera, *person);
        for (object, place, side) in [("near crate", NEAR, near), ("far crate", FAR, far)] {
            let landed = scene.lands(object);
            let begins = begins(&clip, landed);
            let (late, due) = ((begins - landed) / DT, place.distance(*ears) / SPEED_OF_SOUND / DT);
            let who = person.unwrap_or("nobody");
            println!("camera {camera}, ears of {who}: the {object} is heard {late:.1} steps late, due {due:.1}");
            assert!((late - due).abs() <= 2.0, "{camera}, {who}, {object}: {late:.2} steps late, not {due:.2}");
            let Some(side) = *side else { continue };
            let sound = part(&clip, begins, 0.3);
            let louder = db(level(sound, &[side]) / level(sound, &[1 - side]));
            // Straight from one side it is 9.5 dB.
            assert!(louder > 6.0, "{camera}, {who}, {object}: {louder:.1} dB louder on its side");
        }
    }
}

/// A metal crate falls on stone, and later a wooden one on grass, maybe behind a wall.
fn two_grounds(name: &str, wall: bool, bank: &str) -> Scene {
    let mut objects = vec![
        ground("stone", (5.0, 1.0, 15.0), (-5.0, -1.0, 0.0)),
        ground("grass", (5.0, 1.0, 15.0), (5.0, -1.0, 0.0)),
        falling("metal crate", -3.0, -8.0, LET_GO),
        falling("wooden crate", 3.0, -8.0, THROWN_UP),
    ];
    if wall {
        objects.push(ground("wall", (15.0, 10.0, 0.2), (0.0, 9.0, -4.0)));
    }
    let scenario = scenario(&objects, &[], &[camera("front", "World", (0.0, 1.7, 0.0), (0.0, 1.7, -1.0))]);
    let surfaces = [("stone", "stone"), ("grass", "grass"), ("metal crate", "metal"), ("wooden crate", "wood")];
    Scene::new(name, &scenario, bank, &surfaces, None)
}

/// How much quieter the same falls are behind a wall.
fn check_walls(name: &str, record: Record) {
    let even = PLAIN.replace("pitch_falls: 0.15", "pitch_falls: 0.0");
    assert_ne!(even, PLAIN, "the bank has another `pitch_falls`");
    for (pitch, bank, metal_least) in [("with", PLAIN, 12.0), ("without", even.as_str(), 20.0)] {
        let levels = [false, true].map(|wall| {
            let scene = two_grounds(&format!("{name}-{pitch}-{wall}"), wall, bank);
            let clip = record(&scene, "front", None);
            ["metal crate", "wooden crate"].map(|object| level(part(&clip, scene.lands(object), 1.1), &[LEFT, RIGHT]))
        });
        for (i, (object, least)) in [("metal on stone", metal_least), ("wood on grass", 12.0)].into_iter().enumerate() {
            let [open, walled] = levels.map(|both| both[i]);
            let less = db(open / walled);
            println!("{object}, {pitch} the change of pitch: {less:.1} dB less behind a wall");
            assert!(open > HEARD && walled > SILENT, "{object} isn't heard: {open}, behind a wall {walled}");
            assert!(less >= least, "{object}, {pitch} the change of pitch: only {less:.1} dB less");
        }
    }
}

/// A crate lies there, someone stands there, and a camera flies past at 50 m/s.
fn at_rest(name: &str, wind: Option<f64>) -> Scene {
    let objects = [
        ground("floor", (60.0, 1.0, 60.0), (0.0, -1.0, 0.0)),
        thing("crate", "Dynamic", (0.5, 0.5, 0.5), (5.0, 0.5, 0.0), 0.0),
    ];
    let key = |at: f64, x: f64| {
        format!("(at: {at:?}, position: ({x:?}, 1.7, 8.0), look_at: ({x:?}, 1.7, 0.0), fov_deg: 60.0),")
    };
    let flies = format!(
        "(name: \"flies\", follow: World, position: (0.0, 1.7, 8.0), look_at: (0.0, 1.7, 0.0), fov_deg: 60.0,
        path: [{}{}]),",
        key(0.0, -50.0),
        key(2.0, 50.0)
    );
    let weather = wind.map(|wind| {
        format!(
            "(surface: Land(roughness_m: 0.03), timeline: [(hour: 0.0, wind_speed_10m: {wind:?},
            wind_heading_deg: 60.0, cloud_cover: 1.0, rain_mm_h: 0.0, clear_visibility_m: 20000.0,
            temperature_c: 11.0, humidity: 0.8)])"
        )
    });
    let scenario = scenario(&objects, &[("listener", (0.0, 0.05, 2.0))], &[flies]);
    Scene::new(name, &scenario, PLAIN, &[("floor", "stone"), ("crate", "metal")], weather.as_deref())
}

/// Plays a scene step by step and reads the file written afterwards.
fn played(scene: &Scene, camera: &str, person: Option<&str>) -> Clip {
    let mut heard = scene.heard(camera, person).unwrap();
    let track = heard.track();
    (0..steps()).for_each(|_| heard.step().unwrap());
    drop(heard);
    let file = scene.folder.join("played.wav");
    track.write(&file, 0.0, SECONDS).unwrap();
    let clip = read(&file);
    assert_eq!(clip.len(), (SECONDS * RATE) as usize);
    clip
}

fn read(file: &Path) -> Clip {
    let mut reader = hound::WavReader::open(file).unwrap();
    let spec = reader.spec();
    assert_eq!((spec.channels, spec.sample_rate, spec.bits_per_sample), (2, 48_000, 16));
    assert_eq!(spec.sample_format, hound::SampleFormat::Int);
    let values: Vec<f32> = reader.samples::<i16>().map(|v| f32::from(v.unwrap()) / 32_768.0).collect();
    values.chunks_exact(2).map(|both| [both[0], both[1]]).collect()
}

/// Makes a video with the command people use.
fn film(scene: &Scene, options: &[&str]) -> PathBuf {
    let file = scene.folder.join("film.mp4");
    let mut command = Command::new(env!("CARGO"));
    command.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).args(["xtask", "video"]);
    command.arg(&scene.scenario).args(["--fps", "10", "--out"]).arg(&file).args(options);
    assert!(command.status().unwrap().success(), "no video from {command:?}");
    file
}

/// Takes the sound out of a finished video.
fn filmed(scene: &Scene, camera: &str, person: Option<&str>) -> Clip {
    let (sounds, seconds) = (scene.sounds(), SECONDS.to_string());
    let mut options = vec!["--camera", camera, "--seconds", &seconds, "--sounds", sounds.to_str().unwrap()];
    person.into_iter().for_each(|person| options.extend(["--ears", person]));
    let file = film(scene, &options);
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-i"]).arg(&file).args(["-f", "f32le", "-ac", "2", "-ar", "48000", "-"]);
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let value = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let clip: Clip = output.stdout.chunks_exact(8).map(|both| [value(&both[..4]), value(&both[4..])]).collect();
    let length = clip.len() as f64 / RATE;
    assert!((length - SECONDS).abs() < 0.1, "{length} s of sound in a video of {SECONDS} s");
    clip
}

#[test]
fn a_crate_is_heard_as_late_as_it_is_far_and_on_its_side() {
    check_time_and_side("camera", played, &[AHEAD, BACK, TURNED, TURNED_BACK, FOLLOWS]);
}

#[test]
fn the_ears_of_a_person_are_where_they_stand() {
    check_time_and_side("person", played, &[LISTENER, LISTENER_BACK]);
}

#[test]
fn a_wall_muffles_what_falls_behind_it() {
    check_walls("wall", played);
}

#[test]
#[ignore = "draws, so it needs a graphics card, and ffmpeg"]
fn finished_videos_sound_the_same() {
    // One after the other, because the command has one folder for its pictures.
    check_time_and_side("film", filmed, &[AHEAD, TURNED, LISTENER]);
    check_walls("film-wall", filmed);
    let still = at_rest("film-still", None);
    let loud = level(&filmed(&still, "flies", None), &[LEFT, RIGHT]);
    assert!(loud < SILENT, "a sound from nowhere: {loud}");

    let file = film(&still, &["--camera", "flies", "--seconds", "0.5"]);
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-i"]).arg(&file).args(["-map", "0:a", "-f", "null", "-"]);
    assert!(!command.output().unwrap().status.success(), "a sound track that nobody asked for");
}

#[test]
fn the_simulation_ends_the_same_with_and_without_sound() {
    let scene = two_crates("same-end", &[]);
    let mut plain = scene.sim();
    (0..steps()).for_each(|_| plain.step().unwrap());
    for person in [None, Some("listener")] {
        let mut heard = scene.heard("ahead", person).unwrap();
        (0..steps()).for_each(|_| heard.step().unwrap());
        assert_eq!(heard.sim().tick(), plain.tick());
        assert_eq!(heard.sim().fingerprint().unwrap(), plain.fingerprint().unwrap(), "ears of {person:?}");
    }
}

#[test]
fn a_moving_camera_makes_no_wind_and_things_at_rest_are_silent() {
    let loud = |name: &str, wind: Option<f64>, person: Option<&str>| {
        level(&played(&at_rest(name, wind), "flies", person), &[LEFT, RIGHT])
    };
    for person in [None, Some("listener")] {
        let (still, calm) = (loud("still", None, person), loud("calm", Some(0.0), person));
        assert!(still < SILENT, "without weather, ears of {person:?}: {still}");
        assert!(calm < SILENT, "without wind, ears of {person:?}: {calm}");
    }
    // Real wind is heard there, so the silence above says something.
    let windy = loud("windy", Some(12.0), None);
    assert!(windy > HEARD, "nobody hears the wind: {windy}");
}

#[test]
fn a_track_is_cut_exactly_and_silent_where_nothing_was_played() {
    let scene = two_crates("cut", &[]);
    let mut heard = scene.heard("ahead", None).unwrap();
    (0..steps()).for_each(|_| heard.step().unwrap());
    let track = heard.track();
    let cut = |start: f64, seconds: f64| {
        let file = scene.folder.join("cut.wav");
        track.write(&file, start, seconds).unwrap();
        read(&file)
    };
    let whole = cut(0.0, SECONDS);
    assert_eq!(whole.len(), 168_000);

    // Not at the beginning of a step, and while the near crate sounds.
    let first = 24_123;
    let middle = cut(first as f64 / RATE, 1.25);
    assert_eq!(middle.len(), 60_000);
    assert!(level(&middle, &[LEFT, RIGHT]) > HEARD, "nothing to compare");
    assert!(middle == whole[first..first + 60_000], "the cut isn't the same as that part of the whole");

    // The far crate still sounds 0.5 s before the end.
    let end = cut(SECONDS - 0.5, 2.0);
    assert_eq!(end.len(), 96_000);
    assert!(end[..24_000] == whole[144_000..], "the end isn't the same as that of the whole");
    assert!(end[24_000..].iter().all(|both| *both == [0.0; 2]), "a sound after the end");

    let after = cut(SECONDS + 1.0, 0.5);
    assert_eq!(after.len(), 24_000);
    assert!(after.iter().all(|both| *both == [0.0; 2]), "a sound long after the end");
}

#[test]
fn wrong_names_are_errors_that_say_which() {
    let scene = two_crates("names", &[]);
    assert!(scene.heard("ahead", Some("listener")).is_ok());
    let wrong_object = two_crates("names-object", &[("lost crate", "metal")]);
    for (scene, camera, person, wrong) in [
        (&scene, "aheda", None, "aheda"),
        (&scene, "ahead", Some("listenre"), "listenre"),
        (&wrong_object, "ahead", None, "lost crate"),
    ] {
        let problem = scene.heard(camera, person).err().unwrap_or_default();
        assert!(problem.contains(wrong), "{wrong}: `{problem}`");
    }
}
