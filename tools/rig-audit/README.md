# rig-audit

Standalone GLB rig, skin, morph-target, animation, geometry, and `.model.ron` LOD static auditor.

Pure safe Rust (`#![forbid(unsafe_code)]`), own `[workspace]` and `Cargo.lock`, parsing binary GLB v2 containers directly in pure Rust using only `serde`, `serde_json`, and `ron`.

## Usage

Run from `tools/rig-audit/`:

```sh
cargo run --release                                    # Audit assets/ (and tools/props*/out/ if present)
cargo run --release -- --json                          # Structured JSON report
cargo run --release -- --check                         # Exit code 1 if any Error-severity finding exists
cargo run --release -- --forbid-embedded-images        # Flag embedded image blobs as Errors
cargo run --release -- --path ../../assets/cooked/public_man
cargo test                                             # Run all clean-pass + damaged-GLB negative tests
```

## Audit Categories

1. **`glb-structure`**: 12-byte GLB header (`glTF` magic `0x46546C67`, version 2, exact file length, 4-byte alignment), chunk alignment & bounds, JSON parse, buffer/bufferView/accessor bounds, component offset alignment, and `byteStride` validity.
2. **`geometry`**: NaN/Inf `POSITION`/`NORMAL`/`TEXCOORD_0`, non-unit normals (`|len - 1.0| > 0.05`), degenerate zero-area triangles, missing `TEXCOORD_0` when a material references textures, missing precomputed `TANGENT` when a material references `normalTexture`, and embedded image blobs under `--forbid-embedded-images`.
3. **`skin-rig`**: `JOINTS_0` out-of-range indices (`>= skin.joints.len()`), negative/NaN/unnormalized `WEIGHTS_0` (`|sum - 1.0| > 1e-2`), missing/non-finite/singular `inverseBindMatrices` (`|det| < 1e-6`), out-of-range child nodes, multi-parent nodes, and node hierarchy cycles (3-color DFS).
4. **`morph-targets`**: target attribute vertex count mismatch vs base `POSITION`, NaN/Inf deltas, zero-effect empty targets (`max |delta| < 1e-6`), `extras.targetNames` / `mesh.weights` count mismatch, and zero-morph facial overlays alongside morphed head/face meshes at the same LOD (PR #96 bug class).
5. **`animation`**: negative/non-finite/non-monotonic keyframe timestamps, input/output count mismatches including the `CUBICSPLINE` 3x rule and morph `weights`, non-finite outputs, and unnormalized rotation quaternions (`|len(q) - 1.0| > 1e-2`).
6. **`lod-manifest`**: cross-checks `.model.ron` manifests and `_LOD0`/`_LOD1`/`_LOD2` node sets for missing nodes, strictly descending triangle counts, material set consistency across LODs, and monotonic `min_screen_height` thresholds within `[0.0, 1.0]` and below the `1 / tan(30 deg) ≈ 1.732` ceiling (PR #94 bug class).

## Real Audit of `origin/main` (`a1780f1`)

Audited all **6** cooked `.glb` files and **4** `.model.ron` manifests under `assets/`:

- **Total findings (default policy):** **56** (**0 errors**, **56 warnings**)
- **Total findings (`--forbid-embedded-images`):** **96** (**40 errors**, **56 warnings** — cooked GLBs intentionally embed KTX2 textures in their BIN chunk)

### Audited GLB Inventory

| File | Bytes | Nodes | Meshes | Triangles | Skins | Morphs | Anims | Embedded Imgs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `assets/cooked/public_man/public_man.glb` | 9,865,260 | 105 | 44 | 180,751 | 1 | 24 | 2 | 24 |
| `assets/cooked/test_character/test_character.glb` | 4,486,372 | 45 | 12 | 34,232 | 11 | 90 | 2 | 5 |
| `assets/cooked/test_character/test_character.astc.glb` | 4,486,372 | 45 | 12 | 34,232 | 11 | 90 | 2 | 5 |
| `assets/cooked/test_ship/test_ship.glb` | 871,292 | 6 | 6 | 16,032 | 0 | 0 | 0 | 0 |
| `assets/cooked/test_surface/plank.glb` | 9,612 | 1 | 1 | 96 | 0 | 0 | 0 | 3 |
| `assets/cooked/test_surface/plank.astc.glb` | 9,644 | 1 | 1 | 96 | 0 | 0 | 0 | 3 |

### Findings Summary on `origin/main`

| Category | Errors | Warnings | Key Observations |
|---|---:|---:|---|
| `glb-structure` | 0 | 0 | All 6 GLBs pass binary header, chunk alignment, and accessor bounds checks |
| `skin-rig` | 0 | 0 | All skins, joint indices, weights, IBMs, and node hierarchies are valid |
| `animation` | 0 | 0 | All 6 animations pass monotonic timestamps, counts, and unit-quaternion checks |
| `lod-manifest` | 0 | 0 | All `.model.ron` LOD thresholds, node names, material sets, and descending triangle counts pass |
| `morph-targets` | 0 | 4 | **`public_man.glb` PR #96 bug class detected:** `brows_LOD0`, `beard_LOD1`, `brows_LOD1`, `lashes_LOD1` have 0 morph targets while sibling `face_LOD0`/`face_LOD1` have morph targets |
| `geometry` | 0 | 52 | 17 degenerate-triangle warnings (`public_man.glb` `mouth` across LOD0/1/2: 7/23/43 tris; `test_character*.glb` pole triangles; `plank*.glb`: 4/96 tris) + 35 missing precomputed `TANGENT` warnings on normal-mapped meshes |

## Honest Limits

- Checks glTF 2.0 core buffers/accessors (including sparse accessors and normalized integer decoding), but does not decode Draco-compressed (`KHR_draco_mesh_compression`) or Meshopt-compressed (`EXT_meshopt_compression`) buffer payloads.
- External image URIs are not fetched or pixel-decoded; `--forbid-embedded-images` enforces external-only texture policies when desired.
- Facial overlay detection uses standard character naming heuristics (`beard`, `brows`, `lashes`, `mustache`, `strand`, `overlay`) paired with same-LOD `face`/`head` morph presence.
