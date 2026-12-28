//! The sea that came over an edge, as the simulation says ([`eng_sim::Came`]): how much, where and when. The spray at that
//! edge is made from this, so there is none without water aboard, and no water without it.

use super::blows::{BULWARK, Blow, Brings, Comes};
use bevy::math::DVec2;
use eng_core::{DVec3, GRAVITY};
use eng_sim::{Came, SimApi};

/// Seconds, and metres along the edge, from the middle of one splash to the middle of the next. Each is thickest there and
/// thins out to nothing at the next one's middle, so that together they are as even as the water itself.
/// Large enough that nearly all of a rail finds room among the drops that are drawn at once (`STRIKES`).
const SLOT: f64 = 0.8;
const BIN: f64 = 3.5;
/// Seconds until nothing of it is seen any more.
const MEMORY: f64 = 4.0;
/// Fewer litres are only drawn as the water that they are.
const LEAST: f64 = 5.0;

/// What came over about one place on an edge at about one time.
#[derive(Clone, Debug, PartialEq)]
struct Splash {
    object: String,
    /// Which middle in time, which way out and which middle along the edge.
    key: (i64, [i8; 2], i64),
    /// When the first of it came.
    time: f64,
    litres: f64,
    /// Metres along the edge from its middle, squared.
    spread: f64,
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
        let (half, litres) = (f64::from(came.width) / 2.0, f64::from(came.amount) / 1000.0);
        for (slot, soon) in beside(came.time / SLOT) {
            for (bin, near) in beside(along / BIN) {
                let litres = litres * soon * near;
                if litres <= 0.0 {
                    continue;
                }
                let splash = self.at(object, (slot, faces, bin), came.time);
                splash.litres += litres;
                splash.spread += ((along - bin as f64 * BIN).powi(2) + half * half / 3.0) * litres;
                splash.place += place * litres;
                splash.speed += speed * litres;
            }
        }
    }

    fn at(&mut self, object: &str, key: (i64, [i8; 2], i64), time: f64) -> &mut Splash {
        let known = self.0.iter().rposition(|splash| splash.key == key && splash.object == object);
        let at = known.unwrap_or_else(|| {
            let object = object.to_string();
            let (place, speed) = (DVec3::ZERO, DVec3::ZERO);
            self.0.push(Splash { object, key, time, litres: 0.0, spread: 0.0, place, speed });
            self.0.len() - 1
        });
        &mut self.0[at]
    }

    /// What has come over the edges of `object` until `now`. It hits nothing and only pours.
    pub fn blows(&self, object: &str, now: f64) -> impl Iterator<Item = Blow> {
        let seen = move |splash: &&Splash| splash.object == object && splash.litres >= LEAST && splash.time <= now;
        self.0.iter().filter(seen).map(Splash::blow)
    }
}

/// The two whole numbers beside `at`, and how much of what is there belongs to each.
fn beside(at: f64) -> [(i64, f64); 2] {
    let (low, part) = (at.floor(), at - at.floor());
    [(low as i64, 1.0 - part), (low as i64 + 1, part)]
}

impl Splash {
    fn blow(&self) -> Blow {
        let (slot, faces, bin) = self.key;
        let (place, speed) = (self.place / self.litres, self.speed / self.litres);
        let out = DVec2::new(f64::from(faces[0]), f64::from(faces[1]));
        let at = DVec2::new(place.x, place.z);
        // What thins out evenly to both ends reaches this far, for how it is spread about its middle.
        let off = (if faces[0] == 0 { at.x } else { at.y }) - bin as f64 * BIN;
        let half = (6.0 * (self.spread / self.litres - off * off)).max(0.0).sqrt();
        let (upward, inward) = (speed.y.max(0.0), -DVec2::new(speed.x, speed.z).dot(out));
        let comes = Comes {
            after: 0.0,
            climbs: 0.0,
            upward,
            inward,
            falls: BULWARK,
            flight: (upward + (upward * upward + 2.0 * GRAVITY * BULWARK).sqrt()) / GRAVITY,
            lasts: (slot + 1) as f64 * SLOT - self.time,
            half,
            // In its middle.
            much: self.litres / 1000.0 / half,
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
        // 30 times 4 and 2 litres, and 2 further along: none is lost or counted twice, however it is shared out.
        assert!((crossed.0.iter().map(|splash| splash.litres).sum::<f64>() - 182.0).abs() < 1e-6);
        let blows: Vec<_> = crossed.blows("a", 11.0).collect();
        let litres = |blow: &Blow| blow.comes(DVec2::ZERO).map(|comes| comes.much * comes.half * 1000.0).unwrap();
        let enough = crossed.0.iter().map(|splash| splash.litres).filter(|litres| *litres >= LEAST).sum::<f64>();
        assert!((blows.iter().map(litres).sum::<f64>() - enough).abs() < 1e-6, "{blows:?}");
        for blow in &blows {
            let comes = blow.comes(DVec2::ZERO).unwrap();
            assert!((comes.inward - 1.2).abs() < 1e-6 && comes.lasts > 0.0 && comes.lasts <= 2.0 * SLOT, "{comes:?}");
            assert_eq!(blow.faces, DVec2::NEG_X);
            assert!(blow.time >= 10.0 && (blow.rail - 2.5).abs() < 1e-9 && (0.5..=1.6).contains(&blow.edge().y));
        }
    }

    #[test]
    fn even_water_along_an_edge_makes_even_splashes_that_overlap() {
        let mut crossed = Crossed::default();
        for step in 0..240 {
            for cell in 0..100 {
                let place = Vec3::new(-3.0, 2.5, (cell as f32 + 0.5) * 0.2 - 10.0);
                let (time, speed) = (f64::from(step) / 60.0, Vec3::new(1.2, 2.0, 0.0));
                crossed.add("a", &Came { time, place, speed, width: 0.2, amount: 1000, open: true });
            }
        }
        // Those away from where it began and ended.
        let inner: Vec<_> = (crossed.blows("a", 4.0))
            .filter(|blow| blow.edge().y.abs() < 6.0 && (0.5..2.6).contains(&blow.time))
            .map(|blow| (blow.edge().y, blow.comes(DVec2::ZERO).unwrap()))
            .collect();
        assert_eq!(inner.len(), 9);
        for (middle, comes) in inner {
            assert!((middle - (middle / BIN).round() * BIN).abs() < 0.05, "{middle}");
            assert!((comes.half - BIN).abs() < 0.05 && (comes.lasts - 2.0 * SLOT).abs() < 0.04, "{comes:?}");
            // 0.3 m² each second, for a slot.
            assert!((comes.much - 0.3 * SLOT).abs() < 0.01, "{comes:?}");
        }
    }
}
