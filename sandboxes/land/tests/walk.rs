//! A walk over the hills and into the house, with no sea, water or hull anywhere.

use eng_core::*;
use eng_physics::PhysicsApi;
use land::*;

#[test]
fn someone_walks_over_the_hills_into_the_house() {
    let door = DVec3::new(0.0, 0.0, HOUSE.z);
    let path = [door + DVec3::Z * 2.0, DVec3::new(0.0, 0.0, 1.0), DVec3::new(-2.5, 0.0, -1.5)];
    let mut land = Land::new(DVec3::new(-30.0, 0.0, 45.0), &path).unwrap();
    let (mut steps, mut airborne, mut low, mut high) = (0, 0, f64::MAX, f64::MIN);
    while !land.arrived() {
        land.step().unwrap();
        let person = land.world.character(land.person).unwrap();
        // They start 5 cm up and take 5 steps to land.
        airborne += u32::from(steps > 5 && !person.grounded);
        low = low.min(person.position.y);
        high = high.max(person.position.y);
        steps += 1;
        assert!(steps < 60 * 60, "stuck at {}", person.position);
    }
    let arrived = land.world.character(land.person).unwrap().position;
    println!("{:.1} s, {:.2} m from lowest to highest, {airborne} steps in the air", f64::from(steps) * DT, high - low);
    assert!(high - low > 1.5, "the hills are flat");
    assert_eq!(airborne, 0, "steps in the air");
    assert!((arrived.y - FLOOR).abs() < 0.03, "not on the floor: {arrived}");
    // Then stands still.
    for _ in 0..600 {
        land.step().unwrap();
    }
    let after = land.world.character(land.person).unwrap().position;
    println!("drift in 10 s: {:.3} mm", after.distance(arrived) * 1e3);
    assert!(after.distance(arrived) < 0.03);
}

#[test]
fn walls_keep_people_out() {
    for (from, to) in [
        (DVec3::new(2.0, 0.0, -9.0), DVec3::new(2.0, 0.0, 0.0)),
        (DVec3::new(-9.0, 0.0, 1.0), DVec3::ZERO),
        (DVec3::new(9.0, 0.0, -1.0), DVec3::ZERO),
        (DVec3::new(-2.0, 0.0, 9.0), DVec3::new(-2.0, 0.0, 0.0)),
    ] {
        let mut land = Land::new(from, &[to]).unwrap();
        for _ in 0..900 {
            land.step().unwrap();
            let p = land.world.character(land.person).unwrap().position;
            assert!(p.x.abs() > HOUSE.x || p.z.abs() > HOUSE.z, "went through a wall at {p}");
        }
    }
}
