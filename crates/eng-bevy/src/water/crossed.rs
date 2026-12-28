//! The sea that came over an edge, as the simulation says ([`eng_sim::Came`]): how much, where and when. The spray at that
//! edge is made from this, so there is none without water aboard, and no water without it.

use super::blows::{BULWARK, Blow, Brings, Comes};
use bevy::math::DVec2;
use eng_core::{DVec3, GRAVITY};
use eng_sim::{Came, SimApi};

/// Seconds, and metres along the edge, that are drawn as one splash.
const SLOT: f64 = 0.5;
const BIN: f64 = 2.5;
/// Seconds until nothing of it is seen any more.
const MEMORY: f64 = 4.0;
/// Fewer litres are only drawn as the water that they are.
const LEAST: f64 = 5.0;

/// What came over one stretch of an edge in one slot.
#[derive(Clone, Debug, PartialEq)]
struct Splash {
    object: String,
    /// Which slot, which way out and which stretch.
    key: (i64, [i8; 2], i64),
    /// When the first of it came.
    time: f64,
    /// The ends of it along the edge, metres.
    along: [f64; 2],
    litres: f64,
    /// Sums over all litres.
    place: DVec3,
    speed: DVec3,
}

/// Oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crossed(Vec<Splash>);

impl Crossed {
    /// Call it after every step.
    pub fn record(&mut self, sim: &impl SimApi) {
        let now = sim.frame().time;
        self.0.retain(|splash| splash.time > now - MEMORY);
        for object in &sim.scenario().objects {
            sim.came(&object.name).iter().for_each(|came| self.add(&object.name, came));
        }
    }

    fn add(&mut self, object: &str, came: &Came) {
        let (place, speed) = (came.place.as_dvec3(), came.speed.as_dvec3());
        // Through a hole it only runs, and what stands still at an edge doesn't come over it.
        if !came.open || speed.x == 0.0 && speed.z == 0.0 {
            return;
        }
        let faces =
            if speed.x.abs() >= speed.z.abs() { [-speed.x.signum() as i8, 0] } else { [0, -speed.z.signum() as i8] };
        let along = if faces[0] == 0 { place.x } else { place.z };
        let key = ((came.time / SLOT).floor() as i64, faces, (along / BIN).floor() as i64);
        let known = self.0.iter().rposition(|splash| splash.key == key && splash.object == object);
        let at = known.unwrap_or_else(|| {
            self.0.push(Splash {
                object: object.to_string(),
                key,
                time: came.time,
                along: [along; 2],
                litres: 0.0,
                place: DVec3::ZERO,
                speed: DVec3::ZERO,
            });
            self.0.len() - 1
        });
        let (splash, half, litres) = (&mut self.0[at], f64::from(came.width) / 2.0, f64::from(came.amount) / 1000.0);
        splash.along = [splash.along[0].min(along - half), splash.along[1].max(along + half)];
        splash.litres += litres;
        splash.place += place * litres;
        splash.speed += speed * litres;
    }

    /// What has come over the edges of `object` until `now`. It hits nothing and only pours.
    pub fn blows(&self, object: &str, now: f64) -> impl Iterator<Item = Blow> {
        let seen = move |splash: &&Splash| splash.object == object && splash.litres >= LEAST && splash.time <= now;
        self.0.iter().filter(seen).map(Splash::blow)
    }
}

impl Splash {
    fn blow(&self) -> Blow {
        let (slot, faces, bin) = self.key;
        let (place, speed) = (self.place / self.litres, self.speed / self.litres);
        let out = DVec2::new(f64::from(faces[0]), f64::from(faces[1]));
        let (middle, half) = ((self.along[0] + self.along[1]) / 2.0, (self.along[1] - self.along[0]) / 2.0);
        let at = if faces[0] == 0 { DVec2::new(middle, place.z) } else { DVec2::new(place.x, middle) };
        let (upward, inward) = (speed.y.max(0.0), -DVec2::new(speed.x, speed.z).dot(out));
        let comes = Comes {
            after: 0.0,
            climbs: 0.0,
            upward,
            inward,
            falls: BULWARK,
            flight: (upward + (upward * upward + 2.0 * GRAVITY * BULWARK).sqrt()) / GRAVITY,
            lasts: SLOT,
            half,
            much: self.litres / 1000.0 / (2.0 * half),
        };
        Blow {
            time: self.time,
            place: DVec3::new(at.x, place.y, at.y),
            outward: out,
            half,
            force: 0.0,
            slams: 0.0,
            velocity: DVec3::ZERO,
            // From calm water, which wets nothing above it.
            rail: place.y,
            seed: (slot * 31 + bin * 7 + i64::from(faces[0] * 2 + faces[1])) as f64,
            at,
            faces: out,
            stood: 0.0,
            flares: 0.0,
            over: 0.0,
            high: 0.0,
            brings: Brings::Known(comes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::Vec3;

    #[test]
    fn a_splash_at_the_edge_has_the_litres_that_came_over_there() {
        let came = |time: f64, along: f32, amount: u32| Came {
            time,
            place: Vec3::new(-3.0, 2.5, along),
            speed: Vec3::new(1.2, 2.0, 0.0),
            width: 0.2,
            amount,
            open: true,
        };
        let mut crossed = Crossed::default();
        for step in 0..30 {
            let time = 10.0 + f64::from(step) / 60.0;
            crossed.add("a", &came(time, 0.5, 4000));
            crossed.add("a", &came(time, 1.5, 2000));
            crossed.add("a", &Came { open: false, ..came(time, 1.0, 9000) });
        }
        crossed.add("a", &came(10.1, 6.0, 2000));
        assert_eq!(crossed.blows("b", 11.0).count(), 0);
        assert_eq!(crossed.blows("a", 9.9).count(), 0);
        let blows: Vec<_> = crossed.blows("a", 11.0).collect();
        let [blow] = blows[..] else { panic!("{blows:?}") };
        let comes = blow.comes(DVec2::ZERO).unwrap();
        assert!((comes.much * 2.0 * comes.half - 0.18).abs() < 1e-9, "{comes:?}");
        assert!((comes.half - 0.6).abs() < 1e-6 && (comes.inward - 1.2).abs() < 1e-6, "{comes:?}");
        assert_eq!((blow.time, blow.faces), (10.0, DVec2::NEG_X));
        assert_eq!(blow.edge(), DVec2::new(-3.0, 1.0));
        assert!((blow.rail - 2.5).abs() < 1e-9);
    }
}
