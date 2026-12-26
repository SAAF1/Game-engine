# Unified Procedural Maritime, Harbor, Gun-Crew & Land Props (`tools/props/`)

Unified, deterministic headless Blender (`bpy==5.3.1`, CPU-only) prop generator, verifier, Cycles PBR preview renderer, and positive/negative test suite covering **52 procedural props across 7 batches** (`deck`, `quay`, `ship`, `interior`, `harbor`, `gun_crew`, `land`). Zero downloaded models, zero embedded textures.

## Architecture & Modular Layout

- [`common.py`](./common.py) — Shared deterministic `bmesh` geometry primitives, metre-scale UV & `TEXCOORD_1` wear/piece-ID mapping, watertight/outward checks, convex collision helpers, shared surface tint table, and glTF 2.0 + cooker recipe exporter.
- [`registry.py`](./registry.py) — Modular batch registry exporting all 7 batches (`deck`, `quay`, `ship`, `interior`, `harbor`, `gun_crew`, `land`) with both `bpy` builder loading (`discover_batches()`) and `bpy`-free AST order discovery (`discover_batch_orders()`) so verification and tests run under plain Python 3 as well as Blender Python.
- [`make.py`](./make.py) — Single CLI builder (`--batch deck|quay|ship|interior|harbor|gun_crew|land|all`, `--cook`, `--check-determinism`).
- [`verify.py`](./verify.py) — Single verifier checking watertight closed shells, outward normals, non-paper-thin spans (`>= 4 mm`), beveled light-catching edges (`<= 15%` sharp `>= 85 deg` on LOD0), finite `POSITION`/`NORMAL`/`TEXCOORD_0`/`TEXCOORD_1`, grounded origins (`min_y = 0` for standing props; hook/collar origin for hanging/pinrail props), shared `assets/surfaces/*.surface.json` allowlist with zero embedded textures, `LOD0 <= 6000` / `LOD1 <= 1500` / `LOD2 <= 300`, monotonic LOD counts, `1..12` convex colliders baked into `.model.ron` as `Compound`, cooker reports, preview sheets, and committed size budgets.
- [`render.py`](./render.py) — Single Cycles CPU PBR renderer binding real `assets/surfaces/scans/*_{diff,nor,arm}.webp` maps with exact `tools/cooker/src/surfaces.mjs` linear grading (zero bare clay) to produce `renders/<batch>_lineup.jpg` (beside a `1.80 m` reference figure) and `renders/<batch>_closeups.jpg`.
- [`test_verify.py`](./test_verify.py) — Unified positive + 24 explicit damaged-mesh/defect negative tests (`unittest`).
- `deck/`, `quay/`, `ship/`, `interior/`, `harbor/`, `gun_crew/`, `land/` — Per-batch procedural prop builders.
- `recipes/` — Committed `<prop>.cook.json` and `<prop>.solids.json` recipes for all 52 props.
- `out/` — Cooked `<prop>.glb` (BC7), `<prop>.astc.glb` (ASTC), `<prop>.model.ron` (with baked `Compound` colliders), and `<prop>.report.json` for all 52 props.
- `renders/` — Scale lineups and close-up inspection sheets for all 7 batches (14 JPEGs).

## Conventions

- **Axes & Units:** glTF 2.0 / Bevy right-handed Y-up (`+X` right, `+Y` up, `-Z` forward), real SI metres.
- **Origin `(0, 0, 0)`:** Standing props (49/52) sit flush at `min_y = 0.000 m`. Three rigging/rail props follow `TASK-props.md` ("origin where it stands or hangs"): `single_block` and `double_block` hang from the inside crown of their top iron hook (`max_y = 0`), and `belaying_pin` seats at the underside of its waist collar (`y = 0`).
- **Shared Surfaces Only:** Every material is `surface:<base>[/<variant>]` referencing `assets/surfaces/*.surface.json` (`canvas`, `copper`, `deck`, `iron`, `painted`, `rope`, `slate`, `spar`, `stone`, `tarred`; plus `rock`, `pebbles`, `turf` registered in `common.py`). Zero embedded images.

## Props, Dimensions, Budgets & Named Historical References

### Batch 1 — Deck (`deck/`, 10 props)

Visual sheets: [`renders/deck_lineup.jpg`](./renders/deck_lineup.jpg) · [`renders/deck_closeups.jpg`](./renders/deck_closeups.jpg)

| Prop | Size `(W x H x D m)` | Origin `(0,0,0)` | LOD0 / LOD1 / LOD2 Tris | Colliders | Shared Surfaces | Named Historical Reference |
|---|---:|---|---:|---:|---|---|
| `single_block` | `0.17 x 0.40 x 0.10` | Top hook crown | `2,304 / 900 / 244` | `2` | `iron`, `rope/tarred`, `spar`, `spar/dark` | Steel, *Elements and Practice of Rigging and Seamanship* (1794); Lees, *Masting and Rigging of English Ships of War* (1979) — 10-inch single elm shell, lignum vitae sheave, tarred strop & hook |
| `double_block` | `0.22 x 0.48 x 0.17` | Top hook crown | `2,948 / 1,120 / 244` | `2` | `iron`, `rope/tarred`, `spar`, `spar/dark` | Steel (1794); Lees (1979) — 12-inch double tackle block with twin mortises, lignum vitae sheaves, iron pin & forged hook |
| `deadeye_pair` | `0.30 x 1.06 x 0.17` | Chainplate eye base | `3,084 / 916 / 188` | `4` | `iron`, `rope/tarred`, `spar/dark` | Lees (1979); Mondfeld, *Historic Ship Models* (1989) — 11-inch lignum vitae 3-hole deadeye pair with iron strops and 3-part tarred lanyard |
| `cleat` | `0.41 x 0.12 x 0.10` | Sole center | `792 / 384 / 64` | `3` | `iron`, `spar` | Harland, *Seamanship in the Age of Sail* (1984) — 16-inch staghorn timber belaying cleat with forged mounting bolts |
| `belaying_pin` | `0.05 x 0.41 x 0.05` | Waist collar seat | `960 / 280 / 96` | `2` | `spar` | Lees (1979); Goodwin, *Construction and Fitting of the English Man of War* (1987) — 16-inch turned ash fife-rail belaying pin |
| `rope_coil` | `0.56 x 0.07 x 0.54` | Deck center | `2,976 / 990 / 252` | `1` | `rope` | Harland (1984) — Flemish-coiled 3-strand hawser-laid hemp deck fall |
| `bucket` | `0.32 x 0.45 x 0.31` | Bottom chime | `1,708 / 506 / 208` | `5` | `deck`, `iron` | Royal Navy Victualling Board; NMM Greenwich — 14-stave coopered oak draw bucket with iron bands & forged bail handle |
| `lantern` | `0.23 x 0.45 x 0.20` | Plinth center | `1,512 / 760 / 180` | `3` | `canvas`, `copper`, `iron`, `iron/glass` | NMM Greenwich circa-1800 ship's deck lantern — hexagonal iron cage, protective guard bars, glazed panes, copper smoke hood & bail ring |
| `barrel` | `0.58 x 0.78 x 0.56` | Bottom chime | `2,824 / 1,016 / 232` | `3` | `deck`, `iron`, `spar` | Royal Navy Victualling Board (36-gallon barrel / half-hogshead, ~31 in high) — 16 bilged oak staves, recessed heads, 6 iron hoops & bung |
| `grating` | `1.20 x 0.09 x 0.90` | Frame center | `1,216 / 768 / 132` | `1` | `deck`, `iron` | Goodwin (1987); Lavery, *Arming and Fitting of English Ships of War* (1987) — mortised oak hatch grating with corner lifting rings |

### Batch 2 — Quay (`quay/`, 9 props)

Visual sheets: [`renders/quay_lineup.jpg`](./renders/quay_lineup.jpg) · [`renders/quay_closeups.jpg`](./renders/quay_closeups.jpg)

| Prop | Size `(W x H x D m)` | Origin `(0,0,0)` | LOD0 / LOD1 / LOD2 Tris | Colliders | Shared Surfaces | Named Historical Reference |
|---|---:|---|---:|---:|---|---|
| `mooring_post` | `0.43 x 0.96 x 0.41` | Quay center | `1,920 / 456 / 176` | `2` | `iron`, `tarred` | Historic England / 18th–19th c. British dockyard bollards — tarred heavy timber post with iron dome cap & twin cross-horns |
| `iron_ring` | `0.28 x 0.11 x 0.34` | Plate center | `1,484 / 720 / 200` | `2` | `iron` | Portsmouth Historic Dockyard — heavy forged quay mooring ring on bolted iron bedplate |
| `chest` | `0.96 x 0.48 x 0.50` | Skid center | `2,328 / 880 / 224` | `2` | `copper`, `deck`, `iron`, `rope`, `spar` | NMM Greenwich 18th-c. seaman's sea chest — beveled plank carcass, iron corner straps, copper lock plate & rope beckets |
| `sack` | `0.46 x 0.65 x 0.36` | Ground center | `2,528 / 828 / 200` | `2` | `canvas/burlap`, `rope` | Royal Navy Victualling Board provisions sack — full cinched burlap grain/bread sack with knotted hemp neck tie |
| `net_with_floats` | `1.08 x 0.35 x 0.77` | Ground center | `3,476 / 796 / 248` | `2` | `iron`, `rope`, `rope/net`, `spar/cork` | March, *Inshore Craft of Britain* (1970) — piled barked-twine coastal fishing net with cork headrope floats & iron sinkers |
| `oars` | `2.80 x 0.08 x 0.39` | Ground center | `1,288 / 408 / 192` | `2` | `copper`, `spar`, `spar/dark` | May & Stephens, *The Boats of Men of War* (1999) — stowed pair of 9-ft ash ship's-boat oars with leather collars & copper blade tips |
| `handcart` | `0.93 x 0.73 x 1.66` | Ground center | `3,412 / 944 / 300` | `5` | `deck`, `iron`, `spar` | MERL / Portsmouth Dockyard dockside handcart — spoked iron-tired wheels, slatted plank bed, twin shafts & iron axle |
| `ladder` | `0.50 x 2.40 x 0.10` | Foot center | `1,464 / 376 / 264` | `3` | `iron`, `spar` | Goodwin (1987) — 8-ft mortised oak quay/boarding ladder with iron tie-rods |
| `anchor` | `1.21 x 1.25 x 1.92` | 3-pt rest center | `1,792 / 984 / 236` | `5` | `iron`, `spar` | Curryer, *Anchors: An Illustrated History* (1999) — circa-1800 Admiralty Old Pattern iron anchor with iron-banded oak stock & ring |

### Batch 3 — Ship Hero Fittings (`ship/`, 7 props)

Visual sheets: [`renders/ship_lineup.jpg`](./renders/ship_lineup.jpg) · [`renders/ship_closeups.jpg`](./renders/ship_closeups.jpg)

| Prop | Size `(W x H x D m)` | Origin `(0,0,0)` | LOD0 / LOD1 / LOD2 Tris | Colliders | Shared Surfaces | Named Historical Reference |
|---|---:|---|---:|---:|---|---|
| `ships_bell` | `0.84 x 1.49 x 0.46` | Belfry plinth | `3,088 / 1,342 / 288` | `5` | `copper/bronze`, `iron`, `rope`, `spar`, `spar/dark` | Goodwin (1987); Lavery (1987) — turned oak belfry stanchions, scrolled headstock, cast bronze bell, iron clapper & braided bell rope |
| `wheel` | `1.42 x 1.64 x 0.90` | Bed frame center | `4,436 / 848 / 288` | `6` | `copper/brass`, `iron`, `rope`, `spar`, `spar/dark` | Harland (1984); Goodwin (1987) — double-spoked 8-spoke steering wheel, rope-wrapped barrel drum, brass hub cap & scrolled pedestals |
| `binnacle` | `0.93 x 1.33 x 0.56` | Cabinet plinth | `2,032 / 924 / 180` | `4` | `canvas`, `copper/brass`, `iron`, `iron/glass`, `spar`, `spar/dark` | NMM Greenwich 1800 naval binnacle — twin glazed compass bays, central brass lamp hood, compass cards & oak cabinet |
| `capstan` | `1.06 x 1.20 x 1.06` | Pawl bed center | `3,904 / 912 / 192` | `4` | `copper/bronze`, `iron`, `spar`, `spar/dark` | Goodwin (1987); Boudriot, *The Seventy-Four Gun Ship* — 8-whelp wooden capstan, pigeonhole drumhead, iron hoop & pawl ring |
| `pump` | `0.45 x 1.43 x 1.61` | Coaming flange | `2,416 / 1,078 / 132` | `5` | `deck`, `iron`, `spar`, `spar/dark` | Oertling, *Ships' Bilge Pumps* (1996) — elm common-pump barrel, iron hoops, plank discharge spout, fulcrum cheek & brake handle |
| `boat_on_chocks` | `1.66 x 1.17 x 4.97` | Deck center | `3,452 / 1,212 / 124` | `6` | `deck`, `iron`, `painted/ochre`, `spar/dark` | May & Stephens (1999) — 16-ft naval jolly boat resting on twin notched oak chocks with thwarts, floorboards & iron lashing rings |
| `boat_hook` | `0.24 x 2.96 x 0.06` | Shaft butt end | `1,376 / 530 / 220` | `2` | `iron`, `spar` | Steel (1794); NMM Greenwich — 10-ft ash staff with forged double-prong/spike iron boat-hook head |

### Batch 4 — Cottage & Workshop Interior (`interior/`, 8 props)

Visual sheets: [`renders/interior_lineup.jpg`](./renders/interior_lineup.jpg) · [`renders/interior_closeups.jpg`](./renders/interior_closeups.jpg)

| Prop | Size `(W x H x D m)` | Origin `(0,0,0)` | LOD0 / LOD1 / LOD2 Tris | Colliders | Shared Surfaces | Named Historical Reference |
|---|---:|---|---:|---:|---|---|
| `workbench` | `1.80 x 0.89 x 0.71` | Floor center | `1,376 / 624 / 180` | `5` | `deck`, `iron`, `spar`, `spar/dark` | Roubo, *L'Art du Menuisier* (1769); Moxon, *Mechanick Exercises* (1703) — heavy joiner's bench with leg vise, iron screw & lower shelf |
| `plank_table` | `1.65 x 0.76 x 0.78` | Floor center | `800 / 496 / 48` | `4` | `spar`, `spar/dark` | Chinnery, *Oak Furniture: The British Tradition* (1979) — 3-plank trestle table with wedged through-tenon stretcher |
| `timber_bench` | `1.45 x 0.46 x 0.32` | Floor center | `516 / 320 / 48` | `4` | `spar`, `spar/dark` | Chinnery (1979) — matching vernacular oak trestle form bench with pegged stretcher |
| `stool` | `0.36 x 0.48 x 0.38` | Floor center | `1,684 / 476 / 124` | `4` | `spar`, `spar/dark` | Cotton, *The English Regional Chair* (1990) — 3-legged turned oak cottage milking/workshop stool with splayed stretchers |
| `shelving_rack` | `1.23 x 1.72 x 0.44` | Floor center | `1,496 / 392 / 132` | `6` | `deck`, `iron`, `spar`, `spar/dark` | Weald & Downland Living Museum — 4-tier timber chandlery/workshop rack with diagonal X-bracing |
| `door_plank` | `0.94 x 1.96 x 0.14` | Threshold center | `1,324 / 612 / 60` | `2` | `iron`, `spar`, `spar/dark` | Historic England vernacular joinery — 4-board ledged & braced oak cottage door with forged strap hinges & thumb-latch |
| `window_shutter` | `1.90 x 1.24 x 0.56` | Sill underside | `1,404 / 416 / 132` | `3` | `iron`, `iron/glass`, `painted/shutter`, `spar`, `spar/dark` | Historic England coastal vernacular — 6-pane oak casement window with paired hinged sage-green board shutters & iron pintles |
| `hearth_surround` | `1.82 x 1.48 x 0.64` | Hearth floor | `1,874 / 614 / 136` | `5` | `iron`, `slate/soot`, `spar`, `spar/dark`, `stone` | Brunskill, *Traditional Buildings of Britain* — dressed `stone` masonry jambs & hearth, `slate/soot` fireback, oak bressummer lintel & iron pot-crane |

### Batch 5 — Harbor & Village Keeps (`harbor/`, 3 props)

Visual sheets: [`renders/harbor_lineup.jpg`](./renders/harbor_lineup.jpg) · [`renders/harbor_closeups.jpg`](./renders/harbor_closeups.jpg)

| Prop | Size `(W x H x D m)` | Origin `(0,0,0)` | LOD0 / LOD1 / LOD2 Tris | Colliders | Shared Surfaces | Named Historical Reference |
|---|---:|---|---:|---:|---|---|
| `lobster_creel` | `0.76 x 0.43 x 0.48` | Base center | `2,616 / 664 / 152` | `1` | `deck`, `rope`, `slate`, `spar` | Edgar J. March, *Inshore Craft of Britain* (1970); Scottish Fisheries Museum (Anstruther) — East Coast D-arch slatted creel, `slate` ballast & twin rope funnel throats |
| `pier_piling_bent` | `2.64 x 2.49 x 0.56` | Pile base center | `2,632 / 648 / 168` | `4` | `deck`, `iron`, `spar`, `tarred` | Maritime Archaeology Trust — 18th–19th c. British timber jetty bent (8-ft pile bay, tarred tidal sleeves, X-braces, cap beam & iron straps/bolts) |
| `village_signpost` | `1.09 x 2.33 x 0.99` | Plinth base center | `1,228 / 428 / 84` | `4` | `iron`, `painted/cream`, `spar`, `stone` | Historic England 18th–19th c. Turnpike & Parish fingerposts — dressed `stone` plinth, stop-chamfered oak post, forged iron straps & twin pointed fingerboards |

### Batch 6 — Gun-Crew Tools (`gun_crew/`, 9 props, zero second cannon)

Visual sheets: [`renders/gun_crew_lineup.jpg`](./renders/gun_crew_lineup.jpg) · [`renders/gun_crew_closeups.jpg`](./renders/gun_crew_closeups.jpg)

| Prop | Size `(W x H x D m)` | Origin `(0,0,0)` | LOD0 / LOD1 / LOD2 Tris | Colliders | Shared Surfaces | Named Historical Reference |
|---|---:|---|---:|---:|---|---|
| `rammer` | `0.11 x 2.55 x 0.10` | Staff butt end | `1,296 / 336 / 164` | `2` | `copper`, `spar`, `spar/ash` | Lavery (1987), p. 137; calibrated to `detail.mjs::buildGun` (106 mm bore) — ash stave, turned 96 mm rammer head & riveted copper band |
| `sponge` | `0.11 x 2.60 x 0.11` | Staff butt end | `1,152 / 384 / 148` | `2` | `canvas`, `iron`, `spar/ash` | Lavery (1987), p. 137; Caruana, *History of English Sea Ordnance, Vol. II* (1994) — ash stave, sheepskin wool head & riveted iron ferrule |
| `worm` | `0.09 x 2.50 x 0.09` | Staff butt end | `2,248 / 792 / 276` | `2` | `iron`, `spar/ash` | Lavery (1987), p. 138 — ash stave with riveted iron socket & twin-helix forged corkscrew wad extractor |
| `powder_box` | `0.47 x 0.38 x 0.32` | Base center | `4,564 / 1,404 / 236` | `2` | `copper`, `deck`, `rope`, `spar` | Lavery (1987), p. 142 — copper-fastened oak cartridge passing box with dovetailed corners, non-sparking copper straps/hasp & rope beckets |
| `wad_basket` | `0.56 x 0.43 x 0.53` | Base center | `4,764 / 1,168 / 284` | `2` | `deck`, `rope`, `rope/tarred`, `spar` | Lavery (1987), p. 139 — woven rope/wicker deck basket holding 5 marline-bound coiled hemp cannon wads |
| `shot_rack` | `1.01 x 0.17 x 0.23` | Base center | `3,280 / 1,336 / 276` | `2` | `deck`, `iron`, `spar` | Caruana (1994); `detail.mjs::buildFittings` — notched oak deck garland with 6 cast-iron 106 mm round shot & bolted iron end-straps |
| `match_tub` | `0.46 x 0.44 x 0.48` | Base center | `3,224 / 1,356 / 198` | `1` | `deck`, `iron`, `rope`, `rope/tarred`, `spar` | Lavery (1987), p. 141; NMM Greenwich — 14-stave coopered oak water tub with 3 iron hoops, 4-notch lid & coiled slow-match cords |
| `handspike` | `0.11 x 1.80 x 0.10` | Shoe toe base | `716 / 380 / 72` | `2` | `iron`, `spar/ash` | Lavery (1987), p. 136 — 6-ft tapered ash gun-training lever with beveled square shoe & iron-shod toe/side straps |
| `gun_tackles` | `1.13 x 0.12 x 0.56` | Deck center | `5,044 / 1,136 / 202` | `3` | `iron`, `rope`, `rope/tarred`, `spar`, `spar/dark` | Lavery (1987), p. 134 — stropped double & single oak tackle blocks, 3 reeved hemp falls & Flemish-coiled loose bitter end |

### Batch 7 — Fixed Land & Coast Props (`land/`, 6 props)

Visual sheets: [`renders/land_lineup.jpg`](./renders/land_lineup.jpg) · [`renders/land_closeups.jpg`](./renders/land_closeups.jpg)

| Prop | Size `(W x H x D m)` | Origin `(0,0,0)` | LOD0 / LOD1 / LOD2 Tris | Colliders | Shared Surfaces | Named Historical Reference |
|---|---:|---|---:|---:|---|---|
| `fence` | `2.55 x 1.12 x 0.16` | Base center | `1,336 / 444 / 96` | `3` | `deck`, `iron`, `spar`, `tarred` | J. C. Loudon, *An Encyclopaedia of Agriculture* (1825), §§2988–2994 — 3-rail mortised oak post-and-rail fence with tarred ground collars & dropper |
| `gate` | `1.31 x 1.14 x 0.13` | Base center | `1,708 / 844 / 120` | `3` | `deck`, `iron`, `spar` | Loudon (1825), §3005; MERL — 5-bar mortised yard gate with diagonal brace, forged iron strap hinges, pintles & fall latch |
| `cart` | `1.11 x 0.77 x 1.90` | Ground center | `5,012 / 1,412 / 172` | `7` | `deck`, `iron`, `spar`, `tarred` | George Sturt, *The Wheelwright's Shop* (1923); MERL — two-wheeled wooden cart with 10-spoke iron-tired wheels, planked bed & shafts |
| `well` | `1.61 x 2.40 x 1.50` | Base center | `5,284 / 1,144 / 172` | `6` | `deck`, `iron`, `rope`, `spar`, `stone`, `stone/mortar`, `tarred` | Weald & Downland Living Museum — coursed hewn `stone` yard wellhead, shingled gable roof, windlass with coiled rope, iron S-crank & bucket |
| `trough` | `1.62 x 0.56 x 0.65` | Base center | `908 / 556 / 172` | `5` | `copper`, `iron`, `spar`, `stone`, `tarred` | MERL & Historic England — monolithic hollowed hewn `stone` watering trough on oak sleepers with forged iron repair tie-band & copper drain bung |
| `beach_boat` | `1.45 x 0.68 x 3.76` | Keel/bilge rest | `4,440 / 1,124 / 188` | `5` | `deck`, `iron`, `painted/hull_blue`, `painted/hull_cream`, `rope`, `spar`, `tarred` | E. J. March (1970); NMM Greenwich — 12-ft clinker coastal dinghy resting at natural 6° beach list with lapstrake planks, ribs, thwarts & coiled painter |

## One-Command Build, Cook, Render & Verification

```bash
# 1. Build all 52 props, cook BC7 + ASTC GLBs + Compound-collider manifests, and assert 100% SHA-256 determinism:
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/make.py --batch all --cook --check-determinism --json /tmp/props_summary.json

# 2. Render Cycles CPU PBR scale lineups and close-up sheets (using real assets/surfaces/scans/*.webp):
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/render.py --batch all --raw-root out/props --summary /tmp/props_summary.json

# 3. Verify all 52 props across all technical gates (works in plain Python 3 without bpy):
python3 tools/props/verify.py --batch all

# 4. Run unified positive + 24 damaged-mesh negative tests:
/home/antigravity/.cache/bpy531-venv/bin/python tools/props/test_verify.py -v
```

## Measured Results

- **Determinism:** `52/52` raw GLBs and `208/208` cooked files (`.glb`, `.astc.glb`, `.model.ron`, `.report.json`) are **100% byte-for-byte identical (SHA-256)** across fresh runs.
- **`tools/cooker` + Real Bevy `cooker-load-check poses`:** All `52/52` props (`104/104` BC7 + ASTC GLBs, with baked `Compound` convex colliders and linked shared KTX2 surfaces including `stone` and `slate`) cook with `0 mm` vertex move, `0` warnings, `0` embedded textures, and pass Bevy `cooker-load-check poses`.
- **Positive + damaged-mesh negative test suite (`test_verify.py -v`):** `25/25` tests passing under Blender Python (`24 passed, 1 skipped` bpy-only test under system `python3`).
- **Committed Size Breakdown (`tools/props/`):**

| Component / Batch | Props | Cooked `out/` | `recipes/` | `renders/` | Total Bytes | MB |
|---|---:|---:|---:|---:|---:|---:|
| `deck` | 10 | 2,524,655 | 19,834 | 243,448 | 2,787,937 | 2.788 MB |
| `quay` | 9 | 2,469,840 | 17,011 | 222,534 | 2,709,385 | 2.709 MB |
| `ship` | 7 | 2,728,539 | 16,101 | 201,399 | 2,946,039 | 2.946 MB |
| `interior` | 8 | 1,609,546 | 9,588 | 214,363 | 1,833,497 | 1.833 MB |
| `harbor` | 3 | 799,501 | 3,077 | 142,583 | 945,161 | 0.945 MB |
| `gun_crew` | 9 | 3,005,293 | 14,941 | 316,266 | 3,336,500 | 3.337 MB |
| `land` | 6 | 2,438,367 | 9,844 | 318,522 | 2,766,733 | 2.767 MB |
| Scripts & docs | — | — | — | — | ~608,000 | ~0.608 MB |
| **Grand Total** | **52** | **15,575,741** | **90,396** | **1,659,115** | **~17,933,000** | **~17.93 MB** (avg **2.56 MB/batch**, limit `21.0 MB`) |

- **Honest limits:** Render and cook timings were measured on a cloud Linux CPU VM and do not represent Apple M1 or discrete GPU performance.

## Rows for `assets/CREDITS.md`

(Ready for the Assets lane to copy into `assets/CREDITS.md`; not edited directly here per single-owner folder rules.)

```markdown
| `tools/props/out/{single_block,double_block,deadeye_pair,cleat,belaying_pin,rope_coil,bucket,lantern,barrel,grating}.{glb,astc.glb,model.ron,report.json}` | Generated by `tools/props/make.py --batch deck --cook` (headless Blender `bpy==5.3.1`, shared `assets/surfaces/*`) | This project | Original | Batch 1 Deck props cooked via `tools/cooker` |
| `tools/props/out/{mooring_post,iron_ring,chest,sack,net_with_floats,oars,handcart,ladder,anchor}.{glb,astc.glb,model.ron,report.json}` | Generated by `tools/props/make.py --batch quay --cook` (headless Blender `bpy==5.3.1`, shared `assets/surfaces/*`) | This project | Original | Batch 2 Quay props cooked via `tools/cooker` |
| `tools/props/out/{ships_bell,wheel,binnacle,capstan,pump,boat_on_chocks,boat_hook}.{glb,astc.glb,model.ron,report.json}` | Generated by `tools/props/make.py --batch ship --cook` (headless Blender `bpy==5.3.1`, shared `assets/surfaces/*`) | This project | Original | Batch 3 Ship hero fittings cooked via `tools/cooker` |
| `tools/props/out/{workbench,plank_table,timber_bench,stool,shelving_rack,door_plank,window_shutter,hearth_surround}.{glb,astc.glb,model.ron,report.json}` | Generated by `tools/props/make.py --batch interior --cook` (headless Blender `bpy==5.3.1`, shared `assets/surfaces/*`) | This project | Original | Batch 4 Cottage & workshop interior props cooked via `tools/cooker` |
| `tools/props/out/{lobster_creel,pier_piling_bent,village_signpost}.{glb,astc.glb,model.ron,report.json}` | Generated by `tools/props/make.py --batch harbor --cook` (headless Blender `bpy==5.3.1`, shared `assets/surfaces/*`) | This project | Original | Batch 5 Harbor & village keeps cooked via `tools/cooker` |
| `tools/props/out/{rammer,sponge,worm,powder_box,wad_basket,shot_rack,match_tub,handspike,gun_tackles}.{glb,astc.glb,model.ron,report.json}` | Generated by `tools/props/make.py --batch gun_crew --cook` (headless Blender `bpy==5.3.1`, shared `assets/surfaces/*`) | This project | Original | Batch 6 Royal Navy gun-crew tools cooked via `tools/cooker` |
| `tools/props/out/{fence,gate,cart,well,trough,beach_boat}.{glb,astc.glb,model.ron,report.json}` | Generated by `tools/props/make.py --batch land --cook` (headless Blender `bpy==5.3.1`, shared `assets/surfaces/*`) | This project | Original | Batch 7 Fixed land & coast props cooked via `tools/cooker` |
| `tools/props/renders/{deck,quay,ship,interior,harbor,gun_crew,land}_{lineup,closeups}.jpg` | Rendered by `tools/props/render.py` (headless Blender 5.3.1 Cycles CPU with shared `assets/surfaces/scans/*`) | This project | Original | 1:1 scale lineups beside 1.80 m reference figure & close-up inspection sheets |
```
