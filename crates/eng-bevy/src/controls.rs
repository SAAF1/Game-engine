//! Keys, mouse and gamepads become commands. The window puts what happens into [`Controls`], and [`Steered`] takes it out
//! before each step. Every player has a device, a command and a look of their own.

use crate::{
    eyes::{Eyes, Past, look_now},
    replayed::Kept,
};
use bevy::{
    input::{
        ButtonState, InputSystems,
        gamepad::{Gamepad, GamepadAxis, GamepadButtonStateChangedEvent},
        keyboard::KeyboardInput,
        mouse::{MouseButtonInput, MouseMotion},
    },
    prelude::*,
    window::WindowFocused,
};
use eng_assets::AssetManifest;
use eng_input::{Device, DeviceInput, Look, Mapper, Mapping, PlayerId};
use eng_ocean::{SeaState, pieces::Tank};
use eng_rules::{Ruled, Rules};
use eng_sim::{Came, Flying, Frame, Rise, Scenario, SimApi, SimError};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// The first player has the keyboard and the mouse, the second the first gamepad.
const KEYS: &str = include_str!("controls.ron");

/// Two taps of a button may wait for the steps that they need, and the end of a press before them. More of them in so
/// short a time count as two.
const TAPS: usize = 2;

/// The keys that come with the engine. With `pad` the first player has the gamepad, and the second the keyboard.
pub fn usual_keys(pad: bool) -> Mapping {
    let mut mapping = Mapping::from_ron(KEYS).expect("a test reads this file");
    if pad {
        mapping.bindings.iter_mut().for_each(|binding| binding.player.0 = 1 - binding.player.0);
    }
    mapping
}

#[derive(Default)]
struct Button {
    /// As the last step saw it.
    down: bool,
    /// What it did since then, always the other way round from before. Each step sees one of these, so none sees nothing of
    /// a tap between two steps.
    then: VecDeque<bool>,
}

#[derive(Default)]
struct Held {
    buttons: BTreeMap<String, Button>,
    axes: BTreeMap<String, f64>,
    moved: [f64; 2],
}

/// What the devices do, shared by the window and [`Steered`].
#[derive(Resource, Clone, Default)]
pub struct Controls(Arc<Mutex<BTreeMap<Device, Held>>>);

impl Controls {
    fn held(&self) -> MutexGuard<'_, BTreeMap<Device, Held>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A key or button goes down or up. Saying the same again changes nothing.
    pub fn press(&self, device: Device, button: &str, down: bool) {
        let mut held = self.held();
        let button = held.entry(device).or_default().buttons.entry(button.into()).or_default();
        if button.then.back().copied().unwrap_or(button.down) == down {
            return;
        }
        if button.then.len() == 2 * TAPS + usize::from(button.down) {
            // Without its last change it is as it is to be now.
            button.then.pop_back();
        } else {
            button.then.push_back(down);
        }
    }

    /// Where a stick is now.
    pub fn push(&self, device: Device, axis: &str, to: f64) {
        self.held().entry(device).or_default().axes.insert(axis.into(), to);
    }

    /// The mouse has moved this far to the right and up.
    pub fn turn(&self, device: Device, right: f64, up: f64) {
        let mut held = self.held();
        let moved = &mut held.entry(device).or_default().moved;
        *moved = [moved[0] + right, moved[1] + up];
    }

    /// Lets go of everything, and forgets what waits. For a window that isn't the one in use any more.
    pub fn let_go(&self) {
        self.held().clear();
    }

    /// The same for one device, such as a gamepad that is gone.
    pub fn let_go_of(&self, device: Device) {
        self.held().remove(&device);
    }

    /// What the coming step sees. The next one sees the next change of each button, and no move of the mouse again.
    fn take(&self) -> BTreeMap<Device, DeviceInput> {
        let seen = |held: &mut Held| {
            held.buttons.values_mut().for_each(|button| button.down = button.then.pop_front().unwrap_or(button.down));
            held.buttons.retain(|_, button| button.down || !button.then.is_empty());
            DeviceInput {
                buttons: held.buttons.iter().filter(|(_, button)| button.down).map(|(name, _)| name.clone()).collect(),
                axes: held.axes.clone(),
                look: None,
                look_delta: std::mem::take(&mut held.moved),
            }
        };
        self.held().iter_mut().map(|(device, held)| (*device, seen(held))).collect()
    }

    /// Only how far each mouse has moved since the last step.
    pub(crate) fn moved(&self) -> BTreeMap<Device, DeviceInput> {
        let only = |held: &Held| DeviceInput { look_delta: held.moved, ..default() };
        self.held().iter().map(|(device, held)| (*device, only(held))).collect()
    }
}

/// A simulation that people steer: a game, or a plain scenario with [`eng_rules::NoRules`].
///
/// It has to play in line: in [`crate::ahead`] a key would act up to six steps late. It records nothing itself, see
/// [`Ruled::record_to`].
pub struct Steered<R: Rules> {
    ruled: Ruled<R>,
    mapper: Mapper,
    controls: Controls,
    past: Past,
    kept: Option<Kept>,
}

impl<R: Rules> Steered<R> {
    /// Bindings for a player who isn't there are left out.
    pub fn new(ruled: Ruled<R>, mut mapping: Mapping, controls: Controls) -> Self {
        mapping.bindings.retain(|binding| ruled.sim().wanted(binding.player).is_some());
        let (mapper, past) = (Mapper::new(mapping), Past::default());
        past.keep(ruled.sim(), Some((mapper.clone(), controls.clone())));
        Self { ruled, mapper, controls, past, kept: None }
    }

    pub fn ruled(&self) -> &Ruled<R> {
        &self.ruled
    }

    /// To record, or to give orders.
    pub fn ruled_mut(&mut self) -> &mut Ruled<R> {
        &mut self.ruled
    }

    /// Where a player looks right now, for their picture: as in the last step, and then whatever the mouse has moved since.
    /// `None` if they have no device here.
    pub fn look(&self, player: PlayerId) -> Option<Look> {
        look_now(&self.mapper, &self.controls, player)
    }

    /// What a player sees, for the camera.
    pub fn eyes(&self, player: PlayerId) -> Result<Eyes, SimError> {
        self.past.eyes(self.ruled.sim(), player)
    }

    /// Records into this file from the first step on: every 10 s of play, when a step fails, and with its fingerprint when
    /// this is dropped. It takes the place of any other recording.
    pub fn record(&mut self, file: &Path) -> Result<(), SimError> {
        let sim = self.ruled.sim();
        if sim.tick() != 0 {
            return Err(SimError::Input("a recording has to begin with the first step".into()));
        }
        let kept = Kept::new(file, sim)?;
        // Not the name of the file: its folder can hold somebody's name.
        let recording = self.ruled.new_recording("played")?;
        self.ruled.record_to(recording)?;
        self.kept = Some(kept);
        Ok(())
    }

    /// The last writing of a recording.
    fn close(&mut self, well: bool) {
        let recording = self.ruled.recording().filter(|recording| recording.steps() > 0);
        if let Some((kept, recording)) = self.kept.take().zip(recording) {
            kept.close(self.ruled.sim(), recording.clone(), well);
        }
    }

    fn try_step(&mut self) -> Result<(), SimError> {
        let commands = self.mapper.sample(self.ruled.sim().tick(), &self.controls.take());
        self.ruled.command(&commands)?;
        self.ruled.step()?;
        self.past.keep(self.ruled.sim(), Some((self.mapper.clone(), self.controls.clone())));
        match (&mut self.kept, self.ruled.recording()) {
            (Some(kept), Some(recording)) => kept.step(self.ruled.sim(), recording),
            _ => Ok(()),
        }
    }
}

impl<R: Rules> SimApi for Steered<R> {
    /// Refused, so "play again" is off while somebody plays: a file says nothing of keys, players or a recording.
    fn load(_: &Path) -> Result<Self, SimError> {
        Err(SimError::Input("somebody is playing".into()))
    }

    fn step(&mut self) -> Result<(), SimError> {
        let done = self.try_step();
        if done.is_err() {
            self.close(false);
        }
        done
    }

    fn scenario(&self) -> &Scenario {
        self.ruled.scenario()
    }

    fn model(&self, name: &str) -> Option<&AssetManifest> {
        self.ruled.model(name)
    }

    fn sea(&self) -> Option<&SeaState> {
        self.ruled.sea()
    }

    fn frame(&self) -> &Frame {
        self.ruled.frame()
    }

    fn loose(&self, object: &str) -> Option<&Tank> {
        self.ruled.loose(object)
    }

    fn came(&self, object: &str) -> &[Came] {
        self.ruled.came(object)
    }

    fn rises(&self, object: &str) -> &[Rise] {
        self.ruled.rises(object)
    }

    fn flying(&self) -> &[Flying] {
        self.ruled.flying()
    }
}

impl<R: Rules> Drop for Steered<R> {
    fn drop(&mut self) {
        self.close(!std::thread::panicking());
    }
}

/// Puts what the window hears into [`Controls`], before each picture. Names are those of [`eng_input::Mapping`]: `KeyW`,
/// `MouseLeft`, `ButtonSouth`, `LeftStickX`.
pub struct ControlsPlugin(pub Controls);

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone()).add_systems(PreUpdate, listen.after(InputSystems));
    }
}

const KEYBOARD: Device = Device::KeyboardMouse(0);

/// Which gamepad is which. One that comes back is the same as before, and a new one takes the place of one that is gone.
#[derive(Default)]
struct Pads(Vec<Entity>);

impl Pads {
    fn number(&mut self, pad: Entity, there: impl Fn(Entity) -> bool) -> Device {
        let known = self.0.iter().position(|known| *known == pad);
        let place = known.or_else(|| self.0.iter().position(|known| !there(*known))).unwrap_or(self.0.len());
        self.0.resize(self.0.len().max(place + 1), pad);
        self.0[place] = pad;
        Device::Gamepad(place as u32)
    }
}

#[allow(clippy::too_many_arguments)]
fn listen(
    controls: Res<Controls>,
    mut focus: MessageReader<WindowFocused>,
    mut keys: MessageReader<KeyboardInput>,
    mut clicks: MessageReader<MouseButtonInput>,
    mut moves: MessageReader<MouseMotion>,
    mut presses: MessageReader<GamepadButtonStateChangedEvent>,
    pads: Query<(Entity, &Gamepad)>,
    mut known: Local<Pads>,
    mut away: Local<bool>,
) {
    // Nobody knows whether a key came before or after the focus went, so that whole picture counts for nothing.
    let mut left = *away;
    for change in focus.read() {
        left |= !change.focused;
        *away = !change.focused;
    }
    if left {
        controls.let_go();
        keys.clear();
        clicks.clear();
        moves.clear();
        presses.clear();
        return;
    }
    let down = |state: ButtonState| state.is_pressed();
    for key in keys.read() {
        controls.press(KEYBOARD, &format!("{:?}", key.key_code), down(key.state));
    }
    for click in clicks.read() {
        controls.press(KEYBOARD, &format!("Mouse{:?}", click.button), down(click.state));
    }
    for MouseMotion { delta } in moves.read() {
        // A window counts downwards.
        controls.turn(KEYBOARD, delta.x.into(), (-delta.y).into());
    }
    let there = |pad| pads.contains(pad);
    for (place, _) in known.0.iter().enumerate().filter(|(_, pad)| !there(**pad)) {
        controls.let_go_of(Device::Gamepad(place as u32));
    }
    for (pad, state) in &pads {
        let device = known.number(pad, there);
        for axis in GamepadAxis::all() {
            controls.push(device, &format!("{axis:?}"), state.get(axis).unwrap_or(0.0).into());
        }
    }
    for press in presses.read().filter(|press| there(press.entity)) {
        let device = known.number(press.entity, there);
        controls.press(device, &format!("Button{:?}", press.button), down(press.state));
    }
}
