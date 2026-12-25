use crate::{HullFloat, WaterSurface};
use eng_core::*;

/// Pure function: no physics engine needed, so it can be tested alone.
/// `mass` is the body's mass. `center_of_mass` is in world space, like `BodyState::center_of_mass`. Each force acts at the centre of the column's submerged part,
/// not at its bottom. Replaces the contents of `out`.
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
    let _ = (water, hull, mass, pose, center_of_mass, motion, t);
    out.clear();
    todo!("task O1")
}
