//! Where the sun stands, for any place and time of a planet like ours.

use eng_core::DVec3;

/// A day that goes by. -Z is north and +X is east.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunPath {
    /// Hours of the sun's own clock when the run starts: it stands highest at 12.
    pub hour: f64,
    /// Degrees north of the equator.
    pub latitude: f64,
    /// Of the year, from 1. Midsummer in the north is day 172.
    pub day_of_year: f64,
    /// How fast the day goes by. A real one takes 1/60, and 0 stops it.
    pub hours_per_minute: f64,
}

/// How much earth's axis leans, degrees.
const LEAN: f64 = 23.44;
/// How early the sky starts to turn past a sun that goes nearly overhead.
const EARLY: f64 = 0.6;

impl SunPath {
    pub fn hour_at(&self, time: f64) -> f64 {
        (self.hour + self.hours_per_minute * time / 60.0).rem_euclid(24.0)
    }

    /// The way to the sun. A full moon stands opposite.
    pub fn towards(&self, time: f64) -> DVec3 {
        let around = (self.hour_at(time) - 12.0) * std::f64::consts::PI / 12.0;
        let (sin, cos) = self.latitude.to_radians().sin_cos();
        let (north, flat) = self.north().sin_cos();
        DVec3::new(
            -flat * around.sin(),
            sin * north + cos * flat * around.cos(),
            // North is -Z.
            sin * flat * around.cos() - cos * north,
        )
    }

    /// Which way a sky with its sun straight ahead has to face, as a level direction. It is the sun's own, but where the
    /// sun goes nearly overhead that would swing round within minutes, and clouds with it. There it starts early.
    pub fn sky_towards(&self, time: f64) -> DVec3 {
        let sun = self.towards(time);
        // How far from overhead it is at noon, and on which side. At night the same for the moon opposite.
        let off = self.latitude.to_radians() - self.north() * sun.y.signum();
        let side = if off < 0.0 { -1.0 } else { 1.0 };
        let early = EARLY * (1.0 - 2.0 * off.sin().abs()).max(0.0);
        DVec3::new(sun.x, 0.0, sun.z + side * early * sun.y).normalize_or(DVec3::NEG_Z)
    }

    /// Around what sun and stars go: the north end of the planet's axis. It is below the horizon in the south.
    pub fn pole(&self) -> DVec3 {
        let (sin, cos) = self.latitude.to_radians().sin_cos();
        DVec3::new(0.0, sin, -cos)
    }

    /// How far north of the equator it stands overhead, radians.
    fn north(&self) -> f64 {
        LEAN.to_radians() * ((self.day_of_year - 80.0) * std::f64::consts::TAU / 365.25).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: f64, latitude: f64, day_of_year: f64) -> SunPath {
        SunPath { hour, latitude, day_of_year, hours_per_minute: 1.0 }
    }

    #[test]
    fn rises_in_the_east_and_stands_in_the_south_at_noon() {
        let spring = |hour| at(hour, 50.0, 80.0).towards(0.0);
        assert!(spring(6.0).distance(DVec3::X) < 1e-6 && spring(18.0).distance(DVec3::NEG_X) < 1e-6);
        let noon = spring(12.0);
        assert!((noon.y.asin().to_degrees() - 40.0).abs() < 1e-6 && noon.z > 0.7);
        assert!((at(12.0, 50.0, 172.0).towards(0.0).y.asin().to_degrees() - 63.44).abs() < 0.05);
        // Midsummer night in the far north, and noon south of the equator.
        assert!(at(0.0, 70.0, 172.0).towards(0.0).y > 0.0);
        assert!(at(12.0, -40.0, 80.0).towards(0.0).z < -0.6);
        assert!((spring(9.5).length() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn time_goes_by() {
        let day = at(22.0, 50.0, 80.0);
        assert_eq!(day.hour_at(180.0), 1.0);
        assert_eq!(day.towards(0.0), day.towards(24.0 * 60.0));
    }

    #[test]
    fn a_sky_never_swings_round() {
        for latitude in [0.0, 5.0, 20.0, 23.0, 24.0, 35.0, 60.0, -15.0, -45.0] {
            for day in [1.0, 80.0, 172.0] {
                let path = at(0.0, latitude, day);
                let mut fastest: f64 = 0.0;
                for minute in 0..24 * 60 {
                    let (a, b) = (path.sky_towards(minute as f64), path.sky_towards(minute as f64 + 1.0));
                    fastest = fastest.max(a.angle_between(b).to_degrees());
                }
                // One of these minutes is an hour.
                assert!(fastest < 45.0, "{fastest} degrees an hour at {latitude} on day {day}");
            }
        }
        // It is the sun's own direction while it is low.
        let evening = at(18.0, 10.0, 80.0);
        assert!(evening.sky_towards(0.0).angle_between(evening.towards(0.0)) < 0.01);
    }
}
