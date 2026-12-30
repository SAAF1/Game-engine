//! Water that falls out of a basin and comes down on it: none is made up, none is lost, and it keeps its speed.

use eng_core::{DQuat, DT, DVec3, GRAVITY, Motion, Pose};
use eng_ocean::{
    FlatWater,
    basin::{Basin, Felt, Holder, Opening, SOLID, Spills, Squares},
    lumps::{Cause, Form, Lump, Lumps},
};

/// 4 by 8 m with a wall of 0.6 m around it, a step across the middle and a gap in the wall at every fifth square.
fn tray() -> Basin {
    let squares = Squares { count: [20, 40], size: 0.2, corner: [-2.0, -4.0] };
    let floor: Vec<f32> = (0..squares.len()).map(|i| if i / 20 == 20 { 0.15 } else { 0.0 }).collect();
    let mut openings = Vec::new();
    for z in 0..40 {
        for (x, out) in [(0, [-1, 0]), (19, [1, 0])] {
            let edge = Opening { square: squares.index(x, z), out, sill: 0.6, lid: f32::INFINITY, share: 1.0 };
            openings.push(edge);
            if z % 5 == 0 {
                openings.push(Opening { sill: 0.0, lid: 0.1, ..edge });
            }
        }
    }
    let mut basin = Basin::new(squares, &floor, openings);
    basin.soaks = 1e-4;
    basin
}

/// Thrown about as in a storm, 2 m above calm water, at a place far from the middle of the world.
fn tossed(t: f64) -> Pose {
    let rotation = DQuat::from_rotation_y(0.4 + 0.08 * (0.23 * t).sin())
        * DQuat::from_rotation_x(0.14 * (1.1 * t + 0.4).sin())
        * DQuat::from_rotation_z(0.35 * (0.9 * t).sin());
    Pose { position: DVec3::new(41e3 + 5.0 * t, 2.0 + 1.5 * (0.9 * t).sin(), -7e4), rotation }
}

fn motion(before: &Pose, after: &Pose) -> Motion {
    let angular = (after.rotation * before.rotation.inverse()).to_scaled_axis() / DT;
    Motion { linear: (after.position - before.position) / DT, angular }
}

fn still(position: DVec3) -> Holder {
    let none = Motion { linear: DVec3::ZERO, angular: DVec3::ZERO };
    Holder { pose: Pose { position, rotation: DQuat::IDENTITY }, motion: none, wind: DVec3::ZERO }
}

fn lump(place: DVec3, speed: DVec3, amount: f64) -> Lump {
    Lump {
        born: 0.0,
        place,
        speed,
        spin: DVec3::ZERO,
        reach: DVec3::ZERO,
        amount,
        air: 0.1 * amount,
        spread: 0.0,
        wind: DVec3::ZERO,
        drag: 0.0,
        cause: Cause::Broke,
        seed: 1,
    }
}

/// Lumps rain on it and beside it, it is tossed about, and all that runs over its edges and out of its holes falls into
/// the sea. After each step it is known where every liter is.
#[test]
fn nothing_is_made_up_or_lost_on_the_way_in_and_out() {
    let (mut basin, mut lumps) = (tray(), Lumps::default());
    let mut spills = Spills::new(&basin);
    let sea = FlatWater { height: 0.0 };
    let (mut before, mut motion_before) = (tossed(0.0), motion(&tossed(-DT), &tossed(0.0)));
    let (mut most, mut flying) = (0.0_f64, 0);
    for step in 1..60 * 60 {
        let time = f64::from(step) * DT;
        let pose = tossed(time);
        let moves = motion(&before, &pose);
        let holder = Holder { pose, motion: moves, wind: DVec3::new(9.0, 0.0, 4.0) };
        if step < 40 * 60 && step % 6 == 0 {
            let r = |n: i32| f64::from((step * 7919 + n * 104_729) % 1000) / 1000.0 - 0.5;
            let from = pose.point_to_world(DVec3::new(6.0 * r(1), 3.0, 10.0 * r(2)));
            let speed = moves.linear + DVec3::new(4.0 * r(3), 0.0, 4.0 * r(4));
            let new =
                Lump { born: time, reach: DVec3::X * r(5), drag: 0.1, wind: holder.wind, ..lump(from, speed, 0.08) };
            lumps.tear(Form::Sea, new, new.lands(&sea, 5.0));
        }
        basin.catch(&mut lumps, &holder, [time, DT]);
        lumps.land_expected(Form::Sea, time);
        basin.step(&Felt::between(pose.rotation, &motion_before, &moves, DT), &[], DT);
        spills.fall(&basin, &mut lumps, &holder, [time, DT], |lump| lump.lands(&sea, 5.0));

        let (book, form) = (basin.book(), lumps.account(Form::Basin));
        assert!(lumps.made_up().abs() < 1e-9, "{}", lumps.made_up());
        assert!((book.came - form.got).abs() < 1e-9, "{book:?} {form:?}");
        assert!((book.came - book.left - basin.volume()).abs() < 1e-9);
        // How much goes through each opening is worked out in half the digits.
        let lost = book.left - book.soaked - form.gave - spills.amount();
        assert!(lost.abs() < 1e-6 * book.left.max(1.0), "{lost} m³ of {book:?} {form:?}");
        (most, flying) = (most.max(basin.volume()), flying.max(lumps.flying().len()));
        (before, motion_before) = (pose, moves);
    }
    let gave = lumps.account(Form::Basin).gave;
    assert!(most > 1.0 && gave > 5.0, "{most} m³ at most, {gave} went out");
    assert!(flying < Lumps::MOST / 2, "{flying} flew at once");
    // A centimetre and a half on its 32 m², which has no slope of its own to run off by.
    assert!(basin.volume() + spills.amount() < 0.5, "{} left", basin.volume());
}

#[test]
fn what_lands_keeps_its_speed_as_seen_from_the_holder() {
    for own in [DVec3::ZERO, DVec3::new(-7.0, 0.0, 3.0)] {
        let (mut basin, mut lumps) = (tray(), Lumps::default());
        let mut holder = still(DVec3::Y * 5.0);
        holder.motion.linear = own;
        // It falls 1 m, and moves on by 2 m/s along the floor.
        lumps.tear(Form::Sea, lump(DVec3::new(-0.5, 6.0, 1.5), own + DVec3::X * 2.0, 0.05), None);
        for step in 1..60 {
            let time = f64::from(step) * DT;
            holder.pose.position = DVec3::Y * 5.0 + own * time;
            if basin.catch(&mut lumps, &holder, [time, DT]) > 0.0 {
                assert!((time - (2.0 / GRAVITY).sqrt()).abs() < 1.5 * DT, "at {time} s");
                break;
            }
        }
        let floor = vec![0.0; basin.squares().len()];
        let mut held = eng_ocean::basin::Held::dry(basin.squares(), floor, 0.0);
        basin.show(&mut held, 1.0);
        let area = 0.04;
        let sum = |part: fn(&eng_ocean::basin::Square) -> f32| {
            held.steps[1].iter().map(|square| f64::from(part(square) * square.depth) * area).sum::<f64>()
        };
        let (amount, x, z) = (sum(|_| 1.0), sum(|square| square.speed[0]), sum(|square| square.speed[1]));
        assert!((amount - 0.05).abs() < 1e-6 && lumps.amount() == 0.0, "{amount} m³");
        assert!((x / amount - 2.0).abs() < 0.05 && (z / amount).abs() < 0.05, "{} and {} m/s", x / amount, z / amount);
        // It bursts: what was under it runs away to all sides.
        let fastest = held.steps[1].iter().map(|square| square.speed[1].abs()).fold(0.0, f32::max);
        assert!((0.5..3.0).contains(&fastest), "{fastest} m/s");
    }
}

/// Half of what comes down on the wall is inside. The rest flies on and is not caught again.
#[test]
fn what_is_beyond_the_walls_flies_on() {
    let (mut basin, mut lumps) = (tray(), Lumps::default());
    let holder = still(DVec3::Y * 5.0);
    let across = Lump { reach: DVec3::X, ..lump(DVec3::new(2.0, 6.0, 1.5), DVec3::ZERO, 0.4) };
    let away = lump(DVec3::new(3.5, 6.0, 1.5), DVec3::ZERO, 0.1);
    lumps.tear(Form::Sea, across, None);
    lumps.tear(Form::Sea, away, None);
    let caught: f64 = (1..90).map(|step| basin.catch(&mut lumps, &holder, [f64::from(step) * DT, DT])).sum();
    assert!((caught - 0.2).abs() < 0.02, "{caught} m³");
    assert!((lumps.amount() + caught - 0.5).abs() < 1e-9 && lumps.flying().len() == 2);
}

/// It leaves outward at the height of the edge, as fast as such a layer runs, in few lumps, and what finds no place in the
/// air waits.
#[test]
fn it_falls_off_the_edge_as_a_stream_would() {
    let mut basin = tray();
    let mut spills = Spills::new(&basin);
    let holder = still(DVec3::Y * 5.0);
    for i in 0..basin.squares().len() {
        basin.add(i, 0.04 * 0.9, [0.0; 2], 0.0);
    }
    let felt = Felt::still(DQuat::IDENTITY);
    let mut full = Lumps::default();
    while full.tear(Form::Sea, lump(DVec3::Y * 900.0, DVec3::ZERO, 1.0), None).is_some() {}
    let mut lumps = Lumps::default();
    for step in 1..=30 {
        basin.step(&felt, &[], DT);
        let into = if step <= 15 { &mut full } else { &mut lumps };
        spills.fall(&basin, into, &holder, [f64::from(step) * DT, DT], |_| None);
        let book = basin.book();
        let hangs = book.left - book.soaked - lumps.account(Form::Basin).gave;
        assert!((spills.amount() - hangs).abs() < 1e-6, "{} {hangs}", spills.amount());
    }
    assert!(full.account(Form::Basin).gave == 0.0 && lumps.flying().len() > 10);
    let mut over = 0;
    for flight in lumps.flying() {
        let Lump { place, speed, reach, .. } = flight.lump;
        let side = place.x.signum();
        assert!(place.x.abs() > 2.0 && speed.x * side > 0.4 && speed.x * side < 4.0, "{place} {speed}");
        assert!(reach.x.abs() < 1e-9 && reach.z.abs() < 0.5 + 1e-6);
        over += u32::from(place.y > 5.6);
    }
    assert!(over > 10, "{over} over the edge");
}

#[test]
fn saved_and_loaded_it_goes_on_the_same() {
    let mut basin = tray();
    let mut spills = Spills::new(&basin);
    let mut lumps = Lumps::default();
    let holder = still(DVec3::Y * 5.0);
    let felt = Felt::still(DQuat::from_rotation_z(0.2));
    basin.add(50, 1.0, [3.0, 1.0], 0.5);
    let go = |state: &mut (Basin, Spills, Lumps), from: i32| {
        for step in from..from + 60 {
            let time = f64::from(step) * DT;
            state.0.catch(&mut state.2, &holder, [time, DT]);
            state.0.step(&felt, &[], DT);
            state.1.fall(&state.0, &mut state.2, &holder, [time, DT], |_| None);
        }
    };
    let mut state = (basin, spills.clone(), lumps.clone());
    go(&mut state, 1);
    let mut loaded = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
    go(&mut state, 61);
    go(&mut loaded, 61);
    assert!(state == loaded && !state.2.flying().is_empty());
    (spills, lumps) = (state.1, state.2);
    assert!(spills.amount() + lumps.amount() > 0.0 && SOLID > 1.0);
}
