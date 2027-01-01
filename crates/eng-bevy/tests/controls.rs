//! Keys, mouse and sticks become the right commands in the right step, however often a picture is drawn.
//! Written from the plan (docs/specs/SOUND-AND-CONTROLS.md, step 1) by someone who hadn't read the code.

use bevy::input::gamepad::{
    GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent,
    RawGamepadEvent,
};
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::{MouseButtonInput, MouseMotion};
use bevy::input::{ButtonState, InputPlugin};
use bevy::prelude::*;
use bevy::window::WindowFocused;
use eng_bevy::controls::{Controls, ControlsPlugin, Steered, usual_keys};
use eng_input::{Command, Device, Look, Mapping, PlayerId, Recording};
use eng_rules::{NoRules, Ruled};
use eng_sim::{Replay, Sim, SimApi};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const KEYS: Device = Device::KeyboardMouse(0);
const PAD: Device = Device::Gamepad(0);
const ANN: PlayerId = PlayerId(0);
const BEN: PlayerId = PlayerId(1);
/// Radians for one unit of mouse movement, unless a mapping says otherwise. To the right is a smaller yaw.
const TURN: f64 = 0.002;
/// One over the square root of 2: walking to the side and ahead at once is no faster.
const BOTH: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Pictures are timed in whole ticks of 1/720 s, so nothing is rounded. A step is 12 of them.
const STEP: u32 = 12;
const TICK_MS: f64 = 1000.0 / 720.0;

/// Ann and ben, 10 m apart on a field.
static SCENE: LazyLock<PathBuf> = LazyLock::new(|| {
    let person = |name: &str, x: f64| {
        format!("(name: \"{name}\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: ({x:?}, 0.05, 0.0)))")
    };
    let text = format!(
        "#![enable(implicit_some)]
        (seed: 1, duration: 9.0, objects: [(name: \"field\", body: (kind: Static, layer: World,
        shape: Box(half: (60.0, 1.0, 60.0)), pose: (position: (0.0, -1.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
        motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.8,
        restitution: 0.0, continuous: false), float: None, model: None)],
        characters: [{}, {}], events: [], cameras: [], shots: [])",
        person("ann", 0.0),
        person("ben", 10.0)
    );
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("controls.scenario.ron");
    std::fs::write(&file, text).unwrap();
    file
});

/// A recorded run with these people for players.
fn steered(mapping: Mapping, controls: &Controls, people: &[&str]) -> Steered<NoRules> {
    let people: Vec<String> = people.iter().map(|name| name.to_string()).collect();
    let mut ruled = Ruled::plain(&SCENE, &people).unwrap();
    let recording = ruled.new_recording("controls").unwrap();
    ruled.record_to(recording).unwrap();
    Steered::new(ruled, mapping, controls.clone())
}

/// What was recorded for a player, step by step.
fn commands(steered: &Steered<NoRules>, player: PlayerId) -> Vec<Command> {
    let recording = steered.ruled().recording().unwrap();
    let mut all = recording.player(0);
    (0..recording.steps()).map(|_| all.next_step().into_iter().find(|c| c.player == player).unwrap()).collect()
}

/// Takes a step and says what both players wanted in it.
fn step(steered: &mut Steered<NoRules>) -> [Command; 2] {
    steered.step().unwrap();
    [ANN, BEN].map(|player| commands(steered, player).pop().unwrap())
}

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

/// The mouse moved this far in all, right and up, since the run began.
fn looks(look: Look, [right, up]: [f64; 2]) -> bool {
    close([look.yaw, look.pitch], [-right * TURN, up * TURN])
}

fn is_still(command: &Command) -> bool {
    close(command.walk, [0.0; 2]) && !command.jump && command.actions.is_empty() && command.height.is_none()
}

#[derive(Clone, Copy)]
enum Input {
    Key(&'static str, bool),
    Mouse(f64, f64),
    /// The left stick of the gamepad, ahead.
    Stick(f64),
}
use Input::{Key as K, Mouse, Stick};

/// Does what a window does: at each picture, tell what came since the last one, then take the steps that are due.
fn play(steered: &mut Steered<NoRules>, controls: &Controls, script: &[(f64, Input)], pictures: &[u32], steps: u64) {
    let (mut script, mut last, mut waiting) = (script.iter().peekable(), 0, 0);
    for picture in pictures {
        while let Some((_, input)) = script.next_if(|(ms, _)| *ms < f64::from(*picture) * TICK_MS) {
            match *input {
                K(key, down) => controls.press(KEYS, key, down),
                Mouse(right, up) => controls.turn(KEYS, right, up),
                Stick(to) => controls.push(PAD, "LeftStickY", to),
            }
        }
        waiting += picture - last;
        last = *picture;
        while waiting >= STEP && steered.frame().step < steps {
            steered.step().unwrap();
            waiting -= STEP;
        }
    }
    assert!(script.next().is_none() && steered.frame().step == steps);
}

/// This many pictures a second, for a while longer than `steps`.
fn even(a_second: u32, steps: u32) -> Vec<u32> {
    let every = 720 / a_second;
    (1..=steps * STEP / every + 1).map(|n| n * every).collect()
}

/// From this step on until the next row: ann's walk (right, ahead), a jump, how far the mouse has moved in all (right,
/// up), and how far ahead ben walks.
type Row = (u64, [f64; 2], bool, [f64; 2], f64);

/// What happens, in ms. Nothing is within 0.5 ms of a picture of any test.
const SCRIPT: [(f64, Input); 21] = [
    (10.0, K("KeyW", true)),
    (30.0, Mouse(10.0, 0.0)),
    (45.0, K("Space", true)),
    (47.0, K("Space", false)),
    (58.0, Mouse(-4.0, 6.0)),
    // Half of what is left above the dead zone of 0.15.
    (74.0, Stick(0.575)),
    (94.0, Mouse(30.0, -20.0)),
    (107.0, K("KeyD", true)),
    (128.0, K("KeyW", false)),
    (135.0, K("Space", true)),
    (137.0, K("Space", false)),
    (148.0, Stick(0.0)),
    (155.0, K("KeyD", false)),
    (171.0, K("Space", true)),
    (218.0, K("KeyA", true)),
    (220.0, K("KeyA", false)),
    (240.0, K("Space", false)),
    (259.0, K("Space", true)),
    (261.0, K("Space", false)),
    (274.0, K("Space", true)),
    (276.0, K("Space", false)),
];

// How the tables came about: step n is taken at the first picture at or after (n + 1) / 60 s. It sees all mouse moves
// and the newest place of the stick up to that picture, and of every key the next change that no step has seen yet. This
// was worked out by a few lines of Python beside the code, and partly checked by hand.

/// Pictures at 50, 100, 150 ms and so on, three steps after each.
const AT_20: [Row; 13] = [
    (0, [0.0, 1.0], true, [10.0, 0.0], 0.0),
    (1, [0.0, 1.0], false, [10.0, 0.0], 0.0),
    (3, [0.0, 1.0], false, [36.0, -14.0], 0.5),
    (6, [1.0, 0.0], true, [36.0, -14.0], 0.0),
    (7, [1.0, 0.0], false, [36.0, -14.0], 0.0),
    (9, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (10, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (12, [-1.0, 0.0], false, [36.0, -14.0], 0.0),
    (13, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (15, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (16, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (17, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (18, [0.0, 0.0], false, [36.0, -14.0], 0.0),
];

/// One step after each picture.
const AT_60: [Row; 18] = [
    (0, [0.0, 1.0], false, [0.0, 0.0], 0.0),
    (1, [0.0, 1.0], false, [10.0, 0.0], 0.0),
    (2, [0.0, 1.0], true, [10.0, 0.0], 0.0),
    (3, [0.0, 1.0], false, [6.0, 6.0], 0.0),
    (4, [0.0, 1.0], false, [6.0, 6.0], 0.5),
    (5, [0.0, 1.0], false, [36.0, -14.0], 0.5),
    (6, [BOTH, BOTH], false, [36.0, -14.0], 0.5),
    (7, [1.0, 0.0], false, [36.0, -14.0], 0.5),
    (8, [1.0, 0.0], true, [36.0, -14.0], 0.0),
    (9, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (10, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (11, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (13, [-1.0, 0.0], false, [36.0, -14.0], 0.0),
    (14, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (15, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (16, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (17, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (18, [0.0, 0.0], false, [36.0, -14.0], 0.0),
];

/// A step after every second or third picture, up to 7 ms late. So some of it is seen a step sooner than at 60.
const AT_144: [Row; 18] = [
    (0, [0.0, 1.0], false, [0.0, 0.0], 0.0),
    (1, [0.0, 1.0], false, [10.0, 0.0], 0.0),
    (2, [0.0, 1.0], true, [10.0, 0.0], 0.0),
    (3, [0.0, 1.0], false, [6.0, 6.0], 0.0),
    (4, [0.0, 1.0], false, [6.0, 6.0], 0.5),
    (5, [0.0, 1.0], false, [36.0, -14.0], 0.5),
    (6, [BOTH, BOTH], false, [36.0, -14.0], 0.5),
    (7, [1.0, 0.0], true, [36.0, -14.0], 0.5),
    (8, [1.0, 0.0], false, [36.0, -14.0], 0.0),
    (9, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (10, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (11, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (12, [-1.0, 0.0], false, [36.0, -14.0], 0.0),
    (13, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (15, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (16, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (17, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (18, [0.0, 0.0], false, [36.0, -14.0], 0.0),
];

/// In ticks. The steps after each: 0, 1, 0, 0, 3, 0, 3, 0, 1, 1, 4, 0, 3, 1, 3, 4.
const UNEVEN: [u32; 16] = [3, 14, 15, 16, 50, 52, 90, 91, 103, 118, 160, 161, 200, 207, 240, 288];
const AT_UNEVEN: [Row; 12] = [
    (0, [0.0, 1.0], false, [0.0, 0.0], 0.0),
    (1, [0.0, 1.0], true, [6.0, 6.0], 0.0),
    (2, [0.0, 1.0], false, [6.0, 6.0], 0.0),
    (4, [BOTH, BOTH], false, [36.0, -14.0], 0.5),
    (7, [1.0, 0.0], true, [36.0, -14.0], 0.5),
    (8, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (9, [-1.0, 0.0], true, [36.0, -14.0], 0.0),
    (10, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    // A long press ends and two taps follow, all before one picture. Both taps count.
    (14, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (15, [0.0, 0.0], false, [36.0, -14.0], 0.0),
    (16, [0.0, 0.0], true, [36.0, -14.0], 0.0),
    (17, [0.0, 0.0], false, [36.0, -14.0], 0.0),
];

#[test]
fn commands_match_the_table_at_any_rate_of_pictures() {
    let mut wrong = Vec::new();
    for (name, pictures, table) in [
        ("20", even(20, 24), &AT_20[..]),
        ("60", even(60, 24), &AT_60),
        ("144", even(144, 24), &AT_144),
        ("uneven", UNEVEN.to_vec(), &AT_UNEVEN),
    ] {
        let controls = Controls::default();
        let mut steered = steered(usual_keys(false), &controls, &["ann", "ben"]);
        play(&mut steered, &controls, &SCRIPT, &pictures, 24);
        let [ann, ben] = [ANN, BEN].map(|player| commands(&steered, player));
        assert_eq!((ann.len(), ben.len()), (24, 24));
        for (ann, ben) in ann.iter().zip(&ben) {
            let row = table.iter().rfind(|row| row.0 <= ann.step).unwrap();
            let same = close(ann.walk, row.1) && ann.jump == row.2 && looks(ann.look, row.3);
            if !same || !close(ben.walk, [0.0, row.4]) || ben.jump || !looks(ben.look, [0.0; 2]) {
                wrong.push(format!("{name}: wanted {row:?}\n  ann {ann:?}\n  ben {ben:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_short_tap_and_a_mouse_move_count_once_at_any_moment() {
    for a_second in [20, 60, 144] {
        for moment in 0..50 {
            // Spread over the two steps from 100 ms on.
            let at = 100.1 + f64::from(moment) * (2000.0 / 60.0 / 50.0);
            let script = [(at, K("Space", true)), (at, Mouse(7.0, 3.0)), (at + 2.0, K("Space", false))];
            let controls = Controls::default();
            let mut steered = steered(usual_keys(false), &controls, &["ann", "ben"]);
            play(&mut steered, &controls, &script, &even(a_second, 15), 15);
            let ann = commands(&steered, ANN);
            let turns = ann.windows(2).filter(|two| two[0].look != two[1].look).count();
            let jumps = ann.iter().filter(|command| command.jump).count();
            assert_eq!((jumps, turns), (1, 1), "{a_second} pictures a second, {at} ms");
            assert!(looks(ann[0].look, [0.0; 2]) && looks(ann[14].look, [7.0, 3.0]), "{a_second}, {at} ms");
        }
    }
}

#[test]
fn many_taps_count_as_two_and_a_repeated_key_as_one() {
    for (taps, jumps) in [(1, 1), (2, 2), (5, 2)] {
        let controls = Controls::default();
        let mut steered = steered(usual_keys(false), &controls, &["ann", "ben"]);
        for down in [true, true, false, false].repeat(taps) {
            controls.press(KEYS, "Space", down);
        }
        let jumped = (0..12).filter(|_| step(&mut steered)[0].jump).count();
        assert_eq!(jumped, jumps, "{taps} taps");
    }
}

/// Ann walks ahead with a key and to the right with a mouse button, and ben walks and turns with sticks.
fn own_keys() -> Mapping {
    let text = r#"(version: 1, bindings: [
        (player: 0, device: KeyboardMouse(0), walk_ahead: (buttons: ["KeyW"]), walk_right: (buttons: ["MouseLeft"]),
         jump: ["Space"]),
        (player: 1, device: Gamepad(0), walk_ahead: (axes: ["LeftStickY"]), look: (yaw_axes: ["RightStickX"]),
         jump: ["ButtonSouth"]),
    ])"#;
    Mapping::from_ron(text).unwrap()
}

/// All is held, as it is just before the focus goes.
fn assert_held([ann, ben]: &[Command; 2]) {
    assert!(close(ann.walk, [BOTH, BOTH]) && close(ben.walk, [0.0, 1.0]), "{ann:?} {ben:?}");
    // The stick turns 2.5 radians a second.
    assert!((ben.look.yaw + 2.5 / 60.0).abs() < 1e-9, "{ben:?}");
}

/// Nothing is held, and nobody has turned since.
fn assert_let_go(now: &[Command; 2], before: &[Command; 2]) {
    for (now, before) in now.iter().zip(before) {
        assert!(is_still(now) && now.look == before.look, "{now:?} after {before:?}");
    }
}

#[test]
fn letting_go_puts_all_up_and_forgets_what_waits() {
    let controls = Controls::default();
    let mut steered = steered(own_keys(), &controls, &["ann", "ben"]);
    let hold = || {
        controls.press(KEYS, "KeyW", true);
        controls.press(KEYS, "MouseLeft", true);
        controls.push(PAD, "LeftStickY", 1.0);
        controls.push(PAD, "RightStickX", 1.0);
    };
    hold();
    let before = step(&mut steered);
    assert_held(&before);
    for (device, jump) in [(KEYS, "Space"), (PAD, "ButtonSouth")] {
        controls.press(device, jump, true);
        controls.press(device, jump, false);
    }
    controls.turn(KEYS, 50.0, 20.0);
    controls.let_go();
    assert_eq!(steered.look(ANN), Some(before[0].look));
    for _ in 0..4 {
        assert_let_go(&step(&mut steered), &before);
    }

    // Only one device: the other goes on.
    hold();
    step(&mut steered);
    controls.let_go_of(PAD);
    let [ann, ben] = step(&mut steered);
    assert!(close(ann.walk, [BOTH, BOTH]) && is_still(&ben), "{ann:?} {ben:?}");
}

/// A window without a screen, and a gamepad.
struct Window {
    app: App,
    window: Entity,
    pad: Entity,
}

impl Window {
    fn new(controls: &Controls) -> Self {
        let mut app = App::new();
        app.add_plugins(InputPlugin).add_message::<WindowFocused>().add_plugins(ControlsPlugin(controls.clone()));
        let (window, pad) = (app.world_mut().spawn_empty().id(), app.world_mut().spawn_empty().id());
        let connection = GamepadConnection::Connected { name: "pad".into(), vendor_id: None, product_id: None };
        app.world_mut().write_message(GamepadConnectionEvent::new(pad, connection));
        app.update();
        Self { app, window, pad }
    }

    fn key(&mut self, key_code: KeyCode, state: ButtonState) {
        let (window, logical_key) = (self.window, Key::Unidentified(NativeKey::Unidentified));
        self.app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window,
        });
    }

    fn mouse_button(&mut self, state: ButtonState) {
        let window = self.window;
        self.app.world_mut().write_message(MouseButtonInput { button: MouseButton::Left, state, window });
    }

    /// A window counts y downward.
    fn mouse(&mut self, right: f32, down: f32) {
        self.app.world_mut().write_message(MouseMotion { delta: Vec2::new(right, down) });
    }

    fn sticks(&mut self, to: f32) {
        for axis in [GamepadAxis::LeftStickY, GamepadAxis::RightStickX] {
            let event = RawGamepadAxisChangedEvent::new(self.pad, axis, to);
            self.app.world_mut().write_message(RawGamepadEvent::Axis(event));
        }
    }

    fn pad_button(&mut self, value: f32) {
        let event = RawGamepadButtonChangedEvent::new(self.pad, GamepadButton::South, value);
        self.app.world_mut().write_message(RawGamepadEvent::Button(event));
    }

    fn focus(&mut self, focused: bool) {
        let window = self.window;
        self.app.world_mut().write_message(WindowFocused { window, focused });
    }
}

#[test]
fn a_window_that_loses_its_focus_lets_go_and_hears_nothing_until_it_is_back() {
    use ButtonState::{Pressed, Released};
    let controls = Controls::default();
    let mut steered = steered(own_keys(), &controls, &["ann", "ben"]);
    let mut window = Window::new(&controls);
    window.key(KeyCode::KeyW, Pressed);
    window.mouse_button(Pressed);
    window.sticks(1.0);
    window.app.update();
    let before = step(&mut steered);
    assert_held(&before);

    // A tap and a mouse move wait from an earlier picture, and more come in the one in which the focus goes.
    for focused in [true, false] {
        window.key(KeyCode::Space, Pressed);
        window.key(KeyCode::Space, Released);
        window.pad_button(1.0);
        window.pad_button(0.0);
        window.mouse(50.0, 20.0);
        if !focused {
            window.focus(false);
        }
        window.app.update();
    }
    assert_let_go(&step(&mut steered), &before);

    // The sticks are still held in this picture, and only let go in the next.
    window.key(KeyCode::KeyW, Released);
    window.key(KeyCode::KeyW, Pressed);
    window.mouse_button(Released);
    window.mouse_button(Pressed);
    window.pad_button(1.0);
    window.mouse(5.0, 5.0);
    window.app.update();
    assert_let_go(&step(&mut steered), &before);
    window.key(KeyCode::KeyW, Released);
    window.mouse_button(Released);
    window.pad_button(0.0);
    window.sticks(0.0);
    window.app.update();
    assert_let_go(&step(&mut steered), &before);

    window.focus(true);
    window.app.update();
    assert_let_go(&step(&mut steered), &before);
    window.key(KeyCode::KeyW, Pressed);
    window.key(KeyCode::Space, Pressed);
    window.sticks(1.0);
    window.pad_button(1.0);
    window.mouse(10.0, 6.0);
    window.app.update();
    let [ann, ben] = step(&mut steered);
    assert!(close(ann.walk, [0.0, 1.0]) && ann.jump && looks(ann.look, [10.0, -6.0]), "{ann:?}");
    assert!(close(ben.walk, [0.0, 1.0]) && ben.jump, "{ben:?}");
}

#[test]
fn looking_follows_the_mouse_between_steps() {
    let controls = Controls::default();
    let mut steered = steered(usual_keys(false), &controls, &["ann", "ben"]);
    controls.turn(KEYS, 12.0, -3.0);
    step(&mut steered);
    controls.turn(KEYS, 5.0, 2.0);
    assert!(looks(steered.look(ANN).unwrap(), [17.0, -1.0]));
    controls.turn(KEYS, -1.0, 4.0);
    // Asking changes nothing. The last one is so far that yaw goes round and pitch stops straight up.
    for (right, up, all) in [(0.0, 0.0, Some([16.0, 3.0])), (0.0, 0.0, Some([16.0, 3.0])), (2000.0, 2000.0, None)] {
        controls.turn(KEYS, right, up);
        let now = steered.look(ANN).unwrap();
        assert!(all.is_none_or(|all| looks(now, all)), "{now:?}");
        let [ann, ben] = step(&mut steered);
        let after = steered.look(ANN).unwrap();
        for look in [ann.look, after] {
            assert!(close([look.yaw, look.pitch], [now.yaw, now.pitch]), "{look:?} isn't {now:?}");
        }
        assert!(looks(ben.look, [0.0; 2]) && looks(steered.look(BEN).unwrap(), [0.0; 2]));
    }
    assert!(steered.look(PlayerId(2)).is_none());
}

#[test]
fn two_devices_move_two_people_and_the_recording_ends_the_same() {
    let controls = Controls::default();
    let mut steered = steered(usual_keys(false), &controls, &["ann", "ben"]);
    let mut frames = Vec::new();
    controls.press(KEYS, "KeyW", true);
    controls.push(PAD, "LeftStickX", 1.0);
    for now in 0..180 {
        if now == 60 {
            // Ahead is -Z and right is +X.
            let [ann, ben] = [0, 1].map(|person| steered.frame().characters[person].value.position);
            assert!(ann.z < -0.5 && ann.x.abs() < 0.01, "{ann}");
            assert!(ben.x > 10.5 && ben.z.abs() < 0.01, "{ben}");
        }
        if now > 60 {
            controls.turn(KEYS, 3.3, 0.7);
            controls.push(PAD, "RightStickX", -0.6);
            controls.press(KEYS, "KeyC", now > 100);
            controls.press(PAD, "ButtonSouth", now % 50 < 3);
            controls.press(KEYS, "KeyE", now % 40 == 0);
        }
        steered.step().unwrap();
        frames.push(format!("{:?}", steered.frame()));
    }
    let text = steered.ruled().recording().unwrap().to_ron().unwrap();
    let recording = Recording::from_ron(&text).unwrap();
    let mut plain = Sim::load(&SCENE).unwrap();
    let mut replay = Replay::new(&mut plain, &recording).unwrap();
    for (now, frame) in frames.iter().enumerate() {
        replay.give(&mut plain).unwrap();
        plain.step().unwrap();
        assert!(*frame == format!("{:?}", plain.frame()), "different after step {now}");
    }
    assert!(replay.is_over());
}

#[test]
fn with_a_pad_the_first_player_has_it() {
    for pad in [false, true] {
        let controls = Controls::default();
        let mut steered = steered(usual_keys(pad), &controls, &["ann", "ben"]);
        controls.press(KEYS, "KeyW", true);
        controls.push(PAD, "LeftStickX", 1.0);
        let mut both = step(&mut steered);
        if pad {
            both.reverse();
        }
        let [keys, stick] = both;
        assert!(close(keys.walk, [0.0, 1.0]) && close(stick.walk, [1.0, 0.0]), "{pad}: {keys:?} {stick:?}");
    }
}

#[test]
fn bindings_without_a_person_are_left_out_and_it_cannot_be_loaded() {
    let controls = Controls::default();
    let mut steered = steered(usual_keys(false), &controls, &["ann"]);
    controls.press(KEYS, "KeyW", true);
    controls.push(PAD, "LeftStickX", 1.0);
    controls.press(PAD, "ButtonSouth", true);
    for _ in 0..3 {
        steered.step().unwrap();
    }
    assert!(steered.look(ANN).is_some() && steered.look(BEN).is_none());
    assert_eq!(steered.ruled().recording().unwrap().seats(), 1);
    assert!(commands(&steered, ANN).iter().all(|ann| close(ann.walk, [0.0, 1.0]) && !ann.jump));

    assert!(Steered::<NoRules>::load(&SCENE).is_err());
}
