//! Water that came aboard: it runs to the low side as the ship rolls, stands against what is in its way, parts around
//! it, and leaves through the scuppers.
//!
//! It is worked out on the squares of the map in `aboard.rs`, with the height each has, as rivers over flat land are
//! ("local inertial" flood model: Bates, Horritt and Fewtrell 2010, A simple inertial formulation of the shallow water
//! equations). That needs a memory, but the same moment has to look the same however one got there. So each run begins
//! dry at a round time, and is shown only once so much has drained since that it no longer matters what was there
//! before. Runs overlap, and one fades into the next.

use super::aboard::{ACROSS, ALONG, DRY, NO_FLOOR, SQUARES};
use crate::play::{TRAIL_STEP, TrailPoint};
use bevy::math::{DVec2, DVec3, Vec2};
use eng_core::GRAVITY;

/// Seconds of one step.
const STEP: f64 = 1.0 / 30.0;
/// A run begins this often, is first shown so long after it began, and fades into the next in so long, seconds. All
/// together it has to be less than how long blows are remembered.
const EVERY: f64 = 5.0;
const HIDDEN: f64 = 24.0;
const FADES: f64 = 4.0;
/// How soon planks and what stands on them slow running water down, for each second.
pub const DRAG: f64 = 1.3;
/// Seconds in which water falls on board.
const FALLS: f64 = 0.4;
/// Metres of water that a scupper takes in each second for each metre that stands before it.
const TAKES: f32 = 1.4;
/// What runs through the seams, metres in a second, and what part of all goes through the gun ports and over the side.
const SEEPS: f32 = 0.002;
const LOSES: f32 = 0.09;
/// It never stands deeper than the rail is high.
const DEEPEST: f32 = 0.7;
/// Shallower than this it is only wet, metres.
const WET: f32 = 0.004;
/// Seconds until most of the foam is gone from water that has come to rest.
const CLEARS: f32 = 1.1;
/// Water that runs faster than this goes on foaming, m/s.
const FOAMS: f32 = 1.3;
/// Steps between two states that are kept to go back to. Hits of the last half second can still change a little.
const KEPT: u32 = 30;
/// Higher than the deck around it by this, it is something that stands there, metres.
const STANDS: f32 = 0.2;

/// What water runs over.
#[derive(Clone, Debug, PartialEq)]
pub struct Basin {
    /// Of one square.
    size: Vec2,
    /// How high the planks are. Under what stands there, as high as beside it.
    pub floor: Vec<f32>,
    /// Where water can be: not in a gun or a mast, nor beside the ship.
    open: Vec<bool>,
    /// The squares with a scupper.
    scuppers: Vec<bool>,
}

/// Water that comes aboard, in the ship's own space, seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pour {
    /// When the first of it lands.
    pub time: f64,
    pub middle: DVec2,
    pub half: DVec2,
    /// How deep it would stand in the middle if none ran off, metres.
    pub deep: f64,
    pub speed: DVec2,
    pub seed: f64,
}

/// The water on one ship's deck at one moment.
#[derive(Clone, Debug)]
struct State {
    steps: u32,
    depth: Vec<f32>,
    /// How much of the depth is foam, metres.
    foam: Vec<f32>,
    /// What runs to the next square across and along, for each metre of the edge between them, m²/s.
    across: Vec<f32>,
    along: Vec<f32>,
    /// From 1 for planks under water down to 0 when they are dry again.
    been: Vec<f32>,
    /// Those that have begun.
    pours: Vec<Pour>,
    dry: bool,
}

/// The same since a round time.
#[derive(Clone, Debug)]
struct Run {
    from: f64,
    now: State,
    /// One step before.
    before: State,
    kept: [Option<Box<State>>; 2],
}

/// For each square: how deep water stands there, metres, how much of it is foam and how wet the planks are, from 0 to 1,
/// and how fast it runs, m/s.
#[derive(Clone, Debug, PartialEq)]
pub struct Pools {
    pub depth: Vec<f32>,
    pub foam: Vec<f32>,
    pub wet: Vec<f32>,
    pub speed: Vec<Vec2>,
}

/// Which way is up as seen from on board. Trail points are known only once they have passed, so it follows half a second
/// behind her, but without jumps.
fn up(trail: &[TrailPoint], time: f64) -> DVec3 {
    let up = |point: &TrailPoint| point.pose.rotation.inverse() * DVec3::Y;
    match trail.iter().rposition(|point| point.time <= time) {
        None => trail.first().map_or(DVec3::Y, up),
        Some(0) => up(&trail[0]),
        Some(i) => {
            up(&trail[i - 1]).lerp(up(&trail[i]), ((time - trail[i].time) / TRAIL_STEP).clamp(0.0, 1.0)).normalize()
        }
    }
}

/// From 0 to 1, always the same for the same square and pour.
fn luck(i: usize, seed: f64) -> f64 {
    ((i as f64 * 12.9898 + seed * 78.233).sin() * 43758.5453).rem_euclid(1.0)
}

/// The square before and the square after `i`, if they are there. `next` is 1 across and `ACROSS` along her.
fn has(i: usize, next: usize) -> [bool; 2] {
    if next == 1 { [!i.is_multiple_of(ACROSS), i % ACROSS < ACROSS - 1] } else { [i >= ACROSS, i + ACROSS < SQUARES] }
}

impl State {
    fn dry() -> Self {
        let none = || vec![0.0; SQUARES];
        let (depth, foam, across, along, been) = (none(), none(), none(), none(), none());
        Self { steps: 0, depth, foam, across, along, been, pours: Vec::new(), dry: true }
    }

    /// `pours` in the order of their times.
    fn step(&mut self, deck: &Basin, from: f64, pours: &[Pour], trail: &[TrailPoint]) {
        let time = from + f64::from(self.steps) * STEP;
        self.steps += 1;
        let begun = pours.iter().take_while(|pour| pour.time <= time).count();
        self.pours.extend_from_slice(&pours[self.pours.len().min(begun)..begun]);
        let falls: Vec<Pour> = self.pours.iter().filter(|pour| time < pour.time + FALLS).copied().collect();
        if self.dry && falls.is_empty() {
            return;
        }
        for pour in &falls {
            self.pour(deck, pour);
        }
        let up = up(trail, time).as_vec3();
        self.run(deck, Vec2::new(up.x, up.z) / up.y.max(0.2));
        self.dry = self.depth.iter().chain(&self.been).all(|left| *left == 0.0);
    }

    fn pour(&mut self, deck: &Basin, pour: &Pour) {
        for i in (0..SQUARES).filter(|i| deck.open[*i]) {
            let off = ((deck.middle(i) - pour.middle) / pour.half).length_squared();
            if off >= 1.0 {
                continue;
            }
            // No sea is as smooth as that.
            let much = pour.deep * (1.0 - off) * (0.4 + 1.2 * luck(i, pour.seed));
            let more = (much * STEP / FALLS) as f32;
            self.depth[i] += more;
            self.foam[i] += more;
            // It goes on the way it came.
            self.across[i] += more * pour.speed.x as f32;
            self.along[i] += more * pour.speed.y as f32;
        }
    }

    /// `tilt` is how much higher the deck gets for each metre across and along her.
    fn run(&mut self, deck: &Basin, tilt: Vec2) {
        let step = STEP as f32;
        let slows = 1.0 / (1.0 + DRAG as f32 * step);
        let Vec2 { x: wide, y: long } = deck.size;
        for (runs, next, wide, rises) in [(&mut self.across, 1, wide, tilt.x), (&mut self.along, ACROSS, long, tilt.y)]
        {
            for (i, run) in runs.iter_mut().enumerate() {
                if !has(i, next)[1] || !deck.open[i] || !deck.open[i + next] {
                    *run = 0.0;
                    continue;
                }
                let floors = [deck.floor[i], deck.floor[i + next] + rises * wide];
                let tops = [floors[0] + self.depth[i], floors[1] + self.depth[i + next]];
                // Only what stands above both floors can run.
                let deep = tops[0].max(tops[1]) - floors[0].max(floors[1]);
                if deep <= 1e-4 {
                    *run = 0.0;
                    continue;
                }
                let faster = GRAVITY as f32 * deep * step * (tops[0] - tops[1]) / wide;
                *run = ((*run + faster) * slows).clamp(-4.0 * deep, 4.0 * deep);
            }
        }
        // No square can give more than it has. What each gives goes with its share of the foam.
        let (across, along) = (&self.across, &self.along);
        let gives = |runs: &[f32], next: usize, i: usize| {
            runs[i].max(0.0) + if has(i, next)[0] { (-runs[i - next]).max(0.0) } else { 0.0 }
        };
        let share: Vec<[f32; 2]> = (0..SQUARES)
            .map(|i| {
                let (depth, gives) =
                    (self.depth[i], step * (gives(across, 1, i) / wide + gives(along, ACROSS, i) / long));
                let part = if gives > depth { depth / gives } else { 1.0 };
                [part, part * (self.foam[i] / depth.max(1e-5)).min(1.0)]
            })
            .collect();
        for (runs, next, wide) in [(&mut self.across, 1, wide), (&mut self.along, ACROSS, long)] {
            for i in 0..SQUARES {
                if runs[i] == 0.0 {
                    continue;
                }
                let [part, foam] = share[if runs[i] > 0.0 { i } else { i + next }];
                let foam = runs[i] * foam * step / wide;
                runs[i] *= part;
                let moved = runs[i] * step / wide;
                self.depth[i] -= moved;
                self.depth[i + next] += moved;
                self.foam[i] -= foam;
                self.foam[i + next] += foam;
            }
        }
        for i in 0..SQUARES {
            let takes = if deck.scuppers[i] { TAKES } else { 0.0 };
            let depth = (self.depth[i] * (1.0 - (LOSES + takes) * step) - SEEPS * step).clamp(0.0, DEEPEST);
            let more = (self.speed(i).length() - FOAMS).max(0.0) * 1.5 * depth * step;
            self.depth[i] = depth;
            self.foam[i] = (self.foam[i] * (1.0 - step / CLEARS) + more).clamp(0.0, depth);
            let been = &mut self.been[i];
            *been = if depth > WET { *been + (1.0 - *been) * step / 0.3 } else { (*been - step / DRY as f32).max(0.0) };
        }
    }

    fn speed(&self, i: usize) -> Vec2 {
        let both = |runs: &[f32], next: usize| runs[i] + if has(i, next)[0] { runs[i - next] } else { 0.0 };
        (Vec2::new(both(&self.across, 1), both(&self.along, ACROSS)) / 2.0 / self.depth[i].max(0.02))
            .clamp_length_max(4.0)
    }

    fn shown(&self) -> Pools {
        let foam = self.foam.iter().zip(&self.depth).map(|(foam, depth)| foam / depth.max(0.01));
        let wet = self.been.iter().map(|been| 0.85 * been.powf(1.3));
        let speed = (0..SQUARES).map(|i| self.speed(i));
        Pools { depth: self.depth.clone(), foam: foam.collect(), wet: wet.collect(), speed: speed.collect() }
    }
}

impl Run {
    fn new(from: f64) -> Self {
        Self { from, now: State::dry(), before: State::dry(), kept: [None, None] }
    }

    fn time(&self) -> f64 {
        self.from + f64::from(self.now.steps) * STEP
    }

    /// Back to where all that had come aboard is still known the same way, and not past `now`.
    fn back(&mut self, pours: &[Pour], now: f64) {
        let from = self.from;
        let last = |state: &State| from + (f64::from(state.steps) - 1.0) * STEP;
        let holds = |state: &State| {
            let begun = pours.iter().take_while(|pour| pour.time <= last(state)).count();
            last(state) <= now && state.pours[..] == pours[..begun]
        };
        if holds(&self.now) {
            return;
        }
        self.now = (self.kept.iter().flatten().filter(|state| holds(state)))
            .max_by_key(|state| state.steps)
            .map_or_else(State::dry, |state| (**state).clone());
        let steps = self.now.steps;
        for kept in &mut self.kept {
            kept.take_if(|state| state.steps > steps);
        }
        // They differ again after the next step.
        self.before = self.now.clone();
    }

    /// To just past `now`, so that it lies between two steps. Says how many of the `most` steps are left.
    fn go(&mut self, deck: &Basin, pours: &[Pour], trail: &[TrailPoint], now: f64, mut most: usize) -> usize {
        while self.time() <= now && most > 0 {
            if self.now.steps.is_multiple_of(KEPT) {
                self.kept.swap(0, 1);
                self.kept[1] = Some(Box::new(self.now.clone()));
            }
            std::mem::swap(&mut self.now, &mut self.before);
            self.now.clone_from(&self.before);
            self.now.step(deck, self.from, pours, trail);
            most -= 1;
        }
        most
    }

    fn shown(&self, now: f64) -> Option<Pools> {
        if self.time() <= now || self.now.dry && self.before.dry {
            return None;
        }
        let mut pools = self.before.shown();
        pools.mix(&self.now.shown(), (1.0 - (self.time() - now) / STEP) as f32);
        Some(pools)
    }
}

impl Basin {
    /// `size` is that of a square. `found` says how high her deck is, and `walls` how long upright things are a little above
    /// it, in metres for each square.
    pub fn new(size: Vec2, found: &[f32], walls: &[f32], scuppers: impl Iterator<Item = [usize; 2]>) -> Self {
        // What is higher than most squares around it isn't the deck.
        let around: Vec<f32> = (0..SQUARES)
            .map(|i| {
                let (x, z) = (i % ACROSS, i / ACROSS);
                let rows = z.saturating_sub(2)..=(z + 2).min(ALONG - 1);
                let near = rows.flat_map(|z| (x.saturating_sub(2)..=(x + 2).min(ACROSS - 1)).map(move |x| (x, z)));
                let mut near: Vec<f32> =
                    near.map(|(x, z)| found[z * ACROSS + x]).filter(|floor| *floor < NO_FLOOR).collect();
                near.sort_by(f32::total_cmp);
                near.get(near.len() / 2).copied().unwrap_or(NO_FLOOR)
            })
            .collect();
        let known = |i: usize| found[i] < NO_FLOOR;
        let stands = |i: usize| found[i] > around[i] + STANDS || walls[i] > 0.35 * size.min_element();
        let open: Vec<bool> = (0..SQUARES).map(|i| known(i) && !stands(i)).collect();
        let floor = (0..SQUARES).map(|i| if known(i) && !open[i] { found[i].min(around[i]) } else { found[i] });
        let mut deck = Self { size, floor: floor.collect(), scuppers: vec![false; SQUARES], open };
        for [x, z] in scuppers {
            if let Some(i) = deck.nearest([x, z]) {
                deck.scuppers[i] = true;
            }
        }
        deck
    }

    /// The square in the same row nearest to this one that can have water in it.
    fn nearest(&self, [x, z]: [usize; 2]) -> Option<usize> {
        (0..ACROSS).filter(|x| self.open[z * ACROSS + x]).min_by_key(|other| other.abs_diff(x)).map(|x| z * ACROSS + x)
    }

    /// From the middle of the ship, seen from above.
    fn middle(&self, i: usize) -> DVec2 {
        let from_low = DVec2::new((i % ACROSS) as f64, (i / ACROSS) as f64) + 0.5;
        (from_low - DVec2::new(ACROSS as f64, ALONG as f64) / 2.0) * self.size.as_dvec2()
    }
}

/// All runs for one ship that matter now or soon, oldest first.
#[derive(Clone, Debug, Default)]
pub struct Runs(Vec<Run>);

impl Runs {
    /// What stands on her deck at `now`, or nothing if she is dry. `pours` count from the middle of the ship. At most
    /// `most` steps are worked out: after a jump a window fills in over a few pictures.
    pub fn at(
        &mut self,
        deck: &Basin,
        mut pours: Vec<Pour>,
        trail: &[TrailPoint],
        now: f64,
        mut most: usize,
    ) -> Option<Pools> {
        pours.sort_by(|a, b| a.time.total_cmp(&b.time).then(a.middle.y.total_cmp(&b.middle.y)));
        let newest = ((now - HIDDEN) / EVERY).floor() as i64;
        let fades = 1.0 - ((now - HIDDEN - newest as f64 * EVERY) / FADES) as f32;
        let last = (now / EVERY).floor() as i64;
        let mut old = std::mem::take(&mut self.0);
        for from in (newest - 1..=last).map(|n| n as f64 * EVERY) {
            let since = &pours[pours.partition_point(|pour| pour.time < from)..];
            let at = old.iter().position(|run| run.from == from);
            let mut run = at.map_or_else(|| Run::new(from), |at| old.swap_remove(at));
            run.back(since, now);
            most = run.go(deck, since, trail, now, most);
            self.0.push(run);
        }
        // The one that has run longest, and the one before while that fades out.
        let new = self.0[1].shown(now);
        let old = if fades > 0.0 { self.0[0].shown(now) } else { None };
        if new.is_none() && old.is_none() {
            return None;
        }
        let mut pools = new.unwrap_or_else(|| State::dry().shown());
        if fades > 0.0 {
            pools.mix(&old.unwrap_or_else(|| State::dry().shown()), fades);
        }
        pools.fill(deck);
        Some(pools)
    }
}

impl Pools {
    fn mix(&mut self, other: &Self, part: f32) {
        for (all, others) in
            [(&mut self.depth, &other.depth), (&mut self.foam, &other.foam), (&mut self.wet, &other.wet)]
        {
            all.iter_mut().zip(others).for_each(|(a, b)| *a += (b - *a) * part);
        }
        self.speed.iter_mut().zip(&other.speed).for_each(|(a, b)| *a = a.lerp(*b, part));
    }

    /// Water reaches as far as what stands in it. The shader blends squares, so those get what is beside them.
    fn fill(&mut self, deck: &Basin) {
        for i in (0..SQUARES).filter(|i| !deck.open[*i]) {
            let (x, z) = (i % ACROSS, i / ACROSS);
            let rows = z.saturating_sub(1)..=(z + 1).min(ALONG - 1);
            let near = rows.flat_map(|z| (x.saturating_sub(1)..=(x + 1).min(ACROSS - 1)).map(move |x| z * ACROSS + x));
            let (mut all, mut sums, mut speed) = (0.0, [0.0; 3], Vec2::ZERO);
            for j in near.filter(|j| deck.open[*j]) {
                all += 1.0;
                sums = [sums[0] + self.depth[j], sums[1] + self.foam[j], sums[2] + self.wet[j]];
                speed += self.speed[j];
            }
            if all > 0.0 {
                [self.depth[i], self.foam[i], self.wet[i]] = sums.map(|sum| sum / all);
                self.speed[i] = speed / all;
            }
        }
    }

    /// Of the water beside a square, metres.
    pub fn beside(&self, deck: &Basin, at: [usize; 2]) -> f32 {
        deck.nearest(at).map_or(0.0, |i| self.depth[i])
    }

    /// The middle of the planks it has wetted, from the middle of the ship, and how far they reach.
    pub fn most(&self, deck: &Basin) -> Option<[DVec2; 2]> {
        let wet = || self.wet.iter().enumerate().filter(|(_, wet)| **wet > 0.3).map(|(i, wet)| (i, f64::from(*wet)));
        let all: f64 = wet().map(|(_, wet)| wet).sum();
        let mean = |of: &dyn Fn(DVec2) -> DVec2| wet().map(|(i, wet)| of(deck.middle(i)) * wet).sum::<DVec2>() / all;
        let middle = mean(&|at| at);
        let reach = mean(&|at| (at - middle) * (at - middle));
        (all > 0.0).then(|| [middle, DVec2::new(reach.x.sqrt(), reach.y.sqrt()) * 1.7])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::{DQuat, Pose};

    const SIZE: Vec2 = Vec2::new(0.4, 0.4);

    fn deck(stands: impl Fn(usize, usize) -> bool) -> Basin {
        let found: Vec<f32> = (0..SQUARES).map(|i| if stands(i % ACROSS, i / ACROSS) { 2.0 } else { 1.0 }).collect();
        Basin::new(SIZE, &found, &[0.0; SQUARES], std::iter::empty())
    }

    /// She leans to starboard by `lean`.
    fn trail(lean: impl Fn(f64) -> f64) -> Vec<TrailPoint> {
        let point = |time: f64| {
            let pose = Pose { rotation: DQuat::from_rotation_z(-lean(time)), ..Pose::IDENTITY };
            TrailPoint { time, pose, sailed: 0.0 }
        };
        (0..200).map(|i| point(0.5 * f64::from(i))).collect()
    }

    fn pour(time: f64) -> Pour {
        let speed = DVec2::new(-2.5, 0.0);
        Pour { time, middle: DVec2::new(1.5, 0.0), half: DVec2::new(1.5, 2.0), deep: 0.3, speed, seed: 3.0 }
    }

    fn at(deck: &Basin, pours: &[Pour], trail: &[TrailPoint], now: f64) -> Option<Pools> {
        Runs::default().at(deck, pours.to_vec(), trail, now, usize::MAX)
    }

    fn sum(pools: &Pools, wanted: impl Fn(usize, usize) -> bool) -> f32 {
        (0..SQUARES).filter(|i| wanted(i % ACROSS, i / ACROSS)).map(|i| pools.depth[i]).sum()
    }

    #[test]
    fn it_runs_to_the_low_side_stands_there_and_drains() {
        let deck = deck(|_, _| false);
        let side = |lean: f64, now: f64| {
            let pools = at(&deck, &[pour(40.0)], &trail(|_| lean), now).unwrap();
            [sum(&pools, |x, _| x >= ACROSS / 2), sum(&pools, |x, _| x < ACROSS / 2)]
        };
        let ([starboard, little], [none, port]) = (side(0.2, 45.0), side(-0.2, 45.0));
        assert!(starboard > 10.0 * little && port > 10.0 * none, "{starboard} {little} {none} {port}");
        assert!(side(0.2, 60.0)[0] < 0.3 * starboard);
        assert_eq!(at(&deck, &[pour(40.0)], &trail(|_| 0.2), 39.9), None, "not yet");
        assert_eq!(at(&deck, &[pour(40.0)], &trail(|_| 0.2), 95.0), None, "dry again");
        // Scuppers take most of it sooner.
        let holes = (0..ALONG).step_by(6).map(|z| [ACROSS - 1, z]);
        let drained = Basin::new(SIZE, &[1.0; SQUARES], &[0.0; SQUARES], holes);
        let left = |deck: &Basin| sum(&at(deck, &[pour(40.0)], &trail(|_| 0.2), 50.0).unwrap(), |_, _| true);
        assert!(left(&drained) < 0.7 * left(&deck), "{} {}", left(&drained), left(&deck));
    }

    #[test]
    fn none_is_made_or_lost_but_what_drains() {
        let deck = deck(|x, z| x == 6 && z == 30);
        let mut state = State::dry();
        for i in (0..SQUARES).filter(|i| deck.open[*i]) {
            state.depth[i] = 0.2 * luck(i, 1.0) as f32;
        }
        let all = |state: &State| state.depth.iter().sum::<f32>();
        let before = all(&state);
        state.run(&deck, Vec2::new(0.2, -0.1));
        let drains = (LOSES * before + SEEPS * SQUARES as f32) * STEP as f32;
        assert!((before - all(&state) - drains).abs() < 0.01 * drains + 1e-3, "{before} {} {drains}", all(&state));
        assert!((0..SQUARES).all(|i| deck.open[i] || state.depth[i] == 0.0));
    }

    #[test]
    fn it_parts_around_what_stands_there() {
        let block = |x: usize, z: usize| (6..8).contains(&x) && (31..33).contains(&z);
        let (deck, clear) = (deck(block), deck(|_, _| false));
        assert!((0..SQUARES).all(|i| deck.open[i] != block(i % ACROSS, i / ACROSS) && deck.floor[i] == 1.0));
        // From starboard past it to port, while it is still on its way.
        let behind = |deck: &Basin| {
            let pools = at(deck, &[pour(40.0)], &trail(|_| -0.15), 41.2).unwrap();
            sum(&pools, |x, z| (4..6).contains(&x) && (31..33).contains(&z))
        };
        assert!(behind(&deck) < 0.7 * behind(&clear), "{} {}", behind(&deck), behind(&clear));
    }

    #[test]
    fn a_moment_looks_the_same_however_one_got_there_and_nothing_jumps() {
        let (deck, trail) = (deck(|x, z| x == 5 && z % 8 == 0), trail(|time| 0.2 * (time * 0.7).sin()));
        let pours: Vec<Pour> = [21.0, 33.3, 36.0, 47.2, 47.6].map(pour).to_vec();
        let mut runs = Runs::default();
        let mut before: Option<Pools> = None;
        for i in 0..900 {
            let now = 36.5 + f64::from(i) / 60.0;
            // A hit is known only once it was seen, and sometimes was a little different after all.
            let mut known: Vec<Pour> = pours.iter().filter(|pour| pour.time + 0.2 < now).copied().collect();
            if let Some(pour) = known.last_mut().filter(|pour| now < pour.time + 0.5) {
                pour.deep = 0.2;
            }
            let pools = runs.at(&deck, known, &trail, now, usize::MAX);
            if i % 150 == 149 {
                assert_eq!(pools, at(&deck, &pours, &trail, now), "{now}");
            }
            if let (Some(a), Some(b)) = (&before, &pools)
                && !(47.0..48.5).contains(&now)
            {
                let most = a.depth.iter().zip(&b.depth).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                assert!(most < 0.03, "{most} at {now}");
            }
            before = pools;
        }
    }

    #[test]
    fn foam_comes_with_the_sea_and_is_soon_gone() {
        let deck = deck(|_, _| false);
        let foam = |now: f64| {
            let pools = at(&deck, &[pour(40.0)], &trail(|_| 0.05), now).unwrap();
            let all = pools.foam.iter().zip(&pools.depth).map(|(foam, depth)| foam * depth).sum::<f32>();
            all / pools.depth.iter().sum::<f32>()
        };
        assert!(foam(40.5) > 0.6 && foam(45.0) < 0.1, "{} {}", foam(40.5), foam(45.0));
    }

    #[test]
    fn a_window_catches_up_over_a_few_pictures() {
        let (deck, trail) = (deck(|_, _| false), trail(|_| 0.1));
        let mut runs = Runs::default();
        let seen = (0..60).map(|i| runs.at(&deck, vec![pour(38.0)], &trail, 42.0 + f64::from(i) / 60.0, 200).is_some());
        let seen: Vec<bool> = seen.collect();
        assert!(!seen[0] && seen[30..].iter().all(|seen| *seen), "{seen:?}");
    }
}
