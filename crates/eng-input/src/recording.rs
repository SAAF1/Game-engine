//! Versioned delta-only command recordings with byte-for-byte RON round-tripping and seekable replay.

use crate::{Action, Command, FORMAT_VERSION, InputError, Look, MAX_STEPS, PlayerId, key_lines, parse_ron, walk_ok};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordingHeader {
    pub version: u32,
    pub dt: f64,
    pub scenario: String,
    pub scenario_hash: String,
    pub players: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Op {
    W(f64, f64),
    L(f64, f64),
    J,
    H(Option<f64>),
    C(Option<f64>),
    A(u32, f64),
    R(u32),
    P(u32, f64),
}
/// So that a damaged file can't ask for all memory.
const MOST_SEATS: usize = 1 << 16;
type Delta = (u64, u32, Vec<Op>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRepr {
    version: u32,
    dt: f64,
    scenario: String,
    scenario_hash: String,
    players: Vec<String>,
    actions: Vec<String>,
    deltas: Vec<Delta>,
    steps: u64,
    fingerprint: Option<String>,
    /// Files without these two are as old recordings always were.
    #[serde(default)]
    seats: Option<u32>,
    #[serde(default)]
    orders: Vec<(u64, String)>,
}

/// Delta-only session recording storing exact IEEE-754 float values in canonical RON.
#[derive(Clone, Debug)]
pub struct Recording {
    header: RecordingHeader,
    actions: Vec<String>,
    deltas: Vec<Delta>,
    fingerprint: Option<String>,
    /// What else was asked for before each step, in the order given. It means something only to whoever wrote it.
    orders: Vec<(u64, String)>,
    /// One for each player, also for those who came later.
    state: Vec<Command>,
    last_emitted: u64,
    /// One past the last step recorded, or later if it was ended later.
    steps: u64,
    /// The last player recorded in the last step.
    last_player: Option<u32>,
    /// The last step was begun by an order, and may still get commands.
    begun: bool,
}

impl PartialEq for Recording {
    fn eq(&self, o: &Self) -> bool {
        (&self.header, &self.actions, &self.deltas, self.steps, &self.fingerprint, &self.orders, self.seats())
            == (&o.header, &o.actions, &o.deltas, o.steps, &o.fingerprint, &o.orders, o.seats())
    }
}

impl Recording {
    /// Creates an empty recording; `scenario_hash` is stored verbatim and never computed.
    pub fn new(dt: f64, s: impl Into<String>, hash: impl Into<String>, pl: Vec<String>) -> Result<Self, InputError> {
        let header = RecordingHeader {
            version: FORMAT_VERSION,
            dt,
            scenario: s.into(),
            scenario_hash: hash.into(),
            players: pl,
        };
        validate_header(&header, None)?;
        Ok(Self::empty(header))
    }

    /// For a run that starts without players. It can only be written once it has a player or an order.
    pub fn without_players(dt: f64, s: impl Into<String>, hash: impl Into<String>) -> Result<Self, InputError> {
        let mut recording = Self::new(dt, s, hash, vec!["nobody".into()])?;
        recording.header.players.clear();
        Ok(Self::empty(recording.header))
    }

    fn empty(header: RecordingHeader) -> Self {
        let (state, actions, deltas, orders) = (idle(header.players.len(), 0), vec![], vec![], vec![]);
        let (last_emitted, steps) = (0, 0);
        let (fingerprint, last_player, begun) = (None, None, false);
        Self { state, header, actions, deltas, orders, fingerprint, last_emitted, steps, last_player, begun }
    }

    /// How many players there are, with those who came later.
    pub fn seats(&self) -> usize {
        self.state.len()
    }

    /// From now on there are at least this many players. The new ones have done nothing so far.
    pub fn seat(&mut self, players: u32) {
        self.state.extend((self.state.len() as u32..players).map(|i| Command::idle(0, PlayerId(i))));
    }

    /// Something that isn't a command was asked for before this step. Several in one step keep their order.
    pub fn order(&mut self, step: u64, order: impl Into<String>) -> Result<(), InputError> {
        let order = order.into();
        // The last step may still be going on, as with commands.
        if step >= MAX_STEPS || step + 1 < self.steps || self.orders.last().is_some_and(|(last, _)| *last > step) {
            return Err(InputError::new("orders have to be given in the sequence of the steps"));
        }
        if order.is_empty() {
            return Err(InputError::new("an order can't be empty"));
        }
        self.orders.push((step, order));
        if step + 1 > self.steps {
            (self.steps, self.last_player, self.begun) = (step + 1, None, true);
        }
        Ok(())
    }

    /// What was asked for before this step, in the order given.
    pub fn orders(&self, step: u64) -> impl Iterator<Item = &str> {
        let start = self.orders.partition_point(|(other, _)| *other < step);
        self.orders[start..].iter().take_while(move |(other, _)| *other == step).map(|(_, order)| &**order)
    }

    pub fn order_count(&self) -> usize {
        self.orders.len()
    }

    pub fn header(&self) -> &RecordingHeader {
        &self.header
    }
    pub fn fingerprint(&self) -> Option<&str> {
        self.fingerprint.as_deref()
    }
    /// Call before this when the run is over: [`Recording::end`].
    pub fn set_fingerprint(&mut self, fp: Option<String>) {
        self.fingerprint = fp;
    }
    pub fn delta_count(&self) -> usize {
        self.deltas.len()
    }
    /// How long it is. A replay ends here.
    pub fn steps(&self) -> u64 {
        self.steps
    }
    /// The run is over after `steps` steps, also if nobody gave a command in the last ones. Without this, it ends with
    /// the last command. Can't take back what is recorded.
    pub fn end(&mut self, steps: u64) -> Result<(), InputError> {
        if steps < self.steps || steps > MAX_STEPS {
            return Err(InputError::new(format!("can't end after {steps} steps: {} are recorded", self.steps)));
        }
        if steps > self.steps {
            (self.steps, self.last_player, self.begun) = (steps, None, false);
        }
        Ok(())
    }

    pub fn matches_scenario_hash(&self, expected: &str) -> bool {
        self.header.scenario_hash == expected
    }

    /// Appends `cmd` in strictly increasing `(step, player)` order, recording only changes.
    pub fn record(&mut self, c: &Command) -> Result<(), InputError> {
        let p = c.player.0 as usize;
        if p >= self.state.len() {
            return Err(InputError::new(format!("unknown player {}", c.player.0)));
        }
        c.validate()?;
        let next = self.last_player.map_or(self.begun, |l| c.player.0 > l);
        let same = c.step.checked_add(1) == Some(self.steps) && next;
        if c.step >= MAX_STEPS || (c.step < self.steps && !same) {
            return Err(InputError::new("expected strictly increasing (step, player)"));
        }
        let (prev, l) = (&self.state[p], (c.look.yaw.to_bits(), c.look.pitch.to_bits()));
        let mut ops: Vec<Op> = [
            (c.walk.map(f64::to_bits) != prev.walk.map(f64::to_bits)).then_some(Op::W(c.walk[0], c.walk[1])),
            (l != (prev.look.yaw.to_bits(), prev.look.pitch.to_bits())).then_some(Op::L(c.look.yaw, c.look.pitch)),
            c.jump.then_some(Op::J),
            (c.height.map(f64::to_bits) != prev.height.map(f64::to_bits)).then_some(Op::H(c.height)),
            (c.climb.map(f64::to_bits) != prev.climb.map(f64::to_bits)).then_some(Op::C(c.climb)),
        ]
        .into_iter()
        .flatten()
        .collect();
        for n in prev.actions.keys().filter(|n| !matches!(c.actions.get(*n), Some(Action::Hold(_)))) {
            ops.push(Op::R(intern(&mut self.actions, n)?));
        }
        for (n, &a) in &c.actions {
            let same = |v: f64| matches!(prev.actions.get(n), Some(Action::Hold(pv)) if pv.to_bits() == v.to_bits());
            match a {
                Action::Hold(v) if !same(v) => ops.push(Op::A(intern(&mut self.actions, n)?, v)),
                Action::Pulse(v) => ops.push(Op::P(intern(&mut self.actions, n)?, v)),
                Action::Hold(_) => {}
            }
        }
        self.state[p] = c.carried_to(c.step);
        (self.steps, self.last_player) = (c.step + 1, Some(c.player.0));
        if !ops.is_empty() {
            self.deltas.push((c.step - self.last_emitted, c.player.0, ops));
            self.last_emitted = c.step;
        }
        Ok(())
    }

    pub fn to_ron(&self) -> Result<String, InputError> {
        let h = &self.header;
        if self.state.is_empty() && self.orders.is_empty() {
            return Err(InputError::new("a recording without players or orders has nothing in it"));
        }
        let (dt, sc, sh) = (ron_s(&h.dt)?, ron_s(&h.scenario)?, ron_s(&h.scenario_hash)?);
        let (pl, ac, fp) = (ron_s(&h.players)?, ron_s(&self.actions)?, ron_s(&self.fingerprint)?);
        let mut out = format!(
            "(\n    version: {},\n    dt: {dt},\n    scenario: {sc},\n    scenario_hash: {sh},\n    players: {pl},\n    actions: {ac},\n    deltas: [\n",
            h.version
        );
        for d in &self.deltas {
            let _ = writeln!(out, "{},", ron_s(d)?);
        }
        let _ = writeln!(out, "    ],\n    steps: {},\n    fingerprint: {fp},", self.steps);
        if self.state.len() > h.players.len() {
            let _ = writeln!(out, "    seats: Some({}),", self.state.len());
        }
        if !self.orders.is_empty() {
            out.push_str("    orders: [\n");
            for order in &self.orders {
                let _ = writeln!(out, "{},", ron_s(order)?);
            }
            out.push_str("    ],\n");
        }
        out.push_str(")\n");
        Ok(out)
    }

    /// Reads a file. Recording can go on with the step after its last one.
    pub fn from_ron(text: &str) -> Result<Self, InputError> {
        let file: FileRepr = parse_ron(text)?;
        let FileRepr { version, dt, scenario, scenario_hash, players, actions, deltas, .. } = file;
        let FileRepr { steps, fingerprint, seats, orders, .. } = file;
        let header = RecordingHeader { version, dt, scenario, scenario_hash, players };
        // Without players from the start there have to be later ones, or orders.
        if !header.players.is_empty() || (orders.is_empty() && seats.is_none_or(|seats| seats == 0)) {
            validate_header(&header, Some(text))?;
        } else {
            validate_header(&RecordingHeader { players: vec!["nobody".into()], ..header.clone() }, Some(text))?;
        }
        let players = seats.map_or(header.players.len(), |seats| seats as usize);
        if players < header.players.len() || players > MOST_SEATS {
            return Err(InputError::at_line(key_lines(text, "seats").0, "invalid seats"));
        }
        let (first, lines) = key_lines(text, "orders");
        let mut before = 0;
        for (i, (step, order)) in orders.iter().enumerate() {
            if *step < before || *step >= steps || order.is_empty() {
                let line = lines.get(i).copied().unwrap_or(first);
                return Err(InputError::at_line(line, format!("invalid order for step {step}")));
            }
            before = *step;
        }
        let mut sa = BTreeSet::new();
        if u32::try_from(actions.len()).is_err() || actions.iter().any(|n| n.is_empty() || !sa.insert(n.as_str())) {
            return Err(InputError::at_line(key_lines(text, "actions").0, "invalid or duplicate action"));
        }
        let ((fb, dl), mut step, mut last) = (key_lines(text, "deltas"), 0u64, None::<(u64, u32)>);
        let mut state = idle(players, 0);
        for (i, (ds, pl, ops)) in deltas.iter().enumerate() {
            let ln = dl.get(i).copied().unwrap_or(fb);
            step = step.checked_add(*ds).ok_or_else(|| InputError::at_line(ln, "step overflow"))?;
            if (*pl as usize) >= players || ops.is_empty() || last.is_some_and(|p| (step, *pl) <= p) {
                return Err(InputError::at_line(ln, format!("invalid delta ({step}, {pl})")));
            }
            validate_ops(ops, actions.len()).map_err(|m| InputError::at_line(ln, m))?;
            apply_ops(&mut state[*pl as usize], &actions, ops, false);
            last = Some((step, *pl));
        }
        if steps > MAX_STEPS {
            return Err(InputError::at_line(key_lines(text, "steps").0, format!("more than {MAX_STEPS} steps")));
        }
        if last.is_some_and(|(s, _)| s >= steps) {
            return Err(InputError::at_line(key_lines(text, "steps").0, "steps ends before the last change"));
        }
        let (last_emitted, last_player, begun) = (step, None, false);
        Ok(Self { state, header, actions, deltas, orders, fingerprint, last_emitted, steps, last_player, begun })
    }

    pub fn player(&self, start_step: u64) -> Player<'_> {
        let mut p = Player { rec: self, cursor: 0, cursor_step: 0, next_step: 0, state: vec![] };
        p.seek(start_step);
        p
    }
}

/// Replay cursor delivering bit-exact commands at every step, starting from any step.
pub struct Player<'a> {
    rec: &'a Recording,
    cursor: usize,
    cursor_step: u64,
    next_step: u64,
    state: Vec<Command>,
}
impl<'a> Player<'a> {
    pub fn seek(&mut self, step: u64) {
        (self.cursor, self.cursor_step) = (0, 0);
        self.state = idle(self.rec.state.len(), step);
        self.advance(|es| es < step, false);
        self.next_step = step;
    }
    /// Every recorded step has been played. Going on repeats what is held.
    pub fn is_over(&self) -> bool {
        self.next_step >= self.rec.steps
    }
    pub fn current_step(&self) -> u64 {
        self.next_step
    }
    pub fn next_step(&mut self) -> Vec<Command> {
        let step = self.next_step;
        self.state.iter_mut().for_each(|s| {
            s.step = step;
            s.jump = false;
            s.actions.retain(|_, a| !a.is_pulse());
        });
        self.advance(|es| es == step, true);
        self.next_step = step.saturating_add(1);
        self.state.clone()
    }
    fn advance(&mut self, take: impl Fn(u64) -> bool, pulses: bool) {
        while let Some((ds, pl, ops)) = self.rec.deltas.get(self.cursor) {
            let es = self.cursor_step.saturating_add(*ds);
            if !take(es) {
                break;
            }
            self.cursor_step = es;
            apply_ops(&mut self.state[*pl as usize], &self.rec.actions, ops, pulses);
            self.cursor += 1;
        }
    }
}

fn apply_ops(c: &mut Command, actions: &[String], ops: &[Op], pulses: bool) {
    for &op in ops {
        match op {
            Op::W(x, y) => c.walk = [x, y],
            Op::L(yaw, pitch) => c.look = Look { yaw, pitch },
            Op::J if pulses => c.jump = true,
            Op::H(h) => c.height = h,
            Op::C(v) => c.climb = v,
            Op::A(i, v) => _ = c.actions.insert(actions[i as usize].clone(), Action::Hold(v)),
            Op::R(i) => _ = c.actions.remove(&actions[i as usize]),
            Op::P(i, v) if pulses => _ = c.actions.insert(actions[i as usize].clone(), Action::Pulse(v)),
            Op::J | Op::P(_, _) => {}
        }
    }
}
fn ron_s<T: Serialize + ?Sized>(v: &T) -> Result<String, InputError> {
    ron::ser::to_string(v).map_err(|e| InputError::new(e.to_string()))
}
fn idle(n: usize, step: u64) -> Vec<Command> {
    (0..n).map(|i| Command::idle(step, PlayerId(i as u32))).collect()
}
fn intern(actions: &mut Vec<String>, n: &str) -> Result<u32, InputError> {
    if let Some(i) = actions.iter().position(|a| a == n) {
        return Ok(i as u32);
    }
    let i = u32::try_from(actions.len()).map_err(|_| InputError::new("too many actions"))?;
    actions.push(n.to_owned());
    Ok(i)
}
fn validate_header(h: &RecordingHeader, text: Option<&str>) -> Result<(), InputError> {
    let mut s = BTreeSet::new();
    let checks = [
        ("version", h.version == FORMAT_VERSION),
        ("dt", h.dt.is_finite() && h.dt > 0.0),
        ("scenario", !h.scenario.is_empty()),
        ("scenario_hash", !h.scenario_hash.is_empty()),
        ("players", !h.players.is_empty() && h.players.iter().all(|p| !p.is_empty() && s.insert(p.as_str()))),
    ];
    if let Some((f, _)) = checks.into_iter().find(|(_, ok)| !ok) {
        let m = format!("invalid {f}");
        return Err(text.map_or_else(|| InputError::new(&m), |t| InputError::at_line(key_lines(t, f).0, &m)));
    }
    Ok(())
}
fn validate_ops(ops: &[Op], n_act: usize) -> Result<(), &'static str> {
    let (mut f, mut acts) = (0u8, BTreeMap::<u32, u8>::new());
    let set = |slot: &mut u8, ok: bool, b: u8, bad: u8, msg| {
        if !ok || *slot & bad != 0 {
            return Err(msg);
        }
        *slot |= b;
        Ok(())
    };
    let (fm, am) = ("invalid or duplicate op", "invalid or conflicting action op");
    for &op in ops {
        match op {
            Op::W(x, y) => set(&mut f, walk_ok([x, y]), 1, 1, fm)?,
            Op::L(y, p) => set(&mut f, y.is_finite() && p.is_finite(), 2, 2, fm)?,
            Op::J => set(&mut f, true, 4, 4, fm)?,
            Op::H(h) => set(&mut f, h.is_none_or(|v| v.is_finite() && v > 0.0), 8, 8, fm)?,
            Op::C(c) => set(&mut f, c.is_none_or(f64::is_finite), 16, 16, fm)?,
            // Record emits R before A/P; disallow [P, R] as well as duplicate/conflicting pairs.
            Op::A(i, v) => set(acts.entry(i).or_default(), (i as usize) < n_act && v.is_finite(), 1, 7, am)?,
            Op::R(i) => set(acts.entry(i).or_default(), (i as usize) < n_act, 2, 7, am)?,
            Op::P(i, v) => set(acts.entry(i).or_default(), (i as usize) < n_act && v.is_finite(), 4, 5, am)?,
        }
    }
    Ok(())
}
