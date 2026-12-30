# Round 25: How the Ship Answers the Water

## Checking your pushbacks (`claude/relaxed-mccarthy-flg182`)

- **Card vs. frame ms:** `gputime.rs` adds barrier compute passes breaking M1 Pro overlap (`read`), explaining Job 82's `29.85–30.65 ms` card vs. `18.6–18.9 ms` frame, and `9.7–10.0 ms` card vs. `1.5–2.2 ms` frame without splashes (`measured`, `notes.txt` Job 82). Agreed to rank by frame ms. **Pushback:** `18.7 ms` misses 60 Hz (`16.67 ms`, `read`), and Job 78's breaking wave at `port` hit `19–22 fps` (`84 ms` gap, `measured`, Job 78).
- **Spray `42 -> 9` (`cf89729b`):** Trimming margins and thinning mist (`DENSER = 0.22`, `SPARSE = 0.08`, `read`, `drops.wesl`) cuts fill, **not the curtain look**: `MIST = 0.11`, `THICKEST = 0.79` (`read`) stay smoke over hollow air. Agreed old spray stays until loose water fills the rail (Section 2).
- **`aboard_film.wesl` on the brig:** Verified—`aboard.rs` (`soaked()`) skips `WetFilm` ship-wide if *any* mesh uses `SurfaceMaterial` (`read`). **Catch:** non-`SurfaceMaterial` meshes (guns, rigging, crew, props) lose `aboard_film` unless wired directly.
- **Two catches before Step 1:** (a) `Tank::wet()` (`pieces/take.rs`) adds `TOUCH = 1 mL`/step to the *free* cell beside a wall, caps at `8 mL`/wall (`200 mL/m² × 0.04 m²`), dries `1 mL` per `DRIES = 450` steps (`7.5 s` at `DT = 1/60 s`, `60 s` dry, `read`, `pieces/take.rs`/`eng-core/lib.rs`), and **never runs down**—one slap leaves a bulwark `1/8` wet. (b) `surface.wesl` applies `wet *= outside` (`outside = 1 - smoothstep(0.5, 0.75, corner)`, `read`), **erasing wetness in bulwark seams, mast collars, coamings, and stairs**, and blocks wall `mirror` gleam (`up > 0.93`, `read`).

## 1. Will Steps 1 and 2 cure the "film", or only darken wood?

They ground lying deck water—fixing half the disconnect—**but will not cure the "film curtain."** Still wrong, most disturbing first:

1. **Old rail spray fighting loose water:** `drops.wesl` mist cards hover like smoke instead of solid sea.
2. **Hollow air over the rail:** `beads` drops sparse falling water from its skin (Section 2), so waves vanish above the rail and reappear on deck.
3. **Rigid, silent ship and crew:** `5,000` pieces of `2 L` (`10 t`, `read`, `pieces.rs`/Job 82) slam the rail while hull, camera, rigging, sails, and crew stay frozen.
4. **No obstacle rebound & thin hatch spill:** Water passes carriages, mast, and coaming without slap sheets; into the hatch *"only drops and tufts fall"* (`read`, Job 78).
5. **Upright stripes & flat foam:** `lit.wesl` maps foam via `ship.xz + vec2(0.28, 0.16) * ship.y` (`read`), pulling falls into stripes; `froth.lump` only dims diffuse occlusion (`0.72–1.0`, `read`).

## 2. Solid tongue over the rail from ~5,000 pieces of 2 L at ≤ 1 ms more

**Diagnosis (`read`, `beads/`):** A `2 L` piece (`wide = 0.126 m`, `move.wgsl`) gets up to `64` beads (`3.15 cm`; `BEADS = 75,000`, `handfuls.rs`/`engine.rs`). Over the rail, `move.wgsl` expands `room` to `0.36 m` (`FARTHEST = 0.45 m`), scattering beads across ~`800` `6.25 cm` cells (`SMALL = 0.0625 m`). `around.w` drops below `0.24`, tripping `joins <= 0.35` (`out.radii = 0`) into `3–6 mm` dots. `plate` depth needs `joins > 0.85 && froth > 0.5` (`move.wgsl`), and `lit.wesl`'s `1 - exp(-(0.9 + 6 * cloudy) * through)` hides only `~13–30%` at `10–20 cm`.

**Best proposal — Flow-Aligned Ribbons + Aerated Extinction (`+0.4–0.8 ms` frame, `guessed`):**
Reuse existing passes and `75,000` beads at half-res (`854×480` on M1 Pro at `2560×1440`, `44%` dots = `1707×960`, `read`):

- **Solid core:** Tighten falling `room` (`move.wgsl`) to `0.14–0.20 m` (`guessed`) when `here.a > 0.08` so `around.w > 0.45`. Lower `plate` occlusion from `joins > 0.85` (`read`) to `0.45` (`guessed`) so the core writes depth. Flatten beads along `piece.stretch` and velocity tangent, aspect `≤ 3.5:1` (`guessed`)—sheets, never streaks or balls.
- **Opaque core & foam:** Raise falling extinction (`lit.wesl`) to `1 - exp(-(1.8 + 14.0 * airy) * through)` (`guessed` vs. `0.9 + 6.0 * cloudy`, `read`), hiding `~92%` behind a `15 cm` core while rims stay clear. Project falling foam (`1 - water.lies`) in velocity-tangent / 2-axis triplanar space.
- **Tearing edges:** Perturb `skin.wgsl` `cover` with flow-advected 3D noise to break jelly edges into lobes; draw `joins < 0.35` rim beads as `2–5 cm` multi-drop clusters (`guessed`, `drops.wgsl`).
- **Cost (`guessed` from Job 82 `beads` `3.5–4.7 ms` card, `measured`):** `move` `+0.0`, `beads` `+0.2–0.4`, `skin` `+0.1`, `lit` `+0.1–0.3` → **`+0.4–0.8 ms` frame**. Dialing `drops.wesl` curtains back to mist gives a **net win**.

**Rejected:** (1) **Quadruple beads (`250,000+`) or `10 cm` cells:** `8×` FLIP cells, `+2–4 ms` frame (`guessed`), still clear without `joins`/extinction fixes. (2) **Widen `skin.wgsl` blur (`TAPS`/`STEP`):** `even` takes `1.1–2.0 ms` card (`measured`, Job 82); widening adds `+1–2 ms` frame (`guessed`) and makes jelly.

## 3. What else should answer the water? (Ranked by belief-per-cost)

Hooks (`read`): `sim.rs` applies `Tank::push()` to the `400,000 kg` hull (`storm_loose.scenario.ron`), `eng-audio` has `foley.rs`/`weather.rs`, and `cloth.wesl` darkens via `settings.w`.

| Rank | Response | Belief | Frame cost (`guessed`) | Hook |
|---|---|---|---|---|
| 1 | **Sound (thump, wash, pour)** | Huge | `0.0` GPU / `<0.2 ms` CPU | `Tank::push()` + `Tank::came` in `eng-audio`. |
| 2 | **Ship shudder (camera/hull)** | Huge | `<0.05 ms` CPU | High-pass `Tank::push()` → `0.15–0.4 s`, `6–14 Hz` jolt. |
| 3 | **Men (brace) + wet clothes** | High | `0.1–0.2 ms` CPU / `0.0` GPU | `Tank::at()` brace; `Tank::wet()` → `cloth.wesl`. |
| 4 | **Ropes (whip & darken)** | Med-high | `0.1–0.2 ms` | Sway on `Tank::push()`, darken from wet grid. |
| 5 | **Loose things (coils/crates)** | Medium | `0.2–0.5 ms` CPU | Drag props via `Tank::at()`; needs clutter. |
| 6 | **Sails (foot spray & kick)** | Low-med | `<0.05 ms` | Mostly above frame; `surface.wesl` wets sails (`read`). |

**Top three from deck camera:** **(1) Sound**, **(2) Ship shudder**, **(3) Men bracing + wet clothes** (wet ropes fourth).

## 4. Wetness from 20 cm cells without squares (2 lookups/pixel)

- **Store:** Pack ship-local `Tank::wet()` into one 3D `Rg8Unorm` texture (`~50×30×150 ≈ 225 KB`, `guessed`), uploading dirty `field.changed` boxes (`read`, `drawer.rs`). **R** = soak (`60–120 s` dry, `guessed`); **G** = run film (`8–15 s` dry, `guessed`).
- **Update (`pieces/take.rs`):** On wall hit (`walls > 0`), set `G = 1.0` on **both** free and wall cells. Every `4–8` steps (`~0.1 s`, `guessed`), advect `G` one cell down along ship-local gravity (`Tank::down()`/`felt.pull`, tilting with roll), soak `G -> R`, and decay both.
- **Read (`surface.wesl`, 2 lookups/pixel, replacing `splashed()`):** Nudge ship-local `at` (`read`) `+0.1 m` (`guessed`) along local normal. **Lookup 1:** sample `rough` 3D noise (`read`) stretched along plank grain on decks (`up > 0.7`) and `14:1` downward (scrolling `-time * speed`, `guessed`) on walls (`1 - abs(up)`), warping UVW `±0.12 m` (`±0.6` cell, `guessed`) to erase `20 cm` squares. **Lookup 2:** trilinear sample the 3D `Rg8Unorm` texture—`R` darkens, `G` drives gloss, rivulet bumps, and wall `mirror` gleam (drop `up > 0.93` cutoff!). Gate `outside` (`corner`) to rain only so corners/stairs soak. Net cost vs. `splashed()`: **`~0.0 to -0.1 ms`** (`guessed`).

## 5. Test for "does the ship answer?" (10 yes/no checks)

Run on one breaking-wave still or five seconds of deck film:

1. **Opaque core:** Are rail and horizon hidden behind the plunging core? (Y/N)
2. **No smoke halo:** Is air above the tongue free of a wide semi-transparent curtain? (Y/N)
3. **Torn crest, no stripes:** Does the rim tear into clumps with zero vertical/diagonal stripes? (Y/N)
4. **Walls darken:** Within `0.5 s`, do red bulwark, mast foot, and carriage darken and gloss? (Y/N)
5. **Downward runs:** For `5 s+`, do wet streaks slide down bulwark/coaming without `20 cm` squares? (Y/N)
6. **Wet corners & stairs:** Do bulwark seam, mast collar, and coaming/stairs darken where hit? (Y/N)
7. **Grounded rim:** Does every deck-water edge show a dark contact line and darker wood beneath? (Y/N)
8. **Obstacle rebound:** Does surging water kick an opaque upward splash off carriage, mast, or coaming? (Y/N)
9. **Physical shudder:** On impact, does camera/hull jolt cleanly (and crew/ropes react)? (Y/N)
10. **Sound sync:** Does a low timber thud hit on impact, followed by deck wash and hatch pour? (Y/N)

## 6. Invented reference photo with the 3 places that matter most

![Invented storm deck reference with the 3 key interaction zones marked](https://raw.githubusercontent.com/SAAF1/Game-engine/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/research/round25/reference-marked.jpg)

1. **Solid plunging core & tearing crest:** Dense green-white water hides rail and sea behind its core while the crest tears into clumps—never a curtain.
2. **Soaked upright bulwark & vertical runs:** Red timber darkens deeply, catches sky sheen, and streams downward in irregular rivulets.
3. **Dark wet rim, shade & hatch spill:** Frothy surge darkens the coaming lip and shadowed corner ahead of it, sits with crisp contact shade, and spills bodily down the wet stairs.
