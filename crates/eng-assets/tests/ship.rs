//! Can people stand, walk and climb in a cooked ship, is she closed, and does she float upright?
//!
//! Private ships are checked with the same code:
//! `SHIP=x.model.ron MASS=4.2e6 PLACES="deck:0,6,3; hold:0,-6,2" cargo test -p eng-assets --test ship -- --ignored --nocapture`
//! Add `DECKS="7.8, 5.3"` to also drop crates on the decks at those heights.

use eng_assets::AssetManifest;
use eng_core::*;
use eng_ocean::{FlatWater, buoyancy};
use eng_physics::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

const HEIGHT: f64 = 1.8;
const RADIUS: f64 = 0.3;

fn body(manifest: &AssetManifest, kind: BodyKind, mass: f64, rotation: DQuat, y: f64) -> BodyDesc {
    BodyDesc {
        kind,
        layer: Layer::Hull,
        shape: manifest.colliders.clone().expect("a ship has colliders"),
        pose: Pose { position: DVec3::new(0.0, y, 0.0), rotation },
        motion: Motion::default(),
        mass,
        center_of_mass: manifest.center_of_mass,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    }
}

/// Puts a person above `place` and returns where they come to rest, or what went wrong.
fn stand(manifest: &AssetManifest, name: &str, place: DVec3) -> (World, CharacterId, DVec3) {
    let mut world = World::new();
    let ship = world.add_body(&body(manifest, BodyKind::Static, 1.0, DQuat::IDENTITY, 0.0)).unwrap();
    let desc = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position: place + DVec3::Y * 0.1 };
    let person = world.add_character(&desc).unwrap();
    walk(&mut world, person, DVec3::ZERO, 2.0);
    let state = world.character(person).unwrap();
    assert_eq!(state.ground, Some(ship), "{name}: nobody can stand at {place}; they are at {}", state.position);
    let moved = state.position - place;
    assert!(moved.length() < 0.25, "{name}: standing at {place} pushed them {moved}");
    let (feet, head) = (state.position + DVec3::Y * 0.1, state.position + DVec3::Y * (HEIGHT + 0.02));
    assert!(world.cast_ray(feet, head, &[]).is_none(), "{name}: no headroom at {place}");
    (world, person, state.position)
}

fn walk(world: &mut World, person: CharacterId, velocity: DVec3, seconds: f64) {
    world.set_character_input(person, CharacterInput { walk: velocity, jump: false }).unwrap();
    for _ in 0..(seconds / DT) as usize {
        world.step().unwrap();
    }
}

/// Share of rays from a room, level or downwards, that get out of the ship.
fn leaks(world: &World, eye: DVec3) -> f64 {
    let (mut out, mut all) = (0, 0);
    for down in 0..20 {
        for turn in 0..180 {
            let (pitch, yaw) = (-(down as f64) * 4.4_f64.to_radians(), (turn as f64 * 2.0).to_radians());
            let direction = DVec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            all += 1;
            out += world.cast_ray(eye, eye + direction * 200.0, &[]).is_none() as usize;
        }
    }
    out as f64 / all as f64
}

/// Drops crates all over the decks of a ship that has settled in calm water. Returns for each its place
/// and its largest speed relative to the deck, in mm/s, between 5 and 15 seconds later.
fn crates_at_rest(
    manifest: &AssetManifest,
    mass: f64,
    decks: &[f64],
    half: f64,
    ends: (f64, f64),
) -> Vec<(DVec3, f64)> {
    let hull = manifest.float.as_ref().expect("a ship has float data");
    let mut world = World::new();
    let line = hull.waterline(mass).expect("she floats");
    let ship = world.add_body(&body(manifest, BodyKind::Dynamic, mass, DQuat::IDENTITY, -line)).unwrap();
    let mut forces = Vec::new();
    let mut run = |world: &mut World, seconds: f64, each: &mut dyn FnMut(&World)| {
        for _ in 0..(seconds / DT) as usize {
            let state = world.body(ship).unwrap();
            let water = FlatWater::default();
            buoyancy(&water, hull, mass, &state.pose, state.center_of_mass, &state.motion, 0.0, &mut forces);
            for force in &forces {
                world.add_force(ship, *force).unwrap();
            }
            world.step().unwrap();
            each(world);
        }
    };
    run(&mut world, 60.0, &mut |_| ());

    let pose = world.body(ship).unwrap().pose;
    let steps = |from: f64, to: f64, by: f64| (0..=((to - from) / by) as usize).map(move |i| from + by * i as f64);
    let mut crates = Vec::new();
    for &y in decks {
        for (z, x) in steps(ends.0, ends.1, 1.37).flat_map(|z| steps(-half, half, 1.6).map(move |x| (z, x))) {
            // Only where the whole crate finds a floor: not over a hatch, a step or the edge.
            let mut tops = Vec::new();
            for (dx, dz) in (0..9).map(|i| ((i % 3 - 1) as f64 * 0.45, (i / 3 - 1) as f64 * 0.45)) {
                let at = |up: f64| pose.point_to_world(DVec3::new(x + dx, y + up, z + dz));
                tops.extend(world.cast_ray(at(0.9), at(-0.3), &[]).map(|hit| pose.point_to_local(hit.point).y));
            }
            let (low, high) = tops.iter().fold((f64::MAX, f64::MIN), |(l, h), &t| (l.min(t), h.max(t)));
            if tops.len() < 9 || high - low > 0.09 {
                continue;
            }
            let position = pose.point_to_world(DVec3::new(x, high + 0.405, z));
            let desc = BodyDesc {
                layer: Layer::Prop,
                shape: Shape::Box { half: Vec3::splat(0.4) },
                pose: Pose { position, rotation: pose.rotation },
                mass: 20.0,
                center_of_mass: None,
                ..body(manifest, BodyKind::Dynamic, 20.0, DQuat::IDENTITY, 0.0)
            };
            crates.push((world.add_body(&desc).unwrap(), DVec3::new(x, y, z), 0.0_f64));
        }
    }
    run(&mut world, 5.0, &mut |_| ());
    run(&mut world, 10.0, &mut |world| {
        let deck = world.body(ship).unwrap();
        for (id, _, fastest) in &mut crates {
            let state = world.body(*id).unwrap();
            let slip = state.motion.linear - deck.motion.at(state.pose.position, deck.center_of_mass);
            *fastest = fastest.max(slip.length() * 1000.0);
        }
    });
    crates.into_iter().map(|(_, place, fastest)| (place, fastest)).collect()
}

/// Lets her go at a 20 degree heel in calm water. Returns the largest tilt after `seconds`, and her height.
fn float(manifest: &AssetManifest, mass: f64, seconds: f64) {
    let hull = manifest.float.as_ref().expect("a ship has float data");
    let line = hull.waterline(mass).expect("she floats");
    let started = Instant::now();
    let mut world = World::new();
    let heel = DQuat::from_rotation_z(-20.0_f64.to_radians());
    let ship = world.add_body(&body(manifest, BodyKind::Dynamic, mass, heel, -line)).unwrap();
    let tilt = |state: &BodyState| (state.pose.rotation * DVec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees();
    assert!((tilt(&world.body(ship).unwrap()) - 20.0).abs() < 0.01);
    let water = FlatWater::default();
    let (mut forces, mut largest, mut late) = (Vec::new(), 0.0_f64, 0.0_f64);
    let steps = (seconds / DT) as usize;
    for i in 0..steps {
        let state = world.body(ship).unwrap();
        buoyancy(&water, hull, mass, &state.pose, state.center_of_mass, &state.motion, i as f64 * DT, &mut forces);
        for force in &forces {
            world.add_force(ship, *force).unwrap();
        }
        world.step().unwrap();
        let now = tilt(&world.body(ship).unwrap());
        largest = largest.max(now);
        if i > steps * 3 / 4 {
            late = late.max(now);
        }
    }
    let state = world.body(ship).unwrap();
    let off = state.pose.position.y + line;
    println!(
        "floats: waterline at y = {line:.3} for {:.0} t; after {seconds} s she is {:.1} mm off it and tilted {late:.3} degrees at most \
         (heeled {largest:.1} at first). {:.3} ms a step",
        mass / 1000.0,
        off * 1000.0,
        started.elapsed().as_secs_f64() * 1000.0 / steps as f64,
    );
    assert!(largest < 25.0, "she rolled to {largest} degrees");
    assert!(late < 1.0, "she still lists {late} degrees");
    assert!(off.abs() < 0.15, "she floats {off} m from the calculated waterline");
}

fn load(path: &Path) -> AssetManifest {
    let started = Instant::now();
    let manifest = AssetManifest::load(path).unwrap();
    let Some(Shape::Compound { parts }) = &manifest.colliders else { panic!("a ship has colliders") };
    println!(
        "{}: {} shapes, manifest read in {:.0} ms",
        path.display(),
        parts.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    manifest
}

fn test_ship() -> AssetManifest {
    load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/cooked/test_ship/test_ship.model.ron"))
}

#[test]
fn people_can_stand_on_deck_and_below() {
    let ship = test_ship();
    for (name, place) in [("main deck", DVec3::new(1.5, 1.57, 5.0)), ("lower deck", DVec3::new(1.0, -0.53, 6.0))] {
        let (mut world, person, at) = stand(&ship, name, place);
        for direction in [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z] {
            walk(&mut world, person, direction * 1.4, 1.0);
        }
        let end = world.character(person).unwrap().position;
        assert!((end.y - at.y).abs() < 0.2, "{name}: walking about took them from {at} to {end}");
    }
}

#[test]
fn the_ladder_leads_through_the_hatch() {
    let ship = test_ship();
    let (mut world, person, at) = stand(&ship, "foot of the ladder", DVec3::new(0.0, -0.52, 0.2));
    walk(&mut world, person, DVec3::NEG_Z * 1.0, 6.0);
    let end = world.character(person).unwrap().position;
    assert!(end.y > 1.4 && end.z < -3.2, "from {at} they only got to {end}");
}

#[test]
fn the_hull_has_no_gaps() {
    let ship = test_ship();
    let mut world = World::new();
    world.add_body(&body(&ship, BodyKind::Static, 1.0, DQuat::IDENTITY, 0.0)).unwrap();
    for eye in [DVec3::new(0.0, 0.6, 6.0), DVec3::new(0.5, 0.6, -5.0), DVec3::new(0.0, -1.2, 2.0)] {
        assert_eq!(leaks(&world, eye), 0.0, "daylight from {eye}");
    }
}

#[test]
fn she_floats_upright_and_comes_back_from_a_heel() {
    let ship = test_ship();
    float(&ship, 364_000.0, 60.0);
}

/// Gate 6 asks this of the simple test hull. Here the deck is rounded and made of many shapes.
#[test]
fn crates_come_to_rest_anywhere_on_her_decks() {
    let crates = crates_at_rest(&test_ship(), 364_000.0, &[1.6, -0.5], 2.7, (-12.0, 13.0));
    assert!(crates.len() > 80, "only {} crates found a place", crates.len());
    let restless: Vec<_> = crates.iter().filter(|(_, speed)| *speed > 5.0).collect();
    assert!(restless.is_empty(), "{} of {} crates don't rest: {restless:.1?}", restless.len(), crates.len());
}

#[test]
#[ignore = "needs SHIP, MASS and PLACES"]
fn a_private_ship() {
    let get = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let ship = load(&PathBuf::from(get("SHIP")));
    for place in get("PLACES").split(';') {
        let (name, at) = place.trim().split_once(':').expect("name:x,y,z");
        let at: Vec<f64> = at.split(',').map(|n| n.trim().parse().unwrap()).collect();
        let (mut world, person, feet) = stand(&ship, name, DVec3::new(at[0], at[1], at[2]));
        let gaps = leaks(&world, feet + DVec3::Y * 1.0);
        for direction in [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z] {
            walk(&mut world, person, direction * 1.4, 1.0);
        }
        let end = world.character(person).unwrap().position;
        println!("{name}: stands at {feet:.3}, after a short walk at {end:.3}; {:.2}% of rays get out", gaps * 100.0);
        assert!((end.y - feet.y).abs() < 0.5, "{name}: fell from {feet} to {end}");
    }
    let mass = get("MASS").parse().unwrap();
    float(&ship, mass, 120.0);
    if let Ok(decks) = std::env::var("DECKS") {
        let decks: Vec<f64> = decks.split(',').map(|n| n.trim().parse().unwrap()).collect();
        for deck in decks {
            let crates = crates_at_rest(&ship, mass, &[deck], 5.0, (-24.0, 24.0));
            let restless = crates.iter().filter(|(_, speed)| *speed > 5.0).count();
            println!("deck at y = {deck}: {restless} of {} crates move faster than 5 mm/s", crates.len());
        }
    }
}
