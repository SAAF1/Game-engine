# Land Building Interior & Timberwork Props (`tools/props-interior/`)

Deterministic headless Blender (`bpy==5.3.1`, CPU-only, zero downloads) procedural prop generators for circa-1800 coastal cottage and workshop interiors and architectural timberwork. Every prop brings **zero textures of its own** and uses exclusively the shared surface library in [`assets/surfaces/`](../../assets/surfaces/README.md) (`surface:<name>[/<variant>]`).

## Quick Start

Generate and cook all 8 interior & timberwork props into `tools/props-interior/out/` in one command (raw GLBs go to gitignored `out/props-interior/interior/`, committed recipes to `tools/props-interior/recipes/`, cooked `.glb`/`.astc.glb`/`.model.ron`/`.report.json` to `tools/props-interior/out/`):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-interior/make.py --batch interior --cook
```

Verify 100% byte-identical determinism across two independent full runs (all 8 raw GLBs + all 32 cooked files):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-interior/make.py --batch interior --cook --check-determinism
```

Run the automated geometry (watertightness, non-paper-thin, outward winding, rounded LOD0 edges), surface-link, collision-solid, cooker-report, and 3 MB budget verification suite — plus the negative-case test suite proving every check catches a damaged mesh/prop:

```sh
python3 tools/props-interior/verify.py
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-interior/test_verify.py -v
```

Render the Cycles CPU scale lineup (`interior_lineup.jpg`) and close-up contact sheet (`interior_closeups.jpg`):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props-interior/render.py \
  --raw-dir out/props-interior/interior \
  --summary out/props-interior/interior/summary.json \
  --lineup tools/props-interior/interior_lineup.jpg \
  --closeups tools/props-interior/interior_closeups.jpg
```

---

## Coordinate System, Origins & Shared Surfaces

- **Axes & Units:** glTF 2.0 / Bevy standard (`+X` right, `+Y` up, `-Z` forward), real metres.
- **Origin Convention:** Every prop's origin `(0, 0, 0)` sits where it physically stands or mounts, with its decorative front facing `-Z`:
  - **Standing on floor (`y = 0` at bottom center):** `workbench`, `plank_table`, `timber_bench`, `stool`, `shelving_rack`, `door_plank`, `hearth_surround`.
  - **Mounted on wall opening (`y = 0` at underside center of window sill):** `window_shutter`.
- **UVs & Weathering (`TEXCOORD_0`, `TEXCOORD_1`):**
  - `TEXCOORD_0` is scaled in real metres divided by `surface.size` from `assets/surfaces/<name>.surface.json` (matching `tools/cooker/src/detail.mjs`), with wood grain oriented along `u` for `spar` and along `v` for `deck`/`painted`.
  - `TEXCOORD_1` encodes `(piece_id, wear_grime)` per vertex for `crates/eng-bevy/src/surface/surface.wesl` (`x` = deterministic per-plank/per-stone variation in `[0.05, 0.95]`, `y` = `0.50` plain, `< 0.50` recessed crevice grime, `> 0.50` beveled edge wear).
- **Zero Own Textures:** Every material uses ONLY shared surface names from `assets/surfaces/*.surface.json`:
  - `surface:spar`, `surface:spar/dark` (`[0.46, 0.33, 0.22]` aged/smoked oak)
  - `surface:deck`, `surface:deck/stone` (`[0.56, 0.54, 0.50]` dressed cottage limestone), `surface:deck/soot` (`[0.24, 0.22, 0.20]` soot-darkened hearth fireback)
  - `surface:painted/shutter` (`[0.28, 0.39, 0.33]` weathered coastal sage-green shutters)
  - `surface:iron`, `surface:iron/glass` (`[0.34, 0.44, 0.46]` thick crown-glass panes)

---

## Interior & Timberwork Props — Historical Dimensions & Budgets

| Prop | Real Dimensions (W × H × D, m) | Origin `(0, 0, 0)` | LOD0 Tris (`<=6000`) | LOD1 Tris (`<=1500`) | LOD2 Tris (`<=300`) | Colliders (`<=12`) | Cooked GLB | Shared Surfaces |
|---|---:|---|---:|---:|---:|---:|---:|---|
| `workbench` | `1.80 × 0.89 × 0.71` | Floor center | 1,376 | 624 | 180 | 5 | 108.0 KB | `deck`, `iron`, `spar`, `spar/dark` |
| `plank_table` | `1.65 × 0.76 × 0.78` | Floor center | 800 | 496 | 48 | 4 | 74.4 KB | `spar`, `spar/dark` |
| `timber_bench` | `1.45 × 0.46 × 0.32` | Floor center | 516 | 320 | 48 | 4 | 53.3 KB | `spar`, `spar/dark` |
| `stool` | `0.36 × 0.48 × 0.38` | Floor center | 1,684 | 476 | 124 | 4 | 87.3 KB | `spar`, `spar/dark` |
| `shelving_rack` | `1.23 × 1.72 × 0.44` | Floor center | 1,496 | 392 | 132 | 6 | 107.0 KB | `deck`, `iron`, `spar`, `spar/dark` |
| `door_plank` | `0.94 × 1.96 × 0.14` | Threshold center | 1,324 | 612 | 60 | 2 | 99.6 KB | `iron`, `spar`, `spar/dark` |
| `window_shutter` | `1.90 × 1.24 × 0.56` | Underside of sill center | 1,404 | 416 | 132 | 3 | 117.3 KB | `iron`, `iron/glass`, `painted/shutter`, `spar`, `spar/dark` |
| `hearth_surround` | `1.82 × 1.48 × 0.64` | Floor center of hearth | 1,874 | 614 | 136 | 5 | 125.7 KB | `deck/soot`, `deck/stone`, `iron`, `spar`, `spar/dark` |

### Published Historical References & Proportions

1. **`workbench` (18th-Century Joiner's Oak Workbench):**
   - *André-Jacob Roubo, L'Art du Menuisier (1769)* & *Joseph Moxon, Mechanick Exercises (1703)*: Heavy `1.80 m × 0.85 m × 0.62 m` laminated 3-plank oak top (`84 mm` thick) with rear tool well & back lip, four `92 mm` mortised square legs with drawbore oak pegs, twin lower stretchers & deck-plank shelf, proud wooden planing stop, and front-left tapered dark-oak leg-vise chop with forged iron screw hub, sliding tommy bar, and lower guide bar.
2. **`plank_table` (Pegged Oak Trestle / Refectory Table):**
   - *Victor Chinnery, Oak Furniture: The British Tradition (1979)* & *Wallace Nutting, Furniture Treasury (1928)*: `1.65 m × 0.76 m × 0.78 m` vernacular cottage table with three `44 mm`-thick beveled oak planks, twin arched-foot trestle standards with diagonal knee braces and bolsters, and a heavy central through-stretcher pinned externally by tapered dark-oak tusk wedges.
3. **`timber_bench` (Rough-Hewn Pegged Oak Form / Bench):**
   - *Chinnery (1979)*: Matching `1.45 m × 0.46 m × 0.32 m` cottage bench with twin-plank beveled seat, splayed Gothic-notched oak slab legs, front/back apron rails, and tusk-wedged lower through-stretcher.
4. **`stool` (Three-Legged Turned Workshop / Milking Stool):**
   - *Chinnery (1979)* & *Roy Underhill, The Woodwright's Shop (1981)*: `0.34 m` seat diameter × `0.48 m` tall three-legged stool (stable on uneven stone or timber floors), turned bullnose dished oak seat with three proud wedged dark-oak through-tenons, three splayed turned baluster oak legs, and triangular turned stretchers.
5. **`shelving_rack` (Workshop Timber Plank Shelf Rack):**
   - *Moxon (1703)* & *18th-century dockyard/workshop storage racks*: `1.20 m × 1.72 m × 0.40 m` four-tier timber rack with chamfered `56 mm` oak corner posts, beveled twin-plank `surface:deck` shelves on side cleats with rear retaining lips, rear diagonal dark-oak X-braces, and forged iron corner tie bolts.
6. **`door_plank` (Ledged-and-Braced Oak Plank Cottage Door):**
   - *Charles Innocent, The Development of English Building Construction (1916)* & *Brian Lavery, The Arming and Fitting of English Ships of War, 1600–1815 (1987)*: `0.92 m × 1.96 m` five-plank V-jointed chamfered oak door (`36 mm` planks) backed by three horizontal ledges and two rising compression braces, fitted on the front with two forged iron spear-tip strap hinges with cylindrical knuckles and wrought rivets plus a Suffolk thumb-latch handle and rear fall-bar.
7. **`window_shutter` (Framed Mullioned Cottage Window with Hinged Shutters):**
   - *Innocent (1916)* & *Weald & Downland Living Museum timber casement records*: `1.16 m × 1.24 m` oak window frame (`1.90 m` overall span with shutters open), projecting drip-edge sill, central oak mullion & twin horizontal transoms framing 6 solid `10 mm`-thick beveled crown-glass panes (`surface:iron/glass`), and twin ledged wooden coastal sage-green exterior shutters (`surface:painted/shutter`) hung open on forged iron strap hinges and pintles.
8. **`hearth_surround` (Dressed Stone Cottage Fireplace Surround with Oak Lintel & Pot-Crane):**
   - *Innocent (1916)* & *R.J. Brown, English Farmhouses / Cottage Hearths (1982)*: `1.68 m` (`1.82 m` at mantel) × `1.48 m × 0.64 m` cottage hearth built from a 3-flagstone beveled hearth slab, 5-course alternating ashlar stone jamb piers (`surface:deck/stone`), soot-darkened splayed inner fire-cheeks and recessed fireback (`surface:deck/soot`), massive rough-hewn dark-oak bressummer lintel beam (`210 mm` deep), projecting oak mantel shelf, upper stone breast frieze, and swinging forged iron hearth pot-crane with curved brace strut, wall pintles, and hanging trammel hook.

---

### Proposed `assets/CREDITS.md` Row (for PR text)

```markdown
| `tools/props-interior/out/*` | Generated by `tools/props-interior/make.py` (headless Blender `bpy==5.3.1`, shared surfaces in `assets/surfaces/`) | This project | Original | Cooked via `tools/cooker` |
```

---

## Visual Verification Sheets

![Interior & Timberwork Props 1:1 Scale Lineup](interior_lineup.jpg)

![Interior & Timberwork Props Close-up Contact Sheet](interior_closeups.jpg)
