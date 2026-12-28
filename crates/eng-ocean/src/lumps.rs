//! Water that has torn off: [`Lump`], and [`Lumps`], the book of where each came from and went.
//!
//! Water is never made up. What flies has left some other [`Form`] of it, with its speed, and is given to the next
//! form when it arrives. A lump's path is a formula, worked out once: any moment of it, in simulation or on a graphics
//! card, follows from the lump and the time alone.
//!
//! It knows neither ship nor weather. World space, metres, seconds, +Y up. Volumes are cubic metres of water, without
//! the air in it.
//!
//! Trading volume and momentum between a height field and simple pieces follows the idea of Chentanez and Müller 2010
//! (Real-time simulation of large bodies of water with small scale details).

use crate::WaterSurface;
use eng_core::{DVec3, GRAVITY};
use serde::{Deserialize, Serialize};

/// Where water can be when it isn't flying.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Form {
    /// Open water, whose level nothing changes for long.
    Sea,
    /// A [`Basin`](crate::basin::Basin).
    Basin,
    /// Pieces that push on each other.
    Liquid,
    /// What wets a surface.
    Film,
}

impl Form {
    pub const ALL: [Self; 4] = [Self::Sea, Self::Basin, Self::Liquid, Self::Film];
}

/// Why it tore off. For looks and sounds. Nothing about its path depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Cause {
    /// A crest ran faster than its wave.
    Broke,
    /// Something met the water faster than it could get out of the way.
    Struck,
    /// There was nothing under it any more.
    Fell,
    /// Wind took it.
    Blown,
}

/// Water torn off at once, about 0.01 to 1 m³, with one path.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lump {
    pub born: f64,
    /// Its middle when it was born, and its speed.
    pub place: DVec3,
    pub speed: DVec3,
    /// How it turns, rad/s. Only for looks.
    pub spin: DVec3,
    /// From its middle to one end of its longest side when it was born. A breaking crest tears along its line.
    pub reach: DVec3,
    /// Cubic metres of water.
    pub amount: f64,
    /// Cubic metres of air mixed into it. What lands with it becomes foam.
    pub air: f64,
    /// How fast its outer pieces leave its middle, m/s.
    pub spread: f64,
    /// Wind it flies through, and how fast it takes on the wind's speed, 1/s. Close to 0 for a heavy lump.
    pub wind: DVec3,
    pub drag: f64,
    pub cause: Cause,
    /// Makes each look different.
    pub seed: u32,
}

impl Lump {
    /// Side of a cube with its water, metres.
    pub fn size(&self) -> f64 {
        libm::cbrt(self.amount)
    }

    /// Its middle and speed at `time`. Before its birth it stays where it is born.
    ///
    /// Shaders use the same formula. With `x = drag * age`: `e = exp(-x)`, `f = (1 - e) / x`, `h = (1 - f) / x` and
    /// `push = pull + drag * wind`, the place is `place + age * f * speed + age² * h * push` and the speed
    /// `e * speed + age * f * push`.
    pub fn at(&self, time: f64) -> (DVec3, DVec3) {
        let age = (time - self.born).max(0.0);
        let x = self.drag * age;
        // The quotients lose all their digits near 0, their series doesn't.
        let (f, h) = if x < 1e-3 {
            (1.0 - x / 2.0 + x * x / 6.0, 0.5 - x / 6.0 + x * x / 24.0)
        } else {
            let f = -libm::expm1(-x) / x;
            (f, (1.0 - f) / x)
        };
        let push = DVec3::new(0.0, -GRAVITY, 0.0) + self.drag * self.wind;
        let place = self.place + age * f * self.speed + age * age * h * push;
        (place, libm::exp(-x) * self.speed + age * f * push)
    }

    /// When its middle next comes down through this water, if within `longest` seconds of its birth.
    ///
    /// It asks for a few dozen moments, so give it a sea [without chop](crate::GerstnerOcean::without_chop), which
    /// works out all of its tiles for each.
    pub fn lands(&self, water: &impl WaterSurface, longest: f64) -> Option<f64> {
        const STEP: f64 = 0.05;
        let above = |time: f64| {
            let (place, _) = self.at(time);
            place.y - water.sample(place.x, place.z, time).height
        };
        let (mut before, mut was_above) = (self.born, above(self.born) > 0.0);
        for step in 1..=(longest / STEP).ceil() as u32 {
            let time = self.born + (f64::from(step) * STEP).min(longest);
            let is_above = above(time) > 0.0;
            if was_above && !is_above {
                let (mut high, mut low) = (before, time);
                for _ in 0..12 {
                    let middle = 0.5 * (high + low);
                    if above(middle) > 0.0 { high = middle } else { low = middle }
                }
                return Some(low);
            }
            (before, was_above) = (time, is_above);
        }
        None
    }

    fn is_sound(&self) -> bool {
        let numbers = [self.born, self.amount, self.air, self.spread, self.drag];
        let places = [self.place, self.speed, self.spin, self.reach, self.wind];
        numbers.iter().all(|n| n.is_finite())
            && places.iter().all(|p| p.is_finite())
            && self.amount > 0.0
            && self.air >= 0.0
            && self.drag >= 0.0
    }
}

/// A lump on its way.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    /// Never used twice.
    pub id: u64,
    pub lump: Lump,
    /// When it is expected to come down, as whoever tore it off worked out. It may hit something before.
    pub lands: Option<f64>,
}

/// What arrives: add it where it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landed {
    pub place: DVec3,
    pub speed: DVec3,
    /// Cubic metres of water, and of air in it.
    pub amount: f64,
    pub air: f64,
    pub cause: Cause,
    /// That of the lump, so that what it leaves can look like it.
    pub seed: u32,
}

/// What one form gave to the air and got from it, ever.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// Cubic metres of water.
    pub gave: f64,
    pub got: f64,
    /// Cubic metres times m/s: times the water's density, this is the push.
    pub gave_push: DVec3,
    pub got_push: DVec3,
}

/// All water in the air, and the book of it. The whole state: save it, load it, and it goes on the same.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lumps {
    flying: Vec<Flight>,
    next: u64,
    accounts: [Account; Form::ALL.len()],
}

impl Lumps {
    /// Most that fly at once.
    pub const MOST: usize = 512;

    /// Takes water out of `from`. The caller takes the same amount out of whatever holds it, and only if this returns
    /// an id: with [`Lumps::MOST`] in the air, or for a lump that makes no sense, it stays where it is.
    pub fn tear(&mut self, from: Form, lump: Lump, lands: Option<f64>) -> Option<u64> {
        if self.flying.len() >= Self::MOST || !lump.is_sound() {
            return None;
        }
        let account = &mut self.accounts[from as usize];
        account.gave += lump.amount;
        account.gave_push += lump.amount * lump.speed;
        let id = self.next;
        self.next += 1;
        self.flying.push(Flight { id, lump, lands });
        Some(id)
    }

    /// Gives a share of a lump, 0 to 1, to `into`, as it is at `time`. What is left flies on as before. `None` if it
    /// isn't in the air any more, or not yet.
    pub fn land(&mut self, id: u64, share: f64, into: Form, time: f64) -> Option<Landed> {
        // Ids only grow, and flights stay in their order.
        let index = self.flying.binary_search_by_key(&id, |flight| flight.id).ok()?;
        let lump = &mut self.flying[index].lump;
        // Written this way round so that NaN is refused too.
        if !(share > 0.0 && time >= lump.born) {
            return None;
        }
        let share = if share > 1.0 - 1e-9 { 1.0 } else { share };
        let (place, speed) = lump.at(time);
        let (amount, air) = (share * lump.amount, share * lump.air);
        let landed = Landed { place, speed, amount, air, cause: lump.cause, seed: lump.seed };
        if share == 1.0 {
            self.flying.remove(index);
        } else {
            lump.amount -= landed.amount;
            lump.air -= landed.air;
        }
        let account = &mut self.accounts[into as usize];
        account.got += landed.amount;
        account.got_push += landed.amount * speed;
        Some(landed)
    }

    /// Lands all that were expected to be down by `time`, each at its own moment.
    pub fn land_expected(&mut self, into: Form, time: f64) -> Vec<Landed> {
        let due: Vec<_> =
            self.flying.iter().filter_map(|f| f.lands.filter(|lands| *lands <= time).map(|at| (f.id, at))).collect();
        due.into_iter().filter_map(|(id, at)| self.land(id, 1.0, into, at)).collect()
    }

    /// Oldest first.
    pub fn flying(&self) -> &[Flight] {
        &self.flying
    }

    pub fn account(&self, form: Form) -> Account {
        self.accounts[form as usize]
    }

    /// Cubic metres in the air.
    pub fn amount(&self) -> f64 {
        self.flying.iter().map(|flight| flight.lump.amount).sum()
    }

    /// Cubic metres that came from nowhere, or went there if less than 0. More than rounding is a mistake.
    pub fn made_up(&self) -> f64 {
        let owed: f64 = self.accounts.iter().map(|account| account.gave - account.got).sum();
        self.amount() - owed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FlatWater;

    fn lump(n: u32) -> Lump {
        let r = |k: u32| f64::from((n * 7919 + k * 104_729) % 1000) / 1000.0;
        Lump {
            born: f64::from(n) * 0.01,
            place: DVec3::new(1e5 * r(1), 1.0 + r(2), -1e5 * r(3)),
            speed: DVec3::new(10.0 * r(4) - 5.0, 6.0 * r(5), 10.0 * r(6) - 5.0),
            spin: DVec3::X,
            reach: DVec3::Z,
            amount: 0.01 + r(7),
            air: r(8),
            spread: 1.0,
            wind: DVec3::new(20.0, 0.0, 5.0),
            drag: 2.0 * r(9),
            cause: Cause::Broke,
            seed: n,
        }
    }

    /// Compared with taking many small steps, for lumps that feel the wind much, hardly and not at all.
    #[test]
    fn the_path_is_that_of_a_body_in_wind() {
        for drag in [0.0, 1e-4, 9e-4, 1.1e-3, 0.3, 4.0] {
            let lump = Lump { drag, ..lump(3) };
            let (mut place, mut speed) = (lump.place, lump.speed);
            const STEPS: u32 = 200_000;
            let dt = 2.0 / f64::from(STEPS);
            for _ in 0..STEPS {
                let faster = |speed: DVec3| DVec3::new(0.0, -GRAVITY, 0.0) + drag * (lump.wind - speed);
                let middle = speed + 0.5 * dt * faster(speed);
                place += dt * middle;
                speed += dt * faster(middle);
            }
            let (at, faster) = lump.at(lump.born + 2.0);
            assert!((at - place).length() < 1e-6 && (faster - speed).length() < 1e-6, "{drag}: {at} {place}");
        }
    }

    #[test]
    fn it_lands_when_it_meets_the_water() {
        for n in 0..50 {
            let lump = lump(n);
            let water = FlatWater { height: 0.5 };
            let down = lump.lands(&water, 5.0).unwrap();
            assert!((lump.at(down).0.y - 0.5).abs() < 1e-3);
            assert!(lump.at(down).1.y < 0.0);
        }
        assert_eq!(lump(1).lands(&FlatWater { height: -100.0 }, 1.0), None);
    }

    /// Tears off, splits, passes on and lands thousands, and looks at the book after each.
    #[test]
    fn the_book_balances() {
        let (mut lumps, mut turned_away) = (Lumps::default(), 0);
        for n in 0..5000 {
            let now = f64::from(n) * 0.01;
            let from = Form::ALL[n as usize % 4];
            let fell = lump(n);
            if lumps.tear(from, fell, fell.lands(&FlatWater::default(), 8.0)).is_none() {
                turned_away += 1;
            }
            if n % 3 == 0 {
                let middle = lumps.flying()[lumps.flying().len() / 2].id;
                // Some of it splashes on a deck, the rest flies on.
                lumps.land(middle, 0.4, Form::Basin, now);
                assert!(lumps.land(middle, f64::NAN, Form::Sea, now).is_none());
            }
            // For a while nothing comes down, until no more fit in the air.
            if !(1000..1700).contains(&n) {
                lumps.land_expected(Form::Sea, now);
            }
            assert!(lumps.made_up().abs() < 1e-9, "{} m³ at {n}", lumps.made_up());
            assert!(lumps.flying().len() <= Lumps::MOST);
        }
        assert!(turned_away > 50, "it was never full");
        lumps.land_expected(Form::Sea, 1e3);
        assert_eq!(lumps.amount(), 0.0);
        let total = |part: fn(Account) -> f64| Form::ALL.iter().map(|form| part(lumps.account(*form))).sum::<f64>();
        assert!((total(|a| a.gave) - total(|a| a.got)).abs() < 1e-9 && total(|a| a.gave) > 1000.0);
        assert_eq!(lumps.land(0, 1.0, Form::Sea, 1e3), None, "nothing lands twice");
    }

    /// Without wind only its fall changes its push.
    #[test]
    fn it_brings_the_push_it_took() {
        let mut lumps = Lumps::default();
        let torn = Lump { drag: 0.0, ..lump(9) };
        let id = lumps.tear(Form::Sea, torn, None).unwrap();
        let landed = lumps.land(id, 1.0, Form::Basin, torn.born + 1.0).unwrap();
        let (gave, got) = (lumps.account(Form::Sea).gave_push, lumps.account(Form::Basin).got_push);
        let fell = DVec3::new(0.0, -GRAVITY * landed.amount, 0.0);
        assert!((gave + fell - got).length() < 1e-9);
    }

    #[test]
    fn nonsense_stays_out_of_the_book() {
        let mut lumps = Lumps::default();
        for bad in [Lump { amount: 0.0, ..lump(1) }, Lump { speed: DVec3::NAN, ..lump(1) }] {
            assert_eq!(lumps.tear(Form::Sea, bad, None), None);
        }
        assert_eq!(lumps, Lumps::default());
    }
}
