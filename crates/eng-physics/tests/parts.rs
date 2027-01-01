//! Bodies of many numbered parts, of which some may be gone: part b of `docs/specs/BREAKING.md`. Written before the code.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::collections::BTreeSet;
use std::f64::consts::PI;

const KINDS: [BodyKind; 2] = [BodyKind::Static, BodyKind::Dynamic];
const COLUMNS: u32 = 20;
/// Of one tile, kg.
const TILE: f64 = 200.0;

/// Rows of 20 tiles, 1 m wide each, with their top at 0.
fn tiles(count: u32) -> Vec<(Pose, Shape)> {
    (0..count).map(|i| (at(f64::from(i % COLUMNS), -0.1, f64::from(i / COLUMNS)), cuboid(0.5, 0.1, 0.5))).collect()
}

fn parts(count: u32) -> Parts {
    Parts::new(tiles(count)).unwrap()
}

/// What is left of a list, as the flat shape of today.
fn flat(parts: &Parts) -> Shape {
    Shape::Compound { parts: parts.numbers().map(|n| parts.all()[n as usize].clone()).collect() }
}

fn with_parts(parts: &Parts) -> NewShape {
    NewShape { shape: Shape::Parts(parts.clone()), mass: TILE * parts.len() as f64, center_of_mass: None }
}

fn part_of(contact: &Contact, body: BodyId) -> Option<u32> {
    [contact.a, contact.b].iter().position(|id| *id == body).map(|side| contact.parts[side])
}

/// How the other one moved as seen from `body`, whichever of the two comes first.
fn speed_from(contact: &Contact, body: BodyId) -> DVec3 {
    if contact.a == body { contact.speed } else { -contact.speed }
}

fn between(world: &World, one: BodyId, other: BodyId) -> Option<Contact> {
    let both = |contact: &&Contact| [(one, other), (other, one)].contains(&(contact.a, contact.b));
    world.contacts().iter().find(both).copied()
}

/// 200 tiles that lie on the floor, with a crate on some of them.
struct Deck {
    world: World,
    deck: BodyId,
    parts: Parts,
    crates: Vec<(u32, BodyId)>,
}

impl Deck {
    fn new(kind: BodyKind, under: &[u32]) -> Self {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let parts = parts(200);
        let desc = body(kind, Layer::Hull, Shape::Parts(parts.clone()), at(0.0, 0.2, 0.0), TILE * 200.0);
        let deck = world.add_body(&desc).unwrap();
        let crates = under.iter().map(|tile| (*tile, world.add_body(&crate_on(*tile, 0.2)).unwrap())).collect();
        Self { world, deck, parts, crates }
    }

    fn cut(&mut self, gone: &[u32], pieces: &[BodyId]) {
        self.parts = self.parts.without(gone);
        self.world.change_body(self.deck, &with_parts(&self.parts), pieces).unwrap();
    }

    /// Takes a tile out, which stays there as a body of its own.
    fn knock_out(&mut self, tile: u32) {
        let (place, shape) = self.parts.all()[tile as usize].clone();
        let now = self.world.body(self.deck).unwrap().pose;
        let pose = Pose { position: now.point_to_world(place.position), rotation: now.rotation };
        let piece = self.world.add_body(&loose(shape, pose, TILE)).unwrap();
        self.cut(&[tile], &[piece]);
    }

    /// Nudges the crates, too weakly to move them, and lists which tile each of them touches.
    fn touched(&mut self) -> BTreeSet<(BodyId, u32)> {
        let mut touched = BTreeSet::new();
        for step in 0..30 {
            for (_, id) in self.crates.iter().filter(|_| step % 10 == 0) {
                let linear = DVec3::X * 0.01;
                self.world.set_motion(*id, Motion { linear, angular: DVec3::ZERO }).unwrap();
            }
            self.world.step().unwrap();
            for (_, id) in &self.crates {
                let contact = between(&self.world, self.deck, *id);
                touched.extend(contact.and_then(|contact| part_of(&contact, self.deck)).map(|part| (*id, part)));
            }
        }
        touched
    }
}

/// On the middle of a tile whose top is that high.
fn crate_on(tile: u32, top: f64) -> BodyDesc {
    let (x, z) = (f64::from(tile % COLUMNS), f64::from(tile / COLUMNS));
    loose(cuboid(0.4, 0.4, 0.4), at(x, top + 0.41, z), 20.0)
}

#[test]
fn a_part_keeps_its_number() {
    let all = parts(10);
    let numbers = |parts: &Parts| parts.numbers().collect::<Vec<_>>();
    assert_eq!((all.len(), numbers(&all)), (10, (0..10).collect()));
    let some = all.without(&[3, 0, 3, 4_000_000]);
    assert_eq!((some.len(), numbers(&some)), (8, vec![1, 2, 4, 5, 6, 7, 8, 9]));
    assert!(!some.has(3) && some.has(4) && !some.has(10) && !all.has(4_000_000));
    assert_eq!(some.all(), &tiles(10), "the list keeps those that are gone");
    let few = some.only(&[9, 3, 1, 77]);
    assert_eq!(numbers(&few), [1, 9], "3 was gone before");
    // Only what is there counts, not how it came to that.
    assert_eq!(all.without(&[3]).without(&[0]), some);
    assert_eq!(all.only(&[1, 9]), few);
    assert!(some != all && few != some && all == parts(10));
    assert!(parts(9) != all.without(&[9]), "another list");
    assert_eq!(few.without(&[1, 9]).len(), 0);
}

#[test]
fn volumes_are_right() {
    let corners = (0..8).map(|i| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32 * 2.0, (i >> 2) as f32 * 3.0));
    let pyramid = vec![Vec3::ZERO, Vec3::X * 3.0, Vec3::Y * 2.0, Vec3::Z];
    let turned = Pose { position: v(4.0, 5.0, 6.0), rotation: DQuat::from_rotation_z(0.7) };
    let shapes = [
        (cuboid(0.5, 1.0, 1.5), 6.0),
        (Shape::Sphere { radius: 0.5 }, PI / 6.0),
        (Shape::Capsule { half_height: 1.0, radius: 0.5 }, PI / 2.0 + PI / 6.0),
        (Shape::Hull { points: corners.collect() }, 6.0),
        (Shape::Hull { points: pyramid }, 1.0),
    ];
    let parts = Parts::new(shapes.iter().map(|(shape, _)| (turned, shape.clone())).collect()).unwrap();
    for (n, (shape, right)) in shapes.iter().enumerate() {
        let volume = parts.only(&[n as u32]).volume(n as u32);
        assert!((volume / right - 1.0).abs() < 1e-3, "{shape:?}: {volume} instead of {right}");
    }
}

/// Whether nothing was left or a part makes no sense: no such body, and a body that is there stays as it is.
#[test]
fn empties_and_bad_parts_are_refused() {
    let all = parts(3);
    for kind in KINDS {
        let mut world = World::new();
        let desc = body(kind, Layer::World, Shape::Parts(all.clone()), Pose::IDENTITY, 10.0);
        let id = world.add_body(&desc).unwrap();
        let shape = Shape::Parts(all.without(&[0, 1, 2]));
        assert!(world.add_body(&BodyDesc { shape: shape.clone(), ..desc.clone() }).is_err());
        let before = world.save().unwrap();
        assert!(world.change_body(id, &NewShape { shape, mass: 10.0, center_of_mass: None }, &[]).is_err());
        assert!(world.save().unwrap() == before);
        // Either the list is refused or the body.
        for bad in [(Pose::IDENTITY, cuboid(-1.0, 1.0, 1.0)), (at(f64::NAN, 0.0, 0.0), cuboid(1.0, 1.0, 1.0))] {
            let shape = Parts::new(vec![tiles(1).remove(0), bad.clone()]).map(Shape::Parts);
            let added = shape.and_then(|shape| world.add_body(&BodyDesc { shape, ..desc.clone() }));
            assert!(added.is_err(), "{kind:?}: {bad:?}");
        }
    }
}

/// The groups inside are nobody's business: it weighs, turns and carries like the same parts in a flat list.
#[test]
fn it_behaves_like_a_flat_list() {
    for gone in [vec![], vec![0, 7, 63, 64, 65, 130, 199], (20..180).collect()] {
        let left = parts(200).without(&gone);
        let states = [Shape::Parts(left.clone()), flat(&left)].map(|shape| {
            let mut world = World::new();
            let id = world.add_body(&loose(shape, at(3.0, 9.0, 1.0), 5000.0)).unwrap();
            (world.body(id).unwrap().center_of_mass, world.inverse_inertia(id).unwrap())
        });
        assert!((states[0].0 - states[1].0).length() < 1e-3, "{states:?}");
        let (one, other) = (states[0].1.to_cols_array(), states[1].1.to_cols_array());
        let most = other.iter().fold(0.0, |most: f64, x| most.max(x.abs()));
        assert!(one.iter().zip(other).all(|(a, b)| (a - b).abs() < most * 1e-3), "{states:?}");

        // Piles of three, some of them over a seam, and some over a hole.
        let ends = [Shape::Parts(left.clone()), flat(&left)].map(|shape| {
            let mut world = World::new();
            world.add_body(&floor()).unwrap();
            world.add_body(&body(BodyKind::Static, Layer::World, shape, at(0.0, 0.2, 0.0), 0.0)).unwrap();
            let mut crates = Vec::new();
            for (x, z) in [(0.0, 0.0), (4.5, 0.0), (10.0, 3.5), (15.5, 8.7), (19.0, 9.0)] {
                for y in [0.61, 1.42, 2.23] {
                    crates.push(world.add_body(&loose(cuboid(0.4, 0.4, 0.4), at(x, y, z), 20.0)).unwrap());
                }
            }
            run(&mut world, 240);
            crates.iter().map(|id| world.body(*id).unwrap().pose.position).collect::<Vec<_>>()
        });
        for (one, other) in ends[0].iter().zip(&ends[1]) {
            assert!(one.distance(*other) < 1e-3, "without {gone:?}: {one} and {other}");
        }
    }
}

/// Whoever of the two comes first, and in a flat list as well.
#[test]
fn a_contact_names_the_part() {
    for (crates_first, numbered) in [(false, true), (true, true), (false, false), (true, false)] {
        let mut world = World::new();
        let parts = parts(200);
        let shape = if numbered { Shape::Parts(parts.clone()) } else { flat(&parts) };
        let desc = body(BodyKind::Static, Layer::World, shape, Pose::IDENTITY, 0.0);
        let early = (!crates_first).then(|| world.add_body(&desc).unwrap());
        let crates = [0, 37, 66, 199].map(|tile| (tile, world.add_body(&crate_on(tile, 0.0)).unwrap()));
        let deck = early.unwrap_or_else(|| world.add_body(&desc).unwrap());
        let mut seen = BTreeSet::new();
        for _ in 0..20 {
            world.step().unwrap();
            for (tile, id) in crates {
                let Some(contact) = between(&world, deck, id) else { continue };
                assert_eq!(part_of(&contact, deck), Some(tile), "{crates_first} {numbered}: {contact:?}");
                assert_eq!(part_of(&contact, id), Some(0), "a crate is in one piece: {contact:?}");
                seen.insert(tile);
            }
        }
        assert_eq!(seen.len(), 4, "{crates_first} {numbered}");
    }
}

#[test]
fn a_contact_names_the_same_part_after_a_cut() {
    for kind in KINDS {
        let mut deck = Deck::new(kind, &[0, 37, 66, 199]);
        let all: BTreeSet<_> = deck.crates.iter().map(|(tile, id)| (*id, *tile)).collect();
        assert_eq!(deck.touched(), all, "{kind:?}");
        deck.cut(&[1, 2, 36, 38, 100], &[]);
        assert_eq!(deck.touched(), all, "{kind:?}, after the first cut");
        deck.cut(&[198], &[]);
        assert_eq!(deck.touched(), all, "{kind:?}, after the second cut");
        // Now the one under a crate.
        deck.cut(&[37], &[]);
        let fallen = deck.crates[1].1;
        run(&mut deck.world, 60);
        assert!(deck.world.body(fallen).unwrap().pose.position.y < 0.45, "{kind:?}: it hangs over a hole");
        let others: BTreeSet<_> = all.iter().filter(|(id, _)| *id != fallen).copied().collect();
        assert_eq!(deck.touched(), others, "{kind:?}, after the last cut");
    }
}

/// Both bodies have parts: a stool of two boards and a leg stands on a deck.
#[test]
fn both_sides_name_their_part() {
    for stool_first in [false, true] {
        let mut world = World::new();
        let boards = [-0.3, 0.3].map(|x| (at(x, 1.0, 0.0), cuboid(0.3, 0.05, 0.3)));
        let leg = (at(0.0, 0.45, 0.0), cuboid(0.3, 0.45, 0.3));
        let stool = Parts::new(boards.into_iter().chain([leg]).collect()).unwrap();
        let stool_desc = loose(Shape::Parts(stool.clone()), at(7.0, 0.01, 4.0), 20.0);
        let desc = body(BodyKind::Static, Layer::World, Shape::Parts(parts(200)), Pose::IDENTITY, 0.0);
        let first = world.add_body(if stool_first { &stool_desc } else { &desc }).unwrap();
        let second = world.add_body(if stool_first { &desc } else { &stool_desc }).unwrap();
        let (id, deck) = if stool_first { (first, second) } else { (second, first) };
        for cut in [false, true] {
            if cut {
                let leg = NewShape { shape: Shape::Parts(stool.only(&[2])), mass: 15.0, center_of_mass: None };
                world.change_body(id, &leg, &[]).unwrap();
            }
            let seen = (0..20).filter_map(|_| {
                world.step().unwrap();
                between(&world, deck, id)
            });
            let seen: Vec<_> = seen.map(|contact| (part_of(&contact, id), part_of(&contact, deck))).collect();
            assert!(!seen.is_empty(), "cut: {cut}");
            assert!(seen.iter().all(|pair| *pair == (Some(2), Some(87))), "cut: {cut}: {seen:?}");
        }
    }
}

/// Steps until the two touch. Gives that contact, and how `one` and `other` moved just before.
fn first_hit(world: &mut World, one: BodyId, other: BodyId) -> (Contact, [BodyState; 2]) {
    for _ in 0..300 {
        let before = [one, other].map(|id| world.body(id).unwrap());
        world.step().unwrap();
        if let Some(contact) = between(world, one, other) {
            assert!(contact.started && contact.impulse > 0.0, "{contact:?}");
            return (contact, before);
        }
    }
    panic!("they never met");
}

#[test]
fn a_hit_says_how_fast_it_was() {
    // Each with its top at 0.
    let shapes = [(Shape::Parts(parts(200)), 0.0), (flat(&parts(200)), 0.0), (cuboid(50.0, 0.5, 50.0), -0.5)];
    for ((shape, height), ball_first) in shapes.iter().flat_map(|shape| [(shape, false), (shape, true)]) {
        let mut world = World::new();
        let desc = body(BodyKind::Static, Layer::World, shape.clone(), at(0.0, *height, 0.0), 0.0);
        let early = (!ball_first).then(|| world.add_body(&desc).unwrap());
        let mut falling = ball(v(2.7, 5.08, 2.0), DVec3::X * 0.5);
        falling.continuous = false;
        let falling = world.add_body(&falling).unwrap();
        let deck = early.unwrap_or_else(|| world.add_body(&desc).unwrap());
        let (contact, _) = first_hit(&mut world, deck, falling);
        // From 5 m. One step of falling more or less is 0.16 m/s.
        let (speed, right) = (speed_from(&contact, deck), v(0.5, -(2.0 * GRAVITY * 5.0).sqrt(), 0.0));
        assert!((speed - right).length() < 0.35, "{speed} instead of {right}");
        // What lasts has no speed of its own, as it has no blow.
        let mut lasting = 0;
        for _ in 0..120 {
            world.step().unwrap();
            for contact in world.contacts().iter().filter(|contact| !contact.started) {
                assert_eq!((contact.speed, contact.impulse), (DVec3::ZERO, 0.0), "{contact:?}");
                lasting += 1;
            }
        }
        assert!(lasting > 0);
    }
}

/// Both move, and one of them spins: what counts is how the two places moved.
#[test]
fn a_hit_on_something_that_moves_counts_both() {
    let arm = (0..11).map(|i| (at(f64::from(i) - 5.0, 0.0, 0.0), cuboid(0.5, 0.25, 0.25)));
    let arm = Parts::new(arm.collect()).unwrap();
    for (spin, drift, cut) in [(0.0, 3.0, false), (2.0, 0.0, false), (2.0, 3.0, true)] {
        let mut world = World::new();
        let mut desc = loose(Shape::Parts(arm.clone()), at(0.0, 50.0, 0.0), 1000.0);
        desc.motion = Motion { linear: DVec3::NEG_Z * drift, angular: DVec3::Y * spin };
        let id = world.add_body(&desc).unwrap();
        if cut {
            // Without the far end its middle is elsewhere, but every place moves on as before.
            let left = NewShape { shape: Shape::Parts(arm.without(&[0, 1, 2])), mass: 700.0, center_of_mass: None };
            world.change_body(id, &left, &[]).unwrap();
        }
        let struck = world.add_body(&ball(v(4.0, 50.0, -1.0), DVec3::Z * 5.0)).unwrap();
        let (contact, [arm, struck]) = first_hit(&mut world, id, struck);
        let right =
            struck.motion.at(contact.point, struck.center_of_mass) - arm.motion.at(contact.point, arm.center_of_mass);
        let by_hand = 5.0 + drift + spin * 4.0;
        let speed = speed_from(&contact, id);
        // It turns on by up to 2 degrees within the step.
        assert!((speed - right).length() < 0.5, "spin {spin}, drift {drift}: {speed} instead of {right}");
        assert!((speed.z - by_hand).abs() < 0.6, "spin {spin}, drift {drift}: {speed} instead of {by_hand}");
        assert_eq!(part_of(&contact, id), Some(9));
    }
}

/// What lies on a part that stays doesn't land on it again, and sleeps on if the cut was far away.
#[test]
fn a_cut_far_away_is_not_felt() {
    for kind in KINDS {
        let mut deck = Deck::new(kind, &[0, 45, 87, 199]);
        run(&mut deck.world, 300);
        assert!(deck.crates.iter().all(|(_, id)| asleep(&deck.world, *id)), "{kind:?}");
        for round in 0..3 {
            match round {
                0 => deck.knock_out(150),
                1 => deck.cut(&[12, 13, 14, 110], &[]),
                _ => deck.knock_out(46), // right beside one
            }
            for step in 0..60 {
                deck.world.step().unwrap();
                if kind == BodyKind::Static && round < 2 {
                    assert!(deck.crates.iter().all(|(_, id)| asleep(&deck.world, *id)), "round {round}, step {step}");
                }
                let theirs = |c: &&Contact| c.started && deck.crates.iter().any(|(_, id)| [c.a, c.b].contains(id));
                let blow = deck.world.contacts().iter().find(theirs);
                assert!(blow.is_none(), "{kind:?}, round {round}, step {step}: {blow:?}");
            }
        }
    }
}

/// The hole is there for rays and for people too.
#[test]
fn a_hole_is_a_hole() {
    let mut world = World::new();
    let ground = world.add_body(&floor()).unwrap();
    let desc = body(BodyKind::Static, Layer::World, Shape::Parts(parts(200)), at(0.0, 3.0, 0.0), 0.0);
    let deck = world.add_body(&desc).unwrap();
    let position = v(5.0, 3.01, 0.0);
    let who = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap();
    run(&mut world, 60);
    world.change_body(deck, &with_parts(&parts(200).without(&[67])), &[]).unwrap();
    let below = |world: &World, x: f64, z: f64| world.cast_ray(v(x, 5.0, z), v(x, -1.0, z), &[]).map(|hit| hit.body);
    assert_eq!((below(&world, 7.0, 3.0), below(&world, 8.0, 3.0)), (Some(ground), Some(deck)));
    run(&mut world, 60);
    assert_eq!(world.character(who).unwrap().ground, Some(deck));
    world.change_body(deck, &with_parts(&parts(200).without(&[67, 5])), &[]).unwrap();
    run(&mut world, 90);
    let fallen = world.character(who).unwrap();
    assert!(fallen.ground == Some(ground) && fallen.position.y < 0.1, "{fallen:?}");
}

/// Also between a cut and the step after it.
#[test]
fn a_saved_cut_goes_on_exactly() {
    for kind in KINDS {
        let mut deck = Deck::new(kind, &[3, 45, 199]);
        // One that leans on others, so it isn't at rest when the cut comes.
        deck.world.add_body(&loose(cuboid(0.4, 0.4, 0.4), at(5.4, 1.7, 2.3), 20.0)).unwrap();
        run(&mut deck.world, 36);
        for round in 0..2 {
            if round == 0 {
                deck.knock_out(44);
            } else {
                deck.cut(&[45, 90], &[]);
            }
            let saves = [(); 6].map(|()| {
                let text = deck.world.save().unwrap();
                deck.world.step().unwrap();
                text
            });
            run(&mut deck.world, 30);
            let end = deck.world.save().unwrap();
            for (step, text) in saves.iter().enumerate() {
                let parts = |id: BodyId| (id == deck.deck).then(|| Shape::Parts(deck.parts.clone()));
                let mut loaded = World::load(text, &parts).unwrap();
                assert!(loaded.exact, "{kind:?}, round {round}, step {step}");
                run(&mut loaded.world, 36 - step as u32);
                assert!(loaded.world.save().unwrap() == end, "{kind:?}, round {round}, step {step}");
            }
        }
    }
}

#[test]
fn a_save_asks_for_the_parts() {
    for kind in KINDS {
        let mut deck = Deck::new(kind, &[3]);
        deck.cut(&[8, 9], &[]);
        run(&mut deck.world, 10);
        let (text, now) = (deck.world.save().unwrap(), deck.parts.clone());
        let load =
            |shape: Option<Shape>| World::load(&text, &|id| shape.clone().filter(|_| id == deck.deck)).map(|_| ());
        load(Some(Shape::Parts(now.clone()))).unwrap();
        let missing = load(None);
        assert!(matches!(missing, Err(PhysicsError::GroundMissing(id)) if id == deck.deck), "{missing:?}");
        let mut moved = tiles(200);
        moved[50].0.position.x += 0.01;
        let moved = Parts::new(moved).unwrap().without(&[8, 9]);
        for other in [parts(200), now.without(&[10]), parts(200).without(&[8]), moved, parts(220).without(&[8, 9])] {
            let changed = load(Some(Shape::Parts(other)));
            assert!(matches!(changed, Err(PhysicsError::GroundChanged(id)) if id == deck.deck), "{changed:?}");
        }
    }
}

/// Rule 9: the save grows with what broke, not with the size of the thing.
#[test]
fn a_save_does_not_grow_with_the_parts() {
    for kind in KINDS {
        let size = |count: u32, gone: u32| {
            let mut world = World::new();
            let left = parts(count).without(&(0..gone).map(|i| i * 7).collect::<Vec<_>>());
            let desc = body(kind, Layer::World, Shape::Parts(left), at(0.0, 50.0, 0.0), 1000.0);
            world.add_body(&desc).unwrap();
            world.step().unwrap();
            world.save().unwrap().len()
        };
        let (small, big, cut) = (size(100, 0), size(5000, 0), size(5000, 100));
        // Some numbers in it have more digits than others.
        assert!(big < small + 300, "{kind:?}: {small} bytes for 100 parts, {big} for 5,000");
        assert!(cut < big + 300 + 100 * 32, "{kind:?}: {big} bytes whole, {cut} without 100 parts");
    }
}

/// Jolt counts speed at the centre of mass. A cut moves that, but nothing else.
#[test]
fn a_cut_changes_no_motion() {
    let mut world = World::new();
    let all = parts(200);
    let mut desc = loose(Shape::Parts(all.clone()), at(0.0, 50.0, 0.0), TILE * 200.0);
    desc.motion = Motion { linear: v(3.0, -1.0, 0.5), angular: v(0.2, 1.0, -0.3) };
    let id = world.add_body(&desc).unwrap();
    let before = world.body(id).unwrap();
    let half: Vec<_> = (0..200).filter(|n| n % COLUMNS < 12).collect();
    world.change_body(id, &with_parts(&all.without(&half)), &[]).unwrap();
    let after = world.body(id).unwrap();
    assert!((after.mass.unwrap() - TILE * 80.0).abs() < 1.0 && after.pose == before.pose, "{after:?}");
    assert!((after.center_of_mass.x - 15.5).abs() < 1e-3, "{after:?}");
    for place in [v(0.0, 50.0, 0.0), v(15.0, 50.0, 9.0)] {
        let speeds = [before, after].map(|state| state.motion.at(place, state.center_of_mass));
        assert!((speeds[0] - speeds[1]).length() < 1e-3, "{speeds:?}");
    }
}

#[test]
fn the_same_cuts_give_the_same_bits() {
    let end = || {
        let mut deck = Deck::new(BodyKind::Dynamic, &[3, 45, 46, 199]);
        for tile in [44, 45, 2, 180] {
            run(&mut deck.world, 20);
            deck.knock_out(tile);
        }
        run(&mut deck.world, 60);
        deck.world.save().unwrap()
    };
    assert!(end() == end());
}
