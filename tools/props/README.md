# Maritime Props Workshop (`tools/props/`)

Deterministic headless Blender (`bpy==5.3.1`, CPU-only, zero downloads) procedural prop generators for the ship and harbor (Milestone 2 `L11b`). Every prop brings **zero textures of its own** and uses exclusively the shared surface library in [`assets/surfaces/`](../../assets/surfaces/README.md) (`surface:<name>[/<variant>]`).

## Quick Start

Generate and cook all 10 Batch-1 deck props into `tools/props/out/` in one command (raw GLBs go to gitignored `out/props/deck/`, committed recipes to `tools/props/recipes/`, cooked `.glb`/`.astc.glb`/`.model.ron`/`.report.json` to `tools/props/out/`):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/make.py --batch deck --cook
```

Verify 100% byte-identical determinism across two independent full runs (all 10 raw GLBs + all 40 cooked files):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/make.py --batch deck --cook --check-determinism
```

Run the automated geometry (watertightness, non-paper-thin, outward winding, rounded LOD0 edges), surface-link, collision-solid, cooker-report, and 3 MB budget verification suite — plus the negative-case test suite proving every check catches a damaged mesh/prop:

```sh
python3 tools/props/verify.py
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/test_verify.py -v
```

Render the Cycles CPU scale lineup (`deck_lineup.jpg`) and close-up contact sheet (`deck_closeups.jpg`):

```sh
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/render.py \
  --raw-dir out/props/deck \
  --lineup tools/props/deck_lineup.jpg \
  --closeups tools/props/deck_closeups.jpg
```

---

## Coordinate System, Origins & Shared Surfaces

- **Axes & Units:** glTF 2.0 / Bevy standard (`+X` right, `+Y` up, `-Z` forward), real metres.
- **Origin Convention:** Every prop's origin `(0, 0, 0)` sits where it physically stands, seats, or hangs:
  - **Standing on deck (`y = 0` at bottom center):** `cleat`, `rope_coil`, `bucket`, `lantern`, `barrel`, `grating`.
  - **Hanging from top hook (`y = 0` at inside crown of hook, body hangs in `-Y`):** `single_block`, `double_block`.
  - **Anchored at deck/channel chainplate (`y = 0` at bottom of chainplate eye, extends in `+Y`):** `deadeye_pair`.
  - **Seated in pinrail (`y = 0` at underside of shoulder collar; shaft in `-Y`, handle in `+Y`):** `belaying_pin`.
- **UVs & Weathering (`TEXCOORD_0`, `TEXCOORD_1`):**
  - `TEXCOORD_0` is scaled in real metres divided by `surface.size` from `assets/surfaces/<name>.surface.json` (matching `tools/cooker/src/detail.mjs`), with wood grain oriented along `u` for `spar` and along `v` for `deck`.
  - `TEXCOORD_1` encodes `(piece_id, wear_grime)` per vertex for `crates/eng-bevy/src/surface/surface.wesl` (`x` = deterministic per-stave/per-plank variation in `[0.05, 0.95]`, `y` = `0.50` plain, `< 0.50` recessed crevice grime, `> 0.50` beveled edge wear).
- **Zero Own Textures:** Every material is named `surface:<name>` or `surface:<name>/<variant>` (using tints matching `tools/cooker/src/detail.mjs`):
  - `surface:spar`, `surface:spar/dark` (lignum vitae `[0.42, 0.30, 0.20]`)
  - `surface:deck`, `surface:iron`, `surface:iron/glass` (`[0.34, 0.44, 0.46]`)
  - `surface:copper`, `surface:rope`, `surface:rope/tarred` (`[0.16, 0.12, 0.09]`), `surface:canvas`
- **No Duplication with `make-shore.mjs`:** `origin/m2/l11c-shore:tools/cooker/make-shore.mjs` bakes static beach posts, beach barrels, a beach coil, a clinker boat, and a drying net directly into `beach.glb`; `tools/props/` builds standalone, high-craft reusable deck assets with beveled staves, pierced deadeyes, multi-LOD manifests, and tight convex collision hulls.

---

## Batch 1: Deck Props — Historical Dimensions & Budgets

All 10 props are proportioned for a late-18th / early-19th century 14-gun Royal Navy brig-sloop (matching the 30 m brig in `tools/cooker/make-ship.mjs`).

| Prop | Real Dimensions (W × H × D, m) | Origin `(0, 0, 0)` | LOD0 Tris (`<=6000`) | LOD1 Tris (`<=1500`) | LOD2 Tris (`<=300`) | Colliders (`<=12`) | Cooked GLB | Shared Surfaces |
|---|---:|---|---:|---:|---:|---:|---:|---|
| `single_block` | `0.17 × 0.40 × 0.10` | Inside crown of top hook | 2,304 | 900 | 244 | 2 | 128.6 KB | `iron`, `rope/tarred`, `spar`, `spar/dark` |
| `double_block` | `0.22 × 0.48 × 0.17` | Inside crown of top hook | 2,948 | 1,120 | 244 | 2 | 157.9 KB | `iron`, `rope/tarred`, `spar`, `spar/dark` |
| `deadeye_pair` | `0.30 × 1.06 × 0.17` | Bottom of chainplate eye | 3,084 | 916 | 188 | 4 | 185.0 KB | `iron`, `rope/tarred`, `spar/dark` |
| `cleat` | `0.41 × 0.12 × 0.10` | Bottom center of sole | 792 | 384 | 64 | 3 | 77.7 KB | `iron`, `spar` |
| `belaying_pin` | `0.05 × 0.41 × 0.05` | Underside of collar seat | 960 | 280 | 96 | 2 | 42.6 KB | `spar` |
| `rope_coil` | `0.56 × 0.07 × 0.54` | Bottom center on deck | 2,976 | 990 | 252 | 1 | 123.5 KB | `rope` |
| `bucket` | `0.32 × 0.45 × 0.31` | Bottom chime center | 1,708 | 506 | 208 | 5 | 103.3 KB | `deck`, `iron` |
| `lantern` | `0.23 × 0.45 × 0.20` | Bottom plinth center | 1,512 | 760 | 180 | 3 | 127.4 KB | `canvas`, `copper`, `iron`, `iron/glass` |
| `barrel` | `0.58 × 0.78 × 0.56` | Bottom chime center | 2,824 | 1,016 | 232 | 3 | 166.3 KB | `deck`, `iron`, `spar` |
| `grating` | `1.20 × 0.09 × 0.90` | Bottom frame center | 1,216 | 768 | 132 | 1 | 91.8 KB | `deck`, `iron` |

### Published Historical References & Proportions

1. **`single_block` (8-inch Single-Sheave Block):**
   - *David Steel, The Elements and Practice of Rigging and Seamanship (1794), Vol. I (Blockmaking)*: block shell length ≈ 3× rope circumference; an 8-inch (`0.203 m`) elm shell serves 2.5–3" circ running rigging (~22–25 mm dia) with a lignum-vitae sheave (`0.137 m` dia, `0.032 m` thick), iron pin, tarred hemp strop with seizing and iron thimble, forged iron hook, and lower becket eye.
2. **`double_block` (10-inch Double-Sheave Block):**
   - *Steel (1794)* & *James Lees, The Masting and Rigging of English Ships of War, 1625–1860 (1979)*: 10-inch (`0.254 m`) elm double block with outer cheeks + central partition cheek (`0.158 m` total thickness), twin grooved lignum-vitae sheaves (`0.171 m` dia), iron pin, heavy tarred strop, seizing, thimble, forged iron hook, and becket.
3. **`deadeye_pair` (10-inch Shroud Deadeyes & 3-Part Lanyard):**
   - *Lees (1979)* & *Steel (1794)*: Lower shrouds on a brig-sloop use 10-inch (`0.254 m` dia, `0.122 m` thick) oblate lignum-vitae deadeyes scored for binding and bored with 3 flared lanyard holes in a triangle — **point-up on the lower deadeye and point-down on the upper deadeye** per Admiralty regulation. Lower deadeye bound in forged iron strop + chainplate eye (`y = 0`); upper deadeye turned into a tarred shroud with throat and quarter seizings; 25 mm tarred hemp lanyard rove continuously through all three hole pairs with stopper knot (`~0.56 m` drift between deadeye centers).
4. **`cleat` (16-inch Horned Timber Cleat):**
   - *Wolfram zu Mondfeld, Historic Ship Models (1989)* & *Brian Lavery, The Arming and Fitting of English Ships of War, 1600–1815 (1987)*: Oak/ash deck and bulwark sheet/belaying cleat, `0.42 m` tip-to-tip, `0.118 m` tall, `0.096 m` wide mounting sole, undercut waist for figure-eight turns, gently upturned tapered beveled horns, bolted with two forged iron square-headed bolts and washers.
5. **`belaying_pin` (16-inch Turned Hardwood Belaying Pin):**
   - *Lees (1979)* & *Mondfeld (1989)*: Standard Royal Navy turned ash/locust belaying pin (`16 inches = 0.406 m` total length), `0.215 m` lower tapered shaft (`28 mm → 22 mm` dia), `47 mm` dia turned collar seated on pinrail top (`y = 0`), and `0.191 m` ergonomic baluster handle and pommel above the rail.
6. **`rope_coil` (2-Layer Laid Hemp Running-Rigging Coil):**
   - *Steel (1794)* & *Mondfeld (1989)*: 3-inch circumference (`25 mm` dia) natural hemp running rigging flemished/coiled neatly on deck (`0.56 m` outer dia, 2 stacked layers + tucked bitter end), with 3-strand helical ridge profile on LOD0.
7. **`bucket` (Royal Navy Coopered Oak Deck Bucket):**
   - *Lavery (1987)* & *Royal Museums Greenwich (RMG) collection*: Tapered 12-stave oak fire/wash bucket (`0.30 m` body height, `0.23 m` base dia, `0.30 m` rim dia, `17 mm` real stave thickness), recessed oak bottom head, 2 beveled forged iron hoops with riveted lap joints, opposing iron lug ears, and arched forged iron bail handle.
8. **`lantern` (18th-Century Hexagonal Naval Deck / Poop Lantern):**
   - *Lavery (1987)* & *RMG Greenwich naval hand/deck lantern records*: `0.45 m` overall height (`0.23 m` across base), stepped beveled hexagonal forged-iron plinth, 6 corner stanchions (`14 mm` thick) + horizontal guard ring, 6 solid `6 mm`-thick beveled glazing panes (`surface:iron/glass`), interior turned copper candle dish (`surface:copper`) and tallow candle (`surface:canvas`), ribbed pyramidal vented hood with copper crown turret, and top iron carrying ring.
9. **`barrel` (Royal Navy 32-Gallon Provision Barrel):**
   - *Lavery (1987)* & *RMG Victualling Board cask standards*: Standard naval provision barrel (`31 inches = 0.78 m` tall, `18 inches = 0.46 m` head dia, `22 inches = 0.56 m` bilge dia), 16 individual coopered oak staves (`24 mm` wall thickness, beveled chime and longitudinal seams), recessed top and bottom oak heads, tapered oak bilge bung stopper, and 6 beveled forged iron hoops with riveted lap joints.
10. **`grating` (18th-Century Oak Main-Hatch Grating Section):**
    - *Lavery (1987)*, *Mondfeld (1989)* & *Steel (1794)*: Removable oak hatch grating panel (`1.20 m × 0.90 m × 0.078 m`), beveled perimeter frame (`76 mm` wide), interlocking half-lapped oak battens and ledges (`40 mm` wide × `50 mm` deep) yielding ~`72 mm` square ventilation openings (narrow enough to prevent catching a sailor's heel), fitted with two flush forged iron lifting rings and plates.

---

## Finished Files, Collision Hulls & `tools/cooker` Integration

- Cooked deliverables live in `tools/props/out/` (`<prop>.glb`, `<prop>.astc.glb`, `<prop>.model.ron`, `<prop>.report.json` for each of the 10 props).
- Each prop generates a companion `<prop>.solids.json` in `tools/cooker`'s exact `readySolid` schema (`{"box": {"at", "half"}}` / `{"hull": [[x,y,z], ...]}` in glTF Y-up metres, strictly `1..5 <= 12` convex pieces per prop, all verified non-flat with thickness `>= 4 mm`).
- Committed recipes live in `tools/props/recipes/<prop>.cook.json` and `tools/props/recipes/<prop>.solids.json`.
  - Note: On `origin/main`, `tools/cooker/src/cook.mjs` accepts `solids` inside `ship` recipes; top-level `solids` for static props was introduced on `origin/m2/l11c-shore`. Once `m2/l11c-shore` lands in `main`, adding `"solids": "<prop>.solids.json"` to each `<prop>.cook.json` automatically populates `colliders: Compound(...)` in `<prop>.model.ron`.
- Every prop uses identical material node sets across `_LOD0`, `_LOD1`, and `_LOD2` (one primitive per node) so `tools/cooker/src/lods.mjs` assigns exact LOD nodes with zero LOD1-into-LOD2 fallback leakage.

### Proposed `assets/CREDITS.md` Row (for PR text)

```markdown
| `tools/props/out/*` | Generated by `tools/props/make.py` (headless Blender `bpy==5.3.1`, shared surfaces in `assets/surfaces/`) | This project | Original | Cooked via `tools/cooker` |
```

---

## Visual Verification Sheets

![Batch 1 Deck Props 1:1 Scale Lineup](deck_lineup.jpg)

![Batch 1 Deck Props Close-up Contact Sheet](deck_closeups.jpg)
