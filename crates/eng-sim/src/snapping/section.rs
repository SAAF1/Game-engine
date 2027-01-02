//! What a long piece looks like where it is cut across. A round or a hollow stick bends more easily than a box of the same
//! size, and nobody has to say so: it follows from its solids.

use super::{outline, reaches};
use crate::letting_go::Section;
use eng_core::{DVec3, Pose};
use eng_physics::Shape;

/// So many strips a section is measured in.
const STRIPS: u32 = 64;

/// How much of a full box a section has, each as a share of what that box has: of its area, of how much it resists being
/// bent, and of how far it is from its middle to where it is bent the most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fill {
    pub area: f64,
    pub stiff: f64,
    pub half: f64,
}

impl Fill {
    pub const BOX: Self = Self { area: 1.0, stiff: 1.0, half: 1.0 };

    /// The section itself, by the size of the box. It bends over the second.
    pub fn section(self, wide: f64, thick: f64) -> Section {
        let full = Section::Flat(wide, thick);
        if self == Self::BOX {
            return full;
        }
        Section::Other {
            area: full.area() * self.area,
            stiff: full.stiff() * self.stiff,
            half: full.half() * self.half,
        }
    }
}

/// What a solid is where the plane cuts it.
enum Cut<'a> {
    /// Its corners in the plane.
    Edged(Vec<(f64, f64)>),
    /// A pipe along its own Y from minus this to this, its radius, and whether it has a half ball at each end.
    Round(&'a Pose, f64, f64, bool),
}

/// For a bend along each of the two axes square to a piece, in the middle of its length. Solids may overlap: nothing counts
/// twice.
pub(super) fn fills(piece: &eng_assets::Piece, axes: &[DVec3; 3], low: &[f64; 3], size: &[f64; 3]) -> [Fill; 2] {
    let at = low[0] + size[0] / 2.0;
    let cuts: Vec<_> = piece
        .solid
        .iter()
        .filter(|(pose, shape)| {
            let (low, high) = reaches(pose, shape, axes[0]);
            low < at && high > at
        })
        .map(|(pose, shape)| match shape {
            Shape::Sphere { radius } => Cut::Round(pose, 0.0, f64::from(*radius), true),
            Shape::Capsule { half_height, radius } => Cut::Round(pose, (*half_height).into(), (*radius).into(), true),
            Shape::Cylinder { half_height, radius } => Cut::Round(pose, (*half_height).into(), (*radius).into(), false),
            _ => {
                let own = axes.map(|axis| pose.rotation.inverse() * axis);
                let from = [0, 1, 2].map(|i| axes[i].dot(pose.position));
                let corners = outline(shape, own, at - from[0]);
                Cut::Edged(corners.into_iter().map(|(x, y)| (x + from[1], y + from[2])).collect())
            }
        })
        .collect();
    [1, 2].map(|i| fill(&cuts, axes, at, i, low, size))
}

/// For a bend along axis `i`.
fn fill(cuts: &[Cut], axes: &[DVec3; 3], at: f64, i: usize, low: &[f64; 3], size: &[f64; 3]) -> Fill {
    let (across, strip) = (3 - i, size[i] / f64::from(STRIPS));
    let (mut area, mut first, mut second) = (0.0, 0.0, 0.0);
    let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut spans: Vec<(f64, f64)> = Vec::with_capacity(cuts.len());
    for number in 0..STRIPS {
        // From the middle of the box.
        let height = (f64::from(number) + 0.5) * strip - size[i] / 2.0;
        let level = low[i] + size[i] / 2.0 + height;
        spans.clear();
        spans.extend(cuts.iter().filter_map(|cut| match cut {
            Cut::Edged(corners) => between(corners, i == 2, level),
            Cut::Round(pose, up, radius, balls) => {
                let from = axes[0] * at + axes[i] * level + axes[across] * low[across] - pose.position;
                let own = |way: DVec3| pose.rotation.inverse() * way;
                round(own(from), own(axes[across]), *up, *radius, *balls)
            }
        }));
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut wide, mut end) = (0.0, f64::NEG_INFINITY);
        for (from, to) in &spans {
            wide += (to - from.max(end)).max(0.0);
            end = end.max(*to);
        }
        if wide > 0.0 {
            area += wide * strip;
            first += wide * strip * height;
            second += wide * strip * (height * height + strip * strip / 12.0);
            (least, most) = (least.min(height - strip / 2.0), most.max(height + strip / 2.0));
        }
    }
    let middle = first / area;
    let full = Section::Flat(size[across], size[i]);
    let fill = Fill {
        area: area / full.area(),
        stiff: (second - first * middle) / full.stiff(),
        half: (most - middle).max(middle - least) / full.half(),
    };
    let numbers = [fill.area, fill.stiff, fill.half];
    // A box stays a box to the last digit. Where there is nothing in the middle, the box has to do.
    let is_box = numbers.iter().all(|number| (number - 1.0).abs() < 1e-5);
    if is_box || !numbers.iter().all(|number| number.is_finite() && *number > 0.0) { Fill::BOX } else { fill }
}

/// From where to where a line goes through an outline. `second` if it lies at `level` on the second of its axes, or else on
/// the first.
fn between(corners: &[(f64, f64)], second: bool, level: f64) -> Option<(f64, f64)> {
    let turned = |corner: &(f64, f64)| if second { (corner.1, corner.0) } else { *corner };
    let next = corners.iter().cycle().skip(1);
    let meets = corners.iter().zip(next).filter_map(|(a, b)| {
        let ((a, from), (b, to)) = (turned(a), turned(b));
        ((a <= level) != (b <= level)).then(|| from + (to - from) * (level - a) / (b - a))
    });
    meets.fold(None, |all: Option<(f64, f64)>, one| {
        Some(all.map_or((one, one), |(low, high)| (low.min(one), high.max(one))))
    })
}

/// The same for a cylinder along y, with `balls` a capsule, or a ball if `up` is 0. All as seen from it, and `way` has
/// length 1.
fn round(from: DVec3, way: DVec3, up: f64, radius: f64, balls: bool) -> Option<(f64, f64)> {
    let ball = |middle: f64| {
        let from = from - DVec3::Y * middle;
        let (near, rest) = (from.dot(way), from.length_squared() - radius * radius);
        let root = near * near - rest;
        (root > 0.0).then(|| (-near - root.sqrt(), -near + root.sqrt()))
    };
    // Between the two balls it is a pipe: the line is in that for a while, and between its ends for a while.
    let pipe = || {
        let (flat, go) = (DVec3::new(from.x, 0.0, from.z), DVec3::new(way.x, 0.0, way.z));
        let (size, near) = (go.length_squared(), flat.dot(go));
        let rest = flat.length_squared() - radius * radius;
        let (low, high) = if size < 1e-12 {
            (rest < 0.0).then_some((f64::NEG_INFINITY, f64::INFINITY))?
        } else {
            let root = near * near - size * rest;
            (root > 0.0).then(|| ((-near - root.sqrt()) / size, (-near + root.sqrt()) / size))?
        };
        let (begin, end) = if way.y.abs() < 1e-9 {
            (from.y.abs() <= up).then_some((f64::NEG_INFINITY, f64::INFINITY))?
        } else {
            let (a, b) = ((-up - from.y) / way.y, (up - from.y) / way.y);
            (a.min(b), a.max(b))
        };
        let (low, high) = (low.max(begin), high.min(end));
        (low < high).then_some((low, high))
    };
    let ball = |middle| balls.then(|| ball(middle)).flatten();
    let all = [ball(-up), ball(up), pipe()].into_iter().flatten();
    all.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapping::Stick;
    use eng_core::DQuat;
    use eng_physics::Shape;
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    fn stick(solid: Vec<(Pose, Shape)>) -> Stick {
        let (name, of, grain) = ("stick".into(), "oak".into(), Some(DVec3::X));
        Stick::of(&eng_assets::Piece { name, of, solid, grain })
    }

    fn close(got: f64, wanted: f64) {
        assert!((got / wanted - 1.0).abs() < 0.005, "{got} isn't {wanted}");
    }

    #[test]
    fn a_box_stays_a_box() {
        let half = eng_core::DVec3::new(1.0, 0.03, 0.05).as_vec3();
        assert_eq!(stick(vec![(Pose::default(), Shape::Box { half })]).fills, [Fill::BOX; 2]);
        // Two that overlap are still no more than one.
        let beside = |x| (Pose { position: DVec3::X * x, ..Default::default() }, Shape::Box { half });
        assert_eq!(stick(vec![beside(0.0), beside(0.4)]).fills, [Fill::BOX; 2]);
    }

    /// By the book: pi d^4 / 64 for what is round, and b h^3 / 36 for a wedge, from a third of its height.
    #[test]
    fn what_is_round_or_a_wedge_is_as_the_book_says() {
        let lies = Pose { rotation: DQuat::from_rotation_z(FRAC_PI_2), ..Default::default() };
        let (half_height, radius) = (1.0, 0.02);
        for pole in [Shape::Capsule { half_height, radius }, Shape::Cylinder { half_height, radius }] {
            for fill in stick(vec![(lies, pole)]).fills {
                close(fill.area, PI / 4.0);
                close(fill.stiff, 12.0 * PI / 64.0);
                close(fill.half, 1.0);
            }
        }
        let ends = [-1.0, 1.0].into_iter();
        let points = ends.flat_map(|x| [[x, 0.0, -0.05], [x, 0.0, 0.05], [x, 0.06, 0.0]].map(Into::into)).collect();
        let wedge = stick(vec![(Pose::default(), Shape::Hull { points })]);
        let up = if wedge.axes[1].y.abs() > 0.5 { 0 } else { 1 };
        close(wedge.fills[up].area, 0.5);
        close(wedge.fills[up].stiff, 12.0 / 36.0);
        close(wedge.fills[up].half, 4.0 / 3.0);
        close(wedge.fills[1 - up].stiff, 12.0 / 48.0);
    }

    /// Staves in a ring. Compared with a real tube: pi (D^4 - d^4) / 64.
    #[test]
    fn a_hollow_one_is_a_tube() {
        let (staves, out, wall) = (24, 0.05, 0.006);
        let wide = (out * (PI / f64::from(staves)).tan()) as f32;
        let ring = (0..staves).map(|i| {
            let rotation = DQuat::from_rotation_x(TAU * f64::from(i) / f64::from(staves));
            let position = rotation * DVec3::Y * (out - wall / 2.0);
            let half = [1.0, wall as f32 / 2.0, wide].into();
            (Pose { position, rotation }, Shape::Box { half })
        });
        let tube = stick(ring.collect());
        let size = tube.size[1];
        for fill in tube.fills {
            let inside = out - wall;
            assert!(
                (fill.stiff * size.powi(4) / 12.0 / (PI / 4.0 * (out.powi(4) - inside.powi(4))) - 1.0).abs() < 0.04
            );
            assert!((fill.area * size * size / (PI * (out * out - inside * inside)) - 1.0).abs() < 0.03);
        }
    }
}
