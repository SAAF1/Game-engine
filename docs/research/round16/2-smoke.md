# Gun Smoke for a Whole Battle — Volumetric Architecture

**Target:** 160 barrels (4 ships × 40) firing salvoes/staggered shots over minutes; drifting banks hide ships, internal flashes glow, sunlight shades exteriors, masts/sails cut cleanly; **~2 ms on M1 Pro at 2560×1440, including camera inside smoke.**

## Chosen Architecture
**Three-tier hybrid: Short-Lived 6-Way Sprites (Tier A, 0–4 s) → Persistent 2-Layer World Advection Field (Tier B, 4–240 s) → Camera Froxel Volume + Shared Small-Res Composite (Tier C).**
Builds on our locked plan: 2-layer wind-drifted maps (`SPEED-IDEAS.md:434` `[read]`), one small-res target like `rain_folds` (`SPEED-IDEAS.md:549`, `cinema/rain.rs:518-526` `[read]`), 6-way puffs (`pictures/INDEX.md:141-148` `[read]`), and an analytic flash list instead of Bevy `PointLight`s (`SPEED-IDEAS.md:550` `[read]`).

## 1. Shipped Architectures Compared

| Reference | Pros | Cons / Inside-Smoke Risk (M1 Pro TBDR) |
|---|---|---|
| **Multi-way billboards** — [*Skull & Bones*](https://realtimevfx.com/t/smoke-lighting-and-texture-re-usability-in-skull-bones/5339), [GPU Gems 3](https://www.cg.tuwien.ac.at/research/publications/2019/heinz-2019-psi/heinz-2019-psi-thesis.pdf) `[read]` | Crisp 0–3 s cauliflower; 3 fetches + 1 dot/light. | Multi-minute quad pileup; camera in 20–40 cards explodes overdraw; flat-card mast slicing; no cast shadows `[read]`. |
| **3D world voxels + raymarch** — [*CS2*](https://www.youtube.com/watch?v=_y9MpNcAitQ), [voxel survey](https://lgm.fri.uni-lj.si/papers/244517635.pdf) `[read]` | True 3D carving, zero pop, bounded interior work. | Fits ~10–15 m grenades; `1024×1024×60 m` at 0.5 m = `503M` voxels (`503 MB` `R8`) + 64–128 steps/px `[guess]`. |
| **Frustum froxels + injection** — [*AC IV*](https://bartwronski.com/wp-content/uploads/2014/08/bwronski_volumetric_fog_siggraph2014.pdf) (`160×90×64=921k`, ~100 m), [*Frostbite*](https://advances.realtimerendering.com/s2015/) `[read]` | O(1) inside smoke; 3D mast/sail slicing; unified sun/flash scatter (`1` 3D fetch/px). | Coarse froxels blur 0.3–3 s muzzle folds; no multi-minute world persistence without a world grid `[read]`. |

**Decision:** Tier A keeps crisp 0–4 s bursts; Tier B holds multi-minute wind-sheared banks in `2.0 MB`; Tier C renders banks and interior smoke in fixed O(1) froxel work `[guess]`.

## 2. State, Memory & Cadence

| Tier | Dimensions & State | VRAM | Cadence |
|---|---|---|---|
| **Tier A: Plumes** | Ring buffer: **512** GPU sprites (`64 B`) + **16** flashes (`32 B`) `[guess]` | **32.5 KB** (+ **17.3 MB** mipmapped BC4/BC7 `f/smoke-64-*` & `f/gunfire-16-*`; `1 B/px` BC7 `SPEED-IDEAS.md:364` `[read]`) | **60 Hz** (8 workgroups) |
| **Tier B: Banks** | Toroidal **`256×256×2`** `Rgba16Float` over `1024×1024 m` (`4 m/texel`), ping-pong (`×2`). Slabs: **0–18 m** (dense) & **18–38 m** (thin veil; topmasts clear, `SPEED-IDEAS.md:434` `[read]`). `(density, luma, age, base_y)` `[guess]` | **2.0 MB** + **256 KB** `64³ R8` curl LUT (`SPEED-IDEAS.md:85` `[read]`) | **10 Hz** (every 6th frame: semi-Lagrangian `Moment::mean_wind(9/28 m)` `eng-env/src/lib.rs:174` `[read]`, `D=0.6 m²/s`, decay) |
| **Tier C: Froxels** | **`128×72×48`** (`442,368` froxels, 48% of AC4 `[read]`), exp Z `0.5–800 m`; 3 `Rgba16Float` volumes (`prev`, `curr`, `integrated`) `[guess]` | **10.62 MB** (`3×3.54 MB`) | **60 Hz** (`0.1` temporal blend; inject/light + 48-slice accumulate) |
| **Sprite Target** | Half of `DrawnShare=2/3` (`1707×960` `cinema/join.rs:98` `[read]` → **`854×480`**, `409,920 px`, 11.1% of 1440p): premult `Rgba16Float` + `(min_z, max_z)` `Rg32Float` | **6.56 MB** (`2×3.28 MB`) | **60 Hz** (mirrors `RainFolds` `288`-line `Rgba16Float`, `rain.rs:155,518-526` `[read]`) |

**Dynamic runtime VRAM: ~19.5 MB** (`~36.8 MB` with static atlases).

## 3. Inside-the-Smoke Rendering, Upsampling & Flashes

1. **O(1) interior volume (Tier C):** Fixed `442,368` froxels (`1` Tier B + `1` 3D LUT + `4`-tap sun march in Tier B + ≤16 flashes), Hillaire slice integral `(S-S·e^{-σΔt})/σ` ([vgpu](https://vgpu.sh/primitives/froxel-volumetric-fog) `[read]`), applied via **1 trilinear 3D fetch/px** in `cinema/haze.wesl:144` `[read]`.
2. **Near-camera demotion:** Tier A sprites within `2.5 m` fade over `1.0–2.5 m` and splat directly into Tier C froxels — zero full-screen cards `[guess]`.
3. **Bounded Tier A overdraw:** Trimmed 8-vertex cutouts (`SPEED-IDEAS.md:109` `[read]`) draw front-to-back into `854×480` (`under` blend: `dst.rgb+=(1-dst.a)*src.rgb`), capped at **≤8 sprites/`16×16` tile** (overflow demotes to Tier C). Max Tier A work: `≤3.28M` fragments (~0.89× one 1440p pass).
4. **Halo-free mast/sail upsampling:** Downsample `DepthPrepass` (`join.rs:179` `[read]`) to `854×480` `(min_z, max_z)`; soft-fade Tier A against `max_z`. Composite at `1707×960` (before/in `join.wesl`, like `rain_veil` `join.wesl:101-105` `[read]`) via 4-tap cross-bilateral weights `bilinear_i/(1e-4+|z-z_i|/z)`. On edges (`max_z-min_z>0.04·min_z`, `join.wesl:92` `[read]`), snap to nearest-depth tap so rigging stays halo-free; mark flash-lit pixels reactive (`alpha>1.5`, `join.wesl:189` `[read]`).
5. **Analytic flashes:** 16-entry `VolumeFlash` uniform (`512 B`, zero Bevy `PointLight`s — avoids waking unseen crew in `scene.rs:313`, `SPEED-IDEAS.md:550` `[read]`). Tier C uses Henyey-Greenstein (`g=0.45`); Tier A uses 6-way maps.

## 4. Coalescing Rule & Distance LOD

- **Mass-conserving sprite→bank merge:** Tier A sprites live `T=4.0 s` (`u=age/T`; `INDEX.md:12` `[read]` shows cauliflower detaching by `3 s`). For `u∈[0,0.5]`: full sprite, zero Tier B write. For `u∈[0.5,1.0]`: each `10 Hz` step injects `Δm=m₀·(Δt/0.5T)` into `3×3` Tier B texels around `(x,z)` split by height (`w_low=smoothstep(22,14,y)`, `w_high=1-w_low`), fading alpha by `smoothstep(1,0.5,u)` `[guess]`. Overlapping writes sum linearly (clamped `σ_max=0.18 m⁻¹`) and shear into one bank; at `u=1` slots recycle (strictly ≤512 sprites).
- **Distance/angular LOD:** Skip Tier A if projected radius `<3 px` or distance `>350 m` (`INDEX.md:15` `[read]`) — deposit `m₀` straight into Tier B. Keep top 16 flashes by `I/max(d²,1)`; skip beyond `180 m` or `I·e^{-kr}/d²<0.01` `[guess]`. Expose Tier B optical depth (`τ>4` → `T<0.02`) to cull ships behind dense banks (`SPEED-IDEAS.md:434` `[read]`).

## 5. `f/smoke-64-*` & `f/gunfire-16-*` — Math & Limits

**Specs (`pictures/INDEX.md:53,141-148` `[read]`):** `f/smoke-64-alpha.png` (`2048²` 8×8 L; `f50–63` hold `max alpha ~229`, fade by lifetime curve), `light-pos` (`+X/+Y/+Z`), `light-neg` (`-X/-Y/-Z`); `f/gunfire-16-rgba.png` (`1024²` 4×4 blackbody RGB + opacity A; `f9–15` have `RGB=0`, relit via 6-way).

**6-way math (3 fetches/px; squared weights sum to 1 `[remembered]`):**
```wgsl
fn light_6way(L: vec3f, R: vec3f, U: vec3f, V: vec3f, pos: vec3f, neg: vec3f) -> f32 {
    let l = normalize(vec3f(dot(L,R), dot(L,U), dot(L,V)));
    return dot(l*l, select(neg, pos, l > vec3f(0.0)));
}
// Lit = albedo*(sky_hemi(pos,neg)+sun*shadow*light_6way(L_sun)+sum_i(I_i*atten*light_6way(L_i)))+fire_rgb
```

**Five hard limits — covered by Tiers B/C:**
1. **Camera crossing quad** → demoted to Tier C froxels within `2.5 m`.
2. **Flat-card mast/deck slicing** → Tier A stays small (`1–5 m`, `<4 s`); enveloping clouds use 3D Tier C.
3. **Multi-minute stretched banks** (`256²` puff tiles) → Tier B advects/diffuses continuous density.
4. **Smoke-cast shadows on decks/sails** → surface/water shaders do **1 2D fetch** of Tier B along sun ray (`cinema/roofs.rs:18-27` `[read]` shelters interiors).
5. **Horizon silhouettes & occlusion** → Tier B gives pop-free silhouettes and deterministic 2D occlusion.

## 6. General-Purpose Engine API (Zero Game Words)

`cinema/plume.rs` knows nothing about weapons or vessels; it reads `eng_env::Moment` (`eng-env/src/lib.rs:174` `[read]`):
```rust
pub struct VolumeSource {
    pub position: DVec3, pub amount: f32, pub velocity: Vec3, pub buoyancy: f32,
    pub albedo: Vec3, pub dissipation: f32, pub radius: f32, pub frame: Option<Quat>,
}
pub struct VolumeFlash { pub position: Vec3, pub radiance: Vec3, pub radius: f32, pub ttl: f32 }
```
**Unchanged reuse:** Chimneys and burning hulls submit continuous `VolumeSource` streams (`buoyancy>0`, soot `albedo`, base `VolumeFlash`); sea fog and dust submit wide low-velocity `VolumeSource` inputs (`buoyancy≤0`, long `dissipation`, direct Tier B injection).
