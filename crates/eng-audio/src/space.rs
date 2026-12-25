//! What stands between the listener and a sound.

use eng_core::*;
use eng_physics::{BodyId, PhysicsApi};

/// The surroundings as far as sound cares.
pub trait Space {
    /// Share of a sound at `source` that something blocks, 0 to 1. `makers` don't count.
    fn blocked(&self, listener: DVec3, source: DVec3, makers: &[BodyId]) -> f64;
    /// Share of the sky that something hides from `listener`, 0 to 1.
    fn covered(&self, listener: DVec3) -> f64;
}

/// Nothing in the way.
#[derive(Clone, Copy, Debug, Default)]
pub struct Open;

impl Space for Open {
    fn blocked(&self, _: DVec3, _: DVec3, _: &[BodyId]) -> f64 {
        0.0
    }
    fn covered(&self, _: DVec3) -> f64 {
        0.0
    }
}

/// Asks the physics world with rays.
pub struct Physical<'a, P> {
    pub world: &'a P,
    /// Never muffles anything: what the listener wears, holds or drives.
    pub ignore: &'a [BodyId],
}

/// Rays end this far before the sound, metres, because sounds start on the surface of things.
const SHORT: f64 = 0.05;
/// How far beside the straight line sound still finds its way round, metres.
const AROUND: f64 = 0.6;
/// Something higher up than this doesn't keep wind and rain away, metres.
const ROOF: f64 = 30.0;

impl<P: PhysicsApi> Physical<'_, P> {
    fn free(&self, from: DVec3, to: DVec3, ignore: &[BodyId]) -> bool {
        self.world.cast_ray(from, to, ignore).is_none()
    }
}

impl<P: PhysicsApi> Space for Physical<'_, P> {
    fn blocked(&self, listener: DVec3, source: DVec3, makers: &[BodyId]) -> f64 {
        let line = source - listener;
        let distance = line.length();
        if distance <= 2.0 * SHORT {
            return 0.0;
        }
        let ignore = [self.ignore, makers].concat();
        let ahead = line / distance;
        let end = source - ahead * SHORT;
        if self.free(listener, end, &ignore) {
            return 0.0;
        }
        // Ways round: by a point beside the middle, up, down, left and right. A post blocks few, a wall all of them.
        let side = ahead.any_orthonormal_vector();
        let other = ahead.cross(side);
        let middle = listener + line / 2.0;
        let reach = AROUND.max(distance / 8.0);
        let ways = [side, -side, other, -other].map(|way| middle + way * reach);
        let open = ways.iter().filter(|p| self.free(listener, **p, &ignore) && self.free(**p, end, &ignore)).count();
        (1.0 - open as f64 / ways.len() as f64).powi(2)
    }

    fn covered(&self, listener: DVec3) -> f64 {
        let up = [DVec3::Y, DVec3::new(1.0, 1.0, 0.0), DVec3::new(-1.0, 1.0, 0.0), DVec3::new(0.0, 1.0, 1.0)];
        let ways = up.into_iter().chain([DVec3::new(0.0, 1.0, -1.0)]);
        ways.filter(|way| !self.free(listener, listener + way.normalize() * ROOF, self.ignore)).count() as f64 / 5.0
    }
}
