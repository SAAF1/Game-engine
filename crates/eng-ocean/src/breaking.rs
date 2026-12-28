//! Where crests of the open sea break, found ahead of time, and the water they lose and get back.
//!
//! **When.** A crest breaks when the water at its top runs nearly as fast as the crest itself: from about 0.85 of its
//! speed (Barthelemy and others 2018). Our waves are sums of simple ones, kept far from folding, so their tops never
//! get there: in a storm one crest in a hundred reaches 0.37. The same ratio still says which crests are nearest to
//! it. So the level is set where as much of the sea breaks as is measured for its wind, by Rice's formula for how
//! often a random sea rises above a level. It follows from the waves. There is nothing to tune by eye but
//! [`WHITE_FOR`].
//!
//! **How much.** Breaking loosens a layer as thick as a share of the wave's own length ([`LOOSENED`]).
//!
//! **How fast.** Water that breaks has caught up with its crest, so it leaves at the crest's speed, not at the lower
//! one that the simple waves give it.

use crate::{
    GerstnerOcean, SeaState, WaterSurface, Wave,
    lumps::{Cause, Flight, Form, Landed, Lump, Lumps},
    spectrum::Random,
};
use eng_core::{DVec3, GRAVITY};
use std::collections::BTreeMap;

/// Metres between the places that are watched. Each breaks by itself, one after the other as a crest runs over them.
pub const APART: f64 = 4.0;
/// Seconds that a place stays white after it broke. Turns how much of a sea is white into how often it breaks.
pub const WHITE_FOR: f64 = 4.0;
/// Thickness of the layer that breaks on average, as a share of the crest's speed squared over gravity.
const LOOSENED: f64 = 0.01;
/// Seconds between two looks at one place. The shortest waves here take ten of them.
const LOOK: f64 = 0.25;
/// Crests are found this many seconds before they break.
pub const AHEAD: f64 = 1.0;
/// No lump stays in the air for longer.
const LONGEST: f64 = 3.0;

/// How much of the sea is white in this wind, from 0 to 1 (Monahan and O'Muircheartaigh 1980).
pub fn whitecap_coverage(wind_speed_10m: f64) -> f64 {
    (3.84e-6 * wind_speed_10m.powf(3.41)).min(1.0)
}

/// A round part of the sea in which crests may break: where it is seen, or where something floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watched {
    pub x: f64,
    pub z: f64,
    pub reach: f64,
}

/// A crest that will break.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breaks {
    pub lump: Lump,
    pub lands: f64,
    /// Where this water rests when there are no waves, x and z.
    pub rests: [f64; 2],
}

/// Something happened to the surface. `rests` is where that water rests when there are no waves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// It comes down at `lands`, unless something gets in its way.
    Tore {
        rests: [f64; 2],
        lump: Lump,
        lands: f64,
    },
    Landed {
        rests: [f64; 2],
        landed: Landed,
        at: f64,
    },
}

/// One watched place, and what the last two looks at it found.
#[derive(Clone, Copy, Debug)]
struct Place {
    /// The number of its next look.
    look: i64,
    before: [f64; 2],
}

/// Finds crests before they break. What it finds depends on the sea, the time and what is watched, not on how often it
/// is asked.
#[derive(Clone, Debug)]
pub struct Crests {
    ocean: GerstnerOcean,
    /// The way most waves run, how fast their crests are, and how fast water at the top has to be to break.
    way: [f64; 2],
    speed: f64,
    level: f64,
    /// Standard deviation of the water's speed.
    usual: f64,
    wind: DVec3,
    seed: u64,
    places: BTreeMap<(i64, i64), Place>,
    until: f64,
}

impl Crests {
    /// `white` is how much of the sea is, from 0 to 1, see [`whitecap_coverage`]. `None` if this sea never breaks.
    pub fn new(sea: &SeaState, white: f64) -> Option<Self> {
        let ocean = GerstnerOcean::new(sea.clone()).ok()?.without_chop();
        // Of the water sideways, squared and averaged.
        let share = |wave: &Wave| (wave.steepness * wave.amplitude * wave.angular_frequency()).powi(2) / 2.0;
        let waves = sea.felt_waves();
        let way = waves.iter().fold([0.0; 2], |sum, wave| {
            let [x, z] = wave.direction();
            [sum[0] + share(wave) * x, sum[1] + share(wave) * z]
        });
        let length = way[0].hypot(way[1]);
        if !(length > 0.0 && white > 0.0) {
            return None;
        }
        let way = way.map(|w| w / length);
        let (mut run, mut speeds, mut changes) = (0.0, 0.0, 0.0);
        for wave in &waves {
            let ([x, z], omega) = (wave.direction(), wave.angular_frequency());
            let share = share(wave) * (x * way[0] + z * way[1]).powi(2);
            run += share * omega / wave.wavenumber();
            speeds += share;
            changes += share * omega * omega;
        }
        // How often a place would break if every wave did.
        let often = (changes / speeds).sqrt() / std::f64::consts::TAU;
        let breaks = white / WHITE_FOR;
        let usual = speeds.sqrt();
        let wind = sea.wind.as_ref().map_or(DVec3::ZERO, |wind| {
            let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
            // Close above the water it is slower than at 10 m.
            0.7 * wind.wind_speed_10m * DVec3::new(sin, 0.0, -cos)
        });
        Some(Self {
            ocean,
            way,
            speed: run / speeds,
            level: usual * (2.0 * (often / breaks).ln().max(0.5)).sqrt(),
            usual,
            wind,
            seed: sea.wind.as_ref().map_or(0, |wind| wind.seed),
            places: BTreeMap::new(),
            until: f64::NEG_INFINITY,
        })
    }

    /// Water speed over crest speed from which a crest breaks here.
    pub fn level(&self) -> f64 {
        self.level / self.speed
    }

    /// The felt waves alone, which is what lumps leave and land on.
    pub fn ocean(&self) -> &GerstnerOcean {
        &self.ocean
    }

    pub fn wind(&self) -> DVec3 {
        self.wind
    }

    /// Everything that breaks after the last call and up to `until`, oldest first. A place that wasn't watched
    /// before is only watched from now on. After a jump back in time, or a long one ahead, all start anew.
    pub fn find(&mut self, watched: &[Watched], until: f64) -> Vec<Breaks> {
        if until < self.until {
            self.places.clear();
            self.until = f64::NEG_INFINITY;
        }
        let first = (self.until.max(until - 1.0) / LOOK).floor() as i64;
        let mut wanted = BTreeMap::new();
        for area in watched {
            let cells = |middle: f64| {
                ((middle - area.reach) / APART).ceil() as i64..=((middle + area.reach) / APART).floor() as i64
            };
            for i in cells(area.x) {
                for j in cells(area.z) {
                    let (x, z) = (i as f64 * APART - area.x, j as f64 * APART - area.z);
                    if x * x + z * z <= area.reach * area.reach {
                        let known = self.places.get(&(i, j)).copied();
                        wanted.insert((i, j), known.unwrap_or(Place { look: first, before: [f64::INFINITY; 2] }));
                    }
                }
            }
        }
        self.places = wanted;
        self.until = until;
        let mut found = Vec::new();
        let mut places = std::mem::take(&mut self.places);
        for (&cell, place) in &mut places {
            let mut random = Random::new(self.seed ^ cell.0 as u64, cell.1 as u64);
            // Off the lattice, or crests would break in rows. And looked at in turns, so that each picture does a share.
            let rests = [cell.0, cell.1].map(|n| (n as f64 + 0.8 * (random.next() - 0.5)) * APART);
            let phase = random.next();
            loop {
                let time = (place.look as f64 + phase) * LOOK;
                if time > until {
                    break;
                }
                let velocity = self.ocean.at_rest(rests, time).1;
                let now = velocity.x * self.way[0] + velocity.z * self.way[1];
                let [older, last] = place.before;
                // The fastest moment lies between these three looks, at the top of the parabola through them.
                if last >= older && last > now && last > 0.9 * self.level {
                    let bend = older - 2.0 * last + now;
                    let off = (0.5 * (older - now) / bend).clamp(-0.5, 0.5);
                    let most = last - 0.25 * (older - now) * off;
                    if most > self.level && most.is_finite() {
                        let at = time + (off - 1.0) * LOOK;
                        found.push(self.breaks(cell, place.look, rests, at, (most - self.level) / self.usual));
                    }
                }
                place.before = [last, now];
                place.look += 1;
            }
        }
        self.places = places;
        found.sort_by(|a, b| a.lump.born.total_cmp(&b.lump.born));
        found
    }

    /// `over` says by how many standard deviations the water there is faster than it has to be.
    fn breaks(&self, cell: (i64, i64), look: i64, rests: [f64; 2], born: f64, over: f64) -> Breaks {
        let (moved, velocity) = self.ocean.at_rest(rests, born);
        let seed = (cell.0 as u64).wrapping_mul(0x9e37_79b9) ^ (cell.1 as u64).wrapping_mul(0x85eb_ca6b);
        let mut random = Random::new(self.seed ^ seed, look as u64);
        let mut within = |low: f64, high: f64| low + (high - low) * random.next();
        let way = DVec3::new(velocity.x, 0.0, velocity.z).normalize_or_zero();
        // On average a random sea is over a level by its deviation divided by the level, both counted in deviations.
        let strong = (over * self.level / self.usual).min(3.0);
        let deep = LOOSENED * self.speed * self.speed / GRAVITY;
        let amount = APART * APART * deep * (0.3 + 0.7 * strong) * within(0.7, 1.3);
        // Churned upward by a part of its own speed. Gravity limits it, so small waves throw less high.
        let up = self.speed * within(0.10, 0.18) * (0.8 + 0.3 * strong);
        let lump = Lump {
            born,
            place: DVec3::new(rests[0], 0.0, rests[1]) + moved + 0.05 * DVec3::Y,
            speed: self.speed * within(0.85, 1.05) * way + up * DVec3::Y,
            // It rolls forward over the crest.
            spin: DVec3::Y.cross(way) * within(2.0, 5.0),
            reach: DVec3::Y.cross(way) * APART * within(0.4, 0.65),
            amount,
            // Fresh breakers are about half air.
            air: amount * within(0.7, 1.1),
            spread: up * within(0.3, 0.5),
            wind: self.wind,
            drag: 0.25,
            cause: Cause::Broke,
            seed: (within(0.0, 1.0) * f64::from(u32::MAX)) as u32,
        };
        let lands = lump.lands(&self.ocean, LONGEST).unwrap_or(born + LONGEST);
        Breaks { lump, lands, rests }
    }
}

/// The open sea's crests with the book of what they lost and got back.
#[derive(Clone, Debug)]
pub struct BreakingSea {
    pub crests: Crests,
    pub lumps: Lumps,
    /// Found, but not broken yet.
    coming: Vec<Breaks>,
    time: Option<f64>,
}

impl BreakingSea {
    pub fn new(crests: Crests) -> Self {
        Self { crests, lumps: Lumps::default(), coming: Vec::new(), time: None }
    }

    /// Goes on to `time`, in steps no longer than a second. Returns what changed at the surface, oldest first.
    pub fn go_on(&mut self, watched: &[Watched], time: f64) -> Vec<Change> {
        let before = self.time.replace(time);
        if before.is_none_or(|before| time < before) {
            (self.lumps, self.coming) = (Lumps::default(), Vec::new());
        }
        self.coming.extend(self.crests.find(watched, time + AHEAD));
        self.coming.sort_by(|a, b| a.lump.born.total_cmp(&b.lump.born));
        let due = self.coming.partition_point(|breaks| breaks.lump.born <= time);
        let mut changes = Vec::new();
        for Breaks { lump, lands, rests } in self.coming.drain(..due) {
            // What comes down first makes room.
            Self::land(&mut self.lumps, &self.crests, lump.born, &mut changes);
            if self.lumps.tear(Form::Sea, lump, Some(lands)).is_some() {
                changes.push(Change::Tore { rests, lump, lands });
            }
        }
        Self::land(&mut self.lumps, &self.crests, time, &mut changes);
        changes
    }

    fn land(lumps: &mut Lumps, crests: &Crests, until: f64, changes: &mut Vec<Change>) {
        let due = |lands: Option<f64>| lands.filter(|lands| *lands <= until);
        let mut down: Vec<_> = lumps.flying().iter().filter_map(|f| Some((f.id, due(f.lands)?))).collect();
        down.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (id, at) in down {
            if let Some(landed) = lumps.land(id, 1.0, Form::Sea, at) {
                let rests = crests.ocean.rests(landed.place.x, landed.place.z, at);
                changes.push(Change::Landed { rests, landed, at });
            }
        }
    }

    /// What is in the air, each with where the water under it rests when there are no waves.
    pub fn flying(&self) -> Vec<([f64; 2], Flight)> {
        let Some(time) = self.time else { return Vec::new() };
        let under = |flight: &Flight| {
            let place = flight.lump.at(time).0;
            (self.crests.ocean.rests(place.x, place.z, time), *flight)
        };
        self.lumps.flying().iter().map(under).collect()
    }

    /// When it was last asked.
    pub fn time(&self) -> Option<f64> {
        self.time
    }

    /// Height of the open sea without its short waves.
    pub fn height(&self, x: f64, z: f64, time: f64) -> f64 {
        self.crests.ocean.sample(x, z, time).height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crests(wind: f64) -> Crests {
        let mut sea = SeaState::from_ron(include_str!("../../../scenarios/seas_strong.sea.ron")).unwrap();
        sea.wind.as_mut().unwrap().wind_speed_10m = wind;
        Crests::new(&sea, whitecap_coverage(wind)).unwrap()
    }
    const HERE: Watched = Watched { x: 500.0, z: -300.0, reach: 70.0 };

    /// As often as the measured share of white needs.
    #[test]
    fn as_much_breaks_as_is_measured() {
        for wind in [10.0, 15.0, 22.0] {
            let mut crests = crests(wind);
            let mut count = 0;
            for second in 0..400 {
                count += crests.find(&[HERE], f64::from(second)).len();
            }
            let white = count as f64 / 400.0 / crests.places.len() as f64 * WHITE_FOR;
            println!(
                "{wind} m/s: level {:.2}, {:.3} white, crests run at {:.1} m/s",
                crests.level(),
                white,
                crests.speed
            );
            let wanted = whitecap_coverage(wind);
            assert!((0.6..1.5).contains(&(white / wanted)), "{white} of the sea is white, not {wanted}");
        }
    }

    #[test]
    fn the_same_breaks_however_often_it_is_asked() {
        let (mut often, mut seldom) = (crests(18.0), crests(18.0));
        // Both start at the same moment.
        let mut a = often.find(&[HERE], 1.0);
        let mut b = seldom.find(&[HERE], 1.0);
        for n in 1..=600 {
            a.extend(often.find(&[HERE], 1.0 + f64::from(n) / 60.0));
        }
        for n in 1..=10 {
            b.extend(seldom.find(&[HERE], 1.0 + f64::from(n)));
        }
        a.sort_by(|a, b| a.lump.born.total_cmp(&b.lump.born));
        assert!(a.len() > 20 && a == b, "{} and {}", a.len(), b.len());
    }

    #[test]
    fn the_same_breaks_after_going_back() {
        let mut crests = crests(18.0);
        let mut all = || (0..10).flat_map(|n| crests.find(&[HERE], 20.0 + f64::from(n))).collect::<Vec<_>>();
        let (first, again) = (all(), all());
        assert!(first.len() > 20 && first == again, "{} and {}", first.len(), again.len());
    }

    /// Water leaves, flies and comes back, and none is made up.
    #[test]
    fn the_book_balances() {
        let mut sea = BreakingSea::new(crests(22.0));
        let (mut tore, mut landed, mut flights, mut most) = (0.0, 0.0, Vec::new(), 0);
        for n in 0..3600 {
            let time = f64::from(n) / 60.0;
            for change in sea.go_on(&[HERE], time) {
                match change {
                    Change::Tore { lump, .. } => {
                        assert!(lump.born <= time && lump.born > time - 0.1 || n == 0);
                        tore += lump.amount;
                    }
                    Change::Landed { landed: l, at, rests } => {
                        landed += l.amount;
                        flights.push(at);
                        let there = DVec3::new(rests[0], 0.0, rests[1]) + sea.crests.ocean.at_rest(rests, at).0;
                        assert!((there - l.place).length() < 0.1, "{there} is not where {} landed", l.place);
                    }
                }
            }
            most = most.max(sea.lumps.flying().len());
            assert!((tore - landed - sea.lumps.amount()).abs() < 1e-6);
            assert!(sea.lumps.made_up().abs() < 1e-6);
        }
        println!("{tore:.0} m³ tore off, {} lumps came down, {most} at most in the air", flights.len());
        assert!(flights.len() > 500 && most < Lumps::MOST / 2);
    }

    #[test]
    fn a_calm_never_breaks() {
        assert!(Crests::new(&SeaState::default(), 0.0).is_none());
        assert!(Crests::new(&SeaState::default(), 0.1).is_none());
    }
}
