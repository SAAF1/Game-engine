# Gun-Crew Tools (`tools/props/gun_crew/`) — Item #8

Nine Royal Navy c. 1800 ordnance-handling props (explicitly **zero** second cannon/carronade — scaled to match the existing ship gun in `tools/cooker/src/detail.mjs::buildGun`, bore radius `0.053 m` / `106 mm` bore).

## Props & Historical References
1. **`rammer`** (`0.10 x 2.55 x 0.10 m`) — Long ash stave with turned wooden cylindrical rammer head (`96 mm` OD, concave front face) and riveted copper reinforcing band. Ref: Brian Lavery, *The Arming and Fitting of English Ships of War, 1600–1815* (Conway, 1987), p. 137.
2. **`sponge`** (`0.11 x 2.60 x 0.11 m`) — Ash stave with sheepskin/wool-wrapped cylindrical sponge head (`108 mm` OD, `surface:canvas`) and riveted iron-ferruled collar. Ref: Lavery (1987), p. 137; Adrian B. Caruana, *The History of English Sea Ordnance, Vol. II* (Jean Boudriot, 1994).
3. **`worm`** (`0.10 x 2.50 x 0.10 m`) — Ash stave tipped with a riveted iron socket and twin-helix forged wrought-iron corkscrew cartridge/wad extractor (`90 mm` helix OD). Ref: Lavery (1987), p. 138.
4. **`powder_box`** (`0.42 x 0.38 x 0.32 m`) — Stout copper-fastened oak ready-use cartridge passing box with overhanging beveled lid, interlocking dovetailed corners, non-sparking copper straps/hinges/hasp, and braided hemp rope carrying beckets. Ref: Lavery (1987), p. 142.
5. **`wad_basket`** (`0.52 x 0.43 x 0.52 m`) — Woven rope/wicker deck basket over ash ribs and oak base holding 5 coiled hemp/oakum cannon wads (`104 mm` OD) bound with tarred marline. Ref: Lavery (1987), p. 139.
6. **`shot_rack`** (`0.98 x 0.17 x 0.23 m`) — Beveled oak deck garland notched with 6 countersunk seats holding 6 cast-iron round shot (`106 mm` dia, matching `detail.mjs`), with forged iron end-straps and deck-bolting lugs. Ref: Caruana (1994); `tools/cooker/src/detail.mjs::buildFittings`.
7. **`match_tub`** (`0.46 x 0.44 x 0.46 m`) — Coopered 14-stave truncated-cone oak water tub with 3 forged iron hoops, recessed 4-notch rim collar, coiled slow-match linstock cords with charred tips draped in the cutouts, and rope lifting beckets. Ref: Lavery (1987), p. 141; NMM Greenwich ordnance collection.
8. **`handspike`** (`0.10 x 1.80 x 0.10 m`) — Heavy 6-foot (`1.80 m`) tapered ash gun-training lever with beveled square shoe and forged iron-shod toe and side straps. Ref: Lavery (1987), p. 136.
9. **`gun_tackles`** (`1.16 x 0.14 x 0.56 m`) — Stropped double and single wooden gun-tackle blocks (oak cheeks, lignum vitae grooved sheaves, iron pins, tarred strops, forged iron tackle hooks), 3 reeved parts of 17 mm hemp falls, and a neatly Flemish-coiled loose bitter end resting on deck. Ref: Lavery (1987), p. 134; `tools/cooker/src/detail.mjs::buildGun`.

## Usage & Provenance
- **Generate & cook:** `/home/antigravity/.cache/bpy531-venv/bin/python tools/props/make_gun_and_land.py --batch gun_crew --cook --check-determinism`
- **Render PBR inspection sheets:** `/home/antigravity/.cache/bpy531-venv/bin/python tools/props/render_gun_and_land.py --batch gun_crew`
- **Verify + paired negative tests:** `python3 tools/props/verify_gun_and_land.py --test -v`
- **Textures & Licenses:** Zero embedded textures. All materials reference shared CC0 surfaces in `assets/surfaces/*.surface.json` (Poly Haven CC0 scans; see `assets/CREDITS.md`). Geometry scripts are authored in headless `bpy==5.3.1` (GPL-3.0 tool runtime; generated assets carry `extras.private: false`).
