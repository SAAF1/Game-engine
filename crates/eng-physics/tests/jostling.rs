//! Someone who walks about in the middle of loose crates, as roughly as they like.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

struct Crowd {
    world: World,
    crates: Vec<BodyId>,
    person: CharacterId,
    /// A simple repeatable source of numbers from 0 to 1.
    dice: u64,
}

impl Crowd {
    /// Ten crates packed around a person, in a pen of 4 x 4 m so they can't get away.
    fn new(seed: u64) -> Self {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        for (x, z, half) in [(2.1, 0.0, [0.1, 1.0, 2.2]), (-2.1, 0.0, [0.1, 1.0, 2.2])] {
            for turn in [0.0, std::f64::consts::FRAC_PI_2] {
                let rotation = DQuat::from_rotation_y(turn);
                let pose = Pose { position: rotation * DVec3::new(x, 1.0, z), rotation };
                let wall = body(BodyKind::Static, Layer::World, cuboid(half[0], half[1], half[2]), pose, 0.0);
                world.add_body(&wall).unwrap();
            }
        }
        let places = [(-1.5, -1.5), (-0.5, -1.5), (0.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (-0.5, 1.5), (0.5, 1.5)];
        let places = places.into_iter().chain([(1.5, 1.5), (-1.5, 0.0), (1.5, 0.0)]);
        let crates = places
            .map(|(x, z)| {
                let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(x, 0.41, z), 20.0);
                world.add_body(&desc).unwrap()
            })
            .collect();
        let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };
        let person = world.add_character(&desc).unwrap();
        Self { world, crates, person, dice: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1 }
    }

    fn roll(&mut self) -> f64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 11) as f64 / (1u64 << 53) as f64
    }

    fn input(&mut self, jumps: bool) {
        let (heading, stand, jump) = (self.roll() * std::f64::consts::TAU, self.roll() < 0.2, self.roll() < 0.3);
        let walk = if stand { DVec3::ZERO } else { DVec3::new(heading.cos(), 0.0, heading.sin()) * 1.4 };
        self.world
            .set_character_input(self.person, CharacterInput { walk, jump: jump && jumps, ..Default::default() })
            .unwrap();
    }

    fn speeds(&self) -> Vec<f64> {
        self.crates.iter().map(|id| self.world.body(*id).unwrap().motion.linear.length()).collect()
    }

    fn deepest(&self) -> f64 {
        self.crates.iter().map(|id| overlap(&self.world, self.person, DVec3::Y, *id)).fold(f64::MIN, f64::max)
    }
}

/// Runs `job` for every seed on four threads.
fn for_seeds<T: Send>(seeds: std::ops::Range<u64>, job: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let all: Vec<u64> = seeds.collect();
    std::thread::scope(|scope| {
        let job = &job;
        let parts = all.chunks(all.len().div_ceil(4));
        let parts: Vec<_> =
            parts.map(|part| scope.spawn(move || part.iter().map(|s| job(*s)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    })
}

#[test]
fn nobody_flings_a_crate_by_walking() {
    flings(0..8, 20.0);
}

#[test]
#[ignore = "long: run with --ignored"]
fn nobody_flings_a_crate_in_half_an_hour() {
    flings(0..16, 60.0);
}

/// Someone walks about for `seconds` with each seed, first without jumping and then with.
fn flings(seeds: std::ops::Range<u64>, seconds: f64) {
    for jumps in [false, true] {
        let flung = for_seeds(seeds.clone(), |seed| {
            let mut crowd = Crowd::new(seed);
            let mut flings = Vec::new();
            let mut before = crowd.speeds();
            for tick in 0..ticks(seconds) {
                if tick % 40 == 0 {
                    crowd.input(jumps);
                }
                crowd.world.step().unwrap();
                let after = crowd.speeds();
                for (i, (b, a)) in before.iter().zip(&after).enumerate() {
                    if *b < 2.0 && *a > 2.5 {
                        flings.push((seed, tick, i, (a * 10.0).round() / 10.0));
                    }
                }
                before = after;
            }
            flings
        });
        let flung: Vec<_> = flung.into_iter().flatten().collect();
        let minutes = (seeds.end - seeds.start) as f64 * seconds / 60.0;
        println!("{minutes:.1} minutes among crates, jumps {jumps}: {} flung", flung.len());
        assert!(flung.is_empty(), "(seed, step, crate, m/s): {flung:?}");
    }
}

#[test]
fn crates_do_not_stay_stuck_in_someone_who_stops() {
    stops(100..124);
}

#[test]
#[ignore = "long: run with --ignored"]
fn crates_do_not_stay_stuck_in_a_hundred_and_twenty_stops() {
    stops(100..220);
}

fn stops(seeds: std::ops::Range<u64>) {
    let deep = for_seeds(seeds, |seed| {
        let mut crowd = Crowd::new(seed);
        for tick in 0..ticks(4.0) {
            if tick % 40 == 0 {
                crowd.input(false);
            }
            crowd.world.step().unwrap();
        }
        crowd.world.set_character_input(crowd.person, CharacterInput::default()).unwrap();
        (0..ticks(3.0)).for_each(|_| crowd.world.step().unwrap());
        crowd.deepest()
    });
    let stuck: Vec<_> = deep.iter().filter(|d| **d > 0.01).map(|d| (d * 1e3).round()).collect();
    println!("{} of {} stops leave a crate over 10 mm deep: {stuck:?} mm", stuck.len(), deep.len());
    assert!(stuck.is_empty());
}

/// Crates that come down from the top of a stack at up to 9 m/s, turned anyhow, don't budge anyone.
#[test]
fn hard_knocks_do_not_move_someone_who_stands() {
    knocks(0..200);
}

#[test]
#[ignore = "long: run with --ignored"]
fn four_thousand_hard_knocks() {
    knocks(1000..5000);
}

fn knocks(seeds: std::ops::Range<u64>) {
    let results = for_seeds(seeds, |seed| {
        let mut crowd = Crowd::new(seed);
        for id in std::mem::take(&mut crowd.crates) {
            crowd.world.remove_body(id).unwrap();
        }
        let (around, above) = (crowd.roll() * std::f64::consts::TAU, 0.3 + 2.2 * crowd.roll());
        let from = DVec3::new(around.cos(), 0.0, around.sin()) * 1.2 + DVec3::Y * above;
        let aim =
            DVec3::Y * (0.2 + 1.5 * crowd.roll()) + DVec3::new(-around.sin(), 0.0, around.cos()) * 0.3 * crowd.roll();
        let [x, y, z] = [(); 3].map(|()| crowd.roll() * 6.0);
        let turn = DQuat::from_rotation_x(x) * DQuat::from_rotation_y(y) * DQuat::from_rotation_z(z);
        let pose = Pose { position: from, rotation: turn };
        let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0);
        desc.motion.linear = (aim - from).normalize() * (3.0 + 6.0 * crowd.roll());
        crowd.crates = vec![crowd.world.add_body(&desc).unwrap()];
        let (mut moved, mut deepest) = (0.0f64, f64::MIN);
        for _ in 0..ticks(2.0) {
            crowd.world.step().unwrap();
            moved = moved.max(crowd.world.character(crowd.person).unwrap().position.length());
            deepest = deepest.max(crowd.deepest());
        }
        (deepest, moved, seed)
    });
    let deepest = results.iter().map(|r| r.0).fold(f64::MIN, f64::max);
    let hits = results.iter().filter(|r| r.0 > 0.0).count();
    let moved: Vec<_> = results.iter().filter(|r| r.1 > 0.05).collect();
    println!("{hits} hits by crates: deepest {:.0} mm, {} people moved over 5 cm", deepest * 1e3, moved.len());
    assert!(hits * 2 > results.len(), "most of them should hit");
    assert!(moved.is_empty(), "(depth, moved, seed): {moved:.3?}");
}
