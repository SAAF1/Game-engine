//! Water that leaves a [`Basin`] and falls, and water that comes down on it: it becomes [`Lump`]s and stops being them,
//! with its speed. No water is made up or lost on the way, and [`Lumps`] keeps the book of what flies.

use super::{Basin, SOLID};
use crate::lumps::{Cause, Form, Lump, Lumps};
use eng_core::{DVec2, DVec3, GRAVITY, Motion, Pose};
use serde::{Deserialize, Serialize};

/// Openings next to each other that share one lump, at most.
const ABREAST: usize = 5;
/// So much falls at once, cubic metres. More if much is in the air already, for only so many can be.
const HANDFUL: f64 = 0.02;
const CROWD: f64 = 64.0;
/// What has hung on an edge for so long falls, however little it is, seconds. Less than a drop never does.
const HANGS: f64 = 0.5;
const DROP: f64 = 1e-4;
/// Cubic metres of air in each of white water.
const AIR: f64 = 0.4;
/// What part of the speed at which water comes down turns to run outward over the floor.
const SPLASHES: f64 = 0.5;
/// Half as wide as the smallest place on which a lump comes down, in squares.
const ROUND: f64 = 1.5;
/// How the wind drags at a lump: half the density of air by that of water, and how much rougher than a ball it is.
const DRAGS: f64 = 0.5 * 1.2 / 1000.0 * 1.5;

/// Where the holder of a basin is at one moment, how it moves, and the wind around it, in the world.
#[derive(Clone, Copy, Debug)]
pub struct Holder {
    pub pose: Pose,
    pub motion: Motion,
    pub wind: DVec3,
}

impl Holder {
    /// The speed of something in the world that has `speed` as seen from the holder, at a place in the holder's space.
    fn to_world(&self, place: DVec3, speed: DVec3) -> DVec3 {
        let arm = self.pose.rotation * place;
        self.motion.linear + self.motion.angular.cross(arm) + self.pose.rotation * speed
    }

    fn to_local(&self, place: DVec3, speed: DVec3) -> DVec3 {
        self.pose.rotation.inverse() * (speed - self.to_world(place, DVec3::ZERO))
    }
}

/// Openings side by side, and the water that went out through them and hasn't torn off yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Edge {
    openings: Vec<usize>,
    /// Cubic metres, those of them that are white, and times their speed in the holder's space.
    amount: f64,
    white: f64,
    push: DVec2,
    /// Cubic metres times height over the floor of the opening.
    high: f64,
    /// Seconds since the first of it came.
    hangs: f64,
}

/// What hangs on the edges of one basin. Together with the basin the whole state: save it, load it, and it goes on the
/// same.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spills {
    edges: Vec<Edge>,
    /// Makes each lump look different.
    seed: u32,
}

impl Spills {
    pub fn new(basin: &Basin) -> Self {
        let across = basin.squares.count[0];
        let mut order: Vec<usize> = (0..basin.openings.len()).collect();
        // Along each wall, and those above each other one after the other.
        let along = |opening: usize| {
            let opening = &basin.openings[opening];
            let (x, z) = (opening.square % across, opening.square / across);
            if opening.out[0] != 0 { (z, x) } else { (x, z) }
        };
        let kind = |opening: usize| {
            let opening = &basin.openings[opening];
            (opening.out, opening.lid.is_infinite())
        };
        order.sort_by_key(|opening| (kind(*opening), along(*opening)));
        let mut edges: Vec<Edge> = Vec::new();
        for opening in order {
            let here = along(opening);
            let sill = basin.openings[opening].sill;
            let fits = edges.last().is_some_and(|edge| {
                let last = *edge.openings.last().expect("no edge is empty");
                let before = along(last);
                edge.openings.len() < ABREAST
                    && kind(last) == kind(opening)
                    && here.0 == before.0 + 1
                    && here.1.abs_diff(before.1) <= 1
                    && (basin.openings[last].sill - sill).abs() < 0.2
            });
            if fits {
                edges.last_mut().expect("just looked at").openings.push(opening);
            } else {
                let push = DVec2::ZERO;
                edges.push(Edge { openings: vec![opening], amount: 0.0, white: 0.0, push, high: 0.0, hangs: 0.0 });
            }
        }
        Self { edges, seed: 0 }
    }

    /// Cubic metres that have left the basin and don't fly yet.
    pub fn amount(&self) -> f64 {
        self.edges.iter().map(|edge| edge.amount).sum()
    }

    /// Call it after each [`Basin::step`] of `dt` seconds that ended at `time`: what went out in it falls. `lands` tells
    /// when a lump will be down, if it is known, and where nothing else may catch it.
    pub fn fall(
        &mut self,
        basin: &Basin,
        lumps: &mut Lumps,
        holder: &Holder,
        [time, dt]: [f64; 2],
        lands: impl Fn(&Lump) -> Option<f64>,
    ) {
        let size = f64::from(basin.squares.size);
        for edge in &mut self.edges {
            for number in &edge.openings {
                let went = -basin.flows[*number];
                if went <= 0.0 {
                    continue;
                }
                let (opening, volume) = (&basin.openings[*number], went * dt);
                let (square, out) = (opening.square, DVec2::new(opening.out[0].into(), opening.out[1].into()));
                let depth = basin.depth[square].max(1e-3);
                let ran = DVec2::new(basin.run[0][square].into(), basin.run[1][square].into()) / depth;
                // Water that nothing holds back leaves an edge at least as fast as waves run in what is left of it.
                let wide = went / (size * f64::from(opening.share).max(0.05));
                let least = libm::cbrt(GRAVITY * wide);
                let speed = ran + out * (least - ran.dot(out)).max(0.0);
                edge.amount += volume;
                edge.white += volume * (f64::from(basin.foam[square]) / depth).clamp(0.0, 1.0);
                edge.push += volume * speed;
                edge.high += volume * 0.5 * wide / speed.dot(out);
            }
            if edge.amount <= 0.0 {
                continue;
            }
            edge.hangs += dt;
            let enough = HANDFUL * (1.0 + lumps.flying().len() as f64 / CROWD);
            if edge.amount < if edge.hangs >= HANGS { DROP } else { enough } {
                continue;
            }
            let middles = edge.openings.iter().map(|number| {
                let opening = &basin.openings[*number];
                let across = basin.squares.count[0];
                let [x, z] = basin.squares.middle(opening.square % across, opening.square / across).map(f64::from);
                let out = DVec3::new(opening.out[0].into(), 0.0, opening.out[1].into());
                DVec3::new(x, opening.sill.into(), z) + 0.5 * size * out
            });
            let count = edge.openings.len() as f64;
            let middle = middles.sum::<DVec3>() / count;
            let first = &basin.openings[edge.openings[0]];
            let out = DVec3::new(first.out[0].into(), 0.0, first.out[1].into());
            let along = DVec3::new(-out.z, 0.0, out.x);
            let thick = (edge.amount / (count * size)).sqrt().min(size);
            // Outside, so far that it doesn't come down on the squares it left.
            let place = middle + out * ((ROUND - 0.5) * size + 0.5 * thick) + DVec3::Y * (edge.high / edge.amount);
            let speed = edge.push / edge.amount;
            let speed = DVec3::new(speed.x, 0.0, speed.y);
            let rotation = holder.pose.rotation;
            let world = holder.to_world(place, speed);
            let lump = Lump {
                born: time,
                place: holder.pose.point_to_world(place),
                speed: world,
                spin: rotation * (out.cross(DVec3::NEG_Y) * (speed.length() / thick.max(0.05)).min(10.0)),
                reach: rotation * along * (0.5 * count * size),
                amount: edge.amount,
                air: AIR * edge.white,
                spread: 0.2 * speed.length(),
                wind: holder.wind,
                drag: DRAGS * (holder.wind - world).length() / thick.max(0.01),
                cause: Cause::Fell,
                seed: self.seed,
            };
            // If no more fit in the air it hangs there a little longer.
            if lumps.tear(Form::Basin, lump, lands(&lump)).is_some() {
                self.seed = self.seed.wrapping_add(1);
                (edge.amount, edge.white, edge.push, edge.high, edge.hangs) = (0.0, 0.0, DVec2::ZERO, 0.0, 0.0);
            }
        }
    }
}

impl Basin {
    /// Takes in what came down on the floor, or on the water over it, in the `dt` seconds before `time`. What of a lump
    /// is beyond the walls flies on. Call it before anyone lets those lumps land that nothing caught. Returns how much
    /// it was, cubic metres.
    pub fn catch(&mut self, lumps: &mut Lumps, holder: &Holder, [time, dt]: [f64; 2]) -> f64 {
        let size = f64::from(self.squares.size);
        let [across, rows] = self.squares.count;
        let corner = DVec2::new(self.squares.corner[0].into(), self.squares.corner[1].into());
        let ends = DVec2::new(across as f64, rows as f64) * size;
        let mut caught = Vec::new();
        let mut under = Vec::new();
        for flight in lumps.flying() {
            let lump = &flight.lump;
            if lump.born >= time {
                continue;
            }
            let (place, speed) = lump.at(time);
            let arrives = holder.pose.point_to_local(place);
            let speed = holder.to_local(arrives, speed);
            if speed.y >= 0.0 {
                continue;
            }
            let age = (time - lump.born).min(dt);
            let before = arrives - speed * age;
            let reach = holder.pose.rotation.inverse() * lump.reach;
            let round = 0.5 * lump.size() + lump.spread * (time - lump.born);
            // Even the smallest is laid on a few squares, or it would stand there as a post.
            let round = round.clamp(ROUND * size, 2.0);
            let (reach, middle) = (DVec2::new(reach.x, reach.z), DVec2::new(arrives.x, arrives.z) - corner);
            let far = reach.abs() + round;
            if (middle + far).min_element() <= 0.0 || (ends - middle + far).min_element() <= 0.0 {
                continue;
            }
            let [low, high] = [middle - far, middle + far].map(|at| (at / size).floor());
            let (mut all, mut share) = (0.0, 0.0);
            under.clear();
            for z in low.y as i64..=high.y as i64 {
                for x in low.x as i64..=high.x as i64 {
                    let at = (DVec2::new(x as f64, z as f64) + 0.5) * size - middle;
                    let along = (at.dot(reach) / reach.length_squared().max(1e-9)).clamp(-1.0, 1.0);
                    let off = (at - along * reach) / round;
                    let counts = 1.0 - off.length_squared();
                    if counts <= 0.0 {
                        continue;
                    }
                    all += counts;
                    if x < 0 || z < 0 || x >= across as i64 || z >= rows as i64 {
                        continue;
                    }
                    let square = z as usize * across + x as usize;
                    let floor = self.floor[square];
                    let top = floor + self.depth[square];
                    // It comes down on each only once, even if some of it flies on.
                    if floor < f64::from(SOLID) && before.y > top && arrives.y <= top {
                        share += counts;
                        under.push((square, counts, off));
                    }
                }
            }
            if share > 0.0 {
                let outward = SPLASHES * -speed.y;
                // To all sides alike, so that this adds no push.
                let mean = under.iter().map(|(_, counts, off)| *counts * *off).sum::<DVec2>() / share;
                let runs = |off: DVec2| [speed.x + outward * (off.x - mean.x), speed.z + outward * (off.y - mean.y)];
                let squares: Vec<_> = under.iter().map(|(i, counts, off)| (*i, counts / share, runs(*off))).collect();
                caught.push((flight.id, share / all, squares));
            }
        }
        let mut sum = 0.0;
        for (id, share, squares) in caught {
            let Some(landed) = lumps.land(id, share, Form::Basin, time) else { continue };
            let foam = landed.air / (AIR * landed.amount);
            for (square, part, speed) in squares {
                self.add(square, part * landed.amount, speed, foam);
            }
            sum += landed.amount;
        }
        sum
    }
}
