# Code review notes on `claude/relaxed-mccarthy-flg182` (`a664a93`): lighting & froxel fog box

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (Render lane / coordinator)
- **Tag:** REVIEW

> **Context:** Read `docs/specs/LIGHT-PLAN.md`, `docs/specs/SKY-PLAN.md`, `eng-light`, `indoors/volume.wesl`, `cinema/clouds.wesl`, `cinema/fog.rs`, `cinema/fog.wesl`, `cinema/box_fill.wesl`, `cinema/box_gather.wesl`, `cinema/through_air.wesl`, and `mac/speed-results` (job 97). Overall architecture is very strong (`eng-light` ~0.9 ms on M1 Pro, leak-free per-room lattices, clean `128×64×64` froxel box, smart `SKY-PLAN` kill-switch for dome clouds). Below are specific code-level things to watch out for while the Mac is asleep and before Step 4.

## Concrete catches in the froxel box (`a664a93`)

1. **Temporal history mixes different exposures (`box_fill.wesl` → `box_gather.wesl`)**
   - `box_fill.wesl` outputs `vec4(light * (fog.x * view.exposure), fog.x)` (good for avoiding `RGBA16F` overflow under `100,000 lx` sun), and `box_gather.wesl` blends `last` directly into `air` (`NEW = 0.08`).
   - Whenever eye adaptation / exposure changes (stepping out of a dark hold onto a sunny deck, hour change, or a bright flash), `last.rgb` is in the **previous frame's exposure** while `air.rgb` is in the **current frame's exposure**, causing a ~15–30 frame fog brightness lag/pop.
   - **Fix:** Pass `exposure_ratio = current_exposure / prev_exposure` in `Box` and rescale `last.rgb * box.exposure_ratio` before `mix` (or reset `known = 0` on large exposure jumps).

2. **`NEW = 0.08` blurs transient flashes and trails moving doors/lamps (`box_gather.wesl`)**
   - At `NEW = 0.08` with no variance clamp or un-smoothed flash path, a 1–2 frame **cannon muzzle flash** or **lightning bolt** injected into the box reaches only ~8% brightness on frame 1 and then leaves a glowing ghost for ~30 frames. Moving doors, rolling masts, or swinging lanterns sweeping through a sunbeam will also trail.
   - **Fix:** Either keep transient flashes outside temporal smoothing (add direct flash scatter after temporal `mix`, or bump `NEW` toward `1.0` when `air` jumps sharply vs. `last`), and add a lightweight spatial neighborhood clamp / camera-cut reset when `beams.wesl` merges into the box.

3. **Far-plane reprojection not rejected when backing up (`box_gather.wesl`)**
   - `share_at(max(was.w, 0.0))` clamps to `1.0` beyond 2 km, and the `if` only checks `was.w > 0.0 && all(place.xy > 0.0) && all(place.xy < 1.0)`—not `place.z < 1.0` (or `was.w < 2000.0`). Moving backward pulls clamped far-slice values into newly entered slices.
   - **Fix:** Add `&& place.z < 1.0` (or check un-clamped `was.w < FAR`).

4. **Hidden-behind-wall wasted work & single-pixel thin-rigging shimmer (`box_fill.wesl`)**
   - Currently `box_fill.wesl` reads **one** jittered full-res depth pixel per `128×64` froxel cell (~10×12 screen pixels) and clamps `end` to `solid` only when `solid > start && solid < end`.
   - Two issues:
     - **Perf win:** When an entire froxel cell is strictly behind an opaque wall/hull (`max_solid_in_cell <= start`), `box_fill` still runs `fog_at`, `irradiance_volume_light`, `cloud_shade`, CSM shadows, and up to 4 lamp cubemap shadows for every hidden slice behind that wall. On deck / in cabins, early-outing cells strictly behind conservative max depth should save a large chunk of `box_fill` time on Mac.
     - **Visual shimmer:** Sampling a single jittered depth pixel means randomly hitting a thin rope or mast (`thin.wesl`) clamps the whole ~10×12-pixel froxel cell to the rope's depth for one frame, risking fog shimmer around rigging. Using a conservative cell depth (e.g. max depth / furthest pixel over a 2×2 or downsampled Hi-Z mip) prevents thin ropes from hijacking whole fog cells while still stopping wall leaks.

## Integration items to keep in mind before Step 4 (dome clouds)

5. **Fold `beams.wesl` + mist into the froxel box before timing / Step 4:** Right now both `beams.wesl` (quarter-res raymarcher) and `box_fill/gather` exist side-by-side. Note that `box_fill.wesl` currently early-returns when `fog.x <= 0.0` (outside fog banks), so folding indoor dust/sunbeams in will need base room/air density factored into `fog.x` without double-counting `haze.wesl` beyond `in_box(far)`.
6. **`view_transmission_texture` slot constraint (`fog.rs`):** Clever zero-boilerplate trick to feed forward transparents cleanly—just remember any future cabin window glass in foggy scenes should use alpha-blended Fresnel rather than `specular_transmission` unless fog later gets its own binding.
7. **Re-check Mac smoke/water timings when `@saaf1`'s Mac is back:** Since `bf896ad` fixed the shader-override startup race caught in Job 97, earlier Mac timings (jobs 91–94) may have mixed Bevy's stock shader with ours; worth one clean Mac pass covering room light + consolidated fog box + smoke + water before starting Step 4.
