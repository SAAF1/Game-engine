//! Plain-name input mapping (keyboard, mouse, gamepad) loaded from RON text files.

use crate::{
    Action, Command, DEFAULT_DT, FORMAT_VERSION, InputError, Look, MAX_MAPPING_BYTES, PlayerId, key_lines, parse_ron,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Device {
    KeyboardMouse(u32),
    Gamepad(u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceInput {
    pub buttons: BTreeSet<String>,
    pub axes: BTreeMap<String, f64>,
    pub look: Option<Look>,
    /// How far the pointer moved since the last sample: right, then up. Windows count y downward, so turn it around.
    pub look_delta: [f64; 2],
}

/// Control binding mapping buttons (alias `buttons` for `positive`) and/or axes to a scalar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Binding {
    #[serde(alias = "buttons")]
    pub positive: Vec<String>,
    pub negative: Vec<String>,
    pub axes: Vec<String>,
    pub dead_zone: f64,
    pub invert: bool,
    pub pulse: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LookBinding {
    pub yaw_axes: Vec<String>,
    pub pitch_axes: Vec<String>,
    pub dead_zone: f64,
    pub invert_yaw: bool,
    pub invert_pitch: bool,
    pub pointer_sensitivity: f64,
    pub stick_speed: f64,
}
impl Default for LookBinding {
    fn default() -> Self {
        Self {
            yaw_axes: vec![],
            pitch_axes: vec![],
            dead_zone: 0.0,
            invert_yaw: false,
            invert_pitch: false,
            pointer_sensitivity: 0.002,
            stick_speed: 2.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightBinding {
    pub buttons: Vec<String>,
    pub crouched: f64,
    #[serde(default)]
    pub toggle: bool,
}

/// With no key down people hold still on a ladder. `let_go` lets go, until the climbing keys have been up once.
/// Whoever passes commands on decides what a jump does, because only they know who is on a ladder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClimbBinding {
    pub binding: Binding,
    /// Metres per second with a key down.
    pub speed: f64,
    #[serde(default)]
    pub let_go: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerMapping {
    pub player: PlayerId,
    pub device: Device,
    #[serde(default)]
    pub walk_right: Binding,
    #[serde(default)]
    pub walk_ahead: Binding,
    #[serde(default)]
    pub look: LookBinding,
    #[serde(default)]
    pub jump: Vec<String>,
    #[serde(default)]
    pub height: Option<HeightBinding>,
    #[serde(default)]
    pub climb: Option<ClimbBinding>,
    #[serde(default)]
    pub actions: BTreeMap<String, Binding>,
}

fn default_dt() -> f64 {
    DEFAULT_DT
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub version: u32,
    #[serde(default = "default_dt")]
    pub dt: f64,
    pub bindings: Vec<PlayerMapping>,
}

impl Mapping {
    pub fn from_ron(text: &str) -> Result<Self, InputError> {
        if text.len() > MAX_MAPPING_BYTES {
            return Err(InputError::at_line(1, format!("a mapping of over {MAX_MAPPING_BYTES} bytes")));
        }
        let m: Self = parse_ron(text)?;
        m.validate(text)?;
        Ok(m)
    }
    pub fn to_ron(&self) -> Result<String, InputError> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new().compact_arrays(true))
            .map_err(|e| InputError::new(e.to_string()))
    }
    fn validate(&self, text: &str) -> Result<(), InputError> {
        if self.version != FORMAT_VERSION || !(self.dt.is_finite() && self.dt > 0.0) {
            let k = if self.version != FORMAT_VERSION { "version" } else { "dt" };
            return Err(InputError::at_line(key_lines(text, k).0, format!("invalid {k}")));
        }
        let ((fb, lines), mut ps, mut ds) = (key_lines(text, "bindings"), BTreeSet::new(), BTreeSet::new());
        let dz_ok = |d: f64| d.is_finite() && (0.0..1.0).contains(&d);
        let ne = |xs: &[String]| !xs.iter().any(String::is_empty);
        let b_ok = |b: &Binding| ne(&b.positive) && ne(&b.negative) && ne(&b.axes) && dz_ok(b.dead_zone);
        let nn = |v: f64| v.is_finite() && v >= 0.0;
        for (i, pm) in self.bindings.iter().enumerate() {
            let (l, bs) = (&pm.look, [&pm.walk_right, &pm.walk_ahead]);
            let names = [&l.yaw_axes, &l.pitch_axes, &pm.jump].into_iter().all(|xs| ne(xs));
            let ok = ps.insert(pm.player)
                && ds.insert(pm.device)
                && bs.into_iter().chain(pm.climb.as_ref().map(|c| &c.binding)).chain(pm.actions.values()).all(b_ok)
                && pm.climb.as_ref().is_none_or(|c| nn(c.speed) && c.speed > 0.0 && ne(&c.let_go))
                && names
                && !pm.actions.keys().any(String::is_empty)
                && dz_ok(l.dead_zone)
                && nn(l.pointer_sensitivity)
                && nn(l.stick_speed)
                && pm.height.as_ref().is_none_or(|h| h.crouched.is_finite() && h.crouched > 0.0 && ne(&h.buttons));
            if !ok {
                return Err(InputError::at_line(lines.get(i).copied().unwrap_or(fb), "invalid or duplicate binding"));
            }
        }
        Ok(())
    }
}

/// Stateful sampler converting per-device snapshots into absolute [`Command`]s each step.
#[derive(Clone, Debug)]
pub struct Mapper {
    mapping: Mapping,
    state: MapperState,
}
/// What a [`Mapper`] remembers between samples, to store in a saved game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MapperState(BTreeMap<PlayerId, InputState>);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct InputState {
    look: Look,
    crouched: bool,
    prev_jump: bool,
    prev_crouch: bool,
    let_go: bool,
    prev_actions: BTreeMap<String, bool>,
}

impl Mapper {
    pub fn new(mapping: Mapping) -> Self {
        Self { mapping, state: MapperState::default() }
    }
    pub fn state(&self) -> &MapperState {
        &self.state
    }
    /// Goes on from a saved state.
    pub fn restore(&mut self, state: MapperState) -> Result<(), InputError> {
        if !state.0.values().all(|s| s.look.yaw.is_finite() && s.look.pitch.is_finite()) {
            return Err(InputError::new("invalid look"));
        }
        self.state = state;
        Ok(())
    }
    /// Changes the keys. Everyone keeps looking where they looked.
    pub fn rebind(&mut self, mapping: Mapping) {
        self.mapping = mapping;
    }
    pub fn sample(&mut self, step: u64, devices: &BTreeMap<Device, DeviceInput>) -> Vec<Command> {
        let (empty, dt, mut out) =
            (DeviceInput::default(), self.mapping.dt, Vec::with_capacity(self.mapping.bindings.len()));
        for pm in &self.mapping.bindings {
            let st = self.state.0.entry(pm.player).or_default();
            let raw = devices.get(&pm.device).unwrap_or(&empty);
            let any = |bs: &[String]| bs.iter().any(|b| raw.buttons.contains(b));
            let (wx, wy) = (eval_b(raw, &pm.walk_right), eval_b(raw, &pm.walk_ahead));
            let scale = libm::hypot(wx, wy).max(1.0);
            update_look(&mut st.look, raw, &pm.look, dt);
            let jd = any(&pm.jump);
            let jump = !std::mem::replace(&mut st.prev_jump, jd) && jd;
            let height = pm.height.as_ref().and_then(|h| {
                let d = any(&h.buttons);
                let p = !std::mem::replace(&mut st.prev_crouch, d) && d;
                st.crouched = if h.toggle { st.crouched ^ p } else { d };
                st.crouched.then_some(h.crouched)
            });
            let climb = pm.climb.as_ref().and_then(|c| {
                let v = eval_b(raw, &c.binding);
                st.let_go = any(&c.let_go) || (st.let_go && v != 0.0);
                (!st.let_go).then_some(v * c.speed)
            });
            let mut actions = BTreeMap::new();
            for (n, b) in &pm.actions {
                let v = eval_b(raw, b);
                let (on, was) = (v != 0.0, st.prev_actions.insert(n.clone(), v != 0.0).unwrap_or(false));
                if b.pulse && on && !was {
                    actions.insert(n.clone(), Action::Pulse(v));
                } else if !b.pulse && on {
                    actions.insert(n.clone(), Action::Hold(v));
                }
            }
            let walk = [wx / scale, wy / scale];
            out.push(Command { step, player: pm.player, walk, look: st.look, jump, height, climb, actions });
        }
        out.sort_by_key(|c| c.player);
        out
    }
}

fn update_look(look: &mut Look, raw: &DeviceInput, b: &LookBinding, dt: f64) {
    let wrap = |y: f64| match libm::remainder(y, std::f64::consts::TAU) {
        r if r <= -std::f64::consts::PI => r + std::f64::consts::TAU,
        r => r,
    };
    let cp = |p: f64| p.clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
    if let Some(a) = raw.look.filter(|a| a.yaw.is_finite() && a.pitch.is_finite()) {
        return *look = Look { yaw: wrap(a.yaw), pitch: cp(a.pitch) };
    }
    let d = |i: usize, ks: &[String]| {
        let p = raw.look_delta[i] * b.pointer_sensitivity;
        let s = ks.iter().filter_map(|k| raw.axes.get(k)).filter(|v| v.is_finite()).sum();
        (if p.is_finite() { p } else { 0.0 }) + dz(s, b.dead_zone) * b.stick_speed * dt
    };
    let (dy, dp) = (d(0, &b.yaw_axes), d(1, &b.pitch_axes));
    let (ny, np) = (look.yaw + if b.invert_yaw { dy } else { -dy }, look.pitch + if b.invert_pitch { -dp } else { dp });
    if ny.is_finite() {
        look.yaw = wrap(ny);
    }
    if np.is_finite() {
        look.pitch = cp(np);
    }
}
fn eval_b(raw: &DeviceInput, b: &Binding) -> f64 {
    let s = f64::from(b.positive.iter().any(|k| raw.buttons.contains(k)))
        - f64::from(b.negative.iter().any(|k| raw.buttons.contains(k)))
        + b.axes.iter().filter_map(|k| raw.axes.get(k)).filter(|v| v.is_finite()).sum::<f64>();
    if b.invert { -dz(s, b.dead_zone) } else { dz(s, b.dead_zone) }
}
fn dz(v: f64, d: f64) -> f64 {
    let m = v.abs().min(1.0);
    if m <= d { 0.0 } else { v.signum() * (m - d) / (1.0 - d) }
}
