# Hair and Beard Card Atlas Generator

Bakes physically shaded 2048 × 1024 hair and beard card atlases from real 3D strands in headless Blender (`bpy==5.3.1`, Cycles CPU, no downloads) as drop-in replacements for `tools/characters/man/hair.py::strand_picture()`.

## Quick start

Use the same Python environment as `tools/characters` (`bpy==5.3.1`, `numpy`, `pillow`, `scipy`, `opencv-python-headless`):

```sh
# Regenerate head + beard atlases (4.7 min on CPU)
python tools/hair-atlas/make.py

# Regenerate head + beard atlases and the side-by-side lighting comparison plate (9.6 min on CPU)
python tools/hair-atlas/make.py --compare

# Bake directly from an external 3D strand .npz (e.g. public_man_hair.npz / public_man_beard.npz)
python tools/hair-atlas/make.py --npz path/to/public_man_hair.npz --set head --out out/
python tools/hair-atlas/make.py --npz path/to/public_man_beard.npz --set beard --out out/

# Run verification tests (layout, widths, coverage, channels, .npz loader, size budget, determinism)
python -m unittest discover -s tools/hair-atlas -v
```

## Outputs

Each set (`head`, `beard`, or `<name>` in `--npz` mode) writes two 2048 × 1024 8-bit RGBA PNGs in the exact 8-column layout of `strand_picture()` (256 px per column, roots at top `y = 0`, tips toward bottom, 4 clear pixels with `alpha = 0` at each column's left and right sides):

- **`<set>_shade.png`** (sRGB RGB, linear A):
  - `RGB`: neutral greyscale 3D strand shading (Principled Hair BSDF Chiang + cylindrical diffuse/specular mix under balanced soft studio light), padded 3 px into transparent space to avoid dark mipmap halos.
  - `A`: coverage alpha (`0` in the 4 px borders at each column's sides).
- **`<set>_data.png`** (linear RGBA):
  - `R`, `G`: projected 2D root-to-tip hair direction `(tx * 0.5 + 0.5, ty * 0.5 + 0.5)` where `+u` is right and `+v` is downward from root to tip.
  - `B`: inter-strand and root-pocket 3D ambient occlusion (darker near roots, brighter toward free tips).
  - `A`: crisp closest-hit integer strand ID (`1..255` on covered pixels, `0` on empty/border pixels).
- **`compare.jpg`**:
  - Two-row (`HEAD`, `BEARD`) × four-column studio comparison in identical Cycles lighting:
    1. Real 3D strands
    2. New cards (`head_shade.png` + `head_data.png` / `beard_shade.png` + `beard_data.png`)
    3. Old `strand_picture()` cards
    4. Reference photo close-ups from `G06/short_wavy.jpg` and `G07/full.jpg`

## External `.npz` strand input

`make.py --npz <file.npz>` accepts:
- `points`: `(strands, points, 3)` in meters, root first (required)
- `radius`: `(strands, points)` or `(strands,)` in meters (required)
- `color`: `(strands, points, 3)` linear RGB per point (optional, e.g. `public_man_hair.npz` and `public_man_beard.npz` on `m1/evidence`; mapped into neutral strand-to-strand tonal variation)
- `tone`: `(strands,)` scalar `[0, 1]` (optional)
- `column`: `(strands,)` integer `0..7` (optional)

Arbitrary head-space strands are sampled into the 8-column atlas while preserving each strand's local 3D curvature and physical radius in columns 0–6 (upsampling 4–7 point strands smoothly via shape-preserving PCHIP interpolation). Pass `--npz-raw` if coordinates are already laid out in atlas space (`[-10 mm, +10 mm]` × `[-5 mm, +5 mm]`).

## Verified measurements (seed 5, 2048 × 1024, 12 Cycles samples)

Physical scale for columns 0–6 is a 2.5 mm card width = 256 px (`102.4 px/mm`). Column 7 holds a single hair matching `strand_picture()`'s narrow single-hair card (`58 px`).

| Metric | Target (`TASK-hair-atlas.md`) | `head` | `beard` |
|---|---|---|---|
| Resolution & borders | 2048 × 1024 RGBA, 4 px clear sides | 2048 × 1024, max border α = 0 | 2048 × 1024, max border α = 0 |
| Strand width (cols 0–6, p50–p75) | Head 0.06–0.10 mm; beard up to 0.15 mm | 0.068–0.088 mm (7–9 px) | 0.107–0.137 mm (11–14 px) |
| Single-hair width (col 7) | Match baseline (58 px) | 57.5–58.0 px | 56.0–57.0 px |
| Max \|coverage Δ\| vs `strand_picture()` | ≤ 10 percentage points | 3.48 pp | 1.02 pp |
| Root → tip AO (B channel) | Darker at roots | 0.40–0.58 → 0.77–1.00 | 0.42–0.58 → 0.77–1.00 |
| Determinism (same seed twice) | Bit-exact identical pixels | Verified (identical SHA-256) | Verified (identical SHA-256) |
| Runtime (CPU, seed 5) | < 10 minutes | 2.4 min (`head`) + 2.3 min (`beard`) = 4.7 min (9.6 min with `compare.jpg`) | — |
| Total committed size | ≤ 6.0 MB | ~4.8 MB total (4 PNGs + `compare.jpg` + code/tests/README) | — |
