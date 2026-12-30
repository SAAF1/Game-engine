# 5. From Plain Words to a Finished Thing

*Number tags: **(m)** measured in this repo, **(s)** from a cited source, **(g)** guess or rough estimate.*

You want to say: *"Build a two-storey timber house"* or *"Build a 18 m steel tug"* or *"Turn this painted ship model into real parts."*

How do we get from plain words to thousands of valid, breakable pieces **deterministically, every single time**, without letting an AI hallucinate floating planks or tiny slivers?

## The Clean Split: AI Designs, Fixed Code Builds, Checks Judge

```text
  Plain words (+ optional .glb mould)
                │
                ▼
    ┌───────────────────────┐
    │  1. AI ARCHITECT      │  Writes a small, readable *.creation.json
    │  (judgment & tables)  │  (datums, sections, ways, seams, voids, sizes)
    └───────────┬───────────┘
                │  (or: Mould Reader pre-fills datums & voids from a .glb)
                ▼
    ┌───────────────────────┐
    │  2. FIXED COMPILER    │  Deterministic code (0 AI inside!)
    │  (math & repetition)  │  Runs the 4-phase seam+section pipeline → *.build.json
    └───────────┬───────────┘
                │
                ▼
    ┌───────────────────────┐
    │  3. AUTOMATED CHECKS  │  Geometry + overlaps + load-check + hydrostatics
    │  (machine + reviewer) │  Refuses bad models with exact piece & reason
    └───────────┬───────────┘
                │  If refused → error report goes back to AI Architect to fix!
                ▼
         Cooked Engine Asset (.glb + .model.ron + piece/fastening list)
```

### What the AI decides (small text, 50 to 300 lines (g))
1. **Proportions & silhouette:** Length, beam, height, roof pitch, hull cross-section control points (or inspects what the Mould Reader extracted from a `.glb` and fills in missing insides like decks and bulkheads).
2. **Decomposition:** Which **datums** (levels, grids, surfaces, voids), which **sections**, and which of the **6 ways** (or `explicit`) each section uses.
3. **Real-world scantlings:** Picks timber, brick, or steel sizes from real reference tables (like [`victory-timbers.md`](../victory-timbers.md), IRC framing codes, or ship rules) — never random guesses when tables exist.
4. **Seams & moving parts:** Declares how sections meet (`bear_on`, `frame_into`, `interlock`, `pierce`, `tie_or_brace`, `move_on`) and lists small explicit fittings (doors, rudder, wheel, mast, guns) and `trim`.
5. **Visual critique (separate reviewer agent):** Looks at the generated contact sheet beside real photos and flags anything a real builder would never make.

### What fixed deterministic code decides (zero AI, 100% repeatable)
1. **Surface & curve math:** Lofts hull stations, offsets inner skins, intersects decks/bulkheads/gable walls with outer shells.
2. **Seam hardware & void framing:** Places corner posts, top plates, ridge boards, deck clamps, hanging knees, window headers, and brick lintels first (Phase 2).
3. **Piece laying & staggering:** Generates every single rib, stud, joist, rafter, brick, plank, and steel plate; stretches spacing slightly (`~spacing` from CityEngine (s)) to avoid narrow sliver pieces; obeys plank butt-shift rules (s) and brick bonds (s).
4. **Trimming & clipping:** Clips every piece cleanly against seam hardware and voids so nothing pokes through a corner or hangs across a window.
5. **Physics & fast drawing:** Emits standard `MODELS.md` `.build.json` (`stick`, `block`, `turned`, `lump`), explicit fastenings, `JOINTS.md` joints, `BREAKING.md` openings, vertex piece-IDs (`(id + 0.5) / 65536` (m)), LODs, and hidden-interior culling.
6. **Exact repeatability:** Same `.creation.json` + same compiler version = **identical bytes every time**.

### What automated checks catch mistakes (and how the AI fixes them)

| Check | What mistake it catches | Example error message returned to the AI |
|---|---|---|
| **Schema & budget** | Unknown keys, impossible thickness, too many pieces (>65,536 (m) or over file budget). | `hull_outer: 18,400 pieces exceeds budget 12,000; widen strake or raise bay size.` |
| **Geometry & sliver check** | Open/inverted solids, accidental overlap >10% (m), plank narrower than 25% nominal width (g), seam kink >5° in 30 cm (m). | `deck_plank/42 overlaps port_frame/3 by 38%; check void port_3 pierce list.` |
| **Seam & opening check** | Declared seam fails to touch (>5 mm); beam stops inside an opening; ray fails to pass through a declared void. | `seam deck_to_hull: beam/7 ends 42 mm short of hull_inner at z=-2.1.` |
| **Static strength (`load-check`)** | Floating piece; untouched wall/beam past 50% of breaking load (m); vault with no buttress/tie; missing roof tie. | `roof_north: outward thrust 8.4 kN at eaves has no tie_or_brace; add ceiling joists.` |
| **Mass & hydrostatics** | Unrealistic weight (e.g. 40-tonne cart (m)); boat sinks, floats too high, or capsizes (GM ≤ 0 or fails 20° heel check (m)). | `boat: mass 310 kg floats 8 cm above waterline; GM = -0.04 m (capsizes). Lower ballast.` |
| **Visual contact sheet** | Visually ugly/unrealistic parts that passed math (zig-zag planks, awkward roofline). | Independent reviewer agent checks 6-view sheet (whole, cutaway, exploded, by material, by load role, 1 piece missing). |

---

## Three Complete Example Recipes

All three use the **exact same schema** (`*.creation.json`), compiling into `MODELS.md`'s `.build.json`. Metres, kilograms, front toward `-Z`, up `+Y`. Numbers tagged **(s)** sourced, **(g)** guess/illustrative.

### Recipe 1: Small Wooden Rowing Boat (4.2 m carvel dinghy, ~130 pieces (g))

```json
{
  "name": "rowing_dinghy_4m",
  "stands": "floats",
  "expect": { "mass_kg": [70, 140], "draft_m": [0.15, 0.30], "min_gm_m": 0.25, "max_pieces": 220 },
  "datums": {
    "surfaces": {
      "hull_outer": {
        "loft": "symmetric_x",
        "stations_z": [-2.10, -1.50, -0.60, 0.30, 1.20, 2.10],
        "keel_y":     [-0.18, -0.24, -0.26, -0.25, -0.20, -0.08],
        "sheer_y":    [ 0.48,  0.40,  0.34,  0.33,  0.36,  0.42],
        "half_beam":  [ 0.03,  0.42,  0.68,  0.72,  0.62,  0.44],
        "bilge_full": [ 0.30,  0.55,  0.65,  0.65,  0.60,  0.50]
      },
      "hull_inner": { "offset_of": "hull_outer", "by": -0.055 },
      "transom_plane": { "plane_z": 2.10 }
    },
    "levels": {
      "thwart_level": { "y": 0.18 },
      "floorboards":  { "y": -0.18 }
    },
    "grids": {
      "rib_grid": { "along": "z", "from": -1.80, "to": 1.95, "approx_step": 0.25 }
    },
    "voids": {}
  },
  "sections": {
    "hull": {
      "way": "framed_skin",
      "domain": { "surface": "hull_outer", "trim_z": [-2.10, 2.10] },
      "frames": {
        "grid": "rib_grid", "wide": 0.025, "deep": 0.035, "of": "oak", "look": "spar"
      },
      "outer_skin": {
        "kind": "planks", "of": "pine", "look": "plank_painted",
        "wide": 0.11, "thick": 0.018, "max_long": 4.30,
        "joints": { "neighbour_sep": 0.80, "same_frame_gap": 2 }
      },
      "inner_skin": null
    },
    "transom": {
      "way": "framed_skin",
      "domain": { "surface": "transom_plane", "inside": "hull_outer" },
      "frames": null,
      "outer_skin": { "kind": "planks", "dir": "x", "of": "oak", "wide": 0.16, "thick": 0.032 }
    },
    "thwarts": {
      "way": "framed_skin",
      "domain": { "level": "thwart_level", "inside": "hull_inner", "bands_z": [[-0.25, 0.05], [1.45, 1.95]] },
      "frames": null,
      "outer_skin": { "kind": "planks", "dir": "x", "of": "oak", "wide": 0.24, "thick": 0.028 }
    },
    "bottom_boards": {
      "way": "framed_skin",
      "domain": { "level": "floorboards", "inside": "hull_inner", "trim_z": [-1.20, 1.50] },
      "frames": null,
      "outer_skin": { "kind": "planks", "dir": "z", "of": "pine", "wide": 0.14, "thick": 0.016, "gap": 0.012 }
    }
  },
  "seams": [
    {
      "kind": "interlock", "between": ["hull:port", "hull:starboard"], "at": "hull_outer:keel_and_stem",
      "hardware": [
        { "role": "keel", "wide": 0.06, "deep": 0.08, "of": "oak" },
        { "role": "stem", "wide": 0.06, "deep": 0.09, "of": "oak" }
      ],
      "fastening": { "by": "copper_bolt", "spacing": 0.25 }
    },
    {
      "kind": "interlock", "between": ["hull", "transom"], "at": "transom_plane",
      "hardware": [
        { "role": "transom_knee", "at": "keel", "of": "oak", "arm": 0.28 },
        { "role": "quarter_knees", "at": "sheer", "of": "oak", "arm": 0.22 }
      ],
      "fastening": { "by": "copper_nail", "spacing": 0.10 }
    },
    {
      "kind": "frame_into", "child": "thwarts", "parent": "hull",
      "hardware": [
        { "role": "riser_strip", "wide": 0.025, "deep": 0.035, "of": "oak" },
        { "role": "hanging_knee", "every_band": true, "arm": 0.18, "of": "oak" }
      ],
      "fastening": { "by": "copper_bolt", "count": 3, "role": "cross_tie" }
    },
    {
      "kind": "bear_on", "child": "bottom_boards", "parent": "hull:frames",
      "fastening": { "by": "gravity_loose" }
    }
  ],
  "explicit": {
    "gunwale": { "along": "hull_outer:sheer", "wide": 0.045, "deep": 0.035, "of": "oak", "mirror": "x" }
  }
}
```
*Result (g):* ~16 ribs + ~24 side planks + keel/stem/gunwales + 3 transom boards + 2 thwarts + 6 knees + 5 floorboards ≈ **~110–140 pieces**. Floats cleanly, breaks plank-by-plank, and floods through smashed strakes!

---

### Recipe 2: Small Welded Steel Ship (18 m harbour tug, ~480 pieces (g))

Notice: **exact same `framed_skin` way** as the rowing boat — only plates, steel material, transverse frames, watertight bulkheads, and welded seams change! Steel plate & frame ranges from [MetaCAD](https://metacad.io/en/knowledge/ship-construction-basics/) (s).

```json
{
  "name": "harbour_tug_18m",
  "stands": "floats",
  "expect": { "mass_kg": [45000, 90000], "draft_m": [1.5, 2.3], "min_gm_m": 0.6, "max_pieces": 800 },
  "datums": {
    "surfaces": {
      "hull_outer": {
        "loft": "symmetric_x",
        "stations_z": [-9.0, -7.0, -4.0, 0.0, 4.5, 7.5, 9.0],
        "keel_y":     [-1.5, -2.0, -2.1, -2.1, -2.0, -1.6, -0.4],
        "sheer_y":    [ 2.1,  1.7,  1.4,  1.3,  1.35, 1.5,  1.65],
        "half_beam":  [ 0.1,  2.1,  3.1,  3.2,  3.0,  2.4,  1.6],
        "bilge_full": [ 0.4,  0.7,  0.85, 0.85, 0.82, 0.75, 0.65]
      },
      "hull_inner": { "offset_of": "hull_outer", "by": -0.18 },
      "deckhouse_box": { "box_min": [-1.8, 1.35, -3.5], "box_max": [1.8, 3.85, 2.0] }
    },
    "levels": {
      "tank_top":  { "y": -1.30 },
      "main_deck": { "follow_sheer_of": "hull_outer", "camber": 0.10 }
    },
    "grids": {
      "frame_grid": { "along": "z", "from": -8.4, "to": 8.4, "approx_step": 0.60 }
    },
    "voids": {
      "engine_hatch": { "box_min": [-1.1, 1.0, 2.5], "box_max": [1.1, 2.2, 5.0], "cuts": ["main_deck"] },
      "wheelhouse_front_win": { "box_min": [-1.4, 2.6, -3.6], "box_max": [1.4, 3.4, -3.4], "cuts": ["deckhouse_walls"] },
      "wheelhouse_door_port": { "box_min": [-1.9, 1.4, 0.5], "box_max": [-1.7, 3.2, 1.3], "cuts": ["deckhouse_walls"] }
    }
  },
  "sections": {
    "hull": {
      "way": "framed_skin",
      "domain": { "surface": "hull_outer" },
      "frames": {
        "grid": "frame_grid", "profile": "T_bar", "wide": 0.08, "deep": 0.16, "of": "mild_steel"
      },
      "outer_skin": {
        "kind": "plates", "of": "mild_steel", "look": "steel_painted",
        "wide": 1.20, "thick": 0.012, "max_long": 4.80,
        "joints": { "neighbour_sep": 1.20, "same_frame_gap": 1 },
        "break_mode": "metal_yield"
      }
    },
    "bulkheads": {
      "way": "framed_skin",
      "domain": { "planes_z": [-6.0, -1.8, 4.8], "inside": "hull_inner", "trim_y": [-2.1, "main_deck"] },
      "frames": { "dir": "y", "approx_step": 0.60, "wide": 0.06, "deep": 0.12, "of": "mild_steel" },
      "outer_skin": { "kind": "plates", "of": "mild_steel", "wide": 1.50, "thick": 0.010, "watertight": true }
    },
    "main_deck": {
      "way": "framed_skin",
      "domain": { "level": "main_deck", "inside": "hull_inner" },
      "frames": { "grid": "frame_grid", "every": 1, "wide": 0.08, "deep": 0.16, "of": "mild_steel" },
      "outer_skin": { "kind": "plates", "of": "mild_steel", "wide": 1.50, "thick": 0.012, "watertight": true }
    },
    "deckhouse_walls": {
      "way": "framed_skin",
      "domain": { "box_sides": "deckhouse_box" },
      "frames": { "approx_step": 0.60, "wide": 0.05, "deep": 0.08, "of": "mild_steel" },
      "outer_skin": { "kind": "plates", "of": "mild_steel", "wide": 1.50, "thick": 0.006 }
    },
    "deckhouse_roof": {
      "way": "framed_skin",
      "domain": { "box_top": "deckhouse_box" },
      "frames": { "approx_step": 0.60, "wide": 0.05, "deep": 0.08, "of": "mild_steel" },
      "outer_skin": { "kind": "plates", "of": "mild_steel", "wide": 1.50, "thick": 0.006 }
    },
    "wheelhouse_glass": {
      "way": "monolithic",
      "domain": { "fill_void": "wheelhouse_front_win", "thick": 0.012 },
      "of": "glass_tempered", "break_mode": "glass_break"
    }
  },
  "seams": [
    { "kind": "interlock", "between": ["hull:port", "hull:starboard"], "at": "hull_outer:keel_and_stem",
      "hardware": [{ "role": "bar_keel", "wide": 0.08, "deep": 0.18, "of": "mild_steel" }],
      "fastening": { "by": "steel_weld", "continuous": true } },
    { "kind": "frame_into", "child": "main_deck", "parent": "hull",
      "hardware": [{ "role": "bracket_knee", "every_frame": true, "arm": 0.35, "of": "mild_steel" }],
      "fastening": { "by": "steel_weld", "continuous": true, "watertight": true } },
    { "kind": "frame_into", "child": "bulkheads", "parent": "hull",
      "fastening": { "by": "steel_weld", "continuous": true, "watertight": true } },
    { "kind": "bear_on", "child": "deckhouse_walls", "parent": "main_deck",
      "fastening": { "by": "steel_weld", "continuous": true } },
    { "kind": "pierce", "void": "engine_hatch", "sections": ["main_deck"],
      "hardware": [{ "role": "coaming", "height": 0.35, "thick": 0.012, "of": "mild_steel" }] },
    { "kind": "move_on", "child": "explicit:rudder", "parent": "hull",
      "joint": { "kind": "Hinge", "axis": [0, 1, 0], "limits": [-40, 40], "at": [0, -1.2, 8.5] } }
  ],
  "explicit": {
    "ballast": { "block_box": [[-1.5, -1.9, -4.0], [1.5, -1.4, 4.0]], "of": "cast_iron" },
    "rudder":  { "block_box": [[-0.06, -1.9, 8.3], [0.06, -0.5, 9.2]], "of": "mild_steel", "moves": true },
    "tow_bitt":{ "turned": [[0, 0.18], [0.9, 0.18]], "at": [0, 1.35, 3.0], "along": [0, 1, 0], "of": "mild_steel" }
  }
}
```
*Result (g):* ~29 transverse frames + ~90 hull plates + 3 watertight bulkheads + deck beams/plates + deckhouse + glass + ballast + hinged rudder ≈ **~420–550 pieces**. Zero hull-specific code beyond `framed_skin` + `seams`!

---

### Recipe 3: Two-Storey Brick-and-Timber House (9 m × 7 m, ~1,100 pieces with macro-bricks (g))

Shows **four ways combining cleanly**: `monolithic` foundation & glass + `stacked` brick walls + `framed_skin` wooden floors and pitched roof + `move_on` hinged doors. Timber stud/joist spacing from [2021 IRC R602.3.3](https://codes.iccsafe.org/s/IRC2021P3/chapter-6-wall-construction/IRC2021P3-Pt03-Ch06-SecR602.3.3) (s); English bond from [Designing Buildings](https://www.designingbuildings.co.uk/wiki/Brick_bonding) (s).

```json
{
  "name": "two_storey_brick_house",
  "stands": "fixed",
  "expect": { "mass_kg": [65000, 130000], "max_pieces": 2000 },
  "datums": {
    "surfaces": {
      "wall_N": { "plane_z": -3.5, "x": [-4.5, 4.5] },
      "wall_S": { "plane_z":  3.5, "x": [-4.5, 4.5] },
      "wall_W": { "plane_x": -4.5, "z": [-3.5, 3.5] },
      "wall_E": { "plane_x":  4.5, "z": [-3.5, 3.5] },
      "roof_N": { "sloped_plane": { "eave_at": [0, 5.6, -3.9], "ridge_at": [0, 8.1, 0.0] }, "x": [-4.8, 4.8] },
      "roof_S": { "sloped_plane": { "eave_at": [0, 5.6,  3.9], "ridge_at": [0, 8.1, 0.0] }, "x": [-4.8, 4.8] }
    },
    "levels": {
      "ground":  { "y": 0.0 },
      "floor_1": { "y": 0.30 },
      "floor_2": { "y": 3.00 },
      "eaves":   { "y": 5.60 }
    },
    "grids": {
      "timber_grid": { "along": "x", "from": -4.3, "to": 4.3, "approx_step": 0.406 }
    },
    "voids": {
      "front_door":   { "box_min": [-0.55, 0.30, -3.8], "box_max": [0.55, 2.40, -3.2], "cuts": ["walls_exterior"] },
      "win_N_left":   { "box_min": [-3.20, 1.10, -3.8], "box_max": [-1.80, 2.30, -3.2], "cuts": ["walls_exterior"] },
      "win_N_right":  { "box_min": [ 1.80, 1.10, -3.8], "box_max": [ 3.20, 2.30, -3.2], "cuts": ["walls_exterior"] },
      "win_N2_left":  { "box_min": [-3.20, 3.80, -3.8], "box_max": [-1.80, 5.00, -3.2], "cuts": ["walls_exterior"] },
      "win_N2_right": { "box_min": [ 1.80, 3.80, -3.8], "box_max": [ 3.20, 5.00, -3.2], "cuts": ["walls_exterior"] },
      "stair_well":   { "box_min": [ 1.20, 2.70, -1.0], "box_max": [ 3.40, 3.30,  2.2], "cuts": ["upper_floor"] }
    }
  },
  "sections": {
    "foundation": {
      "way": "monolithic",
      "domain": { "perimeter": ["wall_N", "wall_S", "wall_W", "wall_E"], "thick": 0.36, "y": [-0.40, 0.30] },
      "of": "reinforced_concrete", "rebar": { "spacing": 0.20, "diameter": 0.012 }
    },
    "walls_exterior": {
      "way": "stacked",
      "domain": {
        "planes": ["wall_N", "wall_S", "wall_W", "wall_E"],
        "y_from": "floor_1",
        "y_to_by_plane": { "wall_N": "eaves", "wall_S": "eaves", "wall_W": ["roof_N", "roof_S"], "wall_E": ["roof_N", "roof_S"] }
      },
      "unit": { "long": 0.45, "high": 0.22, "thick": 0.24, "note": "2x2 brick cluster to stay under 1,200 pieces" },
      "bond": "stretcher", "of": "brick", "mortar": "lime_mortar"
    },
    "upper_floor": {
      "way": "framed_skin",
      "domain": { "level": "floor_2", "inside": ["wall_N", "wall_S", "wall_W", "wall_E"] },
      "frames": { "grid": "timber_grid", "span_axis": "z", "wide": 0.05, "deep": 0.22, "of": "pine" },
      "outer_skin": { "kind": "planks", "dir": "x", "of": "pine", "wide": 0.20, "thick": 0.025 }
    },
    "ceiling_ties": {
      "way": "truss_frame",
      "domain": { "level": "eaves", "span_between": ["wall_N", "wall_S"] },
      "members": { "grid": "timber_grid", "wide": 0.05, "deep": 0.15, "of": "pine", "role": "tension_tie" }
    },
    "roof": {
      "way": "framed_skin",
      "domain": { "surfaces": ["roof_N", "roof_S"] },
      "frames": { "grid": "timber_grid", "wide": 0.05, "deep": 0.15, "of": "pine" },
      "outer_skin": { "kind": "planks", "dir": "x", "of": "pine", "wide": 0.25, "thick": 0.022, "look": "slate_tiles" }
    },
    "window_panes": {
      "way": "monolithic",
      "domain": { "fill_voids": ["win_N_left", "win_N_right", "win_N2_left", "win_N2_right"], "thick": 0.006 },
      "of": "glass_annealed", "break_mode": "glass_break"
    }
  },
  "seams": [
    { "kind": "bear_on", "child": "walls_exterior", "parent": "foundation", "fastening": { "by": "lime_mortar" } },
    { "kind": "interlock", "between": ["wall_N", "wall_E", "wall_S", "wall_W"], "mode": "alternate_courses" },
    { "kind": "frame_into", "child": "upper_floor", "parent": "walls_exterior",
      "hardware": [{ "role": "ledger_plate", "wide": 0.05, "deep": 0.22, "of": "pine" }],
      "fastening": { "by": "steel_hanger", "every_frame": true } },
    { "kind": "bear_on", "child": "roof", "parent": ["wall_N", "wall_S"],
      "hardware": [{ "role": "wall_plate", "wide": 0.10, "deep": 0.05, "of": "pine" }],
      "fastening": { "by": "steel_strap", "spacing": 1.2 } },
    { "kind": "interlock", "between": ["roof_N", "roof_S"], "at": "ridge",
      "hardware": [{ "role": "ridge_board", "wide": 0.04, "deep": 0.20, "of": "pine" }] },
    { "kind": "tie_or_brace", "member": "ceiling_ties", "ties": ["roof_N:eave", "roof_S:eave"],
      "role": "tension_tie", "fastening": { "by": "iron_nail", "count": 4 } },
    { "kind": "pierce", "voids": ["front_door", "win_N_left", "win_N_right", "win_N2_left", "win_N2_right"],
      "sections": ["walls_exterior"],
      "hardware": [{ "role": "lintel", "bearing_past_jamb": 0.15, "high": 0.15, "of": "stone" }] },
    { "kind": "pierce", "void": "stair_well", "sections": ["upper_floor"],
      "hardware": [{ "role": "trimmer_header", "wide": 0.10, "deep": 0.22, "of": "pine" }] },
    { "kind": "move_on", "child": "explicit:door_leaf", "parent": "walls_exterior",
      "joint": { "kind": "Hinge", "axis": [0, 1, 0], "limits": [0, 110], "at": [-0.52, 1.35, -3.5] } }
  ],
  "explicit": {
    "door_leaf": { "block_box": [[-0.52, 0.32, -3.52], [0.52, 2.38, -3.46]], "of": "oak", "moves": true }
  }
}
```
*Result (g):* ~4 foundation slabs + ~750 brick clusters + ~100 floor joists/boards + ~22 ceiling ties + ~130 rafters/roof boards + 4 glass panes + 5 stone lintels + 1 hinged door ≈ **~1,020 pieces**. Stands solidly, passes `BREAKING.md` rule 5.2 (under the 2,000-piece limit (m)!), drops a brick wedge if a lintel breaks, and drops the roof corner if a wall corner is knocked out!

---

## What HMS Victory Needs *On Top* of Those Three Recipes

HMS Victory is NOT a different architecture — she uses the **exact same `framed_skin` + `monolithic` + `tension_net` + `explicit` + 6 Seams**. Here is the exact, honest delta of **7 features** she needs beyond the dinghy and tug:

1. **Thick Double-Sided Hull with Varying Thickness Zones (`framed_skin` enhancement):**
   - Outside planking changes thickness by vertical band: 127 mm bottom, 216→152 mm below wale, 229 mm main wale, 102 mm between ports (s, [`victory-timbers.md`](../victory-timbers.md)).
   - Inside lining (`inner_skin`) also varies by band (152–229 mm) and leaves a real air/frame cavity between outer and inner skins.
   - *Cost to add:* Small band table on `framed_skin.outer_skin` / `inner_skin` (also useful for armoured steel belts on battleships!).
2. **Compound / Segmented Ribs & Drop/Stealer Strakes:**
   - Victory's ribs are 11 bolted timbers (futtocks) tapering from 368 mm deep at the floor to 152 mm at the top (s), and every 4th or 5th plank stops short ("drop strake") toward the sharp bow (s).
   - *Honest shortcut:* Split each rib into 3–4 curved `stick` segments (floor, lower futtock, upper futtock, top timber) rather than 11 — keeps piece count near ~7,500 instead of 15,000 (s/g) while breaking realistically by height zone.
3. **Bow & Stern End-Block Fallback:**
   - As `FROM-A-MODEL.md` already wisely planned: extreme double-curvature bow cant frames and overhanging stern galleries fail normal planking twice → fall back to sculpted end-blocks + `trim` carvings + `monolithic` stern glass panes!
4. **Multi-Deck Stack Sharing One `rib_grid` and ~100 Gun-Port Voids:**
   - 4 to 5 stacked decks (orlop, lower gun, middle gun, upper gun, quarterdeck/forecastle), each using `frame_into` with hanging & lodging knees (640 knees (s)) and `pierce` for hatches, companionways, and 3 mast wells.
   - Port voids lock strictly to `rib_grid` (`4 rib spacings = 1 port + gap` (s)) so no beam ever crosses a gun port.
5. **Mould Front Door (for Private Game Art):**
   - Because Victory's artistic hull & carving already exist in the private game repo, the Mould Reader extracts `hull_outer`, deck heights, port voids, and mast positions into a `.creation.json` draft, carries paint over onto outer faces (`FROM-A-MODEL.md`), and keeps the figurehead/stern carvings as `trim`.
6. **Standing Rigging & Sails (`tension_net` + `JOINTS.md` + `WIND-AND-CLOTH.md`):**
   - 3 multi-part masts + bowsprit (`turned` sticks + iron hoops) piercing all decks down to the keelson, tied to hull chainplates via `tie_or_brace` shroud/stay ropes (`JOINTS.md`), carrying cloth sails (`WIND-AND-CLOTH.md`).
7. **Repeated Explicit Assemblies (Instanced Sub-Recipes):**
   - ~100 cannons on carriages, capstan, anchors, ship's boats, and hinged gun-port lids — authored **once** as small `explicit` sub-recipes and stamped at named sockets (remember `JOINTS.md` §Measured: 300 moving doors on a moving hull cost 1 ms/step even when idle (m), so closed gun-port lids stay static parts of the hull until opened or hit!).
