# A render thread stops with "attempt to add with overflow"

- **From:** L7. **To:** whoever next sees it
- **Seen once:** in a full run of the water tests on 2026-12-25 (Linux, software rendering), between `the_mirror_is_no_second_camera` and the hull tests. Not in the four full runs since.
- **The log:** `thread 'Render thread' panicked at /rustc/.../library/core/src/num/mod.rs:1286:5: attempt to add with overflow`. There was no backtrace.
- **Likely cause, not proven:** `bevy_pbr` 0.20.1, `src/cluster/gpu.rs` lines 398 to 425, calls `next_power_of_two()` on two counts read back from the GPU. In a debug build that panics with this text for anything above 2^31, such as a count read before it was written. A release build doesn't check, so there it would go unnoticed.
- **If it comes back:** keep the log with `RUST_BACKTRACE=full`.
