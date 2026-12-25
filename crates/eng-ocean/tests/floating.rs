//! Floats boxes with `buoyancy` and a tiny rigid-body integrator, without a physics engine.

use eng_core::*;
use eng_ocean::*;
use std::f64::consts::TAU;

struct Boat {
    hull: HullFloat,
    mass: f64,
    /// Body space.
    center_of_mass: DVec3,
    /// Body space, about the centre of mass.
    inertia: DVec3,
    pose: Pose,
    motion: Motion,
    time: f64,
    forces: Vec<ForceAt>,
}

impl Boat {
    fn new(size: DVec3, middle: DVec3, mass: f64, center_of_mass: DVec3) -> Self {
        let columns = HullFloat::box_columns(middle - size / 2.0, middle + size / 2.0, 5, 12);
        let s = size * size;
        Self {
            hull: HullFloat { columns, drag_vertical: 0.8, drag_horizontal: 0.15 },
            mass,
            center_of_mass,
            inertia: DVec3::new(s.y + s.z, s.x + s.z, s.x + s.y) * mass / 12.0,
            pose: Pose::IDENTITY,
            motion: Motion::default(),
            time: 0.0,
            forces: Vec::new(),
        }
    }

    /// The test hull from the fixed definitions. Its origin is on the deck.
    fn test_hull() -> Self {
        Self::new(DVec3::new(14.0, 9.0, 56.0), DVec3::Y * -4.5, 3.5e6, DVec3::Y * -5.0)
    }

    fn step(&mut self, water: &dyn WaterSurface) {
        let center = self.pose.point_to_world(self.center_of_mass);
        buoyancy(water, &self.hull, self.mass, &self.pose, center, &self.motion, self.time, &mut self.forces);
        let force = self.forces.iter().map(|f| f.force).sum::<DVec3>() - DVec3::Y * GRAVITY * self.mass;
        let torque: DVec3 = self.forces.iter().map(|f| (f.point - center).cross(f.force)).sum();

        self.motion.linear += force / self.mass * DT;
        let rotation = self.pose.rotation;
        self.motion.angular += rotation * ((rotation.inverse() * torque) / self.inertia) * DT;
        self.pose.rotation = (DQuat::from_scaled_axis(self.motion.angular * DT) * rotation).normalize();
        self.pose.position = center + self.motion.linear * DT - self.pose.rotation * self.center_of_mass;
        self.time += DT;
    }

    fn run(&mut self, water: &dyn WaterSurface, seconds: f64) {
        for _ in 0..(seconds / DT) as usize {
            self.step(water);
        }
    }

    fn tilt_deg(&self) -> f64 {
        (self.pose.rotation * DVec3::Y).angle_between(DVec3::Y).to_degrees()
    }

    fn is_finite(&self) -> bool {
        self.pose.position.is_finite()
            && self.pose.rotation.is_finite()
            && self.motion.linear.is_finite()
            && self.motion.angular.is_finite()
    }
}

fn m1() -> GerstnerOcean {
    GerstnerOcean::new(SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap()).unwrap()
}

#[test]
fn the_waterline_of_a_box_is_its_displacement() {
    let hull = Boat::test_hull().hull;
    let draft = 3.5e6 / (WATER_DENSITY * 14.0 * 56.0);
    assert!((draft - 4.36).abs() < 0.01);
    assert!((hull.waterline(3.5e6).unwrap() - (draft - 9.0)).abs() < 1e-9);
    assert_eq!(hull.waterline(1e9), None, "too heavy to float");
    assert_eq!(hull.waterline(0.0), None);
    assert_eq!(hull.waterline(f64::NAN), None);
}

#[test]
fn the_waterline_handles_a_stepped_keel() {
    let column = |bottom, area| FloatColumn { bottom: DVec3::Y * bottom, height: 2.0, area };
    let hull =
        HullFloat { columns: vec![column(1.0, 3.0), column(0.0, 1.0)], drag_vertical: 0.0, drag_horizontal: 0.0 };
    let line = |volume: f64| hull.waterline(volume * WATER_DENSITY).unwrap();
    assert!((line(0.5) - 0.5).abs() < 1e-12);
    assert!((line(3.0) - 1.5).abs() < 1e-12);
    assert!((line(6.5) - 2.5).abs() < 1e-12);
}

#[test]
fn a_box_settles_at_the_calculated_depth() {
    let mut boat = Boat::test_hull();
    boat.run(&FlatWater::default(), 60.0);
    let expected = -boat.hull.waterline(boat.mass).unwrap();
    let error = (boat.pose.position.y - expected).abs();
    println!("settled {:.4} mm from the calculated height", error * 1000.0);
    assert!(error < 0.001, "{error} m");
    assert!(boat.motion.linear.length() < 1e-4 && boat.tilt_deg() < 0.01);
}

#[test]
fn a_heeled_hull_returns_to_level() {
    let mut boat = Boat::test_hull();
    boat.pose = Pose { position: DVec3::Y * 4.64, rotation: DQuat::from_rotation_z(20f64.to_radians()) };
    boat.run(&FlatWater::default(), 240.0);
    assert!(boat.tilt_deg() < 0.5, "still tilted {} degrees", boat.tilt_deg());
}

#[test]
fn ten_minutes_of_waves_stay_bounded() {
    let mut boat = Boat::test_hull();
    let ocean = m1();
    boat.pose.position.y = 4.64;
    boat.run(&ocean, 30.0);
    let (mut most_tilt, mut highest) = (0f64, 0f64);
    for _ in 0..(600.0 / DT) as usize {
        boat.step(&ocean);
        assert!(boat.is_finite());
        most_tilt = most_tilt.max(boat.tilt_deg());
        highest = highest.max((boat.pose.position.y - 4.64).abs());
    }
    println!("most tilt {most_tilt:.1} degrees, most heave {highest:.2} m, drift {:.1} m", boat.pose.position.length());
    // This hull rolls about once in 7 s, close to these waves, so it really does roll to about 20 degrees.
    // The lower limits make sure the hull feels the waves at all.
    assert!((5.0..30.0).contains(&most_tilt) && (0.5..5.0).contains(&highest), "tilt {most_tilt}, heave {highest}");
}

/// Works out each force again, from the definitions in the interface, for a tilted, spinning hull that
/// is far from the origin, off its centre of mass and in moving water.
#[test]
fn each_force_matches_a_separate_calculation() {
    let ocean = m1();
    let t = 23.7;
    let mass = 90_000.0;
    let (vertical, horizontal) = (0.8, 0.15);
    let rotation = DQuat::from_rotation_y(0.9) * DQuat::from_rotation_x(0.15) * DQuat::from_rotation_z(-0.3);
    let place = DVec3::new(812.0, 0.0, -430.0);
    let motion = Motion { linear: DVec3::new(2.0, -0.7, 1.1), angular: DVec3::new(0.2, -0.35, 0.4) };
    let column = |x: f64, z: f64, area| FloatColumn { bottom: DVec3::new(x, -2.0, z), height: 4.0, area };
    let columns = vec![column(-2.5, 6.0, 7.0), column(3.0, -5.0, 11.0)];
    let hull = HullFloat { columns, drag_vertical: vertical, drag_horizontal: horizontal };

    let mut shares = Vec::new();
    let mut out = Vec::new();
    for step in 0..160 {
        let pose = Pose { position: place + DVec3::Y * (4.0 - step as f64 * 0.05), rotation };
        let center = pose.position + DVec3::new(0.6, -0.9, 1.3);
        buoyancy(&ocean, &hull, mass, &pose, center, &motion, t, &mut out);
        let mut forces = out.iter();
        for c in &hull.columns {
            let up = rotation * DVec3::Y;
            let low = pose.position + rotation * c.bottom;
            let high = low + up * c.height;
            let (water_low, water_high) = (ocean.sample(low.x, low.z, t), ocean.sample(high.x, high.z, t));
            // The water's height falls or rises evenly between the two ends.
            let (under_low, under_high) = (water_low.height - low.y, water_high.height - high.y);
            if under_low <= 0.0 {
                continue;
            }
            let wet = if under_high > 0.0 { c.height } else { c.height * under_low / (under_low - under_high) };
            let share = wet / c.height;
            shares.push(share);

            let point = low + up * (wet / 2.0);
            let water = water_low.velocity + (water_high.velocity - water_low.velocity) * (share / 2.0);
            let relative = motion.linear + motion.angular.cross(point - center) - water;
            let per_second = mass / 2.0 * if share < 0.1 { share * 10.0 } else { 1.0 };
            let expected = DVec3::new(
                -horizontal * per_second * relative.x,
                1025.0 * 9.81 * c.area * wet - vertical * per_second * relative.y,
                -horizontal * per_second * relative.z,
            );
            let got = forces.next().expect("a wet column has a force");
            assert!((got.point - point).length() < 1e-9, "{share:.3} wet: {got:?}, expected point {point}");
            assert!((got.force - expected).length() < 1e-3, "{share:.3} wet: {got:?}, expected force {expected}");
        }
        assert!(forces.next().is_none(), "a dry column has no force");
    }
    // The heights above must have covered every case.
    assert!(shares.iter().any(|s| *s < 0.1) && shares.iter().any(|s| (0.3..0.9).contains(s)) && shares.contains(&1.0));
}

#[test]
fn lift_is_exact_when_airborne_submerged_or_upside_down() {
    let boat = Boat::test_hull();
    let lift = |position: DVec3, rotation: DQuat| {
        let mut out = vec![ForceAt { force: DVec3::X, point: DVec3::X }];
        let pose = Pose { position, rotation };
        buoyancy(&FlatWater::default(), &boat.hull, boat.mass, &pose, position, &Motion::default(), 0.0, &mut out);
        out.iter().map(|f| f.force).sum::<DVec3>()
    };
    let full = WATER_DENSITY * GRAVITY * 14.0 * 9.0 * 56.0;
    let level = DQuat::IDENTITY;
    let over = DQuat::from_rotation_z(TAU / 2.0);
    let on_its_side = DQuat::from_rotation_z(TAU / 4.0);

    assert_eq!(lift(DVec3::Y * 100.0, level), DVec3::ZERO);
    assert!((lift(DVec3::Y * -100.0, level).y / full - 1.0).abs() < 1e-12);
    assert!((lift(DVec3::Y * -100.0, on_its_side).y / full - 1.0).abs() < 1e-12);
    // Upside down the deck is lowest, so 3 m of 9 are wet.
    assert!((lift(DVec3::Y * -3.0, over).y / full - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn a_drifting_hull_ends_up_moving_with_the_water() {
    struct Current;
    impl WaterSurface for Current {
        fn sample(&self, _x: f64, _z: f64, _t: f64) -> WaterSample {
            WaterSample { height: 0.0, normal: DVec3::Y, velocity: DVec3::new(1.5, 0.0, -0.5) }
        }
    }
    let mut boat = Boat::test_hull();
    boat.pose.position.y = 4.64;
    boat.run(&Current, 120.0);
    assert!((boat.motion.linear - DVec3::new(1.5, 0.0, -0.5)).length() < 0.01, "{:?}", boat.motion);
}

#[test]
fn extreme_seas_and_starts_never_give_nans() {
    // 30 m waves close to folding.
    let wave = |amplitude: f64, heading_deg, fold: f64| Wave {
        amplitude,
        wavelength: 260.0,
        heading_deg,
        steepness: fold * 260.0 / TAU / amplitude,
        phase: 0.0,
    };
    let ocean = GerstnerOcean::new(SeaState {
        waves: vec![wave(20.0, 10.0, 0.6), wave(10.0, 100.0, 0.39)],
        ..Default::default()
    })
    .unwrap();
    for height in [-500.0, 0.0, 500.0] {
        for heel in [0.0, 90.0, 180.0] {
            let mut boat = Boat::test_hull();
            boat.pose = Pose {
                position: DVec3::new(1e5, height, -1e5),
                rotation: DQuat::from_rotation_z(f64::to_radians(heel)),
            };
            for _ in 0..60 {
                boat.run(&ocean, 1.0);
                let at = boat.pose.position;
                let water = ocean.sample(at.x, at.z, boat.time);
                assert!(
                    water.height.is_finite() && water.normal.is_finite() && water.velocity.is_finite(),
                    "{water:?}"
                );
                assert!(boat.is_finite(), "from height {height}, heel {heel}, after {} s", boat.time);
            }
        }
    }
}
