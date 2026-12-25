//! The scenario runner on fake physics, plus a scripted world for the things fakes can't do.

use eng_core::*;
use eng_ocean::*;
use eng_physics::fake::FakeWorld;
use eng_physics::*;
use eng_sim::*;
use std::path::{Path, PathBuf};

fn scenario(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(name)
}

/// The renderer keeps the simulation in a Bevy resource. Checked here because this crate builds in seconds.
#[test]
fn the_renderer_can_hold_the_real_simulation() {
    fn fits<S: SimApi + Send + Sync + 'static>() {}
    fits::<Sim>();
}

#[test]
fn the_example_floats_fires_and_repeats_exactly() {
    let once = || {
        let mut sim = Runner::<FakeWorld>::load(&scenario("raft.scenario.ron")).unwrap();
        play(&mut sim, 10.0).unwrap().0
    };
    let report = once();
    assert_eq!(report, once());
    let raft = &report.floats[0];
    assert!(raft.calm_height.unwrap().abs() < 1e-9);
    assert!(raft.max_error_m.unwrap() < 3.0, "{raft:?}");
    assert_eq!((report.ticks, report.shots.fired), (600, 1));
}

#[test]
fn a_raft_rests_at_the_calculated_height_in_calm_water() {
    let ocean = |_| Ok(Box::new(FlatWater::default()) as Box<dyn WaterSurface>);
    let float: Buoyancy = |water, hull, mass, pose, center, motion, t, out| {
        out.clear();
        for c in &hull.columns {
            let p = pose.point_to_world(c.bottom);
            let depth = (water.sample(p.x, p.z, t).height - p.y).clamp(0.0, c.height);
            let drag = motion.at(p, center) * mass / hull.columns.len() as f64;
            out.push(ForceAt { force: DVec3::Y * WATER_DENSITY * GRAVITY * c.area * depth - drag, point: p });
        }
    };
    let mut sim = Runner::with(&scenario("raft.scenario.ron"), FakeWorld::default(), ocean, float).unwrap();
    // The shot at 2 s only pushes it backwards.
    let raft = &play(&mut sim, 10.0).unwrap().0.floats[0];
    assert!(raft.max_error_m.unwrap() < 1e-3, "{raft:?}");
}

#[test]
fn a_ball_gets_the_ships_velocity_and_the_ship_gets_the_recoil() {
    let mut sim = Runner::<FakeWorld>::load(&scenario("raft.scenario.ron")).unwrap();
    (0..120).for_each(|_| sim.step().unwrap());
    let raft = |sim: &Runner<FakeWorld>| sim.physics().body(sim.bodies()[0]).unwrap().motion.linear;
    let before = raft(&sim);
    assert!(before.y.abs() > 0.01, "the raft should be bobbing: {before}");
    assert!(sim.frame().projectiles.is_empty());
    sim.step().unwrap();
    assert_eq!(sim.frame().projectiles.len(), 1);
    let shot = &sim.flights()[0];
    assert!((shot.velocity - (before + DVec3::new(0.0, 0.0, -400.0))).length() < 1e-9);
    // 14.5 kg at 400 m/s against 65.6 t is 88 mm/s. Water moving at up to 1.5 m/s drags it by at most 4 mm/s in a step.
    assert!((raft(&sim).z - before.z - 14.5 * 400.0 / 65600.0).abs() < 4e-3);
}

#[test]
fn people_walk_when_told() {
    let mut sim = Runner::<FakeWorld>::load(&scenario("fake.scenario.ron")).unwrap();
    let start = sim.frame().characters[0].value.position;
    (0..180).for_each(|_| sim.step().unwrap());
    let walked = sim.frame().characters[0].value.position - start;
    // From tick 60 to tick 180.
    assert!((walked - DVec3::new(0.0, 0.0, -2.8)).length() < 1e-9, "{walked}");
}

#[test]
fn a_ball_that_sinks_is_removed() {
    let mut sim = Runner::<FakeWorld>::load(&scenario("raft.scenario.ron")).unwrap();
    (0..180).for_each(|_| sim.step().unwrap());
    assert_eq!(sim.frame().projectiles.len(), 1);
    (0..200).for_each(|_| sim.step().unwrap());
    assert!(sim.frame().projectiles.is_empty());
}

#[test]
fn numbers_that_break_stop_the_run() {
    let ocean = |_| Ok(Box::new(FlatWater::default()) as Box<dyn WaterSurface>);
    let float: Buoyancy = |_, _, _, _, _, _, _, out| {
        *out = vec![ForceAt { force: DVec3::NAN, point: DVec3::ZERO }];
    };
    let mut sim = Runner::with(&scenario("raft.scenario.ron"), FakeWorld::default(), ocean, float).unwrap();
    let error = sim.step().unwrap_err().to_string();
    assert!(error.contains("`raft`") && error.contains("0.017 s"), "{error}");
}

/// Fake physics with one invisible wall that a ball hits, so impacts and expected hits can be tested.
/// The wall belongs to the crate and faces +Z, `WALL` metres in front of it.
#[derive(Default)]
struct WallWorld {
    inner: FakeWorld,
    bodies: Vec<(BodyId, Layer)>,
    contacts: Vec<Contact>,
    steps: u32,
    /// Holds the crate up.
    weightless: bool,
}

const WALL: f64 = -100.0;

impl WallWorld {
    fn wall_z(&self) -> f64 {
        self.body(self.bodies[1].0).unwrap().pose.position.z + WALL
    }
}

impl PhysicsApi for WallWorld {
    fn add_body(&mut self, desc: &BodyDesc) -> Result<BodyId, PhysicsError> {
        let id = self.inner.add_body(desc)?;
        self.bodies.push((id, desc.layer));
        Ok(id)
    }
    fn remove_body(&mut self, id: BodyId) -> Result<(), PhysicsError> {
        self.bodies.retain(|b| b.0 != id);
        self.inner.remove_body(id)
    }
    fn body(&self, id: BodyId) -> Result<BodyState, PhysicsError> {
        self.inner.body(id)
    }
    fn set_pose(&mut self, id: BodyId, pose: Pose) -> Result<(), PhysicsError> {
        self.inner.set_pose(id, pose)
    }
    fn set_motion(&mut self, id: BodyId, motion: Motion) -> Result<(), PhysicsError> {
        self.inner.set_motion(id, motion)
    }
    fn move_kinematic(&mut self, id: BodyId, target: Pose) -> Result<(), PhysicsError> {
        self.inner.move_kinematic(id, target)
    }
    fn add_force(&mut self, id: BodyId, force: ForceAt) -> Result<(), PhysicsError> {
        self.inner.add_force(id, force)
    }
    fn add_impulse(&mut self, id: BodyId, impulse: ForceAt) -> Result<(), PhysicsError> {
        self.inner.add_impulse(id, impulse)
    }
    fn cast_ray(&self, from: DVec3, to: DVec3, ignore: &[BodyId]) -> Option<RayHit> {
        let body = self.bodies[1].0;
        let share = (self.wall_z() - from.z) / (to.z - from.z);
        let point = from.lerp(to, share);
        let hit = (0.0..=1.0).contains(&share) && !ignore.contains(&body);
        hit.then_some(RayHit { body, point, normal: DVec3::Z, distance: from.distance(point) })
    }
    fn add_character(&mut self, desc: &CharacterDesc) -> Result<CharacterId, PhysicsError> {
        self.inner.add_character(desc)
    }
    fn remove_character(&mut self, id: CharacterId) -> Result<(), PhysicsError> {
        self.inner.remove_character(id)
    }
    fn set_character_input(&mut self, id: CharacterId, input: CharacterInput) -> Result<(), PhysicsError> {
        self.inner.set_character_input(id, input)
    }
    fn character(&self, id: CharacterId) -> Result<CharacterState, PhysicsError> {
        self.inner.character(id)
    }
    fn step(&mut self) -> Result<(), PhysicsError> {
        let balls: Vec<_> = self.bodies.iter().filter(|b| b.1 == Layer::Projectile).map(|b| b.0).collect();
        let before: Vec<_> = balls.iter().map(|b| self.body(*b).unwrap().pose.position).collect();
        let wall_before = self.wall_z();
        if self.weightless {
            let up = ForceAt { force: DVec3::Y * GRAVITY * 20.0, point: DVec3::ZERO };
            self.add_force(self.bodies[1].0, up)?;
        }
        self.inner.step()?;
        self.contacts.clear();
        self.steps += 1;
        // The crate starts 30 mm deep in the raft for a third of a second.
        let depth = if self.steps <= 20 { 0.03 } else { 0.002 };
        let (raft, crate_) = (self.bodies[0].0, self.bodies[1].0);
        let (point, normal) = (DVec3::ZERO, DVec3::Y);
        self.contacts.push(Contact { a: raft, b: crate_, point, normal, depth, impulse: 1.0, started: false });
        for (ball, before) in balls.into_iter().zip(before) {
            let after = self.body(ball)?.pose.position;
            let (gap, next) = (before.z - wall_before, after.z - self.wall_z());
            if gap > 0.0 && next <= 0.0 {
                // Like Jolt, report the point on the wall as it stands after the step.
                let share = gap / (gap - next);
                let wall_moved = self.body(self.bodies[1].0)?.motion.linear * DT;
                let point = before.lerp(after, share) + wall_moved * (1.0 - share);
                // Two contact points, and a normal pointing the unhelpful way.
                let contact = Contact {
                    a: ball,
                    b: self.bodies[1].0,
                    point,
                    normal: DVec3::NEG_Z,
                    depth: 0.03,
                    impulse: 100.0,
                    started: true,
                };
                self.contacts.extend([contact, contact]);
            }
        }
        Ok(())
    }
    fn contacts(&self) -> &[Contact] {
        &self.contacts
    }
}

#[test]
fn a_shot_is_compared_with_where_it_should_have_hit() {
    let ocean = |_| Ok(Box::new(FlatWater::default()) as Box<dyn WaterSurface>);
    let still: Buoyancy = |_, _, mass, _, _, motion, _, out| {
        // Holds the raft up and drives it forwards, so the ball inherits some speed.
        let push = DVec3::new(0.0, GRAVITY, -1.0) - DVec3::Y * motion.linear.y;
        *out = vec![ForceAt { force: push * mass, point: DVec3::ZERO }];
    };
    let mut sim = Runner::with(&scenario("raft.scenario.ron"), WallWorld::default(), ocean, still).unwrap();
    let mut recorder = Recorder::new(&sim);
    let mut impacts = Vec::new();
    for _ in 0..180 {
        sim.step().unwrap();
        recorder.observe(&sim).unwrap();
        impacts.extend(sim.frame().impacts.iter().cloned());
    }
    assert_eq!(impacts.len(), 1, "two contact points of one hit are one impact");
    assert_eq!((impacts[0].object.as_str(), impacts[0].impulse, impacts[0].normal), ("crate", 200.0, DVec3::Z));
    let report = recorder.report(&sim).unwrap();
    assert!(report.prop_contacts.settled == Depths::default(), "the run is too short to settle");
    let report = report.shots;
    assert_eq!((report.fired, report.on_target), (1, 1));
    // The wall belongs to the crate, which is falling at about 20 m/s by now, so this also tests a moving target.
    // Stepping gravity instead of solving it puts the ball half a step's fall too low: 2 cm after 0.25 s.
    assert!(report.max_error_m.unwrap() < 0.025, "{report:?}");
}

#[test]
fn contact_depths_are_sorted_by_time_and_speed() {
    // The crate isn't held up, so it falls away from the raft and is faster than 0.1 m/s from its first step.
    let mut sim = calm(&scenario("raft.scenario.ron"), WallWorld::default());
    let contacts = play(&mut sim, 10.0).unwrap().0.prop_contacts;
    // Tick 300 is the first settled one.
    assert_eq!((contacts.moving.samples, contacts.settled.samples), (600, 301));
    assert!((contacts.moving.max_mm - 30.0).abs() < 1e-9 && (contacts.settled.max_mm - 2.0).abs() < 1e-9);
    assert!((contacts.longest_over_20mm_s - 20.0 * DT).abs() < 1e-9);

    // A world where nothing falls has no moving crates.
    let mut sim = calm(&scenario("raft.scenario.ron"), WallWorld { weightless: true, ..WallWorld::default() });
    let contacts = play(&mut sim, 1.9).unwrap().0.prop_contacts;
    assert_eq!((contacts.moving.samples, contacts.settled.samples), (0, 0));
}

/// Nothing sinks, because every float is held up.
fn calm<P: PhysicsApi>(path: &Path, physics: P) -> Runner<P> {
    let hold: Buoyancy = |_, _, mass, _, _, _, _, out| {
        *out = vec![ForceAt { force: DVec3::Y * GRAVITY * mass, point: DVec3::ZERO }];
    };
    Runner::with(path, physics, |_| Ok(Box::new(FlatWater::default())), hold).unwrap()
}

#[test]
fn drift_counts_standing_time_only_and_a_jump_lasts_one_step() {
    // The raft slides away at 1 cm/s under a sailor whom the fake leaves where they are.
    let sea = scenario("calm.sea.ron");
    let text = std::fs::read_to_string(scenario("raft.scenario.ron")).unwrap();
    let text = text
        .replacen("\"m1.sea.ron\"", &format!("{:?}", sea.to_str().unwrap()), 1)
        .replacen("duration: 10.0", "duration: 60.0", 1)
        .replacen("motion: (linear: (0.0, 0.0, 0.0)", "motion: (linear: (0.0, 0.0, 0.01)", 1)
        .replacen(
            "characters: []",
            "characters: [(name: \"sailor\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (0.0, 0.5, 0.0)))]",
            1,
        )
        .replacen("events: [Fire(at: 2.0,", "events: [
            Walk(at: 10.0, character: \"sailor\", input: (walk: (1.0, 0.0, 0.0), jump: true)),
            Walk(at: 12.0, character: \"sailor\", input: (walk: (0.0, 0.0, 0.0), jump: false)),
            Fire(at: 59.0,", 1);
    let path = std::env::temp_dir().join(format!("eng-sim-drift-{}.scenario.ron", std::process::id()));
    std::fs::write(&path, text).unwrap();
    let mut sim = calm(&path, FakeWorld::default());
    std::fs::remove_file(&path).unwrap();

    let mut recorder = Recorder::new(&sim);
    let mut jumps = 0;
    for _ in 0..58 * 60 {
        sim.step().unwrap();
        recorder.observe(&sim).unwrap();
        jumps += u32::from(sim.inputs()[0].jump);
    }
    assert_eq!(jumps, 1);
    let sailor = &recorder.report(&sim).unwrap().characters[0];
    // The 2 m walk isn't drift; 30 s at 1 cm/s is.
    assert!((sailor.standing_drift_m.unwrap() - 0.3).abs() < 1e-6, "{sailor:?}");
    assert_eq!((sailor.standing_s, sailor.not_grounded, sailor.deck.as_deref()), (30.0, 0.0, Some("raft")));
}
