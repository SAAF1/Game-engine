//! Loose water: it is all still there, stays inside, lies level and does the same every time.

use eng_core::{DQuat, Vec3};
use eng_ocean::pieces::*;
use std::collections::HashMap;

const DT: f32 = 1.0 / 60.0;

/// A closed box with so much room, its low corner at the origin.
fn closed(settings: Settings, room: [usize; 3]) -> Tank {
    let count = room.map(|count| count + 2);
    let cells = Cells { count, corner: Vec3::splat(-settings.cell) };
    Tank::new(settings, cells, |at| {
        let edge = (0..3).any(|axis| at[axis] == 0 || at[axis] + 1 == count[axis]);
        if edge { Kind::Wall } else { Kind::Free }
    })
}

/// Fills a block between two corners.
fn fill(tank: &mut Tank, low: Vec3, high: Vec3) -> i64 {
    let size = high - low;
    let amount = (size.x * size.y * size.z * 1e6) as u32;
    let put = Put { place: 0.5 * (low + high), half: 0.5 * size, speed: Vec3::ZERO, amount, air: 0.0, over: 0.0 };
    tank.put(&put).into()
}

fn check_book(tank: &Tank, came: i64) {
    let floating: i64 = tank.pieces().iter().map(|piece| i64::from(piece.amount)).sum();
    let wet: i64 = tank.wet().iter().map(|wet| i64::from(*wet)).sum();
    let book = tank.book();
    assert_eq!((floating, wet), (book.has(Form::Pieces), book.has(Form::Wet)));
    assert_eq!(floating + wet + book.has(Form::Gone), came);
}

#[test]
fn it_comes_to_rest_level_and_none_is_lost() {
    let mut tank = closed(Settings::default(), [20, 10, 15]);
    let came = fill(&mut tank, Vec3::ZERO, Vec3::new(1.6, 1.8, 3.0));
    for step in 0..1800 {
        tank.step(&Felt::still(DQuat::IDENTITY), DT);
        if step % 100 == 0 {
            check_book(&tank, came);
        }
    }
    check_book(&tank, came);
    let weight = tank.push().force.y / (-9.81 * came as f64 * 1e-3 * 1.025);
    let depths: Vec<f32> = (0..9).map(|i| tank.at(Vec3::new(0.3 + i as f32 * 0.4, 0.1, 1.5)).depth).collect();
    assert!(depths.iter().all(|depth| (depth - 0.72).abs() < 0.02), "{depths:?}");
    assert!((weight - 1.0).abs() < 0.05, "{weight}");
}

/// Ritter 1892, for thin water without friction: over the edge of a long lake of depth h that is let go run
/// 8/27 h √(g h) for each metre of its width, and the front runs at 2 √(g h).
#[test]
fn a_dam_breaks_as_it_should() {
    let (deep, lake) = (1.0, 8.0);
    let mut tank = closed(Settings::default(), [100, 10, 5]);
    fill(&mut tank, Vec3::ZERO, Vec3::new(lake, deep, 1.0));
    let fast = (9.81 * deep).sqrt();
    let seen = |tank: &Tank| {
        let mut places: Vec<f32> = tank.pieces().iter().map(|piece| piece.place.x - 0.2 - lake).collect();
        places.sort_by(f32::total_cmp);
        let over = places.iter().filter(|x| **x > 0.0).count() as f32 * 0.002;
        (places[places.len() * 998 / 1000], over)
    };
    for step in 1..=120 {
        tank.step(&Felt::still(DQuat::IDENTITY), DT);
        let time = step as f32 * DT;
        let (front, over) = seen(&tank);
        if step >= 30 {
            // It needs half a second to begin, and a floor holds the thin front back.
            let part = over / (8.0 / 27.0 * deep * fast * time);
            assert!((0.88..1.05).contains(&part), "after {time} s {part} of the water that should have come");
            assert!(front < 2.0 * fast * time, "after {time} s the front is at {front}");
        }
        if step == 120 {
            assert!(front > 0.6 * 2.0 * fast * time, "the front is only at {front}");
        }
    }
}

/// To and fro by up to about so many degrees, as a parabola and without a sine, which differs by machine.
fn rolled(step: u32, long: u32, degrees: f64) -> DQuat {
    let at = f64::from(step % long) / f64::from(long) * 4.0;
    let part = if at < 2.0 { at * (2.0 - at) } else { -(at - 2.0) * (4.0 - at) };
    DQuat::from_xyzw(0.0, 0.0, 0.5 * (part * degrees).to_radians(), 1.0).normalize()
}

/// Around z.
fn turned(degrees: f64) -> DQuat {
    DQuat::from_rotation_z(degrees.to_radians())
}

/// Rolls for so many seconds and then lies still for half a minute.
fn roll_and_rest(seconds: u32) -> Tank {
    let mut tank = closed(Settings::default(), [20, 10, 10]);
    let came = fill(&mut tank, Vec3::ZERO, Vec3::new(4.0, 0.6, 2.0));
    for step in 0..seconds * 60 {
        tank.step(&Felt::still(rolled(step, 420, 20.0)), DT);
    }
    check_book(&tank, came);
    let still = Felt::still(DQuat::IDENTITY);
    for _ in 0..1800 {
        tank.step(&still, DT);
    }
    check_book(&tank, came);
    let depths: Vec<f32> = (0..10).map(|i| tank.at(Vec3::new(0.2 + i as f32 * 0.4, 0.1, 1.1)).depth).collect();
    assert!(depths.iter().all(|depth| (depth - 0.6).abs() < 0.02), "{depths:?}");
    // What an eye would see.
    let before: HashMap<_, _> = tank.pieces().iter().map(|piece| (piece.id, piece.place)).collect();
    tank.step(&still, DT);
    let mut moved: Vec<f32> =
        tank.pieces().iter().map(|piece| (piece.place - before[&piece.id]).length() / DT).collect();
    moved.sort_by(f32::total_cmp);
    let [half, nearly] = [50, 99].map(|part| moved[moved.len() * part / 100]);
    assert!(half < 0.005 && nearly < 0.03, "half of it moves at {half} m/s, one in a hundred at {nearly}");
    tank
}

#[test]
fn a_minute_of_rolling_loses_nothing_rests_again_and_is_always_the_same() {
    assert_eq!(roll_and_rest(60).check(), roll_and_rest(60).check());
}

/// The number is the same on every machine: from a server with an x86 processor.
#[test]
#[ignore = "takes half a minute"]
fn ten_minutes_of_rolling_lose_nothing_and_it_rests_again() {
    assert_eq!(format!("{:016x}", roll_and_rest(600).check()), "ffd6677bbc2f58c8");
}

/// A room with a thin wall across it that has one hole, and an open side behind that. What is thrown at the wall gets
/// through only there, and nobody finds water in a wall.
#[test]
fn water_goes_through_holes_but_not_through_walls() {
    let count = [22, 12, 12];
    let wall = |[x, y, z]: [usize; 3]| x == 11 && !(y == 3 && z == 6);
    let kind = |at: [usize; 3]| match at {
        [21, ..] => Kind::Out,
        [0, ..] | [_, 0 | 11, _] | [.., 0 | 11] => Kind::Wall,
        _ if wall(at) => Kind::Wall,
        _ => Kind::Free,
    };
    let cell = Settings::default().cell;
    let mut tank = Tank::new(Settings::default(), Cells { count, corner: Vec3::ZERO }, kind);
    let (mut came, mut gone) = (0, 0);
    for step in 0..1200 {
        if step < 100 {
            // As fast as anything that is thrown by a sea, in every direction.
            let turn = turned(f64::from(step) * 37.0).as_quat();
            let speed = turn * Vec3::new(40.0, 0.0, 13.0);
            let put = Put {
                place: Vec3::new(1.0, 1.0, 1.2),
                half: Vec3::splat(0.6),
                speed,
                amount: 30_001,
                air: 0.5,
                over: DT,
            };
            came += i64::from(tank.put(&put));
        }
        tank.step(&Felt::still(DQuat::IDENTITY), DT);
        for piece in tank.pieces() {
            let at = (piece.place / cell).to_array().map(|x| x as usize);
            assert!(kind(at) == Kind::Free, "{piece:?} is in cell {at:?}");
        }
        gone += tank.left().iter().map(|piece| i64::from(piece.amount)).sum::<i64>();
        assert!(tank.left().iter().all(|piece| (piece.place.x / cell) as usize == 21));
    }
    assert!(came > 2_700_000 && gone > 100_000, "{came} ml came and {gone} left");
    check_book(&tank, came - gone);
    assert_eq!(tank.book().has(Form::Sea), gone - came);
}

/// Over a plain edge half a metre of water runs as 1.7 h^1.5, less what cells of 20 cm cost, and then it falls freely.
#[test]
fn an_edge_is_a_free_fall() {
    let count = [32, 20, 8];
    let mut tank = Tank::new(Settings::default(), Cells { count, corner: Vec3::ZERO }, |[x, y, z]| {
        let floor = x < 21 && y < 8 && y > 0;
        if floor || x == 0 || z == 0 || z == 7 {
            Kind::Wall
        } else if y == 0 || y == 19 || x == 31 {
            Kind::Out
        } else {
            Kind::Free
        }
    });
    let (mut ran, mut falls) = (0.0, 0.0);
    let (low, high) = (Vec3::new(0.2, 1.6, 0.2), Vec3::new(1.4, 2.1, 1.4));
    for step in 0..900 {
        // Behind the edge the water is kept as high as it was.
        let litres = |from: f32, to: f32| -> f32 {
            let there = tank.pieces().iter().filter(|p| p.place.x > from && p.place.x < to);
            there.map(|p| p.amount as f32 * 1e-3).sum()
        };
        if step >= 450 {
            falls += litres(4.2, 6.2) / 450.0;
        }
        let missing = 720.0 - litres(low.x, high.x);
        if missing > 2.0 {
            let (place, half) = (0.5 * (low + high), 0.48 * (high - low));
            tank.put(&Put { place, half, speed: Vec3::ZERO, amount: (missing * 1e3) as u32, air: 0.0, over: 0.0 });
        }
        tank.step(&Felt::still(DQuat::IDENTITY), DT);
        if step >= 450 {
            ran += tank.left().iter().map(|p| p.amount as f32 * 1e-3).sum::<f32>() / 7.5;
        }
    }
    let should = 1.7 * 0.5f32.powf(1.5) * 1.2 * 1e3;
    assert!((0.7..1.1).contains(&(ran / should)), "{ran} l/s run over the edge, not {should}");
    // To the bottom of the box it is 1.5 m from the middle of the water.
    let hangs = ran * (2.0 * 1.5 / 9.81f32).sqrt();
    assert!((0.85..1.15).contains(&(falls / hangs)), "{falls} l are in the air, not {hangs}");
}

#[test]
fn water_is_drawn_from_the_bottom() {
    let mut tank = closed(Settings::default(), [10, 10, 10]);
    let came = fill(&mut tank, Vec3::splat(0.01), Vec3::new(1.99, 0.99, 1.99));
    let above = |tank: &Tank| tank.pieces().iter().filter(|p| p.place.y > 0.7).count();
    let before = above(&tank);
    assert_eq!(tank.draw(1_000_001, 0.4), 1_000_001);
    assert_eq!(above(&tank), before);
    check_book(&tank, came - 1_000_001);
    // Now all that is left there, and no more.
    let rest = tank.draw(u32::MAX, 0.4);
    assert!(tank.pieces().iter().all(|p| p.place.y > 0.6));
    assert_eq!(tank.draw(1000, 0.4), 0);
    check_book(&tank, came - 1_000_001 - i64::from(rest));
}

/// Torricelli: through a square hole so far below the surface runs 0.6 A √(2 g h). One of a single cell lets less
/// through, for its four pieces hardly fill it.
#[test]
fn a_hole_lets_through_what_it_should() {
    for (side, least) in [(1, 0.6), (2, 0.8)] {
        let count = [22, 12, 12];
        let mut tank = Tank::new(Settings::default(), Cells { count, corner: Vec3::ZERO }, |[x, y, z]| {
            let hole = (3..3 + side).contains(&y) && (6..6 + side).contains(&z);
            let edge = y == 0 || y == 11 || z == 0 || z == 11 || x == 0;
            if edge || x == 11 && !hole {
                Kind::Wall
            } else if x == 21 {
                Kind::Out
            } else {
                Kind::Free
            }
        });
        fill(&mut tank, Vec3::splat(0.2), Vec3::new(2.2, 1.2, 2.2));
        let mut should = 0.0;
        for _ in 0..180 {
            tank.step(&Felt::still(DQuat::IDENTITY), DT);
            let deep = tank.at(Vec3::new(1.0, 0.3, 1.0)).depth;
            let wide = 0.2 * side as f32;
            should += 0.6 * wide * wide * (2.0 * 9.81 * (deep - 0.4 - 0.5 * wide)).sqrt() * DT;
        }
        let inside: f32 = tank.pieces().iter().filter(|p| p.place.x < 2.2).map(|p| p.amount as f32 * 1e-6).sum();
        let part = (4.0 - inside) / should;
        assert!((least..1.2).contains(&part), "a hole {side} cells wide lets {part} of the water through");
    }
}

#[test]
fn it_lies_level_at_60_degrees_and_upside_down() {
    let mut tank = closed(Settings::default(), [20, 15, 10]);
    let came = fill(&mut tank, Vec3::ZERO, Vec3::new(4.0, 1.0, 2.0));
    for degrees in [0.0, 60.0, 120.0, 180.0] {
        let last = degrees - 60.0;
        for step in 0..1800 {
            let part = f64::from(step.min(300)) / 300.0;
            tank.step(&Felt::still(turned(f64::max(last + part * 60.0, 0.0))), DT);
        }
        check_book(&tank, came);
        let around = turned(degrees);
        // Where the surface is along lines through the box that are the nearest to upright, and how high that is.
        let tops: Vec<f32> = (2..13)
            .filter_map(|i| {
                let along = i as f32 * 0.2 + 0.1;
                let on = match degrees as i32 {
                    0 => Vec3::new(along, tank.at(Vec3::new(along, 0.1, 1.1)).depth, 0.0),
                    180 => Vec3::new(along, 3.0 - tank.at(Vec3::new(along, 2.9, 1.1)).depth, 0.0),
                    _ => Vec3::new(tank.at(Vec3::new(0.1, along, 1.1)).depth, along, 0.0),
                };
                // Lines that begin or end in a corner of the box don't count.
                let whole = (0.4..3.6).contains(&on.x);
                whole.then(|| (around * on.as_dvec3()).y as f32)
            })
            .collect();
        let weight = (around * tank.push().force).y / (-9.81 * came as f64 * 1e-3 * 1.025);
        assert!((weight - 1.0).abs() < 0.05, "at {degrees} degrees it weighs {weight}");
        let middle = tops.iter().sum::<f32>() / tops.len() as f32;
        assert!(tops.iter().all(|top| (top - middle).abs() < 0.02), "at {degrees} degrees: {tops:?}");
    }
}

/// Larger cells and pieces, and half as many steps, for rooms where nobody looks closely.
#[test]
fn a_coarse_room_comes_to_rest_too() {
    let settings = Settings { cell: 0.25, piece: 4000, ..Settings::default() };
    let mut tank = closed(settings, [16, 12, 16]);
    let came = fill(&mut tank, Vec3::ZERO, Vec3::new(2.0, 2.0, 4.0));
    for _ in 0..1200 {
        tank.step(&Felt::still(DQuat::IDENTITY), 2.0 * DT);
    }
    check_book(&tank, came);
    let depths: Vec<f32> = (0..8).map(|i| tank.at(Vec3::new(0.3 + i as f32 * 0.45, 0.1, 2.1)).depth).collect();
    assert!(depths.iter().all(|depth| (depth - 1.0).abs() < 0.02), "{depths:?}");
}

/// A block of water in the air that spins and grows longer.
#[test]
fn pieces_know_how_they_stretch_and_keep_their_slots() {
    let mut tank = closed(Settings::default(), [20, 20, 20]);
    // So thin that no cell in it is out of sight.
    let half = Vec3::new(0.5, 0.5, 0.15);
    // Each at the speed of its place: it spins around z and grows longer along x.
    for n in 0..300 {
        let at = (Vec3::new((n % 10) as f32, (n / 10 % 10) as f32, (n / 100) as f32) + 0.5) * 0.1 - half;
        let speed = Vec3::new(2.0 * at.x - 3.0 * at.y, 3.0 * at.x, 0.0);
        let place = Vec3::new(2.0, 3.0, 2.0) + at;
        let put = Put { place, half: Vec3::ZERO, speed, amount: 2000, air: 0.0, over: 0.0 };
        assert_eq!(tank.put(&put), 2000);
    }
    let falls = Felt { pull: eng_core::DVec3::ZERO, ..Felt::still(DQuat::IDENTITY) };
    tank.step(&falls, DT);
    tank.step(&falls, DT);
    let inner: Vec<_> =
        tank.pieces().iter().filter(|p| (p.place - Vec3::new(2.2, 3.2, 2.2)).abs().max_element() < 0.2).collect();
    let mean = |axis: usize| inner.iter().map(|p| p.stretch[axis]).sum::<Vec3>() / inner.len() as f32;
    let should = [Vec3::new(2.0, 3.0, 0.0), Vec3::new(-3.0, 0.0, 0.0), Vec3::ZERO];
    for (axis, should) in should.into_iter().enumerate() {
        assert!(mean(axis).distance(should) < 0.4, "along {axis} it is {} and not {should}", mean(axis));
    }
    let slots = |tank: &Tank| tank.pieces().iter().map(|p| (p.slot, p.id)).collect::<HashMap<_, _>>();
    let before = slots(&tank);
    assert_eq!(before.len(), 300);
    for _ in 0..60 {
        tank.step(&Felt::still(DQuat::IDENTITY), DT);
    }
    assert_eq!(slots(&tank), before);
}

/// Where nobody can see them, that work is saved.
#[test]
fn pieces_deep_down_have_no_stretch() {
    let mut tank = closed(Settings::default(), [10, 10, 10]);
    fill(&mut tank, Vec3::ZERO, Vec3::new(2.0, 1.4, 2.0));
    let felt = |step: usize| Felt::still(turned(if step % 120 < 60 { 10.0 } else { -10.0 }));
    (0..300).for_each(|step| tank.step(&felt(step), DT));
    // It is worked out before they move and for half of them at a time, so some have just come from the next cell.
    let deep =
        |at: Vec3| tank.waters().any(|(cell, water)| water.deep && (tank.middle(cell) - at).abs().max_element() < 0.1);
    let (hidden, seen): (Vec<_>, Vec<_>) = tank.pieces().iter().partition(|p| deep(p.place + tank.cells().corner));
    let still = |of: &[&Piece]| of.iter().filter(|p| p.stretch == [Vec3::ZERO; 3]).count() as f32 / of.len() as f32;
    assert!(hidden.len() > 20 && still(&hidden) > 0.9, "{} of {}", still(&hidden), hidden.len());
    assert!(still(&seen) < 0.2, "{} of {}", still(&seen), seen.len());
}

/// Whoever draws the water hears for each cell where its surface is, how white it is and whether any air is near, also
/// when the box lies on its head.
#[test]
fn cells_tell_what_a_picture_needs() {
    for head in [false, true] {
        let mut tank = closed(Settings::default(), [10, 10, 10]);
        fill(&mut tank, Vec3::ZERO, Vec3::new(2.0, 1.0, 2.0));
        let felt = Felt::still(turned(if head { 180.0 } else { 0.0 }));
        (0..600).for_each(|_| tank.step(&felt, DT));
        assert_eq!(tank.down(), (1, !head));
        // The walls take the first cell at either end.
        let level = 1.2;
        let waters: Vec<_> = tank.waters().filter(|(_, water)| water.full > 0.5).collect();
        for (cell, water) in &waters {
            assert!((water.level - level).abs() < 0.05, "{cell}: {water:?}");
            assert!((0.0..0.05).contains(&water.air), "{cell}: {water:?}");
        }
        // Five layers of ten by ten, and only the uppermost of them, or two if it isn't quite full, sees any air.
        let deep = waters.iter().filter(|(_, water)| water.deep).count();
        assert!((300..=400).contains(&deep), "{deep} of {}", waters.len());
    }
}

/// A room of 2 by 2 m whose far wall is open above `sill` cells, or at one cell in it if `hole`.
fn beside_the_sea(sill: usize, hole: bool) -> Tank {
    let count = [12, 14, 12];
    let cells = Cells { count, corner: Vec3::splat(-0.2) };
    Tank::new(Settings::default(), cells, |[x, y, z]| {
        let open = if hole { y == 1 + sill && z == 6 } else { y > sill && z > 0 && z + 1 < count[2] };
        if x + 1 == count[0] && open {
            Kind::Out
        } else if x == 0 || y == 0 || z == 0 || x + 1 == count[0] || y + 1 == count[1] || z + 1 == count[2] {
            Kind::Wall
        } else {
            Kind::Free
        }
    })
}

/// One step beside a sea that stands so high over the floor.
fn step_beside(tank: &mut Tank, sea: f32) -> u32 {
    let mut came = 0;
    for door in 0..tank.doors().len() {
        let above = sea - tank.middle(tank.doors()[door].outside).y;
        came += tank.stand(door, &Outside { above, speed: Vec3::ZERO, air: 0.0 }, DT);
    }
    tank.step(&Felt::still(DQuat::IDENTITY), DT);
    came
}

/// The sea comes over an edge as it does over a weir: 2/3 of 0.6 h √(2 g h) for each metre. It fills the room until both
/// stand level, through a hole too, and stays there.
#[test]
fn the_sea_comes_in_until_it_is_level() {
    let mut tank = beside_the_sea(5, false);
    let (sea, deep) = (1.4_f32, 0.4_f32);
    let came: u32 = (0..30).map(|_| step_beside(&mut tank, sea)).sum();
    let weir = 0.6 * 2.0 / 3.0 * deep * (2.0 * 9.81 * deep).sqrt() * 2.0 * 0.5 * 1e6;
    let part = came as f32 / weir;
    assert!((0.9..1.1).contains(&part), "{part} of what a weir lets in");
    for (sill, hole) in [(5, false), (1, true)] {
        let mut tank = beside_the_sea(sill, hole);
        for _ in 0..5000 {
            step_beside(&mut tank, sea);
        }
        let mut book = [0_i64; 2];
        for _ in 0..600 {
            book[0] += i64::from(step_beside(&mut tank, sea));
            book[1] += tank.left().iter().map(|piece| i64::from(piece.amount)).sum::<i64>();
        }
        let depth = tank.at(Vec3::new(0.5, 0.1, 1.0)).depth;
        assert!((depth - sea).abs() < 0.08, "it stands {depth} deep beside a sea of {sea}, {book:?} came and went");
        // It must not be pumped round.
        assert!(book[0] < 400_000, "{book:?}");
        check_book(&tank, -tank.book().has(Form::Sea));
    }
}
