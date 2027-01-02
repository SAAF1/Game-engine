//! A whole run as text, to go on with later: everything that the scenario and its models don't say. Every field is named in
//! [`Runner::save`], so a new one doesn't compile until somebody has decided whether it is saved, worked out anew, or refused.

use super::breaking::{Lost, Shove};
use super::joints::Kept;
use super::*;
use crate::snapping::Marked;
use eng_physics::Loaded;
use std::borrow::Cow;

/// Raise this whenever the meaning of anything in [`Saved`] changes.
const VERSION: u32 = 2;
/// Also read. It had no joints, and is this version without any.
const BEFORE: u32 = 1;
const NAME: &str = "eng-sim save";
/// Physics writes a text of its own after ours.
const PHYSICS: &str = "\neng-physics save ";

/// What [`Runner::resume`] gives.
pub struct Resumed {
    pub sim: Sim,
    /// It goes on bit for bit like the run that was saved. Otherwise it goes on nearly the same.
    pub exact: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved<'a> {
    scenario_hash: String,
    /// Models that were announced, [`Models::hash`], and the step in which they were.
    models: Vec<(String, String, u64)>,
    tick: u64,
    entries: Cow<'a, Listed<Entry>>,
    next: Sequence,
    born: u64,
    bodies: Cow<'a, Listed<BodyId>>,
    ladders: Cow<'a, Listed<Vec<LadderId>>>,
    /// Those that are there and those that wait.
    #[serde(default)]
    joints: Cow<'a, BTreeMap<Name, Kept>>,
    /// What came off something made of pieces, and what lost some of its hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lost_pieces: Vec<Lost>,
    /// What broke and where it has scars, of everything made of pieces.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    marked: Vec<Marked>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    shoves: Vec<Shove>,
    /// What hasn't fallen apart yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    waiting: Vec<Sequence>,
    characters: Cow<'a, Listed<CharacterId>>,
    inputs: Cow<'a, Listed<CharacterInput>>,
    facings: Cow<'a, Listed<Facing>>,
    players: Cow<'a, [Player]>,
    flights: Cow<'a, Listed<Flight>>,
    /// [`Floating::touched`] of every hull that has one. Without it she goes on as if nothing had touched her in the last step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    touched: Vec<(Sequence, Touched)>,
    lowest: Option<f64>,
    lost: Cow<'a, BTreeSet<Sequence>>,
    meetings: Cow<'a, Listed<Falling>>,
    driven: Cow<'a, Listed<Driven>>,
    turning: Cow<'a, [Turning]>,
    people: u64,
    /// See [`Traffic::between_steps`].
    traffic: (usize, Vec<Sequence>),
    orders: Cow<'a, [Event]>,
    answers: Cow<'a, [Answer]>,
    /// With the news, which know all that no scenario does: what was born, and what got another body.
    frame: Cow<'a, Frame>,
}

fn bad(why: impl std::fmt::Display) -> SimError {
    SimError::Input(format!("can't load this save: {why}"))
}

impl Sim {
    /// Everything about this run as text, for [`Self::resume`]. Orders and commands that were given for the coming step are
    /// in it. What a game's own rules remember isn't: a game keeps that beside it.
    ///
    /// Loose water can't be saved yet, so an error names whatever holds some.
    pub fn save(&self) -> Result<String, SimError> {
        let Self {
            driven,
            orders,
            answers,
            // The scenario is given again, with everything beside it.
            path: _,
            scenario: _,
            sea: _,
            hash: _,
            // Whoever times a run that goes on asks for it again.
            watch: _,
            models,
            ocean: _,
            buoyancy: _,
            physics,
            tick,
            register,
            bodies,
            ladders,
            joints,
            made_of: _, // See `Self::lost_pieces`.
            wholes: _,  // See `Self::marked`.
            wears: _,   // Empty between two steps.
            bent: _,    // Follows from the joints and what swings back.
            shoves,
            waiting,
            floats,
            // These three follow from what each object is, see `Self::know_again`. So does the rest of `floats`.
            about: _,
            holds: _,
            swings: _,
            characters,
            inputs,
            facings,
            players,
            flights,
            lowest,
            lost,
            meetings,
            // These two follow from the sea.
            highest_water: _,
            fastest_water: _,
            loose,
            flying,
            turning,
            people,
            traffic,
            frame,
        } = self;
        let wet = loose.any().map(|object| self.register.at(object).text.clone());
        let spilt = || flying.first().map(|water| self.register.entry(water.from).map_or("", |from| &from.text).into());
        if let Some(name) = wet.or_else(spilt) {
            return Err(SimError::Input(format!("`{name}` has loose water, which can't be saved yet")));
        }
        let hash = |name: &String| models.hash(name).unwrap_or_default();
        let (entries, next, born) = register.parts();
        let saved = Saved {
            scenario_hash: self.scenario_hash(),
            models: models.announced.iter().map(|(name, step)| (name.clone(), hash(name), *step)).collect(),
            tick: *tick,
            entries: Cow::Borrowed(entries),
            next,
            born,
            bodies: Cow::Borrowed(bodies),
            ladders: Cow::Borrowed(ladders),
            joints: Cow::Borrowed(joints.list()),
            lost_pieces: self.lost_pieces(),
            marked: self.marked(),
            shoves: shoves.clone(),
            waiting: waiting.clone(),
            characters: Cow::Borrowed(characters),
            inputs: Cow::Borrowed(inputs),
            facings: Cow::Borrowed(facings),
            players: Cow::Borrowed(players),
            flights: Cow::Borrowed(flights),
            touched: floats.iter().filter_map(|(object, floating)| Some((object, floating.touched?))).collect(),
            lowest: *lowest,
            lost: Cow::Borrowed(lost),
            meetings: Cow::Borrowed(meetings),
            driven: Cow::Borrowed(driven),
            turning: Cow::Borrowed(turning),
            people: *people,
            traffic: traffic.between_steps()?,
            orders: Cow::Borrowed(orders),
            answers: Cow::Borrowed(answers),
            frame: Cow::Borrowed(frame),
        };
        let style = ron::ser::PrettyConfig::new().depth_limit(3).new_line("\n");
        let own = ron::ser::to_string_pretty(&saved, style).map_err(|e| SimError::Input(e.to_string()))?;
        let body = format!("{own}\n{}", physics.save()?);
        Ok(format!("{NAME} {VERSION} {:016x}\n{body}", load::checksum(&body)))
    }

    /// Goes on with a run from [`Self::save`]. The scenario and its models have to be as they were. A reader of
    /// [`Frame::since`] that starts now asks for the full list, as it does with any run.
    pub fn resume(scenario: &Path, save: &str) -> Result<Resumed, SimError> {
        let (head, body) = save.split_once('\n').ok_or_else(|| bad("it isn't a save"))?;
        let words = head.strip_prefix(NAME).ok_or_else(|| bad("it isn't a save"))?;
        let (version, sum) = words.trim().split_once(' ').ok_or_else(|| bad("its first line is damaged"))?;
        if ![VERSION, BEFORE].iter().any(|known| version == known.to_string()) {
            return Err(bad(format!("it has version {version}, and this is version {VERSION}")));
        }
        if sum != format!("{:016x}", load::checksum(body)) {
            return Err(bad("it is damaged or cut off"));
        }
        // No text in ours has a line break of its own.
        let physics = body.find(PHYSICS).ok_or_else(|| bad("it has no physics"))?;
        let saved: Saved = ron::from_str(&body[..physics]).map_err(bad)?;
        let physics = &body[physics + 1..];

        let ocean = |sea| Ok(Box::new(GerstnerOcean::new(sea)?) as Box<dyn WaterSurface>);
        let mut sim = Self::empty(scenario, World::default(), ocean, eng_ocean::buoyancy)?;
        if sim.scenario_hash() != saved.scenario_hash {
            return Err(bad("the scenario has changed since"));
        }
        for (name, hash, step) in saved.models {
            sim.models.announce(scenario, &name)?;
            if sim.models.hash(&name) != Some(hash) {
                return Err(bad(format!("the model `{name}` has changed since")));
            }
            sim.models.announced.insert(name, step);
        }
        let entries = saved.entries.into_owned();
        let known = |sequence: Sequence| entries.get(sequence).is_some();
        let whole = entries.is_whole(|sequence| sequence < saved.next)
            && saved.bodies.is_whole(known)
            && saved.ladders.is_whole(known)
            && saved.characters.is_whole(known)
            && saved.inputs.is_whole(known)
            && saved.facings.is_whole(known)
            && saved.flights.is_whole(known)
            && saved.meetings.is_whole(known)
            && saved.driven.is_whole(known)
            && saved.driven.all(Driven::is_whole)
            && saved.traffic.1.iter().all(|sequence| known(*sequence));
        if !whole {
            return Err(bad("its lists don't fit together"));
        }
        sim.tick = saved.tick;
        sim.register = Register::again(entries, saved.next, saved.born);
        sim.bodies = saved.bodies.into_owned();
        sim.ladders = saved.ladders.into_owned();
        sim.characters = saved.characters.into_owned();
        sim.inputs = saved.inputs.into_owned();
        sim.facings = saved.facings.into_owned();
        sim.players = saved.players.into_owned();
        sim.flights = saved.flights.into_owned();
        sim.lowest = saved.lowest;
        sim.lost = saved.lost.into_owned();
        sim.meetings = saved.meetings.into_owned();
        sim.driven = saved.driven.into_owned();
        sim.turning = saved.turning.into_owned();
        sim.people = saved.people;
        sim.traffic = Traffic::again(saved.traffic);
        sim.orders = saved.orders.into_owned();
        sim.answers = saved.answers.into_owned();
        sim.frame = saved.frame.into_owned();
        sim.know_breaks(&saved.lost_pieces, saved.marked).map_err(bad)?;
        sim.shoves = saved.shoves;
        sim.know_again().map_err(bad)?;
        for (sequence, touched) in saved.touched {
            sim.floats.get_mut(sequence).ok_or_else(|| bad("a hull in it doesn't float"))?.touched = Some(touched);
        }
        sim.know_pieces(saved.lost_pieces, saved.waiting).map_err(bad)?;
        sim.know_joints(saved.joints.into_owned()).map_err(bad)?;
        let ground = |body| sim.shape_of(body);
        let Loaded { world, exact } = World::load(physics, &ground)?;
        sim.physics = world;
        sim.check_joints().map_err(bad)?;
        sim.bend_all()?;
        sim.show_wear();
        Ok(Resumed { sim, exact })
    }
}
