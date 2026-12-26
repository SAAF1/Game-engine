//! Cameras that move along a path.

use crate::*;

impl Camera {
    /// Where the camera is at `time`. It passes smoothly through every point of its path, and waits at the ends.
    /// A time that isn't a number counts as the start.
    pub fn view(&self, time: f64) -> CameraKey {
        let time = if time.is_nan() { 0.0 } else { time };
        let still = CameraKey { at: time, position: self.position, look_at: self.look_at, fov_deg: self.fov_deg };
        let (Some(first), Some(last)) = (self.path.first(), self.path.last()) else { return still };
        if time <= first.at {
            return CameraKey { at: time, ..*first };
        }
        if time >= last.at {
            return CameraKey { at: time, ..*last };
        }
        let next = self.path.partition_point(|key| key.at <= time);
        let (a, b) = (&self.path[next - 1], &self.path[next]);
        let length = b.at - a.at;
        let share = (time - a.at) / length;
        let (s2, s3) = (share * share, share * share * share);
        // A cubic through both points, with the speed at each taken from the points on either side of it.
        let blend = |value: fn(&CameraKey) -> DVec3| {
            let speed = |i: usize| match (i.checked_sub(1).map(|i| &self.path[i]), self.path.get(i + 1)) {
                (Some(before), Some(after)) => (value(after) - value(before)) / (after.at - before.at),
                // It starts and stops gently.
                _ => DVec3::ZERO,
            };
            value(a) * (2.0 * s3 - 3.0 * s2 + 1.0)
                + value(b) * (3.0 * s2 - 2.0 * s3)
                + speed(next - 1) * length * (s3 - 2.0 * s2 + share)
                + speed(next) * length * (s3 - s2)
        };
        CameraKey {
            at: time,
            position: blend(|key| key.position),
            look_at: blend(|key| key.look_at),
            // Plain, because a cubic could overshoot to an impossible lens.
            fov_deg: a.fov_deg + (b.fov_deg - a.fov_deg) * (3.0 * s2 - 2.0 * s3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(path: Vec<CameraKey>) -> Camera {
        let (position, look_at) = (DVec3::X, DVec3::ZERO);
        Camera { name: "test".into(), follow: Follow::World, position, look_at, fov_deg: 50.0, path }
    }

    fn key(at: f64, x: f64, fov_deg: f64) -> CameraKey {
        CameraKey { at, position: DVec3::new(x, 2.0, 0.0), look_at: DVec3::new(x, 0.0, -9.0), fov_deg }
    }

    #[test]
    fn without_a_path_it_stands_still() {
        let view = camera(Vec::new()).view(7.0);
        assert_eq!((view.position, view.look_at, view.fov_deg), (DVec3::X, DVec3::ZERO, 50.0));
    }

    #[test]
    fn it_passes_through_every_point_without_jerks() {
        let keys = [key(1.0, 0.0, 60.0), key(3.0, 10.0, 40.0), key(4.0, 12.0, 40.0), key(8.0, -5.0, 20.0)];
        let camera = camera(keys.into());
        for key in keys {
            let view = camera.view(key.at);
            assert!((view.position - key.position).length() < 1e-9 && (view.fov_deg - key.fov_deg).abs() < 1e-9);
        }
        assert_eq!((camera.view(0.0).position, camera.view(99.0).position), (keys[0].position, keys[3].position));
        // No jump in speed anywhere, also not at the points: the steps in metres change by little each time.
        let step = |i: u32| camera.view(f64::from(i + 1) * 0.01).position - camera.view(f64::from(i) * 0.01).position;
        for i in 0..900 {
            assert!((step(i + 1) - step(i)).length() < 0.01, "at {i}/100 s");
        }
    }

    #[test]
    fn no_time_at_all_is_the_start() {
        let key = |at: f64| CameraKey { at, position: DVec3::X * at, look_at: DVec3::Y, fov_deg: 50.0 };
        let mut camera = Camera {
            name: "film".into(),
            follow: Follow::World,
            position: DVec3::Z,
            look_at: DVec3::Y,
            fov_deg: 50.0,
            path: vec![key(1.0), key(2.0)],
        };
        assert_eq!(camera.view(f64::NAN).position, DVec3::X);
        assert_eq!(camera.view(f64::INFINITY).position, DVec3::X * 2.0);
        camera.path.clear();
        assert!(camera.view(f64::NAN).at == 0.0 && camera.view(f64::NAN).position == DVec3::Z);
    }
}
