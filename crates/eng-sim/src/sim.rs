mod breaking;
mod coming;
mod joints;
mod save;

use crate::facing::Facing;
use crate::flying;
use crate::loose::Holder;
use crate::metrics::outline;
use crate::parts::{Asked, Sum, Watch};
use crate::players::{self, Player};
use crate::register::{close_up, open_up};
use crate::snapping::Whole;
use crate::splash::Meeting;
use crate::*;
use breaking::{MadeOf, Shove};
use coming::{Traffic, refusal, seen_from};
use joints::Joints;
pub use save::Resumed;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// The signature of [`eng_ocean::buoyancy`], so that tests can use a simpler one.
pub type Buoyancy = fn(&dyn WaterSurface, &HullFloat, f64, &Pose, DVec3, &Motion, f64, &mut Vec<ForceAt>);

/// Ocean and physics running a scenario together.
pub type Sim = Runner<World>;

/// The world ends this far below calm water and below the lowest thing that can't move.
const DEPTH: f64 = 50.0;
/// Without either of those. Something has to end a fall.
const NO_GROUND: f64 = -1000.0;

/// kg/m³, at sea level and 15 degrees.
const AIR_DENSITY: f64 = 1.225;
/// People who stand on something look for water once in this many steps: every quarter of a second.
const STANDING: u64 = 15;
/// Those who rest look half as often: they have stood there for a while.
const RESTING: u64 = 30;
/// A hull with fewer columns is done before a new thread has started.
const WORTH_A_THREAD: usize = 100;

/// [`Sim`] on any physics engine.
pub struct Runner<P> {
    /// Of everything with a [`Push`].
    driven: Listed<Driven>,
    /// What was ordered for the coming step.
    pub(crate) orders: Vec<Event>,
    /// See [`Self::answers`].
    answers: Vec<Answer>,
    path: PathBuf,
    pub(crate) scenario: Scenario,
    pub(crate) sea: Option<SeaState>,
    pub(crate) models: Models,
    ocean: Option<Box<dyn WaterSurface>>,
    buoyancy: Buoyancy,
    pub(crate) physics: P,
    /// Steps taken. Events are compared with this, never with the time, which is rounded.
    pub(crate) tick: u64,
    pub(crate) register: Register,
    /// Of every object. One of the scenario's keeps its row when it has gone or is away, as it does in [`Frame::objects`].
    bodies: Listed<BodyId>,
    /// Of every object that has any, in the order of [`Object::ladders`].
    ladders: Listed<Vec<LadderId>>,
    /// What was born, except balls, and what got another body. Of all others the scenario knows it.
    about: BTreeMap<Sequence, Arc<Born>>,
    joints: Joints,
    /// Of everything made of pieces.
    made_of: BTreeMap<Sequence, MadeOf>,
    /// What those were made from, by the thing that they were made in.
    wholes: BTreeMap<Name, Whole>,
    /// Things whose pieces got marks, broke or went elsewhere in this step. See [`Self::show_wear`].
    wears: BTreeSet<Name>,
    /// Pieces that something bends, or that swing back. Only how they are drawn hangs on it.
    bent: BTreeSet<PieceName>,
    /// What blows gave to pieces that wait for a body of their own.
    shoves: Vec<Shove>,
    /// See [`Self::waiting`].
    waiting: Vec<Sequence>,
    /// Of everything that floats.
    floats: Listed<Floating>,
    /// Of every person, like the next two. All three have the same places.
    pub(crate) characters: Listed<CharacterId>,
    pub(crate) inputs: Listed<CharacterInput>,
    pub(crate) facings: Listed<Facing>,
    /// By player number.
    pub(crate) players: Vec<Player>,
    /// Every ball that is there, and those that sank in the last step.
    flights: Listed<Flight>,
    /// Calm water, or the lowest point of all that couldn't move so far. See [`Self::bottom`].
    lowest: Option<f64>,
    /// Objects and people that already have.
    lost: BTreeSet<Sequence>,
    /// Of every object and person that can fall into water.
    meetings: Listed<Falling>,
    /// No wave is higher.
    highest_water: f64,
    fastest_water: f64,
    /// Of every object with an interior mask.
    holds: Listed<Hold>,
    /// The loose water of every object that has any.
    loose: Listed<Holder>,
    /// What left them.
    flying: Vec<Flying>,
    /// Everything kinematic, for only that can swing.
    swings: Listed<()>,
    /// What swings now.
    turning: Vec<Turning>,
    /// How many people there have ever been. They take turns by it.
    people: u64,
    traffic: Traffic,
    frame: Frame,
    /// Worked out once, as neither the scenario nor its models ever change. See [`Self::scenario_hash`].
    pub(crate) hash: OnceLock<String>,
    /// See [`Self::time_parts`].
    watch: Option<Watch>,
}

/// What became of an order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Answer {
    Done,
    /// It is there now, or on its way if it was launched, and this is its name.
    Added(Name),
    /// The same for something that came with joints, whose names follow in their order.
    Joined(Name, Vec<Name>),
    /// It has its new body, and these are the names of its pieces, in their order.
    Changed(Vec<Name>),
    /// What the blow did, and how the striker goes on, as seen from what it struck.
    Struck(blows::Outcome),
    /// Something is in the way, physics has no room for more, or too much came and went in this step. It may be asked again.
    Full,
    /// This model wasn't announced, see [`Runner::announce`].
    NotReady(String),
    /// What it was about isn't there, no longer, or has no body because it is away.
    Gone,
    /// It can't be done as things are, and why: the name is taken, it isn't away, and the like.
    NotNow(String),
    /// It can't be done at any time, and why. In a scenario, this is a fault.
    Refused(String),
}

/// One object in an [`Event::Turn`].
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Turning {
    object: Sequence,
    /// Where it stood when that began.
    start: Pose,
    about: DVec3,
    axis: DVec3,
    angle: f64,
    /// Steps.
    from: u64,
    takes: u64,
}

impl Turning {
    fn pose(&self, tick: u64) -> Pose {
        let done = ((tick - self.from) as f64 / self.takes as f64).min(1.0);
        let turn = DQuat::from_axis_angle(self.axis, self.angle * done * done * (3.0 - 2.0 * done));
        let position = self.about + turn * (self.start.position - self.about);
        Pose { position, rotation: (turn * self.start.rotation).normalize() }
    }

    /// Why physics wouldn't take the thing all the way, if so. `center` is its centre of mass at the start.
    fn too_much(&self, center: DVec3) -> Option<String> {
        let share = 1.0 / self.takes as f64;
        // In the fastest step, halfway. Of a huge angle only rounding would be left, which is a leap too.
        let spin = self.angle.abs() * (share * (1.5 - 0.5 * share * share) + 8.0 * f64::EPSILON) / DT;
        let from_line = (center - self.about).reject_from_normalized(self.axis).length();
        let farthest = self.about.length() + (self.start.position - self.about).length();
        // A little less than the limits, for rounding.
        let most = |limit: f64| limit * 0.999;
        if spin <= most(TOP_SPIN) && spin * from_line <= most(TOP_SPEED) && farthest <= most(FARTHEST) {
            return None;
        }
        Some(format!(
            "it would swing at {spin:.3e} radians and {:.3e} m a second, up to {farthest:.3e} m from the middle of the \
             world, and physics takes {TOP_SPIN:.1}, {TOP_SPEED} and {FARTHEST:e}",
            spin * from_line
        ))
    }
}

/// Why physics wouldn't take this push, if so: it alone would bring the thing to the highest speed there is in one step.
fn too_hard(push: &Push, share: f64, state: &BodyState, inverse_inertia: DMat3) -> Option<String> {
    let helm = push.helm.as_ref().map(|helm| (helm.most, helm.at));
    let (mut force, mut torque) = (0.0, 0.0);
    for (most, at) in std::iter::once((push.force.length(), push.at)).chain(helm) {
        force += most * share.abs();
        torque += most * share.abs() * (state.pose.point_to_world(at) - state.center_of_mass).length();
    }
    let easiest =
        inverse_inertia.x_axis.length().max(inverse_inertia.y_axis.length()).max(inverse_inertia.z_axis.length());
    let speed = state.mass.map_or(0.0, |mass| force / mass * DT);
    let fine = force <= 1e30 && speed <= TOP_SPEED && torque * easiest * DT <= TOP_SPIN;
    (!fine).then(|| format!("a push of {force:.3e} N is more than physics takes for this thing"))
}

/// Something that can fall into water.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Falling {
    meeting: Meeting,
    /// How many people come before this one, for people take turns. `None` for objects.
    person: Option<u64>,
    /// It was added during play and hasn't been looked at yet. What comes in the water doesn't fall into it.
    new: bool,
}

/// Where the sea isn't, below the waterline of a ship.
struct Hold {
    mask: MaskMesh,
    /// The box around it.
    low: Vec3,
    high: Vec3,
}

impl Hold {
    /// `None` if it is empty.
    fn new(mask: &MaskMesh) -> Option<Self> {
        let corner = |pick: fn(Vec3, Vec3) -> Vec3| mask.vertices.iter().copied().reduce(pick);
        Some(Self { low: corner(Vec3::min)?, high: corner(Vec3::max)?, mask: mask.clone() })
    }
}

/// How an object is pushed, and how far it has got.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Driven {
    /// The scenario's, with the course that it was given last.
    push: Push,
    /// The point that is next.
    next: usize,
    share: f64,
}

impl Driven {
    /// Whether its next point is on its course.
    fn is_whole(&self) -> bool {
        self.push.helm.as_ref().is_none_or(|helm| self.next < helm.course.len())
    }
}

struct Floating {
    float: HullFloat,
    mass: f64,
    /// What the sea does to it.
    forces: Vec<ForceAt>,
    /// What else pushes it in this step, except gravity and what it touches.
    pushes: Vec<ForceAt>,
}

/// One shot, from the start to its first hit.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flight {
    /// The number of its name, as in [`Projectile::id`].
    pub id: u64,
    /// The step it was launched in.
    pub tick: u64,
    source: Sequence,
    pub from: String,
    pub start: DVec3,
    /// World space, including the source's.
    pub velocity: DVec3,
    /// Where a path under gravity alone first meets something that isn't the source or another ball.
    pub expected: Option<Target>,
    /// What the ball itself hit first.
    pub hit: Option<Target>,
    radius: f64,
    /// `None` once it has gone.
    body: Option<BodyId>,
    meeting: Meeting,
}

impl Flight {
    /// The ball has fallen out of the world, or was taken away.
    pub fn has_gone(&self) -> bool {
        self.body.is_none()
    }
}

/// A place on an object. `local` is in the object's own space, so it can be compared while the object moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub object: String,
    pub local: DVec3,
}

impl<P: PhysicsApi> Runner<P> {
    /// Loads a scenario on the given physics, ocean and buoyancy.
    ///
    /// `buoyancy` needs a sea. In a scenario without one, `float` in the scenario is an error and float data in a
    /// model is ignored.
    pub fn with(
        path: &Path,
        physics: P,
        ocean: impl FnOnce(SeaState) -> Result<Box<dyn WaterSurface>, OceanError>,
        buoyancy: Buoyancy,
    ) -> Result<Self, SimError> {
        let mut runner = Self::empty(path, physics, ocean, buoyancy)?;
        runner.begin()?;
        runner.begin_joints()?;
        runner.update_frame()?;
        runner.strain()?;
        // What lies in the water from the start doesn't fall into it.
        runner.find_splashes()?;
        runner.frame.splashes.clear();
        Ok(runner)
    }

    /// Everything is read, and nothing is there.
    fn empty(
        path: &Path,
        physics: P,
        ocean: impl FnOnce(SeaState) -> Result<Box<dyn WaterSurface>, OceanError>,
        buoyancy: Buoyancy,
    ) -> Result<Self, SimError> {
        let mut scenario = Scenario::load(path)?;
        let (sea, ocean) = match &scenario.sea {
            Some(file) => {
                let file = Scenario::beside(path, file);
                let sea: SeaState = read_ron(&file)?;
                let ocean = ocean(sea.clone());
                (Some(sea), Some(ocean.map_err(|e| SimError::Scenario { path: file, message: e.to_string() })?))
            }
            None => (None, None),
        };
        let models = Models::load(path, &scenario)?;
        models.fit_all(path, &mut scenario)?;
        let highest_water = sea.as_ref().map_or(0.0, splash::highest);
        let fastest_water = sea.as_ref().map_or(0.0, splash::fastest);
        Ok(Self {
            driven: Listed::default(),
            orders: Vec::new(),
            answers: Vec::new(),
            path: path.to_owned(),
            lowest: sea.as_ref().map(|_| 0.0),
            scenario,
            sea,
            models,
            ocean,
            buoyancy,
            physics,
            tick: 0,
            register: Register::default(),
            bodies: Listed::default(),
            ladders: Listed::default(),
            about: BTreeMap::new(),
            joints: Joints::default(),
            made_of: BTreeMap::new(),
            wholes: BTreeMap::new(),
            wears: BTreeSet::new(),
            bent: BTreeSet::new(),
            shoves: Vec::new(),
            waiting: Vec::new(),
            floats: Listed::default(),
            characters: Listed::default(),
            inputs: Listed::default(),
            facings: Listed::default(),
            players: Vec::new(),
            flights: Listed::default(),
            lost: BTreeSet::new(),
            meetings: Listed::default(),
            highest_water,
            fastest_water,
            holds: Listed::default(),
            loose: Listed::default(),
            flying: Vec::new(),
            swings: Listed::default(),
            turning: Vec::new(),
            people: 0,
            traffic: Traffic::default(),
            frame: Frame::default(),
            hash: OnceLock::new(),
            watch: None,
        })
    }

    pub fn physics(&self) -> &P {
        &self.physics
    }

    /// Steps taken so far.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Every shot whose ball is still there or went in the last step, in the order in which they were launched.
    pub fn flights(&self) -> &[Flight] {
        self.flights.values()
    }

    /// What exists, and what has gone.
    pub fn register(&self) -> &Register {
        &self.register
    }

    /// Whether the scenario's object with this number is there. If it has gone or is away, physics knows nothing of it. They
    /// come first in [`Self::bodies`] and keep their places for good, while those of what was added change.
    pub fn is_there(&self, object: usize) -> bool {
        self.bodies.nth(object).is_some_and(|object| self.register.is_solid(object))
    }

    /// Physics ids, in the order of [`Frame::objects`].
    pub fn bodies(&self) -> &[BodyId] {
        self.bodies.values()
    }

    /// What the thing with this body is called for good. People have no bodies.
    pub fn name_of(&self, body: BodyId) -> Option<Name> {
        self.register.whose(body).map(|thing| self.register.at(thing).name)
    }

    /// The body of an object or a ball. `None` for anything else, and while it is away.
    pub fn body_named(&self, name: Name) -> Option<BodyId> {
        let thing = self.register.listed(&Whom::Named(name)).filter(|thing| self.register.is_solid(*thing))?;
        self.bodies.get(thing).copied().or_else(|| self.flights.get(thing)?.body)
    }

    /// Physics ids, in the order of [`Frame::characters`].
    pub fn characters(&self) -> &[CharacterId] {
        self.characters.values()
    }

    /// Which place in [`Self::characters`] the scenario's person with this number has. `None` once they have gone.
    pub(crate) fn person(&self, number: usize) -> Option<usize> {
        self.characters.find((self.scenario.objects.len() + number) as Sequence)
    }

    /// Times the parts of every step from now on, for [`Self::parts`], and counts what the sea is asked. It changes nothing
    /// about the run, and costs nothing until it is called.
    pub fn time_parts(&mut self) {
        if self.watch.is_none() {
            let count = Arc::default();
            let counted = |sea| Box::new(Asked { sea, count: Arc::clone(&count) }) as Box<dyn WaterSurface>;
            self.ocean = self.ocean.take().map(counted);
            self.watch = Some(Watch::new(count));
        }
    }

    /// How long each part of the last step took. `None` before the first one after [`Self::time_parts`].
    pub fn parts(&self) -> Option<&PartTimes> {
        self.watch.as_ref()?.last()
    }

    fn done(&mut self, part: Part) {
        if let Some(watch) = &mut self.watch {
            watch.done(part);
        }
    }

    /// A number for how everything is now: every place, turn and speed, and every piece of water. Runs that went the same
    /// have the same one. [`Report::fingerprint`] is about all frames of a run, but leaves speeds and water out.
    pub fn fingerprint(&self) -> Result<u64, SimError> {
        let mut sum = Sum::default();
        sum.whole(self.tick);
        for (object, id) in self.bodies.iter().filter(|(object, _)| self.register.is_solid(*object)) {
            sum.whole(object);
            sum.body(&self.physics.body(*id)?);
        }
        let people = self.characters.iter().zip(self.facings.values());
        for ((who, id), facing) in people.filter(|((who, _), _)| self.register.is_solid(*who)) {
            let person = self.physics.character(*id)?;
            sum.whole(who);
            sum.numbers(&person.position.to_array());
            sum.numbers(&person.velocity.to_array());
            sum.numbers(&facing.rotation().to_array());
        }
        for (ball, flight) in self.flights.iter() {
            if let Some(body) = flight.body {
                sum.whole(ball);
                sum.body(&self.physics.body(body)?);
            }
        }
        for (object, holder) in self.loose.iter() {
            sum.whole(object);
            sum.whole(holder.tank.check());
        }
        for water in &self.flying {
            sum.whole(water.amount.into());
            sum.numbers(&water.place.to_array());
            sum.numbers(&water.speed.to_array());
        }
        Ok(sum.0)
    }

    /// What each character is doing, in the same order.
    pub fn inputs(&self) -> &[CharacterInput] {
        self.inputs.values()
    }

    /// The float data an object uses, from the scenario or the model.
    pub fn float(&self, object: &str) -> Option<&HullFloat> {
        self.floats.get(self.object(object)?.0).map(|floating| &floating.float)
    }

    /// Makes something happen in the coming step, after the scenario's own events: the door for a game that decides as
    /// it goes along. Its `at` has to be that step. Written into the scenario's `events`, or kept with [`Self::record`],
    /// the same orders in the same sequence give the same run again.
    ///
    /// An error is for what makes no sense at any time. Whatever it is about may have gone, so whether it could be done is
    /// only known after the step, from [`Self::answers`].
    pub fn order(&mut self, event: Event) -> Result<(), SimError> {
        self.check_order(&event)?;
        self.orders.push(event);
        Ok(())
    }

    /// Whether [`Self::order`] would take it, without giving it.
    pub fn check_order(&self, event: &Event) -> Result<(), SimError> {
        let mut problems = Vec::new();
        if event.step() != self.tick {
            problems.push(format!("an order for step {} can't be given in step {}", event.step(), self.tick));
        }
        self.scenario.check_event(event, &mut |_, message| problems.push(message));
        match problems.is_empty() {
            true => Ok(()),
            false => Err(SimError::Input(problems.join("; "))),
        }
    }

    /// What became of the orders for the last step, in the order in which they were given.
    pub fn answers(&self) -> &[Answer] {
        &self.answers
    }

    /// Seconds since the start, which is when the coming step starts.
    pub fn time(&self) -> f64 {
        self.tick as f64 * DT
    }

    fn start_events(&mut self) -> Result<(), SimError> {
        self.frame.blown.clear();
        self.frame.broken.clear();
        self.frame.snapped.clear();
        // A jump is one push of a button; walking lasts until told otherwise.
        let jumped = self.inputs.iter_mut().filter_map(|(who, input)| std::mem::take(&mut input.jump).then_some(who));
        let mut changed: BTreeSet<Sequence> = jumped.collect();
        let due = |(_, event): &(usize, &Event)| event.step() == self.tick;
        let (numbers, events): (Vec<_>, Vec<_>) =
            self.scenario.events.iter().enumerate().filter(due).map(|(n, event)| (n, event.clone())).unzip();
        for (number, answer) in numbers.into_iter().zip(self.carry_out(events, &mut changed)?) {
            // The file is wrong if it can't be done. What only depends on how things went, such as
            // that something has gone by then, is as it may be.
            if let Answer::Refused(why) = answer {
                return Err(load::bad_event(&self.path, number, self.scenario.events[number].at(), &why));
            }
        }
        let orders = std::mem::take(&mut self.orders);
        self.answers = self.carry_out(orders, &mut changed)?;
        self.fall_apart()?;
        self.close_lists();
        self.show_wear();
        // Physics has forgotten what people who were away were to do.
        changed.append(&mut self.traffic.risen);
        let (mut person, mut input) = (0, 0);
        for who in changed {
            // Some have gone since.
            if let Some(input) = self.inputs.follow(&mut input, who) {
                self.physics.set_character_input(self.characters.number(&mut person, who)?, *input)?;
            }
        }
        Ok(())
    }

    /// An error is for a fault in here. What can't be done is an answer.
    fn happen(&mut self, event: Event, changed: &mut BTreeSet<Sequence>) -> Result<Answer, SimError> {
        match &event {
            Event::Walk { character, input, .. } => {
                let who = self.register.find(character);
                let Some((who, before)) = who.and_then(|who| Some((who, self.inputs.get_mut(who)?))) else {
                    return Ok(Answer::Gone);
                };
                *before = *input;
                changed.insert(who);
            }
            Event::Launch { from, offset, speed, radius, mass, .. }
            | Event::LaunchAt { from, offset, speed, radius, mass, .. } => {
                let Some((source, launcher)) = self.object(from) else { return Ok(Answer::Gone) };
                let state = self.physics.body(launcher)?;
                let start = state.pose.point_to_world(*offset);
                let carried = state.motion.at(start, state.center_of_mass);
                let direction = match &event {
                    Event::Launch { direction, .. } => state.pose.rotation * direction.normalize(),
                    Event::LaunchAt { target: name, point, .. } => {
                        let Some((_, body)) = self.object(name) else { return Ok(Answer::Gone) };
                        let target = self.physics.body(body)?;
                        let point = target.pose.point_to_world(*point);
                        let moving = target.motion.at(point, target.center_of_mass) - carried;
                        let Some(direction) = aim(point - start, moving, *speed) else {
                            return Ok(Answer::Refused(load::no_aim(name)));
                        };
                        direction
                    }
                    _ => return Ok(Answer::Done),
                };
                // A ball that starts in the side of what launched it would shove both away with a huge force.
                let clear = self.physics.cast_ray(start, start + direction * (2.0 * radius), &[]);
                if clear.is_some_and(|hit| hit.body == launcher) {
                    return Ok(Answer::Refused(format!(
                        "the start at `offset` {offset} is inside `{from}` or against it; move `offset` out into the open"
                    )));
                }
                let shot = direction * *speed;
                let velocity = shot + carried;
                let ball = BodyDesc {
                    kind: BodyKind::Dynamic,
                    layer: Layer::Projectile,
                    shape: Shape::Sphere { radius: *radius as f32 },
                    pose: Pose { position: start, rotation: DQuat::IDENTITY },
                    motion: Motion { linear: velocity, angular: DVec3::ZERO },
                    mass: *mass,
                    center_of_mass: None,
                    friction: 0.5,
                    restitution: 0.1,
                    continuous: true,
                };
                if !self.one_more() {
                    return Ok(Answer::Full);
                }
                let body = match self.physics.add_body(&ball) {
                    Ok(body) => body,
                    Err(error) => return Ok(refusal(error)?),
                };
                if state.mass.is_some() {
                    let recoil = ForceAt { force: -shot * *mass, point: start };
                    // Physics takes no push that would throw something light about too fast. It has done nothing then.
                    match self.physics.add_impulse(launcher, recoil) {
                        Ok(()) => {}
                        Err(PhysicsError::Invalid(why)) => {
                            self.physics.remove_body(body)?;
                            return Ok(Answer::NotNow(format!("the recoil is too much for `{from}`: {why}")));
                        }
                        Err(error) => return Err(error.into()),
                    }
                }
                let (name, sequence) = self.list_ball(body, ball.pose)?;
                let flight = Flight {
                    id: name.count(),
                    tick: self.tick,
                    source,
                    from: from.clone(),
                    start,
                    velocity,
                    expected: None,
                    hit: None,
                    radius: *radius,
                    body: Some(body),
                    meeting: Meeting::of_ball(*radius, *mass),
                };
                self.flights.add(sequence, flight);
                return Ok(Answer::Added(name));
            }
            Event::Smoke { from, offset, direction, smoke, .. } => {
                let Some((source, body)) = self.object(from) else { return Ok(Answer::Gone) };
                let state = self.physics.body(body)?;
                let place = state.pose.point_to_world(*offset);
                self.frame.blown.push(Blown {
                    time: self.time(),
                    place,
                    direction: state.pose.rotation * direction.normalize(),
                    velocity: state.motion.at(place, state.center_of_mass),
                    from: (self.register.at(source).name, *offset),
                    smoke: *smoke,
                });
            }
            Event::Steer { object: name, course, .. } => {
                let Some((object, _)) = self.object(name) else { return Ok(Answer::Gone) };
                let driven = self.driven.get_mut(object);
                let Some((next, helm)) = driven.and_then(|d| Some((&mut d.next, d.push.helm.as_mut()?))) else {
                    return Ok(Answer::Refused(load::no_helm(name)));
                };
                *next = 0;
                helm.course.clone_from(course);
            }
            Event::Drive { object: name, share, .. } => {
                let Some((object, body)) = self.object(name) else { return Ok(Answer::Gone) };
                let Some(driven) = self.driven.get_mut(object) else {
                    return Ok(Answer::Refused(load::no_push(name)));
                };
                let (state, inverse_inertia) = (self.physics.body(body)?, self.physics.inverse_inertia(body)?);
                if let Some(why) = too_hard(&driven.push, *share, &state, inverse_inertia) {
                    return Ok(Answer::Refused(format!("`{name}` can't be driven with a `share` of {share}: {why}")));
                }
                driven.share = *share;
            }
            Event::Turn { objects, about, axis, degrees, takes, .. } => {
                let there: Vec<_> = objects.iter().filter_map(|name| self.object(name)).collect();
                if there.is_empty() {
                    return Ok(Answer::Gone);
                }
                if there.iter().any(|(object, _)| self.swings.get(*object).is_none()) {
                    return Ok(Answer::Refused("only what is `Kinematic` can be turned".into()));
                }
                let mut turning = Vec::new();
                for (object, body) in there {
                    let state = self.physics.body(body)?;
                    let new = Turning {
                        object,
                        start: state.pose,
                        about: *about,
                        axis: axis.normalize(),
                        angle: degrees.to_radians(),
                        from: self.tick,
                        takes: ((takes / DT).round() as u64).max(1),
                    };
                    if let Some(why) = new.too_much(state.center_of_mass) {
                        let name = self.register.at(object).text.clone();
                        return Ok(Answer::Refused(format!("`{name}` can't be turned like this: {why}")));
                    }
                    turning.push(new);
                }
                for new in turning {
                    self.turning.retain(|other| other.object != new.object);
                    self.turning.push(new);
                }
            }
            Event::Play { player, person, .. } => return Ok(self.play(*player, person.as_ref(), changed)),
            // See `carry_out`.
            Event::Add { .. }
            | Event::AddPerson { .. }
            | Event::Vanish { .. }
            | Event::Away { .. }
            | Event::Back { .. }
            | Event::Change { .. }
            | Event::LetGo { .. }
            | Event::Strike { .. }
            | Event::Join { .. }
            | Event::Work { .. }
            | Event::Cut { .. } => {}
        }
        Ok(Answer::Done)
    }

    fn turn_objects(&mut self) -> Result<(), SimError> {
        let next = self.tick + 1;
        for turning in &self.turning {
            let body = self.bodies.get(turning.object).ok_or(PhysicsError::NotFound)?;
            self.physics.move_kinematic(*body, turning.pose(next))?;
        }
        // One step longer, which tells it to stand still.
        self.turning.retain(|turning| next <= turning.from.saturating_add(turning.takes));
        Ok(())
    }

    fn push_objects(&mut self) -> Result<(), SimError> {
        self.floats.values_mut().iter_mut().for_each(|floating| floating.pushes.clear());
        let (mut body, mut float) = (0, 0);
        let mut pushes = Vec::new();
        for (object, Driven { push, next, share }) in self.driven.iter_mut() {
            let id = self.bodies.number(&mut body, object)?;
            let state = self.physics.body(id)?;
            let pose = state.pose;
            let force = ForceAt { force: pose.rotation * push.force * *share, point: pose.point_to_world(push.at) };
            pushes.push(force);
            if let Some(helm) = &push.helm {
                let course = &helm.course;
                let to = |(x, z): (f64, f64)| DVec3::new(x - pose.position.x, 0.0, z - pose.position.z);
                let after = (*next + 1) % course.len();
                let leg = to(course[after]) - to(course[*next]);
                // Also when it missed the point and is beyond it, or it would circle around the point.
                let missed = to(course[*next]).dot(leg) < 0.0;
                if missed || to(course[*next]).length() < helm.reach {
                    *next = after;
                }
                let ahead = (pose.rotation * DVec3::NEG_Z).with_y(0.0);
                let way = to(course[*next]);
                // How far to turn, to the left.
                let off = ahead.cross(way).y.atan2(ahead.dot(way)) - state.motion.angular.y * helm.foresight;
                // The stern has to go right for the bow to go left.
                let side = ahead.normalize_or_zero().cross(DVec3::Y);
                // What isn't driven can't steer, or this force alone would keep it going.
                let force = side * (off * helm.force).clamp(-helm.most, helm.most) * *share;
                pushes.push(ForceAt { force, point: pose.point_to_world(helm.at) });
            }
            for (sails, sail) in push.sails.iter().flat_map(|sails| sails.each.iter().map(move |sail| (sails, sail))) {
                let point = pose.point_to_world(sail.at);
                let moving = pose.rotation.inverse() * state.motion.angular.cross(point - state.center_of_mass);
                let force = -AIR_DENSITY * sails.coefficient * sails.wind * sail.area * moving;
                pushes.push(ForceAt { force: pose.rotation * force, point });
            }
            pushes.iter().try_for_each(|force| self.physics.add_force(id, *force))?;
            if let Some(floating) = self.floats.follow_mut(&mut float, object) {
                floating.pushes.append(&mut pushes);
            }
            pushes.clear();
        }
        Ok(())
    }

    /// The waves on a hull take longer than all else about her, so several hulls are worked out side by side. None depends
    /// on another, and the forces are added in scenario order, so the result is the same as one after the other.
    fn float_objects(&mut self) -> Result<(), SimError> {
        let Some(ocean) = &self.ocean else { return Ok(()) };
        let (t, buoyancy, ocean) = (self.time(), self.buoyancy, ocean.as_ref());
        let mut hulls = Vec::new();
        let mut body = 0;
        for (object, Floating { float, mass, forces, pushes }) in self.floats.iter_mut() {
            let (id, mass) = (self.bodies.number(&mut body, object)?, *mass);
            let state = self.physics.body(id)?;
            let (pose, center_of_mass, motion) = (state.pose, state.center_of_mass, state.motion);
            let inverse_inertia = match float.slices {
                Some(_) => self.physics.inverse_inertia(id)?,
                None => DMat3::ZERO,
            };
            let (float, pushes) = (&*float, &*pushes);
            let work = move || {
                buoyancy(ocean, float, mass, &pose, center_of_mass, &motion, t, forces);
                if float.slices.is_some() {
                    let own = forces.len();
                    forces.extend(pushes);
                    let body = Afloat { mass, inverse_inertia, pose, center_of_mass, motion };
                    hull_water(ocean, float, &body, t, forces);
                    // They are on their way already.
                    forces.drain(own..own + pushes.len());
                }
            };
            hulls.push((float.columns.len(), work));
        }
        // The biggest first, and whoever is done takes the next.
        hulls.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
        let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
        let threads = hulls.iter().filter(|(size, _)| *size >= WORTH_A_THREAD).count().min(cores);
        let hulls = std::sync::Mutex::new(hulls.into_iter());
        let work = || {
            let next = || hulls.lock().ok()?.next();
            while let Some((_, mut hull)) = next() {
                hull();
            }
        };
        std::thread::scope(|scope| {
            (1..threads).for_each(|_| drop(scope.spawn(work)));
            work();
        });
        let mut body = 0;
        for (object, Floating { forces, .. }) in self.floats.iter() {
            let id = self.bodies.number(&mut body, object)?;
            forces.iter().try_for_each(|force| self.physics.add_force(id, *force))?;
        }
        Ok(())
    }

    /// What the loose water did to each object in the step before. The water around a hull has to know of it too.
    fn weigh_down(&mut self) -> Result<(), SimError> {
        let (mut body, mut float) = (0, 0);
        for (object, holder) in self.loose.iter() {
            let body = self.bodies.number(&mut body, object)?;
            let state = self.physics.body(body)?;
            if state.mass.is_none() {
                continue;
            }
            let mut floating = self.floats.follow_mut(&mut float, object);
            for force in holder.forces(&state.pose).into_iter().flatten() {
                self.physics.add_force(body, force)?;
                if let Some(floating) = &mut floating {
                    floating.pushes.push(force);
                }
            }
        }
        Ok(())
    }

    /// Side by side, like [`Self::float_objects`]: no object's water depends on another's.
    fn run_loose(&mut self) -> Result<(), SimError> {
        let (time, highest, sea) = (self.time(), self.highest_water, self.ocean.as_deref());
        let mut work = Vec::new();
        let mut body = 0;
        for (object, holder) in self.loose.iter_mut() {
            let body = self.physics.body(self.bodies.number(&mut body, object)?)?;
            work.push(move || holder.step(&body, sea, highest, time));
        }
        std::thread::scope(|scope| {
            let mine = work.pop();
            work.into_iter().for_each(|work| drop(scope.spawn(work)));
            mine.into_iter().for_each(|mut work| work());
        });
        flying::step(&mut self.flying, sea, time);
        let mut body = 0;
        for (object, holder) in self.loose.iter() {
            let body = self.physics.body(self.bodies.number(&mut body, object)?)?;
            flying::add(&mut self.flying, self.register.at(object).name, &holder.tank, &body, sea, time);
        }
        Ok(())
    }

    /// Pours water into an object with [`Object::loose`], in its own space, and returns how much it took, millilitres.
    /// What finds no room stays with the caller.
    pub fn pour(&mut self, object: &str, put: &eng_ocean::pieces::Put) -> u32 {
        let holder = self.object(object).and_then(|(object, _)| self.loose.get_mut(object));
        holder.map_or(0, |holder| holder.put(put))
    }

    /// Follows each ball's ideal path through the coming step, to know where it should hit.
    fn expect_hits(&mut self) -> Result<(), SimError> {
        let balls: Vec<BodyId> = self.flights.values().iter().filter_map(|f| f.body).collect();
        for i in 0..self.flights.values().len() {
            let flight = &self.flights.values()[i];
            // Carries on after the real ball has hit: its front gets there up to a step before its middle would.
            if flight.expected.is_some() || flight.body.is_none() {
                continue;
            }
            let path = |steps: u64| {
                let t = steps as f64 * DT;
                flight.start + flight.velocity * t - DVec3::Y * (0.5 * GRAVITY * t * t)
            };
            let (from, to) = (path(self.tick - flight.tick), path(self.tick + 1 - flight.tick));
            let mut ignore = balls.clone();
            ignore.extend(self.bodies.get(flight.source));
            let mut expected = None;
            // Look a little further than one step, because the target may be coming closer.
            if let Some(near) = self.physics.cast_ray(from, to + (to - from) * 0.1, &ignore) {
                // Seen from the moving target, the ball's path ends somewhere slightly different.
                let state = self.physics.body(near.body)?;
                let moved = state.motion.at(near.point, state.center_of_mass) * DT;
                let seen = to - moved;
                expected = self.physics.cast_ray(from, seen, &ignore).and_then(|hit| {
                    let point = touch_point(hit.point, hit.normal, (seen - from).normalize(), flight.radius);
                    self.target(hit.body, point)
                });
            }
            self.flights.values_mut()[i].expected = expected;
        }
        Ok(())
    }

    fn target(&self, body: BodyId, point: DVec3) -> Option<Target> {
        let object = self.struck(body)?;
        let pose = self.physics.body(body).ok()?.pose;
        Some(Target { object: self.register.at(object).text.clone(), local: pose.point_to_local(point) })
    }

    /// Which object that is the body of. Balls that meet each other don't count as hits.
    fn struck(&self, body: BodyId) -> Option<Sequence> {
        self.register.whose(body).filter(|object| self.bodies.get(*object).is_some())
    }

    /// Below this height things have fallen out of the world, see [`Frame::lost`].
    fn bottom(&self) -> f64 {
        self.lowest.map_or(NO_GROUND, |lowest| lowest - DEPTH)
    }

    /// The door for what the scenario, a player or a game calls an object. `None` if it isn't there, no longer, or away.
    /// Loops never come here.
    fn object(&self, text: &str) -> Option<(Sequence, BodyId)> {
        let sequence = self.register.find(text)?;
        self.bodies.get(sequence).map(|body| (sequence, *body))
    }

    fn holder(&self, object: &str) -> Option<&Holder> {
        self.loose.get(self.object(object)?.0)
    }

    fn update_frame(&mut self) -> Result<(), SimError> {
        let time = self.time();
        let bottom = self.bottom();
        (self.frame.time, self.frame.step) = (time, self.tick);
        let check = |name: &str, pose: &Pose| {
            let fine = pose.position.is_finite() && pose.rotation.is_finite();
            if fine { Ok(()) } else { Err(SimError::Broken { name: name.to_owned(), time }) }
        };
        self.frame.lost.clear();
        for (slot, (object, id)) in self.frame.objects.iter_mut().zip(self.bodies.iter()) {
            if !self.register.is_solid(object) {
                continue;
            }
            slot.value = self.physics.body(*id)?.pose;
            check(&slot.name, &slot.value)?;
            if slot.value.position.y < bottom && self.lost.insert(object) {
                self.frame.lost.push(Lost::Object(slot.name.clone()));
            }
        }
        let looks = self.facings.values().iter().zip(&mut self.frame.strides);
        for ((slot, (who, id)), (facing, stride)) in
            self.frame.characters.iter_mut().zip(self.characters.iter()).zip(looks)
        {
            let person = self.physics.character(*id)?;
            slot.value.position = person.position;
            *stride = person.stride;
            slot.value.rotation = facing.rotation();
            check(&slot.name, &slot.value)?;
            if slot.value.position.y < bottom && self.lost.insert(who) {
                self.frame.lost.push(Lost::Character(slot.name.clone()));
            }
        }
        self.frame.projectiles.clear();
        let mut sunk = Vec::new();
        for (sequence, flight) in self.flights.iter_mut() {
            let id = flight.id;
            let Some(body) = flight.body else { continue };
            let pose = self.physics.body(body)?.pose;
            check(&format!("projectile {id}"), &pose)?;
            if pose.position.y < bottom {
                self.frame.lost.push(Lost::Projectile(id));
                self.physics.remove_body(body)?;
                flight.body = None;
                sunk.push((sequence, body, pose));
            } else {
                let radius = flight.radius;
                self.frame.projectiles.push(Projectile { id, position: pose.position, radius });
            }
        }
        for (ball, body, place) in sunk {
            self.one_more();
            self.went(ball, Some(body), place);
        }
        Ok(())
    }

    /// Notices what has just gone into the water.
    fn find_splashes(&mut self) -> Result<(), SimError> {
        self.frame.splashes.clear();
        let Some(ocean) = &self.ocean else { return Ok(()) };
        // Below the waterline a ship is dry inside.
        let mut body = 0;
        let mut holds = Vec::new();
        for (object, hold) in self.holds.iter() {
            holds.push((self.physics.body(self.bodies.number(&mut body, object)?)?.pose, hold));
        }
        let dry = |p: DVec3| {
            holds.iter().any(|(pose, Hold { mask, low, high })| {
                let p = pose.point_to_local(p).as_vec3();
                // Asking the whole mask takes much longer.
                p.cmpge(*low).all() && p.cmple(*high).all() && mask.contains(p)
            })
        };
        let water = splash::Water {
            ocean: ocean.as_ref(),
            time: self.tick as f64 * DT,
            highest: self.highest_water,
            fastest: self.fastest_water,
            dry,
        };
        let (mut body, mut character) = (0, 0);
        for (sequence, Falling { meeting, person, new }) in self.meetings.iter_mut() {
            let name = || self.register.at(sequence).text.clone();
            let Some(count) = person else {
                let body = self.physics.body(self.bodies.number(&mut body, sequence)?)?;
                let splash = meeting.step(&water, || Lost::Object(name()), &body.pose, body.motion.linear);
                self.frame.splashes.extend(splash.filter(|_| !*new));
                *new = false;
                continue;
            };
            let id = self.characters.number(&mut character, sequence)?;
            let person = self.physics.character(id)?;
            let every = if person.resting { RESTING } else { STANDING };
            if person.grounded && !(self.tick + *count).is_multiple_of(every) {
                continue;
            }
            let pose = Pose { position: person.position, rotation: DQuat::IDENTITY };
            let splash = meeting.step(&water, || Lost::Character(name()), &pose, person.velocity);
            self.frame.splashes.extend(splash.filter(|_| !*new));
            *new = false;
            if meeting.flooded {
                self.physics.wake_character(id)?;
            }
        }
        for flight in self.flights.values_mut() {
            let Some(body) = flight.body else { continue };
            let id = flight.id;
            let body = self.physics.body(body)?;
            let splash = flight.meeting.step(&water, || Lost::Projectile(id), &body.pose, body.motion.linear);
            self.frame.splashes.extend(splash);
        }
        Ok(())
    }

    /// Turns new contacts of projectiles into impacts. `before` is each flying ball's place in the list and its velocity
    /// before the step.
    fn find_impacts(&mut self, before: &[(BodyId, usize, DVec3)]) {
        self.frame.impacts.clear();
        for contact in self.physics.contacts().iter().filter(|c| c.started) {
            let ball = |id| before.iter().find(|(body, ..)| *body == id);
            let (Some((_, flight, velocity)), other, part) = (match ball(contact.a) {
                Some(found) => (Some(found), contact.b, contact.parts[1]),
                None => (ball(contact.b), contact.a, contact.parts[0]),
            }) else {
                continue;
            };
            let Some(object) = self.struck(other) else { continue };
            let id = self.flights.values()[*flight].id;
            let name = &self.register.at(object).text;
            // Several contact points of one hit are one impact.
            let known = self.frame.impacts.iter_mut().find(|i| i.projectile == id && i.object == *name);
            if let Some(known) = known {
                known.impulse += contact.impulse;
                continue;
            }
            // Contact points lie on the object as it stands after the step, so that pose is the one to compare with.
            // The surface's normal, facing the ball.
            let normal = if contact.normal.dot(*velocity) > 0.0 { -contact.normal } else { contact.normal };
            let Ok(BodyState { pose, .. }) = self.physics.body(other) else { continue };
            let hit = Target { object: name.clone(), local: pose.point_to_local(contact.point) };
            self.flights.values_mut()[*flight].hit.get_or_insert(hit);
            self.frame.impacts.push(Impact {
                projectile: id,
                object: name.clone(),
                point: contact.point,
                normal,
                impulse: contact.impulse,
                piece: self.piece_at(object, part),
                names: self.flights.nth(*flight).map(|ball| [ball, object].map(|it| self.register.at(it).name)),
            });
        }
    }
}

/// Where a ball touches a flat surface, when its middle travels along `direction` and would meet it at `point`.
fn touch_point(point: DVec3, normal: DVec3, direction: DVec3, radius: f64) -> DVec3 {
    let normal = if normal.dot(direction) > 0.0 { -normal } else { normal };
    let slope = -normal.dot(direction);
    // Grazing shots have no useful answer, and their middle still hits where the ray does.
    if slope < 0.1 { point } else { point - direction * (radius / slope) - normal * radius }
}

/// The direction to launch in to hit something `away` metres off that moves at `moving`, both seen from the start.
/// `None` if it is there already, or too far for numbers.
fn aim(away: DVec3, moving: DVec3, speed: f64) -> Option<DVec3> {
    let mut reach = away;
    // Each round corrects the flight time of the last. At these speeds two rounds are already exact to millimetres.
    for _ in 0..5 {
        let t = reach.length() / speed;
        reach = away + moving * t + DVec3::Y * (0.5 * GRAVITY * t * t);
    }
    reach.try_normalize()
}

/// Fills in what the scenario leaves to the model.
fn with_model(object: &Object, model: Option<&AssetManifest>) -> Result<(BodyDesc, Option<HullFloat>), String> {
    let mut body = object.body.clone();
    if matches!(body.shape, Shape::FromModel) {
        body.shape = model
            .and_then(|m| m.colliders.clone())
            .ok_or("its model has no `colliders`, so give it a `shape` of its own")?;
    }
    body.center_of_mass = body.center_of_mass.or(model.and_then(|m| m.center_of_mass));
    let float = object.float.clone().or(model.and_then(|m| m.float.clone()));
    let float = float.filter(|_| body.kind == BodyKind::Dynamic);
    float.as_ref().map_or(Ok(()), load::check_float)?;
    Ok((body, float))
}

impl<P: PhysicsApi + Default> SimApi for Runner<P> {
    fn load(scenario: &Path) -> Result<Self, SimError> {
        Self::with(scenario, P::default(), |sea| Ok(Box::new(GerstnerOcean::new(sea)?)), eng_ocean::buoyancy)
    }

    fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    fn model(&self, object: &str) -> Option<&AssetManifest> {
        self.models.of(object).or_else(|| self.born_model(object))
    }

    fn sea(&self) -> Option<&SeaState> {
        self.sea.as_ref()
    }

    fn step(&mut self) -> Result<(), SimError> {
        if let Some(watch) = &mut self.watch {
            watch.begin();
        }
        self.start_events()?;
        self.obey()?;
        self.turn_objects()?;
        self.push_objects()?;
        self.weigh_down()?;
        self.done(Part::Orders);
        self.float_objects()?;
        self.done(Part::Hulls);
        self.expect_hits()?;
        let mut balls = Vec::new();
        for (i, flight) in self.flights.values().iter().enumerate() {
            if let Some(body) = flight.body {
                balls.push((body, i, self.physics.body(body)?.motion.linear));
            }
        }
        self.done(Part::Orders);
        match &mut self.watch {
            Some(watch) => self.physics.step_in_parts(&mut |part| watch.done(part.into()))?,
            None => self.physics.step()?,
        }
        self.count_anew();
        self.tick += 1;
        self.done(Part::Solid);
        self.run_loose()?;
        self.done(Part::Loose);
        // Many people stand on the same ship.
        let mut last = None;
        let people = self.characters.iter().zip(self.inputs.values()).zip(self.facings.values_mut());
        for (((who, id), input), facing) in people {
            let person = self.physics.character(*id)?;
            if person.ground != last.map(|(body, _)| body) {
                last = person.ground.and_then(|body| Some((body, self.physics.body(body).ok()?.pose.rotation)));
            }
            facing.step(input.walk, last);
            players::turn_along(&mut self.players, &self.physics, who, last);
        }
        self.update_frame()?;
        self.find_impacts(&balls);
        self.strain()?;
        self.publish();
        self.done(Part::Frame);
        self.find_splashes()?;
        self.done(Part::Splashes);
        if let Some(watch) = &mut self.watch {
            watch.end();
        }
        Ok(())
    }

    fn frame(&self) -> &Frame {
        &self.frame
    }

    fn loose(&self, object: &str) -> Option<&eng_ocean::pieces::Tank> {
        self.holder(object).map(|holder| &holder.tank)
    }

    fn came(&self, object: &str) -> &[Came] {
        self.holder(object).map_or(&[], |holder| &holder.came)
    }

    fn rises(&self, object: &str) -> &[crate::Rise] {
        self.holder(object).map_or(&[], |holder| &holder.rises)
    }

    fn flying(&self) -> &[Flying] {
        &self.flying
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_touches_beside_the_point_its_middle_heads_for() {
        // 45 degrees onto a floor: the middle stops one radius up and one radius short.
        let down = DVec3::new(1.0, -1.0, 0.0).normalize();
        let touch = touch_point(DVec3::ZERO, DVec3::Y, down, 0.1);
        assert!((touch - DVec3::new(-0.1, 0.0, 0.0)).length() < 1e-12, "{touch}");
        assert_eq!(touch, touch_point(DVec3::ZERO, DVec3::NEG_Y, down, 0.1));
        let straight = touch_point(DVec3::ZERO, DVec3::Y, DVec3::NEG_Y, 0.1);
        assert!(straight.length() < 1e-12);
    }

    #[test]
    fn aim_allows_for_gravity_and_movement() {
        let (away, moving) = (DVec3::new(300.0, 5.0, -40.0), DVec3::new(-3.0, 2.0, 8.0));
        let velocity = aim(away, moving, 400.0).unwrap() * 400.0;
        // When both have the same x.
        let t = away.x / (velocity.x - moving.x);
        let ball = velocity * t - DVec3::Y * (0.5 * GRAVITY * t * t);
        assert!((ball - (away + moving * t)).length() < 1e-3, "{ball}");
    }
}
