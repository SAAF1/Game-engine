# Second reader: PR #96 (`m1/real-faces`)

- **Commit read:** `019462ccb274d3b4ccd12be4e79f74a44ccba4e2` (against `origin/main` `a1780f1`)
- **What was run:** Python inspection of `origin/pr-96:assets/cooked/public_man/public_man.glb` glTF JSON morph targets per node, and reproduction of `build.py:452` iris crop on non-square photos.

## Faults

1. **Single-hair brows, lashes, and beard have zero facial morph targets (and `build.py:713` strips them on LOD1+), so they freeze in mid-air during blinks, smiles, and speech** — `tools/characters/man/build.py:600-607, 654, 713`, `crates/eng-bevy/src/character/strand.wesl:23-39`, `strand_depth.wesl:37-47` **(run)**.
   - Inspecting `public_man.glb` confirms `face_LOD0` and `face_LOD1` carry `4` morph targets while `beard_strands_LOD0`, `brows_strands_LOD0`, `lashes_strands_LOD0` (and `beard_LOD1`/`brows_LOD1`/`lashes_LOD1`) all have `0` targets. Neither `build.py` emits `shapes` for `*_strands` nor do `strand.wesl`/`strand_depth.wesl` evaluate morph targets.
   - **View:** `portrait public_man.model.ron --views face --shape blink=1.0` (or `--shape smile=0.8`): eyelids and mouth deform on `face_LOD0` while eyelashes, brows, and stubble stay rigidly frozen in the neutral pose, detaching from the skin.

2. **`sandboxes/portrait` switched from `Model::load_person` to `Model::load`, disabling mipmap generation on person textures** — `sandboxes/portrait/src/main.rs:286`, `crates/eng-bevy/src/models.rs:76-84`, `crates/eng-bevy/src/character/mod.rs:125-132` **(only read)**.
   - `Model::load` sets `load_materials = RenderAssetUsages::RENDER_WORLD`, dropping CPU pixel data before `character::dress` can call `prepare_picture`.
   - **View:** Running `portrait public_man.model.ron --views full` logs `"a person will sparkle from afar: load people with Model::load_person"` and renders person textures without custom mips.

3. **`strand.wesl` has unguarded `normalize()` calls that emit `NaN` when a hair points toward the camera or opposes `world_normal`** — `crates/eng-bevy/src/character/strand.wesl:62, 66` **(only read)**.
   - Line 62 computes `normalize(p.V - along * dot(p.V, along))` with no zero-length guard (unlike `ribbon.wesl:21`), and line 66 computes `normalize(p.world_normal + round)`.
   - **View:** Front close-up (`--views face` / `--views eyes`) where cheek/chin stubble or lashes align with the view ray (`|dot(p.V, along)| == 1.0`): `facing` -> `NaN` -> `p.N` -> `NaN`, producing black/corrupted pixels that spread under TAA/bloom.

4. **Iris photo cropping multiplies vertical bounds by image width, and `threads()` draws two independent random phases for `stray`** — `tools/characters/man/build.py:452` **(run)** and `tools/characters/man/hair.py:224` **(only read)**.
   - Line 452 uses `pic.shape[1]` (width) for all four `[x0, y0, x1, y1]`. **Input:** a `1600x900` iris photo with `box = [0.2, 0.6, 0.5, 0.9]` computes `y0 = 960 >= 900`, slicing a zero-height array and crashing `cv2.resize`.
   - `hair.py:224` calls `rng.uniform(0, 6.28, (m, 1, 3))` twice instead of subtracting the same initial phase at `t = 0`.

## Checked and found solid
- `ribbon.wesl:15-21` `half_pixel` width matches both perspective (`depth / (P[1][1] * viewport.w)`) and orthographic shadow maps (`depth = 1.0`), and guards `length(across)` with `max(..., 1e-9)` **(only read)**.
- `swatches.rs:30, 35` adds a `Strand` swatch so `strand.wesl`/`strand_depth.wesl` are compiled by `metal` and `dxc` in CI **(only read)**.
