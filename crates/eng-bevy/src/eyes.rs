//! Through a player's eyes. Kept for each fixed step and blended like the frames, so that the view goes exactly with the
//! people and floors that are drawn.

use crate::{controls::Controls, scene::Eye};
use bevy::prelude::{EulerRot, Resource};
use eng_audio::EARS;
use eng_core::{DQuat, DVec3};
use eng_input::{Look, Mapper, PlayerId};
use eng_physics::{CharacterId, PhysicsApi};
use eng_sim::{Frame, Name, Sim, SimApi, SimError};
use std::{
    collections::VecDeque,
    f64::consts::{PI, TAU},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// Films go back 32 steps, and a moment lies between two.
const STEPS: usize = 34;

/// Where one player's eyes are. Cloning it gives another handle on the same eyes. While it is a resource, the camera is
/// at them.
#[derive(Clone, Resource)]
pub struct Eyes {
    player: PlayerId,
    past: Past,
}

/// What [`Eyes`] need of the last steps, for every player.
#[derive(Clone, Default)]
pub(crate) struct Past(Arc<Mutex<Steps>>);

#[derive(Default)]
struct Steps {
    /// Oldest first.
    steps: VecDeque<Step>,
    /// What turns the view between two steps, if somebody plays.
    live: Option<(Mapper, Controls)>,
}

struct Step {
    time: f64,
    players: Vec<Option<Seer>>,
}

/// Somebody with a player.
struct Seer {
    who: Name,
    name: String,
    /// How tall they are now, metres.
    height: f64,
    /// See [`eng_sim::Runner::ahead`].
    ahead: DQuat,
    look: Look,
}

/// Somebody who is there.
fn character(sim: &Sim, who: Name) -> Option<CharacterId> {
    let name = sim.frame().text(who)?;
    let place = sim.frame().characters.iter().position(|person| person.name == name)?;
    sim.characters().get(place).copied()
}

impl Seer {
    fn of(sim: &Sim, player: PlayerId) -> Option<Self> {
        let who = sim.moves(player)?;
        let name = sim.frame().text(who)?;
        let height = sim.physics().character(character(sim, who)?).ok()?.height;
        Some(Self { who, name: name.into(), height, ahead: sim.ahead(player)?, look: sim.wanted(player)?.look })
    }
}

impl Past {
    fn steps(&self) -> MutexGuard<'_, Steps> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Call it at the start and after every step.
    pub fn keep(&self, sim: &Sim, live: Option<(Mapper, Controls)>) {
        let players = (0..).map(PlayerId).take_while(|player| sim.wanted(*player).is_some());
        let step = Step { time: sim.frame().time, players: players.map(|player| Seer::of(sim, player)).collect() };
        let mut all = self.steps();
        all.live = live;
        all.steps.push_back(step);
        if all.steps.len() > STEPS {
            all.steps.pop_front();
        }
    }

    pub fn eyes(&self, sim: &Sim, player: PlayerId) -> Result<Eyes, SimError> {
        match sim.wanted(player) {
            Some(_) => Ok(Eyes { player, past: self.clone() }),
            None => Err(SimError::Input(format!("there is no player {}", player.0))),
        }
    }
}

/// Where a player looks right now: as in the last step, and then whatever the mouse has moved since.
pub(crate) fn look_now(mapper: &Mapper, controls: &Controls, player: PlayerId) -> Option<Look> {
    // Asked as if it were a step, so that the picture can't turn another way than the step will.
    let commands = mapper.clone().sample(0, &controls.moved());
    commands.into_iter().find(|command| command.player == player).map(|command| command.look)
}

impl Eyes {
    /// Whom the player moves, if that one is there.
    pub(crate) fn whose(&self, sim: &Sim) -> Option<CharacterId> {
        character(sim, sim.moves(self.player)?)
    }

    /// For the picture that draws `frame`, which may be blended between two steps and up to 32 of them old. `None` while
    /// the player has nobody who is there.
    pub fn at(&self, frame: &Frame) -> Option<Eye> {
        const ROUNDING: f64 = 1e-6;
        let Steps { steps, live } = &*self.past.steps();
        let seer = |step: usize| steps.get(step)?.players.get(self.player.0 as usize)?.as_ref();
        let after = steps.iter().position(|step| step.time >= frame.time - ROUNDING).unwrap_or(steps.len() - 1);
        let b = seer(after)?;
        let before = after.checked_sub(1).filter(|before| seer(*before).is_some_and(|a| a.who == b.who));
        let (a, part) = before.map_or((b, 1.0), |before| {
            let (from, to) = (steps[before].time, steps[after].time);
            (seer(before).unwrap_or(b), ((frame.time - from) / (to - from)).clamp(0.0, 1.0))
        });
        // Taken from the picture, so nothing can be between the two.
        let feet = frame.characters.iter().find(|person| person.name == b.name)?.value.position;
        let now = live.as_ref().and_then(|(mapper, controls)| look_now(mapper, controls, self.player));
        let Look { yaw, pitch } = now.unwrap_or_else(|| blend(a.look, b.look, part));
        Some(Eye {
            position: feet + DVec3::Y * EARS * (a.height + (b.height - a.height) * part),
            rotation: a.ahead.slerp(b.ahead, part) * DQuat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0),
            ..Eye::default()
        })
    }
}

/// The shorter way round.
fn blend(a: Look, b: Look, part: f64) -> Look {
    let turn = (b.yaw - a.yaw + PI).rem_euclid(TAU) - PI;
    Look { yaw: a.yaw + turn * part, pitch: a.pitch + (b.pitch - a.pitch) * part }
}
