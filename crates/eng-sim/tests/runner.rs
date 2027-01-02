//! The scenario runner on fake physics, plus a scripted world for the things fakes can't do.

use eng_core::*;
use eng_ocean::*;
use eng_physics::fake::FakeWorld;
use eng_physics::*;
use eng_sim::fake::FakeSim;
use eng_sim::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

fn scenario(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(name)
}

/// Whatever falls overboard splashes, at the same moment and place every time. Ships don't.
#[test]
fn what_falls_into_the_sea_splashes_the_same_every_time() {
    let once = || {
        let mut sim = Sim::load(&scenario("splash.scenario.ron")).unwrap();
        let mut splashes = Vec::new();
        for _ in 0..12 * 60 {
            sim.step().unwrap();
            splashes.extend(sim.frame().splashes.iter().map(|splash| (sim.frame().time, splash.clone())));
        }
        splashes
    };
    let splashes = once();
    assert_eq!(splashes, once());
    let of = |name: &str| -> Vec<f64> {
        let what = Lost::Object(name.into());
        splashes.iter().filter(|(_, s)| s.what == what).map(|(_, s)| s.energy).collect()
    };
    for name in ["crate", "chest", "barrel"] {
        // What floats leaps out again and falls back, but never as hard.
        let blows = of(name);
        assert!((1..=3).contains(&blows.len()) && blows.is_sorted_by(|a, b| a > b), "{name}: {blows:?}");
    }
    assert!(of("raft").is_empty());
    let shots: Vec<_> = splashes.iter().filter(|(_, s)| matches!(s.what, Lost::Projectile(_))).collect();
    assert_eq!(shots.len(), 2, "{splashes:?}");
    let hardest = splashes.iter().map(|(_, s)| s.energy).fold(0.0, f64::max);
    assert!(shots.iter().any(|(_, s)| s.energy == hardest));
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
    assert_eq!((report.ticks, report.shots.launched), (600, 1));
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
    let raft = |sim: &Runner<FakeWorld>| sim.physics().body(sim.bodies()[0]).unwrap().motion.linear;
    (0..119).for_each(|_| sim.step().unwrap());
    let earlier = raft(&sim);
    sim.step().unwrap();
    let before = raft(&sim);
    assert!(before.y.abs() > 0.01, "the raft should be bobbing: {before}");
    assert!(sim.frame().projectiles.is_empty());
    sim.step().unwrap();
    assert_eq!(sim.frame().projectiles.len(), 1);
    let shot = &sim.flights()[0];
    assert!((shot.velocity - (before + DVec3::new(0.0, 0.0, -400.0))).length() < 1e-9);
    // 14.5 kg at 400 m/s against 65.6 t is 88 mm/s. The waves push her too, about as hard as in the step before.
    let waves = before.z - earlier.z;
    assert!((raft(&sim).z - before.z - waves - 14.5 * 400.0 / 65600.0).abs() < 4e-3);
}

#[test]
fn a_helm_steers_from_point_to_point() {
    let course = [(0.0, -60.0), (-60.0, -60.0), (-60.0, 0.0), (0.0, 0.0)];
    let push = format!(
        "push: (force: (0.0, 0.0, -40000.0), at: (0.0, 0.0, 0.0), helm: (at: (0.0, 0.0, 7.0), force: 60000.0, \
         foresight: 1.0, most: 30000.0, reach: 10.0, course: {course:?})),"
    );
    let raft = std::fs::read_to_string(scenario("raft.scenario.ron")).unwrap();
    let raft = raft
        .replacen("model: None,", &format!("model: None, {push}"), 1)
        .replace("m1.sea.ron", &scenario("m1.sea.ron").to_str().unwrap().replace('\\', "/"));
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("helm.scenario.ron");
    std::fs::write(&path, raft).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    let mut reached = 0;
    // Long enough to go around once, 240 m, and begin again.
    for _ in 0..200 * 60 {
        sim.step().unwrap();
        let place = sim.frame().objects[0].value.position;
        let (x, z) = course[reached % 4];
        if (place - DVec3::new(x, place.y, z)).length() < 12.0 {
            reached += 1;
        }
    }
    assert!(reached >= 5, "it only reached {reached} points");
}

/// The raft in calm water with a push and a helm, and `events` instead of its own.
fn steered(events: &[Event]) -> PathBuf {
    let path = edited(&[(
        "model: None,",
        "model: None, push: (force: (0.0, 0.0, -40000.0), at: (0.0, 0.0, 0.0), helm: (at: (0.0, 0.0, 7.0), \
         force: 60000.0, foresight: 1.0, most: 30000.0, reach: 10.0, course: [(0.0, -1000.0)])),",
    )]);
    let mut scene = Sim::load(&path).unwrap().scenario().clone();
    scene.events = events.to_vec();
    scene.duration = 60.0;
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    path
}

/// A game that decides as it goes along gives orders. Written down as events, they give the same run again.
#[test]
fn orders_steer_stop_and_launch_and_can_be_played_again() {
    let mut sim = Sim::load(&steered(&[])).unwrap();
    let mut given = Vec::new();
    let mut run = Vec::new();
    for step in 0..40 * 60 {
        let (at, object) = (sim.time(), "raft".to_string());
        let orders = match step {
            60 => vec![Event::Steer { at, object, course: vec![(-1000.0, 0.0)] }],
            1500 => vec![
                Event::Launch {
                    at,
                    from: object.clone(),
                    offset: DVec3::Y * 9.0,
                    direction: DVec3::X,
                    speed: 100.0,
                    radius: 0.1,
                    mass: 5.0,
                },
                Event::Drive { at, object, share: 0.0 },
            ],
            _ => Vec::new(),
        };
        for order in orders {
            sim.order(order.clone()).unwrap();
            given.push(order);
        }
        sim.step().unwrap();
        run.push((sim.frame().objects[0].value, sim.frame().projectiles.clone()));
    }
    let way = |step: usize| (run[step].0.position - run[step - 60].0.position).with_y(0.0);
    assert!(way(1500).normalize().dot(DVec3::NEG_X) > 0.95, "{}", way(1500));
    assert!(way(2399).length() < way(1500).length() * 0.7, "{} {}", way(1500), way(2399));
    assert!(!run[1510].1.is_empty());

    let mut again = Sim::load(&steered(&given)).unwrap();
    for (step, (pose, balls)) in run.iter().enumerate() {
        again.step().unwrap();
        assert_eq!((&again.frame().objects[0].value, &again.frame().projectiles), (pose, balls), "step {step}");
    }
}

#[test]
fn an_order_that_makes_no_sense_is_refused() {
    let mut sim = Sim::load(&steered(&[])).unwrap();
    let steer = |at, object: &str| Event::Steer { at, object: object.into(), course: vec![(0.0, 0.0)] };
    let late = sim.order(steer(1.0, "raft")).unwrap_err().to_string();
    assert!(late.contains("step 60 can't be given in step 0"), "{late}");
    let nowhere = Event::Steer { at: 0.0, object: "raft".into(), course: Vec::new() };
    let nowhere = sim.order(nowhere).unwrap_err().to_string();
    assert!(nowhere.contains("at least one point"), "{nowhere}");
    sim.order(steer(0.0, "raft")).unwrap();
}

/// A game can't know what has gone a moment ago, so an order that comes too late is no mistake.
#[test]
fn an_order_that_cant_be_done_is_answered_and_the_run_goes_on() {
    fn all<P: PhysicsApi + Default>(sim: &mut Runner<P>) -> Vec<Answer> {
        let at = sim.time();
        let steer = |object: &str| Event::Steer { at, object: object.into(), course: vec![(0.0, 0.0)] };
        let launch = |offset, target: Option<&str>| {
            let (from, speed, radius, mass) = ("shelf".to_string(), 9.0, 0.1, 1.0);
            match target {
                None => Event::Launch { at, from, offset, direction: DVec3::Y, speed, radius, mass },
                Some(target) => {
                    let (target, point) = (target.into(), offset);
                    Event::LaunchAt { at, from, offset, target, point, speed, radius, mass }
                }
            }
        };
        let turn = |object: &str| {
            let (about, axis, degrees, takes) = (DVec3::ZERO, DVec3::Y, 9.0, 1.0);
            Event::Turn { at, objects: vec![object.into()], about, axis, degrees, takes }
        };
        let (clear, vanish) = (DVec3::Y * 3.0, Event::Vanish { at, object: "shelf".into(), drop: false });
        let orders = [
            steer("nobody"),
            Event::Walk { at, character: "nobody".into(), input: CharacterInput::default() },
            turn("nobody"),
            turn("ball"),
            steer("ball"),
            Event::Drive { at, object: "ball".into(), share: 0.0 },
            launch(clear, Some("nobody")),
            vanish.clone(),
            launch(clear, None),
            vanish,
        ];
        orders.into_iter().for_each(|order| sim.order(order).unwrap());
        sim.step().unwrap();
        sim.answers().to_vec()
    }
    let doors = scenario("doors.scenario.ron");
    let mut real = Sim::load(&doors).unwrap();
    for answers in [all(&mut real), all(&mut Runner::<FakeWorld>::load(&doors).unwrap())] {
        use Answer::{Done, Gone, Refused};
        let [Gone, Gone, Gone, Refused(turn), Refused(steer), Refused(drive), Gone, Done, Gone, Gone] = &answers[..]
        else {
            panic!("{answers:?}")
        };
        assert!(turn.contains("Kinematic") && steer.contains("helm") && drive.contains("push"), "{answers:?}");
    }
    assert_eq!(real.frame().gone, ["shelf"]);
    real.step().unwrap();
    assert_eq!(real.answers(), [], "each step has its own");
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

/// Fake physics that remembers what it was told, with one invisible wall that a ball hits.
/// The wall belongs to the crate and faces +Z, `wall` metres in front of it.
struct TestWorld {
    inner: FakeWorld,
    bodies: Vec<(BodyId, Layer)>,
    contacts: Vec<Contact>,
    steps: u32,
    /// Holds the crate up.
    weightless: bool,
    wall: f64,
    /// What a ray straight down hits, by its place in the scenario.
    below: Option<usize>,
    added: Vec<BodyDesc>,
    impulses: Vec<(BodyId, ForceAt)>,
}

impl Default for TestWorld {
    fn default() -> Self {
        Self {
            inner: FakeWorld::default(),
            bodies: Vec::new(),
            contacts: Vec::new(),
            steps: 0,
            weightless: false,
            wall: 100.0,
            below: None,
            added: Vec::new(),
            impulses: Vec::new(),
        }
    }
}

const RADIUS: f64 = 0.08;

impl TestWorld {
    fn wall_z(&self) -> f64 {
        self.body(self.bodies[1].0).unwrap().pose.position.z - self.wall
    }
}

impl PhysicsApi for TestWorld {
    fn add_body(&mut self, desc: &BodyDesc) -> Result<BodyId, PhysicsError> {
        let id = self.inner.add_body(desc)?;
        self.bodies.push((id, desc.layer));
        self.added.push(desc.clone());
        Ok(id)
    }
    fn remove_body(&mut self, id: BodyId) -> Result<Vec<JointId>, PhysicsError> {
        self.bodies.retain(|b| b.0 != id);
        self.inner.remove_body(id)
    }
    fn change_body(&mut self, id: BodyId, new: &NewShape, pieces: &[BodyId]) -> Result<Changed, PhysicsError> {
        self.inner.change_body(id, new, pieces)
    }
    fn body(&self, id: BodyId) -> Result<BodyState, PhysicsError> {
        self.inner.body(id)
    }
    fn inverse_inertia(&self, id: BodyId) -> Result<DMat3, PhysicsError> {
        self.inner.inverse_inertia(id)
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
        self.impulses.push((id, impulse));
        self.inner.add_impulse(id, impulse)
    }
    fn cast_ray(&self, from: DVec3, to: DVec3, ignore: &[BodyId]) -> Option<RayHit> {
        if (from.x, from.z) == (to.x, to.z) {
            let body = self.bodies[self.below?].0;
            assert!(!ignore.contains(&body));
            return Some(RayHit { body, point: to, normal: DVec3::Y, distance: from.distance(to) });
        }
        let body = self.bodies[1].0;
        let share = (self.wall_z() - from.z) / (to.z - from.z);
        let point = from.lerp(to, share);
        let hit = (0.0..=1.0).contains(&share) && !ignore.contains(&body);
        hit.then_some(RayHit { body, point, normal: DVec3::Z, distance: from.distance(point) })
    }
    fn add_joint(&mut self, desc: &JointDesc) -> Result<JointId, PhysicsError> {
        self.inner.add_joint(desc)
    }
    fn remove_joint(&mut self, id: JointId) -> Result<(), PhysicsError> {
        self.inner.remove_joint(id)
    }
    fn move_joint(&mut self, id: JointId, from: BodyId, to: BodyId) -> Result<(), PhysicsError> {
        self.inner.move_joint(id, from, to)
    }
    fn work_joint(&mut self, id: JointId, work: &JointWork) -> Result<(), PhysicsError> {
        self.inner.work_joint(id, work)
    }
    fn joint(&self, id: JointId) -> Result<JointState, PhysicsError> {
        self.inner.joint(id)
    }
    fn joints_moved(&self) -> &[JointId] {
        self.inner.joints_moved()
    }
    fn add_ladder(&mut self, body: BodyId, desc: &LadderDesc) -> Result<LadderId, PhysicsError> {
        self.inner.add_ladder(body, desc)
    }
    fn remove_ladder(&mut self, id: LadderId) -> Result<(), PhysicsError> {
        self.inner.remove_ladder(id)
    }
    fn move_ladder(&mut self, id: LadderId, to: BodyId) -> Result<(), PhysicsError> {
        self.inner.move_ladder(id, to)
    }
    fn add_character(&mut self, desc: &CharacterDesc) -> Result<CharacterId, PhysicsError> {
        self.inner.add_character(desc)
    }
    fn add_character_where_free(&mut self, desc: &CharacterDesc, velocity: DVec3) -> Result<CharacterId, PhysicsError> {
        self.inner.add_character_where_free(desc, velocity)
    }
    fn remove_character(&mut self, id: CharacterId) -> Result<(), PhysicsError> {
        self.inner.remove_character(id)
    }
    fn set_character_input(&mut self, id: CharacterId, input: CharacterInput) -> Result<(), PhysicsError> {
        self.inner.set_character_input(id, input)
    }
    fn wake_character(&mut self, id: CharacterId) -> Result<(), PhysicsError> {
        self.inner.wake_character(id)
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
        let (parts, speed, patch) = ([0; 2], DVec3::ZERO, Default::default());
        let (impulse, started) = (1.0, false);
        let resting = Contact { a: raft, b: crate_, point, normal, depth, impulse, started, parts, speed, patch };
        self.contacts.push(resting);
        for (ball, before) in balls.into_iter().zip(before) {
            let after = self.body(ball)?.pose.position;
            let (gap, next) = (before.z - RADIUS - wall_before, after.z - RADIUS - self.wall_z());
            if gap > 0.0 && next <= 0.0 {
                // Like Jolt, report the point on the wall as it stands after the step.
                let share = gap / (gap - next);
                let wall_moved = self.body(self.bodies[1].0)?.motion.linear * DT;
                let point = before.lerp(after, share) - DVec3::Z * RADIUS + wall_moved * (1.0 - share);
                // Two contact points, and a normal pointing the unhelpful way.
                let contact = Contact {
                    a: ball,
                    b: self.bodies[1].0,
                    point,
                    normal: DVec3::NEG_Z,
                    depth: 0.03,
                    impulse: 100.0,
                    started: true,
                    parts,
                    speed,
                    patch,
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
    let mut sim = Runner::with(&scenario("raft.scenario.ron"), TestWorld::default(), ocean, still).unwrap();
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
    assert_eq!((report.launched, report.on_target), (1, 1));
    // The wall belongs to the crate, which is falling at about 20 m/s by now, so this also tests a moving target.
    // Stepping gravity instead of solving it puts the ball half a step's fall too low: 2 cm after 0.25 s.
    assert!(report.max_error_m.unwrap() < 0.025, "{report:?}");
}

#[test]
fn contact_depths_are_sorted_by_time_and_speed() {
    // The crate isn't held up, so it falls away from the raft and is faster than 0.1 m/s from its first step.
    let mut sim = calm(&scenario("raft.scenario.ron"), TestWorld::default());
    let contacts = play(&mut sim, 10.0).unwrap().0.prop_contacts;
    // Tick 300 is the first settled one.
    assert_eq!((contacts.moving.samples, contacts.settled.samples), (600, 301));
    assert!(
        (contacts.moving.max_mm.unwrap() - 30.0).abs() < 1e-9 && (contacts.settled.max_mm.unwrap() - 2.0).abs() < 1e-9
    );
    assert!((contacts.longest_over_20mm_s.unwrap() - 20.0 * DT).abs() < 1e-9);

    // A world where nothing falls has no moving crates.
    let mut sim = calm(&scenario("raft.scenario.ron"), TestWorld { weightless: true, ..TestWorld::default() });
    let contacts = play(&mut sim, 1.9).unwrap().0.prop_contacts;
    assert_eq!((contacts.moving.samples, contacts.settled.samples), (0, 0));
    assert_eq!(contacts.moving.p99_mm, None, "nothing measured isn't a perfect score");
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
    let path = edited(&[
        ("duration: 10.0", "duration: 60.0"),
        ("motion: (linear: (0.0, 0.0, 0.0)", "motion: (linear: (0.0, 0.0, 0.01)"),
        ("characters: []", SAILOR),
        (
            "events: [Launch(at: 2.0,",
            "events: [
            Walk(at: 10.0, character: \"sailor\", input: (walk: (1.0, 0.0, 0.0), jump: true)),
            Walk(at: 12.0, character: \"sailor\", input: (walk: (0.0, 0.0, 0.0), jump: false)),
            Launch(at: 59.0,",
        ),
    ]);
    let mut sim = calm(&path, FakeWorld::default());

    let mut recorder = Recorder::new(&sim);
    let mut jumps = 0;
    for _ in 0..58 * 60 {
        sim.step().unwrap();
        recorder.observe(&sim).unwrap();
        jumps += u32::from(sim.inputs()[0].jump);
    }
    assert_eq!(jumps, 1);
    let sailor = &recorder.report(&sim).unwrap().characters[0];
    // Before and after the walk.
    assert_eq!((sailor.stands, sailor.stands_touched), (2, 0));
    // Half a second at 1 cm/s, reported on its own.
    assert!((sailor.stopping_slide_m.unwrap() - 0.005).abs() < 1e-6, "{sailor:?}");
    // The 2 m walk isn't drift; 30 s at 1 cm/s is.
    assert!((sailor.standing_drift_m.unwrap() - 0.3).abs() < 1e-6, "{sailor:?}");
    assert_eq!((sailor.standing_s, sailor.not_grounded, sailor.floor.as_deref()), (30.0, 0.0, Some("raft")));
}

const SAILOR: &str =
    "characters: [(name: \"sailor\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (0.0, 0.5, 3.0)))]";

/// A copy of the example with some text replaced, on a calm sea, in a folder of its own.
fn edited(changes: &[(&str, &str)]) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("scene-{number}"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(scenario("calm.sea.ron"), folder.join("m1.sea.ron")).unwrap();
    let mut text = std::fs::read_to_string(scenario("raft.scenario.ron")).unwrap();
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    std::fs::write(folder.join("edited.scenario.ron"), text).unwrap();
    folder.join("edited.scenario.ron")
}

#[test]
fn every_good_shot_counts_wherever_the_step_ends() {
    // A ball flies 6.7 m in a step. Its front may touch in one step and its middle arrive in the next.
    let path = edited(&[]);
    for i in 0..200 {
        let wall = 100.0 + f64::from(i) * 400.0 * DT / 200.0;
        let mut sim = calm(&path, TestWorld { wall, weightless: true, ..TestWorld::default() });
        let shots = play(&mut sim, 3.0).unwrap().0.shots;
        assert_eq!((shots.planned, shots.launched, shots.on_target), (1, 1, 1), "wall at {wall}: {shots:?}");
    }
}

#[test]
fn a_shot_uses_the_whole_motion_of_a_turned_spinning_ship() {
    // A quarter turn to the left, so that body -Z points along world -X, and an off-centre balance point.
    let path = edited(&[
        ("rotation: (0.0, 0.0, 0.0, 1.0)", "rotation: (0.0, 0.7071067811865476, 0.0, 0.7071067811865476)"),
        ("angular: (0.0, 0.0, 0.0)", "angular: (0.3, 0.5, -0.2)"),
        ("linear: (0.0, 0.0, 0.0)", "linear: (1.0, 0.0, 2.0)"),
        ("center_of_mass: None", "center_of_mass: (1.0, -2.0, 3.0)"),
        ("at: 2.0, from", "at: 0.0, from"),
    ]);
    let mut sim = calm(&path, TestWorld::default());
    sim.step().unwrap();
    // Offset (0, 1.5, -8) turned becomes (-8, 1.5, 0); the balance point (1, -2, 3) becomes (3, -2, -1).
    let muzzle = DVec3::new(-8.0, 1.5, 0.0);
    let arm = muzzle - DVec3::new(3.0, -2.0, -1.0);
    let carried = DVec3::new(1.0, 0.0, 2.0) + DVec3::new(0.3, 0.5, -0.2).cross(arm);
    let ball = sim.physics().added.last().unwrap();
    assert!((ball.pose.position - muzzle).length() < 1e-6, "{}", ball.pose.position);
    assert!((ball.motion.linear - (carried - DVec3::X * 400.0)).length() < 1e-6, "{}", ball.motion.linear);
    let [(ship, recoil)] = sim.physics().impulses[..] else { panic!("one recoil") };
    assert_eq!(ship, sim.bodies()[0]);
    // Only the powder's push, at the muzzle: the ship already carried the ball.
    assert!((recoil.force - DVec3::X * 400.0 * 14.5).length() < 1e-6 && (recoil.point - muzzle).length() < 1e-6);
}

#[test]
fn the_model_fills_in_what_the_scenario_leaves_out() {
    let text = std::fs::read_to_string(scenario("raft.scenario.ron")).unwrap();
    // Drop the raft's own float data, up to its model.
    let float = &text[text.find("            float: (").unwrap()..text.find("            model: None").unwrap()];
    let path = edited(&[
        ("Box(half: (4.0, 0.5, 8.0))", "FromModel"),
        (float, "            float: None,\n"),
        ("model: None", "model: \"boat\""),
    ]);
    let model = |float: &str| {
        let text = format!(
            "#![enable(implicit_some)]\n(gltf_path: \"boat.glb\", lods: [], colliders: Sphere(radius: 2.0), center_of_mass: (0.0, -1.0, 0.5),
            {float}: (columns: [(bottom: (0.0, -2.0, 0.0), height: 3.0, area: 50.0)], drag_vertical: 0.5, drag_horizontal: 0.1),
            interior_mask: None, sockets: [])"
        );
        std::fs::write(path.with_file_name("boat.model.ron"), text).unwrap();
    };
    model("float");
    let sim = calm(&path, TestWorld::default());
    let boat = &sim.physics().added[0];
    assert!(matches!(boat.shape, Shape::Sphere { radius: 2.0 }));
    assert_eq!(boat.center_of_mass, Some(DVec3::new(0.0, -1.0, 0.5)));
    assert_eq!(sim.float(&sim.scenario().objects[0].name).unwrap().columns[0].area, 50.0);
    assert!(sim.float(&sim.scenario().objects[1].name).is_none());

    // Without the check, this boat would load and sink.
    model("floats");
    let error = Runner::<FakeWorld>::load(&path).err().unwrap().to_string();
    assert!(error.contains("boat.model.ron") && error.contains("line 3: unknown field `floats`"), "{error}");
}

#[test]
fn a_person_can_have_a_model() {
    let sailor = SAILOR.replace("3.0)))]", "3.0)), model: \"man\")]");
    let path = edited(&[("characters: []", &sailor)]);
    // An earlier run may have left it.
    let _ = std::fs::remove_file(path.with_file_name("man.model.ron"));
    let missing = Runner::<FakeWorld>::load(&path).err().unwrap().to_string();
    assert!(missing.contains("man.model.ron"), "{missing}");
    let text = "#![enable(implicit_some)]\n(gltf_path: \"man.glb\", lods: [], colliders: Sphere(radius: 1.0), center_of_mass: None, float: None,
        interior_mask: None, sockets: [])";
    std::fs::write(path.with_file_name("man.model.ron"), text).unwrap();
    let sim = calm(&path, TestWorld::default());
    assert_eq!(sim.model("sailor").unwrap().gltf_path, Path::new("man.glb"));
    // The model is only for pictures: the raft is still the only thing added.
    assert_eq!(sim.physics().added.len(), sim.scenario().objects.len());
}

#[test]
fn people_are_measured_against_the_deck_they_stand_on() {
    // Make the crate a second hull. Its origin is nearer to the sailor, but the raft is what is below.
    let path = edited(&[("layer: Prop", "layer: Hull"), ("characters: []", SAILOR)]);
    let deck = |below| {
        let mut sim = calm(&path, TestWorld { below, ..TestWorld::default() });
        play(&mut sim, 0.1).unwrap().0.characters[0].floor.clone().unwrap()
    };
    assert_eq!((deck(Some(0)).as_str(), deck(None).as_str()), ("raft", "crate"));
}

#[test]
fn a_scene_on_land_needs_no_sea() {
    let mut sim = Sim::load(&scenario("land.scenario.ron")).unwrap();
    assert!(sim.sea().is_none());
    (0..600).for_each(|_| sim.step().unwrap());
    let place = |list: &[Named<Pose>], i: usize| list[i].value.position;
    let frame = sim.frame();
    // Both crates lie still on the field, one on the other, and the walk was 7 m long.
    assert!((place(&frame.objects, 1).y - 0.4).abs() < 0.02 && (place(&frame.objects, 2).y - 1.2).abs() < 0.03);
    assert!((place(&frame.characters, 0) - DVec3::new(0.0, 0.0, -5.0)).length() < 0.2, "{:?}", frame.characters);
}

#[test]
fn nothing_floats_without_a_sea() {
    let path = edited(&[("sea: \"m1.sea.ron\",", "")]);
    // The made-up simulation refuses it as well.
    let errors = [Sim::load(&path).err().unwrap(), FakeSim::load(&path).err().unwrap()].map(|e| e.to_string());
    assert!(errors.iter().all(|e| e.contains("object `raft`") && e.contains("no `sea`")), "{errors:?}");
}

#[test]
fn falling_out_of_the_world_is_reported_once() {
    let text = std::fs::read_to_string(scenario("land.scenario.ron")).unwrap();
    // The walker starts beside the field, and a crate throws a ball over the edge.
    let text = text.replace("position: (0.0, 0.05, 2.0)", "position: (0.0, 0.05, 70.0)").replace(
        "events: [",
        "events: [Fire(at: 0.0, from: \"crate\", offset: (0.0, 1.5, 0.0), direction: (0.8, 0.6, 0.0), speed: 60.0, radius: 0.1, mass: 1.0),",
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("edge.scenario.ron");
    std::fs::write(&path, text).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    let mut lost = Vec::new();
    for _ in 0..600 {
        sim.step().unwrap();
        lost.extend(sim.frame().lost.iter().cloned());
    }
    assert_eq!(lost.len(), 2, "{lost:?}");
    assert!(lost.contains(&Lost::Character("walker".into())) && lost.contains(&Lost::Projectile(0)), "{lost:?}");
    assert!(sim.frame().projectiles.is_empty());
}

#[test]
fn old_names_of_events_still_load() {
    let fire = "at: 1.0, from: \"raft\", offset: (0.0, 1.5, -8.0), speed: 9.0, radius: 0.1, mass: 1.0";
    let fire = format!(
        "Fire({fire}, direction: (0.0, 0.0, -1.0)), FireAt({fire}, target: \"crate\", point: (0.0, 0.0, 0.0)),"
    );
    let sim = Sim::load(&edited(&[("events: [", &format!("events: [{fire}"))])).unwrap();
    let events = &sim.scenario().events;
    assert!(matches!(events[..2], [Event::Launch { .. }, Event::LaunchAt { .. }]), "{events:?}");
}

#[test]
fn smoke_comes_out_once_and_moves_with_its_source() {
    let smoke = "events: [Smoke(at: 0.5, from: \"raft\", offset: (0.0, 1.5, -2.0), direction: (0.0, 0.0, -3.0), \
                 smoke: (amount: 9.0, speed: 20.0, width: 0.2)),";
    let mut sim = Sim::load(&edited(&[("events: [", smoke)])).unwrap();
    let mut blown = Vec::new();
    while sim.frame().time < 1.0 {
        sim.step().unwrap();
        blown.extend(sim.frame().blown.iter().copied());
    }
    let [one] = blown[..] else { panic!("{blown:?}") };
    assert!((one.time - 0.5).abs() < 0.02 && (one.direction.length() - 1.0).abs() < 1e-9, "{one:?}");
    let raft = sim.frame().objects.iter().find(|o| o.name == "raft").unwrap().value;
    assert_eq!(sim.frame().object(one.from.0).unwrap().name, "raft");
    assert!(one.place.distance(raft.point_to_world(DVec3::new(0.0, 1.5, -2.0))) < 2.0, "{one:?}");
}

#[test]
fn optional_fields_read_with_and_without_some() {
    for sea in ["\"m1.sea.ron\"", "Some(\"m1.sea.ron\")"] {
        let path = edited(&[("sea: \"m1.sea.ron\"", &format!("sea: {sea}")), ("#![enable(implicit_some)]", "")]);
        assert!(Sim::load(&path).unwrap().sea().is_some(), "{sea}");
    }
}

#[test]
fn a_walk_is_one_walk_and_as_long_as_told() {
    // On a field, and on a ship in waves.
    for (file, told) in [("land.scenario.ron", 7.0), ("m1.scenario.ron", 14.0)] {
        let mut sim = Sim::load(&scenario(file)).unwrap();
        let walks = sim.scenario().events.iter().filter(|e| matches!(e, Event::Walk { .. })).count();
        let (mut changes, mut before) = (0, false);
        let start = sim.frame().strides[0].distance;
        for _ in 0..(sim.scenario().duration / DT) as usize {
            sim.step().unwrap();
            let walking = sim.frame().strides[0].walking;
            changes += usize::from(walking != before);
            before = walking;
        }
        let walked = sim.frame().strides[0].distance - start;
        assert!(
            changes == walks && (walked - told).abs() < 0.1,
            "{file}: {walked:.2} m, {changes} changes in {walks} walks"
        );
    }
}

#[test]
fn numbers_that_physics_would_refuse_are_refused_with_their_line() {
    for (from, to, field) in [
        ("friction: 0.8", "friction: inf", "`friction`"),
        ("drag_vertical: 0.8", "drag_vertical: inf", "drag"),
        ("drag_vertical: 0.8", "drag_vertical: 120.0", "drag"),
        ("drag_vertical: 0.8", "slices: (bow: 5.0, stern: -5.0, count: 4), drag_vertical: 0.8", "slices"),
        ("restitution: 0.0", "restitution: inf", "restitution"),
        ("restitution: 0.0", "restitution: 5.0", "restitution"),
        ("restitution: 0.0", "restitution: -0.1", "restitution"),
    ] {
        let error = Scenario::load(&edited(&[(from, to)])).unwrap_err().to_string();
        assert!(error.contains(field) && error.contains("line"), "{error}");
    }
}

/// A ball at the spot it should hit has no direction. Both simulations say so.
#[test]
fn launching_at_the_spot_where_it_starts_is_an_error() {
    let aim =
        "at: 0.0, from: \"raft\", offset: (0.0, 9.0, 0.0), speed: 50.0, radius: 0.1, mass: 5.0, target: \"crate\"";
    let raft = Scenario::load(&scenario("raft.scenario.ron")).unwrap();
    let place = |name: &str| raft.objects.iter().find(|o| o.name == name).unwrap().body.pose;
    let point = place("crate").point_to_local(place("raft").point_to_world(DVec3::Y * 9.0));
    let event = format!("events: [LaunchAt({aim}, point: ({:?}, {:?}, {:?})),", point.x, point.y, point.z);
    let path = edited(&[("events: [", &event)]);
    let errors = [
        Sim::load(&path).unwrap().step().unwrap_err().to_string(),
        FakeSim::load(&path).unwrap().step().unwrap_err().to_string(),
    ];
    assert!(errors.iter().all(|e| e.contains("event 0") && e.contains("no direction to `crate`")), "{errors:?}");
}

#[test]
fn the_latest_walk_counts_wherever_it_stands_in_the_file() {
    let text = std::fs::read_to_string(scenario("land.scenario.ron")).unwrap();
    let start = text.find("    events: [").unwrap();
    let end = start + text[start..].find("\n    ],").unwrap();
    let walk = |at: f64, x: f64| {
        format!("Walk(at: {at:?}, character: \"walker\", input: (walk: ({x:?}, 0.0, 0.0), jump: false)),")
    };
    let events = format!("    events: [{}{}", walk(0.5, 0.0), walk(0.2, 2.0));
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("order.scenario.ron");
    std::fs::write(&path, format!("{}{events}{}", &text[..start], &text[end..])).unwrap();
    let (mut real, mut fake) = (Sim::load(&path).unwrap(), FakeSim::load(&path).unwrap());
    for _ in 0..60 {
        real.step().unwrap();
        fake.step().unwrap();
    }
    let [real, fake] = [real.frame(), fake.frame()].map(|frame| frame.characters[0].value.position.x);
    assert!((real - 0.6).abs() < 0.02 && (fake - 0.6).abs() < 0.02, "{real} and {fake}, not 0.6");
}

/// Nothing about steering needs water: a sledge on ice does it too.
#[test]
fn a_sledge_on_land_steers_and_stops() {
    let land = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/land.scenario.ron");
    let mut scene = Scenario::load(&land).unwrap();
    scene.objects.truncate(2);
    scene.objects[0].body.shape = Shape::Box { half: Vec3::new(400.0, 1.0, 400.0) };
    scene.objects[0].body.friction = 0.04;
    let helm =
        Helm { at: DVec3::Z, force: 400.0, foresight: 1.0, most: 200.0, reach: 5.0, course: vec![(0.0, -300.0)] };
    let sledge = &mut scene.objects[1];
    sledge.body.shape = Shape::Box { half: Vec3::new(0.5, 0.2, 1.5) };
    sledge.body.pose.position = DVec3::Y * 0.2;
    sledge.body.mass = 200.0;
    sledge.body.friction = 0.04;
    sledge.push = Some(Push { force: DVec3::NEG_Z * 250.0, at: DVec3::ZERO, sails: None, helm: Some(helm) });
    (scene.characters, scene.events, scene.duration) = (Vec::new(), Vec::new(), 60.0);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("sledge.scenario.ron");
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    let mut sim = Sim::load(&path).unwrap();
    let object = "crate".to_string();
    sim.order(Event::Steer { at: 0.0, object: object.clone(), course: vec![(300.0, 0.0)] }).unwrap();
    for _ in 0..12 * 60 {
        sim.step().unwrap();
    }
    let before = sim.frame().objects[1].value.position;
    let ahead = sim.frame().objects[1].value.rotation * DVec3::NEG_Z;
    assert!(ahead.x > 0.9 && before.x > 5.0, "{ahead} {before}");
    sim.order(Event::Drive { at: sim.time(), object, share: 0.0 }).unwrap();
    for _ in 0..46 * 60 {
        sim.step().unwrap();
    }
    let after = sim.frame().objects[1].value.position;
    sim.step().unwrap();
    let moved = sim.frame().objects[1].value.position.distance(after);
    assert!(moved < 0.01, "still {moved} m in a step");
}

/// A door on its hinge ends where it was told to, and what vanishes is gone from the world and says so.
#[test]
fn things_turn_and_vanish_when_told_to() {
    let mut sim = Sim::load(&scenario("doors.scenario.ron")).unwrap();
    let pose = |sim: &Sim, name: &str| sim.frame().objects.iter().find(|o| o.name == name).unwrap().value;
    let mut half = None;
    for _ in 0..4 * 60 {
        sim.step().unwrap();
        if half.is_none() && sim.frame().time >= 1.5 {
            half = Some(pose(&sim, "door"));
        }
    }
    let angle = |pose: Pose| pose.rotation.to_axis_angle().1.to_degrees();
    assert!((30.0..60.0).contains(&angle(half.unwrap())), "{half:?}");
    // The hinge is at the door's left edge, half a metre from its middle.
    let open = pose(&sim, "door");
    assert!((angle(open) - 90.0).abs() < 0.1 && open.position.distance(DVec3::new(-0.5, 1.0, -0.5)) < 0.01, "{open:?}");
    assert_eq!(sim.frame().gone, ["shelf"]);
    // What stood on the shelf fell to the ground.
    assert!(pose(&sim, "ball").position.y < 0.3, "{:?}", pose(&sim, "ball"));
}
