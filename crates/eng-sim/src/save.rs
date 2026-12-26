//! A whole game state as text, to go on with later or in another process.
//!
//! The first line names the version and a checksum of the rest. After it comes [`Saved`] as RON, then a line
//! [`PHYSICS`], then what [`World::save`] gave. The scenario isn't in the file, only a hash of it.

use crate::sim::{Scene, State};
use crate::*;
use eng_input::{CommandQueue, MapperState};
use std::collections::BTreeSet;

/// Raise this whenever the meaning of anything in [`Saved`] or [`State`] changes.
const VERSION: u32 = 1;
const NAME: &str = "eng-sim save";
/// Names in RON have their line breaks escaped, so this can't come up inside of it.
const PHYSICS: &str = "\n--- physics ---\n";
/// More steps than this are nonsense: 500 years.
const MOST_STEPS: u64 = 1 << 40;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    /// [`Runner::scenario_hash`].
    scenario: String,
    /// See `Runner::water`.
    water: String,
    state: State,
    controls: Controls,
}

/// What lies between a player's hands and [`Runner::command`]. It belongs to the game, but has to be saved as well, or
/// a key that is held down counts as pressed again. Leave out what the game doesn't use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Controls {
    pub keys: Option<MapperState>,
    pub queue: Option<CommandQueue>,
}

/// What [`Runner::resume`] gives.
pub struct Resumed {
    pub sim: Sim,
    pub controls: Controls,
    /// It goes on bit for bit like the one that was saved. Otherwise it goes on nearly the same, see
    /// [`eng_physics::Loaded::exact`].
    pub exact: bool,
}

fn bad(why: impl std::fmt::Display) -> SimError {
    SimError::Save(format!("can't load this save: {why}"))
}

/// FNV-1a. It finds damage, not tampering.
pub(crate) fn checksum(text: &str) -> String {
    let sum = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{sum:016x}")
}

impl Runner<World> {
    /// Everything that the next steps depend on, as text. Call it between two steps.
    ///
    /// Hits and falls of the last step ([`Frame::impacts`], [`Frame::lost`]) aren't in it: whoever saves has seen them.
    pub fn save(&self, controls: &Controls) -> Result<String, SimError> {
        check_queue(controls, self.state.tick).map_err(|why| SimError::Save(format!("can't save this: {why}")))?;
        let saved = Saved {
            scenario: self.scenario_hash(),
            water: self.water(),
            state: self.state.clone(),
            controls: controls.clone(),
        };
        let style = ron::ser::PrettyConfig::new().depth_limit(3).new_line("\n");
        let text = ron::ser::to_string_pretty(&saved, style).map_err(|e| SimError::Save(e.to_string()))?;
        let body = format!("{text}{PHYSICS}{}", self.physics.save()?);
        Ok(format!("{NAME} {VERSION} {}\n{body}", checksum(&body)))
    }

    /// Goes on from a save. `scenario` is the file it was started from, and must still play the same. Refuses a save
    /// that is damaged, cut off, of another version or makes no sense.
    pub fn resume(scenario: &Path, text: &str) -> Result<Resumed, SimError> {
        Self::resume_with(scenario, text, |sea| Ok(Box::new(GerstnerOcean::new(sea)?)), eng_ocean::buoyancy)
    }

    /// For a simulation that was made by [`Runner::with`]: with the same ocean and buoyancy as there. A save knows if
    /// they are others, and is refused then.
    pub fn resume_with(
        scenario: &Path,
        text: &str,
        ocean: impl FnOnce(SeaState) -> Result<Box<dyn WaterSurface>, OceanError>,
        buoyancy: Buoyancy,
    ) -> Result<Resumed, SimError> {
        let (head, body) = text.split_once('\n').ok_or_else(|| bad("it isn't a save"))?;
        let words = head.strip_prefix(NAME).ok_or_else(|| bad("it isn't a save"))?;
        let (version, sum) = words.trim().split_once(' ').ok_or_else(|| bad("its first line is damaged"))?;
        if version != VERSION.to_string() {
            return Err(bad(format!("it has version {version}, and this is version {VERSION}")));
        }
        if sum != checksum(body) {
            return Err(bad("it is damaged or cut off"));
        }
        let (body, physics) = body.split_once(PHYSICS).ok_or_else(|| bad("it has no physics"))?;
        let Saved { scenario: hash, water, state, controls } = ron::from_str(body).map_err(bad)?;
        let scene = Scene::read(scenario, ocean)?;
        if hash != scene.hash {
            return Err(bad("the scenario has changed since"));
        }
        // Big ground isn't in the physics part. It is asked for by the id of its body.
        let ground = |id: BodyId| {
            let object = state.bodies.iter().position(|body| *body == id)?;
            Some(scene.bodies.get(object)?.shape.clone())
        };
        let Loaded { world, exact } = World::load(physics, &ground)?;
        check(&state, &scene, &world).map_err(bad)?;
        check_queue(&controls, state.tick).map_err(bad)?;
        let sim = Self::assemble(scene, buoyancy, world, state)?;
        if water != sim.water() {
            return Err(bad("it was made with another ocean or buoyancy, so load it with `Runner::resume_with`"));
        }
        Ok(Resumed { sim, controls, exact })
    }
}

fn check_queue(controls: &Controls, tick: u64) -> Result<(), String> {
    match &controls.queue {
        Some(queue) if queue.current_step() != tick => {
            Err(format!("the queue waits for step {}, and the simulation for {tick}", queue.current_step()))
        }
        _ => Ok(()),
    }
}

/// Whatever would panic later, or end with an error that doesn't tell where it comes from.
fn check(state: &State, scene: &Scene, world: &World) -> Result<(), String> {
    let State { tick, bodies, characters, inputs, facings, players, flights, lost_objects, lost_people } = state;
    let (objects, people) = (scene.scenario.objects.len(), scene.scenario.characters.len());
    let ensure = |fine: bool, why: &str| if fine { Ok(()) } else { Err(why.to_owned()) };
    ensure(*tick <= MOST_STEPS, "it has too many steps")?;
    let lengths = [characters.len(), inputs.len(), facings.len()];
    ensure(bodies.len() == objects && lengths == [people; 3], "it has other things in it than the scenario")?;
    ensure(lost_objects.iter().all(|i| *i < objects) && lost_people.iter().all(|i| *i < people), "nobody lost that")?;

    let flying = flights.iter().filter_map(|flight| flight.body);
    let all: Vec<_> = bodies.iter().copied().chain(flying).collect();
    ensure(all.iter().all(|id| world.body(*id).is_ok()), "a body is missing")?;
    ensure(all.iter().collect::<BTreeSet<_>>().len() == all.len(), "two things have the same body")?;
    ensure(characters.iter().all(|id| world.character(*id).is_ok()), "a person is missing")?;
    ensure(characters.iter().collect::<BTreeSet<_>>().len() == people, "two people are the same")?;

    ensure(inputs.iter().all(|input| input.walk.is_finite()), "somebody walks nowhere")?;
    let looks = facings.iter().chain(players.iter().map(|player| &player.ahead));
    ensure(looks.into_iter().all(Facing::is_fine), "somebody looks nowhere")?;
    let fine = |flight: &Flight| {
        let hits = flight.expected.iter().chain(&flight.hit);
        flight.tick <= *tick
            && flight.start.is_finite()
            && flight.velocity.is_finite()
            && flight.radius.is_finite()
            && hits.into_iter().all(|hit| hit.local.is_finite())
    };
    ensure(flights.iter().all(fine), "a shot makes no sense")?;
    let taken: BTreeSet<_> = players.iter().map(|player| player.who).collect();
    ensure(taken.len() == players.len() && taken.iter().all(|who| *who < people), "a player has nobody")?;
    for (i, player) in players.iter().enumerate() {
        let command = &player.command;
        command.validate().map_err(|e| e.to_string())?;
        ensure(command.player.0 as usize == i && command.step <= *tick, "a command isn't from here")?;
    }
    Ok(())
}
