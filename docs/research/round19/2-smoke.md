# Smoke and Gunfire for a Battle — Lifecycle, Budget & Reuse

**Core design (upgrading Round 16's adopted 3-tier hybrid, `SPEED-IDEAS.md:551` `[read]`):**
1. **Tier A1 (Near 6-way puffs, `0–4 s`, `≤350 m`):** `384` GPU slots (`f/gunfire-16-*`, `f/smoke-64-*`; 3 fetches/px).
2. **Tier A2 (Far 1-fetch puffs, `0–6 s`, `350–1,000 m`):** `128` slots fixing Round 16's `350 m` drop-off critique (`SPEED-IDEAS.md:551` `[read]`): alpha-only (`1` fetch/px) + vertex sun/flash tint so distant broadsides stay crisp.
3. **Tier B (2-layer wind field, `4–90 s`):** toroidal `256×256×2` `Rgba16Float` over `1024×1024 m` (`4 m/texel`, `2.0 MB`; `0–18 m` dense slab + `18–38 m` thin veil keeping topmasts clear, `SPEED-IDEAS.md:434` `[read]`), stepped `10 Hz` by `eng_env` wind + rain washout.
4. **Tier C (Camera froxel box, `O(1)` inside-cloud):** `128×72×48` (`442,368` cells, `0.5–1,000 m` exp Z, `10.62 MB`), 1 3D fetch/px in `cinema/haze.wesl:144` `[read]`.
5. **Shared `VolumeFlash[16]` (`512 B` uniform):** zero Bevy `PointLight`s — one lamp wakes every unseen crewman's bones (`scene.rs:318,325`, `SPEED-IDEAS.md:567` `[read]`).

## 1. 90-Second Battle Lifecycle (4 Ships × 20-Gun Broadsides, Wind, Rain, Low Sun)

- **Birth (`0–0.3 s`):** Straight muzzle jet (`f/gunfire-16-rgba.png` blackbody RGB + opacity A, `INDEX.md:12,53,149-151` `[read]`) + `0.15–0.3 s` `VolumeFlash` (`2200–2800 K` `[guess]`). Flame retracts by `0.3 s` and dies by `1 s` (`b/01-gunsmoke-*`, `INDEX.md:12` `[read]`).
- **Billow (`0.3–4 s`):** Near ports (`≤350 m`) spawn `f/smoke-64-{alpha,light-pos,light-neg}` cauliflower (`INDEX.md:12,53,145-147` `[read]`), faded via lifetime curve (`f50–63` hold `max alpha ~229`, `INDEX.md:53` `[read]`). Far broadsides (`350–1,000 m`) spawn Tier A2 1-fetch puffs (`f/smoke-64-alpha` or `c/11..14`, `INDEX.md:117-120` `[read]`), culling only projected radius `<2 px` `[guess]`.
- **Drift & rain washout (`4–90 s`):** Over `2–4 s`, Tier A mass-conservingly splats into `3×3` Tier B texels (`w_low=smoothstep(22,14,y)`) while fading `[guess]`. Tier B advects via `Moment::mean_wind(9/28 m)` (`eng-env/src/lib.rs:174` `[read]`), diffuses (`D=0.6 m²/s`), hugs water (`0–18 m`), and thins over `90 s` (`b/01-gunsmoke-10s/30s/90s`, `INDEX.md:12,87-89` `[read]`). **Rain washout:** `Rain::share()` (`cinema/rain.rs:54` `[read]`) adds downward drag (`-k_rain*rain`, clamping upper-slab transfer so smoke stays low) and speeds decay (`λ=λ₀*(1+1.8*rain)` `[guess]`).
- **Lighting, occlusion & wet-deck reflections:**
  - *Smoke + cast shade:* Low sun lights Tier A1 via 3-fetch 6-way (`dot(l*l,select(neg,pos,l>0))` `[remembered]`) + forward Mie rim; Tier B/C use 4-tap Tier B sun march + Henyey-Greenstein (`g=0.45`). Top-16 `VolumeFlash`es (by `I/max(d²,1)`, culled `>180 m` or `atten<0.01` `[guess]`) drive warm orange interior glow (`INDEX.md:15` `[read]`). Decks/sails/water take 1 Tier B sun-ray fetch for smoke shade (gated by `roofed()`, `surface.wesl:60-82` `[read]`).
  - *Hiding ships cleanly:* CPU visibility culls hulls behind Tier B optical depth `τ>4.0` (`T<0.02`, `SPEED-IDEAS.md:434` `[read]`); Tier C masks silhouettes smoothly.
  - *Wet deck (`cinema/gleam.wesl` `[read]`):* `gleam` runs after `main_opaque_pass_3d` and *before* `haze` (`gleam.rs:74` `[read]`), so screen-space hits miss post-haze smoke. On ray miss (or behind `flats` on `origin/night/splash:gleam.wesl:133-161` `[read]`), intersect `reflect(-to_eye,up)` with the `y=9 m` Tier B slab (**1 2D fetch**) + analytic `VolumeFlash[16]` specular before `sky_there(ray)` (`gleam.wesl:171` `[read]`). Wet planks reflect pale smoke + orange flashes (`INDEX.md:15` `[read]`) while keeping `gleam`'s `old.a∈(1.01,1.5)` contract (`gleam.wesl:118`, `surface.wesl:459` `[read]`).
  - *Sails, faces & water:* `surface/thin.wesl:1-29` `[read]` is thin-rope widening (`LEAST=1.4 px`); sail translucency is `diffuse_transmission` in `surface/surface.wesl:414-433` `[read]`. A compact `VolumeFlash[16]` loop in: (a) `surface.wesl:450` lights sail fronts (`saturate(N·L)`) and warm backs (`diffuse_transmission*saturate(-N·L)*vec3(1.0,0.72,0.42)` `[guess]`); (b) `character/skin.wesl:82-95` `[read]` feeds flashes into `sunk(p,flash,1.0,thin)` (`skin.wesl:29-39` `[read]`), bypassing clustered `lamps()` (`common.wesl:38-47` `[read]`); (c) `water/water.wesl:2463-2486` `[read]` reuses `glint_shape` (`1650-1659` `[read]`) + `water_mirrors` Fresnel (`1643-1646` `[read]`) for shimmering orange glints (`INDEX.md:15` `[read]`).

## 2. Hard ≤ 1.5 ms Budget on M1 Pro (Full-Screen Smoke Safety)

*Target: `≤1.5 ms` GPU at `2560×1440`, `DrawnShare=2/3` (`1707×960`, `join.rs:98` `[read]`). Anchors: measured `RainFolds` (`288`-line `Rgba16Float`, `rain.rs:155,518-526` `[read]`) takes `0.5–0.9 ms` (`SPEED-IDEAS.md:540` `[read]`); `5,184` crest spray cards add no measurable ms (`SPEED-IDEAS.md:548` `[read]`).*

| Pass | Resolution / Cap | Work Bound | Dynamic VRAM |
|---|---|---|---|
| **Tier A1+A2** | **`854×480`** (half `1707×960`, `11.1%` of 1440p): premult `Rgba16Float` + `(min_z,max_z)` `Rg32Float` | `≤512` 8-vert cutouts (`384` near 3-fetch, `128` far 1-fetch), front-to-back `under` blend, early-out `a>0.98`, **`≤6`/tile (`16×16`)** → **`≤2.46M` frags** | `6.56 MB` + `33 KB` |
| **Tier B** | `256×256×2` `Rgba16Float` ping-pong (`10 Hz`) + `64³ R8` curl LUT (`SPEED-IDEAS.md:85` `[read]`) | `131,072` texels every 6th frame (`1` wind + `1` curl + `1` bilinear) | `2.25 MB` |
| **Tier C** | `128×72×48` (`442,368` froxels) × 3 `Rgba16Float` (`prev`, `curr`, `integrated`) | Fixed `O(1)` compute (`1` Tier B + `1` curl + `4` sun + `≤16` flashes) + `1` 3D fetch/px in `haze.wesl` | `10.62 MB` |
| **Composite** | Cross-bilateral 4-tap into `1707×960` (`join.wesl:101-105` `[read]`) | Nearest-depth snap when `max_z-min_z>0.04·min_z` (`join.wesl:91-93` `[read]`); flash pixels tagged reactive (`a>1.5`, `join.wesl:189` `[read]`) | `0 MB` |

- **Dynamic VRAM: `~19.5 MB`** (`+17.3 MB` static BC4/BC7 `f/smoke-64-*`, `f/gunfire-16-*`, `SPEED-IDEAS.md:362` `[read]`).
- **Inside-the-cloud safety:** Tier A cards within `2.5 m` fade over `1.0–2.5 m` and splat into Tier C; tile overflow (`>6`) also demotes to Tier C `[guess]`. Standing dead-center in a 20-gun broadside draws **zero** full-screen near cards — Tier A fragments drop while Tier C stays `O(1)`.

## 3. `Tossed` Code-Reuse Audit & General Engine API

**`[read]` audit (`crates/eng-bevy/src/water/splash.rs` on `ca8de8e3` & `origin/night/splash` `6896d6e0`):** `Tossed(HashMap<String,Vec<Toss>>)` (`splash.rs:58-86`) feeds `throw()` (`511-568`), packing `STRIKES=32` (`39`) stateless analytic events (`LASTS=blows::FLIGHT=3.5 s`, `splash.rs:85`, `blows.rs:36`) into `Thrown` (`139-144`). Each slot draws `1,600` quads + `72×14` sheet (`42-44,243-272`) at **full scene res** (`depth_bias=1000.0`, `165-168`), using `fly(v,age,slows)` (`drops.wesl:99-103`), hardcoded `G=9.81` (`52`), and `apply_pbr_lighting` on `CLUSTERS` (`544-581`).

- **Can `Tossed` carry smoke? No — reuse 3 narrow helpers, keep smoke separate:**
  - *Share:* (1) keyed stateless history (`HashMap<String,Vec<_>>`, `splash.rs:77-81` `[read]`) for deterministic jumps/replays; (2) `room_for`/`arrives` ranking (`317-327,532-546` `[read]`) + distance `fewer`/`grows` scaling (`541-546` `[read]`); (3) analytic `fly(v,age,slows)` (`drops.wesl:99-103` `[read]`) with signed `a_y` for `0–4 s` bursts (spray, splinters, sparks, smoke, `SPEED-IDEAS.md:565` `[read]`).
  - *Separate:* (1) `STRIKES=32` & `3.5 s` cap fail `80`-barrel `90 s` battles; (2) full-res `apply_pbr_lighting` breaks `≤1.5 ms` vs `854×480` tile-capped 6-way shading; (3) `Tossed` lacks Eulerian state for `4–90 s` banks (Tier B), rain washout, occlusion, or froxels (Tier C), and hardcodes gravity/water-sheets (`drops.wesl:52,107-176` `[read]`).

**Zero-game-word emitter API (`cinema/plume.rs`):**
```rust
pub struct PlumeEmission { pub r#where: DVec3, pub how_much: f32, pub how_hot: f32,
                           pub how_fast: Vec3, pub for_how_long: f32, pub color: Vec3, pub radius: f32 }
pub struct VolumeFlash { pub r#where: Vec3, pub radiance: Vec3, pub radius: f32, pub for_how_long: f32 }
```
**Unchanged reuse:** **Chimney** = steady `how_hot>0`, low `how_fast`, grey, `0.4 m`, `45 s`; **burning sail** = continuous high-`how_hot` soot + `VolumeFlash`; **dust** = `how_hot≤0` tan burst (`12 s`, `2 m`); **kraken's breath** = huge `how_much`, `how_fast=22 m/s`, dense `how_hot<0`, olive-grey, `4 m`, `60 s`.

## 4. Smallest Trial (End-to-End Proof)

- **Scene:** 1 ship (wet deck, 1 mast/sail, 1 crewman by rail), `10°` sun, `10 m/s` crosswind, `Rain(0.0/0.7)`. Fire **1 staggered salvo** (`10` `PlumeEmission`s + `1` `0.25 s` `VolumeFlash`); capture **outside `150 m`**, **far `500 m`**, and **inside (`0 m`)** at `t=0.1,1,4,15,45,90 s`.
- **Visual checks:** (1) `f/gunfire-16-*`→`f/smoke-64-*` 6-way sun + orange flash; (2) Tier A2 puff crisp at `500 m`; (3) halo-free mast/rope cut; (4) wet oak reflects pale smoke + orange flash via `gleam` without breaking puddles/`flats`, while flash warms sail (front/back), face (`skin.wesl`), and water glints; (5) smooth `0–90 s` drift, rain washout, zero pop entering cloud.
- **Mac counters:** Smoke GPU pass `≤1.5 ms` (`2560×1440`, `DrawnShare=2/3`, outside **and** inside), Tier A frags `≤2.46M`, peak sprites/tile `≤6`, dynamic VRAM `≤20 MB`, and `place_things` active crew count (zero unseen crew woken during `VolumeFlash`).
