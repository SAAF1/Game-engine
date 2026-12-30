//! Gate 8: a person on the floating test hull in the gates' rough sea, among loose crates.
//! `eng-sim` runs the same thing from a scenario file. This one needs no other lane's code but waves.

mod common;
use common::*;
use eng_core::*;
use eng_ocean::{GerstnerOcean, HullFloat, SeaState, WaterBelow, WaterSample, WaterSurface, buoyancy};
use eng_physics::*;

const HULL_MASS: f64 = 3_500_000.0;
/// The hull's origin is on the deck, and it floats this high.
const FREEBOARD: f64 = 9.0 - 4.36;

/// Waves that lift a hull but don't push her, like before eng-ocean knew the push. She pitches and rolls more in it.
struct OnlyLifts(GerstnerOcean);

impl WaterSurface for OnlyLifts {
    fn sample(&self, x: f64, z: f64, t: f64) -> WaterSample {
        self.0.sample(x, z, t)
    }

    fn below(&self, x: f64, z: f64, t: f64, _: f64, _: f64) -> WaterBelow {
        WaterBelow { velocity: self.sample(x, z, t).velocity, wave_pressure: DVec3::ZERO }
    }
}

struct Voyage {
    world: World,
    sea: Box<dyn WaterSurface>,
    float: HullFloat,
    hull: BodyId,
    /// When in the life of the sea it begins, seconds. Each voyage meets different waves.
    start: f64,
    crates: Vec<BodyId>,
    person: CharacterId,
    tick: u32,
    airborne: u32,
    tilt: f64,
}

impl Voyage {
    fn new(standing_at: DVec3, waves: f64, start: f64) -> Self {
        let mut sea = SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap();
        // As rough as the sea of the gates in `sandboxes/naval`.
        for wave in &mut sea.waves {
            wave.amplitude *= 2.0 * waves;
            wave.heading_deg -= 40.0;
        }
        let columns = HullFloat::box_columns(DVec3::new(-7.0, -9.0, -28.0), DVec3::new(7.0, 0.0, 28.0), 4, 15);
        let mut world = World::new();
        let hull = world.add_body(&test_hull(BodyKind::Dynamic)).unwrap();
        let ride = |world: &mut World, id| {
            let mut pose = world.body(id).unwrap().pose;
            pose.position.y += FREEBOARD;
            world.set_pose(id, pose).unwrap();
        };
        ride(&mut world, hull);
        let crates = add_crates(&mut world);
        for id in &crates {
            ride(&mut world, *id);
        }
        let position = standing_at + DVec3::Y * FREEBOARD;
        let person = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position };
        let person = world.add_character(&person).unwrap();
        Self {
            world,
            sea: Box::new(GerstnerOcean::new(sea).unwrap()),
            float: HullFloat { columns, drag_vertical: 0.8, drag_horizontal: 0.15, slices: None },
            hull,
            crates,
            person,
            // The sea of the gates begins here.
            start: start + 96.0,
            tick: 0,
            airborne: 0,
            tilt: 0.0,
        }
    }

    /// Returns where the feet are, in the space of the deck.
    fn step(&mut self) -> DVec3 {
        let hull = self.world.body(self.hull).unwrap();
        let mut forces = Vec::new();
        let t = self.start + f64::from(self.tick) * DT;
        buoyancy(&*self.sea, &self.float, HULL_MASS, &hull.pose, hull.center_of_mass, &hull.motion, t, &mut forces);
        for force in forces {
            self.world.add_force(self.hull, force).unwrap();
        }
        self.world.step().unwrap();
        self.tick += 1;
        let person = self.world.character(self.person).unwrap();
        self.airborne += u32::from(!person.grounded);
        let deck = self.world.body(self.hull).unwrap().pose;
        self.tilt = self.tilt.max((deck.rotation * DVec3::Y).y.acos().to_degrees());
        let feet = deck.point_to_local(person.position);
        assert!(
            feet.y > -0.02 && feet.x.abs() < 6.52 && feet.z.abs() < 27.52,
            "fell off or through at {t:.1} s: {feet}"
        );
        feet
    }

    fn walk(&mut self, x: f64, z: f64) {
        let input = CharacterInput { walk: DVec3::new(x, 0.0, z), ..Default::default() };
        self.world.set_character_input(self.person, input).unwrap();
    }
}

/// Stands for 30 s, then walks for 30 s, and so on. Returns every stand that drifted too far.
/// `waves` is how high the waves are, compared with the test sea.
fn voyage(standing_at: DVec3, minutes: u32, waves: f64, start: f64) -> Vec<String> {
    let mut voyage = Voyage::new(standing_at, waves, start);
    for _ in 0..ticks(5.0) {
        voyage.step();
    }
    let (mut report, mut failed, mut walked) = (String::new(), Vec::new(), 0.0);
    for minute in 0..minutes {
        let spot = voyage.step();
        let drift = (0..ticks(30.0)).map(|_| (voyage.step() - spot).length()).fold(0.0, f64::max);
        let stand = format!("\n    at ({:.2}, {:.2}): {:.1} mm", spot.x, spot.z, drift * 1e3);
        report += &stand;
        if drift > 0.05 {
            failed.push(format!("{waves} x the sea from {start} s, minute {minute}{stand}"));
        }
        // Round in circles, into the crates and the sides.
        let mut last = voyage.step();
        for tick in 0..ticks(30.0) {
            let heading = f64::from(tick) * DT * 0.2 + f64::from(minute);
            voyage.walk(1.4 * heading.cos(), 1.4 * heading.sin());
            let feet = voyage.step();
            walked += (feet - last).length();
            last = feet;
        }
        voyage.walk(0.0, 0.0);
    }
    let share = walked / (f64::from(minutes) * 30.0 * 1.4);
    println!(
        "{minutes} min in {waves} x the test sea from {start} s: tilt up to {:.1} degrees, not grounded for {} of {} ticks, \
         walked {walked:.0} m ({:.0}% of what's possible), drift over 30 s of standing{report}",
        voyage.tilt,
        voyage.airborne,
        voyage.tick,
        share * 100.0
    );
    assert!(voyage.airborne * 100 < voyage.tick, "in the air more than 1% of the time");
    assert!(share > 0.4, "hardly walked");
    failed
}

const NO_FAILURES: [String; 0] = [];

#[test]
fn a_minute_at_sea() {
    assert_eq!(voyage(DVec3::new(5.0, 0.0, -20.0), 1, 1.0, 0.0), NO_FAILURES);
}

/// In a flat calm a ship that isn't loaded evenly comes to rest a little tilted, and what stands on her stays put.
#[test]
fn nothing_creeps_on_a_calm_ship() {
    let mut desc = test_hull(BodyKind::Dynamic);
    let middle = DVec3::new(0.02, -5.0, 0.3);
    desc.center_of_mass = Some(middle);
    for heading in [0.0, 2.0] {
        let mut world = World::new();
        let turned = DQuat::from_rotation_y(heading);
        desc.pose = Pose { position: DVec3::Y * FREEBOARD, rotation: turned };
        let hull = world.add_body(&desc).unwrap();
        let crates = [(-4.0, -20.0), (4.0, -20.0), (0.0, 0.0), (-4.0, 20.0), (4.0, 20.0)].map(|(x, z)| {
            let place = desc.pose.point_to_world(DVec3::new(x, 0.4, z));
            let place = Pose { position: place, rotation: turned };
            world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), place, 20.0)).unwrap()
        });
        let columns = HullFloat::box_columns(DVec3::new(-7.0, -9.0, -28.0), DVec3::new(7.0, 0.0, 28.0), 4, 15);
        let float = HullFloat { columns, drag_vertical: 0.8, drag_horizontal: 0.15, slices: None };
        let sea = GerstnerOcean::new(SeaState::default()).unwrap();
        let float_for = |world: &mut World, seconds| {
            for _ in 0..ticks(seconds) {
                let ship = world.body(hull).unwrap();
                let mut forces = Vec::new();
                buoyancy(&sea, &float, HULL_MASS, &ship.pose, ship.center_of_mass, &ship.motion, 0.0, &mut forces);
                for force in forces {
                    world.add_force(hull, force).unwrap();
                }
                world.step().unwrap();
            }
            let ship = world.body(hull).unwrap().pose;
            crates.map(|id| ship.point_to_local(world.body(id).unwrap().pose.position))
        };
        let before = float_for(&mut world, 60.0);
        let after = float_for(&mut world, 60.0);
        let crept = before.iter().zip(after).map(|(a, b)| (b - *a).length()).fold(0.0, f64::max);
        println!("heading {heading}: crates crept up to {:.3} mm in a minute", crept * 1e3);
        assert!(crept < 0.001, "crept {} mm in a minute", crept * 1e3);
    }
}

/// Five minutes from each place, each with other waves.
fn voyages<const N: usize>(places: [(f64, f64); N], waves: f64) {
    let failed: Vec<String> = std::thread::scope(|scope| {
        let mut start = 0.0;
        let voyages = places.map(|(x, z)| {
            start += 97.0;
            scope.spawn(move || voyage(DVec3::new(x, 0.0, z), 5, waves, start))
        });
        voyages.into_iter().flat_map(|v| v.join().unwrap()).collect()
    });
    assert_eq!(failed, NO_FAILURES);
}

/// Some start right beside the crates or the side.
#[test]
#[ignore = "long: run with --ignored"]
fn five_minutes_at_sea() {
    voyages(
        [(5.0, -20.0), (0.0, 3.0), (-6.45, 25.0), (3.5, 10.0), (0.0, -9.0), (6.4, 5.0), (3.5, 0.0), (2.8, 0.0)],
        1.0,
    );
}

/// The test hull tilts up to 12 degrees in the sea above, and up to 48 in this one.
#[test]
#[ignore = "long: run with --ignored"]
fn five_minutes_in_a_wilder_sea() {
    voyages([(5.0, -20.0), (-6.0, 25.0), (0.0, -9.0), (3.5, 0.0)], 2.5);
}

/// Stands for `seconds` where the stacks come down. Returns how far the person moved and how deep a crate
/// got into them, metres (negative if none came near).
fn beside_the_stacks(x: f64, z: f64, start: f64, waves: f64, seconds: f64) -> (f64, f64) {
    let mut voyage = Voyage::new(DVec3::new(x, 0.0, z), waves, start);
    let spot = voyage.step();
    let (mut drift, mut deepest) = (0.0f64, f64::MIN);
    for _ in 0..ticks(seconds) {
        drift = drift.max((voyage.step() - spot).length());
        let up = voyage.world.body(voyage.hull).unwrap().pose.rotation * DVec3::Y;
        for id in &voyage.crates {
            deepest = deepest.max(overlap(&voyage.world, voyage.person, up, *id));
        }
    }
    (drift, deepest)
}

/// A hard knock, found by trying many places and times. A crate off the top of a stack gets 3 cm into the person.
#[test]
fn a_crate_off_the_top_of_a_stack_does_not_move_anyone() {
    let (drift, deepest) = beside_the_stacks(-5.5, 0.0, 16.0, 1.0, 12.0);
    assert!(deepest > 0.01, "the crate didn't hit them: {deepest}");
    assert!(drift <= 0.05, "moved {drift} m");
}

/// Crates fall on people and come to rest against them. Neither moves someone who stands still.
#[test]
#[ignore = "long: run with --ignored"]
fn crates_that_lean_on_people_do_not_move_them() {
    let mut cases = Vec::new();
    for start in [0.0, 13.0, 26.0, 39.0, 52.0, 65.0] {
        for x in [-5.5, -4.0, -3.0, -2.75, 0.0, 2.75, 3.0, 4.0, 5.5] {
            cases.extend([0.0, 0.3].map(|z| (x, z, start)));
        }
    }
    let results: Vec<_> = std::thread::scope(|scope| {
        let workers = cases.chunks(cases.len().div_ceil(4));
        let workers = workers.map(|part| {
            scope.spawn(move || {
                part.iter().map(|&(x, z, t)| (x, z, t, beside_the_stacks(x, z, t, 1.0, 35.0))).collect::<Vec<_>>()
            })
        });
        let workers: Vec<_> = workers.collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    // A crate that rests on someone may leave the slop of a millimetre.
    let touched = results.iter().filter(|r| r.3.1 > -0.002).count();
    let worst = results.iter().map(|r| r.3.0).fold(0.0, f64::max);
    let deepest = results.iter().map(|r| r.3.1).fold(f64::MIN, f64::max);
    println!(
        "{} stands beside the stacks: a crate touched {touched}, worst drift {:.1} mm, deepest crate {:.1} mm",
        results.len(),
        worst * 1e3,
        deepest * 1e3
    );
    let failed: Vec<_> = results.iter().filter(|r| r.3.0 > 0.05).collect();
    println!("{} over 5 cm", failed.len());
    assert!(touched >= 30, "only {touched} were touched by a crate");
    assert!(failed.is_empty(), "{failed:?}");
}

/// Jumps 40 times. Returns the furthest landing from the place of the jump on the deck, and from where it would be
/// if nothing but gravity acted on the way, metres.
fn jumps(mut voyage: Voyage) -> (f64, f64) {
    let (mut worst, mut worst_flight) = (0.0f64, 0.0f64);
    for jump in 0..40 {
        let from = (0..15 + jump % 7 * 5).map(|_| voyage.step()).last().unwrap();
        let input = |jump| CharacterInput { walk: DVec3::ZERO, jump, ..Default::default() };
        let person = |voyage: &Voyage| voyage.world.character(voyage.person).unwrap();
        voyage.world.set_character_input(voyage.person, input(true)).unwrap();
        let start = person(&voyage).position;
        let hull = voyage.world.body(voyage.hull).unwrap();
        let speed = hull.motion.at(start, hull.center_of_mass);
        voyage.step();
        voyage.world.set_character_input(voyage.person, input(false)).unwrap();
        let (mut top, mut landed, mut last) = (0.0f64, None, from);
        for tick in 2..=61 {
            last = voyage.step();
            top = top.max(last.y);
            if landed.is_none() && person(&voyage).grounded {
                landed = Some(person(&voyage).position - start - speed * f64::from(tick) * DT);
            }
        }
        assert!(top > 0.2, "jump {jump} only got {top} m up");
        assert!(person(&voyage).grounded, "jump {jump} never landed");
        let off = landed.unwrap();
        worst_flight = worst_flight.max(off.x.hypot(off.z));
        worst = worst.max((last - from).length());
    }
    println!("40 jumps at sea: landed up to {worst:.3} m away on deck, {worst_flight:.3} m from free flight");
    (worst, worst_flight)
}

#[test]
fn every_jump_at_sea_happens_and_lands_nearby() {
    let mut voyage = Voyage::new(DVec3::new(5.0, 0.0, -20.0), 1.0, 0.0);
    let sea = SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap();
    (voyage.sea, voyage.start) = (Box::new(OnlyLifts(GerstnerOcean::new(sea).unwrap())), 0.0);
    assert!(jumps(voyage).0 < 0.3);
}

/// In the gates' sea the deck itself moves on under someone in the air, so they land further from where they jumped.
/// The jump must still be the free flight of a body.
#[test]
fn a_jump_in_the_rough_sea_is_a_free_flight() {
    let (_, from_free_flight) = jumps(Voyage::new(DVec3::new(5.0, 0.0, -20.0), 1.0, 0.0));
    assert!(from_free_flight < 0.05, "{from_free_flight} m");
}
