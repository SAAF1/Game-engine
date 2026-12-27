# Surface Kit (`tools/surface-kit/`)

One deterministic CPU command turns flat top-down photos (`G15` ship materials, `G10` clothes, `G16` coastal shore & hills) into the exact PBR surface library format consumed by `tools/cooker/cook-surfaces.mjs` (`<name>_diff.webp`, `<name>_nor.webp`, `<name>_arm.webp`, `<name>.surface.json`), plus separate masked overlay packs for non-repeating sail details (`sail_seam`, `sail_reef`, `sail_patch`).

## Dependencies

Python 3 with only `numpy`, `opencv-python-headless`, and `Pillow` (`bpy==5.3.1` only for the optional Blender before/after comparison render).

## One Deterministic Command

```bash
PYTHONPATH=tools/surface-kit python -m surface_kit \
  --photos /path/to/collab/gemini/photos \
  --out tools/surface-kit/surfaces \
  --proofs tools/surface-kit/proofs
```

Running the command twice on Linux CPU produces byte-for-byte identical `.webp` and `.surface.json` outputs (single-threaded OpenCV, deterministic NumPy/Pillow WebP `method=4`).

### Verify with the Cooker

```bash
node tools/cooker/cook-surfaces.mjs tools/surface-kit/surfaces /tmp/surface-kit-cooked
```

### Render Blender 5.3.1 Low-Sun Before/After & Real-Object Proofs

```bash
PYTHONPATH=tools/surface-kit /home/antigravity/.cache/bpy531-venv/bin/python \
  -m surface_kit.render_compare --samples 20

PYTHONPATH=tools/surface-kit /home/antigravity/.cache/bpy531-venv/bin/python \
  -m surface_kit.render_real_objects \
  --photos /path/to/collab/gemini/photos \
  --samples 24
```

### Run Automated Tests (12 tests, each with damaged result(s) that fail)

```bash
PYTHONPATH=tools/surface-kit python -m unittest discover -s tools/surface-kit/tests -v
```

## Pipeline Summary

1. **Linear-Light Delighting (`color.py`)**: Strips 2D lighting ramps, slow illumination drift, and low-frequency color cast gradients in linear light (`IEC 61966-2-1`), with specialized modes for planks (preserving seam contrast while equalizing shadowed boards), horizontal bands (`weed_line`), foam on black (`foam_lace`), and overlay canvas backgrounds.
2. **Zero-Duplication Phase-Locked Overlap Quilting (`tiling.py`)**:
   - Detects fundamental warp/weft/twill/knit/rope spatial frequencies via 2D FFT and chooses an exact integer-period overlap width so threads/ropes wrap in phase.
   - Overlaps opposite edges of the native full-resolution photo (`[0:ov]` vs `[W-ov:W]`) and cuts along a minimum-error Efros–Freeman DP seam (with periodic torus wrap on the second axis) + 2-band multi-resolution blending, so every region of the source photo appears at most once (zero half-period cloning or checkerboard artifacts!).
   - Resizes wrap-exact (`periodic_resize`) to `textureSize` and applies periodic FFT low-frequency stabilization (`k = 1..3`) so 4×4 tiling from afar shows zero wallpaper blotchiness.
   - Verifies post-WebP border step `<=` interior neighbor step (`ratio_x <= 1.0`, `ratio_y <= 1.0`) across `_diff`, `_nor`, and `_arm`.
3. **Structure-Driven Height, OpenGL Normals & Physical ARM (`height.py`, `boards.py`)**:
   - Matches `assets/surfaces/scans/` exactly: **8-bit RGB (`uint8`) WebP**, **OpenGL tangent-space normals (`+X` right, `+Y` up, `+Z` out)** with smooth `tanh` slope saturation guaranteeing strictly positive `+Z` even after WebP 4:2:0 encoding, and **ARM (`R` = AO, `G` = physical roughness, `B` = metal)**.
   - **Weaves, twill, knit & rope**: Stain-immune locally RMS-normalized high-pass + FFT harmonic bandpass shapes rounded cylindrical threads/strands and deep inter-thread pores; dark stains do NOT become holes.
   - **Planks (`deck`, `hull_black`, `hull_ochre`)**: Detects exact caulked horizontal plank seams into `[from, to]` `boards` intervals (`0..1`, `grain: "u"`), adds deep seam/butt-joint/plug grooves, anisotropic wood grain, stepped ochre paint flaking, and rough sea-salt streaks.
   - **Pebbles & rocks (`shingle_dry`, `shingle_wet`, `rock_lichen`, `rock_tide`)**: Multi-scale morphological black top-hat isolates inter-pebble crevices and rock cracks so dark basalt pebbles remain convex domes (not pits), yellow lichen stays flat crust, barnacles form raised rough bumps, and wet shingle/rock carry physically low specular roughness.
4. **Masked Sail Overlays (`overlays.py`)**:
   - `sail_seam` (`strip_v`, tiles vertically only), `sail_reef` (`strip_h`, tiles horizontally only), and `sail_patch` (`decal`, non-repeating) live in `surfaces/overlays/` with `<name>_diff/nor/arm/mask.webp` + `<name>.overlay.json` (plus `foam_lace_mask.webp`).
   - Cooker/shader integration requirements are documented in [`collab/requests/REQ-sail-masked-overlays.md`](../../collab/requests/REQ-sail-masked-overlays.md).

## Proof Sheets

- [`proofs/real_sail_in_sun.webp`](./proofs/real_sail_in_sun.webp) — Real billowing sail in low 16° golden sun: G15 source photos | old `assets/surfaces/canvas` | new `sail_weave` + masked `sail_seam`, `sail_reef`, and single `sail_patch`
- [`proofs/real_stone_wall.webp`](./proofs/real_stone_wall.webp) — Real coastal dry-stone harbour wall & intertidal outcrop in low 17° sun: G16 source photos | `rock_lichen` + `rock_tide` + `turf_wind` + `heather_scrub`
- [`proofs/real_shingle_beach.webp`](./proofs/real_shingle_beach.webp) — Real northern shingle beach strip in low 17° sun: G16 source photos | `shingle_wet` + `foam_lace` + `weed_line` + `shingle_dry`
- [`proofs/blender_before_after.webp`](./proofs/blender_before_after.webp) — Blender 5.3.1 low-sun (17°) sphere + flat piece comparing `assets/surfaces/` (`canvas`, `rope`, `deck`, `tarred`) against `tools/surface-kit/surfaces/` (`sail_weave`, `rope_tarred`, `deck`, `hull_black`)
- [`proofs/repeat_4x4_g15.webp`](./proofs/repeat_4x4_g15.webp) — G15 ship materials 4×4 repeat proof
- [`proofs/repeat_4x4_g10.webp`](./proofs/repeat_4x4_g10.webp) — G10 clothes 4×4 repeat proof
- [`proofs/repeat_4x4_g16.webp`](./proofs/repeat_4x4_g16.webp) — G16 coastal shore & hills 4×4 repeat proof
- [`proofs/overlays_sheet.webp`](./proofs/overlays_sheet.webp) — Masked sail overlays (`diff`, `mask`, `nor`, and single placement over 4×4 `sail_weave`)

## Rows for `assets/CREDITS.md`

When promoted into `assets/surfaces/`, add these rows to `assets/CREDITS.md`:

| File | Source | Author / tool | License or rights | Changes |
|---|---|---|---|---|
| `surfaces/scans/sail_weave_*.webp`, `rope_tarred_*.webp`, `hull_black_*.webp`, `hull_ochre_*.webp`, `deck_*.webp` | `collab/gemini/photos/G15/` generated for Abraham (`REQUESTS.md` G15) | Google's image AI, prompted by `@gemini` for `@saaf1`; processed by `tools/surface-kit` | AI pictures generated for this project; original pipeline | Delighted, phase-aligned seamless tiling, structure-driven OpenGL normals & ARM, saved as WebP |
| `surfaces/overlays/sail_seam_*.webp`, `sail_reef_*.webp`, `sail_patch_*.webp` | `collab/gemini/photos/G15/` generated for Abraham (`REQUESTS.md` G15) | Google's image AI, prompted by `@gemini` for `@saaf1`; processed by `tools/surface-kit` | AI pictures generated for this project; original pipeline | Delighted, masked non-repeating sail overlays (diff, nor, arm, mask), saved as WebP |
| `surfaces/scans/linen_shirt_*.webp`, `wool_jacket_*.webp`, `canvas_trousers_*.webp`, `knit_cap_*.webp`, `cotton_scarf_*.webp`, `leather_belt_*.webp` | `collab/gemini/photos/G10/` generated for Abraham (`REQUESTS.md` G10) | Google's image AI, prompted by `@gemini` for `@saaf1`; processed by `tools/surface-kit` | AI pictures generated for this project; original pipeline | Delighted, phase-aligned seamless tiling, structure-driven OpenGL normals & ARM, saved as WebP |
| `surfaces/scans/shingle_dry_*.webp`, `shingle_wet_*.webp`, `foam_lace_*.webp`, `weed_line_*.webp`, `rock_lichen_*.webp`, `rock_tide_*.webp`, `turf_wind_*.webp`, `heather_scrub_*.webp` | `collab/gemini/photos/G16/` generated for Abraham (`REQUESTS.md` G16) | Google's image AI, prompted by `@gemini` for `@saaf1`; processed by `tools/surface-kit` | AI pictures generated for this project; original pipeline | Delighted, seamless tiling, structure-driven OpenGL normals & ARM (plus `foam_lace_mask.webp`), saved as WebP |
