# Second reader (R2): PR #96 (`m1/real-faces`)

- **Commit read:** `7078afa8b338bcca66e6f486a7216e83f52d5d99` (against `origin/main`, prior review at `019462ccb2`)
- **Verdict:** **needs fixes**
- **What was run:** Python inspection of `7078afa8b3:assets/cooked/public_man/public_man.glb` glTF meshes, modes, and morph target displacements (`jaw_open` 41.99 mm, `smile` 15.74 mm, `blink_l`/`blink_r` 9.60 mm); visual inspection of `origin/m1/evidence:characters/real-faces/{now,older_man,eyes,on_deck_sunset,on_deck_view_b}.png`; diff audit of `019462ccb2..7078afa8b3`.

## Round 1 faults — status
- **Fixed:** `sandboxes/portrait/src/main.rs:292` now uses `Model::load_person`; `lashes_strands_LOD0` carries `blink_l`/`blink_r` morph targets and `strand.wesl`/`strand_depth.wesl` evaluate `with_shapes`; `strand.wesl:74, 76, 78, 80` use guarded `way()`.
- **Still open:** `beard_strands_LOD0` morph targets (see #1), `build.py:480` iris crop width-for-height, `hair.py:226` double random phase, `strand.wesl:79` / `strand_depth.wesl:120` raw `normalize(in.world_normal)`.

## Must-fix faults

1. **`beard_strands_LOD0` has `0` morph targets, and `face_LOD1` (`min_screen_height: 0.65`) strips all facial morph targets while `Gaze::look` keeps rotating the eyes** — `tools/characters/man/build.py:635, 767, 775` and `crates/eng-bevy/src/character/gaze.rs:45-65` **(run)**.
   - Inspecting `public_man.glb` confirms `face_LOD0` moves **41.99 mm** (`2,489` verts >2 mm) on `jaw_open` and **15.74 mm** (`2,091` verts >2 mm) on `smile`, while `beard_strands_LOD0` has `targets=0` (`build.py:635` passes `shapes` only for `("lashes", "brows")`). **View:** `portrait public_man.model.ron --views face --shape jaw_open=1.0` detaches chin/lip stubble from the skin.
   - Because `public_man.toml` sets `finest = 1`, `build.py:767, 775` (`if n >= 2: q.pop("shapes", None)`) strips all morph targets from `face_LOD1` (`min_screen_height: 0.65`, ~2.5–3.5 m away on deck). `gaze.rs:50` still rotates `eye_l`/`eye_r` at LOD1+ while eyelids cannot follow or blink.

2. **`Gaze::look` clobbers manual `blink_*` shapes every frame and lacks a `NaN` guard; `portrait --look` silently drops malformed input** — `crates/eng-bevy/src/character/gaze.rs:24, 38-44, 62-64` and `sandboxes/portrait/src/main.rs:121-123` **(only read)**.
   - `gaze::look` runs in `PostUpdate` and unconditionally overwrites `blink_l`/`blink_r` (`weights.weights_mut()[i] = lid`). **View:** `portrait public_man.model.ron --look=-20,3 --shape blink_l=1.0` overwrites `blink_l` back to `-way.y / 60.0` every frame.
   - `Gaze::Fixed { left: f32::NAN, up: 0.0 }` passes `Vec2::clamp` as `NaN`, poisoning `eye_l`/`eye_r` `Transform::rotation` and `MorphWeights`. In `portrait/src/main.rs:121`, `--look=20` or `--look=20,3,5` is silently ignored instead of returning an error.

3. **Unfixed R1 build bugs: iris photo crop uses width for `y0, y1`, `hair.py` draws two random `stray` phases, and `lift_collar` can crash on empty `front`** — `tools/characters/man/build.py:221-222, 480` and `tools/characters/man/hair.py:226` **(run for `build.py:480`; only read for `hair.py:226`, `build.py:221`)**.
   - `build.py:480` still scales `[x0, y0, x1, y1]` by `pic.shape[1]` (width) instead of `(w, h, w, h)`, crashing `cv2.resize` on non-square iris photos.
   - `hair.py:226` still calls `rng.uniform(0, 6.28, (m, 1, 3))` twice, so `stray` is non-zero at the root (`t = 0`).
   - `build.py:221-222` (`lift_collar`) passes `p.p[front]` to `cKDTree` without checking `len(front) > 0` (`ValueError` if no collar vertex has `normal·up > 0.3`).

4. **Visual regressions visible in `origin/m1/evidence:characters/real-faces/`** **(inspected renders)**.
   - **`now.png` (LOD1 `58k` & LOD2 `34k`):** Switching from `brows_strands_LOD0` to `brows_LOD1`/`brows_LOD2` cards (`keep_share = 0.62 / 0.30`) breaks the eyebrows into sparse dark horizontal specks/dashes; hairline also thins noticeably vs LOD0.
   - **`on_deck_sunset.png` & `eyes.png` (right):** Dark geometric cracks/clipping slits cut across both sides of the shirt collar around the neckerchief (`lift_collar` only clears the shirt shoulder, not the separate `kerchief` mesh).

## Nice-to-have
- Replace remaining raw `normalize(in.world_normal)` in `crates/eng-bevy/src/character/strand.wesl:79` and `strand_depth.wesl:120` with `way(in.world_normal)`.
- **Solid:** `now.png` top-right (LOD0), `eyes.png` left, and `older_man.png` look remarkably natural; `mesh::make_ribbons` + `gltf.py:137` line-list compression cleanly preserves `TriangleList` for morph-targeted `lashes_strands_LOD0` **(run)**.
