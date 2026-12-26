//! Ships as they moved before waves also pushed them sideways. Waves here only lift, which pitches and rolls a deck
//! in ways the right forces don't. That deck is a good test for crates and people, so its scenes stay as they were.

use eng_core::*;
use eng_ocean::{GerstnerOcean, HullFloat, WaterSurface};
use eng_sim::{Sim, SimError};
use std::path::Path;

pub fn load(scene: &Path) -> Result<Sim, SimError> {
    Sim::with(scene, Default::default(), |sea| Ok(Box::new(GerstnerOcean::new(sea)?)), buoyancy)
}

/// Drag fades in over this share of a column, so a column touching the water isn't jerked.
const DRAG_FADE: f64 = 0.1;

/// `eng_ocean::buoyancy` as it was: lift by the depth of the water, and drag. Copied, so that it never changes.
#[allow(clippy::too_many_arguments)]
fn buoyancy(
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
        let lift = WATER_DENSITY * GRAVITY * column.area * column.height * share;

        let water_velocity = at_bottom.velocity.lerp(at_top.velocity, middle);
        let slip = motion.at(point, center_of_mass) - water_velocity;
        let (sideways, up) = (hull.drag_horizontal, hull.drag_vertical);
        let drag = -slip * DVec3::new(sideways, up, sideways) * mass_share * (share / DRAG_FADE).min(1.0);
        out.push(ForceAt { force: DVec3::Y * lift + drag, point });
    }
}

/// Which part of a column is under water, as shares of its length from the bottom end.
/// Takes the depth of both ends, so a capsized hull works too.
fn wet_part(bottom_depth: f64, top_depth: f64) -> Option<(f64, f64)> {
    let crossing = || bottom_depth / (bottom_depth - top_depth);
    match (bottom_depth > 0.0, top_depth > 0.0) {
        (true, true) => Some((0.0, 1.0)),
        (true, false) => Some((0.0, crossing())),
        (false, true) => Some((crossing(), 1.0)),
        (false, false) => None,
    }
}
