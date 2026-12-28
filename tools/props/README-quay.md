# Maritime Props Workshop — Batch 2: Quay Props (`tools/props/`)

Deterministic headless Blender (`bpy==5.3.1`, CPU-only, zero downloads) procedural prop generators for the harbor quay (Milestone 2 `L11b`, Batch 2). Every prop brings **zero textures of its own** and uses exclusively the shared surface library in [`assets/surfaces/`](../../assets/surfaces/README.md) (`surface:<name>[/<variant>]`). All Quay filenames (`quay/`, `make_quay.py`, `render_quay.py`, `verify_quay.py`, `test_quay.py`, `README-quay.md`, `quay_lineup.jpg`, `quay_closeups.jpg`, and the 9 Quay prop artifacts) are strictly scoped to avoid any overlap with Batch 1 (`deck/`).

## Quick Start

Generate and cook all 9 Batch-2 Quay props into `tools/props/out/` in one command (raw GLBs go to gitignored `out/props/quay/`, committed recipes to `tools/props/recipes/`, cooked `.glb`/`.astc.glb`/`.model.ron`/`.report.json` to `tools/props/out/`):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/make_quay.py --cook
```

Verify 100% byte-identical determinism across two independent full runs (all 9 raw GLBs + all 36 cooked files):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/make_quay.py --cook --check-determinism
```

Run the automated geometry (watertightness, non-paper-thin, outward winding, rounded LOD0 edges), surface-link, collision-solid, cooker-report, and 3 MB budget verification suite — plus the 23-test positive + damaged-mesh negative test suite proving every check catches broken geometry/LODs/materials:

```sh
python3 tools/props/verify_quay.py
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/test_quay.py -v
```

Render the Cycles CPU 1:1 scale lineup (`quay_lineup.jpg`) and close-up contact sheet (`quay_closeups.jpg`):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/render_quay.py \
  --raw-dir out/props/quay \
  --lineup tools/props/quay_lineup.jpg \
  --closeups tools/props/quay_closeups.jpg
```

---

## Coordinate System, Origins & Shared Surfaces

- **Axes & Units:** glTF 2.0 / Bevy standard (`+X` right, `+Y` up, `-Z` forward), real metres.
- **Origin Convention:** Every Quay prop's origin `(0, 0, 0)` sits at the center of its ground footprint on the stone quay (`y = 0`), with zero vertices penetrating below `y = 0`.
- **UVs & Weathering (`TEXCOORD_0`, `TEXCOORD_1`):**
  - `TEXCOORD_0` is scaled in real metres divided by `surface.size` from `assets/surfaces/<name>.surface.json` (matching `tools/cooker/src/detail.mjs`), with wood grain oriented along `u` for `spar` and along `v` for `deck` and `tarred`.
  - `TEXCOORD_1` encodes `(piece_id, wear_grime)` per vertex for `crates/eng-bevy/src/surface/surface.wesl`.
- **Zero Own Textures:** Every material is named `surface:<name>` or `surface:<name>/<variant>`:
  - `surface:tarred`, `surface:deck`, `surface:spar`, `surface:spar/dark` (oar leathers `[0.40, 0.28, 0.18]`), `surface:spar/cork` (cork floats `[1.0, 0.88, 0.66]`)
  - `surface:iron`, `surface:copper`
  - `surface:rope`, `surface:rope/net` (barked coastal fishing net twine `[0.46, 0.35, 0.24]`)
  - `surface:canvas/burlap` (unbleached coarse sackcloth `[0.76, 0.65, 0.48]`)
- **No Duplication with `make-shore.mjs`:** `origin/m2/l11c-shore:tools/cooker/make-shore.mjs` bakes static leaning beach posts, a drying net stretched over a high rail, and a clinker boat with oars inside directly into `beach.glb`. Batch 2 builds standalone reusable quay props: a dressed iron-capped bollard post, a folded quay fishing-net heap with cork floats and sinkers, and a separate stowed pair of leather-collared, copper-tipped boat oars.

---

## Batch 2: Quay Props — Historical Dimensions & Budgets

All 9 props are proportioned for a late-18th / early-19th century British harbor quay and brig-sloop landing stage.

| Prop | Real Dimensions (W × H × D, m) | Origin `(0, 0, 0)` | LOD0 Tris (`<=6000`) | LOD1 Tris (`<=1500`) | LOD2 Tris (`<=300`) | Colliders (`<=12`) | Cooked GLB | Shared Surfaces |
|---|---:|---|---:|---:|---:|---:|---:|---|
| `mooring_post` | `0.43 × 0.96 × 0.41` | Bottom center on quay | 1,920 | 456 | 176 | 2 | 101.0 KB | `iron`, `tarred` |
| `iron_ring` | `0.28 × 0.11 × 0.34` | Bottom center of plate | 1,484 | 720 | 200 | 2 | 93.3 KB | `iron` |
| `chest` | `0.96 × 0.48 × 0.50` | Bottom center of skids | 2,328 | 880 | 224 | 2 | 152.3 KB | `copper`, `deck`, `iron`, `rope`, `spar` |
| `sack` | `0.46 × 0.65 × 0.36` | Bottom center on quay | 2,528 | 828 | 200 | 2 | 108.7 KB | `canvas/burlap`, `rope` |
| `net_with_floats` | `1.08 × 0.35 × 0.77` | Bottom center on quay | 3,476 | 796 | 248 | 2 | 184.1 KB | `iron`, `rope`, `rope/net`, `spar/cork` |
| `oars` | `2.80 × 0.08 × 0.39` | Bottom center on quay | 1,288 | 408 | 192 | 2 | 79.7 KB | `copper`, `spar`, `spar/dark` |
| `handcart` | `0.93 × 0.74 × 1.66` | Ground center under cart | 3,412 | 944 | 300 | 5 | 240.8 KB | `deck`, `iron`, `spar` |
| `ladder` | `0.50 × 2.40 × 0.10` | Bottom center between feet | 1,464 | 376 | 264 | 3 | 104.2 KB | `iron`, `spar` |
| `anchor` | `1.21 × 1.25 × 1.92` | Ground center under 3-pt rest | 1,792 | 984 | 236 | 5 | 118.8 KB | `iron`, `spar` |

### Published Historical References & Proportions

1. **`mooring_post` (Weathered Tarred Oak Quay Bollard Post):**
   - *John Smeaton, Reports of the Late John Smeaton, F.R.S. (1812)* (Ramsgate & Bridlington harbour timber mooring posts) & *Chatham Historic Dockyard*: `0.96 m` tall above quay coping, heavy chamfered timber plinth collar (`0.38 m` dia) bound with an iron hoop, waisted tarred-oak shaft (`0.26 m` waist) flaring to a `0.32 m` mushroom head capped by a riveted domed wrought-iron band and `0.43 m` forged cross-pin to keep hawsers from riding off.
2. **`iron_ring` (Forged Quay Coping Mooring Ring & Bolted Plate):**
   - *Chatham & Portsmouth Royal Dockyard coping ring-bolts* & *Brian Lavery, The Arming and Fitting of English Ships of War, 1600–1815 (1987)*: chamfered `0.28 × 0.28 × 0.026 m` forged iron mounting plate anchored by 4 square-headed bolts with washers, central forged boss and U-staple, carrying a heavy `0.24 m` OD (`34 mm` bar stock) forged iron ring resting naturally on the stone coping.
3. **`chest` (Circa-1800 Seaman's Sea Chest):**
   - *Royal Museums Greenwich (RMG) 18th-century seaman's sea chests* & *Brian Lavery, Nelson's Navy (1989)*: battered trapezoidal pine/oak carcase (`0.90 × 0.48 m` base tapering to `0.84 × 0.42 m` top so it resists tipping at sea), raised `32 mm` on transverse oak bottom skids, overhanging beveled lid with oak end cleats, forged iron straps, corner guards, front hasp, copper keyhole escutcheon, and 3-strand braided natural hemp rope beckets at both ends.
4. **`sack` (1 cwt / ~50 kg Provisions Sack):**
   - *RMG Victualling Board cask and bread/flour sack standards*: organically slumped coarse burlap sack (`0.46 × 0.65 × 0.36 m`), flat-seated rounded base with sewn corner ears, asymmetric gravity bulge, gathered neck pleats cinched tightly by 3 turns of twisted hemp cord with knotted bitter end, and a rounded gathered mouth (`>= 12 mm` wall thickness, never paper-thin).
5. **`net_with_floats` (Folded Coastal Fishing Net with Cork Floats):**
   - *Edgar J. March, Inshore Craft of Britain in the Days of Sail and Oar (1970)* & *Scottish Fisheries Museum*: folded multi-layered barked coastal drift/seine net heap (`1.08 × 0.35 × 0.77 m`) with crisscrossing top mesh cords, meandering natural hemp headline, 9 turned barrel-shaped pale cork floats threaded visibly along the headline, and 6 dark forged iron/lead sinkers tucked along the lower edge.
6. **`oars` (Pair of 9 ft 2 in Harbor Boat Oars):**
   - *David Steel, The Elements and Practice of Rigging and Seamanship (1794)* & *RMG ship's jolly-boat / wherry oars*: pair of `2.76 m` ash/spruce boat oars laid heads-to-tails on the quay (`2.80 × 0.08 × 0.39 m`), turned ergonomic grips, chamfered looms, dark stitched oar-leather sleeves with raised button stops resting cleanly at `y = 0`, smooth tapered shafts, beveled spooned blades (`>= 13 mm` thick), and riveted copper tip-guard bands.
7. **`handcart` (Two-Wheeled Quay Cargo Handcart):**
   - *Chatham Historic Dockyard & Bristol Quay 18th-century porter's handcarts* & *George Sturt, The Wheelwright's Shop (1923)*: `1.66 m` long × `0.93 m` wide × `0.74 m` tall dockside cargo cart standing level on two `0.62 m` OD 8-spoke wooden wheels (turned hubs, iron nave bands, wooden felloes, shrunk-on forged iron tires) and two braced front oak legs with iron foot shoes, carrying a 5-plank cargo bed (`0.65 × 0.99 m`), front headboard, slatted side rails with iron corner straps, and twin ash push-shafts.
8. **`ladder` (Timber Quay / Boarding Ladder):**
   - *Lavery (1987)* & *Historic England wharf/boarding ladders*: `2.40 m` tall × `0.50 m` wide at base (tapering subtly upward) heavy oak timber ladder with beveled stiles, 8 mortised hardwood rungs (`0.28 m` vertical spacing), two forged iron tie-rods with exterior square nuts, and iron splitting-prevention ferrules at both feet and top tips.
9. **`anchor` (Circa-1800 Admiralty Old Pattern Long-Shank Anchor):**
   - *David Steel (1794)* & *Brian Lavery (1987)* (kedge/stream anchor for a 14-gun brig-sloop): `1.70 m` tapered octagonal wrought-iron shank, twin smoothly curved iron arms (`1.12 m` span) with beveled triangular palms/flukes, authentic perpendicular two-piece tapered oak Admiralty stock (`1.64 m`) clamped by 4 forged iron stock hoops, and a `0.30 m` OD forged anchor ring — posed in true 3-point static equilibrium resting cleanly on the quay (`y = 0`).

---

## Verification & `tools/cooker` Load Check

- **Cooker verification:** All 9 props cook cleanly via `node tools/cooker/cook.mjs` with **0 mm vertex move**, **0 warnings**, **0 embedded textures**, and **3 detail levels** (`_LOD0`, `_LOD1`, `_LOD2`).
- **Bevy `cooker-load-check` verification:** All 18 cooked GLBs (both BC7 `.glb` and ASTC `.astc.glb` for all 9 props) pass `cooker-load-check poses` in Bevy 0.20.1 with max vertex deviation `0.0006–0.0008 mm`.
- **Determinism:** `make_quay.py --cook --check-determinism` verified 100% byte-identical SHA-256 across all 9 raw GLBs and all 36 cooked files.
- **Automated + negative test suite (`test_quay.py -v`):** 23/23 tests pass (1 full positive verification across all 9 props + 22 explicit damaged-mesh/defect negative tests covering holes, non-manifold edges, paper-thin flattening, inverted normals, sharp unrounded edges, NaN positions, missing `TEXCOORD_1`, LOD budget overrun, LOD material mismatch, embedded textures, bad URIs, unknown surfaces, missing `extras.surface`, private flags, uncooked generator, >12 hulls, thin/flat solids, cooker report defects, broken manifests, >3 MB budget, determinism byte-flip, and `bmesh` watertight guards).
- **Committed size:** `~2.86 MB` (`<= 3.00 MB` budget).

### Proposed `assets/CREDITS.md` Row (for PR text)

```markdown
| `tools/props/out/{mooring_post,iron_ring,chest,sack,net_with_floats,oars,handcart,ladder,anchor}.*` | Generated by `tools/props/make_quay.py` (headless Blender `bpy==5.3.1`, shared surfaces in `assets/surfaces/`) | This project | Original | Cooked via `tools/cooker` |
```

---

## Visual Verification Sheets

![Batch 2 Quay Props 1:1 Scale Lineup](quay_lineup.jpg)

![Batch 2 Quay Props Close-up Contact Sheet](quay_closeups.jpg)
