use crate::{FloatColumn, HullFloat, WaterSurface};
use eng_core::*;

/// Drag fades in over this share of a column, so a column touching the water isn't jerked.
pub(crate) const DRAG_FADE: f64 = 0.1;

/// Pure function: no physics engine needed, so it can be tested alone.
/// `mass` is the body's mass. `center_of_mass` is in world space, like `BodyState::center_of_mass`.
/// Each force acts at the centre of the column's submerged part, not at its bottom.
///
/// Waves push along the slope of their pressure, not only up, and less the deeper they reach: the Froude-Krylov
/// force of linear wave theory (Newman, Marine Hydrodynamics, 1977). The hull itself doesn't disturb the waves.
/// What floats like this rocks itself a little, because its lift is that of the beginning of the step. See "Known weak
/// spots" in `docs/LATER.md`.
/// Replaces the contents of `out`, with one force for each column that touches the water.
#[allow(clippy::too_many_arguments)]
pub fn buoyancy(
    water: &dyn WaterSurface,
    hull: &HullFloat,
    mass: f64,
    pose: &Pose,
    center_of_mass: DVec3,
    motion: &Motion,
    t: f64,
    out: &mut Vec<ForceAt>,
) {
    out.clear();
    let mass_share = mass / hull.columns.len() as f64;
    for column in &hull.columns {
        let bottom = pose.point_to_world(column.bottom);
        let top = pose.point_to_world(column.bottom + DVec3::Y * column.height);
        let at_bottom = water.sample(bottom.x, bottom.z, t);
        let at_top = water.sample(top.x, top.z, t);
        let (bottom_depth, top_depth) = (at_bottom.height - bottom.y, at_top.height - top.y);
        // Not-a-number would otherwise look like a dry column.
        debug_assert!(bottom_depth.is_finite() && top_depth.is_finite(), "the hull or the water has no valid position");
        let Some((from, to)) = wet_part(bottom_depth, top_depth) else { continue };

        let share = to - from;
        let middle = (from + to) / 2.0;
        let point = bottom.lerp(top, middle);
        let weight = WATER_DENSITY * GRAVITY * column.area * column.height * share;
        // How deep the ends of the wet part are. The upper one is at the surface, unless all of it is under water.
        let deep = bottom_depth.max(top_depth);
        let below = water.below(point.x, point.z, t, bottom_depth.min(top_depth).max(0.0), deep);

        let slip = motion.at(point, center_of_mass) - below.velocity;
        let (sideways, up) = (hull.drag_horizontal, hull.drag_vertical);
        let drag = -slip * DVec3::new(sideways, up, sideways) * mass_share * (share / DRAG_FADE).min(1.0);
        out.push(ForceAt { force: weight * (DVec3::Y - below.wave_pressure) + drag, point });
    }
}

/// Which part of a column is under water, as shares of its length from the bottom end.
/// Takes the depth of both ends, so a capsized hull works too.
pub(crate) fn wet_part(bottom_depth: f64, top_depth: f64) -> Option<(f64, f64)> {
    let crossing = || bottom_depth / (bottom_depth - top_depth);
    match (bottom_depth > 0.0, top_depth > 0.0) {
        (true, true) => Some((0.0, 1.0)),
        (true, false) => Some((0.0, crossing())),
        (false, true) => Some((crossing(), 1.0)),
        (false, false) => None,
    }
}

impl HullFloat {
    /// Evenly spaced columns that fill the box from `min` to `max`, in body space: `across` of them
    /// along x and `along` along z. More columns make rolling and pitching more exact.
    pub fn box_columns(min: DVec3, max: DVec3, across: usize, along: usize) -> Vec<FloatColumn> {
        let size = max - min;
        let (dx, dz) = (size.x / across as f64, size.z / along as f64);
        let bottom = |ix, iz| min + DVec3::new((ix as f64 + 0.5) * dx, 0.0, (iz as f64 + 0.5) * dz);
        (0..along)
            .flat_map(|iz| (0..across).map(move |ix| (ix, iz)))
            .map(|(ix, iz)| FloatColumn { bottom: bottom(ix, iz), height: size.y, area: dx * dz })
            .collect()
    }

    /// Body-space height of calm water when the upright hull carries `mass` at rest.
    /// `None` if the hull would sink, or if `mass` isn't positive.
    pub fn waterline(&self, mass: f64) -> Option<f64> {
        let wanted = mass / WATER_DENSITY;
        if wanted.is_nan() || wanted <= 0.0 {
            return None;
        }
        // Heights where the area being filled changes, from the keel upwards.
        let mut changes: Vec<(f64, f64)> =
            (self.columns.iter()).flat_map(|c| [(c.bottom.y, c.area), (c.bottom.y + c.height, -c.area)]).collect();
        changes.sort_by(|a, b| a.0.total_cmp(&b.0));

        let (mut area, mut volume) = (0.0, 0.0);
        for pair in changes.windows(2) {
            let (from, to) = (pair[0].0, pair[1].0);
            area += pair[0].1;
            let layer = area * (to - from);
            if layer > 0.0 && volume + layer >= wanted {
                return Some(from + (wanted - volume) / area);
            }
            volume += layer;
        }
        None
    }
}
