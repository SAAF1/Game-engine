# Read-Only 3D Geometry, Grounding & Collider Audit: `make-shore.mjs` (`origin/main` @ `c1de0b2`)

Audited `tools/cooker/make-shore.mjs` and `tools/cooker/shore.scenario.ron` on `origin/main` (`c1de0b2`, read-only; zero edits to `tools/cooker/`).

## Summary by Severity

| # | Severity | Area | File:Line (`c1de0b2`) | Exact 3D Defect / Gap |
|---|---|---|---|---|
| 1 | **CRITICAL** | Entire Slipway & Winch Floating in Mid-Air | `make-shore.mjs:60, 538-553` | Every slipway sleeper floats **`+13.6` to `+17.2 cm`** above the carved beach bed along all `12 m` with zero cribbing; winch horizontal sill beams float **`+8.5` to `+52.9 cm`** above ground, seaward A-frame leg feet float **`+9.4 cm` and `+26.9 cm`**, and haul rope ends in mid-air `+22..33 cm` up. |
| 2 | **CRITICAL** | Rowing Boat Floating `+24 cm` & Mooring Rope Missing Boat by `1.20–3.17 m` | `make-shore.mjs:329, 339, 357-377` | `4.2 m` rowing boat sits level on `~9.5°` slope: fore keel buries `-7.9 cm`, **stern transom floats `+23.7 cm`** (`+24.2 cm` above `drawn`), stbd bilge floats `+18.1 cm`. Mooring rope ends in mid-air at `[-75.600, 1.152, 37.200]` — **`3.169 m` from bow stem** (`[-78.034, 1.985, 35.350]`) and **`1.202 m` from nearest hull point**. |
| 3 | **HIGH** | Massive Collider vs Visual Ground Vertical Gaps (`> 2 cm` Everywhere) | `make-shore.mjs:90-95, 571-581, 595-599` | Three mismatched terrain grids (`NETS` visual, `landSolids()` 3,600 hulls, `heights()` 2 m `HeightGround`) create large float/sink gaps: `landSolids()` vs `drawn()` hits **`+28.8 cm`** at boathouse pad (`28.7% > 2 cm`), **`+40.8 cm`** on beach, **`-1.004 m`** on hill, **`-1.885 m`** in gully; `shore.heights.json` (from raw `ground()`) vs `drawn()` hits **`-20.5 cm`** on beach, **`-7.8 cm`** on slipway, **`-1.672 m`** on hill. |
| 4 | **MEDIUM** | Driftwood Logs & Tipped Barrel Floating on Sloped Beach | `make-shore.mjs:307-313, 332-334` | `Math.max(ground(p) + 0.65*r, ground(center) + 0.6*r)` lifts downhill ends of 5/6 logs (worst: **Log #2 `+24.0 cm`** at `[-75.89, 1.162, 35.17]`, Log #4 `+14.6 cm`). Tipped barrel #2 lies level so its downhill rim floats **`+10.0 cm`**. |
| 5 | **MEDIUM** | Boathouse Doorway `8 cm` Step-Up, Slip Collider Offset & Missing Door Colliders | `make-shore.mjs:58-60, 475-483, 582-587` | `houseSolids()` slip ramp starts at `y=+0.10` (`world 1.70`) vs interior floor `y=+0.02` (`1.62`) -> **`8 cm` invisible step up**; visual slip rails sit `+12.7..16.7 cm` above slip collider; **zero colliders** for both open doors (characters walk through ajar door `-1`); winch collider misses cranks (`z=[-3.30,-1.40]`). |
| 6 | **LOW/MED** | `520 m` Pebbles/Turf Coplanar Seam & Threshold Drop | `make-shore.mjs:90-95, 253-280` | `NETS.turf` ramps `-0.04..+0.01`, crossing exact `0.000 m` coplanarity with `NETS.pebbles` at `s=1.2 m` along the full `520 m` shore. At doorway sill `(-78.0, 46.0)`, `drawn=1.460` drops `9 cm` below `ground=1.550`. |

*(Boathouse walls, mortar, roof eaves, window height, scenario pose `0.000 m` match, `y=0` swash edge, and `solidRocks` grounding all check out clean.)*

## Concrete Suggested Fixes

1. **Slipway & winch (`make-shore.mjs:60, 538-554`):** Remove the `-0.12` carve under sleepers (or lower `slip()` `from`/`to` by `-0.16 m`) so sleepers embed `2–3 cm` into beach; move winch onto the flat pad (`middle = [5.8, 0.72, -2.75]`) or extend all 4 legs down to `y = -0.60` + seat sills; end haul rope on a sleeper hook.
2. **Rowing boat, mooring rope, logs & barrel (`make-shore.mjs:307-377`):** Pitch/roll `boat()` (and its `beachSolids()` hull) to `normalAt(-76.9, 37.2, 1.5)` so keel embeds `-4 cm` along its full length, and compute mooring rope end directly from the boat's bow-stem eye; drop the `Math.max` center clamp on driftwood and align tipped barrel #2 `way` to local terrain tangent.
3. **Unify visual & physics terrain (`make-shore.mjs:89-95, 571-599`):** Build walkable visual mesh and `HeightGround` from the **same** uniform `1.0 m` grid with Jolt's `(0,0)-(1,1)` quad diagonal (`0.000 m` gap everywhere, replacing 3,600 hulls with 1 `HeightGround`), and place shore props using `drawn(x, z)` consistently.
4. **Boathouse colliders & pebbles/turf seam (`make-shore.mjs:58-60, 92-94, 582-587`):** Start slip collider at `y = 0.02` flush with interior floor, add colliders for both open doors + widened winch cranks, delay slipway bed cut to `x > hx + 5.6`, and steepen or vertex-blend the pebbles/turf seam.
