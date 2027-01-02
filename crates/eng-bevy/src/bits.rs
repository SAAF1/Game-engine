//! Chips, crumbs and shards that a blow throws about. Rule 10 of `docs/specs/BREAKING.md`.
//!
//! The simulation says where, how much and how fast. Where each single bit is follows from that and the time alone, so a
//! picture of any moment of a replay shows the same. Nothing runs into them, and they land on level ground.

use crate::scene::{CurrentFrame, Origin, to_render};
use crate::torn::chance;
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use eng_core::{DQuat, DT, DVec3, GRAVITY};
use eng_sim::blows::bits::Bits;
use eng_sim::blows::Face;

/// One place never throws more than this.
const MOST: usize = 60;
/// kg/m3.
const AIR: f64 = 1.2;
/// What is left of its speed after it has hit the ground once, upwards and along it.
const HOPS: [f64; 2] = [0.25, 0.35];
/// Where there is no ground below, they are gone after this, s.
const GONE: f64 = 4.0;

/// One bit, with its corners about its middle.
struct Bit {
    triangles: Vec<[DVec3; 3]>,
    shade: f32,
    from: DVec3,
    velocity: DVec3,
    /// How fast the air slows it, 1/s.
    slows: f64,
    about: DVec3,
    /// rad/s.
    spins: f64,
    first: DQuat,
    /// How it lies in the end.
    lies: DQuat,
    /// How high its middle is then, m.
    high: f64,
    /// When it first meets the ground, and with what speed it goes on, if there is any.
    lands: Option<(f64, DVec3, DVec3)>,
}

/// A hull of a few corners, with volume 1. Its thinnest way is y, its longest x.
fn shape(face: Face, seed: u64, i: usize) -> Vec<[DVec3; 3]> {
    let random = |what: u64| chance(seed, i, 1, what);
    // From an end at the left to one at the right, each with these corners around it.
    let (size, around) = match face {
        Face::Splinters => (DVec3::new(6.0 + 8.0 * random(0), 0.35 + 0.4 * random(1), 1.0), 4),
        Face::Crumbs => (DVec3::new(1.0 + 0.5 * random(0), 0.7 + 0.3 * random(1), 1.0), 5),
        Face::Shards => (DVec3::new(1.0 + 1.2 * random(0), 0.12, 1.0), 4),
    };
    let ring = |end: usize| -> Vec<DVec3> {
        let side = end as f64 * 2.0 - 1.0;
        // Wood runs out to a point, glass to a sharp corner.
        let wide = match face {
            Face::Splinters => [1.0, 0.1 + 0.5 * random(2)][end],
            Face::Crumbs => 0.55 + 0.45 * random(2 + end as u64),
            Face::Shards => [0.5 + 0.5 * random(2), 0.05][end],
        };
        let corner = |k: usize| {
            let turn = std::f64::consts::TAU * (k as f64 + 0.5) / around as f64;
            let rough = |what: usize| chance(seed, i, 2 + end * 8 + k, what as u64) - 0.5;
            match face {
                // Flat like the pane, and only its outline is uneven.
                Face::Shards => {
                    let slant = if turn.cos() > 0.0 { random(6) } else { random(7) };
                    DVec3::new(side * (1.0 - 0.5 * slant), turn.sin().signum(), turn.cos().signum() * wide)
                }
                _ => DVec3::new(
                    side * (1.0 - 0.6 * (rough(0) + 0.5)),
                    turn.sin() * wide * (1.0 + 0.7 * rough(1)),
                    turn.cos() * wide * (1.0 + 0.7 * rough(2)),
                ),
            }
        };
        (0..around).map(|k| corner(k) * size).collect()
    };
    let (low, high) = (ring(0), ring(1));
    let mut all = Vec::new();
    for k in 0..around {
        let next = (k + 1) % around;
        all.extend([[low[k], low[next], high[k]], [low[next], high[next], high[k]]]);
        if k > 1 {
            all.extend([[low[0], low[k], low[k - 1]], [high[0], high[k - 1], high[k]]]);
        }
    }
    let volume = volume_of(&all);
    let middle = all.iter().flatten().sum::<DVec3>() / (3 * all.len()) as f64;
    let scale = volume.abs().cbrt().recip();
    let turned = |[a, b, c]: [DVec3; 3]| if volume < 0.0 { [a, c, b] } else { [a, b, c] };
    all.into_iter().map(|three| turned(three.map(|point| (point - middle) * scale))).collect()
}

fn volume_of(triangles: &[[DVec3; 3]]) -> f64 {
    triangles.iter().map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0).sum()
}

/// Where something is after a while that the air slows, and how fast.
fn flown(velocity: DVec3, slows: f64, time: f64) -> (DVec3, DVec3) {
    let falls = DVec3::NEG_Y * GRAVITY / slows;
    let left = (-slows * time).exp();
    (falls * time + (velocity - falls) * (1.0 - left) / slows, falls + (velocity - falls) * left)
}

/// All the single bits of it. Together they are as much as it says.
fn bits_of(bits: &Bits) -> Vec<Bit> {
    let seed = bits.seed;
    let count = (6.0 * (bits.volume * 1e6).sqrt()).clamp(5.0, MOST as f64) as usize;
    // Many small ones and a few big ones.
    let parts: Vec<f64> = (0..count).map(|i| 0.02 + chance(seed, i, 0, 0).powi(4)).collect();
    let all: f64 = parts.iter().sum();
    let (one, other) = bits.way.any_orthonormal_pair();
    let one = |(i, part): (usize, f64)| {
        let random = |what: u64| chance(seed, i, 0, what);
        let sign = |what: u64| random(what) * 2.0 - 1.0;
        let long = (bits.volume * part / all).cbrt();
        let triangles: Vec<_> =
            shape(bits.inside.face, seed, i).into_iter().map(|three| three.map(|point| point * long)).collect();
        let thin = triangles.iter().flatten().map(|point| point.y.abs()).fold(0.0, f64::max);
        let (turn, out) = (std::f64::consts::TAU * random(1), random(2).sqrt());
        let beside = (one * turn.cos() + other * turn.sin()) * out;
        // What is further out flies off further to the side.
        let way = (bits.way + beside * 0.7 + DVec3::new(sign(3), sign(4), sign(5)) * 0.25).normalize_or(bits.way);
        // Small ones are the fastest.
        let velocity = way * bits.speed * (0.25 + 0.75 * random(6)) * (1.0 - 0.5 * (part / 1.02).min(1.0));
        let from = bits.place + beside * bits.wide / 2.0;
        let slows = GRAVITY / (2.0 * bits.density * 2.0 * thin * GRAVITY / AIR).sqrt().max(0.5);
        let first = if bits.along.length_squared() > 0.5 {
            DQuat::from_rotation_arc(DVec3::X, bits.along.normalize())
        } else {
            DQuat::from_rotation_y(turn)
        };
        let lands = bits.floor.map(|floor| floor + thin).map(|floor| {
            let height = |time: f64| from.y + flown(velocity, slows, time).0.y - floor;
            let mut late = 0.1;
            while height(late) > 0.0 && late < 30.0 {
                late *= 1.5;
            }
            // It has risen for a while, so the last time is the one.
            let mut early = 0.0;
            for _ in 0..40 {
                let middle = (early + late) / 2.0;
                if height(middle) > 0.0 { early = middle } else { late = middle }
            }
            let (way, speed) = flown(velocity, slows, late);
            let on = DVec3::new(speed.x * HOPS[1], (-speed.y * HOPS[0]).clamp(0.0, 2.0), speed.z * HOPS[1]);
            (late, DVec3::new(from.x + way.x, floor, from.z + way.z), on)
        });
        Bit {
            triangles,
            shade: (0.72 + 0.36 * random(7)) as f32,
            from,
            velocity,
            slows,
            about: DVec3::new(sign(8), sign(9), sign(10)).normalize_or(DVec3::X),
            spins: 6.0 + 30.0 * random(11),
            first,
            lies: DQuat::from_rotation_y(std::f64::consts::TAU * random(12)),
            high: thin,
            lands,
        }
    };
    parts.into_iter().enumerate().map(one).collect()
}

impl Bit {
    /// When it lies still, s.
    fn rests(&self) -> f64 {
        self.lands.map_or(GONE, |(at, _, on)| at + 2.0 * on.y / GRAVITY)
    }

    /// Where it is after so many seconds, and how it is turned.
    fn stands(&self, time: f64) -> Option<(DVec3, DQuat)> {
        let turned = |time: f64| DQuat::from_axis_angle(self.about, self.spins * time) * self.first;
        match self.lands {
            Some((at, place, on)) if time >= at => {
                let hop = 2.0 * on.y / GRAVITY;
                let since = (time - at).min(hop);
                let place = place + on * since - DVec3::Y * GRAVITY * since * since / 2.0;
                let down = if hop > 0.0 { since / hop } else { 1.0 };
                Some((place, turned(at).slerp(self.lies, down)))
            }
            None if time >= GONE => None,
            _ => Some((self.from + flown(self.velocity, self.slows, time).0, turned(time))),
        }
    }
}

/// What is drawn of one place where bits came off.
#[derive(Component)]
pub(crate) struct Burst {
    /// Which one it is.
    step: u64,
    seed: u64,
    /// Its middle, in the world.
    place: DVec3,
    bits: Vec<Bit>,
    /// The moment that its mesh shows, in seconds after the blow.
    shown: f64,
    rests: f64,
}

impl Burst {
    fn new(bits: &Bits) -> Self {
        let all = bits_of(bits);
        let rests = all.iter().map(Bit::rests).fold(0.0, f64::max);
        Self { step: bits.step, seed: bits.seed, place: bits.place, bits: all, shown: f64::NAN, rests }
    }

    fn mesh(&self, time: f64) -> Mesh {
        let (mut points, mut shades) = (Vec::new(), Vec::new());
        for bit in &self.bits {
            let Some((place, turned)) = bit.stands(time) else { continue };
            for point in bit.triangles.iter().flatten() {
                points.push((place + turned * *point - self.place).as_vec3());
                shades.push([bit.shade, bit.shade, bit.shade, 1.0]);
            }
        }
        // Its bits move, so nobody may keep it from being drawn by where it was at first.
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shades)
            .with_computed_flat_normals()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_sim::blows::Inside;

    fn bits(face: Face, floor: Option<f64>) -> Bits {
        Bits {
            step: 60,
            of: "oak".into(),
            inside: Inside { color: [0.8, 0.6, 0.4], roughness: 0.9, face },
            density: 700.0,
            place: DVec3::new(3.0, 1.0, 2.0),
            way: DVec3::Z,
            along: DVec3::X,
            wide: 0.1,
            volume: 4e-5,
            speed: 8.0,
            floor,
            seed: 7,
        }
    }

    #[test]
    fn they_are_as_much_as_was_taken() {
        for face in [Face::Splinters, Face::Crumbs, Face::Shards] {
            let all = bits_of(&bits(face, None));
            let volume: f64 = all.iter().map(|bit| volume_of(&bit.triangles)).sum();
            assert!((volume / 4e-5 - 1.0).abs() < 1e-6, "{face:?}: {volume}");
            assert!(all.iter().all(|bit| bit.velocity.length() <= 8.0 + 1e-9), "{face:?}");
        }
    }

    #[test]
    fn wood_is_long_and_glass_is_flat() {
        let size = |face: Face| {
            let all: Vec<_> = (0..40).flat_map(|i| shape(face, 7, i)).flatten().collect();
            let most = |of: fn(&DVec3) -> f64| all.iter().map(|point| of(point).abs()).sum::<f64>();
            [most(|point| point.x), most(|point| point.y), most(|point| point.z)]
        };
        let [splinter, crumb, shard] = [Face::Splinters, Face::Crumbs, Face::Shards].map(size);
        assert!(splinter[0] > 5.0 * splinter[2], "{splinter:?}");
        assert!(shard[1] < 0.3 * shard[0].min(shard[2]), "{shard:?}");
        assert!(crumb[0] < 2.5 * crumb[1], "{crumb:?}");
    }

    #[test]
    fn they_land_and_stay_where_they_are() {
        let burst = Burst::new(&bits(Face::Splinters, Some(0.0)));
        assert!(burst.rests > 0.3 && burst.rests < 3.0, "{}", burst.rests);
        for bit in &burst.bits {
            let mut before = bit.stands(0.0).unwrap().0;
            for i in 1..400 {
                let place = bit.stands(i as f64 * 0.01).unwrap().0;
                assert!(place.y > -1e-6, "{place}");
                assert!(place.distance(before) < 0.01 * 15.0, "it jumps from {before} to {place}");
                before = place;
            }
            assert!((before.y - bit.high).abs() < 1e-6, "{before}");
        }
    }
}
