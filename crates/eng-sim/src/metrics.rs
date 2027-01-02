//! The numbers behind the physics gates (4, 6, 7 and 8). This only measures; the limits live with the gates.

use crate::*;
use std::collections::{BTreeMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

/// "Settled" in the fixed definitions: 5 s after the start.
const SETTLED: u64 = 300;
/// Gate 8 measures standing drift over 30 s.
const DRIFT_WINDOW: usize = 1800;
/// Stopping isn't drifting, so standing counts from half a second after the last step.
const STOPPING: u64 = 30;
/// Gate 7's "at the expected point", metres.
const ON_TARGET: f64 = 0.10;
/// A crate faster than this across the floor counts as moving in gate 6, m/s.
const MOVING: f64 = 0.1;
/// Overlap that gate 6 allows only for an instant, metres.
const DEEP: f64 = 0.020;
/// A box this near to someone touches them, metres. Physics keeps 2 cm of air around people.
const TOUCH: f64 = 0.03;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    pub seed: u64,
    pub seconds: f64,
    pub ticks: u64,
    /// Changes if any position in any frame changes. Equal runs have equal fingerprints.
    pub fingerprint: String,
    /// Gate 4: every floating object.
    pub floats: Vec<FloatReport>,
    /// Gate 6: every object on the `Prop` layer.
    pub props: Vec<PropReport>,
    /// Gate 6: contacts of props with anything but projectiles.
    pub prop_contacts: ContactReport,
    /// Gate 7.
    pub shots: ShotsReport,
    /// Gate 8.
    pub characters: Vec<CharacterReport>,
    /// Everything that fell out of the world, in order.
    pub lost: Vec<Lost>,
}

/// Heights are of the object's origin. Means and maxima start once settled, and are `None` in shorter runs.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FloatReport {
    pub name: String,
    /// Where it should rest in calm water, calculated from its mass and columns. `None` if it can't float.
    pub calm_height: Option<f64>,
    pub mean_height: Option<f64>,
    /// `mean_height - calm_height`.
    pub mean_error_m: Option<f64>,
    /// The furthest it got from `calm_height`.
    pub max_error_m: Option<f64>,
    pub max_heel_deg: Option<f64>,
    /// From the very start, before the first step.
    pub max_heel_from_start_deg: f64,
    pub final_heel_deg: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PropReport {
    pub name: String,
    /// What it stands on and is measured against, or `None` for the world.
    pub floor: Option<String>,
    pub asleep: bool,
    /// Relative to the moving floor, once settled.
    pub max_speed: Option<f64>,
    /// Lowest position of its centre in the floor's own space, from the start, while it was on it.
    pub lowest: f64,
    /// Set once it leaves the object it was on. Nothing else is measured after that.
    pub fell_off: Option<FellOff>,
    /// Furthest from where it was once settled, in the floor's own space.
    pub max_slide_m: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FellOff {
    pub at_s: f64,
    /// Height of its centre in the floor's own space, as it crossed that object's outline.
    pub height: f64,
    /// It crossed too low to have gone over the top of the side.
    pub through_the_side: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ContactReport {
    /// At any time, where a prop moves across its floor faster than 0.1 m/s.
    pub moving: Depths,
    /// Everything once settled, moving or not.
    pub settled: Depths,
    /// Longest time any pair stayed more than 20 mm deep. `None` if nothing touched.
    pub longest_over_20mm_s: Option<f64>,
}

/// One sample per touching pair per step: its deepest point, in millimetres.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Depths {
    pub samples: usize,
    /// `None` if nothing touched: no contacts is not the same as perfect contacts.
    pub p99_mm: Option<f64>,
    pub max_mm: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShotsReport {
    /// In the scenario, whether or not the run got that far.
    pub planned: usize,
    pub launched: usize,
    /// Hit within 10 cm of the expected point. Which part of the object that is (a plank, or the hull
    /// beside it) shows only in the points, so a gate about one part must check those too.
    pub on_target: usize,
    pub max_error_m: Option<f64>,
    pub shots: Vec<ShotReport>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShotReport {
    pub projectile: u64,
    pub launched_at: f64,
    /// Where its path under gravity alone meets something. Points are in that object's own space.
    pub expected: Option<(String, [f64; 3])>,
    pub hit: Option<(String, [f64; 3])>,
    /// Distance between the two, if they are on the same object.
    pub error_m: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CharacterReport {
    pub name: String,
    pub floor: Option<String>,
    /// Lowest position of the feet in the floor's own space, from the start.
    pub lowest: f64,
    /// Worst movement across the floor in any 30 s of standing still, once settled.
    pub standing_drift_m: Option<f64>,
    /// Distance covered across the floor while told to walk.
    pub walked_m: f64,
    /// Times they stood still, once settled.
    pub stands: usize,
    /// How many of those had a box touching them at some point, and for how long in all.
    pub stands_touched: usize,
    pub touched_s: f64,
    /// The deepest a box got into them, from the start, walking or not. Shows whether things pass through
    /// people. For information: no gate limits it. `None` if none came near.
    pub deepest_box_m: Option<f64>,
    /// The longest standing time that covers, up to 30 s.
    pub standing_s: f64,
    /// Furthest anyone slid across the floor in the half second after a walk or jump ends, which
    /// `standing_drift_m` leaves out. For information: no gate limits it.
    pub stopping_slide_m: Option<f64>,
    /// Share of ticks, from the start.
    pub not_grounded: f64,
}

/// Real time per step on this machine, in milliseconds.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct StepTime {
    pub mean: f64,
    pub max: f64,
}

/// Plays `seconds` of a scenario and measures it.
pub fn play<P: PhysicsApi + Default>(sim: &mut Runner<P>, seconds: f64) -> Result<(Report, StepTime), SimError> {
    play_steps(sim, (seconds / DT).round().max(1.0) as u64, |_| Ok(()))
}

/// `before` is called before every step.
pub(crate) fn play_steps<P: PhysicsApi + Default>(
    sim: &mut Runner<P>,
    steps: u64,
    mut before: impl FnMut(&mut Runner<P>) -> Result<(), SimError>,
) -> Result<(Report, StepTime), SimError> {
    let mut recorder = Recorder::new(sim);
    let (mut total, mut max) = (Duration::ZERO, Duration::ZERO);
    for _ in 0..steps {
        before(sim)?;
        let started = Instant::now();
        sim.step()?;
        let took = started.elapsed();
        total += took;
        max = max.max(took);
        recorder.observe(sim)?;
    }
    let ms = |time: Duration| time.as_secs_f64() * 1000.0;
    Ok((recorder.report(sim)?, StepTime { mean: ms(total) / steps as f64, max: ms(max) }))
}

/// Watches a run. Call [`Recorder::observe`] after every step.
pub struct Recorder {
    hash: DefaultHasher,
    lost: Vec<Lost>,
    /// Shots whose ball has gone.
    sunk: Vec<ShotReport>,
    ticks: u64,
    floats: Vec<FloatTrack>,
    props: Vec<PropTrack>,
    characters: Vec<CharacterTrack>,
    moving: Vec<f64>,
    settled: Vec<f64>,
    /// Steps in a row that a pair has been too deep.
    deep: BTreeMap<(BodyId, BodyId), u64>,
    longest_deep: u64,
    /// Whether any prop has touched anything yet.
    touched: bool,
}

struct FloatTrack {
    object: usize,
    calm: Option<f64>,
    sum: f64,
    samples: u64,
    max_error: f64,
    max_heel: f64,
    max_heel_from_start: f64,
}

struct PropTrack {
    object: usize,
    floor: Option<usize>,
    lowest: f64,
    /// The outline of what it is on, in that object's space, and half the prop's smallest side.
    outline: Option<(DVec3, DVec3)>,
    half: f64,
    fell_off: Option<FellOff>,
    /// Across the floor, after the last step.
    speed: f64,
    /// The faster of before and after the last step: a crate that lands was moving when it hit.
    step_speed: f64,
    max_speed: f64,
    settled_at: Option<DVec3>,
    max_slide: f64,
}

struct CharacterTrack {
    floor: Option<usize>,
    lowest: f64,
    airborne: u64,
    stopped: u64,
    /// Where the last walk or jump ended.
    stopped_at: Option<DVec3>,
    slide: Option<f64>,
    walked: f64,
    last: DVec3,
    stands: usize,
    stands_touched: usize,
    touched: u64,
    deepest: Option<f64>,
    /// Whether a box has touched them during this stand.
    touched_now: bool,
    standing: VecDeque<DVec3>,
    longest: usize,
    drift: f64,
}

impl Recorder {
    pub fn new<P: PhysicsApi + Default>(sim: &Runner<P>) -> Self {
        let scenario = sim.scenario();
        let floats = scenario.objects.iter().enumerate().filter_map(|(object, Object { name, body, .. })| {
            let calm = sim.float(name)?.waterline(body.mass).map(|line| -line);
            let start = heel_deg(&sim.frame().objects[object].value);
            Some(FloatTrack {
                object,
                calm,
                sum: 0.0,
                samples: 0,
                max_error: 0.0,
                max_heel: 0.0,
                max_heel_from_start: start,
            })
        });
        let props = scenario.objects.iter().enumerate().filter(|(_, o)| o.body.layer == Layer::Prop).map(|(i, o)| {
            let floor = floor_below(sim, o.body.pose.position);
            let lowest = on_floor(sim, floor, o.body.pose.position).y;
            PropTrack {
                object: i,
                floor,
                lowest,
                outline: floor.and_then(|floor| outline(collider(sim, floor)?)),
                half: collider(sim, i).and_then(outline).map_or(0.0, |(low, high)| (high - low).min_element() / 2.0),
                fell_off: None,
                speed: 0.0,
                step_speed: 0.0,
                max_speed: 0.0,
                settled_at: None,
                max_slide: 0.0,
            }
        });
        let characters = scenario.characters.iter().map(|c| {
            let floor = floor_below(sim, c.value.position);
            let start = on_floor(sim, floor, c.value.position);
            let standing = VecDeque::new();
            CharacterTrack {
                walked: 0.0,
                last: start,
                stands: 0,
                stands_touched: 0,
                deepest: None,
                touched: 0,
                touched_now: false,
                floor,
                lowest: start.y,
                airborne: 0,
                stopped: 0,
                stopped_at: None,
                slide: None,
                standing,
                longest: 0,
                drift: 0.0,
            }
        });
        Self {
            hash: DefaultHasher::new(),
            lost: Vec::new(),
            sunk: Vec::new(),
            ticks: 0,
            floats: floats.collect(),
            props: props.collect(),
            characters: characters.collect(),
            moving: Vec::new(),
            settled: Vec::new(),
            deep: BTreeMap::new(),
            longest_deep: 0,
            touched: false,
        }
    }

    pub fn observe<P: PhysicsApi + Default>(&mut self, sim: &Runner<P>) -> Result<(), SimError> {
        self.ticks += 1;
        let settled = sim.tick() >= SETTLED;
        self.hash_frame(sim.frame());
        self.lost.extend(sim.frame().lost.iter().cloned());
        // They are listed only until the next step.
        self.sunk.extend(sim.flights().iter().filter(|flight| flight.has_gone()).map(shot));

        for track in &mut self.floats {
            let pose = sim.frame().objects[track.object].value;
            track.max_heel_from_start = track.max_heel_from_start.max(heel_deg(&pose));
            if !settled {
                continue;
            }
            track.sum += pose.position.y;
            track.samples += 1;
            track.max_error = track.max_error.max((pose.position.y - track.calm.unwrap_or(0.0)).abs());
            track.max_heel = track.max_heel.max(heel_deg(&pose));
        }

        for track in self.props.iter_mut().filter(|track| track.fell_off.is_none() && sim.is_there(track.object)) {
            let prop = sim.physics().body(sim.bodies()[track.object])?;
            let local = on_floor(sim, track.floor, prop.pose.position);
            if let Some((low, high)) = track.outline
                && (local.x < low.x || local.x > high.x || local.z < low.z || local.z > high.z)
            {
                // Something resting on the edge has its centre half its size above the top. Allow it to dig in a bit.
                let through_the_side = local.y < high.y + 0.75 * track.half;
                track.fell_off = Some(FellOff { at_s: sim.frame().time, height: local.y, through_the_side });
                track.step_speed = 0.0;
                continue;
            }
            track.lowest = track.lowest.min(local.y);
            let floor_velocity = match track.floor.filter(|floor| sim.is_there(*floor)) {
                Some(floor) => {
                    let floor = sim.physics().body(sim.bodies()[floor])?;
                    floor.motion.at(prop.center_of_mass, floor.center_of_mass)
                }
                None => DVec3::ZERO,
            };
            let speed = (prop.motion.linear - floor_velocity).length();
            track.step_speed = speed.max(std::mem::replace(&mut track.speed, speed));
            if settled {
                track.max_speed = track.max_speed.max(speed);
                let start = *track.settled_at.get_or_insert(local);
                track.max_slide = track.max_slide.max(local.distance(start));
            }
        }

        self.observe_contacts(sim, settled);

        for (i, track) in self.characters.iter_mut().enumerate() {
            // Once they have gone there is nothing more to measure.
            let Some(place) = sim.person(i) else { continue };
            let state = sim.physics().character(sim.characters()[place])?;
            let input = sim.inputs()[place];
            let local = on_floor(sim, track.floor, state.position);
            track.lowest = track.lowest.min(local.y);
            track.airborne += u64::from(!state.grounded);
            let gap = nearest_box(sim, i, state.position, track.floor);
            let touching = gap.is_some_and(|gap| gap <= TOUCH);
            if let Some(gap) = gap.filter(|_| touching) {
                track.deepest = Some(track.deepest.unwrap_or(0.0).max(-gap));
            }
            let here = DVec3::new(local.x, 0.0, local.z);
            let busy = input.walk != DVec3::ZERO || input.jump;
            let moved = here.distance(DVec3::new(track.last.x, 0.0, track.last.z));
            track.last = local;
            if input.walk != DVec3::ZERO {
                track.walked += moved;
            }
            if busy {
                track.stopped_at = Some(here);
            } else if !settled {
                track.stopped_at = None;
            }
            if busy || !settled {
                track.stopped = 0;
                track.touched_now = false;
                track.standing.clear();
                continue;
            }
            track.stopped += 1;
            track.stands += usize::from(track.stopped == 1);
            if touching {
                track.touched += 1;
                track.stands_touched += usize::from(!std::mem::replace(&mut track.touched_now, true));
            }
            if track.stopped <= STOPPING {
                if let Some(from) = track.stopped_at {
                    track.slide = Some(track.slide.unwrap_or(0.0).max(here.distance(from)));
                }
                continue;
            }
            track.standing.push_back(here);
            if track.standing.len() > DRIFT_WINDOW + 1 {
                track.standing.pop_front();
            }
            track.longest = track.longest.max(track.standing.len() - 1);
            track.drift = track.drift.max(here.distance(track.standing[0]));
        }
        Ok(())
    }

    fn observe_contacts<P: PhysicsApi + Default>(&mut self, sim: &Runner<P>, settled: bool) {
        let layer = |id: BodyId| {
            let object = sim.bodies().iter().position(|b| *b == id)?;
            // Whatever was added comes after the scenario's own, and isn't measured.
            Some(sim.scenario().objects.get(object)?.body.layer)
        };
        let mut pairs: BTreeMap<(BodyId, BodyId), f64> = BTreeMap::new();
        for contact in sim.physics().contacts() {
            // Launched balls have no layer here either.
            let (Some(a), Some(b)) = (layer(contact.a), layer(contact.b)) else { continue };
            // A negative depth is a gap that is about to close. Counting those would flatter the percentiles.
            if (a == Layer::Prop || b == Layer::Prop) && contact.depth >= 0.0 {
                let depth = pairs.entry((contact.a.min(contact.b), contact.a.max(contact.b))).or_insert(0.0);
                *depth = depth.max(contact.depth);
            }
        }
        self.touched |= !pairs.is_empty();
        let fast = self.props.iter().filter(|p| p.step_speed > MOVING);
        let fast: Vec<BodyId> = fast.map(|p| sim.bodies()[p.object]).collect();
        self.moving.extend(pairs.iter().filter(|((a, b), _)| fast.contains(a) || fast.contains(b)).map(|(_, d)| d));
        if settled {
            self.settled.extend(pairs.values());
        }
        let before = std::mem::take(&mut self.deep);
        for pair in pairs.iter().filter(|(_, depth)| **depth > DEEP).map(|(pair, _)| *pair) {
            let steps = before.get(&pair).unwrap_or(&0) + 1;
            self.longest_deep = self.longest_deep.max(steps);
            self.deep.insert(pair, steps);
        }
    }

    fn hash_frame(&mut self, frame: &Frame) {
        let mut add = |v: DVec3| v.to_array().iter().for_each(|n| n.to_bits().hash(&mut self.hash));
        for pose in frame.objects.iter().chain(&frame.characters).map(|n| n.value) {
            add(pose.position);
            add(pose.rotation.xyz());
        }
        frame.projectiles.iter().for_each(|p| add(p.position));
        frame.impacts.iter().for_each(|i| add(i.point));
    }

    pub fn report<P: PhysicsApi + Default>(&self, sim: &Runner<P>) -> Result<Report, SimError> {
        let objects = &sim.scenario().objects;
        let floor_name = |floor: Option<usize>| floor.map(|i| objects[i].name.clone());
        let floats = self.floats.iter().map(|t| {
            let when_settled = |value: f64| (t.samples > 0).then_some(value);
            let mean = when_settled(t.sum / t.samples as f64);
            FloatReport {
                name: objects[t.object].name.clone(),
                calm_height: t.calm,
                mean_height: mean,
                mean_error_m: mean.zip(t.calm).map(|(mean, calm)| mean - calm),
                max_error_m: t.calm.and(when_settled(t.max_error)),
                max_heel_deg: when_settled(t.max_heel),
                max_heel_from_start_deg: t.max_heel_from_start,
                final_heel_deg: heel_deg(&sim.frame().objects[t.object].value),
            }
        });
        let mut props = Vec::new();
        for t in &self.props {
            props.push(PropReport {
                name: objects[t.object].name.clone(),
                floor: floor_name(t.floor),
                asleep: !sim.is_there(t.object) || sim.physics().body(sim.bodies()[t.object])?.asleep,
                max_speed: t.settled_at.map(|_| t.max_speed),
                lowest: t.lowest,
                fell_off: t.fell_off,
                max_slide_m: t.settled_at.map(|_| t.max_slide),
            });
        }
        let characters = self.characters.iter().zip(&sim.scenario().characters).map(|(t, c)| CharacterReport {
            name: c.name.clone(),
            floor: floor_name(t.floor),
            lowest: t.lowest,
            standing_drift_m: (t.longest > 0).then_some(t.drift),
            walked_m: t.walked,
            stands: t.stands,
            stands_touched: t.stands_touched,
            touched_s: t.touched as f64 * DT,
            deepest_box_m: t.deepest,
            standing_s: t.longest as f64 * DT,
            stopping_slide_m: t.slide,
            not_grounded: t.airborne as f64 / self.ticks.max(1) as f64,
        });
        let flying = sim.flights().iter().filter(|flight| !flight.has_gone()).map(shot);
        Ok(Report {
            seed: sim.scenario().seed,
            seconds: sim.frame().time,
            ticks: self.ticks,
            fingerprint: format!("{:016x}", self.hash.finish()),
            floats: floats.collect(),
            props,
            prop_contacts: ContactReport {
                moving: depths(&self.moving),
                settled: depths(&self.settled),
                longest_over_20mm_s: self.touched.then_some(self.longest_deep as f64 * DT),
            },
            shots: shots(sim.scenario(), self.sunk.iter().cloned().chain(flying).collect()),
            characters: characters.collect(),
            lost: self.lost.clone(),
        })
    }
}

fn shot(flight: &Flight) -> ShotReport {
    let place = |t: &Option<Target>| t.as_ref().map(|t| (t.object.clone(), t.local.to_array()));
    ShotReport {
        projectile: flight.id,
        launched_at: flight.tick as f64 * DT,
        expected: place(&flight.expected),
        hit: place(&flight.hit),
        error_m: match (&flight.expected, &flight.hit) {
            (Some(a), Some(b)) if a.object == b.object => Some(a.local.distance(b.local)),
            _ => None,
        },
    }
}

fn shots(scenario: &Scenario, mut shots: Vec<ShotReport>) -> ShotsReport {
    shots.sort_by_key(|shot| shot.projectile);
    ShotsReport {
        planned: scenario.events.iter().filter(|e| matches!(e, Event::Launch { .. } | Event::LaunchAt { .. })).count(),
        launched: shots.len(),
        on_target: shots.iter().filter(|s| s.error_m.is_some_and(|error| error <= ON_TARGET)).count(),
        max_error_m: shots.iter().filter_map(|s| s.error_m).reduce(f64::max),
        shots,
    }
}

fn depths(samples: &[f64]) -> Depths {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let Some(max) = sorted.last() else { return Depths::default() };
    // The smallest depth that at least 99% of the samples don't exceed.
    let p99 = sorted[(sorted.len() * 99).div_ceil(100) - 1];
    Depths { samples: sorted.len(), p99_mm: Some(p99 * 1000.0), max_mm: Some(max * 1000.0) }
}

/// The shape an object collides with, from the scenario or its model.
fn collider<P: PhysicsApi + Default>(sim: &Runner<P>, object: usize) -> Option<&Shape> {
    let object = &sim.scenario().objects[object];
    match &object.body.shape {
        Shape::FromModel => sim.model(&object.name)?.colliders.as_ref(),
        shape => Some(shape),
    }
}

/// The lowest and highest corner of the box around a shape, in its own space.
pub(crate) fn outline(shape: &Shape) -> Option<(DVec3, DVec3)> {
    let around = |points: &mut dyn Iterator<Item = DVec3>| {
        points.map(|p| (p, p)).reduce(|(low, high), (p, _)| (low.min(p), high.max(p)))
    };
    let half = |half: DVec3| Some((-half, half));
    match shape {
        Shape::Box { half: size } => half(size.as_dvec3()),
        Shape::Sphere { radius } => half(DVec3::splat((*radius).into())),
        Shape::Capsule { half_height, radius } => {
            let radius = f64::from(*radius);
            half(DVec3::new(radius, radius + f64::from(*half_height), radius))
        }
        Shape::Cylinder { half_height, radius } => half(Vec3::new(*radius, *half_height, *radius).as_dvec3()),
        Shape::Hull { points } | Shape::Mesh { vertices: points, .. } => {
            around(&mut points.iter().map(|p| p.as_dvec3()))
        }
        Shape::Compound { parts } => {
            let corners = parts.iter().filter_map(|(pose, part)| {
                let (low, high) = outline(part)?;
                let pick = move |i: usize, bit: usize, axis: usize| if i & bit == 0 { low[axis] } else { high[axis] };
                Some((0..8).map(move |i| pose.point_to_world(DVec3::new(pick(i, 1, 0), pick(i, 2, 1), pick(i, 4, 2)))))
            });
            around(&mut corners.flatten())
        }
        Shape::Ground(ground) => {
            let [x, z] = ground.half();
            let half = DVec3::new(x, 0.0, z);
            let (low, high) = around(&mut ground.heights.iter().map(|h| DVec3::Y * f64::from(*h)))?;
            Some((low - half, high + half))
        }
        Shape::Parts(parts) => parts.bounds(),
        Shape::FromModel => None,
    }
}

/// Degrees between the object's own up and the world's.
fn heel_deg(pose: &Pose) -> f64 {
    (pose.rotation * DVec3::Y).angle_between(DVec3::Y).to_degrees()
}

/// What someone or something at `position` stands on: the first hull or piece of world below, looking
/// through crates. If there is none, the one whose origin is nearest.
fn floor_below<P: PhysicsApi + Default>(sim: &Runner<P>, position: DVec3) -> Option<usize> {
    let objects = &sim.scenario().objects;
    let is_floor = |i: usize| matches!(objects[i].body.layer, Layer::Hull | Layer::World);
    let others: Vec<BodyId> = (0..objects.len()).filter(|i| !is_floor(*i)).map(|i| sim.bodies()[i]).collect();
    // From slightly above, because feet may start a hair inside the floor.
    let (from, to) = (position + DVec3::Y * 0.1, position - DVec3::Y * 20.0);
    if let Some(hit) = sim.physics().cast_ray(from, to, &others) {
        return sim.bodies().iter().position(|id| *id == hit.body);
    }
    let distance = |i: &usize| objects[*i].body.pose.position.distance_squared(position);
    let nearest = |layer: Layer| {
        let floors = (0..objects.len()).filter(|i| objects[*i].body.layer == layer);
        floors.min_by(|a, b| distance(a).total_cmp(&distance(b)))
    };
    nearest(Layer::Hull).or_else(|| nearest(Layer::World))
}

/// Distance from someone to the nearest box-shaped prop, negative if it is inside them. People aren't in the contact list, so this works it out
/// from the shapes. Physics leans people with their floor, so their capsule is square to it.
fn nearest_box<P: PhysicsApi + Default>(sim: &Runner<P>, who: usize, feet: DVec3, floor: Option<usize>) -> Option<f64> {
    let person = &sim.scenario().characters[who].value;
    let up = floor.map_or(DVec3::Y, |floor| sim.frame().objects[floor].value.rotation * DVec3::Y);
    let (low, high) = (feet + up * person.radius, feet + up * (person.height - person.radius));
    let props = sim.scenario().objects.iter().zip(&sim.frame().objects).filter(|(o, _)| o.body.layer == Layer::Prop);
    let gaps = props.filter_map(|(object, now)| match object.body.shape {
        Shape::Box { half } => {
            let (a, b) = (now.value.point_to_local(low), now.value.point_to_local(high));
            Some(line_to_box(a, b, half.as_dvec3()) - person.radius)
        }
        _ => None,
    });
    gaps.reduce(f64::min)
}

/// Shortest distance between the line from `a` to `b` and a box around the origin.
fn line_to_box(a: DVec3, b: DVec3, half: DVec3) -> f64 {
    let gap = |share: f64| {
        let point = a.lerp(b, share);
        point.distance(point.clamp(-half, half))
    };
    // The distance to a convex shape along a line has a single valley, so thirds close in on it.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..40 {
        let (one, two) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if gap(one) <= gap(two) { high = two } else { low = one }
    }
    gap((low + high) / 2.0)
}

fn on_floor<P: PhysicsApi + Default>(sim: &Runner<P>, floor: Option<usize>, world: DVec3) -> DVec3 {
    floor.map_or(world, |floor| sim.frame().objects[floor].value.point_to_local(world))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_from_a_person_to_a_box() {
        let half = DVec3::splat(0.4);
        let gap = |a: [f64; 3], b: [f64; 3]| line_to_box(a.into(), b.into(), half);
        // Beside it, above it, off its corner, leaning over it, and through it.
        assert!((gap([1.0, -0.1, 0.0], [1.0, 1.1, 0.0]) - 0.6).abs() < 1e-9);
        assert!((gap([0.0, 0.9, 0.0], [0.0, 2.0, 0.0]) - 0.5).abs() < 1e-6);
        assert!((gap([0.7, 0.0, 0.8], [0.7, 1.0, 0.8]) - 0.5).abs() < 1e-9);
        assert!((gap([1.0, 0.0, 0.0], [0.6, 0.4, 0.0]) - 0.2).abs() < 1e-6);
        assert!(gap([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn outline_of_a_turned_part() {
        let quarter = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
        let part = Shape::Box { half: Vec3::new(1.0, 2.0, 3.0) };
        let pose = Pose { position: DVec3::new(10.0, 0.0, 0.0), rotation: quarter };
        let (low, high) = outline(&Shape::Compound { parts: vec![(pose, part)] }).unwrap();
        assert!((low - DVec3::new(7.0, -2.0, -1.0)).length() < 1e-6, "{low}");
        assert!((high - DVec3::new(13.0, 2.0, 1.0)).length() < 1e-6, "{high}");
    }

    #[test]
    fn depth_percentiles() {
        assert_eq!(depths(&[]), Depths::default());
        let hundred: Vec<f64> = (1..=100).rev().map(|n| n as f64 / 1000.0).collect();
        let d = depths(&hundred);
        assert!(
            (d.p99_mm.unwrap() - 99.0).abs() < 1e-9 && (d.max_mm.unwrap() - 100.0).abs() < 1e-9 && d.samples == 100
        );
    }
}
