//! A house with a window, and a second room behind a wall of 2 cm.

use eng_light::{Asked, Lamp, Lit, Settings, Solver, Triangle, exact, light};
use glam::{Quat, Vec3};

const GREY: Vec3 = Vec3::splat(0.6);
const RED: Vec3 = Vec3::new(0.6, 0.08, 0.05);

fn block(out: &mut Vec<Triangle>, low: [f32; 3], high: [f32; 3], color: Vec3) {
    let (low, high) = (Vec3::from(low), Vec3::from(high));
    let corner = |n: usize| Vec3::select(glam::BVec3::new(n & 1 > 0, n & 2 > 0, n & 4 > 0), high, low);
    for [a, b, c, d] in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]] {
        out.push(Triangle { corners: [corner(a), corner(b), corner(c)], color, through: Vec3::ZERO });
        out.push(Triangle { corners: [corner(a), corner(c), corner(d)], color, through: Vec3::ZERO });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Door {
    Shut,
    Open,
}

/// 8 m long, 4 m wide, 2.6 m high inside. The room with the window is at x < 0, the sealed one at x > 0.
fn house(door: Door, hole: bool) -> Vec<Triangle> {
    let mut all = Vec::new();
    let out = &mut all;
    block(out, [-100.0, -1.0, -100.0], [100.0, -0.2, 100.0], Vec3::splat(0.3));
    block(out, [-4.2, -0.2, -2.2], [4.2, 0.0, 2.2], GREY);
    block(out, [-4.2, 2.6, -2.2], [4.2, 2.8, 2.2], GREY);
    // The window, 1.4 m by 1.2 m, looks along +z.
    block(out, [-4.2, 0.0, 2.0], [-2.7, 2.6, 2.2], GREY);
    block(out, [-1.3, 0.0, 2.0], [4.2, 2.6, 2.2], GREY);
    block(out, [-2.7, 0.0, 2.0], [-1.3, 0.8, 2.2], GREY);
    block(out, [-2.7, 2.0, 2.0], [-1.3, 2.6, 2.2], GREY);
    block(out, [-4.2, 0.0, -2.2], [4.2, 2.6, -2.0], RED);
    block(out, [-4.2, 0.0, -2.0], [-4.0, 2.6, 2.0], GREY);
    block(out, [4.0, 0.0, -2.0], [4.2, 2.6, -0.4], GREY);
    block(out, [4.0, 0.0, 0.4], [4.2, 2.6, 2.0], GREY);
    // Gone, but still in its place in the list.
    let high = if hole { [4.0, 0.0, -0.4] } else { [4.2, 2.6, 0.4] };
    block(out, [4.0, 0.0, -0.4], high, GREY);
    // The wall between them, with a doorway of 0.9 m by 2 m.
    block(out, [-0.01, 0.0, -2.0], [0.01, 2.6, -0.2], GREY);
    block(out, [-0.01, 0.0, 0.7], [0.01, 2.6, 2.0], GREY);
    block(out, [-0.01, 2.0, -0.2], [0.01, 2.6, 0.7], GREY);
    match door {
        Door::Shut => block(out, [-0.02, 0.0, -0.2], [0.02, 2.0, 0.7], GREY),
        Door::Open => block(out, [0.0, 0.0, 0.66], [0.9, 2.0, 0.7], GREY),
    }
    all
}

fn sky(along: Vec3) -> Vec3 {
    if along.y > 0.0 { Vec3::new(5000.0, 7000.0, 10000.0) } else { Vec3::splat(1500.0) }
}

fn ask<'a>(triangles: &'a [Triangle], sun: Vec3) -> Asked<'a> {
    Asked {
        triangles,
        low: Vec3::new(-5.2, -0.6, -3.2),
        high: Vec3::new(5.2, 3.8, 3.2),
        sky: &sky,
        sun: Some((sun.normalize(), Vec3::splat(90000.0 / std::f32::consts::PI))),
        lamps: &[],
        settings: Settings::default(),
    }
}

/// Into the window.
const SUN: Vec3 = Vec3::new(0.3, 0.9, 1.0);

fn bright(light: Vec3) -> f32 {
    light.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// Spots on the floor, the walls and the ceiling of the room between these two x.
fn spots(low: f32, high: f32) -> Vec<(Vec3, Vec3)> {
    let mut spots = Vec::new();
    for x in 0..5 {
        for z in 0..5 {
            let x = low + (high - low) * (x as f32 + 0.5) / 5.0;
            let z = -2.0 + 4.0 * (z as f32 + 0.5) / 5.0;
            spots.extend([(Vec3::new(x, 0.0, z), Vec3::Y), (Vec3::new(x, 2.6, z), Vec3::NEG_Y)]);
        }
        for y in 0..3 {
            let x = low + (high - low) * (x as f32 + 0.5) / 5.0;
            let y = 2.6 * (y as f32 + 0.5) / 3.0;
            spots.push((Vec3::new(x, y, -2.0), Vec3::Z));
        }
    }
    spots
}

fn off(asked: &Asked, lit: &Lit, spots: &[(Vec3, Vec3)]) -> Vec<f32> {
    let mut off: Vec<f32> = (spots.iter())
        .map(|(at, normal)| {
            let truth = bright(exact(asked, *at, *normal, 4000));
            (bright(lit.at(*at, *normal)) - truth).abs() / truth
        })
        .collect();
    off.sort_by(f32::total_cmp);
    off
}

fn report(name: &str, off: &[f32]) -> f32 {
    let (middle, worst) = (off[off.len() / 2], off[off.len() * 9 / 10]);
    println!("{name}: middle spot {:.0}% off, worst tenth over {:.0}%", middle * 100.0, worst * 100.0);
    middle
}

#[test]
fn a_shut_room_is_black() {
    let triangles = house(Door::Shut, false);
    let start = std::time::Instant::now();
    let lit = light(&ask(&triangles, SUN));
    println!("{:?}: {} rooms, {} points in each", start.elapsed(), lit.rooms, lit.points.element_product());
    assert_eq!((lit.indoors(Vec3::new(2.0, 1.3, 0.0)), lit.indoors(Vec3::new(4.8, 1.0, 0.0))), (1.0, 0.0));
    let outside = bright(lit.at(Vec3::new(4.8, -0.2, 0.0), Vec3::Y));
    let inside = spots(0.0, 4.0).iter().map(|(at, normal)| bright(lit.at(*at, *normal))).fold(0.0, f32::max);
    println!("outside {outside}, brightest inside {inside}");
    assert!(outside > 1000.0 && inside < outside * 0.001);
}

/// A flash outside may only come in where there is a way.
#[test]
fn light_from_outdoors_finds_only_the_window() {
    let triangles = house(Door::Shut, false);
    let lit = light(&ask(&triangles, SUN));
    let lattice = lit.points.element_product() as usize;
    // Which share of what comes from each of the six ways is outdoors, at the point nearest to a place.
    let out = |at: Vec3| {
        let room = lit.room_of(at).map(usize::from);
        let point = ((at - lit.low) / lit.spacing).round().as_uvec3();
        let room = room.unwrap_or_else(|| lit.belongs(Vec3::splat(-1e3)).a.into());
        lit.out[room * lattice + ((point.z * lit.points.y + point.y) * lit.points.x + point.x) as usize]
    };
    let (sealed, by_window, garden) =
        (out(Vec3::new(2.0, 1.3, 0.0)), out(Vec3::new(-2.0, 1.4, 1.3)), out(Vec3::new(-2.0, 1.4, 2.9)));
    println!("sealed {sealed:?}, by the window {by_window:?}, in the garden {garden:?}");
    assert_eq!(sealed, [0.0; 6]);
    assert_eq!(garden, [1.0; 6]);
    assert!(by_window[4] > 0.3 && by_window[5] < 0.02, "it is on the side of +z");
}

/// A window is no crack, and neither is a doorway. A wall that ends 2 cm early is one.
#[test]
fn a_gap_between_walls_is_told() {
    let cracks = |triangles: &[Triangle]| {
        let asked = ask(triangles, SUN);
        let mut solver = Solver::new(asked.low, asked.high, asked.settings);
        solver.solve(&asked, None, false);
        solver.cracks(4096)
    };
    assert_eq!(cracks(&house(Door::Open, false)), []);
    let mut triangles = house(Door::Open, true);
    block(&mut triangles, [4.0, 0.0, -0.4], [4.2, 2.6, 0.38], GREY);
    let found = cracks(&triangles);
    println!("{found:?}");
    assert!(!found.is_empty() && found.iter().all(|crack| crack.at.x > 3.5 && (crack.at.z - 0.39).abs() < 0.15));
}

/// A low sun that shines along the crack would throw its colour on the whole room.
#[test]
fn no_sun_comes_through_a_crack() {
    let mut triangles = house(Door::Shut, true);
    block(&mut triangles, [4.0, 0.0, -0.4], [4.2, 2.6, 0.38], GREY);
    let sunny = ask(&triangles, Vec3::new(1.0, 0.2, 0.0));
    let brightest = |asked: &Asked| {
        let lit = light(asked);
        spots(0.5, 3.5).iter().map(|(at, normal)| bright(lit.at(*at, *normal))).fold(0.0, f32::max)
    };
    let (with, without) = (brightest(&sunny), brightest(&Asked { sun: None, ..sunny }));
    println!("{with} with the sun, {without} without");
    // Some comes in all the same: the sunlit ground outside is seen through the crack.
    assert!(with < sunny.sun.map_or(0.0, |(_, sun)| bright(sun)) * 0.001);
}

/// The two sides of a floor thinner than a fine box: a dark room below it, the open above. Whoever looks across it from
/// above must not read the room's darkness on it, nor from below daylight.
#[test]
fn a_thin_floor_keeps_its_sides_apart() {
    // Where the fine boxes cut the floor depends on its height.
    for height in [2.5, 2.53, 2.56, 2.59] {
        let mut triangles = Vec::new();
        block(&mut triangles, [-2.5, -0.3, -2.5], [2.5, 0.0, 2.5], GREY);
        block(&mut triangles, [-2.5, height, -2.5], [2.5, height + 0.06, 2.5], GREY);
        for (low, high) in [
            ([-2.5, -2.5], [-2.2, 2.5]),
            ([2.2, -2.5], [2.5, 2.5]),
            ([-2.2, -2.5], [2.2, -2.2]),
            ([-2.2, 2.2], [2.2, 2.5]),
        ] {
            block(&mut triangles, [low[0], 0.0, low[1]], [high[0], height, high[1]], GREY);
        }
        let lit = light(&ask(&triangles, SUN));
        for (x, z) in (0..100).map(|n| (-1.9 + 0.42 * (n % 10) as f32, -1.9 + 0.42 * (n / 10) as f32)) {
            for n in 0..12 {
                let off = 0.005 + 0.02 * n as f32;
                for (y, indoors) in [(height + 0.06 + off, 0.0), (height - off, 1.0)] {
                    let at = Vec3::new(x, y, z);
                    assert!(
                        lit.belongs(at).wall || lit.indoors(at) == indoors,
                        "{at} at {height}: {:?}",
                        lit.belongs(at)
                    );
                }
            }
        }
    }
}

#[test]
fn a_lit_room_is_nearly_right() {
    for (name, door, hole, low, high) in [
        ("window", Door::Shut, false, -4.0, 0.0),
        ("window, door open", Door::Open, false, -4.0, 0.0),
        ("behind the open door", Door::Open, false, 0.0, 4.0),
        ("a hole of 0.8 m", Door::Shut, true, 0.0, 4.0),
    ] {
        let triangles = house(door, hole);
        let asked = ask(&triangles, SUN);
        let lit = light(&asked);
        assert!(report(name, &off(&asked, &lit, &spots(low, high))) < 0.2, "{name}, {} rooms", lit.rooms);
    }
}

/// At night, in the room without a window.
#[test]
fn a_lamp_fills_its_room_and_shines_through_the_door() {
    let lamp = |at: Vec3| [Lamp { at, light: Vec3::new(10.0, 6.0, 3.0), reach: 9.0 }];
    let dark = |along: Vec3| sky(along) * 1e-8;
    let (first, second) = (lamp(Vec3::new(2.4, 1.6, -0.6)), lamp(Vec3::new(1.2, 1.2, 0.3)));
    for (name, door, low, high) in
        [("lamp", Door::Shut, 0.0, 4.0), ("lamp behind the open door", Door::Open, -4.0, 0.0)]
    {
        let triangles = house(door, false);
        let asked = Asked { sky: &dark, sun: None, lamps: &first, ..ask(&triangles, SUN) };
        let mut solver = Solver::new(asked.low, asked.high, asked.settings);
        let lit = solver.solve(&asked, None, false);
        assert!(report(name, &off(&asked, &lit, &spots(low, high))) < 0.2, "{name}, {} rooms", lit.rooms);
        // Carried on, only what shines is asked again, not where the rays end.
        let asked = Asked { lamps: &second, ..asked };
        solver.solve(&asked, Some(&[]), true);
        let lit = (0..8).map(|_| solver.solve(&asked, Some(&[]), false)).last().unwrap();
        assert!(report("carried on", &off(&asked, &lit, &spots(low, high))) < 0.2, "{name}, carried on");
    }
}

#[test]
fn a_tilted_house_keeps_its_light() {
    let triangles = house(Door::Shut, false);
    let straight = light(&ask(&triangles, SUN));
    // The house stays in its own space, so the ground, the sky and the sun turn.
    let turn = Quat::from_rotation_z(15f32.to_radians());
    let back = turn.inverse();
    let mut turned = triangles.clone();
    turned[..12].iter_mut().for_each(|t| t.corners = t.corners.map(|corner| back * corner - Vec3::Y * 0.6));
    let tilted_sky = move |along: Vec3| sky(turn * along);
    let mut asked = ask(&turned, back * SUN);
    asked.sky = &tilted_sky;
    let tilted = light(&asked);
    let mean = |lit: &Lit, spots: &[(Vec3, Vec3)]| {
        spots.iter().map(|(at, normal)| bright(lit.at(*at, *normal))).sum::<f32>() / spots.len() as f32
    };
    let (dark, lit) = (spots(0.0, 4.0), spots(-4.0, 0.0));
    println!("lit room {} -> {}", mean(&straight, &lit), mean(&tilted, &lit));
    assert!(mean(&tilted, &dark) < mean(&tilted, &lit) * 0.001);
    report("tilted", &off(&asked, &tilted, &lit));
}

/// What the light does when a door opens and shuts again, or a hole is knocked, done over from what is already known.
#[test]
fn only_what_a_change_reaches_is_done_again() {
    let shut = house(Door::Shut, false);
    let asked = ask(&shut, SUN);
    let mut solver = Solver::new(asked.low, asked.high, asked.settings);
    let first = solver.solve(&asked, None, false);
    let door = [(Vec3::new(-0.02, 0.0, -0.2), Vec3::new(0.9, 2.0, 0.7))];
    let hole = [(Vec3::new(4.0, 0.0, -0.4), Vec3::new(4.2, 2.6, 0.4))];
    let spots = spots(0.0, 4.0);
    let sum = |lit: &Lit| spots.iter().map(|(at, normal)| bright(lit.at(*at, *normal))).sum::<f32>();
    for (name, triangles, changed) in [
        ("open", house(Door::Open, false), &door),
        ("shut", house(Door::Shut, false), &door),
        ("hole", house(Door::Shut, true), &hole),
        ("whole", house(Door::Shut, false), &hole),
    ] {
        let asked = ask(&triangles, SUN);
        let start = std::time::Instant::now();
        let mut lit = solver.solve(&asked, Some(changed), false);
        println!("{name}: {:?}", start.elapsed());
        let mut long = ask(&triangles, SUN);
        long.settings.bounces = 20;
        let (soon, fresh) = (sum(&lit), sum(&light(&long)));
        (0..20).for_each(|_| lit = solver.solve(&asked, Some(&[]), false));
        let settled = sum(&lit);
        println!("  at once {soon:.1}, a little later {settled:.1}, from scratch {fresh:.1}");
        // What is left of a light that went out keeps bouncing for a while.
        assert!((settled - fresh).abs() <= fresh * 0.05 + 1.0, "{name}");
    }
    assert_eq!(sum(&first), 0.0);
}

/// A house that rolls like a ship: its walls stay, and the sky and the sun turn around it.
#[test]
fn only_the_sky_is_asked_again_when_it_turns() {
    let triangles = house(Door::Open, false);
    let asked = ask(&triangles, SUN);
    let mut solver = Solver::new(asked.low, asked.high, asked.settings);
    solver.solve(&asked, None, false);
    let back = Quat::from_rotation_z(15f32.to_radians()).inverse();
    let turned_sky = move |along: Vec3| sky(back.inverse() * along);
    let mut asked = ask(&triangles, back * SUN);
    asked.sky = &turned_sky;
    let start = std::time::Instant::now();
    let mut lit = solver.solve(&asked, Some(&[]), true);
    println!("turned: {:?}", start.elapsed());
    (0..20).for_each(|_| lit = solver.solve(&asked, Some(&[]), false));
    asked.settings.bounces = 20;
    let start = std::time::Instant::now();
    let fresh = light(&asked);
    println!("from scratch: {:?}", start.elapsed());
    for (at, normal) in spots(-4.0, 0.0).into_iter().chain(spots(0.0, 4.0)) {
        let (a, b) = (bright(lit.at(at, normal)), bright(fresh.at(at, normal)));
        assert!((a - b).abs() <= b * 0.05 + 1.0, "{at}: {a} and not {b}");
    }
}

/// A sail or an awning takes the light of the sky and gives some of the sun's back, on the side it shines on and, through
/// the cloth, on the other. It parts no rooms.
#[test]
fn cloth_glows_on_both_sides() {
    let (color, through) = (Vec3::new(0.35, 0.3, 0.2), Vec3::new(0.25, 0.2, 0.1));
    let mut all = Vec::new();
    block(&mut all, [-100.0, -1.0, -100.0], [100.0, 0.0, 100.0], Vec3::splat(0.1));
    let bare = all.clone();
    // 6 m by 5 m of upright cloth, across the sun's way.
    let [a, b, c, d] = [[-3.0, 0.5, 0.0], [3.0, 0.5, 0.0], [3.0, 5.5, 0.0], [-3.0, 5.5, 0.0]].map(Vec3::from);
    all.extend([[a, b, c], [a, c, d]].map(|corners| Triangle { corners, color, through }));
    let (low, high) = (Vec3::new(-3.0, -0.5, -3.0), Vec3::new(3.0, 4.0, 3.0));
    let sun = Vec3::new(0.2, 0.25, 1.0);
    let (with, without) = (Asked { low, high, ..ask(&all, sun) }, Asked { low, high, ..ask(&bare, sun) });
    let (lit, open) = (light(&with), light(&without));
    assert_eq!(lit.rooms, open.rooms, "cloth is no wall");
    for (name, z) in [("sunny", 1.0), ("shaded", -1.0)] {
        // What faces the cloth, a man's height above the ground.
        let (at, normal) = (Vec3::new(0.1, 1.7, z), Vec3::new(0.0, 0.0, -z));
        let (got, truth) = (lit.at(at, normal), exact(&with, at, normal, 40000));
        println!("{name} side: {got}, exactly {truth}, without the cloth {}", open.at(at, normal));
        assert!((bright(got) / bright(truth) - 1.0).abs() < 0.12, "{name} side");
        // Warmer than the sky.
        assert!(
            got.x / got.z > 1.4 * (truth.x / truth.z).min(open.at(at, normal).x / open.at(at, normal).z),
            "{name} side"
        );
    }
}

/// A chest carried through the house: after every step, each spot knows its room as if all had been looked at afresh.
#[test]
fn whoever_moves_leaves_no_stale_air() {
    let chest = |step: usize| {
        let low = Vec3::new(-3.013, 0.307, -1.019) + Vec3::new(0.2317, 0.0513, 0.0719) * step as f32;
        (low, low + Vec3::new(0.703, 0.509, 0.611))
    };
    let with_chest = |step: usize| {
        let mut all = house(Door::Open, false);
        let (low, high) = chest(step);
        block(&mut all, low.into(), high.into(), GREY);
        all
    };
    let quick = Settings { rays: 4, bounces: 1, ..Settings::default() };
    let first = with_chest(0);
    let asked = Asked { settings: quick, ..ask(&first, SUN) };
    let mut solver = Solver::new(asked.low, asked.high, asked.settings);
    solver.solve(&asked, None, false);
    for step in 1..24 {
        let triangles = with_chest(step);
        let asked = Asked { settings: quick, ..ask(&triangles, SUN) };
        let carried = solver.solve(&asked, Some(&[chest(step - 1), chest(step)]), false);
        let fresh = light(&asked);
        let wrong = carried.belongs.iter().zip(fresh.belongs.iter()).filter(|(a, b)| a != b).count();
        assert!(carried.belongs.iter().all(|spot| usize::from(spot.b) < carried.rooms), "step {step}: in no room");
        assert_eq!(wrong, 0, "step {step}");
    }
}
