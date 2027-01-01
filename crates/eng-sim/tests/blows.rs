//! One piece alone, struck once. Every number comes from `docs/research/breaking/expected-blows.md`, written by somebody
//! else before the code.

use eng_core::{DQuat, DVec3};
use eng_sim::blows::*;
use std::ops::RangeInclusive;

fn material(name: &str) -> Material {
    let path = format!("{}/../../assets/materials/{name}.material.ron", env!("CARGO_MANIFEST_DIR"));
    Material::read(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The face looks along x, the grain runs along z.
fn piece(material: &Material, thick: f64) -> Struck<'_> {
    Struck { material, face: DVec3::X, thick, grain: DVec3::Z, long: 2.0 }
}

fn ball(mass: f64, wide: f64, speed: f64) -> Blow {
    Blow { velocity: DVec3::NEG_X * speed, mass, wide, blunt: wide / 2.0, edge: DVec3::Y, high: 0.0 }
}

fn shot(speed: f64) -> Blow {
    ball(5.0, 0.112, speed)
}

fn axe(edge: DVec3, degrees: f64) -> Blow {
    let velocity = DQuat::from_rotation_y(degrees.to_radians()) * DVec3::NEG_X * 11.2;
    Blow { velocity, mass: 0.8, wide: 0.08, blunt: 0.0005, edge, high: 0.0 }
}

/// Its end, how deep in cm, and how fast it goes on.
fn told(name: &str, thick: f64, blow: Blow) -> (End, f64, f64) {
    let material = material(name);
    let Outcome { end, depth, velocity, taken, .. } = piece(&material, thick).strike(&blow).unwrap();
    println!(
        "{name} {thick} m, {:.1} m/s: {end:?} {:.2} cm, {:.1} m/s on",
        blow.velocity.length(),
        depth * 100.0,
        velocity.length()
    );
    let left = 0.5 * blow.mass * velocity.length_squared();
    assert!(taken >= 0.0 && (taken + left - blow.energy()).abs() <= 1e-6 * blow.energy(), "energy came from nowhere");
    assert!(depth <= thick);
    (end, depth * 100.0, velocity.length())
}

#[track_caller]
fn goes(name: &str, thick: f64, blow: Blow, deep: RangeInclusive<f64>) {
    let (end, depth, _) = told(name, thick, blow);
    assert!(end == End::Stuck && deep.contains(&depth), "{end:?} {depth} cm, not {deep:?}");
}

#[track_caller]
fn leaves(name: &str, thick: f64, blow: Blow, speeds: RangeInclusive<f64>) {
    let (end, _, speed) = told(name, thick, blow);
    assert!(end == End::Through && speeds.contains(&speed), "{end:?} with {speed} m/s, not {speeds:?}");
}

#[track_caller]
fn bounces(name: &str, thick: f64, blow: Blow, deep: RangeInclusive<f64>, speeds: RangeInclusive<f64>) {
    let (end, depth, speed) = told(name, thick, blow);
    let fits = deep.contains(&depth) && speeds.contains(&speed);
    assert!(end == End::Bounced && fits, "{end:?} {depth} cm with {speed} m/s, not {deep:?} with {speeds:?}");
}

#[test]
fn a_ball_goes_as_deep_into_oak_as_in_the_trials() {
    for speed in [400.0, 450.0] {
        goes("oak", 9.0, ball(6.0, 0.118, speed), 85.0..=135.0);
    }
    goes("oak", 9.0, shot(395.0), 80.0..=120.0);
    goes("oak", 9.0, shot(320.0), 57.0..=91.0);
    goes("oak", 9.0, ball(10.0, 0.137, 300.0), 75.0..=115.0);
    goes("oak", 9.0, ball(10.0, 0.137, 350.0), 90.0..=140.0);
    let deep = |name| told(name, 9.0, shot(320.0)).1;
    let oak = deep("oak");
    assert!((1.2..=1.4).contains(&(deep("elm") / oak)));
    assert!((1.6..=2.0).contains(&(deep("pine") / oak)));
}

#[test]
fn a_ball_leaves_a_thin_plank_slower_and_sticks_in_a_thick_one() {
    for (thick, slow, fast) in
        [(0.1, 270.0..=295.0, 345.0..=370.0), (0.3, 180.0..=240.0, 255.0..=315.0), (0.45, 110.0..=200.0, 190.0..=275.0)]
    {
        leaves("oak", thick, shot(320.0), slow);
        leaves("oak", thick, shot(395.0), fast);
    }
    leaves("oak", 0.6, shot(395.0), 120.0..=235.0);
    assert!(told("oak", 0.6, shot(320.0)).2 <= 160.0);
    assert!(told("oak", 0.9, shot(320.0)).2 <= 30.0);
    assert!(told("oak", 0.9, shot(395.0)).2 <= 150.0);
    goes("oak", 1.5, shot(395.0), 0.0..=149.0);
    let big = |speed| ball(10.0, 0.137, speed);
    leaves("oak", 0.45, big(350.0), 200.0..=260.0);
    leaves("oak", 0.45, big(300.0), 150.0..=210.0);
    leaves("oak", 0.9, big(300.0), 1.0..=130.0);
    leaves("oak", 0.9, big(350.0), 60.0..=170.0);

    let oak = material("oak");
    let hole = |thick| piece(&oak, thick).strike(&shot(320.0)).unwrap();
    assert!((0.11..=0.15).contains(&hole(0.1).front));
    assert!((1.5..=3.0).contains(&(hole(0.3).back / hole(0.3).front)));
}

#[test]
fn a_slow_ball_bounces_off_oak() {
    bounces("oak", 0.3, shot(0.5), 0.0..=0.1, 0.0..=0.5);
    bounces("oak", 0.3, shot(10.0), 0.3..=1.2, 0.0..=4.0);
    bounces("oak", 0.3, shot(30.0), 1.0..=4.0, 0.0..=8.0);
    let (end, depth, speed) = told("oak", 0.3, shot(50.0));
    assert!(end != End::Through && (2.0..=6.0).contains(&depth) && speed <= 10.0);
    goes("oak", 0.3, shot(100.0), 9.0..=16.0);
    assert!(told("oak", 0.1, shot(100.0)).2 < 60.0);
}

#[test]
fn the_same_ball_does_something_else_to_each_material() {
    goes("stone", 1.0, shot(320.0), 28.0..=55.0);
    goes("stone", 1.0, shot(395.0), 35.0..=68.0);
    leaves("stone", 0.2, shot(320.0), 130.0..=250.0);
    let stone = material("stone");
    assert!(piece(&stone, 0.2).strike(&shot(320.0)).unwrap().back > 2.0 * 0.112);
    bounces("stone", 1.0, shot(50.0), 0.5..=4.0, 0.0..=10.0);
    bounces("stone", 1.0, shot(100.0), 3.0..=10.0, 0.0..=10.0);

    // From how fast on it gets through a plate, m/s.
    for (thick, speeds) in [
        (0.003, 45..=85),
        (0.01, 115..=190),
        (0.02, 190..=310),
        (0.03, 255..=420),
        (0.04, 310..=520),
        (0.06, 420..=690),
        (0.1, 600..=1000),
    ] {
        let steel = material("mild-steel");
        let gets = |speed: &u32| piece(&steel, thick).strike(&shot(f64::from(*speed))).unwrap().end == End::Through;
        let least = (1..2000).find(gets).unwrap();
        println!("{thick} m of steel from {least} m/s");
        assert!(speeds.contains(&least), "{thick} m from {least} m/s, not {speeds:?}");
        assert!((least..2000).all(|speed| gets(&speed)));
    }
    leaves("mild-steel", 0.003, shot(320.0), 300.0..=319.0);
    leaves("mild-steel", 0.003, shot(395.0), 380.0..=394.0);
    leaves("mild-steel", 0.01, shot(320.0), 255.0..=305.0);
    leaves("mild-steel", 0.01, shot(395.0), 340.0..=380.0);
    leaves("mild-steel", 0.02, shot(320.0), 60.0..=260.0);
    leaves("mild-steel", 0.02, shot(395.0), 240.0..=350.0);
    assert!(told("mild-steel", 0.03, shot(320.0)).2 <= 195.0);
    assert!(told("mild-steel", 0.03, shot(395.0)).2 <= 305.0);
    assert!(told("mild-steel", 0.04, shot(320.0)).2 <= 80.0);
    assert!(told("mild-steel", 0.04, shot(395.0)).2 <= 245.0);
    bounces("mild-steel", 0.06, shot(320.0), 2.0..=6.0, 0.0..=60.0);
    bounces("mild-steel", 0.06, shot(395.0), 3.0..=7.0, 0.0..=60.0);
    bounces("mild-steel", 0.1, shot(320.0), 2.0..=4.5, 0.0..=60.0);
    bounces("mild-steel", 0.1, shot(395.0), 2.5..=5.5, 0.0..=60.0);
    bounces("mild-steel", 0.06, shot(50.0), 0.2..=0.8, 5.0..=30.0);
}

/// Cloth in front, what fills it, and cloth behind.
fn sack(filling: &str, blow: Blow) -> Vec<Outcome> {
    let (cloth, filling) = (material("sackcloth"), material(filling));
    strike_all(blow, &[piece(&cloth, 0.0005), piece(&filling, 0.4), piece(&cloth, 0.0005)]).unwrap()
}

#[test]
fn a_sack_stops_a_ball_by_what_is_in_it() {
    leaves("sackcloth", 0.0005, shot(320.0), 318.0..=320.0);
    leaves("sackcloth", 0.0005, shot(100.0), 97.0..=100.0);
    for (filling, fast) in [("sand", 100.0..=210.0), ("grain", 150.0..=260.0)] {
        let outcomes = sack(filling, shot(320.0));
        assert_eq!(outcomes.len(), 3);
        assert!(outcomes[2].end == End::Through && fast.contains(&outcomes[2].velocity.length()), "{outcomes:?}");
        let last = *sack(filling, shot(100.0)).last().unwrap();
        assert!(last.end != End::Bounced && last.velocity.length() < 60.0, "{last:?}");
    }
    goes("sand", 2.0, shot(320.0), 70.0..=120.0);
    goes("sand", 2.0, shot(100.0), 20.0..=45.0);
}

/// After each blow at the same place from two sides in turn, how deep the notch is, until it is cut off.
fn chop(thick: f64, count: usize) -> Vec<f64> {
    let oak = material("oak");
    let mut deep: Vec<f64> = vec![];
    for nth in 0..count {
        let before = deep.last().copied().unwrap_or(0.0);
        let left = piece(&oak, thick - before);
        let outcome = left.strike(&axe(DVec3::Y, if nth % 2 == 0 { 25.0 } else { -25.0 })).unwrap();
        deep.push(before + outcome.depth);
        if outcome.end == End::Through {
            break;
        }
        assert_eq!(outcome.end, End::Stuck);
        assert!((0.002..=0.025).contains(&outcome.depth), "blow {}: {}", nth + 1, outcome.depth);
    }
    deep
}

#[test]
fn an_axe_cuts_across_the_grain_blow_by_blow() {
    let deep = chop(0.08, 30);
    println!("{deep:.3?}");
    assert!((0.01..=0.025).contains(&deep[0]));
    assert!((0.03..=0.06).contains(&deep[2]));
    assert!((0.06..=0.08 + 1e-9).contains(&deep[deep.len().min(8) - 1]));
    assert!((7..=20).contains(&deep.len()), "cut off by blow {}", deep.len());
    let rail = chop(0.135, 11);
    assert!(rail.len() == 11 && (0.4..=0.75).contains(&(rail[7] / 0.135)), "{rail:?}");
    // Turned over, it only crushes.
    bounces("oak", 0.08, Blow { blunt: 0.015, ..axe(DVec3::Y, 0.0) }, 0.2..=0.8, 0.0..=5.0);
}

#[test]
fn an_axe_splits_along_the_grain() {
    let oak = material("oak");
    let split = |face, velocity, edge| {
        let blow = Blow { velocity, edge, ..axe(edge, 0.0) };
        Struck { face, thick: 0.6, ..piece(&oak, 0.6) }.strike(&blow).unwrap()
    };
    let end = split(DVec3::Z, DVec3::NEG_Z * 11.2, DVec3::X);
    assert!((0.15..=0.4).contains(&end.split), "{end:?}");
    let side = split(DVec3::X, DVec3::NEG_X * 11.2, DVec3::Z);
    assert!((0.015..=0.08).contains(&side.depth), "{side:?}");
    let across = split(DVec3::X, DVec3::NEG_X * 11.2, DVec3::Y);
    assert!(side.split >= 5.0 * across.depth && across.split < 1e-3, "{across:?}");
    let slanted = split(DVec3::X, DVec3::NEG_X * 11.2, DVec3::new(0.0, 1.0, 1.0));
    assert!(across.depth < slanted.depth && slanted.depth < side.depth, "{slanted:?}");
    assert!(across.split < slanted.split && slanted.split < side.split, "{slanted:?}");
    let short = Struck { long: 0.1, ..piece(&oak, 0.08) }.strike(&axe(DVec3::Z, 0.0)).unwrap();
    assert!(short.split <= 0.1);
}

#[test]
fn an_axe_on_what_is_not_wood() {
    bounces("stone", 1.0, axe(DVec3::Y, 0.0), 0.05..=0.6, 1.0..=5.0);
    bounces("mild-steel", 0.01, axe(DVec3::Y, 0.0), 0.01..=0.16, 1.0..=6.0);
    leaves("sackcloth", 0.0005, axe(DVec3::Y, 0.0), (11.2_f64.powi(2) - 5.0 * 2.0 / 0.8).sqrt()..=11.2);
    let in_sand = sack("sand", axe(DVec3::Y, 0.0));
    assert!(in_sand.len() == 2 && in_sand[1].end == End::Stuck, "{in_sand:?}");
    assert!((0.03..=0.15).contains(&in_sand[1].depth), "{in_sand:?}");
}

const ALL: [&str; 8] = ["oak", "elm", "pine", "stone", "mild-steel", "sackcloth", "sand", "grain"];

#[test]
fn faster_never_goes_less_deep_and_thicker_never_lets_more_through() {
    for name in ALL {
        let material = material(name);
        for thick in [0.0005, 0.01, 0.05, 0.1, 0.3, 0.9] {
            for blow in [shot(1.0), Blow { velocity: DVec3::NEG_X, ..axe(DVec3::Y, 0.0) }] {
                let mut before: Option<Outcome> = None;
                for speed in 1..600 {
                    let now = Blow { velocity: DVec3::NEG_X * f64::from(speed), ..blow };
                    let now = piece(&material, thick).strike(&now).unwrap();
                    let what = format!("{name} {thick} m at {speed} m/s: {before:?} {now:?}");
                    if let Some(before) = before {
                        assert!(now.depth >= before.depth - 1e-12, "{what}");
                        if before.end == End::Through {
                            assert!(now.end == End::Through, "{what}");
                            assert!(now.velocity.length() >= before.velocity.length(), "{what}");
                        } else if now.end == End::Through {
                            assert!(now.velocity.length() < 80.0, "{what}");
                        }
                    }
                    before = Some(now);
                }
            }
        }
        for speed in [30.0, 100.0, 320.0] {
            let mut before: Option<Outcome> = None;
            for thick in 1..400 {
                let now = piece(&material, f64::from(thick) * 0.005).strike(&shot(speed)).unwrap();
                if let Some(before) = before {
                    let what = format!("{name} {thick} at {speed} m/s: {before:?} {now:?}");
                    assert!(before.end == End::Through || now.end != End::Through, "{what}");
                    if now.end == End::Through {
                        assert!(
                            now.velocity.length() <= before.velocity.length() && now.taken >= before.taken,
                            "{what}"
                        );
                    }
                }
                before = Some(now);
            }
        }
        let deep = |thick| piece(&material, thick).strike(&shot(320.0)).unwrap().depth;
        assert!((deep(20.0) / deep(6.0) - 1.0).abs() < 0.05, "{name}");
    }
}

/// The same sum with steps 200 times as fine, by the reviewer, in mm.
#[test]
fn a_slow_ball_leaves_a_shallow_dent_of_the_right_depth() {
    for (name, speed, fine) in [
        ("oak", 1.0, 0.68),
        ("oak", 3.0, 2.39),
        ("oak", 10.0, 8.57),
        ("mild-steel", 3.0, 0.25),
        ("mild-steel", 10.0, 0.92),
        ("mild-steel", 30.0, 2.86),
        ("stone", 1.0, 0.44),
        ("stone", 3.0, 1.38),
    ] {
        let deep = told(name, 1.0, shot(speed)).1 * 10.0;
        assert!((deep / fine - 1.0).abs() < 0.03, "{name} at {speed} m/s: {deep} mm, not {fine}");
    }
}

const SPEEDS: [f64; 8] = [0.3, 1.0, 3.0, 11.2, 30.0, 100.0, 200.0, 320.0];

fn deep(material: &Material, blow: Blow) -> f64 {
    piece(material, 5.0).strike(&blow).unwrap().depth
}

#[test]
fn what_is_heavier_goes_deeper_and_what_is_wider_does_not() {
    for name in ALL {
        for speed in SPEEDS {
            for (mass, wide) in [(5.0, 0.112), (0.8, 0.05), (0.01, 0.3), (0.01, 0.01)] {
                let mut material = material(name);
                let what = format!("{name}, {mass} kg of {wide} m at {speed} m/s");
                let least = deep(&material, ball(mass, wide, speed));
                assert!(deep(&material, ball(mass * 1.2, wide, speed)) >= least, "{what}");
                assert!(deep(&material, ball(mass, wide * 1.2, speed)) <= least, "{what}");
                material.density *= 1.5;
                let denser = deep(&material, ball(mass, wide, speed));
                material.strength.crushing *= 1.5;
                assert!(denser <= least && deep(&material, ball(mass, wide, speed)) <= denser, "{what}");
            }
        }
    }
}

/// Of a fixed total width, a rounder edge has less that is straight. So it has two effects: it is blunter, and there is
/// less of it. In a shallow dent the second wins from a sixth of the width on, and it goes deeper again up to a ball.
#[test]
fn what_is_sharper_goes_deeper_at_the_same_length_of_edge() {
    let rounder = |name: &str, blows: &mut dyn Iterator<Item = Blow>| {
        let material = material(name);
        blows.fold(f64::INFINITY, |before, blow| {
            let now = deep(&material, blow);
            assert!(now <= before, "{name}: {now} after {before} with {blow:?}");
            now
        });
    };
    let edge =
        |speed: f64, wide: f64, blunt: f64| Blow { velocity: DVec3::NEG_X * speed, wide, blunt, ..axe(DVec3::Y, 0.0) };
    for name in ALL {
        for speed in SPEEDS {
            // The same straight length.
            let all = [0.0, 0.0002, 0.0005, 0.002, 0.005, 0.01, 0.015, 0.02, 0.04, 0.08];
            rounder(name, &mut all.iter().map(|blunt| edge(speed, 0.05 + 2.0 * blunt, *blunt)));
            // The same total width.
            let material = material(name);
            rounder(name, &mut (0..=16).map(|part| edge(speed, 0.08, 0.08 / 6.0 * f64::from(part) / 16.0)));
            assert!(deep(&material, edge(speed, 0.08, 0.04)) < deep(&material, edge(speed, 0.08, 0.0)), "{name}");
        }
    }
    // Buried deep, what counts is the hole it makes. That of a ball is round and has pi/4 of the area of a square one, so the
    // ball goes deeper than the edge of the same total width that goes least deep, but by no more than that.
    let mut buried = 0;
    for name in ALL {
        let material = material(name);
        for speed in [100.0, 200.0, 400.0, 1000.0] {
            let of = |blunt: f64| deep(&material, Blow { mass: 5.0, ..edge(speed, 0.08, blunt) });
            let ball = of(0.04);
            // Beyond 4 m it is almost through the piece.
            if (0.16..4.0).contains(&ball) {
                buried += 1;
                let least = (0..64).map(|part| of(0.04 * f64::from(part) / 64.0)).fold(f64::INFINITY, f64::min);
                println!("{name} at {speed} m/s: {ball:.3} m, {:.3} times the least", ball / least);
                assert!(
                    ball > least && ball < least * 4.0 / std::f64::consts::PI,
                    "{name} at {speed} m/s: {ball} {least}"
                );
            }
        }
    }
    assert!(buried > 15, "{buried}");
}

/// The next blow starts at the bottom of the last one, so there has to be something left until one gets through.
#[test]
fn it_takes_blow_after_blow_until_one_gets_through() {
    for (name, thick, speed) in
        [("mild-steel", 0.01, 120.0), ("mild-steel", 0.01, 80.0), ("oak", 0.01, 7.0), ("stone", 0.1, 60.0)]
    {
        let material = material(name);
        let mut left = thick;
        let mut blows = 0;
        loop {
            let outcome = piece(&material, left).strike(&shot(speed)).unwrap();
            blows += 1;
            println!("{name}, blow {blows} on {left} m: {outcome:?}");
            if outcome.end == End::Through {
                break;
            }
            assert!(outcome.depth < left);
            left -= outcome.depth;
        }
        assert!((2..=12).contains(&blows), "{blows}");
    }
    // Just before it gets through, too.
    let steel = material("mild-steel");
    for speed in 1..400 {
        let outcome = piece(&steel, 0.01).strike(&shot(f64::from(speed))).unwrap();
        assert!((outcome.end == End::Through) == (outcome.depth == 0.01), "{outcome:?}");
    }
}

#[test]
fn a_blade_that_flies_along_its_own_edge_does_not_split() {
    let oak = material("oak");
    let strike = |edge: DVec3| piece(&oak, 0.6).strike(&axe(edge, 0.0)).unwrap();
    let (across, along) = (strike(DVec3::Y), strike(DVec3::X));
    assert_eq!((across.depth, across.split), (along.depth, along.split));
    // It turns into that without a jump.
    let nearly = strike(DVec3::new(1.0, 0.0, 1e-6));
    assert!((nearly.depth - along.depth).abs() < 1e-9 && nearly.split < 1e-9, "{nearly:?} {along:?}");
    assert!(piece(&oak, 0.6).strike(&axe(DVec3::ZERO, 0.0)).is_err());
    let round = Blow { edge: DVec3::ZERO, ..shot(100.0) };
    assert_eq!(piece(&oak, 0.6).strike(&round).unwrap(), piece(&oak, 0.6).strike(&shot(100.0)).unwrap());
}

#[test]
fn two_thin_ones_take_a_little_less_than_one_of_twice_the_thickness() {
    for (name, thick, part) in [("oak", 0.1, 0.75..=1.05), ("oak", 0.3, 0.75..=1.05), ("mild-steel", 0.01, 0.6..=1.05)]
    {
        let material = material(name);
        let (thin, one) = (piece(&material, thick), piece(&material, 2.0 * thick));
        let two = strike_all(shot(395.0), &[thin, thin]).unwrap();
        assert_eq!(two[1], thin.strike(&Blow { velocity: two[0].velocity, ..shot(0.0) }).unwrap());
        let share = (two[0].taken + two[1].taken) / one.strike(&shot(395.0)).unwrap().taken;
        println!("two of {thick} m of {name} take {share:.2} of one of twice that");
        assert!(part.contains(&share), "{share}");
    }
}

#[test]
fn a_ball_that_grazes_skips_off() {
    let oak = material("oak");
    let at = |degrees: f64| {
        let velocity = DQuat::from_rotation_z(degrees.to_radians()) * DVec3::NEG_X * 320.0;
        piece(&oak, 0.3).strike(&Blow { velocity, ..shot(0.0) }).unwrap()
    };
    let (square, half) = (at(0.0), at(45.0));
    assert!((120.0..=210.0).contains(&half.velocity.length()) && half.velocity.length() < square.velocity.length());
    let skips = (0..90).find(|degrees| at(f64::from(*degrees)).end == End::Bounced).unwrap();
    println!("it skips from {skips} degrees");
    assert!((60..=82).contains(&skips));
    let mut before = square.depth;
    for degrees in 1..90 {
        let now = at(f64::from(degrees));
        assert!(now.depth <= before + 1e-9, "{degrees}");
        before = now.depth;
        if degrees >= skips {
            let off = now.velocity;
            assert!(now.end == End::Bounced && off.length() > 0.6 * 320.0 && off.x >= 0.0, "{degrees}: {now:?}");
        }
    }
    let beside = piece(&oak, 0.3).strike(&Blow { velocity: DVec3::Y * 320.0, ..shot(0.0) }).unwrap();
    assert!(beside.velocity == DVec3::Y * 320.0 && beside.taken == 0.0 && beside.depth == 0.0);
}

#[test]
fn it_is_the_same_whichever_way_the_world_lies() {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1e-9);
    let turns = [DQuat::from_rotation_y(1.0), DQuat::from_axis_angle(DVec3::new(0.6, 0.0, 0.8), 2.5)];
    for name in ALL {
        let material = material(name);
        for blow in [shot(320.0), shot(20.0), axe(DVec3::Y, 25.0), axe(DVec3::Z, 0.0), axe(DVec3::ONE, 40.0)] {
            let straight = piece(&material, 0.1);
            let first = straight.strike(&blow).unwrap();
            assert_eq!(first, straight.strike(&blow).unwrap());
            for turn in turns {
                for side in [1.0, -7.0] {
                    let turned =
                        Struck { face: turn * straight.face * side, grain: turn * straight.grain * side, ..straight };
                    let blow = Blow { velocity: turn * blow.velocity, edge: turn * blow.edge * side, ..blow };
                    let now = turned.strike(&blow).unwrap();
                    assert_eq!(now.end, first.end, "{name}");
                    assert!((turn.inverse() * now.velocity).abs_diff_eq(first.velocity, 1e-6 * 320.0), "{name}");
                    for (a, b) in [(now.depth, first.depth), (now.split, first.split), (now.taken, first.taken)] {
                        assert!(near(a, b), "{name}: {first:?} {now:?}");
                    }
                }
            }
        }
    }
    // Turned by a quarter, the grain changes a lot for a blade and little for a ball.
    let oak = material("oak");
    let turned = Struck { grain: DVec3::Y, ..piece(&oak, 0.3) };
    let (one, other) =
        (turned.strike(&axe(DVec3::Y, 0.0)).unwrap(), piece(&oak, 0.3).strike(&axe(DVec3::Y, 0.0)).unwrap());
    assert!(one.split.max(one.depth) >= 5.0 * other.split.max(other.depth));
    let balls = [turned, piece(&oak, 0.3)].map(|piece| piece.strike(&shot(320.0)).unwrap().taken);
    assert!((balls[0] / balls[1] - 1.0).abs() < 0.3);
}

#[test]
fn nothing_strikes_nothing_and_nonsense_is_refused() {
    let oak = material("oak");
    let plank = piece(&oak, 0.1);
    for blow in [shot(0.0), Blow { mass: 0.0, ..shot(300.0) }] {
        let outcome = plank.strike(&blow).unwrap();
        assert_eq!((outcome.depth, outcome.taken, outcome.split, outcome.velocity), (0.0, 0.0, 0.0, blow.velocity));
    }
    let nonsense = [
        shot(f64::NAN),
        shot(f64::INFINITY),
        Blow { mass: -1.0, ..shot(300.0) },
        Blow { wide: 0.0, blunt: 0.0, ..shot(300.0) },
        Blow { blunt: 0.2, ..shot(300.0) },
        Blow { blunt: f64::NAN, ..shot(300.0) },
        Blow { edge: DVec3::NAN, ..shot(300.0) },
    ];
    for blow in nonsense {
        assert!(plank.strike(&blow).is_err(), "{blow:?}");
    }
    for piece in [
        Struck { thick: 0.0, ..plank },
        Struck { thick: f64::NAN, ..plank },
        Struck { face: DVec3::ZERO, ..plank },
        Struck { grain: DVec3::NAN, ..plank },
        Struck { long: -1.0, ..plank },
    ] {
        assert!(piece.strike(&shot(300.0)).is_err());
    }
}

#[test]
fn a_material_file_with_a_mistake_says_which() {
    let text = ron::to_string(&material("oak")).unwrap();
    assert_eq!(Material::read(&text), Ok(material("oak")));
    for (right, wrong, says) in [
        ("density:720.0", "density:-720.0", "density"),
        ("density:720.0", "density:7200000.0", "density"),
        ("crushing:18.0", "crushing:0.0", "crushing"),
        // Pa instead of MPa.
        ("crushing:18.0", "crushing:18000000.0", "crushing"),
        ("bending:100.0", "bending:100000000.0", "bending"),
        ("across:12000.0", "across:12000000000.0", "toughness across"),
        ("stiffness:11.3", "stiffness:11300000000.0", "stiffness"),
        ("across:12000.0", "across:inf", "toughness across"),
        ("stiffness:11.3", "stiffness:0.0", "stiffness"),
        ("fails:Splits", "fails:Melts", "Melts"),
        ("roughness:0.78", "roughness:7.8", "roughness"),
        ("density:720.0", "density:720.0,weight:3", "weight"),
    ] {
        assert!(text.contains(right), "{text}");
        let error = Material::read(&text.replace(right, wrong)).unwrap_err();
        assert!(error.contains(says), "{error}");
    }
}

/// A new material is a file and nothing else: one between two others behaves like something between them.
#[test]
fn a_made_up_wood_lies_between_two_real_ones() {
    let (oak, pine) = (material("oak"), material("pine"));
    let half = |a: f64, b: f64| (a + b) / 2.0;
    let grain = |a: Grain, b: Grain| Grain { along: half(a.along, b.along), across: half(a.across, b.across) };
    let between = Material {
        density: half(oak.density, pine.density),
        strength: Strength {
            crushing: half(oak.strength.crushing, pine.strength.crushing),
            bending: half(oak.strength.bending, pine.strength.bending),
        },
        toughness: grain(oak.toughness, pine.toughness),
        ..oak.clone()
    };
    let deep = |material: &Material| piece(material, 9.0).strike(&shot(320.0)).unwrap().depth;
    assert!(deep(&oak) < deep(&between) && deep(&between) < deep(&pine));
}
