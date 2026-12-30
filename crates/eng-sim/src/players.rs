//! The one door for what players want: live, or from a [`Recording`].

use crate::facing::Facing;
use crate::*;
use eng_input::{Command, PlayerId, Recording};

/// A person that a player moves.
pub(crate) struct Player {
    who: Sequence,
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
            let who = self.register.find(name).filter(|who| players.iter().all(|p| p.who != *who));
            let ahead = who.and_then(|who| Some((who, *self.facings.get(who)?)));
            let (who, ahead) =
                ahead.ok_or_else(|| SimError::Input(format!("`{name}` isn't here, or has a player already")))?;
            let person = self.scenario.characters.iter().find(|c| c.name == *name);
            players.push(Player {
                who,
                speed: person.map_or(0.0, |person| person.speed),
                ahead,
                leapt: false,
                command: Command::idle(0, PlayerId(players.len() as u32)),
            });
        }
        self.players = players;
        Ok(())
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

    /// Which way a player looks with a yaw of 0, for their camera.
    pub fn ahead(&self, player: PlayerId) -> Option<DQuat> {
        self.players.get(player.0 as usize).map(|p| p.ahead.rotation())
    }

    /// Changes with anything in the scenario that changes how it plays, but not with cameras or light.
    pub fn scenario_hash(&self) -> String {
        let Scenario { seed, objects, characters, events, .. } = &self.scenario;
        let models = self.models.all(&self.scenario);
        let text = ron::to_string(&(seed, objects, characters, events, &self.sea, models));
        let text = text.expect("a scenario that was read can be written");
        let hash =
            text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        format!("{hash:016x}")
    }

    /// Turns the commands for this step into what people do.
    pub(crate) fn obey(&mut self) -> Result<(), SimError> {
        for player in &mut self.players {
            if player.command.step != self.tick {
                player.command = player.command.carried_to(self.tick);
            }
            let command = &player.command;
            // Whoever isn't there any more does nothing.
            let Some(id) = self.characters.get(player.who).copied() else { continue };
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
            *self.inputs.get_mut(player.who).ok_or(PhysicsError::NotFound)? = input;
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
    for player in players.iter_mut().filter(|p| p.who == who) {
        let last = player.ahead.on().and_then(|id| Some((id, physics.body(id).ok()?.pose.rotation)));
        player.ahead.step(DVec3::ZERO, ground.or(last));
    }
}

/// Plays a recording from the first step to its last and measures it. `sim` must be new. If the recording has a
/// fingerprint, the run must end with the same. Without one this proves nothing, so whoever wants proof has to ask for
/// one first, as `cargo xtask sim --replay` does.
pub fn replay<P: PhysicsApi + Default>(
    sim: &mut Runner<P>,
    recording: &Recording,
) -> Result<(Report, StepTime), SimError> {
    let refuse = |why: &str| Err(SimError::Input(format!("can't replay this recording: {why}")));
    if sim.tick() != 0 {
        return refuse("the simulation has already begun");
    }
    if recording.header().dt.to_bits() != DT.to_bits() {
        return refuse("its steps have another length");
    }
    if !recording.matches_scenario_hash(&sim.scenario_hash()) {
        return refuse("the scenario has changed since");
    }
    if recording.steps() == 0 {
        return refuse("it is empty");
    }
    sim.set_players(&recording.header().players)?;
    let mut player = recording.player(0);
    let (report, time) = metrics::play_steps(sim, recording.steps(), |sim| sim.command(&player.next_step()))?;
    match recording.fingerprint() {
        Some(wanted) if wanted != report.fingerprint => {
            Err(SimError::Input(format!("the replay ended with {}, the recording with {wanted}", report.fingerprint)))
        }
        _ => Ok((report, time)),
    }
}
