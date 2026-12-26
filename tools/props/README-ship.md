# Batch 3 — Ship Hero Fittings (`tools/props/`)

Seven circa-1800 warship fittings built procedurally in headless Blender (`bpy==5.3.1`, CPU only, zero downloads), exported with shared PBR surface names from `assets/surfaces/*.surface.json` (zero embedded textures), and cooked via `tools/cooker/cook.mjs`.

All files in this batch use **strictly Ship-scoped paths** (`tools/props/ship/`, `tools/props/make_ship.py`, `tools/props/test_ship.py`, `tools/props/README-ship.md`, `tools/props/ship_lineup.jpg`, `tools/props/ship_closeups.jpg`, and unique prop names under `tools/props/out/<prop>.*`) so there is zero filename collision with Batch 1 (`deck/`) or Batch 2 (`quay/`).

## Deliverables & Exact Measurements

| Prop | Real Dimensions (W × H × D, m) | Origin `(0, 0, 0)` | LOD0 (`<=6000`) | LOD1 (`<=1500`) | LOD2 (`<=300`) | Colliders (`<=12`) | Raw GLB | Shared Surfaces |
|---|---:|---|---:|---:|---:|---:|---:|---|
| `ships_bell` | `0.84 × 1.49 × 0.46` | Bottom center of belfry plinth | 3,024 | 1,302 | 272 | 5 | 185.6 KB | `copper/bronze`, `iron`, `rope`, `spar`, `spar/dark` |
| `wheel` | `1.42 × 1.64 × 0.90` | Bottom center of deck bed frame | 4,420 | 832 | 288 | 6 | 222.8 KB | `copper/brass`, `iron`, `rope`, `spar`, `spar/dark` |
| `binnacle` | `0.93 × 1.33 × 0.56` | Bottom center of cabinet plinth | 1,968 | 892 | 180 | 4 | 163.6 KB | `canvas`, `copper/brass`, `iron`, `iron/glass`, `spar`, `spar/dark` |
| `capstan` | `1.06 × 1.20 × 1.06` | Bottom center of pawl bed | 3,904 | 912 | 192 | 4 | 247.3 KB | `copper/bronze`, `iron`, `spar`, `spar/dark` |
| `pump` | `0.45 × 1.43 × 1.61` | Bottom center of coaming flange | 2,384 | 1,058 | 132 | 5 | 158.8 KB | `deck`, `iron`, `spar`, `spar/dark` |
| `boat_on_chocks` | `1.66 × 1.16 × 4.96` | Deck center between chocks | 3,236 | 1,100 | 124 | 6 | 203.8 KB | `deck`, `iron`, `painted/ochre`, `spar/dark` |
| `boat_hook` | `0.24 × 2.96 × 0.06` | Bottom butt end of ash shaft | 1,280 | 482 | 188 | 2 | 87.9 KB | `iron`, `spar` |

- Exported Y-up (`export_yup=True`), watertight closed manifold shells, outward winding, beveled light-catching edges (`<= 15–18%` sharp `>= 75°` edges on LOD0), minimum part thickness `>= 4 mm`.
- Identical material node sets across `_LOD0`, `_LOD1`, and `_LOD2` so `tools/cooker/src/lods.mjs` assigns exact LOD nodes with zero fallback leakage.
- Determinism: `make_sphere` avoids non-deterministic `bmesh.ops.create_uvsphere` by building latitude/longitude rings explicitly.
- Bevy load check (`cooker-load-check poses` via `/tmp/cargo-target-lane5-props/debug/cooker-load-check`): all 7 props (`.glb` and `.astc.glb`, 14 files) load in real Bevy 0.20.1 with max error `0.0006–0.0008 mm`.

## Historical & Museum References

1. **`ships_bell`** — Late-18th/early-19th c. Royal Navy ~18-inch cast-bronze bell in a turned-oak belfry frame with iron yoke straps, clapper ball, and knotted laid-hemp lanyard. *Ref:* Brian Lavery, *The Arming and Fitting of English Ships of War, 1600–1815* (1987); HMS *Victory* belfry & Royal Museums Greenwich (RMG) ship's bell collection.
2. **`wheel`** — Double-rimmed 8-spoked wooden steering wheel (~54 in / `1.42 m` handle tip-to-tip, axle `0.92 m` high) with turned baluster spokes, brass-capped king spoke, reinforcing brass rim band, coiled tiller-rope drum barrel, and twin scrolled stanchions. *Ref:* Lavery (1987); Wolfram zu Mondfeld, *Historic Ship Models* (1989); HMS *Victory* quarterdeck double wheel.
3. **`binnacle`** — Circa-1800 three-compartment timber compass cabinet with paneled locker doors, iron hinges/latches, twin slanted viewing hoods with thick beveled glazing (`surface:iron/glass`), interior brass compass bowls and cards (`surface:canvas`), central lamp housing, and turned brass chimney flue & vent cowls. *Ref:* Lavery (1987); RMG binnacle collection (c. 1790–1810).
4. **`capstan`** — Vertical oak barrel capstan with chamfered pawl bed, 16-tooth forged-iron pawl rim and twin hinged pawl dogs, 8 beveled vertical whelps with surge waist and chocks, upper/lower iron binding bands, drumhead with 8 recessed square capstan-bar pigeonholes, and bronze spindle boss cap. *Ref:* Lavery (1987); Mondfeld (1989); HMS *Victory* jeer/main capstan proportions.
5. **`pump`** — Hollowed elm-tube common/bilge pump with chamfered coaming flange, 3 iron barrel hoops, flared cistern head bound by a riveted forged-iron cistern band, thick planked timber discharge spout with iron mouth strap, twin iron fulcrum cheek standards, pivoted forged-iron brake lever with turned oak grip, and iron spear rod plunging into the bore. *Ref:* Lavery (1987); Thomas J. Oertling, *Ships' Bilge Pumps* (1996).
6. **`boat_on_chocks`** — 16-ft (`4.88 m × 1.62 m`) carvel-planked ship's jolly boat seated flush on curved oak deck chocks cut directly from the hull contour equation; real `32 mm` hull planking thickness, solid wineglass transom stern, outer keel and curved stempost, gunwale rubbing rails, 9 bent-oak interior ribs, floorboards, 5 beveled thwarts with lodging knees, stern-sheets bench, bow breast hook, and iron lifting ringbolts. *Ref:* W. E. May, *The Boats of Men-of-War* (1974); RMG ship's boat plans.
7. **`boat_hook`** — ~10-ft (`2.96 m`) tapered ash pole with iron butt ferrule, riveted conical iron socket, chamfered pushing spike, curved double-pronged forged iron grabbing hooks, and safety ball tips. *Ref:* Lavery (1987); Mondfeld (1989).

## Commands

```bash
# Generate raw GLBs, cook via tools/cooker, and verify byte-exact determinism (raw + cooked)
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/make_ship.py --cook --check-determinism --json /tmp/ship-summary.json

# Render 1:1 lineup (beside 1.8 m reference figure) and 0.5 m close-up contact sheet
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/ship/render_ship.py --raw-dir /tmp/props-ship-raw --summary /tmp/ship-summary.json --samples 24

# Run automated verification + 9 damaged-mesh negative tests
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/test_ship.py -v
```

Recipes and companion `.solids.json` collision files (2–6 convex solids each, in `tools/cooker`'s `readySolid` glTF Y-up schema) live in `tools/props/ship/recipes/`. Cooked deliverables (`.glb`, `.astc.glb`, `.model.ron`, `.report.json`) live in `tools/props/out/`.

## Proposed `assets/CREDITS.md` Row

```markdown
| `tools/props/out/{ships_bell,wheel,binnacle,capstan,pump,boat_on_chocks,boat_hook}.*` | Generated by `tools/props/make_ship.py` (headless Blender `bpy==5.3.1`, shared surfaces in `assets/surfaces/`) | This project | Original | Cooked via `tools/cooker` |
```

## Visual Verification

![Batch 3 Ship Hero Fittings 1:1 Scale Lineup](ship_lineup.jpg)

![Batch 3 Ship Hero Fittings Close-up Contact Sheet](ship_closeups.jpg)
