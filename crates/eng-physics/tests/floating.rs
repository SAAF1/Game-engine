//! Gate 8: a person on the floating test hull in the test sea, among loose crates.
//! `eng-sim` runs the same thing from a scenario file. This one needs no other lane's code but waves.

mod common;
use common::*;
use eng_core::*;
use eng_ocean::{GerstnerOcean, HullFloat, SeaState, WaterSurface, buoyancy};
use eng_physics::*;

const HULL_MASS: f64 = 3_500_000.0;
/// The hull's origin is on the deck, and it floats this high.
const FREEBOARD: f64 = 9.0 - 4.36;

struct Voyage {
    world: World,
    sea: GerstnerOcean,
    float: HullFloat,
    hull: BodyId,
    crates: Vec<BodyId>,
    person: CharacterId,
    tick: u32,
    airborne: u32,
    tilt: f64,
}

impl Voyage {
    fn new(standing_at: DVec3, waves: f64) -> Self {
        let mut sea = SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap();
        sea.waves.iter_mut().for_each(|w| w.amplitude *= waves);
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
            sea: GerstnerOcean::new(sea).unwrap(),
            float: HullFloat { columns, drag_vertical: 0.8, drag_horizontal: 0.15 },
            hull,
            crates,
            person,
            tick: 0,
            airborne: 0,
            tilt: 0.0,
        }
    }

    /// Returns where the feet are, in the space of the deck.
    fn step(&mut self) -> DVec3 {
        let hull = self.world.body(self.hull).unwrap();
        let mut forces = Vec::new();
        let t = f64::from(self.tick) * DT;
        let water: &dyn WaterSurface = &self.sea;
        buoyancy(water, &self.float, HULL_MASS, &hull.pose, hull.center_of_mass, &hull.motion, t, &mut forces);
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
        assert!(feet.y > -0.02 && feet.x.abs() < 6.8 && feet.z.abs() < 27.8, "fell off or through at {t:.1} s: {feet}");
        feet
    }

    /// Whether nothing is close enough to lean on the person as the ship rolls.
    fn has_room(&self, feet: DVec3) -> bool {
        let deck = self.world.body(self.hull).unwrap().pose;
        // From the middle of the body to the furthest corner of a crate, plus the person and a gap.
        let reach = 0.4 * 3f64.sqrt() + 0.3 + 0.1;
        let near = |id: &BodyId| {
            let p = deck.point_to_local(self.world.body(*id).unwrap().pose.position) - feet;
            p.x.hypot(p.z) < reach
        };
        // The insides of the sides are at 6.8 m and 27.8 m.
        feet.x.abs() < 6.0 && feet.z.abs() < 27.0 && !self.crates.iter().any(near)
    }

    fn walk(&mut self, x: f64, z: f64) {
        let input = CharacterInput { walk: DVec3::new(x, 0.0, z), jump: false };
        self.world.set_character_input(self.person, input).unwrap();
    }
}

/// The furthest anyone drifted in 30 s, metres, and in how many stands: with room around them, and
/// close to the ship's side or a crate.
#[derive(Default)]
struct Drift {
    free: (f64, u32),
    crowded: (f64, u32),
}

/// `waves` is how high the waves are, compared with the test sea.
/// Stands for 30 s, then walks for 30 s, and so on.
fn voyage(standing_at: DVec3, minutes: u32, waves: f64) -> Drift {
    let mut drift = Drift::default();
    let mut voyage = Voyage::new(standing_at, waves);
    for _ in 0..ticks(5.0) {
        voyage.step();
    }
    for minute in 0..minutes {
        let start = voyage.step();
        let (mut worst, mut free) = (0.0f64, voyage.has_room(start));
        for _ in 0..ticks(30.0) {
            let feet = voyage.step();
            worst = worst.max((feet - start).length());
            free &= voyage.has_room(feet);
        }
        let kind = if free { &mut drift.free } else { &mut drift.crowded };
        *kind = (kind.0.max(worst), kind.1 + 1);
        // Round in circles, into the crates and the sides.
        for tick in 0..ticks(30.0) {
            let heading = f64::from(tick) * DT * 0.2 + f64::from(minute);
            voyage.walk(1.4 * heading.cos(), 1.4 * heading.sin());
            voyage.step();
        }
        voyage.walk(0.0, 0.0);
    }
    let line = |(worst, stands): (f64, u32)| format!("{:.1} mm in {stands} stands", worst * 1e3);
    println!(
        "{minutes} min in {waves} x the test sea from {standing_at}: tilt up to {:.1} degrees, not grounded for {} of {} ticks, \
         drift over 30 s with room {}, beside the side or a crate {}",
        voyage.tilt,
        voyage.airborne,
        voyage.tick,
        line(drift.free),
        line(drift.crowded)
    );
    assert!(voyage.airborne * 100 < voyage.tick, "in the air more than 1% of the time");
    assert!(drift.free.0 <= 0.05);
    drift
}

#[test]
fn a_minute_at_sea() {
    assert_eq!(voyage(DVec3::new(5.0, 0.0, -20.0), 1, 1.0).free.1, 1);
}

#[test]
#[ignore = "long: run with --ignored"]
fn five_minutes_at_sea() {
    // In the last one the crates fall on the person, which shoves them well out of the way.
    let places = [(5.0, -20.0), (0.0, 3.0), (-6.0, 25.0), (3.5, 10.0), (0.0, -9.0), (6.0, 5.0), (3.5, 0.0)];
    let stands: u32 = std::thread::scope(|scope| {
        let voyages = places.map(|(x, z)| scope.spawn(move || voyage(DVec3::new(x, 0.0, z), 5, 1.0)));
        voyages.into_iter().map(|v| v.join().unwrap().free.1).sum()
    });
    assert!(stands >= 10, "only {stands} stands had room");
}

/// The test hull tilts 8 degrees in the test sea, so this one has room to spare.
#[test]
#[ignore = "long: run with --ignored"]
fn five_minutes_in_a_wilder_sea() {
    std::thread::scope(|scope| {
        for (x, z) in [(5.0, -20.0), (-6.0, 25.0), (0.0, -9.0)] {
            scope.spawn(move || voyage(DVec3::new(x, 0.0, z), 5, 2.5));
        }
    });
}
