//! Not in the published crate: Jolt's state as bytes, to go on with in another process.

use std::mem::MaybeUninit;

use crate::PhysicsWorld;

impl PhysicsWorld {
    /// Jolt's saved stream of the whole physics system, as [`save_state`](Self::save_state) keeps
    /// it, without the characters. Not for worlds with vehicles.
    pub fn export_state(&self) -> Vec<u8> {
        let mut jolt = Vec::new();
        self.record_into(None, &mut jolt);
        // SAFETY: only a wheel's contact data may lack a defined value, and we have no vehicles.
        jolt.into_iter().map(|b: MaybeUninit<u8>| unsafe { b.assume_init() }).collect()
    }

    /// Restores a stream from [`export_state`](Self::export_state). False if Jolt couldn't read it.
    ///
    /// # Safety
    /// `jolt` is a complete stream of this version of Jolt, from a world whose bodies had the same ids
    /// and motion types as the bodies here. Jolt checks none of that.
    pub unsafe fn import_state(&mut self, jolt: &[u8]) -> bool {
        let jolt: Vec<_> = jolt.iter().map(|b| MaybeUninit::new(*b)).collect();
        // SAFETY: the caller's contract.
        unsafe { self.restore_jolt(&jolt) }
    }
}
