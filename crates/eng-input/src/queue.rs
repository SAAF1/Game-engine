//! Deterministic command inbox: one stated rule each for late, doubled, out-of-order, missing.

use crate::{Command, InputError, PlayerId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// More notices than this are only counted, so that nobody can fill the memory with bad commands.
pub const MAX_NOTICES: usize = 1024;

/// Notice emitted when input deviates from one command per player per step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anomaly {
    /// `step < current_step`: dropped.
    Late { player: PlayerId, step: u64, current_step: u64 },
    /// Second command for `(step, player)`: first kept, duplicate dropped.
    Duplicate { player: PlayerId, step: u64 },
    /// Beyond `current_step + max_ahead`: dropped to bound memory.
    TooFarAhead { player: PlayerId, step: u64, current_step: u64 },
    /// Absent when closing `step`: held state kept, pulses cleared.
    Missing { player: PlayerId, step: u64 },
}

/// Buffers commands and emits one per player per step in `PlayerId` order. Can be stored in a saved game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Raw")]
pub struct CommandQueue {
    players: BTreeSet<PlayerId>,
    current_step: u64,
    max_ahead: u64,
    pending: BTreeMap<(u64, PlayerId), Command>,
    last: BTreeMap<PlayerId, Command>,
    anomalies: Vec<Anomaly>,
    unkept: u64,
}

/// A [`CommandQueue`] from a file, not checked yet.
#[derive(Deserialize)]
struct Raw {
    players: BTreeSet<PlayerId>,
    current_step: u64,
    max_ahead: u64,
    pending: BTreeMap<(u64, PlayerId), Command>,
    last: BTreeMap<PlayerId, Command>,
    anomalies: Vec<Anomaly>,
    unkept: u64,
}
impl TryFrom<Raw> for CommandQueue {
    type Error = InputError;
    fn try_from(r: Raw) -> Result<Self, InputError> {
        let Raw { players, current_step, max_ahead, pending, last, anomalies, unkept } = r;
        for (p, c) in pending
            .iter()
            .map(|((s, p), c)| (p, (c, c.step == *s && *s >= current_step)))
            .chain(last.iter().map(|(p, c)| (p, (c, true))))
        {
            c.0.validate()?;
            if !c.1 || c.0.player != *p || !players.contains(p) || c.0.step.saturating_sub(current_step) > max_ahead {
                return Err(InputError::new("a command out of place"));
            }
        }
        Ok(Self { players, current_step, max_ahead, pending, last, anomalies, unkept })
    }
}

impl CommandQueue {
    pub fn new(players: impl IntoIterator<Item = PlayerId>, start_step: u64, max_ahead: u64) -> Self {
        let players: BTreeSet<PlayerId> = players.into_iter().collect();
        let last = players.iter().map(|&p| (p, Command::idle(start_step, p))).collect();
        Self {
            players,
            current_step: start_step,
            max_ahead,
            pending: BTreeMap::new(),
            last,
            anomalies: vec![],
            unkept: 0,
        }
    }
    pub fn current_step(&self) -> u64 {
        self.current_step
    }
    /// Notices since the last [`Self::drain_anomalies`] that were one too many to keep.
    pub fn unkept(&self) -> u64 {
        self.unkept
    }
    pub fn drain_anomalies(&mut self) -> Vec<Anomaly> {
        self.unkept = 0;
        std::mem::take(&mut self.anomalies)
    }
    fn note(&mut self, anomaly: Anomaly) {
        if self.anomalies.len() < MAX_NOTICES { self.anomalies.push(anomaly) } else { self.unkept += 1 }
    }
    /// Validates and submits `cmd`; returns `true` if queued for its step.
    pub fn push(&mut self, cmd: Command) -> Result<bool, InputError> {
        if !self.players.contains(&cmd.player) {
            return Err(InputError::new(format!("unknown player {}", cmd.player.0)));
        }
        cmd.validate()?;
        let (player, step, current_step) = (cmd.player, cmd.step, self.current_step);
        let anomaly = if step < current_step {
            Anomaly::Late { player, step, current_step }
        } else if step.saturating_sub(current_step) > self.max_ahead {
            Anomaly::TooFarAhead { player, step, current_step }
        } else if let std::collections::btree_map::Entry::Vacant(e) = self.pending.entry((step, player)) {
            e.insert(cmd);
            return Ok(true);
        } else {
            Anomaly::Duplicate { player, step }
        };
        self.note(anomaly);
        Ok(false)
    }
    /// Closes `current_step`, returns commands in `PlayerId` order, and advances one step.
    pub fn take_step(&mut self) -> Vec<Command> {
        let step = self.current_step;
        let mut out = Vec::with_capacity(self.players.len());
        for player in self.players.clone() {
            let cmd = self.pending.remove(&(step, player)).unwrap_or_else(|| {
                self.note(Anomaly::Missing { player, step });
                self.last.get(&player).map_or_else(|| Command::idle(step, player), |p| p.carried_to(step))
            });
            self.last.insert(player, cmd.clone());
            out.push(cmd);
        }
        self.current_step = step.saturating_add(1);
        out
    }
}
