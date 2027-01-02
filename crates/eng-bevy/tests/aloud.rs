//! Sound beside a picture that is being played: whose ears hear it, and that a broken sound card spoils nothing.
//! Written from the plan (docs/specs/SOUND-AND-CONTROLS.md, step 5b) before the code. No test needs a sound card.

use eng_audio::{AudioError, Bank, Ears, Hearing, Listener, Now, Sounds};
use eng_bevy::controls::{Controls, Steered, usual_keys};
use eng_bevy::heard::{Aloud, Card, Inside, SeenFrom, Whose};
use eng_bevy::replayed::Replayed;
use eng_bevy::scene::Eye;
use eng_core::{DQuat, DVec3};
use eng_input::{Device, PlayerId};
use eng_physics::World;
use eng_rules::{NoRules, Ruled};
use eng_sim::{Sim, SimApi};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const BANK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../eng-audio/banks/plain.sounds.ron");
const MOUSE: Device = Device::KeyboardMouse(0);
const BEN: PlayerId = PlayerId(0);
/// Radians for one unit of mouse movement. To the right is a smaller yaw.
const TURN: f64 = 0.002;
/// Long enough that the crate has landed and ben has walked.
const STEPS: usize = 90;
/// Where the picture is seen from, unless a test moves it.
const EYE: Eye = Eye { position: DVec3::new(0.0, 1.7, 4.0), rotation: DQuat::IDENTITY, fov_deg: 50.0 };

/// A crate falls beside ann and ben. He is the player but comes second, so that nobody takes the first person for him.
/// Tests run side by side, so no two may use the same `name`.
fn scene(name: &str, events: &str) -> PathBuf {
    let thing = |name: &str, kind: &str, layer: &str, half: f64, y: f64| {
        format!(
            "(name: \"{name}\", body: (kind: {kind}, layer: {layer}, shape: Box(half: ({half:?}, 0.5, {half:?})),
            pose: (position: (0.0, {y:?}, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0),
            angular: (0.0, 0.0, 0.0)), mass: 200.0, center_of_mass: None, friction: 0.8, restitution: 0.0,
            continuous: false), float: None, model: None),"
        )
    };
    let person = |name: &str, x: f64| {
        format!("(name: \"{name}\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: ({x:?}, 0.05, 0.0))),")
    };
    let (floor, block) = (thing("floor", "Static", "World", 60.0, -0.5), thing("crate", "Dynamic", "Prop", 0.5, 1.1));
    let text = format!(
        "#![enable(implicit_some)]
        (seed: 1, duration: 9.0, objects: [{floor} {block}], characters: [{} {}], events: [{events}], cameras: [],
        shots: [])",
        person("ann", -5.0),
        person("ben", 3.0)
    );
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("aloud-{name}.scenario.ron"));
    std::fs::write(&file, text).unwrap();
    file
}

fn steered(scene: &Path, controls: &Controls) -> Steered<NoRules> {
    Steered::new(Ruled::plain(scene, &["ben".into()]).unwrap(), usual_keys(false), controls.clone())
}

/// What ben's keys and mouse do before each step.
fn act(step: usize, controls: &Controls) {
    controls.press(MOUSE, "KeyW", (5..70).contains(&step));
    controls.press(MOUSE, "Space", step == 40);
    controls.turn(MOUSE, 5.0, 1.0);
}

/// Each frame that a card was given, as text with every digit, and the ears.
type Asked = Arc<Mutex<Vec<(String, Ears)>>>;
type Maybe = Result<Box<dyn Card>, AudioError>;

/// A made-up card. It fails only once, the `last` time it should be asked, so asking again would show in the list.
struct Made {
    asked: Asked,
    last: usize,
    why: fn(String) -> AudioError,
}

impl Card for Made {
    fn step(&mut self, now: &Now<'_, World>) -> Result<(), AudioError> {
        let mut asked = self.asked.lock().unwrap();
        asked.push((format!("{:?}", now.frame), now.ears));
        if asked.len() == self.last { Err((self.why)("it was unplugged".into())) } else { Ok(()) }
    }
}

/// A card that always works.
fn works() -> (Asked, Maybe) {
    let asked = Asked::default();
    (asked.clone(), Ok(Box::new(Made { asked, last: usize::MAX, why: AudioError::Output })))
}

/// For tests in which all is well.
fn silent(line: &str) {
    panic!("nothing is wrong, but it says: {line}");
}

fn picture() -> Whose {
    let from = SeenFrom::default();
    from.set(EYE);
    Whose::Picture(from)
}

/// Plays it plain, and aloud on cards that work, aren't there or fail. All have to be in the same state after each
/// step. Gives how far ben went.
fn check_cards<S: Inside>(start: impl Fn(&Controls) -> (S, Whose)) -> f64 {
    let controls = Controls::default();
    let (mut plain, _) = start(&controls);
    let ben = |sim: &S| sim.frame().characters[1].value.position;
    let before = ben(&plain);
    let mut play = |step| {
        act(step, &controls);
        plain.step().unwrap();
        plain.inside().fingerprint().unwrap()
    };
    let wanted: Vec<u64> = (0..STEPS).map(&mut play).collect();

    for (case, last, why) in [
        ("works", usize::MAX, AudioError::Output as fn(String) -> AudioError),
        ("no card", 0, AudioError::Output),
        ("output fails", 30, AudioError::Output),
        ("something else fails", 30, AudioError::Invalid),
        ("fails at once", 1, AudioError::Output),
    ] {
        let (controls, asked, said) = (Controls::default(), Asked::default(), Arc::new(Mutex::new(Vec::new())));
        let made = || Box::new(Made { asked: asked.clone(), last, why }) as Box<dyn Card>;
        let card = if last == 0 { Err(why("there is no sound card".into())) } else { Ok(made()) };
        let ((sim, whose), lines) = (start(&controls), said.clone());
        let mut aloud = Aloud::new(sim, card, whose, move |line| lines.lock().unwrap().push(line.to_owned())).unwrap();
        for (step, wanted) in wanted.iter().enumerate() {
            act(step, &controls);
            aloud.step().unwrap();
            let (done, when) = (step + 1, format!("{case}, step {step}"));
            assert_eq!(aloud.sim().inside().fingerprint().unwrap(), *wanted, "{when}: the simulation has changed");
            {
                // Asked once for each step, with what has just been played.
                let asked = asked.lock().unwrap();
                assert_eq!(asked.len(), done.min(last), "{when}: asked too often or not at all");
                if done <= last {
                    assert!(asked[step].0 == format!("{:?}", aloud.frame()), "{when}: another frame");
                }
            }
            // The card holds the other handle on the list. One that failed has to go at once, or its buffers stay.
            let well = done < last;
            assert_eq!(Arc::strong_count(&asked), 1 + usize::from(well), "{when}: is the card still there?");
            let said = said.lock().unwrap();
            assert_eq!(said.len(), usize::from(!well), "{when}: {said:?}");
            assert!(said.iter().all(|line| !line.trim().is_empty() && !line.contains('\n')), "{when}: {said:?}");
        }
    }
    ben(&plain).distance(before)
}

#[test]
fn no_card_changes_a_plain_simulation() {
    let scene = scene("plain", "");
    check_cards(|_| (Sim::load(&scene).unwrap(), picture()));
}

#[test]
fn no_card_changes_what_somebody_plays() {
    let scene = scene("played", "");
    let went = check_cards(|controls| {
        let steered = steered(&scene, controls);
        let eyes = steered.eyes(BEN).unwrap();
        (steered, Whose::Player(eyes))
    });
    assert!(went > 1.0, "ben went only {went} m, so the keys did nothing");
}

#[test]
fn wrong_sound_files_and_a_scenario_alone_are_refused() {
    let scene = scene("wrong", "");
    let sim = Sim::load(&scene).unwrap();
    let card = Hearing::record(sounds("lost crate"), sim.scenario()).map(|card| Box::new(card) as Box<dyn Card>);
    let error = Aloud::new(sim, card, picture(), |_| ()).err().expect("the files are wrong");
    assert!(error.contains("lost crate"), "{error}");
    assert!(Aloud::<Sim>::load(&scene).is_err(), "nobody said what it sounds like");
}

#[test]
fn an_error_of_the_simulation_comes_through_and_is_not_heard() {
    let (scene, controls) = (scene("over", ""), Controls::default());
    let file = scene.with_extension("recording");
    let mut live = steered(&scene, &controls);
    live.record(&file).unwrap();
    (0..5).for_each(|_| live.step().unwrap());
    drop(live);

    // A replay fails when it is asked for more than was recorded.
    let open = || Replayed::open(&scene, &file).unwrap();
    let (mut plain, replayed, (asked, card)) = (open(), open(), works());
    let eyes = replayed.eyes(BEN).unwrap();
    let mut aloud = Aloud::new(replayed, card, Whose::Player(eyes), silent).unwrap();
    for _ in 0..5 {
        plain.step().unwrap();
        aloud.step().unwrap();
    }
    let (wanted, error) = (plain.step().unwrap_err(), aloud.step().unwrap_err());
    assert_eq!(error.to_string(), wanted.to_string());
    assert_eq!(asked.lock().unwrap().len(), 5, "the step that failed was heard");
}

#[track_caller]
fn assert_place(ears: Ears, eye: Eye, when: &str) {
    let Ears::Place(Listener { position, rotation }) = ears else { panic!("{when}: {ears:?}") };
    assert_eq!((position, rotation), (eye.position, eye.rotation), "{when}");
}

#[test]
fn the_ears_are_where_the_picture_was_last_seen_from() {
    let (from, (asked, card)) = (SeenFrom::default(), works());
    let sim = Sim::load(&scene("picture", "")).unwrap();
    let mut aloud = Aloud::new(sim, card, Whose::Picture(from.clone()), silent).unwrap();
    let other = Eye { position: DVec3::new(-7.0, 3.0, 1.0), rotation: DQuat::from_rotation_y(1.0), ..EYE };
    let mut heard = 0;
    for (step, set) in [None, None, Some(EYE), None, Some(other), None, Some(EYE)].into_iter().enumerate() {
        set.into_iter().for_each(|eye| from.set(eye));
        aloud.step().unwrap();
        let asked = asked.lock().unwrap();
        // Before the first picture nobody knows where the ears are.
        heard += usize::from(step >= 2);
        assert_eq!(asked.len(), heard, "step {step}");
        if let Some((_, ears)) = asked.last() {
            assert_place(*ears, if (4..6).contains(&step) { other } else { EYE }, &format!("step {step}"));
        }
    }
}

#[test]
fn the_ears_are_those_of_the_player_also_after_being_away() {
    // Ann goes first, so ben's place in the list changes. He comes back somewhere else.
    let events = "Away(at: 0.2, object: \"ann\"), Away(at: 0.5, object: \"ben\"), Back(at: 1.0, object: \"ben\",
        place: (position: (20.0, 0.05, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)))";
    let (controls, (asked, card)) = (Controls::default(), works());
    let steered = steered(&scene("player", events), &controls);
    let eyes = steered.eyes(BEN).unwrap();
    let mut aloud = Aloud::new(steered, card, Whose::Player(eyes.clone()), silent).unwrap();
    let (mut last, mut there) = (None, Vec::new());
    for step in 0..STEPS {
        act(step, &controls);
        aloud.step().unwrap();
        let (when, sim, asked) = (format!("step {step}"), aloud.sim().inside(), asked.lock().unwrap());
        // Also while he is away: what is on its way goes on, and whatever happens there is heard.
        assert_eq!(asked.len(), step + 1, "{when}");
        let ears = asked[step].1;
        let ben = sim.frame().characters.iter().position(|person| person.name == "ben");
        there.push(ben.is_some());
        let Some(ben) = ben else {
            assert_place(ears, last.unwrap(), &when);
            continue;
        };
        let eye = eyes.at(sim.frame()).unwrap();
        last = Some(eye);
        let Ears::Person { who, rotation } = ears else { panic!("{when}: {ears:?}") };
        assert_eq!((who, rotation), (sim.characters()[ben], eye.rotation), "{when}");
        if there.iter().all(|there| *there) {
            // The mouse of this very step counts already.
            let moved = (step + 1) as f64 * TURN;
            let look = DQuat::from_rotation_y(-5.0 * moved) * DQuat::from_rotation_x(moved);
            assert!((rotation * DVec3::NEG_Z).distance(look * DVec3::NEG_Z) < 1e-9, "{when}: not that step's look");
        }
    }
    there.dedup();
    assert_eq!(there, [true, false, true], "ben was there, away and back");
}

/// Everything is ordinary but one thing of metal.
fn sounds(metal: &str) -> Sounds {
    let surfaces = BTreeMap::from([(metal.to_owned(), "metal".to_owned())]);
    Sounds { bank: Bank::load(Path::new(BANK)).unwrap(), surfaces, weather: None }
}

/// So that the recording can be read afterwards.
struct Shared(Arc<Mutex<Hearing>>);

impl Card for Shared {
    fn step(&mut self, now: &Now<'_, World>) -> Result<(), AudioError> {
        Card::step(&mut *self.0.lock().unwrap(), now)
    }
}

/// Plays the same twice: aloud, and plain with a [`Hearing`] asked by hand. Both have to record the same.
fn check_recording<S: Inside>(start: impl Fn(&Controls) -> (S, Whose), ears: impl Fn(&S) -> Ears) {
    let by = [(); 2].map(|()| Controls::default());
    let [(mut plain, _), (sim, whose)] = by.each_ref().map(start);
    let hearing = || Hearing::record(sounds("crate"), plain.scenario()).unwrap();
    let (mut wanted, played) = (hearing(), Arc::new(Mutex::new(hearing())));
    let mut aloud = Aloud::new(sim, Ok(Box::new(Shared(played.clone()))), whose, silent).unwrap();
    for step in 0..STEPS {
        by.iter().for_each(|controls| act(step, controls));
        plain.step().unwrap();
        wanted.step(&Now::of(plain.inside(), ears(&plain))).unwrap();
        aloud.step().unwrap();
    }
    let (wanted, played) = (wanted.player().recording(), played.lock().unwrap());
    assert!(wanted.iter().any(|value| value.abs() > 1e-3), "nothing to hear");
    assert!(played.player().recording() == wanted, "another sound than by hand");
}

#[test]
fn it_sounds_the_same_as_when_asked_by_hand() {
    let scene = scene("recorded", "");
    let place = Listener { position: EYE.position, rotation: EYE.rotation };
    check_recording(|_| (Sim::load(&scene).unwrap(), picture()), |_| Ears::Place(place));
    let start = |controls: &Controls| {
        let steered = steered(&scene, controls);
        let eyes = steered.eyes(BEN).unwrap();
        (steered, Whose::Player(eyes))
    };
    let ears = |steered: &Steered<NoRules>| {
        let rotation = steered.eyes(BEN).unwrap().at(steered.frame()).unwrap().rotation;
        Ears::Person { who: steered.inside().characters()[1], rotation }
    };
    check_recording(start, ears);
}
