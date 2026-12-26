# Fixed Land & Coast Props (`tools/props/land/`)

Six land and shore props upgraded onto the shared real-meter PBR surface & UV pipeline (`tools/props/gun_crew/common.py`) so every material shows authentic wood grain, hewn stone relief, forged iron patina, hemp rope lay, and weathered painted planking (zero bare clay):

1. **`fence`** (`2.55 x 1.12 x 0.18 m`) — 3-rail mortised oak post-and-rail fence with tarred ground collars, pyramid post caps, central dropper picket, and iron fasteners (`surface:spar`, `surface:deck`, `surface:tarred`, `surface:iron`). Ref: J.C. Loudon, *An Encyclopaedia of Agriculture* (1825), §§2988–2994.
2. **`gate`** (`1.31 x 1.14 x 0.14 m`) — Traditional 5-bar mortised timber yard gate with diagonal brace, forged iron strap hinges, pintles, bolts, and fall latch (`surface:spar`, `surface:deck`, `surface:iron`). Ref: Loudon (1825), §3005; Museum of English Rural Life (MERL).
3. **`cart`** (`1.07 x 0.78 x 1.88 m`) — Two-wheeled coastal/yard wooden handcart with 10-spoke oak wheels, turned hubs, forged iron tires & brackets, planked bed, splayed sideboards, forward shafts, and tarred rear resting feet (`surface:spar`, `surface:deck`, `surface:iron`, `surface:tarred`). Ref: George Sturt, *The Wheelwright's Shop* (1923); MERL.
4. **`well`** (`1.56 x 2.38 x 1.44 m`) — Coursed hewn stone yard wellhead (`surface:stone` + `surface:stone/mortar`) with overhanging coping, oak roof frame, overlapping shingled gable roof, windlass with helical coiled hemp rope, forged iron S-crank, and wooden well bucket. Ref: Weald & Downland Living Museum.
5. **`trough`** (`1.61 x 0.56 x 0.65 m`) — Monolithic hollowed hewn stone watering trough (`surface:stone`) resting on heavy tarred-skid oak sleeper bearers, bound with a forged iron crack-repair tie-band and copper-collared oak drain bung. Ref: MERL & Historic England rural stone troughs.
6. **`beach_boat`** (`1.44 x 0.74 x 3.74 m`) — 12-ft clinker-built coastal wooden skiff resting at a natural 6° beach list (`min_y = 0`), with overlapping painted & tarred lapstrake planking, oak keel/stem/gunwales/ribs, thwarts, floorboards, iron rowlocks & bow mooring ring, and coiled hemp bow painter. Ref: E.J. March, *Inshore Craft of Britain* (1970); NMM Greenwich.

## Surface & Render Fix Summary
- Replaced flat `surface:painted/stone` on `well` and `trough` with real **`surface:stone`** (`seaside_rock` scan) and **`surface:stone/mortar`**.
- Added directional meter-scale UV projection respecting `assets/surfaces/*.surface.json` `size`, `grain` (`u`/`v`), and `boards` strips plus per-piece `TEXCOORD_1` edge wear.
- Updated Cycles preview rendering (`tools/props/render_gun_and_land.py`) to load the real `assets/surfaces/scans/*_{diff,nor,arm}.webp` PBR textures with exact `surfaces.mjs` linear-light grading, normal maps, and ARM roughness/AO maps.
