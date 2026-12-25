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
/// A crate faster than this across the deck counts as moving in gate 6, m/s.
const MOVING: f64 = 0.1;
/// Overlap that gate 6 allows only for an instant, metres.
const DEEP: f64 = 0.020;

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
    pub final_heel_deg: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PropReport {
    pub name: String,
    /// The hull it is measured against, or `None` for the world.
    pub deck: Option<String>,
    pub asleep: bool,
    /// Relative to the moving deck, once settled.
    pub max_speed: Option<f64>,
    /// Lowest position of its centre in the deck's own space, from the start. Shows whether it fell through or off.
    pub lowest: f64,
    /// Furthest from where it was once settled, in the deck's own space.
    pub max_slide_m: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ContactReport {
    /// At any time, where a prop moves across its deck faster than 0.1 m/s.
    pub moving: Depths,
    /// Everything once settled, moving or not.
    pub settled: Depths,
    /// Longest time any pair stayed more than 20 mm deep.
    pub longest_over_20mm_s: f64,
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
    pub fired: usize,
    /// Hit within 10 cm of the expected point. Which part of the object that is (a plank, or the hull
    /// beside it) shows only in the points, so a gate about one part must check those too.
    pub on_target: usize,
    pub max_error_m: Option<f64>,
    pub shots: Vec<ShotReport>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShotReport {
    pub projectile: u64,
    pub fired_at: f64,
    /// Where its path under gravity alone meets something. Points are in that object's own space.
    pub expected: Option<(String, [f64; 3])>,
    pub hit: Option<(String, [f64; 3])>,
    /// Distance between the two, if they are on the same object.
    pub error_m: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CharacterReport {
    pub name: String,
    pub deck: Option<String>,
    /// Lowest position of the feet in the deck's own space, from the start.
    pub lowest: f64,
    /// Worst movement across the deck in any 30 s of standing still, once settled.
    pub standing_drift_m: Option<f64>,
    /// The longest standing time that covers, up to 30 s.
    pub standing_s: f64,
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
    let steps = (seconds / DT).round().max(1.0) as u64;
    let mut recorder = Recorder::new(sim);
    let (mut total, mut max) = (Duration::ZERO, Duration::ZERO);
    for _ in 0..steps {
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
    ticks: u64,
    floats: Vec<FloatTrack>,
    props: Vec<PropTrack>,
    characters: Vec<CharacterTrack>,
    moving: Vec<f64>,
    settled: Vec<f64>,
    /// Steps in a row that a pair has been too deep.
    deep: BTreeMap<(BodyId, BodyId), u64>,
    longest_deep: u64,
}

struct FloatTrack {
    object: usize,
    calm: Option<f64>,
    sum: f64,
    samples: u64,
    max_error: f64,
    max_heel: f64,
}

struct PropTrack {
    object: usize,
    deck: Option<usize>,
    lowest: f64,
    /// Across the deck, after the last step.
    speed: f64,
    /// The faster of before and after the last step: a crate that lands was moving when it hit.
    step_speed: f64,
    max_speed: f64,
    settled_at: Option<DVec3>,
    max_slide: f64,
}

struct CharacterTrack {
    deck: Option<usize>,
    lowest: f64,
    airborne: u64,
    stopped: u64,
    standing: VecDeque<DVec3>,
    longest: usize,
    drift: f64,
}

impl Recorder {
    pub fn new<P: PhysicsApi + Default>(sim: &Runner<P>) -> Self {
        let scenario = sim.scenario();
        let floats = sim.floats().iter().enumerate().filter_map(|(object, float)| {
            let calm = calm_height(float.as_ref()?, scenario.objects[object].body.mass);
            Some(FloatTrack { object, calm, sum: 0.0, samples: 0, max_error: 0.0, max_heel: 0.0 })
        });
        let props = scenario.objects.iter().enumerate().filter(|(_, o)| o.body.layer == Layer::Prop).map(|(i, o)| {
            let deck = deck_below(sim, o.body.pose.position);
            let lowest = in_deck(sim, deck, o.body.pose.position).y;
            PropTrack {
                object: i,
                deck,
                lowest,
                speed: 0.0,
                step_speed: 0.0,
                max_speed: 0.0,
                settled_at: None,
                max_slide: 0.0,
            }
        });
        let characters = scenario.characters.iter().map(|c| {
            let deck = deck_below(sim, c.value.position);
            let lowest = in_deck(sim, deck, c.value.position).y;
            let standing = VecDeque::new();
            CharacterTrack { deck, lowest, airborne: 0, stopped: 0, standing, longest: 0, drift: 0.0 }
        });
        Self {
            hash: DefaultHasher::new(),
            ticks: 0,
            floats: floats.collect(),
            props: props.collect(),
            characters: characters.collect(),
            moving: Vec::new(),
            settled: Vec::new(),
            deep: BTreeMap::new(),
            longest_deep: 0,
        }
    }

    pub fn observe<P: PhysicsApi + Default>(&mut self, sim: &Runner<P>) -> Result<(), SimError> {
        self.ticks += 1;
        let settled = sim.tick() >= SETTLED;
        self.hash_frame(sim.frame());

        for track in self.floats.iter_mut().filter(|_| settled) {
            let pose = sim.frame().objects[track.object].value;
            track.sum += pose.position.y;
            track.samples += 1;
            track.max_error = track.max_error.max((pose.position.y - track.calm.unwrap_or(0.0)).abs());
            track.max_heel = track.max_heel.max(heel_deg(&pose));
        }

        for track in &mut self.props {
            let prop = sim.physics().body(sim.bodies()[track.object])?;
            let local = in_deck(sim, track.deck, prop.pose.position);
            track.lowest = track.lowest.min(local.y);
            let deck_velocity = match track.deck {
                Some(deck) => {
                    let deck = sim.physics().body(sim.bodies()[deck])?;
                    deck.motion.at(prop.center_of_mass, deck.center_of_mass)
                }
                None => DVec3::ZERO,
            };
            let speed = (prop.motion.linear - deck_velocity).length();
            track.step_speed = speed.max(std::mem::replace(&mut track.speed, speed));
            if settled {
                track.max_speed = track.max_speed.max(speed);
                let start = *track.settled_at.get_or_insert(local);
                track.max_slide = track.max_slide.max(local.distance(start));
            }
        }

        self.observe_contacts(sim, settled);

        for (i, track) in self.characters.iter_mut().enumerate() {
            let state = sim.physics().character(sim.characters()[i])?;
            let input = sim.inputs()[i];
            let local = in_deck(sim, track.deck, state.position);
            track.lowest = track.lowest.min(local.y);
            track.airborne += u64::from(!state.grounded);
            if input.walk != DVec3::ZERO || input.jump || !settled {
                track.stopped = 0;
                track.standing.clear();
                continue;
            }
            track.stopped += 1;
            if track.stopped <= STOPPING {
                continue;
            }
            let here = DVec3::new(local.x, 0.0, local.z);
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
            Some(sim.scenario().objects[object].body.layer)
        };
        let mut pairs: BTreeMap<(BodyId, BodyId), f64> = BTreeMap::new();
        for contact in sim.physics().contacts() {
            // Fired balls aren't scenario objects, so they have no layer here.
            let (Some(a), Some(b)) = (layer(contact.a), layer(contact.b)) else { continue };
            // A negative depth is a gap that is about to close. Counting those would flatter the percentiles.
            if (a == Layer::Prop || b == Layer::Prop) && contact.depth >= 0.0 {
                let depth = pairs.entry((contact.a.min(contact.b), contact.a.max(contact.b))).or_insert(0.0);
                *depth = depth.max(contact.depth);
            }
        }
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
        let deck_name = |deck: Option<usize>| deck.map(|i| objects[i].name.clone());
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
                final_heel_deg: heel_deg(&sim.frame().objects[t.object].value),
            }
        });
        let mut props = Vec::new();
        for t in &self.props {
            props.push(PropReport {
                name: objects[t.object].name.clone(),
                deck: deck_name(t.deck),
                asleep: sim.physics().body(sim.bodies()[t.object])?.asleep,
                max_speed: t.settled_at.map(|_| t.max_speed),
                lowest: t.lowest,
                max_slide_m: t.settled_at.map(|_| t.max_slide),
            });
        }
        let characters = self.characters.iter().zip(&sim.scenario().characters).map(|(t, c)| CharacterReport {
            name: c.name.clone(),
            deck: deck_name(t.deck),
            lowest: t.lowest,
            standing_drift_m: (t.longest > 0).then_some(t.drift),
            standing_s: t.longest as f64 * DT,
            not_grounded: t.airborne as f64 / self.ticks.max(1) as f64,
        });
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
                longest_over_20mm_s: self.longest_deep as f64 * DT,
            },
            shots: shots(sim.scenario(), sim.flights()),
            characters: characters.collect(),
        })
    }
}

fn shots(scenario: &Scenario, flights: &[Flight]) -> ShotsReport {
    let place = |t: &Option<Target>| t.as_ref().map(|t| (t.object.clone(), t.local.to_array()));
    let shots: Vec<ShotReport> = flights
        .iter()
        .enumerate()
        .map(|(i, flight)| ShotReport {
            projectile: i as u64,
            fired_at: flight.tick as f64 * DT,
            expected: place(&flight.expected),
            hit: place(&flight.hit),
            error_m: match (&flight.expected, &flight.hit) {
                (Some(a), Some(b)) if a.object == b.object => Some(a.local.distance(b.local)),
                _ => None,
            },
        })
        .collect();
    ShotsReport {
        planned: scenario.events.iter().filter(|e| !matches!(e, Event::Walk { .. })).count(),
        fired: shots.len(),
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

/// Degrees between the object's own up and the world's.
fn heel_deg(pose: &Pose) -> f64 {
    (pose.rotation * DVec3::Y).angle_between(DVec3::Y).to_degrees()
}

/// What someone or something at `position` stands on: the first hull or piece of world below, looking
/// through crates. If there is none, the one whose origin is nearest.
fn deck_below<P: PhysicsApi + Default>(sim: &Runner<P>, position: DVec3) -> Option<usize> {
    let objects = &sim.scenario().objects;
    let is_deck = |i: usize| matches!(objects[i].body.layer, Layer::Hull | Layer::World);
    let others: Vec<BodyId> = (0..objects.len()).filter(|i| !is_deck(*i)).map(|i| sim.bodies()[i]).collect();
    // From slightly above, because feet may start a hair inside the deck.
    let (from, to) = (position + DVec3::Y * 0.1, position - DVec3::Y * 20.0);
    if let Some(hit) = sim.physics().cast_ray(from, to, &others) {
        return sim.bodies().iter().position(|id| *id == hit.body);
    }
    let distance = |i: &usize| objects[*i].body.pose.position.distance_squared(position);
    let nearest = |layer: Layer| {
        let decks = (0..objects.len()).filter(|i| objects[*i].body.layer == layer);
        decks.min_by(|a, b| distance(a).total_cmp(&distance(b)))
    };
    nearest(Layer::Hull).or_else(|| nearest(Layer::World))
}

fn in_deck<P: PhysicsApi + Default>(sim: &Runner<P>, deck: Option<usize>, world: DVec3) -> DVec3 {
    deck.map_or(world, |deck| sim.frame().objects[deck].value.point_to_local(world))
}

/// Height of the origin when an upright object rests in calm water at height 0.
fn calm_height(float: &HullFloat, mass: f64) -> Option<f64> {
    let lifted = |y: f64| -> f64 {
        let depth = |c: &FloatColumn| (-(y + c.bottom.y)).clamp(0.0, c.height);
        float.columns.iter().map(|c| WATER_DENSITY * c.area * depth(c)).sum()
    };
    // Between just touching the water and completely under it, less water is moved the higher it sits.
    let mut high = float.columns.iter().map(|c| -c.bottom.y).reduce(f64::max)?;
    let mut low = float.columns.iter().map(|c| -c.bottom.y - c.height).reduce(f64::min)?;
    if lifted(low) < mass {
        return None;
    }
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        *if lifted(middle) > mass { &mut low } else { &mut high } = middle;
    }
    Some((low + high) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calm_height_matches_the_test_hull() {
        // 56 x 14 x 9 m and 3,500 t floats 4.36 m deep.
        let column = FloatColumn { bottom: DVec3::new(0.0, -9.0, 0.0), height: 9.0, area: 56.0 * 14.0 / 4.0 };
        let mut float = HullFloat { columns: vec![column; 4], drag_vertical: 1.0, drag_horizontal: 1.0 };
        assert!((calm_height(&float, 3.5e6).unwrap() - 4.645).abs() < 0.001);
        float.columns.truncate(1);
        assert_eq!(calm_height(&float, 3.5e6), None);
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
