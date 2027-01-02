//! The one door for what players want: live, or from a [`Recording`].

use crate::facing::Facing;
use crate::*;
use eng_input::{Command, PlayerId, Recording};
use std::collections::BTreeSet;

/// A person that a player moves.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Player {
    /// `None` if they have nobody. Whoever has gone stays here, and nothing finds them.
    who: Option<Sequence>,
    /// How fast they walk, m/s.
    speed: f64,
    /// Where they look with a yaw of 0: ahead on what they stood on first. It turns along with whatever they stand
    /// on, but stepping from one thing to another doesn't change it, so the view never jumps.
    ahead: Facing,
    /// Leapt off a ladder. They don't take hold again until the climbing key has been up.
    leapt: bool,
    /// The last one. It holds until the next, so that a live run and its recording follow the same rule.
    command: Command,
}

impl<P: PhysicsApi> Runner<P> {
    /// Gives people to players: player 0 moves the first one named, and so on. Only before the first step. From then
    /// on they stand still until told otherwise and don't follow the scenario's events, as everyone else does.
    pub fn set_players(&mut self, names: &[String]) -> Result<(), SimError> {
        if self.tick != 0 {
            return Err(SimError::Input("players have to be named before the first step".into()));
        }
        let mut players: Vec<Player> = Vec::new();
        for name in names {
            let who = self.register.find(name).filter(|who| players.iter().all(|p| p.who != Some(*who)));
            let ahead = who.and_then(|who| Some((who, *self.facings.get(who)?)));
            let (who, ahead) =
                ahead.ok_or_else(|| SimError::Input(format!("`{name}` isn't here, or has a player already")))?;
            let person = self.scenario.characters.iter().find(|c| c.name == *name);
            players.push(Player {
                who: Some(who),
                speed: person.map_or(0.0, |person| person.speed),
                ahead,
                leapt: false,
                command: Command::idle(0, PlayerId(players.len() as u32)),
            });
        }
        self.players = players;
        Ok(())
    }

    /// See [`Event::Play`].
    pub(crate) fn play(&mut self, player: u32, person: Option<&Whom>, changed: &mut BTreeSet<Sequence>) -> Answer {
        let not_now = |why: &str| Answer::NotNow(why.into());
        let number = player as usize;
        if number > self.players.len() {
            return Answer::NotNow(format!("the next new player is number {}", self.players.len()));
        }
        let mut taken = None;
        if let Some(whom) = person {
            let Some(who) = self.register.listed(whom) else { return Answer::Gone };
            let Some(speed) = self.person_of(who).map(|person| person.speed) else {
                return not_now("only a person can be played");
            };
            match self.players.iter().position(|player| player.who == Some(who)) {
                Some(other) if other == number => return Answer::Done,
                Some(_) => return not_now("another player has them"),
                None => {}
            }
            // Whoever was put away in this very step is still in the list.
            let Some(facing) = self.facings.get(who).filter(|_| self.register.is_solid(who)) else {
                return not_now("they are away: bring them back first");
            };
            taken = Some((who, speed, facing.settled()));
        }
        if number == self.players.len() {
            let command = Command::idle(self.tick, PlayerId(player));
            self.players.push(Player { who: None, speed: 0.0, ahead: Facing::new(None), leapt: false, command });
        }
        let player = &mut self.players[number];
        let before = player.who.take();
        if let Some((who, speed, ahead)) = taken {
            (player.who, player.speed, player.ahead, player.leapt) = (Some(who), speed, ahead, false);
        }
        // Whoever they leave would go on with what they were told last, also when they come back from being away.
        if let Some(before) = before
            && let Some(input) = self.inputs.any_mut(before)
        {
            *input = CharacterInput::default();
            changed.insert(before);
        }
        Answer::Done
    }

    /// What players want in the coming step. Someone without a command goes on as before, also
    /// looking the same way on something that turns, but a jump is over.
    pub fn command(&mut self, commands: &[Command]) -> Result<(), SimError> {
        for command in commands {
            command.validate().map_err(|e| SimError::Input(e.to_string()))?;
            if command.step != self.tick || command.player.0 as usize >= self.players.len() {
                let Command { step, player: PlayerId(player), .. } = command;
                let tick = self.tick;
                return Err(SimError::Input(format!("player {player} can't give a command for step {step} in {tick}")));
            }
        }
        for command in commands {
            self.players[command.player.0 as usize].command = command.clone();
        }
        Ok(())
    }

    /// Whom a player moves, also while they are away. `None` if nobody, or no longer.
    pub fn moves(&self, player: PlayerId) -> Option<Name> {
        let who = self.players.get(player.0 as usize)?.who?;
        (!self.register.is_gone(who)).then(|| self.register.at(who).name)
    }

    /// What a player wants in the coming step, as far as it was told. What they hold goes on, and single presses are
    /// over. `None` if there is no such player.
    pub fn wanted(&self, player: PlayerId) -> Option<Command> {
        let command = &self.players.get(player.0 as usize)?.command;
        Some(if command.step == self.tick { command.clone() } else { command.carried_to(self.tick) })
    }

    /// Which way a player looks with a yaw of 0, for their camera.
    pub fn ahead(&self, player: PlayerId) -> Option<DQuat> {
        self.players.get(player.0 as usize).map(|p| p.ahead.rotation())
    }

    /// Changes with anything in the scenario that changes how it plays, but not with cameras or light.
    pub fn scenario_hash(&self) -> String {
        let Scenario { seed, objects, characters, joints, events, .. } = &self.scenario;
        let models = || self.models.all(&self.scenario);
        let hash = || {
            let known = (seed, objects, characters, events, &self.sea, models());
            // Without joints it stays what it was before there were any, for recordings and saves from then.
            let kits: Vec<_> = self.models.kits.iter().map(|(list, kit)| (list, &kit.hash)).collect();
            // Nor without joints that are made of something.
            let materials = self.models.materials_of(&self.scenario);
            if !materials.is_empty() {
                return load::hash(&(known, joints, kits, materials));
            }
            match (joints.is_empty(), kits.is_empty()) {
                (true, true) => load::hash(&known),
                (false, true) => load::hash(&(known, joints)),
                // Nor without pieces.
                (_, false) => load::hash(&(known, joints, kits)),
            }
        };
        self.hash.get_or_init(hash).clone()
    }

    /// Turns the commands for this step into what people do.
    pub(crate) fn obey(&mut self) -> Result<(), SimError> {
        for player in &mut self.players {
            if player.command.step != self.tick {
                player.command = player.command.carried_to(self.tick);
            }
            let command = &player.command;
            // Whoever isn't there any more does nothing.
            let Some((who, id)) = player.who.and_then(|who| Some((who, *self.characters.get(who)?))) else { continue };
            let climbing = self.physics.character(id)?.ladder.is_some();
            // Only here is it known who is on a ladder. Holding still is only for them, and a jump lets go.
            let wanted = command.climb.filter(|speed| climbing || *speed != 0.0);
            player.leapt =
                (player.leapt && command.climb.is_some_and(|speed| speed != 0.0)) || (climbing && command.jump);
            let input = CharacterInput {
                walk: player.ahead.rotation() * DVec3::from(command.walk_world(player.speed)),
                jump: command.jump,
                height: command.height,
                climb: wanted.filter(|_| !player.leapt),
            };
            *self.inputs.get_mut(who).ok_or(PhysicsError::NotFound)? = input;
            self.physics.set_character_input(id, input)?;
        }
        Ok(())
    }
}

/// After a step: `ground` is what each person stands on. In the air they keep turning with what they stood on last,
/// or the view would jump when they come down on it again.
pub(crate) fn turn_along(
    players: &mut [Player],
    physics: &impl PhysicsApi,
    who: Sequence,
    ground: Option<(BodyId, DQuat)>,
) {
    for player in players.iter_mut().filter(|p| p.who == Some(who)) {
        let last = player.ahead.on().and_then(|id| Some((id, physics.body(id).ok()?.pose.rotation)));
        player.ahead.step(DVec3::ZERO, ground.or(last));
    }
}

/// Besides commands, all that a recording holds of a run: what was asked of it, one text for each.
#[derive(Serialize, Deserialize)]
enum Asked {
    /// A model that the scenario doesn't use, and [`Models::hash`].
    Model {
        name: String,
        hash: String,
    },
    Order(Box<Event>),
}

fn input(error: impl std::fmt::Display) -> SimError {
    SimError::Input(error.to_string())
}

impl<P: PhysicsApi> Runner<P> {
    /// Adds the coming step to a recording: every command, order and model that this was given for it. Call it just before
    /// each [`SimApi::step`], from the first one on. That also works after [`Runner::resume`], with a recording that ends
    /// where the save was made. A new one can begin there too, after [`Recording::end`] with the steps taken so far.
    /// It then only fits that save.
    pub fn record(&self, recording: &mut Recording) -> Result<(), SimError> {
        let tick = self.tick;
        if recording.steps() != tick {
            let steps = recording.steps();
            return Err(SimError::Input(format!("a recording of {steps} steps can't go on with step {tick}")));
        }
        let refuse = |why: &str| Err(SimError::Input(format!("this recording belongs to another run: {why}")));
        if !recording.matches_scenario_hash(&self.scenario_hash()) {
            return refuse("its scenario isn't this one");
        }
        // Later on, whom each one moves has changed or is in the save.
        let names = self.players.iter().map(|player| player.who.map(|who| &self.register.at(who).text));
        if tick == 0 && !names.eq(recording.header().players.iter().map(Some)) {
            return refuse("it has other players");
        }
        if recording.seats() > self.players.len() {
            return refuse("it has more players");
        }
        recording.seat(self.players.len() as u32);
        let mut keep = |asked: &Asked| recording.order(tick, ron::to_string(asked).map_err(input)?).map_err(input);
        for (name, _) in self.models.announced.iter().filter(|(_, step)| **step == tick) {
            let hash = self.models.hash(name).unwrap_or_default();
            keep(&Asked::Model { name: name.clone(), hash })?;
        }
        self.orders.iter().try_for_each(|order| keep(&Asked::Order(Box::new(order.clone()))))?;
        // Also what they still hold, for a recording that begins in the middle knows nothing of it. Only changes are kept.
        for Player { command, .. } in &self.players {
            let held = (command.step != tick).then(|| command.carried_to(tick));
            recording.record(held.as_ref().unwrap_or(command)).map_err(input)?;
        }
        recording.end(tick + 1).map_err(input)
    }
}

/// Gives a run again what a recording holds, step by step. A game's own rules have to keep out of it: what they ordered
/// is in the recording.
pub struct Replay<'a> {
    recording: &'a Recording,
    commands: eng_input::Player<'a>,
}

impl<'a> Replay<'a> {
    /// `sim` is new, or resumed from a save of the recorded run.
    pub fn new<P: PhysicsApi>(sim: &mut Runner<P>, recording: &'a Recording) -> Result<Self, SimError> {
        let refuse = |why: &str| Err(SimError::Input(format!("can't replay this recording: {why}")));
        if recording.header().dt.to_bits() != DT.to_bits() {
            return refuse("its steps have another length");
        }
        if !recording.matches_scenario_hash(&sim.scenario_hash()) {
            return refuse("the scenario has changed since");
        }
        if recording.steps() == 0 {
            return refuse("it is empty");
        }
        if sim.tick > recording.steps() {
            return refuse("it ends before this step");
        }
        if sim.tick == 0 {
            // It may have come later in the recorded run, and whatever needed it before then was turned away.
            if let Some(name) = sim.models.announced.keys().next() {
                return refuse(&format!("the model `{name}` is announced already, which the recording does itself"));
            }
            sim.set_players(&recording.header().players)?;
        }
        Ok(Self { recording, commands: recording.player(sim.tick) })
    }

    /// Whether every recorded step has been played.
    pub fn is_over(&self) -> bool {
        self.commands.is_over()
    }

    /// Call it before each step. Whatever else was ordered for that step is dropped.
    pub fn give<P: PhysicsApi>(&mut self, sim: &mut Runner<P>) -> Result<(), SimError> {
        sim.orders.clear();
        for asked in self.recording.orders(sim.tick) {
            match ron::from_str(asked).map_err(|e| SimError::Input(format!("can't read an order: {e}")))? {
                Asked::Model { name, hash } => {
                    sim.announce(&name)?;
                    if sim.models.hash(&name).as_ref() != Some(&hash) {
                        return Err(SimError::Input(format!("the model `{name}` has changed since")));
                    }
                }
                Asked::Order(event) => sim.order(*event)?,
            }
        }
        // Whoever comes later has been still until then.
        let mut commands = self.commands.next_step();
        commands.truncate(sim.players.len());
        sim.command(&commands)
    }
}

/// Plays a recording from the first step to its last and measures it. `sim` must be new. If the recording has a
/// fingerprint, the run must end with the same. Without one this proves nothing, so whoever wants proof has to ask for
/// one first, as `cargo xtask sim --replay` does.
pub fn replay<P: PhysicsApi + Default>(
    sim: &mut Runner<P>,
    recording: &Recording,
) -> Result<(Report, StepTime), SimError> {
    // A fingerprint is that of a whole run.
    if sim.tick() != 0 {
        return Err(SimError::Input("can't replay this recording: the simulation has already begun".into()));
    }
    let mut replay = Replay::new(sim, recording)?;
    let (report, time) = metrics::play_steps(sim, recording.steps(), |sim| replay.give(sim))?;
    match recording.fingerprint() {
        Some(wanted) if wanted != report.fingerprint => {
            Err(SimError::Input(format!("the replay ended with {}, the recording with {wanted}", report.fingerprint)))
        }
        _ => Ok((report, time)),
    }
}
