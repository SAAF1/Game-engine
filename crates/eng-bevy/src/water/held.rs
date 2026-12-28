//! The loose water that hulls carry: [`eng_ocean::basin`] stepped beside the simulation, in its fixed steps.
//!
//! It feels every move of the hull. The sea comes in and goes out through the openings that `floors.rs` found, by how high
//! it really stands there. Waves that burst against the hull and come over the rail from below land on it, and so does what
//! others put into [`Poured`]. Nothing else adds any or takes any away.
//!
//! A moment after a jump in time is reached by playing the steps that lie between.

use super::{
    Prepared,
    aboard::{ACROSS, ALONG, DRY, SQUARES, Wetted},
    blows::{Beside, Blow, Blows, Known, Moments, Struck},
    falling::{Air, Around, Falling, Flung},
    floors::Shape,
    pools::{Pour, Poured},
    splash::NoSplashes,
};
use crate::{
    play::{FASTEST, Passed, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, to_render},
};
use bevy::{math::DVec2, platform::collections::HashMap, prelude::*};
use eng_core::{DT, DVec3, GRAVITY, Motion, Pose};
use eng_ocean::{
    basin::{Basin, Felt, Held, Holder, Outside, SOLID, Squares},
    lumps::Lump,
};
use std::{collections::VecDeque, sync::Arc};

/// Hulls further from the eye carry none, metres.
const NEAR: f32 = 300.0;
/// At most as many hulls carry water, the nearest ones.
const HULLS: usize = 4;
/// Steps after which the state is kept, so that going back a little is cheap, and how many of those are.
const KEEP: u32 = 30;
const KEPT: usize = 4;
/// Steps in one picture for each moment of the sea that a window may work out in it.
const STEPS: usize = 6;
/// What a jolt adds at most, m/s². A real one is over before any water has moved.
const JOLT: f64 = 40.0;
/// Seconds for which a wave presses on the side that it struck, and so throws up more and more slowly.
const PRESSES: f64 = 0.9;
/// How far below calm water the part of a wave reaches that is thrown up with its top, metres.
const BELOW: f64 = 0.4;
/// What part of the sea that comes in is white.
const WHITE: f64 = 0.55;
/// What planks take up and what goes through their seams, m/s. A layer as thin as a hand's skin is gone in seconds, and
/// no hair-thin rest stays on the floor.
const SEEPS: f64 = 3e-4;
/// Water deeper than this wets the floor, metres. How wet it is, is looked at every so many steps.
const WETS: f32 = 0.002;
const SOAKS: u32 = 6;
/// Seconds in which a stream out of a hole comes and goes.
const RUNS: f64 = 0.15;

/// The water in each hull, by its name. No entry, or one of no volume, means dry.
#[derive(Resource, Clone, Default)]
pub struct Loose(pub HashMap<String, Held>);

/// A stairway or an open hatch that loose water runs down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Down {
    /// Its middle, in the hull's own space, as high as the floor around it.
    pub at: Vec3,
    /// How much runs down it now, m³/s, and how much has since the hull was looked after, m³.
    pub flow: f64,
    pub volume: f64,
}

/// What ran below in each hull, by its name: one for each way down, always in the same order.
#[derive(Resource, Clone, Default)]
pub struct Below(pub HashMap<String, Vec<Down>>);

/// Where loose water has been in one hull, and what leaves it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ran {
    /// For each square of the map in `aboard.rs`: 1 under water, and less and less down to 0 once it has gone.
    pub wet: Vec<f32>,
    /// What runs out of each hole of the shape, m³/s.
    pub out: Vec<f64>,
}

/// The same for each hull, by its name. No entry means dry.
#[derive(Resource, Clone, Default)]
pub(super) struct Damp(pub HashMap<String, Ran>);

/// The water of one hull and all that is needed to go on.
pub(super) struct Hull {
    shape: Shape,
    /// For each opening the two pieces of the hull beside which the sea was looked at, and how much the second counts.
    beside: Vec<([usize; 2], f64)>,
    /// For each square of the basin the one that it lies in on the map in `aboard.rs`.
    coarse: Vec<usize>,
    now: State,
    kept: VecDeque<State>,
}

#[derive(Clone)]
struct State {
    basin: Basin,
    air: Air,
    held: Held,
    below: Vec<Down>,
    ran: Ran,
    /// When its last step was, or `None` if it has to begin.
    time: Option<f64>,
    steps: u32,
}

impl State {
    fn dry(shape: &Shape) -> Self {
        let mut basin = Basin::new(shape.squares, &shape.floor, shape.openings.clone());
        basin.soaks = SEEPS;
        Self {
            air: Air::new(&basin),
            basin,
            held: Held::dry(shape.squares, shape.floor.clone(), 0.0),
            below: shape.hatches.iter().map(|at| Down { at: *at, flow: 0.0, volume: 0.0 }).collect(),
            ran: Ran { wet: vec![0.0; SQUARES], out: vec![0.0; shape.holes.len()] },
            time: None,
            steps: 0,
        }
    }

    /// What the last step wetted, and what ran out in it.
    fn soak(&mut self, shape: &Shape, coarse: &[usize]) {
        let news = (1.0 - DT / RUNS).clamp(0.0, 1.0);
        self.ran.out.iter_mut().for_each(|out| *out = if *out > 1e-4 { *out * news } else { 0.0 });
        for (flow, hole) in self.basin.flows().iter().zip(&shape.hole) {
            if let Some(hole) = hole {
                self.ran.out[*hole] += (-flow).max(0.0) * (1.0 - news);
            }
        }
        if !self.steps.is_multiple_of(SOAKS) {
            return;
        }
        let dries = (f64::from(SOAKS) * DT / DRY) as f32;
        self.ran.wet.iter_mut().for_each(|wet| *wet = (*wet - dries).max(0.0));
        for (square, coarse) in self.held.steps[1].iter().zip(coarse) {
            if square.depth > WETS {
                self.ran.wet[*coarse] = 1.0;
            }
        }
    }
}

impl Hull {
    fn new(shape: Shape, known: &Known, [low, high]: [Vec3; 2]) -> Self {
        let beside = shape.openings.iter().map(|opening| {
            let [x, z] =
                shape.squares.middle(opening.square % shape.squares.count[0], opening.square / shape.squares.count[0]);
            let last = known.pieces.len() - 1;
            let stern = f64::from(z) > known.pieces[last].middle.z - 1.0;
            if stern && opening.out[1] > 0 {
                return ([last, last], 0.0);
            }
            let side = if opening.out[0] != 0 { f32::from(opening.out[0]) } else { x };
            let pieces = (0..last).filter(|i| known.pieces[*i].outward.x * f64::from(side) > 0.0);
            let off = |i: &usize| (known.pieces[*i].middle.z - f64::from(z)).abs();
            let mut pieces: Vec<usize> = pieces.collect();
            pieces.sort_by(|a, b| off(a).total_cmp(&off(b)));
            match pieces[..] {
                [first, second, ..] => {
                    let (a, b) = (known.pieces[first].middle.z, known.pieces[second].middle.z);
                    ([first, second], ((f64::from(z) - a) / (b - a)).clamp(0.0, 1.0))
                }
                _ => ([last, last], 0.0),
            }
        });
        let beside = beside.collect();
        let all = shape.squares.count;
        let coarse = (0..shape.squares.len()).map(|i| {
            let [x, z] = shape.squares.middle(i % all[0], i / all[0]);
            let part = [(x - low.x) / (high.x - low.x) * ACROSS as f32, (z - low.z) / (high.z - low.z) * ALONG as f32];
            (part[1].max(0.0) as usize).min(ALONG - 1) * ACROSS + (part[0].max(0.0) as usize).min(ACROSS - 1)
        });
        let coarse = coarse.collect();
        let now = State::dry(&shape);
        Self { shape, beside, coarse, now, kept: VecDeque::new() }
    }

    fn empty(&mut self) {
        self.now = State::dry(&self.shape);
        self.kept.clear();
    }

    /// Plays all steps up to the first one that isn't before `now`, at most so many. Returns whether it got there.
    fn play(
        &mut self,
        name: &str,
        path: &VecDeque<Arc<Passed>>,
        known: &Known,
        (pours, flung): (&[Pour], &[Lump]),
        wind: DVec2,
        now: f64,
        most: usize,
    ) -> bool {
        const ROUNDING: f64 = 1e-6;
        if self.now.time.is_some_and(|time| time > now + DT + ROUNDING) {
            // Back in time.
            while self.kept.back().is_some_and(|kept| kept.time.is_none_or(|time| time > now + ROUNDING)) {
                self.kept.pop_back();
            }
            match self.kept.back() {
                Some(kept) => self.now = kept.clone(),
                None => self.empty(),
            }
        }
        // What came aboard longer ago has run off again.
        let from = now - DRY;
        if self.now.time.is_none_or(|time| time < from || path.front().is_none_or(|first| first.time > time)) {
            self.empty();
        }
        let next = self.now.time.map_or(from, |time| time + ROUNDING);
        let first = path.partition_point(|step| step.time <= next).max(2);
        for (count, i) in (first..path.len()).enumerate() {
            if path[i - 1].time >= now - ROUNDING {
                break;
            }
            let steps = [&path[i - 2], &path[i - 1], &path[i]];
            let [Some(older), Some(before), Some(after)] = steps.map(|step| step.pose(name)) else {
                self.empty();
                continue;
            };
            let Some(sea) = known.sea(path[i].time) else { return false };
            if count >= most {
                return false;
            }
            let far = after.position.distance(before.position) > FASTEST * DT;
            if far {
                self.empty();
                self.now.time = Some(path[i].time);
                continue;
            }
            let [first, last] = [[&older, &before], [&before, &after]].map(|[a, b]| motion(a, b));
            let mut felt = Felt::between(after.rotation, &first, &last, DT);
            let still = Felt::still(after.rotation).pull;
            felt.pull = still + (felt.pull - still).clamp_length_max(JOLT);
            felt.turns_faster = felt.turns_faster.clamp_length_max(JOLT / 10.0);
            let state = &mut self.now;
            let time = path[i].time;
            let holder = Holder { pose: after, motion: last, wind: DVec3::new(wind.x, 0.0, wind.y) };
            let around = Around { holder, pieces: &known.pieces, sea: &sea };
            state.air.lands(&mut state.basin, &around, flung, time);
            for pour in pours {
                land(&mut state.basin, &self.shape, pour, time);
            }
            let outside = if sea.is_empty() {
                Vec::new()
            } else {
                let upright = (after.rotation * DVec3::Y).y.max(0.3);
                let openings = self.shape.openings.iter().zip(&self.shape.down).zip(&self.beside);
                let outside = openings.map(|((opening, down), ([a, b], part))| {
                    if down.is_some() {
                        return Outside::DRY;
                    }
                    let [x, z] = self.shape.squares.middle(
                        opening.square % self.shape.squares.count[0],
                        opening.square / self.shape.squares.count[0],
                    );
                    let sill = f64::from(opening.sill);
                    let place = after.point_to_world(DVec3::new(f64::from(x), sill, f64::from(z)));
                    let between = |what: fn(&Beside) -> f64| what(&sea[*a]) + (what(&sea[*b]) - what(&sea[*a])) * part;
                    let hole = opening.lid.is_finite();
                    let height = between(|sea| sea.height) + if hole { between(|sea| sea.presses) } else { 0.0 };
                    let over = height - place.y;
                    // Far below every opening. Most are, nearly always.
                    if over < -1.5 {
                        return Outside::DRY;
                    }
                    let speed = sea[*a].speed.lerp(sea[*b].speed, *part as f32).as_dvec3();
                    let hull = last.linear + last.angular.cross(place - after.position);
                    let speed = after.rotation.inverse() * (speed - hull);
                    Outside { level: sill + over / upright, speed: [speed.x, speed.z], foam: WHITE }
                });
                outside.collect()
            };
            state.basin.step(&felt, &outside, DT);
            state.air.falls(&state.basin, &around, &self.shape.hatches, time);
            state.basin.show(&mut state.held, time);
            state.below.iter_mut().for_each(|down| down.flow = 0.0);
            for (flow, down) in state.basin.flows().iter().zip(&self.shape.down) {
                if let Some(down) = down {
                    state.below[*down].flow -= flow;
                }
            }
            state.below.iter_mut().for_each(|down| down.volume += down.flow * DT);
            state.time = Some(time);
            state.steps += 1;
            state.soak(&self.shape, &self.coarse);
            if state.steps.is_multiple_of(KEEP) {
                self.kept.push_back(state.clone());
                if self.kept.len() > KEPT {
                    self.kept.pop_front();
                }
            }
        }
        true
    }
}

/// How something moved from one step to the next.
fn motion(before: &Pose, after: &Pose) -> Motion {
    let turned = after.rotation * before.rotation.inverse();
    let turned = if turned.w < 0.0 { -turned } else { turned };
    Motion { linear: (after.position - before.position) / DT, angular: turned.to_scaled_axis() / DT }
}

/// How much later than the first of it the last places get any, in parts of how long it lasts.
const LATEST: f64 = 0.5;

/// What of `pour` comes down in the step that ends at `time`.
fn land(basin: &mut Basin, shape: &Shape, pour: &Pour, time: f64) {
    let part = (time - pour.time) / pour.lasts;
    if !(0.0..1.0 + LATEST).contains(&part) {
        return;
    }
    let Squares { count, size, corner } = shape.squares;
    let middle = pour.middle + pour.moves * (time - pour.time);
    let corner = DVec2::new(f64::from(corner[0]), f64::from(corner[1]));
    let size = f64::from(size);
    let most = DVec2::new(count[0] as f64, count[1] as f64) - 1.0;
    let to = |at: DVec2| ((at - corner) / size).clamp(DVec2::ZERO, most).as_uvec2();
    let (first, last) = (to(middle - pour.half), to(middle + pour.half));
    let mut squares = Vec::new();
    for z in first.y..=last.y {
        for x in first.x..=last.x {
            let at = corner + (DVec2::new(f64::from(x), f64::from(z)) + 0.5) * size;
            let off = ((at - middle) / pour.half).length_squared();
            let square = shape.squares.index(x as usize, z as usize);
            if off < 1.0 && shape.floor[square] < SOLID {
                // No wave is even.
                let lumps = 1.0 + 0.5 * (at.x * 4.1 + pour.seed).sin() * (at.y * 2.7 - pour.seed * 1.7).sin();
                // The middle of it comes first, and nowhere along it at quite the same moment.
                let wave = 0.5 + 0.5 * ((at.x + at.y) * 1.9 + pour.seed * 0.7).sin();
                let part = part - LATEST * (0.6 * off + 0.4 * wave);
                let now =
                    if (0.0..1.0).contains(&part) { 12.0 * part * (1.0 - part).powi(2) * DT / pour.lasts } else { 0.0 };
                squares.push((square, (1.0 - off) * lumps, now));
            }
        }
    }
    let all: f64 = squares.iter().map(|(_, share, _)| share).sum();
    let volume = pour.deep * std::f64::consts::PI / 2.0 * pour.half.x * pour.half.y;
    for (square, share, now) in squares.into_iter().filter(|(.., now)| *now > 0.0) {
        basin.add(square, volume * now * share / all, [pour.speed.x, pour.speed.y], 0.9);
    }
}

/// What waves that burst against one hull throw over its rail.
fn all_thrown(blows: &[Blow], wind: DVec2) -> Vec<Pour> {
    let pours = blows.iter().filter_map(|blow| {
        // A wave that strikes the same place again while it still presses there has only sent up what came since.
        let before = blows.iter().filter(|other| other.at == blow.at && other.time < blow.time);
        let since = before.map(|other| blow.time - other.time).fold(PRESSES, f64::min);
        thrown(blow, since, wind)
    });
    pours.collect()
}

/// What one of them throws over the rail that presses for so many seconds. If the sea itself stands above that, it comes
/// in by itself.
fn thrown(blow: &Blow, presses: f64, wind: DVec2) -> Option<Pour> {
    let comes = blow.comes(wind).filter(|_| blow.over == 0.0)?;
    // What struck each metre of the side: as high as the sea stood there, as fast as they met, for as long as it presses.
    // It is thrown up more and more slowly, so this part is still fast enough for the rail.
    let rail = (2.0 * GRAVITY * (blow.rail - blow.heaps()).max(0.0)).sqrt();
    let struck = blow.force * (blow.high + BELOW).min(2.5) * presses;
    let clears = (1.0 - rail / blow.climbs().max(1e-3)).clamp(0.0, 1.0);
    // The rest falls back outside. However hard the blow, it is a sheet that goes up and not the whole wave.
    let much = struck * clears * comes.much;
    let most = comes.much * presses / PRESSES;
    let volume = much / (1.0 + much / most) * 2.0 * comes.half;
    let half = blow.faces.abs() * WIDE + blow.faces.yx().abs() * comes.half;
    Some(Pour {
        time: blow.time + comes.after + comes.flight,
        lasts: comes.lasts,
        middle: blow.edge() - blow.faces * comes.lands().max(1.2 * WIDE),
        moves: DVec2::ZERO,
        half,
        deep: volume / (std::f64::consts::PI / 2.0 * half.x * half.y),
        speed: -blow.faces * (comes.inward + 0.8),
        seed: blow.seed,
    })
}

/// Half as wide as the strip on which it lands, metres.
const WIDE: f64 = 0.7;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn carry(
    prepared: Res<Prepared>,
    data: Res<SceneData>,
    (frame, origin, trails): (Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    (struck, blows, poured, moments, off): (Res<Struck>, Res<Blows>, Res<Poured>, Res<Moments>, Res<NoSplashes>),
    camera: Query<&Transform, With<SceneCamera>>,
    mut wetted: ResMut<Wetted>,
    mut hulls: Local<HashMap<String, Hull>>,
    (flung, mut falling): (Res<Flung>, ResMut<Falling>),
    (mut loose, mut below, mut damp): (ResMut<Loose>, ResMut<Below>, ResMut<Damp>),
) {
    let Ok(eye) = camera.single() else { return };
    let now = frame.0.time;
    let wind = data.sea.as_ref().and_then(|sea| sea.wind.as_ref()).map_or(DVec2::ZERO, |wind| {
        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
        DVec2::new(sin, -cos) * wind.wind_speed_10m
    });
    let far = |name: &String| {
        let object = frame.0.objects.iter().find(|object| object.name == *name)?;
        Some(to_render(object.value.position, &origin).distance(eye.translation)).filter(|far| *far < NEAR)
    };
    let mut near: Vec<_> = (struck.0.keys().filter(|_| !off.0))
        .filter(|name| prepared.masks.contains_key(*name))
        .filter_map(|name| Some((far(name)?, name)))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
    near.truncate(HULLS);
    hulls.retain(|name, _| near.iter().any(|(_, near)| *near == name));
    loose.0.retain(|name, _| near.iter().any(|(_, near)| *near == name));
    below.0.retain(|name, _| near.iter().any(|(_, near)| *near == name));
    falling.0.retain(|name, _| near.iter().any(|(_, near)| *near == name));
    damp.0.retain(|name, _| near.iter().any(|(_, near)| *near == name));
    let most = moments.0.saturating_mul(STEPS);
    for (_, name) in near {
        let known = &struck.0[name];
        if known.pieces.is_empty() {
            continue;
        }
        let corners = prepared.floating.iter().find(|(floating, _)| floating == name).map(|(_, corners)| *corners);
        let (Some(corners), Some(sides)) = (corners, prepared.sides.get(name)) else { continue };
        wetted.shapes(name, &prepared.masks[name], sides[0].y, corners);
        let Some(shape) = wetted.shape(name) else { continue };
        if hulls.get(name).is_none_or(|hull| hull.shape != *shape) {
            hulls.insert(name.clone(), Hull::new(shape.clone(), known, corners));
        }
        let hull = hulls.get_mut(name).expect("just added");
        let own = blows.0.iter().filter(|(ship, _)| ship == name).flat_map(|(_, blows)| blows);
        let own: Vec<Blow> = own.copied().collect();
        let mut pours = all_thrown(&own, wind);
        pours.extend(poured.on(name, now));
        let flung =
            trails.2.0.back().and_then(|step| step.pose(name)).map(|pose| flung.near(pose.position, NEAR.into()));
        let flung = flung.unwrap_or_default();
        if hull.play(name, &trails.2.0, known, (&pours, &flung), wind, now, most) {
            if hull.now.air.lumps.flying().is_empty() {
                falling.0.remove(name);
            } else {
                falling.0.insert(name.clone(), hull.now.air.lumps.clone());
            }
            if hull.now.held.volume > 0.0 || loose.0.contains_key(name) {
                loose.0.insert(name.clone(), hull.now.held.clone());
                below.0.insert(name.clone(), hull.now.below.clone());
            }
            if hull.now.ran.wet.iter().any(|wet| *wet > 0.0) {
                damp.0.insert(name.clone(), hull.now.ran.clone());
            } else {
                damp.0.remove(name);
            }
        } else {
            loose.0.remove(name);
            falling.0.remove(name);
            damp.0.remove(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{blows::Piece, floors::tests::holder},
        *,
    };
    use crate::play::{TRAIL_STEP, TrailPoint};
    use eng_core::DQuat;
    use eng_ocean::{
        GerstnerOcean, SeaState, WaterSurface,
        lumps::{Cause, Form},
    };
    use eng_sim::Named;

    const HIGH: Vec3 = Vec3::new(3.0, 3.0, 5.0);
    const LOW: Vec3 = Vec3::new(-3.0, 0.0, -5.0);

    fn hull() -> (Hull, Known) {
        let piece = |x: f64| Piece::at(DVec3::X * 3.0 * x, DVec3::X * x);
        let mut known = Known::default();
        known.pieces = vec![piece(1.0), piece(-1.0), piece(1.0)];
        (Hull::new(holder(), &known, [LOW, HIGH]), known)
    }

    /// It rolls to one side and then the other in calm air.
    fn path(seconds: f64) -> VecDeque<Arc<Passed>> {
        let step = |i: usize| {
            let time = i as f64 * DT;
            let rotation = DQuat::from_rotation_z(0.2 * (time * 0.9).sin());
            let value = Pose { position: DVec3::Y * 20.0, rotation };
            Arc::new(Passed { time, poses: vec![Named { name: "a".into(), value }] })
        };
        (0..(seconds / DT) as usize).map(step).collect()
    }

    /// 2 m³ onto the middle of the side.
    fn pour(time: f64) -> Pour {
        let half = DVec2::new(1.0, 2.0);
        let deep = 2.0 / (std::f64::consts::PI / 2.0 * half.x * half.y);
        let (middle, speed) = (DVec2::new(-1.7, -1.0), DVec2::X);
        Pour { time, lasts: 0.8, middle, moves: DVec2::ZERO, half, deep, speed, seed: 3.0 }
    }

    #[test]
    fn what_anyone_pours_in_runs_about_goes_out_at_the_holes_and_is_gone() {
        let (mut hull, known) = hull();
        let (path, pours) = (path(110.0), [pour(2.0)]);
        let (mut most, mut wet, mut out) = (0.0_f64, 0, 0.0);
        for picture in 0..109 * 60 {
            let now = f64::from(picture) / 60.0;
            assert!(hull.play("a", &path, &known, (&pours, &[]), DVec2::ZERO, now, 10), "it keeps up");
            most = most.max(hull.now.held.volume);
            wet = wet.max(hull.now.ran.wet.iter().filter(|wet| **wet == 1.0).count());
            out += hull.now.ran.out.iter().sum::<f64>() * DT;
        }
        let book = hull.now.basin.book();
        // A little that falls down the hatch splashes on its frame and is back.
        let back = hull.now.air.lumps.account(Form::Basin).got;
        assert!((1.98..2.02).contains(&(book.came - back)) && back < 0.1 && most > 1.5, "{book:?} {back} {most}");
        assert!(wet > SQUARES / 3, "{wet} squares");
        let below: f64 = hull.now.below.iter().map(|down| down.volume).sum();
        // Nobody has to guess where it went.
        assert!(out > 0.3 && below > 0.1 && book.soaked < out + below, "{out} out, {below} below, {book:?}");
        assert!((below + out + book.soaked - book.came).abs() < 0.1, "{out} out, {below} below, {book:?}");
        assert_eq!((hull.now.held.volume, hull.now.ran.wet.iter().copied().fold(0.0, f32::max)), (0.0, 0.0));
    }

    /// The holder with its water line 0.9 m up, a metre below its floor and two below its edge, in a fresh breeze.
    /// `goes` is how it is moved at a time on top of what the waves do to it. For the last `calm`
    /// seconds no water touches it from outside. Calls `sees` ten times a second, last with how
    /// high the sea or its own lean can lift what is on the floor.
    fn at_sea([seconds, calm]: [f64; 2], goes: impl Fn(f64) -> (f64, DQuat), mut sees: impl FnMut(f64, &Hull, f64)) {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m2_fresh_wind.sea.ron")).unwrap();
        let wind = sea.wind.as_ref().unwrap();
        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
        let wind = DVec2::new(sin, -cos) * wind.wind_speed_10m;
        let ocean = GerstnerOcean::new(sea).unwrap();
        let line = 0.9;
        let piece = |x: f64, z: f64, out: DVec3, half: f64| {
            Piece::at(DVec3::new(x, line, z), out).of(half, f64::from(HIGH.y) - line)
        };
        let mut known = Known::default();
        for side in [1.0, -1.0] {
            known.pieces.extend([-2.5, 2.5].map(|z| piece(3.0 * side, z, DVec3::X * side, 2.5)));
            known.pieces.push(piece(0.0, 5.0 * side, DVec3::Z * side, 3.0));
        }
        let mut hull = Hull::new(holder(), &known, [LOW, HIGH]);
        // As the sea carries it, a little late.
        let pose = |time: f64| {
            let at = |x: f64, z: f64| ocean.sample(x, z, (time - 0.3).max(0.0)).height;
            let (left, right, ahead, behind) = (at(-2.0, 0.0), at(2.0, 0.0), at(0.0, -3.5), at(0.0, 3.5));
            let (heave, turned) = goes(time);
            let leans = DQuat::from_rotation_x(((ahead - behind) / 7.0).atan())
                * DQuat::from_rotation_z(((right - left) / 4.0).atan());
            let rotation = leans * turned;
            let position = DVec3::Y * ((left + right + ahead + behind) / 4.0 + heave) - rotation * DVec3::Y * line;
            Pose { position, rotation }
        };
        let step = |i: usize| {
            let time = i as f64 * DT;
            Arc::new(Passed { time, poses: vec![Named { name: "a".into(), value: pose(time) }] })
        };
        let path: VecDeque<_> = (0..((seconds + 1.0) / DT) as usize).map(step).collect();
        let every = (TRAIL_STEP / DT).round() as usize;
        let point = |step: &Arc<Passed>| TrailPoint { time: step.time, pose: step.poses[0].value, sailed: 0.0 };
        let trail: Vec<_> = path.iter().step_by(every).map(point).collect();
        for tenth in 10..(seconds * 10.0) as usize {
            let now = tenth as f64 / 10.0;
            let until = trail.partition_point(|point| point.time <= now);
            known.watch(&ocean, &trail[..until], now);
            if now > seconds - calm {
                known = Known::default();
            }
            let pours = all_thrown(&known.blows(now), wind);
            assert!(hull.play("a", &path, &known, (&pours, &[]), wind, now, usize::MAX), "at {now} s");
            let ground = (hull.shape.floor.iter()).filter(|floor| **floor < SOLID && **floor > 1.0);
            let sill = f64::from(ground.copied().fold(f32::INFINITY, f32::min));
            let corners = [(-3.0, -5.0), (3.0, -5.0), (-3.0, 5.0), (3.0, 5.0)];
            // How high the sea stands above its floor anywhere around it, with all that a wall can add to a crest.
            let pose = pose(now);
            let over = corners.map(|(x, z)| {
                let place = pose.point_to_world(DVec3::new(x, sill, z));
                let height = ocean.sample(place.x, place.z, now).height;
                height + height.max(0.0) - place.y
            });
            // Or how far what is in it can run down from one corner to another.
            let floor = corners.map(|(x, z)| pose.point_to_world(DVec3::new(x, sill, z)).y);
            let falls = floor.into_iter().fold(f64::MIN, f64::max) - floor.into_iter().fold(f64::MAX, f64::min);
            sees(now, &hull, over.into_iter().fold(falls, f64::max));
        }
    }

    #[test]
    fn a_breeze_leaves_it_nearly_dry_for_minutes() {
        let mut most = 0.0_f64;
        at_sea(
            [180.0, 0.0],
            |_| (0.0, DQuat::IDENTITY),
            |_, hull, _| {
                most = most.max(hull.now.held.volume);
            },
        );
        // 2 cm, if all of it lay evenly on its 60 m².
        assert!(most < 1.2, "{most} m³");
    }

    /// Bows that swing in step with the waves do dip, and take some over. That is a sheet at each blow, however hard, it
    /// is counted once, and it runs off again.
    #[test]
    fn plunging_into_a_breeze_it_ships_some_and_loses_it_again() {
        let ends = 60.0;
        let swings = |time: f64| {
            let part = ((ends - time) / 4.0).clamp(0.0, 1.0);
            let turn = std::f64::consts::TAU * time / 4.0;
            (0.5 * part * turn.sin(), DQuat::from_rotation_x(0.2 * part * (turn + 0.8).sin()))
        };
        let (mut most, mut highest, mut left, mut recent) = (0.0_f64, 0.0_f64, 0.0, VecDeque::from([0.0; 30]));
        at_sea([ends + 60.0, 60.0], swings, |now, hull, over| {
            recent.pop_front();
            recent.push_back(over);
            let book = hull.now.basin.book();
            let volume = hull.now.held.volume;
            assert!((book.came - book.left - volume).abs() < 0.01 * book.came.max(0.01), "{book:?}, {volume} at {now}");
            let deepest = hull.now.held.steps[1].iter().zip(&hull.shape.floor).filter(|(_, floor)| **floor > 1.0);
            let deepest = f64::from(deepest.map(|(square, _)| square.depth).fold(0.0, f32::max));
            let sea = recent.iter().copied().fold(0.0, f64::max);
            assert!(deepest < sea + 0.3, "{deepest} m deep, which nothing could lift more than {sea} m, at {now} s");
            (most, highest, left) = (most.max(volume), highest.max(deepest), volume);
        });
        println!("at most {most:.2} m³, {highest:.2} m deep, {left:.3} m³ a minute later");
        assert!((0.3..12.0).contains(&most), "{most} m³");
        // Under a centimetre, with only two small holes for the whole floor.
        assert!(left < 0.1 * most, "{left} of {most} m³ left");
    }

    /// One wave that is seen to strike three times within a second is still one wave.
    #[test]
    fn a_wave_is_counted_once() {
        let blow = |time: f64| Blow {
            time,
            place: DVec3::Y,
            outward: DVec2::X,
            half: 1.0,
            force: 4.5,
            slams: 0.0,
            velocity: DVec3::ZERO,
            rail: 1.5,
            seed: 3.0,
            at: DVec2::X,
            faces: DVec2::X,
            stood: 0.0,
            flares: 0.0,
            over: 0.0,
            high: 1.0,
        };
        let sum = |blows: &[Blow]| {
            let each = |pour: Pour| pour.deep * std::f64::consts::PI / 2.0 * pour.half.x * pour.half.y;
            all_thrown(blows, DVec2::ZERO).into_iter().map(each).sum::<f64>()
        };
        let (one, three) = (sum(&[blow(1.0)]), sum(&[blow(1.0), blow(1.3), blow(1.6)]));
        assert!(one > 0.3 && (1.3 * one..1.7 * one).contains(&three), "{one} and {three} m³");
        let apart = sum(&[blow(1.0), blow(5.0), Blow { at: DVec2::Y, ..blow(5.2) }]);
        assert!((apart - 3.0 * one).abs() < 1e-9, "other waves and other places count in full");
    }

    /// Water that is thrown from afar lands on the floor, runs about, and falls from there: in the end all of it is in the
    /// sea, below, or in the planks, and never was there more or less.
    #[test]
    fn what_flies_in_lands_runs_and_falls_out_again() {
        let (mut hull, known) = hull();
        let path = path(42.0);
        let throw = |n: u32| {
            let speed = DVec3::new(3.0, 6.0, 0.0);
            // Thrown so that it comes down 4 m lower, on the floor near the middle.
            let flies = (speed.y + (speed.y * speed.y + 2.0 * GRAVITY * 4.0).sqrt()) / GRAVITY;
            let place = DVec3::new(-3.0 * flies - 1.5, 26.0, f64::from(n % 5) - 3.5);
            Lump {
                born: 1.0 + 0.1 * f64::from(n),
                place,
                speed,
                spin: DVec3::ZERO,
                reach: DVec3::Z * 0.4,
                amount: 0.1,
                air: 0.02,
                spread: 0.2,
                wind: DVec3::ZERO,
                drag: 0.0,
                cause: Cause::Struck,
                seed: n,
            }
        };
        let flung: Vec<_> = (0..20).map(throw).collect();
        let (mut most, mut fell) = (0.0_f64, 0);
        for picture in 0..40 * 60 {
            let now = f64::from(picture) / 60.0;
            assert!(hull.play("a", &path, &known, (&[], &flung), DVec2::ZERO, now, 10), "it keeps up");
            let state = &hull.now;
            most = most.max(state.held.volume);
            fell = fell.max(state.air.lumps.flying().iter().filter(|flight| flight.lump.cause == Cause::Fell).count());
            assert!(state.air.lumps.made_up().abs() < 1e-9);
            let (book, given) = (state.basin.book(), state.air.lumps.account(Form::Basin));
            assert!((book.came - given.got).abs() < 1e-3, "{book:?}, {given:?}");
            let hangs = state.air.amount() - state.air.lumps.amount();
            assert!((book.left - book.soaked - given.gave - hangs).abs() < 0.01, "{book:?}, {given:?}, {hangs}");
        }
        let given = hull.now.air.lumps.account(Form::Basin);
        println!("{most:.2} m³ at most, {fell} fall at once, {given:?}");
        assert!(most > 1.0 && given.got > 1.8 && fell > 2, "{most} m³, {given:?}, {fell}");
        assert!(given.gave > 0.8 * given.got, "{given:?}");
    }

    #[test]
    fn a_moment_is_the_same_however_one_got_there() {
        let (path, pours) = (path(20.0), [pour(4.0), pour(6.0)]);
        let (mut played, known) = hull();
        for picture in 0..=9 * 60 {
            played.play("a", &path, &known, (&pours, &[]), DVec2::ZERO, f64::from(picture) / 60.0, 10);
        }
        let there = |hull: &Hull| {
            (hull.now.held.clone(), hull.now.ran.clone(), hull.now.below.clone(), hull.now.air.lumps.clone())
        };
        let first = there(&played);
        assert!(first.0.volume > 1.0);
        let (mut jumped, _) = hull();
        while !jumped.play("a", &path, &known, (&pours, &[]), DVec2::ZERO, 9.0, 100) {}
        assert_eq!(there(&jumped), first, "after a jump");
        played.play("a", &path, &known, (&pours, &[]), DVec2::ZERO, 10.0, 1000);
        assert!(there(&played) != first);
        played.play("a", &path, &known, (&pours, &[]), DVec2::ZERO, 9.0, 1000);
        assert_eq!(there(&played), first, "a little back in time");
    }
}
