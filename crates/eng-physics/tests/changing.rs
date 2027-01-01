//! A body gets another shape in place, and pieces of it go their own way.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

fn crate_at(x: f64, y: f64, z: f64) -> BodyDesc {
    body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(x, y, z), 20.0)
}

fn run(world: &mut World, seconds: f64) {
    (0..ticks(seconds)).for_each(|_| world.step().unwrap());
}

fn hits(world: &World) -> usize {
    world.contacts().iter().filter(|contact| contact.started).count()
}

/// A deck of planks, 2 m wide each, that lies in the world or falls into it.
struct Deck {
    world: World,
    deck: BodyId,
    planks: Vec<(Pose, Shape)>,
    crates: Vec<BodyId>,
}

impl Deck {
    fn new(kind: BodyKind) -> Self {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let planks: Vec<_> =
            (0..20).map(|i| (at(f64::from(i) * 2.0 - 19.0, 0.0, 0.0), cuboid(1.0, 0.2, 2.0))).collect();
        let shape = Shape::Compound { parts: planks.clone() };
        let deck = world.add_body(&body(kind, Layer::Hull, shape, at(0.0, 0.25, 0.0), 40_000.0)).unwrap();
        let crates =
            (0..20).map(|i| world.add_body(&crate_at(f64::from(i) * 2.0 - 19.0, 0.86, 0.0)).unwrap()).collect();
        run(&mut world, 5.0);
        Self { world, deck, planks, crates }
    }

    /// Takes a plank out. It stays where it is, as a body of its own.
    fn cut(&mut self, plank: usize) -> BodyId {
        let (place, shape) = self.planks.remove(plank);
        let now = self.world.body(self.deck).unwrap();
        let pose = Pose { position: now.pose.point_to_world(place.position), rotation: now.pose.rotation };
        let piece = body(BodyKind::Dynamic, Layer::Prop, shape, pose, 2000.0);
        let piece = self.world.add_body(&piece).unwrap();
        let shape = Shape::Compound { parts: self.planks.clone() };
        let mass = 2000.0 * self.planks.len() as f64;
        self.world.change_body(self.deck, &NewShape { shape, mass, center_of_mass: None }, &[piece]).unwrap();
        piece
    }

    fn asleep(&self) -> usize {
        self.crates.iter().filter(|id| self.world.body(**id).unwrap().asleep).count()
    }
}

#[test]
fn a_cut_wakes_only_what_is_near() {
    let mut deck = Deck::new(BodyKind::Static);
    assert_eq!(deck.asleep(), 20);
    deck.cut(9);
    deck.world.step().unwrap();
    let asleep = deck.asleep();
    assert!((14..20).contains(&asleep), "{asleep} of 20 still sleep");
    assert_eq!(hits(&deck.world), 0, "{:?}", deck.world.contacts());
}

/// What lies on it didn't land on it, not on the piece either, and not when it wakes much later.
#[test]
fn nothing_lands_on_what_it_already_lies_on() {
    for kind in [BodyKind::Static, BodyKind::Dynamic] {
        let mut deck = Deck::new(kind);
        for plank in [3, 0, 8] {
            deck.cut(plank);
            for step in 0..ticks(1.0) {
                deck.world.step().unwrap();
                // The planks themselves do land on the floor.
                let theirs = |contact: &&Contact| deck.crates.iter().any(|id| [contact.a, contact.b].contains(id));
                let blow = deck.world.contacts().iter().filter(theirs).find(|contact| contact.started);
                assert!(blow.is_none(), "{kind:?}, step {step}: {blow:?}");
            }
        }
        run(&mut deck.world, 5.0);
        assert_eq!(deck.asleep(), 20);
        for id in deck.crates.clone() {
            // A nudge, too weak to move it.
            deck.world.set_motion(id, Motion { linear: DVec3::X * 0.01, angular: DVec3::ZERO }).unwrap();
        }
        for _ in 0..5 {
            deck.world.step().unwrap();
            assert_eq!(hits(&deck.world), 0, "{kind:?}: {:?}", deck.world.contacts());
        }
    }
}

/// What really comes down after a cut is still a blow.
#[test]
fn a_blow_after_a_cut_still_counts() {
    let mut deck = Deck::new(BodyKind::Static);
    deck.cut(9);
    let mut falling = crate_at(-19.0, 3.0, 1.0);
    falling.motion.linear = DVec3::NEG_Y * 5.0;
    let falling = deck.world.add_body(&falling).unwrap();
    let mut blow: f64 = 0.0;
    for _ in 0..ticks(1.0) {
        deck.world.step().unwrap();
        let mine = deck.world.contacts().iter().filter(|c| c.started && (c.a == falling || c.b == falling));
        blow = mine.map(|contact| contact.impulse).fold(blow, f64::max);
    }
    assert!(blow > 50.0, "{blow}");
}

/// A saved game goes on exactly, whenever it is saved: also between a cut and the step after it.
#[test]
fn a_save_right_after_a_cut_is_exact() {
    for kind in [BodyKind::Static, BodyKind::Dynamic] {
        let mut deck = Deck::new(kind);
        // One that leans on two planks, so it isn't at rest when the cut comes.
        deck.world.add_body(&crate_at(-9.2, 1.9, 0.3)).unwrap();
        run(&mut deck.world, 0.6);
        deck.cut(5);
        for step in 0..12 {
            let loaded = World::load(&deck.world.save().unwrap(), &|_| None).unwrap();
            assert!(loaded.exact, "{kind:?}, step {step}");
            let mut worlds = [&mut deck.world, &mut { loaded.world }];
            let ends = worlds.each_mut().map(|world| {
                let before = world.save().unwrap();
                run(world, 0.5);
                let end = world.save().unwrap();
                **world = World::load(&before, &|_| None).unwrap().world;
                end
            });
            assert!(ends[0] == ends[1], "{kind:?}, step {step}");
            deck.world.step().unwrap();
        }
    }
}

/// Jolt counts the speed of a body at its centre of mass. A cut moves that, but nothing else.
#[test]
fn a_spinning_body_moves_on_as_before() {
    let mut world = World::new();
    let parts = vec![(at(-2.0, 0.0, 0.0), cuboid(1.0, 0.5, 0.5)), (at(2.0, 0.0, 0.0), cuboid(1.0, 0.5, 0.5))];
    let shape = Shape::Compound { parts: parts.clone() };
    let mut desc = body(BodyKind::Dynamic, Layer::Prop, shape, at(0.0, 50.0, 0.0), 100.0);
    desc.motion = Motion { linear: DVec3::X * 3.0, angular: DVec3::Y * 2.0 };
    let id = world.add_body(&desc).unwrap();
    let speed = |world: &World| {
        let now = world.body(id).unwrap();
        (now.pose, now.motion.at(now.pose.position + DVec3::X * 2.0, now.center_of_mass), now.center_of_mass)
    };
    let before = speed(&world);
    let half = NewShape { shape: Shape::Compound { parts: parts[..1].to_vec() }, mass: 50.0, center_of_mass: None };
    world.change_body(id, &half, &[]).unwrap();
    let after = speed(&world);
    assert!((after.2 - before.2).length() > 1.9, "{after:?}");
    assert_eq!(after.0, before.0);
    assert!((after.1 - before.1).length() < 1e-4, "{before:?} {after:?}");
}

/// A refused change changes nothing.
#[test]
fn bad_changes_are_refused() {
    let mut deck = Deck::new(BodyKind::Dynamic);
    let before = deck.world.save().unwrap();
    let fine = NewShape { shape: cuboid(1.0, 1.0, 1.0), mass: 10.0, center_of_mass: None };
    let nobody = BodyId(999_999);
    assert!(deck.world.change_body(nobody, &fine, &[]).is_err());
    assert!(deck.world.change_body(deck.deck, &fine, &[nobody]).is_err());
    for bad in [
        NewShape { mass: 0.0, ..fine.clone() },
        NewShape { mass: f64::NAN, ..fine.clone() },
        NewShape { shape: cuboid(-1.0, 1.0, 1.0), ..fine.clone() },
        NewShape { shape: Shape::Compound { parts: Vec::new() }, ..fine.clone() },
        NewShape { center_of_mass: Some(DVec3::NAN), ..fine.clone() },
    ] {
        assert!(deck.world.change_body(deck.deck, &bad, &[]).is_err(), "{bad:?}");
        assert!(deck.world.save().unwrap() == before, "{bad:?}");
    }
}

/// A post is cut through above the ground. The man on its ladder falls with it.
#[test]
fn whoever_climbs_a_post_falls_with_it() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let whole = body(BodyKind::Static, Layer::World, cuboid(0.2, 5.0, 0.2), at(0.0, 5.0, 0.0), 0.0);
    let post = world.add_body(&whole).unwrap();
    let ladder = LadderDesc {
        bottom: DVec3::new(0.0, -5.0, 0.25),
        top: DVec3::new(0.0, 5.0, 0.25),
        facing: DVec3::Z,
        width: 0.6,
    };
    let ladder = world.add_ladder(post, &ladder).unwrap();
    let position = DVec3::new(0.0, 0.0, 0.7);
    let who = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
    let climb = |speed| CharacterInput { climb: Some(speed), ..CharacterInput::default() };
    world.set_character_input(who, climb(1.0)).unwrap();
    run(&mut world, 7.0);
    world.set_character_input(who, climb(0.0)).unwrap();
    run(&mut world, 1.0);
    let up = world.character(who).unwrap();
    assert!(up.ladder == Some(ladder) && up.position.y > 4.0, "{up:?}");

    // The upper 9 m come off, and tip away from the man.
    let mut upper = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.2, 4.5, 0.2), at(0.0, 5.5, 0.0), 300.0);
    upper.motion.angular = DVec3::X * -0.8;
    let upper = world.add_body(&upper).unwrap();
    let stump = Shape::Compound { parts: vec![(at(0.0, -4.5, 0.0), cuboid(0.2, 0.5, 0.2))] };
    world.change_body(post, &NewShape { shape: stump, mass: 0.0, center_of_mass: None }, &[upper]).unwrap();
    world.move_ladder(ladder, upper).unwrap();
    let hold = |world: &World| {
        let (man, post) = (world.character(who).unwrap(), world.body(upper).unwrap());
        (man.ladder, post.pose.point_to_local(man.position).y)
    };
    let before = hold(&world).1;
    let (mut together, mut lowest) = (0, f64::MAX);
    for _ in 0..ticks(4.0) {
        world.step().unwrap();
        let (on, height) = hold(&world);
        let feet = world.character(who).unwrap().position.y;
        if on == Some(ladder) {
            assert!((height - before).abs() < 0.3, "he slid from {before} to {height}");
            together += 1;
            lowest = lowest.min(feet);
        }
    }
    assert!(together > 40, "he let go after {together} steps");
    assert!(lowest < up.position.y - 0.5, "he only came down to {lowest}");
    assert!(world.character(who).unwrap().position.y < 2.0);
}

/// Jolt itself refuses what is this long and thin. A plank of a ship is, and so is a rail.
#[test]
fn long_thin_things_come_off_and_fall() {
    for (long, turned) in [(4.2, 0.0), (12.0, 0.4)] {
        let mut world = World::new();
        let rotation = DQuat::from_rotation_z(turned);
        let stick = |from: f64, to: f64| {
            let pose = Pose { position: rotation * (DVec3::X * (from + to) / 2.0) + DVec3::Y * 0.3, rotation };
            Shape::Compound { parts: vec![(pose, cuboid((to - from) as f32 / 2.0, 0.02, 0.04))] }
        };
        let shape = stick(-long / 2.0, long / 2.0);
        let mut desc = body(BodyKind::Dynamic, Layer::Prop, shape, at(0.0, 20.0, 0.0), 7.0);
        desc.motion = Motion { linear: DVec3::X, angular: DVec3::Y * 0.5 };
        let id = world.add_body(&desc).unwrap();
        let other = world.add_body(&BodyDesc { pose: at(0.0, 20.0, 30.0), ..desc }).unwrap();
        world.step().unwrap();
        let before = world.body(id).unwrap();
        // It loses a tenth at one end. What is left goes on as it was.
        let shape = stick(-long / 2.0, 0.4 * long);
        world.change_body(id, &NewShape { shape, mass: 6.3, center_of_mass: None }, &[]).unwrap();
        let after = world.body(id).unwrap();
        let goes = before.motion.at(after.center_of_mass, before.center_of_mass);
        assert!((after.motion.linear - goes).length() < 1e-5, "{after:?}");
        assert!((after.motion.angular - before.motion.angular).length() < 1e-5, "{after:?}");
        assert!((after.pose.position - before.pose.position).length() < 1e-9);
        (0..30).for_each(|_| world.step().unwrap());
        let fell = [id, other].map(|id| world.body(id).unwrap().motion.linear.y);
        assert!(fell.iter().all(|speed| (speed + 31.0 * DT * GRAVITY).abs() < 1e-3), "{fell:?}");
        world.remove_body(id).unwrap();
        world.step().unwrap();
        assert_eq!(world.contacts().len(), 0);
    }
}
