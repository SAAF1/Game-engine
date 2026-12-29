//! Lightning: when it strikes, where, how it flickers and which way its channel goes. A pure function of seed and time, as
//! all weather is. What is done with it is up to others: light, a picture of the bolt, thunder, something that is hit.

use crate::noise::{seed_of, unit};
use eng_core::{DVec2, DVec3};

/// A thunderstorm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    /// Strikes on average.
    pub per_minute: f64,
    /// Metres from its middle at which they fall.
    pub nearest: f64,
    pub farthest: f64,
    /// Metres up to the foot of its clouds.
    pub height: f64,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Seconds of simulated time.
    pub time: f64,
    /// World (x, z), metres from the middle of the storm.
    pub place: DVec2,
    /// Metres up to where it leaves the cloud.
    pub height: f64,
    /// Most strikes stay inside the cloud and only light it up. The others have a [`Strike::channel`] to the ground.
    pub to_ground: bool,
    pub seed: u64,
}

/// One arm of a bolt, from the cloud down.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    /// Relative to the storm's middle, y up from 0 at the ground.
    pub points: Vec<DVec3>,
    /// How bright it is beside the main one, which has 1.
    pub strength: f64,
}

/// Seconds after which a strike is over.
pub const LASTS: f64 = 0.9;
/// Seconds from one strike to the next at the least. So two never flicker as one, and there are at most three flashes in any
/// second: more are bad for people who are sensitive to flicker.
const APART: f64 = 1.2;
/// Of ten strikes, so many reach the ground. In nature it is about a quarter.
const TO_GROUND: f64 = 0.4;
/// Halvings of the way down: pieces of about 1/128 of it.
const FINER: u32 = 7;
/// How far the middle of a piece is pushed aside, as a share of its length. The way gets about a quarter longer.
const CROOKED: f64 = 0.17;

impl Storm {
    /// All that can still be seen at `time`, the latest last.
    pub fn strikes(&self, time: f64) -> impl Iterator<Item = Strike> {
        // One in each slot of time, anywhere in it. So they come in no rhythm and yet never all at once.
        let slot = (60.0 / self.per_minute.max(1e-6)).max(APART);
        let first = ((time - LASTS) / slot).floor() as i64;
        let last = (time / slot).floor() as i64;
        let storm = *self;
        (first..=last)
            .filter(move |_| storm.per_minute > 0.0)
            .map(move |n| storm.strike(n, slot))
            .filter(move |strike| (0.0..LASTS).contains(&(time - strike.time)))
    }

    fn strike(&self, n: i64, slot: f64) -> Strike {
        let seed = seed_of(self.seed, 7, n);
        let turn = unit(seed, 1) * std::f64::consts::TAU;
        // As many in each part of the area.
        let [near, far] = [self.nearest, self.farthest].map(|far| far * far);
        let far = (near + (far - near) * unit(seed, 2)).sqrt();
        Strike {
            time: n as f64 * slot + unit(seed, 0) * (slot - APART),
            place: DVec2::new(libm::cos(turn), libm::sin(turn)) * far,
            height: self.height,
            to_ground: unit(seed, 3) < TO_GROUND,
            seed,
        }
    }
}

impl Strike {
    /// How bright it is, from 0 to about 1. Several strokes run down the same channel, and the light dies away after each:
    /// that is the flicker one sees.
    pub fn light(&self, time: f64) -> f64 {
        let since = time - self.time;
        if !(0.0..LASTS).contains(&since) {
            return 0.0;
        }
        // No more than three, see `APART`.
        let strokes = 2 + (unit(self.seed, 10) * 2.0) as u64;
        let mut at = 0.0;
        let mut light = 0.0;
        for n in 0..strokes {
            let strength = if n == 0 { 1.0 } else { 0.35 + 0.6 * unit(self.seed, 20 + n) };
            if since >= at {
                // The stroke itself, and the glow that stays in the channel.
                let ago = since - at;
                light += strength * (0.75 * libm::exp(-ago / 0.035) + 0.25 * libm::exp(-ago / 0.12));
            }
            at += 0.045 + 0.09 * unit(self.seed, 30 + n);
        }
        light.min(1.2) * (1.0 - since / LASTS)
    }

    /// Seconds until its thunder is heard so many metres away.
    pub fn thunder_after(distance: f64) -> f64 {
        distance / 340.0
    }

    /// Where its light comes from as a whole.
    pub fn middle(&self) -> DVec3 {
        DVec3::new(self.place.x, self.height * if self.to_ground { 0.6 } else { 1.15 }, self.place.y)
    }

    /// The way of the bolt and of its side arms. Empty for one that stays in the cloud.
    pub fn channel(&self) -> Vec<Channel> {
        if !self.to_ground {
            return Vec::new();
        }
        let ground = DVec3::new(self.place.x, 0.0, self.place.y);
        let aside = |n| (unit(self.seed, n) - 0.5) * 0.7 * self.height;
        let cloud = ground + DVec3::new(aside(40), self.height, aside(41));
        let main = crooked(cloud, ground, seed_of(self.seed, 50, 0));
        let mut all = vec![];
        for n in 0..5 + (unit(self.seed, 42) * 5.0) as i64 {
            let seed = seed_of(self.seed, 60, n);
            // They leave in the upper part, and hang out and down without getting to the ground.
            let from = main[(main.len() as f64 * (0.05 + 0.7 * unit(seed, 0))) as usize];
            let long = self.height * (0.12 + 0.3 * unit(seed, 1)) * (from.y / self.height).max(0.3);
            let turn = unit(seed, 2) * std::f64::consts::TAU;
            let to = from + DVec3::new(libm::cos(turn), -0.5 - 0.6 * unit(seed, 3), libm::sin(turn)) * long;
            let to = DVec3::new(to.x, to.y.max(from.y * 0.2), to.z);
            all.push(Channel { points: crooked(from, to, seed), strength: 0.12 + 0.25 * unit(seed, 4) });
        }
        all.insert(0, Channel { points: main, strength: 1.0 });
        all
    }
}

/// The middle of each piece is pushed aside, then that of each half, and so on.
fn crooked(from: DVec3, to: DVec3, seed: u64) -> Vec<DVec3> {
    let mut points = vec![from, to];
    for finer in 0..FINER {
        let pieces = points.windows(2).enumerate().flat_map(|(i, ends)| {
            let long = ends[0].distance(ends[1]);
            let push = |n| (unit(seed_of(seed, finer.into(), i as i64), n) - 0.5) * 2.0 * CROOKED * long;
            [ends[0], ends[0].midpoint(ends[1]) + DVec3::new(push(0), 0.4 * push(1), push(2))]
        });
        points = pieces.collect();
        points.push(to);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORM: Storm = Storm { per_minute: 10.0, nearest: 1000.0, farthest: 5000.0, height: 900.0, seed: 3 };

    fn all() -> Vec<Strike> {
        let mut all: Vec<Strike> = vec![];
        for tenth in 0..36000 {
            for strike in STORM.strikes(f64::from(tenth) * 0.1) {
                if !all.contains(&strike) {
                    all.push(strike);
                }
            }
        }
        all
    }

    #[test]
    fn strikes_come_as_often_and_as_far_as_asked() {
        let all = all();
        assert!((595..=602).contains(&all.len()), "{} in an hour", all.len());
        assert!(all.iter().all(|strike| (1000.0..=5000.0).contains(&strike.place.length())));
        let down = all.iter().filter(|strike| strike.to_ground).count() as f64 / all.len() as f64;
        assert!((down - TO_GROUND).abs() < 0.06, "{down}");
        assert_eq!(Storm { per_minute: 0.0, ..STORM }.strikes(10.0).count(), 0);
    }

    #[test]
    fn it_flickers_and_ends() {
        for strike in all().iter().take(50) {
            let light: Vec<f64> = (0..200).map(|i| strike.light(strike.time + f64::from(i) * 0.005)).collect();
            assert!(light[0] > 0.9 && light.iter().all(|light| (0.0..=1.2).contains(light)));
            let again = light.windows(2).filter(|pair| pair[1] > pair[0] + 0.05).count();
            assert!((1..=2).contains(&again), "{again} strokes after the first");
            assert!(light[170] < 0.01 && light[199] == 0.0);
        }
    }

    /// At most three flashes in any second.
    #[test]
    fn it_never_flickers_too_fast() {
        for per_minute in [10.0, 30.0, 60.0] {
            let storm = Storm { per_minute, ..STORM };
            let light =
                |i: u32| storm.strikes(f64::from(i) * 0.005).map(|strike| strike.light(f64::from(i) * 0.005)).sum();
            let light: Vec<f64> = (0..200 * 600).map(light).collect();
            let flashes: Vec<usize> = (1..light.len()).filter(|i| light[*i] > light[*i - 1] + 0.05).collect();
            assert!(flashes.windows(4).all(|four| four[3] - four[0] >= 200), "{per_minute} a minute");
        }
    }

    #[test]
    fn a_bolt_goes_from_the_cloud_to_the_ground() {
        for strike in all().iter().filter(|strike| strike.to_ground).take(50) {
            let channel = strike.channel();
            let main = &channel[0].points;
            assert_eq!((main[0].y, main.last().unwrap().y), (900.0, 0.0));
            let long: f64 = main.windows(2).map(|ends| ends[0].distance(ends[1])).sum();
            let straight = main[0].distance(*main.last().unwrap());
            assert!((1.08..1.8).contains(&(long / straight)), "{}", long / straight);
            assert!(channel[1..].iter().all(|arm| arm.strength < 0.4 && arm.points.last().unwrap().y > 0.0));
        }
    }
}
