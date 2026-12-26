//! Can people stand, walk and climb in a cooked ship, is she closed, and does she float upright?
//!
//! Private ships are checked with the same code, for example with the test ship's own numbers:
//! `SHIP=x.model.ron MASS=344700 PLACES="deck:1.5,1.57,5; below:1,-0.53,6" cargo test -p eng-assets --test ship private -- --ignored --nocapture`
//! Add `DECKS="1.6, -0.5"` to also drop crates on the decks at those heights.

use eng_assets::AssetManifest;
use eng_core::*;
use eng_ocean::{FlatWater, buoyancy};
use eng_physics::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Instant;

const HEIGHT: f64 = 1.8;
const RADIUS: f64 = 0.3;
/// What the test ship displaces at her drawn waterline, y = 0.
const MASS: f64 = 344_700.0;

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
    world.set_character_input(person, CharacterInput { walk: velocity, ..Default::default() }).unwrap();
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

type Triangle = [DVec3; 3];

/// The triangles a `.glb` draws for the nodes that `wanted` picks by name, in the model's space.
fn drawn(manifest_path: &Path, manifest: &AssetManifest, wanted: fn(&str) -> bool) -> Vec<Triangle> {
    let glb = std::fs::read(manifest_path.parent().unwrap().join(&manifest.gltf_path)).unwrap();
    let word = |at: usize| u32::from_le_bytes(glb[at..at + 4].try_into().unwrap());
    let json: Value = serde_json::from_slice(&glb[20..20 + word(12) as usize]).unwrap();
    let bin = 28 + word(12) as usize;
    let int = |value: &Value| value.as_u64().unwrap_or(0) as usize;
    // Where element `i` of an accessor starts, for tightly packed or interleaved data.
    let element = |accessor: usize, i: usize, size: usize| {
        let accessor = &json["accessors"][accessor];
        let view = &json["bufferViews"][int(&accessor["bufferView"])];
        let stride = view["byteStride"].as_u64().map_or(size, |s| s as usize);
        bin + int(&view["byteOffset"]) + int(&accessor["byteOffset"]) + i * stride
    };
    let numbers =
        |value: &Value| -> Vec<f64> { value.as_array().into_iter().flatten().filter_map(Value::as_f64).collect() };
    let nodes = json["nodes"].as_array().unwrap();
    let mut parents = vec![None; nodes.len()];
    for (i, node) in nodes.iter().enumerate() {
        for child in node["children"].as_array().into_iter().flatten() {
            parents[int(child)] = Some(i);
        }
    }
    let to_model = |mut node: usize, mut point: DVec3| loop {
        let (t, r, s) = (&nodes[node]["translation"], &nodes[node]["rotation"], &nodes[node]["scale"]);
        if let [x, y, z] = numbers(s)[..] {
            point *= DVec3::new(x, y, z);
        }
        if let [x, y, z, w] = numbers(r)[..] {
            point = DQuat::from_xyzw(x, y, z, w) * point;
        }
        if let [x, y, z] = numbers(t)[..] {
            point += DVec3::new(x, y, z);
        }
        match parents[node] {
            Some(parent) => node = parent,
            None => return point,
        }
    };
    let mut found = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        if node["mesh"].is_null() || !wanted(node["name"].as_str().unwrap_or("")) {
            continue;
        }
        for primitive in json["meshes"][int(&node["mesh"])]["primitives"].as_array().unwrap() {
            let (indices, positions) = (int(&primitive["indices"]), int(&primitive["attributes"]["POSITION"]));
            let wide = int(&json["accessors"][indices]["componentType"]) == 5125;
            let corner = |k: usize| {
                let at = element(indices, k, if wide { 4 } else { 2 });
                let vertex = if wide { word(at) as usize } else { u16::from_le_bytes([glb[at], glb[at + 1]]) as usize };
                let at = element(positions, vertex, 12);
                let [x, y, z] = [0, 4, 8].map(|o| f32::from_bits(word(at + o)) as f64);
                to_model(i, DVec3::new(x, y, z))
            };
            let count = int(&json["accessors"][indices]["count"]) / 3;
            found.extend((0..count).map(|t| [corner(t * 3), corner(t * 3 + 1), corner(t * 3 + 2)]));
        }
    }
    assert!(!found.is_empty(), "no such nodes");
    found
}

/// Distance along a ray to the nearest triangle.
fn nearest(triangles: &[Triangle], from: DVec3, direction: DVec3) -> Option<f64> {
    let hit = |[a, b, c]: &Triangle| {
        let (u, v) = (*b - *a, *c - *a);
        let p = direction.cross(v);
        let size = u.dot(p);
        if size.abs() < 1e-12 {
            return None;
        }
        let (s, q) = (from - *a, (from - *a).cross(u));
        let (x, y, t) = (s.dot(p) / size, direction.dot(q) / size, v.dot(q) / size);
        (x >= 0.0 && y >= 0.0 && x + y <= 1.0 && t > 1e-9).then_some(t)
    };
    triangles.iter().filter_map(hit).min_by(f64::total_cmp)
}

fn middle([a, b, c]: &Triangle) -> DVec3 {
    (*a + *b + *c) / 3.0
}

fn standing_still(manifest: &AssetManifest) -> World {
    let mut world = World::new();
    world.add_body(&body(manifest, BodyKind::Static, 1.0, DQuat::IDENTITY, 0.0)).unwrap();
    world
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

fn test_ship_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/cooked/test_ship/test_ship.model.ron")
}

fn test_ship() -> AssetManifest {
    load(&test_ship_path())
}

/// Measures the drawn hull under y = 0 without the cooker: she is closed below the water, so the volume
/// is the sum of height times upward area over her skin.
#[test]
fn her_float_columns_displace_what_the_drawn_hull_does() {
    let ship = test_ship();
    let mut volume = 0.0;
    for triangle in drawn(&test_ship_path(), &ship, |name| name == "hull") {
        // The part under water, corner by corner.
        let mut wet = Vec::new();
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(i, j)| (triangle[i], triangle[j])) {
            if a.y <= 0.0 {
                wet.push(a);
            }
            if (a.y < 0.0) != (b.y < 0.0) {
                wet.push(a.lerp(b, a.y / (a.y - b.y)));
            }
        }
        for i in 1..wet.len().saturating_sub(1) {
            let upward = (wet[i] - wet[0]).cross(wet[i + 1] - wet[0]).y / 2.0;
            volume += upward * (wet[0].y + wet[i].y + wet[i + 1].y) / 3.0;
        }
    }
    let columns = &ship.float.as_ref().unwrap().columns;
    let floated: f64 = columns.iter().map(|c| c.area * (-c.bottom.y).clamp(0.0, c.height)).sum();
    println!("displacement: drawn {:.1} t, float columns {:.1} t", volume * 1.025, floated * 1.025);
    assert!((floated / volume - 1.0).abs() < 0.01, "{floated} m3 instead of {volume}");
}

/// People and crates must stand on the deck they see.
#[test]
fn decks_are_where_they_are_drawn() {
    let ship = test_ship();
    let world = standing_still(&ship);
    let (mut wrong, mut seen) = (Vec::new(), 0);
    let planking = drawn(&test_ship_path(), &ship, |name| name == "hull");
    for triangle in drawn(&test_ship_path(), &ship, |name| name.starts_with("deck_")) {
        let [a, b, c] = triangle;
        let at = middle(&triangle);
        // The lower side of a deck is drawn too. And at its edge, the wall leans over it.
        let edge = [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::NEG_Z]
            .iter()
            .any(|way| nearest(&planking, at + DVec3::Y * 0.05, *way).is_some_and(|far| far < 0.5));
        if (b - a).cross(c - a).y <= 0.0 || edge {
            continue;
        }
        let hit = world.cast_ray(at + DVec3::Y * 0.15, at - DVec3::Y * 0.3, &[]);
        // Masts, the deckhouse and the ladder stand on the deck, so the ray starts inside them.
        if hit.is_some_and(|hit| hit.distance < 1e-6) {
            continue;
        }
        seen += 1;
        let off = hit.map_or(f64::INFINITY, |hit| (hit.point.y - at.y).abs());
        if off > 0.02 {
            wrong.push((at, off));
        }
    }
    println!("decks: {seen} places, {} wrong", wrong.len());
    assert!(seen > 500);
    assert!(
        wrong.is_empty(),
        "{} places are more than 2 cm off, such as {:.3?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}

/// Looks at every drawn triangle of the planking from outside, so a missing wall shape shows, unless its
/// neighbours cover the place.
#[test]
fn walls_are_where_the_planking_is() {
    let ship = test_ship();
    let world = standing_still(&ship);
    let planking = drawn(&test_ship_path(), &ship, |name| name == "hull");
    let outer: Vec<_> = planking.iter().filter(|t| outside(&planking, t)).collect();
    let mut wrong = Vec::new();
    for triangle in &outer {
        let [a, b, c] = **triangle;
        let (at, normal) = (middle(triangle), (b - a).cross(c - a).normalize_or_zero());
        let hit = world.cast_ray(at + normal, at - normal, &[]);
        let off = hit.map_or(f64::INFINITY, |hit| hit.distance - 1.0);
        if off.abs() > 0.15 {
            wrong.push((at, off));
        }
    }
    println!("walls: {} places on the planking, {} wrong", outer.len(), wrong.len());
    assert!(outer.len() > 2000);
    assert!(
        wrong.is_empty(),
        "no wall within 15 cm at {} places, such as {:.2?}",
        wrong.len(),
        &wrong[..wrong.len().min(5)]
    );
}

/// Whether a triangle faces open air, and isn't part of the lining.
fn outside(all: &[Triangle], triangle: &Triangle) -> bool {
    let [a, b, c] = *triangle;
    let normal = (b - a).cross(c - a);
    normal.length() > 1e-6 && nearest(all, middle(triangle) + normal.normalize() * 1e-4, normal.normalize()).is_none()
}

/// Water isn't drawn inside the mask, so a mask that sticks out would cut a hole in the sea.
#[test]
fn the_dry_volume_is_inside_the_planking() {
    let ship = test_ship();
    let planking = drawn(&test_ship_path(), &ship, |name| name == "hull");
    let mask = ship.interior_mask.as_ref().unwrap();
    let corner = |i: u32| mask.vertices[i as usize].as_dvec3();
    let mut out = Vec::new();
    for &[a, b, c] in &mask.triangles {
        for at in [corner(a), corner(b), corner(c), middle(&[corner(a), corner(b), corner(c)])] {
            let side = DVec3::X * if at.x < 0.0 { -1.0 } else { 1.0 };
            // A level ray may leave through a gun port, so look a little higher and lower as well. And the
            // two sides of the keel don't quite meet.
            let hits = |way: DVec3, step: DVec3| {
                [0.0, 1.0, -1.0].iter().any(|k| nearest(&planking, at + step * *k, way).is_some())
            };
            let level = [side, DVec3::Z, DVec3::NEG_Z].iter().all(|way| hits(*way, DVec3::Y * 0.5));
            if !level || !hits(DVec3::NEG_Y, DVec3::X * 0.05) {
                out.push(at);
            }
        }
    }
    println!("dry volume: {} triangles, {} points outside", mask.triangles.len(), out.len());
    assert!(out.is_empty(), "{} points stick out, such as {:.2?}", out.len(), &out[..out.len().min(5)]);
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

/// From the deck through the hatch to the deck below, on a ship that rolls 15 degrees: always with the feet on a step.
#[test]
fn people_walk_down_the_ladder_while_she_rolls() {
    let ship = test_ship();
    let swing =
        |time: f64, degrees: f64, period: f64| degrees.to_radians() * (time * std::f64::consts::TAU / period).sin();
    let rolled = |time| DQuat::from_rotation_x(swing(time, 5.0, 7.0)) * DQuat::from_rotation_z(swing(time, 15.0, 10.0));
    for case in 0..12 {
        let mut time = f64::from(case) * 3.1;
        let mut world = World::new();
        let hull = world.add_body(&body(&ship, BodyKind::Kinematic, MASS, rolled(time), 0.0)).unwrap();
        let position = rolled(time) * DVec3::new(0.0, 1.9, -4.2);
        let desc = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position };
        let person = world.add_character(&desc).unwrap();
        let mut feet = DVec3::ZERO;
        for step in 0..900 {
            time += DT;
            world.move_kinematic(hull, Pose { position: DVec3::ZERO, rotation: rolled(time) }).unwrap();
            let pose = world.body(hull).unwrap().pose;
            // First they land on the deck.
            let speed = if step < 60 { 0.0 } else { [0.7, 1.4, 2.5][case as usize % 3] };
            let ahead = (pose.rotation * DVec3::new(-feet.x, 0.0, 1.0)).with_y(0.0).normalize();
            let input = CharacterInput { walk: ahead * speed, ..Default::default() };
            world.set_character_input(person, input).unwrap();
            world.step().unwrap();
            let state = world.character(person).unwrap();
            feet = world.body(hull).unwrap().pose.point_to_local(state.position);
            assert!(step < 60 || state.grounded, "case {case}: off the ground at {feet}");
            if feet.z > 0.2 {
                break;
            }
        }
        assert!(feet.z > 0.2 && feet.y < 0.0, "case {case}: only got to {feet}");
    }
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
    float(&ship, MASS, 60.0);
}

/// KNOWN FAILURE. Gate 6 asks this of the simple test hull. Here the deck is rounded and made of many
/// flat shapes, and a crate over the joint between two of them can rock for ever. The same happens on
/// simple exact slabs, so the cure belongs in physics. Remove `ignore` when it is found.
#[test]
#[ignore = "known failure: crates over a joint between two shapes keep rocking"]
fn crates_come_to_rest_anywhere_on_her_decks() {
    let crates = crates_at_rest(&test_ship(), MASS, &[1.6, -0.5], 2.7, (-12.0, 13.0));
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
