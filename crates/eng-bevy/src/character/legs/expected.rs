//! What `legs` has to give: written before it, from `docs/specs/PEOPLE.md`, step A1, from its own promise and from
//! geometry. Real people of the simulation walk everywhere the plan names. "(ours)" marks a limit that neither gives.

use super::*;
use eng_core::{DT, Pose};
use eng_physics::*;
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

/// The plan: five sizes of people, metres. And a planted foot slides, sinks or floats at most this much, metres.
const SIZES: [f64; 5] = [1.20, 1.50, 1.65, 1.75, 1.95];
const CLOSE: f64 = 0.01;
/// Lengths are exact but for rounding, metres.
const EXACT: f64 = 1e-6;
/// (ours) People turn about in half a second, radians per second. The simulation turns them at once.
const TURNS: f64 = TAU;

fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

/// Measured on the drawn man of 1.75 m. Others have the same shape.
fn build(height: f64) -> Build {
    let [hip, aside, thigh, shin, ankle, behind, heel, ball, tip] =
        [0.931, 0.1106, 0.4249, 0.4396, 0.0718, 0.077, 0.13, 0.06, 0.13].map(|metres| metres * height / 1.75);
    Build { hip, aside, thigh, shin, ankle, behind, heel, ball, tip }
}

/// One person after one step of the world. `pose` is the ground's.
struct Moment {
    pose: Pose,
    place: DVec3,
    faces: DQuat,
    feet: [Step; 2],
    legs: [Leg; 2],
}

struct Scene {
    name: String,
    build: Build,
    /// The fastest way of a foot from one print to the next, m/s on average.
    swing: f64,
    /// The top of the ground is flat and level, at 0 in its own space.
    level: bool,
    past: Vec<Moment>,
}

/// Boxes from two corners each, how they move, where someone starts on them, and whether their top is level at 0.
type Ground = (Vec<(DVec3, DVec3)>, fn(f64) -> Pose, DVec3, bool);

/// Someone walks on one body. `way` is speed and direction along its own axes at a time.
fn scene(
    name: &str,
    height: f64,
    (boxes, moves, start, level): &Ground,
    way: impl Fn(f64) -> DVec3,
    seconds: f64,
) -> Scene {
    let part = |(a, b): &(DVec3, DVec3)| {
        let half = ((*b - *a) / 2.0).abs().as_vec3();
        (Pose { position: (*a + *b) / 2.0, rotation: DQuat::IDENTITY }, Shape::Box { half })
    };
    let mut world = World::new();
    let ground = BodyDesc {
        kind: BodyKind::Kinematic,
        layer: Layer::Hull,
        shape: Shape::Compound { parts: boxes.iter().map(part).collect() },
        pose: moves(0.0),
        motion: Default::default(),
        mass: 1e6,
        center_of_mass: None,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    };
    let position = ground.pose.point_to_world(*start);
    let on = world.add_body(&ground).unwrap();
    let who = world.add_character(&CharacterDesc { height, radius: 0.3, mass: 75.0, position }).unwrap();
    let (build, mut angle) = (build(height), 0.0f64);
    let (mut past, mut swing, mut air) = (Vec::new(), 0.0f64, [0.0; 2]);
    for i in 1..=(seconds / DT) as u32 {
        let t = f64::from(i) * DT;
        world.move_kinematic(on, moves(t)).unwrap();
        let told = way(t);
        let walk = (world.body(on).unwrap().pose.rotation * told).with_y(0.0);
        world.set_character_input(who, CharacterInput { walk, ..Default::default() }).unwrap();
        world.step().unwrap();
        let (man, pose) = (world.character(who).unwrap(), world.body(on).unwrap().pose);
        if told != DVec3::ZERO {
            let rest = ((-told.x).atan2(-told.z) - angle + 3.0 * PI).rem_euclid(TAU) - PI;
            angle += rest.clamp(-TURNS * DT, TURNS * DT);
        }
        // They need a moment to come down.
        if t < 0.5 {
            continue;
        }
        let ahead = (pose.rotation * (DQuat::from_rotation_y(angle) * DVec3::NEG_Z)).with_y(0.0);
        let faces = DQuat::from_rotation_y((-ahead.x).atan2(-ahead.z));
        let sole = |p: &Footprint| {
            assert_eq!(p.on, on);
            Sole { place: pose.point_to_world(p.place), turn: pose.rotation * p.turn }
        };
        let feet = [0, 1].map(|k| {
            let Foot { print, next } = &man.stride.feet[k];
            air[k] = if next.is_some() { air[k] + DT } else { 0.0 };
            if let Some(next) = next.filter(|next| next.done > 0.9) {
                swing = swing.max(print.place.distance(next.print.place) * next.done / air[k]);
            }
            Step { from: sole(print), to: next.map(|next| (sole(&next.print), next.done)) }
        });
        let legs = legs(&build, man.position, faces, &feet);
        past.push(Moment { pose, place: man.position, faces, feet, legs });
    }
    Scene { name: format!("{name}, {height} m"), build, swing, level: *level, past }
}

/// Twelve steps of 17 x 29 cm, the plan's, towards -z from z = 0. `way` is 1 for up and -1 for down.
fn stairs(way: f64) -> Vec<(DVec3, DVec3)> {
    let slab = |from: f64, to: f64, top: f64| (v(-3.0, -4.0, from), v(3.0, top, to));
    let steps = (0..12).map(f64::from).map(|i| slab(-(i + 1.0) * 0.29, -i * 0.29, way * (i + 1.0) * 0.17));
    steps.chain([slab(0.0, 5.0, 0.0), slab(-15.0, -12.0 * 0.29, way * 12.0 * 0.17)]).collect()
}

/// The plan's floor that rolls by 15 degrees. It pitches by 6 as well, as in the tests of the simulation.
fn rolling(t: f64) -> Pose {
    let swing = |degrees: f64, period: f64| degrees.to_radians() * (TAU * t / period).sin();
    let rotation = DQuat::from_rotation_x(swing(6.0, 7.0)) * DQuat::from_rotation_z(swing(15.0, 10.0));
    Pose { position: v(0.0, 2.0, 0.0), rotation }
}

/// Back and forth at up to 1.5 m/s, while it turns.
fn cart(t: f64) -> Pose {
    let position = v(3.0 * (1.0 - (0.5 * t).cos()), 1.0, 0.0);
    Pose { position, rotation: DQuat::from_rotation_y(0.3 * (0.4 * t).sin()) }
}

/// Everybody stands for a second, walks, and stands again for two. Made once, for all tests.
static EVERYWHERE: LazyLock<Vec<Scene>> = LazyLock::new(|| {
    let still: fn(f64) -> Pose = |_| Pose::IDENTITY;
    let slope: fn(f64) -> Pose = |_| Pose { rotation: DQuat::from_rotation_x(15f64.to_radians()), ..Pose::IDENTITY };
    let plate = |x: f64, z: f64| vec![(v(-x, -0.3, -z), v(x, 0.0, z))];
    let flat = (plate(20.0, 20.0), still, DVec3::ZERO, true);
    let wagon = (plate(2.0, 5.0), cart as _, v(0.0, 0.0, 4.0), true);
    let deck = (plate(20.0, 20.0), rolling as _, v(-4.0, 0.0, 4.0), false);
    let tilted = (plate(20.0, 20.0), slope, DVec3::ZERO, false);
    let [up, down] = [1.0, -1.0].map(|way| (stairs(way), still, v(0.0, 0.0, 1.5), false));
    let (ahead, right) = (DVec3::NEG_Z * 1.2, DVec3::X * 1.2);
    let mut all = Vec::new();
    for height in SIZES {
        for (name, ground, way, walks) in [
            ("flat at 0.6 m/s", &flat, ahead / 2.0, 4.0),
            ("flat at 1.2 m/s", &flat, ahead, 4.0),
            ("flat at 1.6 m/s", &flat, ahead / 0.75, 4.0),
            ("cart", &wagon, ahead, 6.0),
            // All the way, and until he is in the middle of them.
            ("stairs up", &up, ahead, 6.0),
            ("stairs up, half way", &up, ahead, 3.0),
            ("stairs down", &down, ahead, 6.0),
            ("stairs down, half way", &down, ahead, 3.0),
            ("deck, along", &deck, ahead, 5.0),
            ("deck, across", &deck, right, 5.0),
            ("slope, up", &tilted, ahead, 5.0),
            ("slope, down", &tilted, -ahead, 5.0),
            ("slope, across", &tilted, right, 5.0),
        ] {
            let way = |t| if (1.0..1.0 + walks).contains(&t) { way } else { DVec3::ZERO };
            all.push(scene(name, height, ground, way, walks + 3.0));
        }
        // Round a bend, an eighth of a turn at once every half second, and on a circle of 15 cm. Sharper turns at full
        // speed leave a print 0.55 of his height behind him, where no leg gets (the simulation's limit is 0.6).
        for (name, turn, speed, every) in
            [("turning, bend", 1.5, 1.2, DT), ("turning, corners", PI / 2.0, 0.6, 0.5), ("turning, spot", 2.0, 0.3, DT)]
        {
            let turned = |t: f64| DQuat::from_rotation_y(turn * every * (t / every).floor()) * DVec3::X;
            let way = |t| if (1.0..7.0).contains(&t) { turned(t) * speed } else { DVec3::ZERO };
            all.push(scene(name, height, &flat, way, 9.0));
        }
    }
    all
});

/// Nowhere may `measure` give more than `limit`, or no number. Says for each scene where it does when it is worst.
fn at_most(what: &str, limit: f64, measure: impl Fn(&Scene, usize, usize) -> f64) {
    let mut wrong = Vec::new();
    for scene in EVERYWHERE.iter() {
        let number = |x: f64| if x.is_nan() { f64::INFINITY } else { x };
        let all =
            (0..scene.past.len()).flat_map(|i| [(i, 0), (i, 1)]).map(|(i, k)| (number(measure(scene, i, k)), i, k));
        let (x, i, k) = all.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        println!("{what}: {x:.4} at most, {}", scene.name);
        if x > limit {
            let (side, time) = (["left", "right"][k], 0.5 + i as f64 * DT);
            let does = scene.past[i].feet[k].to.map_or("stands".into(), |(_, done)| format!("{done:.2} on its way"));
            wrong.push(format!("{}: {x:.4} at {time:.2} s, {side} foot {does}", scene.name));
        }
    }
    assert!(wrong.is_empty(), "{what}, over {limit}:\n{}", wrong.join("\n"));
}

/// How far heel, ball and tip are from where a print has them, as the print sees it: y is above the ground.
fn off(build: &Build, print: &Sole, leg: &Leg) -> [DVec3; 3] {
    let points = [(leg.heel, build.heel), (leg.ball, -build.ball), (leg.tip, -build.tip)];
    points.map(|(point, z)| print.turn.inverse() * (point - print.place) - DVec3::Z * z)
}

/// The same for the lowest of them, while the foot is planted.
fn lowest(scene: &Scene, i: usize, k: usize) -> Option<DVec3> {
    let Moment { feet, legs, .. } = &scene.past[i];
    let all = off(&scene.build, &feet[k].from, &legs[k]);
    feet[k].to.is_none().then(|| all.into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap())
}

/// How far points got since the step of the world before, m/s. Not counted is how a cart or deck carries them along.
fn speed<const N: usize>(scene: &Scene, i: usize, points: impl Fn(&Moment) -> [DVec3; N]) -> [DVec3; N] {
    let [a, b] = [i.saturating_sub(1), i].map(|i| &scene.past[i]);
    let (from, to) = (points(a), points(b));
    std::array::from_fn(|j| (to[j] - b.pose.point_to_world(a.pose.point_to_local(from[j]))) / DT)
}

/// The lengths that never change, and how wrong they are, metres.
fn wrong_lengths(b: &Build, legs: &[Leg; 2]) -> f64 {
    let hips = legs[0].hip.distance(legs[1].hip) - 2.0 * b.aside;
    let each = legs.iter().flat_map(|Leg { hip, knee, ankle, heel, ball, tip }| {
        let bones = [hip.distance(*knee) - b.thigh, knee.distance(*ankle) - b.shin];
        let sole = [heel.distance(*ball) - b.heel - b.ball, ball.distance(*tip) - b.tip + b.ball];
        let [back, front] = [b.heel - b.behind, b.ball + b.behind].map(|level| level.hypot(b.ankle));
        bones.into_iter().chain(sole).chain([ankle.distance(*heel) - back, ankle.distance(*ball) - front])
    });
    each.chain([hips]).fold(0.0, |worst, x| if x.is_nan() { f64::INFINITY } else { worst.max(x.abs()) })
}

// The prints themselves are within 1 cm of the ground: `crates/eng-physics/tests/footprints.rs` sees to that.

#[test]
fn a_planted_foot_neither_sinks_nor_floats() {
    at_most("metres off the ground", CLOSE, |s, i, k| lowest(s, i, k).map_or(0.0, |off| off.y.abs()));
}

#[test]
fn a_planted_foot_does_not_slide() {
    at_most("metres beside its print", CLOSE, |s, i, k| lowest(s, i, k).map_or(0.0, |off| off.with_y(0.0).length()));
    // Since it came down, whichever point of the sole was the lowest then.
    at_most("metres of slide", CLOSE, |s, i, k| {
        let down = (0..=i).rev().take_while(|i| s.past[*i].feet[k].to.is_none()).last();
        down.map_or(0.0, |down| (lowest(s, i, k).unwrap() - lowest(s, down, k).unwrap()).with_y(0.0).length())
    });
}

#[test]
fn a_sole_lies_along_the_ground_when_he_is_right_above_it() {
    // (ours) Real feet are flat for a good part of each stand. Here only within 5 cm of its place under him, and not in
    // the first and last 0.15 s, when it may still roll.
    at_most("metres that heel, ball or tip are off", CLOSE, |s, i, k| {
        let (Moment { place, faces, feet, legs, .. }, rolls) = (&s.past[i], (0.15 / DT) as usize);
        let around = s.past.get(i.saturating_sub(rolls)..=i + rolls);
        let stands = around.is_some_and(|all| all.iter().all(|m| m.feet[k].to.is_none()));
        let him = faces.inverse() * (feet[k].from.place - *place) - DVec3::X * s.build.aside * [-1.0, 1.0][k];
        if !stands || him.with_y(0.0).length() > 0.05 {
            return 0.0;
        }
        off(&s.build, &feet[k].from, &legs[k]).map(DVec3::length).into_iter().fold(0.0, f64::max)
    });
}

#[test]
fn a_foot_in_the_air_does_not_go_through_level_ground() {
    at_most("metres into the ground", CLOSE, |s, i, k| {
        let under = |p: DVec3| if s.level { -s.past[i].pose.point_to_local(p).y } else { 0.0 };
        let Leg { heel, ball, tip, .. } = s.past[i].legs[k];
        [heel, ball, tip].map(under).into_iter().fold(0.0, f64::max)
    });
}

#[test]
fn hips_rise_and_sink_slowly() {
    // The plan's 1.5 m/s.
    at_most("m/s up or down", 1.5, |s, i, k| speed(s, i, |m| [m.legs[k].hip])[0].y.abs());
}

/// How fast each point of a leg below the hip goes, m/s. The simulation may aim a foot elsewhere at once, and a formula
/// without memory has to follow: as much as the aim jumps is not counted.
fn speeds(s: &Scene, i: usize, k: usize) -> [f64; 5] {
    let aims = |m: &Moment| m.feet.map(|foot| foot.to.map_or(DVec3::NAN, |(to, _)| to.place));
    // Not a number for a foot that stands now or did before.
    let jumps = speed(s, i, aims).map(DVec3::length).into_iter().filter(|jump| !jump.is_nan()).sum::<f64>();
    let points = |m: &Moment| {
        let Leg { knee, ankle, heel, ball, tip, .. } = m.legs[k];
        [knee, ankle, heel, ball, tip]
    };
    speed(s, i, points).map(|v| (v.length() - jumps).max(0.0))
}

#[test]
fn feet_and_knees_never_jump() {
    // (ours) The simulation says how long a foot has for its way. A smooth swing that starts and ends at rest gets to 1.9
    // times its average speed (the one with the least jerk): 2 it is. And 1 m/s for a foot that rolls and a knee that
    // bends. That is 7.5 m/s for a man who walks at 1.2 m/s. Real feet get to about 5.
    at_most("m/s too fast for a smooth swing", 0.0, |s, i, k| {
        speeds(s, i, k).into_iter().fold(0.0, f64::max) - 2.0 * s.swing - 1.0
    });
    // (ours) One picture must not stand out from the one before and the one after: by 2 m/s is 3 cm. A smooth swing of
    // 1.5 m in 0.4 s changes its speed by 1 m/s in a step of the world.
    at_most("m/s faster than before and after", 2.0, |s, i, k| {
        let [before, now, after] = [i.saturating_sub(1), i, (i + 1).min(s.past.len() - 1)].map(|i| speeds(s, i, k));
        (0..now.len()).map(|j| now[j] - before[j].max(after[j])).fold(0.0, f64::max)
    });
}

#[test]
fn knees_never_bend_backwards() {
    at_most("metres behind the line from hip to ankle", EXACT, |s, i, k| {
        let Leg { hip, knee, ankle, .. } = s.past[i].legs[k];
        let line = (ankle - hip).normalize();
        let bend = (knee - hip) - line * (knee - hip).dot(line);
        -bend.dot(s.past[i].faces * DVec3::NEG_Z)
    });
}

#[test]
fn bones_and_soles_keep_their_lengths() {
    at_most("metres too long or short", EXACT, |s, i, _| wrong_lengths(&s.build, &s.past[i].legs));
}

#[test]
fn a_sole_bends_only_at_the_ball_and_only_up() {
    at_most("metres of a tip where toes can't be", EXACT, |s, i, k| {
        let leg = &s.past[i].legs[k];
        let ahead = (leg.ball - leg.heel).normalize();
        let up = (leg.ankle - leg.heel).reject_from_normalized(ahead).normalize();
        let toes = leg.tip - leg.ball;
        // Three points don't tell a foot from one that is upside down.
        let over = up.dot(s.past[i].feet[k].from.turn * DVec3::Y) <= 0.0;
        // Down, to a side, or (ours) folded back by more than a right angle.
        let wrong = (-toes.dot(up)).max(toes.dot(ahead.cross(up)).abs()).max(-toes.dot(ahead));
        if over { f64::INFINITY } else { wrong }
    });
}

#[test]
fn whoever_stands_still_has_flat_soles_and_nearly_straight_legs() {
    for s in EVERYWHERE.iter() {
        // Before he walks, and after he has stood for two seconds.
        for i in [(0.4 / DT) as usize, s.past.len() - 1] {
            let Moment { place, faces, feet, legs, .. } = &s.past[i];
            let name = format!("{}, {}", s.name, if i + 1 == s.past.len() { "at the end" } else { "at first" });
            for (k, leg) in legs.iter().enumerate() {
                let Some(off) = feet[k].to.is_none().then(|| off(&s.build, &feet[k].from, leg)) else {
                    // On the edge of a stair some never come to rest. That is up to the simulation.
                    assert!(!s.level, "{name}: foot {k} still moves");
                    continue;
                };
                assert!(off.iter().all(|off| off.length() <= CLOSE), "{name}: sole {k} is off by {off:?}");
                // On a slope or a stair one knee has to bend.
                let bend = (leg.knee - leg.hip).angle_between(leg.ankle - leg.knee).to_degrees();
                assert!(!s.level || bend < 20.0, "{name}: knee {k} bends by {bend:.1} degrees");
                let high = leg.hip.y - place.y - s.build.hip;
                assert!(!s.level || high.abs() <= 0.03, "{name}: hip {k} is {high:.3} m too high");
                // Left is at the left, and `place` is right below the middle. (ours) 3 cm here too.
                let right = DVec3::X * s.build.aside * [-1.0, 1.0][k];
                let beside = (faces.inverse() * (leg.hip - *place) - right).with_y(0.0).length();
                assert!(!s.level || beside <= 0.03, "{name}: hip {k} is {beside:.3} m beside its place");
            }
        }
    }
}

#[test]
fn silly_input_gives_legs_all_the_same() {
    let foot = |x: f64, y: f64, z: f64| Sole { place: v(x, y, z), turn: DQuat::IDENTITY };
    for height in SIZES {
        let b = build(height);
        let places = [
            foot(0.0, 0.0, 0.0),
            foot(3.0, 0.0, 0.0),
            foot(0.0, 0.0, -3.0),
            foot(0.0, 3.0, 3.0),
            // The ankle right below a hip, and right in it.
            foot(-b.aside, 0.0, -b.behind),
            foot(b.aside, b.hip - b.ankle, -b.behind),
            Sole { place: DVec3::ZERO, turn: DQuat::from_rotation_x(PI) },
        ];
        for n in 0..places.len().pow(2) * 4 {
            let (a, to) = (places[n / 4 % places.len()], places[n / 4 / places.len()]);
            let done = [None, Some(0.0), Some(0.5), Some(1.0)][n % 4];
            let feet = [Step { from: a, to: None }, Step { from: to, to: done.map(|done| (a, done)) }];
            for feet in [feet, [feet[1], feet[0]]] {
                let wrong = wrong_lengths(&b, &legs(&b, DVec3::ZERO, DQuat::IDENTITY, &feet));
                assert!(wrong <= EXACT, "{height} m: {wrong} m wrong with {feet:?}");
            }
        }
    }
}
