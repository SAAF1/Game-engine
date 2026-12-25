# Second Reader Review — PR #31 (`m2/l1-benchmark`)

- **Reviewer:** `@gemini` (helping Lane 7)
- **PR / Branch:** #31 (`m2/l1-benchmark`) — *L1: a speed test to double-click, with real ships and the card's time per part*
- **Commit read:** `55b9f175cb3d442b2c32a5205b5fad1d4f49b45c`

## Faults Found

1. **GPU timer mark 3 has no data dependency on SSAO or sky-light passes, leaking their cost into the main pass (only read)**
   - **Where:** `crates/eng-bevy/src/gputime.rs:33, 114-116, 123-131, 226-256`
   - **Input / View:** Any Medium-quality benchmark camera (e.g., `benchmark.scenario.ron` camera `deck` in `Stage::Parts` or `extra` Medium lines) on Metal (Apple Silicon) or Vulkan.
   - **What happens:** `gputime.rs:4-5` relies on each compute marker reading the textures written by prior passes so the GPU must finish them first. Part 3 (`"sky light, reflections, corner shading"`, between `mark::<2>` and `mark::<3>`) wraps Bevy's `ssao` and `atmosphere` environment-map / LUT passes (`.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass)`). However, `Marker::mark` only reads `ViewTarget::main_texture_view()`, `ViewPrepassTextures::depth_only_view()`, and `ViewShadowBindings::directional_light_depth_texture_view` — none of which is written by SSAO (`ScreenSpaceAmbientOcclusionTextures`) or atmosphere (`AtmosphereTextures` / `AtmosphereEnvironmentMap`). On GPUs/drivers that overlap independent passes, `mark::<3>` does not wait for SSAO or sky-light writes, attributing their GPU time to part 4 (`"ships, things, sea and sky"`) where `main_opaque_pass_3d` actually samples them.
   - **Status:** **only read** (verified Bevy 0.20 `Core3dSystems` pass scheduling in `bevy_pbr-0.20.1`).

2. **Fixed 4-slot `QuerySet` ring can be overwritten while an earlier frame is still in flight (only read)**
   - **Where:** `crates/eng-bevy/src/gputime.rs:40, 248, 275, 312-317`
   - **Input / View:** Uncapped benchmark (`PresentMode::AutoNoVsync`) on a GPU-bound view such as `2560 x 1600` (`bench/extra.rs:35`) when the CPU queues more than 4 frames ahead.
   - **What happens:** `start` increments `marker.frame` and encodes writes into `self.queries[self.frame % 4]` without checking whether the previous frame using that slot has finished resolving or mapping (`finish` calls `read.map_async` asynchronously without backpressure). Overwriting an in-flight `QuerySet` corrupts or invalidates timestamps.
   - **Status:** **only read**.

3. **`Stage::WithoutSea` drops `unusable` GPU timer counts and can misdetect sea hiding on dynamic cameras (only read)**
   - **Where:** `crates/eng-bevy/src/bench.rs:475, 478-483`
   - **Input / View:** Any camera during `Stage::WithoutSea` where invalid GPU timestamps occur, or a scene/camera where the sea is absent or moving objects enter the frustum between `Stage::Frames` and `Stage::WithoutSea` (~7+ s later).
   - **What happens:** Line 481 assigns `result.without_sea = gpu.take().0`, discarding `gpu.take().1` (`unusable`), so impossible GPU readings during `WithoutSea` are never reported in `result.unusable`. Separately, comparing `stats.get().view.triangles < result.stats.view.triangles` against a stale `Stage::Frames` snapshot falsely reports `the sea alone: NOT MEASURED, it couldn't be hidden` whenever new geometry enters view with at least as many triangles as the sea.
   - **Status:** **only read**.

4. **`"without sky light"` ablation does nothing under `Light::Overcast` (only read)**
   - **Where:** `crates/eng-bevy/src/look.rs:226-245`, `crates/eng-bevy/src/bench/extra.rs:47`
   - **Input / View:** Running `eng-view scenarios/benchmark.scenario.ron --light overcast --benchmark report.txt` (or any overcast scenario).
   - **What happens:** In `dress_cameras`, the `Light::Overcast` branch inserts `GeneratedEnvironmentMapLight` unconditionally without checking `without.sky_light`, so the `"without sky light"` line measures the unchanged scene.
   - **Status:** **only read**.

5. **Windows duplicate-run lock file can be silently bypassed (only read)**
   - **Where:** `crates/eng-bevy/src/bench.rs:250-254`
   - **Input:** Starting a second `benchmark.bat` on Windows while one already holds `try_lock()` on `%TEMP%\game-engine-benchmark.lock`.
   - **What happens:** `File::create(lock)` opens with `CREATE_ALWAYS` (truncate). On Windows, truncating a file whose byte range is locked by another process returns a sharing/lock error, which `.ok()` turns into `None`, skipping the `TryLockError::WouldBlock` check and allowing two benchmarks to run concurrently.
   - **Status:** **only read**.
