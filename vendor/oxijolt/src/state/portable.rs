//! Not in the published crate: Jolt's state as bytes, to go on with in another process.

use std::mem::MaybeUninit;

use crate::PhysicsWorld;

impl PhysicsWorld {
    /// Jolt's saved stream of the whole physics system, as [`save_state`](Self::save_state) keeps
    /// it, without the characters, and the bodies whose kept contacts the next step throws away.
    ///
    /// # Safety
    /// The world has no vehicles: Jolt leaves some bytes of a wheel's contact unset.
    pub unsafe fn export_state(&self) -> (Vec<u8>, Vec<u32>) {
        let mut jolt = Vec::new();
        self.record_into(None, &mut jolt);
        // SAFETY: only a wheel's contact data may lack a defined value, and the caller has no vehicles.
        let jolt = jolt.into_iter().map(|b: MaybeUninit<u8>| unsafe { b.assume_init() }).collect();
        (jolt, self.pending_cache_invalidations.iter().copied().collect())
    }

    /// Restores what [`export_state`](Self::export_state) gave. False if Jolt couldn't read it.
    ///
    /// # Safety
    /// `jolt` is a complete stream of this version of Jolt, from a world whose bodies had the same ids
    /// and motion types as the bodies here, and `invalidated` are ids of bodies here. Jolt checks none
    /// of that.
    pub unsafe fn import_state(&mut self, jolt: &[u8], invalidated: &[u32]) -> bool {
        let jolt: Vec<_> = jolt.iter().map(|b| MaybeUninit::new(*b)).collect();
        // SAFETY: the caller's contract.
        let restored = unsafe { self.restore_jolt(&jolt) };
        self.pending_cache_invalidations = invalidated.iter().copied().collect();
        restored
    }
}
