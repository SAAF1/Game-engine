//! Deterministic command inbox: one stated rule each for late, doubled, out-of-order, missing.

use crate::{Command, InputError, PlayerId};
use std::collections::{BTreeMap, BTreeSet};

/// Notice emitted when input deviates from one command per player per step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// Buffers commands and emits one per player per step in `PlayerId` order.
#[derive(Clone, Debug)]
pub struct CommandQueue {
    players: BTreeSet<PlayerId>,
    current_step: u64,
    max_ahead: u64,
    pending: BTreeMap<(u64, PlayerId), Command>,
    last: BTreeMap<PlayerId, Command>,
    anomalies: Vec<Anomaly>,
}

impl CommandQueue {
    pub fn new(players: impl IntoIterator<Item = PlayerId>, start_step: u64, max_ahead: u64) -> Self {
        let players: BTreeSet<PlayerId> = players.into_iter().collect();
        let last = players.iter().map(|&p| (p, Command::idle(start_step, p))).collect();
        Self { players, current_step: start_step, max_ahead, pending: BTreeMap::new(), last, anomalies: vec![] }
    }
    pub fn current_step(&self) -> u64 {
        self.current_step
    }
    pub fn drain_anomalies(&mut self) -> Vec<Anomaly> {
        std::mem::take(&mut self.anomalies)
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
        self.anomalies.push(anomaly);
        Ok(false)
    }
    /// Closes `current_step`, returns commands in `PlayerId` order, and advances one step.
    pub fn take_step(&mut self) -> Vec<Command> {
        let step = self.current_step;
        let out = self
            .players
            .iter()
            .map(|&player| {
                let cmd = self.pending.remove(&(step, player)).unwrap_or_else(|| {
                    self.anomalies.push(Anomaly::Missing { player, step });
                    self.last.get(&player).map_or_else(|| Command::idle(step, player), |p| p.carried_to(step))
                });
                self.last.insert(player, cmd.clone());
                cmd
            })
            .collect();
        self.current_step = step.saturating_add(1);
        out
    }
}
