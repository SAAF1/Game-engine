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
    assert!(most_tilt < 30.0 && highest < 5.0, "tilt {most_tilt}, heave {highest}");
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
    let ocean = GerstnerOcean::new(SeaState { waves: vec![wave(20.0, 10.0, 0.6), wave(10.0, 100.0, 0.39)] }).unwrap();
    for height in [-500.0, 0.0, 500.0] {
        for heel in [0.0, 90.0, 180.0] {
            let mut boat = Boat::test_hull();
            boat.pose = Pose {
                position: DVec3::new(1e5, height, -1e5),
                rotation: DQuat::from_rotation_z(f64::to_radians(heel)),
            };
            for _ in 0..60 {
                boat.run(&ocean, 1.0);
                assert!(boat.is_finite(), "from height {height}, heel {heel}, after {} s", boat.time);
            }
        }
    }
}
