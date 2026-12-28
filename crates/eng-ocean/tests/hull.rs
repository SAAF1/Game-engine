//! `hull_water` on box hulls from a small boat to a big ship, with a tiny rigid-body integrator.

use eng_core::*;
use eng_ocean::*;

struct Hull {
    float: HullFloat,
    mass: f64,
    /// Body space. The origin is in the middle of the bottom.
    center: DVec3,
    /// Body space, about the centre of mass.
    inertia: DVec3,
    pose: Pose,
    motion: Motion,
    time: f64,
}

impl Hull {
    /// `center` is how far up from the bottom the centre of mass is. She starts at her waterline.
    fn new(size: DVec3, mass: f64, center: f64) -> Self {
        let half = DVec3::new(size.x / 2.0, 0.0, size.z / 2.0);
        let columns = HullFloat::box_columns(-half, half.with_y(size.y), 6, 12);
        let slices = Some(Slices { bow: -half.z, stern: half.z, count: 12 });
        let float = HullFloat { columns, drag_vertical: 0.0, drag_horizontal: 0.0, slices };
        let s = size * size;
        let pose = Pose { position: DVec3::Y * -float.waterline(mass).unwrap(), rotation: DQuat::IDENTITY };
        Self {
            float,
            mass,
            center: DVec3::Y * center,
            inertia: DVec3::new(s.y + s.z, s.x + s.z, s.x + s.y) * mass / 12.0,
            pose,
            motion: Motion::default(),
            time: 0.0,
        }
    }

    fn boat() -> Self {
        Self::new(DVec3::new(1.7, 0.9, 5.0), 600.0, 0.4)
    }

    fn big() -> Self {
        Self::new(DVec3::new(14.0, 9.0, 56.0), 3.5e6, 4.0)
    }

    fn forces(&self, water: &dyn WaterSurface) -> Vec<ForceAt> {
        let (pose, center) = (self.pose, self.pose.point_to_world(self.center));
        let mut forces = Vec::new();
        buoyancy(water, &self.float, self.mass, &pose, center, &self.motion, self.time, &mut forces);
        let turn = DMat3::from_quat(pose.rotation);
        let body = Afloat {
            mass: self.mass,
            inverse_inertia: turn * DMat3::from_diagonal(1.0 / self.inertia) * turn.transpose(),
            pose,
            center_of_mass: center,
            motion: self.motion,
        };
        hull_water(water, &self.float, &body, self.time, &mut forces);
        forces
    }

    fn step(&mut self, water: &dyn WaterSurface) {
        let center = self.pose.point_to_world(self.center);
        let forces = self.forces(water);
        let force = forces.iter().map(|f| f.force).sum::<DVec3>() - DVec3::Y * GRAVITY * self.mass;
        let torque: DVec3 = forces.iter().map(|f| (f.point - center).cross(f.force)).sum();
        self.motion.linear += force / self.mass * DT;
        let rotation = self.pose.rotation;
        self.motion.angular += rotation * ((rotation.inverse() * torque) / self.inertia) * DT;
        self.pose.rotation = (DQuat::from_scaled_axis(self.motion.angular * DT) * rotation).normalize();
        self.pose.position = center + self.motion.linear * DT - self.pose.rotation * self.center;
        self.time += DT;
    }

    fn run(&mut self, water: &dyn WaterSurface, seconds: f64) {
        (0..(seconds / DT) as usize).for_each(|_| self.step(water));
    }

    fn tilt_deg(&self) -> f64 {
        (self.pose.rotation * DVec3::Y).angle_between(DVec3::Y).to_degrees()
    }
}

#[test]
fn at_rest_or_without_slices_it_adds_nothing_that_pushes() {
    let mut hull = Hull::big();
    let lift: f64 = hull.forces(&FlatWater::default()).iter().map(|f| f.force.y).sum();
    assert!((lift / (hull.mass * GRAVITY) - 1.0).abs() < 1e-9, "she floats at rest, but {lift} N lift her");
    hull.motion.linear = DVec3::new(1.0, 2.0, 3.0);
    hull.float.slices = None;
    assert_eq!(hull.forces(&FlatWater::default()).len(), hull.float.columns.len());
}

/// Whatever way she moves, the water may only take from what she has: thrown about hard, she calms down.
#[test]
fn every_size_calms_down_from_a_hard_throw() {
    for mut hull in [Hull::boat(), Hull::big()] {
        let line = hull.pose.position.y;
        // As hard for her size: 4 m/s aside and 8 m/s ahead for the ship. Three times that trips her over, rightly.
        let speed = 4.0 * (hull.mass / 3.5e6).powf(1.0 / 6.0);
        hull.pose.rotation = DQuat::from_rotation_x(0.15) * DQuat::from_rotation_z(0.3);
        hull.motion = Motion { linear: DVec3::new(speed, -speed, 2.0 * speed), angular: DVec3::new(0.2, 0.5, 0.3) };
        for _ in 0..(300.0 / DT) as usize {
            hull.step(&FlatWater::default());
            assert!(hull.motion.linear.length() < 5.0 * speed, "{:.0} kg: {:?}", hull.mass, hull.motion);
        }
        let (off, tilt) = ((hull.pose.position.y - line).abs(), hull.tilt_deg());
        println!("{:.0} kg: {:.4} m off, {tilt:.2} degrees, {:?}", hull.mass, off, hull.motion);
        assert!(off < 0.02 && tilt < 1.5, "{:.0} kg: {off} m off her line, tilted {tilt} degrees", hull.mass);
    }
}

/// A fast start into a rough sea, for the boat as well: nothing blows up.
#[test]
fn every_size_stays_whole_in_a_rough_sea() {
    let sea = SeaState::from_ron(include_str!("../../../scenarios/m1.sea.ron")).unwrap();
    let ocean = GerstnerOcean::new(sea).unwrap();
    for mut hull in [Hull::boat(), Hull::big()] {
        hull.motion.linear = DVec3::new(0.0, 0.0, -6.0);
        for _ in 0..(300.0 / DT) as usize {
            hull.step(&ocean);
            let (way, turning) = (hull.motion.linear.length(), hull.motion.angular.length());
            assert!(way < 12.0 && turning < 5.0, "{:.0} kg at {:.1} s: {:?}", hull.mass, hull.time, hull.motion);
        }
    }
}

/// The grip is on her side, not on her bow: the same push moves her far more ahead than aside.
#[test]
fn she_goes_ahead_and_not_aside() {
    let way = |direction: DVec3| {
        let mut hull = Hull::big();
        hull.motion.linear = direction * 4.0;
        hull.run(&FlatWater::default(), 60.0);
        hull.motion.linear.dot(direction)
    };
    let (ahead, aside) = (way(DVec3::NEG_Z), way(DVec3::X));
    println!("60 s after 4 m/s: {ahead:.2} m/s ahead, {aside:.2} m/s aside");
    assert!(ahead > 3.0 * aside && aside > 0.0, "{ahead} ahead, {aside} aside");
}

/// Nothing here holds a ship up: too high a centre of mass turns her over, and there she stays.
#[test]
fn a_top_heavy_ship_capsizes_and_stays_over() {
    let mut hull = Hull::new(DVec3::new(14.0, 9.0, 56.0), 3.5e6, 7.5);
    hull.pose.rotation = DQuat::from_rotation_z(0.02);
    let mut most = 0.0_f64;
    for _ in 0..(240.0 / DT) as usize {
        hull.step(&FlatWater::default());
        most = most.max(hull.tilt_deg());
    }
    println!("tilted {most:.0} degrees at most and {:.0} at the end", hull.tilt_deg());
    assert!(hull.tilt_deg() > 80.0, "she came back to {} degrees", hull.tilt_deg());
}
