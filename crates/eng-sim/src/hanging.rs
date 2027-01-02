//! The curve that a rope hangs in between its two ends.

use eng_core::DVec3;

/// Points along a rope of this length that hangs from zero to `to`. Straight if it is tight.
pub fn curve(to: DVec3, length: f64, pieces: usize) -> Vec<DVec3> {
    let flat = DVec3::new(to.x, 0.0, to.z);
    let wide = flat.length();
    // How long it would be if both ends were equally high, squared.
    let level = (length - to.y) * (length + to.y);
    if length <= to.length() || level <= wide * wide {
        return (0..=pieces).map(|i| to * (i as f64 / pieces as f64)).collect();
    }
    if wide < 1e-6 * length {
        // The formula below would divide by zero. It goes straight down and up again.
        let lowest = 0.5 * (length - to.y);
        let up = |s: f64| (s - lowest).abs() - lowest;
        return along(length, lowest, pieces).map(|s| flat * (s / length) + DVec3::Y * up(s)).collect();
    }
    // It is `size * cosh(x / size)`. The ends are `half` to both sides of `middle`, counted in sizes.
    let half = half_width(level.sqrt() / wide);
    let size = wide / (2.0 * half);
    let first = ((to.y / length).atanh() - half).sinh();
    let place = |s: f64| {
        let here = first + s / size;
        let aside = size * (here.asinh() - first.asinh());
        // The difference of two heights above the lowest place, written so that it is also exact for one nearly tight.
        let up = s * (here + first) / (here.hypot(1.0) + first.hypot(1.0));
        flat * (aside / wide) + DVec3::Y * up
    };
    along(length, -first * size, pieces).map(place).collect()
}

/// Evenly spread, but one of them is the lowest place, so that a sharp bend there isn't cut off.
fn along(length: f64, lowest: f64, pieces: usize) -> impl Iterator<Item = f64> {
    let piece = length / pieces as f64;
    let nearest = (lowest / piece).round();
    (0..=pieces).map(move |i| if i > 0 && i < pieces && i as f64 == nearest { lowest } else { i as f64 * piece })
}

/// The `x` for which `sinh(x) / x` is this ratio above 1.
fn half_width(ratio: f64) -> f64 {
    // Both guesses are too big, and from there Newton's way never goes past it.
    let guess = (6.0 * (ratio - 1.0)).sqrt();
    let mut x = if ratio < 3.0 { guess } else { guess.min(2.0 * (2.0 * ratio).ln()) };
    for _ in 0..50 {
        let next = x - (x.sinh() - ratio * x) / (x.cosh() - ratio);
        if next.is_nan() || next >= x {
            break;
        }
        x = next;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIECES: usize = 32;

    fn long(points: &[DVec3]) -> f64 {
        points.windows(2).map(|two| two[0].distance(two[1])).sum()
    }

    /// How high a rope hangs `x` metres along the ground, worked out another way than [`curve`] does: the
    /// pull along the ground is searched for by halving, and then its height is read off the known formula.
    fn exact(to: DVec3, length: f64, x: f64) -> f64 {
        let wide = DVec3::new(to.x, 0.0, to.z).length();
        let level = (length * length - to.y * to.y).sqrt();
        let (mut low, mut high) = (1e-3 * wide, 1e6 * wide);
        for _ in 0..200 {
            let size = 0.5 * (low + high);
            if 2.0 * size * (wide / (2.0 * size)).sinh() > level { low = size } else { high = size }
        }
        let size = low;
        let lowest = 0.5 * wide - size * (to.y / level).asinh();
        size * (((x - lowest) / size).cosh() - (lowest / size).cosh())
    }

    #[test]
    fn it_hangs_like_a_rope() {
        for steep in [0.0_f64, 45.0, -45.0, 80.0] {
            for spare in [1.0001, 1.02, 1.5, 3.0] {
                let (sin, cos) = steep.to_radians().sin_cos();
                let to = DVec3::new(cos * 0.6, sin, cos * 0.8) * 5.0;
                let length = 5.0 * spare;
                let points = curve(to, length, PIECES);
                let what = format!("at {steep} degrees, {spare} times as long as it must be");
                assert!(points.iter().all(|p| p.is_finite()), "{what}: {points:?}");
                assert!(points[0].length() < 1e-9 && points[PIECES].distance(to) < 1e-6, "{what}: {points:?}");
                assert!((long(&points) / length - 1.0).abs() < 0.01, "{what}: {} m long", long(&points));
                for p in &points {
                    let height = exact(to, length, DVec3::new(p.x, 0.0, p.z).length());
                    assert!((p.y - height).abs() < 0.02 * length, "{what}: {} instead of {height}", p.y);
                }
            }
        }
    }

    #[test]
    fn one_place_above_the_other() {
        for aside in [0.0, 1e-12, 1e-7, 1e-5, 1e-3] {
            for height in [2.0, 0.0, -2.0] {
                let to = DVec3::new(aside, height, 0.0);
                let points = curve(to, 4.0, PIECES);
                assert!(points.iter().all(|p| p.is_finite()), "{points:?}");
                assert!(points[PIECES].distance(to) < 1e-6);
                let lowest = points.iter().map(|p| p.y).fold(f64::MAX, f64::min);
                assert!((lowest + 0.5 * (4.0 - height)).abs() < 0.01, "{aside} m aside and {height} m up: {lowest}");
            }
        }
    }

    #[test]
    fn a_tight_one_is_straight() {
        for to in
            [DVec3::new(3.0, 0.0, 4.0), DVec3::new(3.0, 3.0, 0.0), DVec3::Y * 5.0, DVec3::NEG_Y * 5.0, DVec3::ZERO]
        {
            // As long as the way, too short because it is stretched, and as much too long as rounding makes it.
            for length in [to.length(), 0.97 * to.length(), to.length() * (1.0 + 1e-9)] {
                for (i, p) in curve(to, length, PIECES).iter().enumerate() {
                    let straight = to * (i as f64 / PIECES as f64);
                    assert!(p.distance(straight) < 1e-3, "{to} with {length} m: {p} instead of {straight}");
                }
            }
        }
    }
}
