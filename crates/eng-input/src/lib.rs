//! Commands, input mappings, recording and deterministic replay.
//! No Bevy, no clock, no threads, no `unsafe`, no game words.
//! Radians; right-handed `+Y` up; yaw `0` faces `-Z`, `+yaw` turns CCW from above, `+pitch` tilts up.

#![forbid(unsafe_code)]

mod mapping;
mod queue;
mod recording;

pub use mapping::{
    Binding, ClimbBinding, Device, DeviceInput, HeightBinding, LookBinding, Mapper, MapperState, Mapping, PlayerMapping,
};
pub use queue::{Anomaly, CommandQueue, MAX_NOTICES};
pub use recording::{Player, Recording, RecordingHeader};

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};

pub const FORMAT_VERSION: u32 = 1;
pub const DEFAULT_DT: f64 = 1.0 / 60.0;
/// The longest text a [`Mapping`] may be. Recordings have no limit: whatever was written can be read.
pub const MAX_MAPPING_BYTES: usize = 64 * 1024;
/// The longest recording, over two years at 60 steps a second. A damaged file could ask for an endless replay.
pub const MAX_STEPS: u64 = 1 << 32;
const MAX_NESTING: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputError {
    pub line: Option<usize>,
    pub message: String,
}
impl InputError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self { line: None, message: message.into() }
    }
    pub(crate) fn at_line(line: usize, message: impl Into<String>) -> Self {
        Self { line: Some(line.max(1)), message: message.into() }
    }
}
impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(l) = self.line {
            write!(f, "line {l}: ")?;
        }
        f.write_str(&self.message)
    }
}
impl std::error::Error for InputError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerId(pub u32);

/// Absolute view orientation in radians (never a delta).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub yaw: f64,
    pub pitch: f64,
}

/// Named action state: held until changed/released, or active for one step only.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Hold(f64),
    Pulse(f64),
}
impl Action {
    pub fn value(self) -> f64 {
        let (Self::Hold(v) | Self::Pulse(v)) = self;
        v
    }
    pub fn is_pulse(self) -> bool {
        matches!(self, Self::Pulse(_))
    }
}

/// One player's input for a single fixed simulation step.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub step: u64,
    pub player: PlayerId,
    /// Look-relative `[right, ahead]`, length `0..=1`.
    pub walk: [f64; 2],
    pub look: Look,
    pub jump: bool,
    /// How tall to be, metres. `None` stands up.
    pub height: Option<f64>,
    /// Speed along a ladder, m/s, negative for down. `Some(0.0)` holds still, `None` lets go.
    pub climb: Option<f64>,
    pub actions: BTreeMap<String, Action>,
}
impl Command {
    pub fn idle(step: u64, player: PlayerId) -> Self {
        Self { step, player, ..Self::default() }
    }
    pub fn action(&self, name: &str) -> Option<Action> {
        self.actions.get(name).copied()
    }
    pub fn action_value(&self, name: &str) -> f64 {
        self.actions.get(name).map_or(0.0, |a| a.value())
    }
    /// Converts look-relative `[right, ahead]` to world `[x, 0.0, z]` m/s via pure-Rust `libm`.
    pub fn walk_world(&self, max_speed: f64) -> [f64; 3] {
        let (s, c) = (libm::sin(self.look.yaw), libm::cos(self.look.yaw));
        [(self.walk[0] * c - self.walk[1] * s) * max_speed, 0.0, (-self.walk[0] * s - self.walk[1] * c) * max_speed]
    }
    /// Copy advanced to `step` with one-step pulses cleared.
    pub fn carried_to(&self, step: u64) -> Self {
        let actions = self.actions.iter().filter(|(_, a)| !a.is_pulse()).map(|(k, v)| (k.clone(), *v)).collect();
        Self { step, jump: false, actions, ..self.clone() }
    }
    /// Bit-exact equality (distinguishes `-0.0` from `+0.0`).
    pub fn bits_eq(&self, o: &Self) -> bool {
        let (f, fo) = (f64::to_bits, |v: Option<f64>| v.map(f64::to_bits));
        let k = |c: &Self| {
            let (w, l) = (c.walk.map(f), c.look);
            (c.step, c.player, w, f(l.yaw), f(l.pitch), c.jump, fo(c.height), fo(c.climb))
        };
        let ae = |((ka, va), (kb, vb)): ((&String, &Action), (&String, &Action))| {
            ka == kb && va.is_pulse() == vb.is_pulse() && f(va.value()) == f(vb.value())
        };
        k(self) == k(o) && self.actions.len() == o.actions.len() && self.actions.iter().zip(&o.actions).all(ae)
    }
    pub fn validate(&self) -> Result<(), InputError> {
        let ok = walk_ok(self.walk)
            && self.look.yaw.is_finite()
            && self.look.pitch.is_finite()
            && self.height.is_none_or(|h| h.is_finite() && h > 0.0)
            && self.climb.is_none_or(f64::is_finite)
            && self.actions.iter().all(|(n, a)| !n.is_empty() && a.value().is_finite());
        ok.then_some(()).ok_or_else(|| InputError::new("invalid command"))
    }
}

pub(crate) fn walk_ok([x, y]: [f64; 2]) -> bool {
    // Rejects NaN, infinities, overflowed squares, and lengths above 1 (+ small rounding slack).
    x * x + y * y <= 1.0 + 1e-9
}
pub(crate) fn parse_ron<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, InputError> {
    let max_line = text.lines().count().max(1);
    ron::Options::default()
        .with_recursion_limit(MAX_NESTING)
        .from_str(text)
        .map_err(|e| InputError::at_line(e.span.start.line.clamp(1, max_line), e.code.to_string()))
}

/// Locates `key:` outside strings/comments, returning `(field_line, array_item_lines)`.
pub(crate) fn key_lines(text: &str, key: &str) -> (usize, Vec<usize>) {
    let (b, nd, mut i, mut ln) = (text.as_bytes(), key.as_bytes(), 0, 1usize);
    let (mut m, mut found, mut arr, mut d, mut need, mut items) = (0u8, None, false, 0usize, true, Vec::new());
    while i < b.len() {
        let (c, r) = (b[i], &b[i..]);
        match (m, c) {
            (1, b'\\') => m = 2,
            (1, b'"') | (3, b'\n') => m = 0,
            (2, _) => m = 1,
            (1..=3, _) => {}
            (4.., _) if r.starts_with(b"/*") => (m, i) = (m.saturating_add(1), i + 1),
            (4.., _) if r.starts_with(b"*/") => (m, i) = (if m == 4 { 0 } else { m - 1 }, i + 1),
            (4.., _) => {}
            (_, _) if r.starts_with(b"//") || r.starts_with(b"/*") => {
                (m, i) = (if r[1] == b'/' { 3 } else { 4 }, i + 1)
            }
            (_, b']') if arr && d == 0 => break,
            (_, b',') if arr && d == 0 => need = true,
            (_, b')' | b']' | b'}') if arr => d = d.saturating_sub(1),
            (_, _) if arr && !c.is_ascii_whitespace() => {
                if d == 0 && std::mem::take(&mut need) {
                    items.push(ln);
                }
                (m, d) = (u8::from(c == b'"'), d + usize::from(matches!(c, b'(' | b'[' | b'{')));
            }
            (_, b'"') if !arr => m = 1,
            _ if !arr && found.is_some_and(|(_, after)| i >= after) && !c.is_ascii_whitespace() => {
                if c == b'[' {
                    arr = true
                } else {
                    break;
                }
            }
            _ if !arr
                && found.is_none()
                && r.starts_with(nd)
                && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) =>
            {
                if let Some(off) = r[nd.len()..].iter().position(|x| !matches!(x, b' ' | b'\t'))
                    && r.get(nd.len() + off) == Some(&b':')
                {
                    let j = i + nd.len() + off;
                    (found, i) = (Some((ln, j + 1)), j);
                }
            }
            _ => {}
        }
        ln += usize::from(c == b'\n');
        i += 1;
    }
    (found.map_or(1, |(l, _)| l), items)
}
