# Round 7 — Recorded 3D Fluid Playback: Film-Grade Particle Water at ~1.2 ms

> **Premise:** The `@mogmek` water-tank demos (`8M` particles, volumetric raymarch) look ten times more real than a waving heightfield "cloth" because they show **translucent emerald crests, swirling underwater bubble clouds, overhanging curling barrels, torn lacy liquid webs, crisp 1–2 px ballistic droplets, and spray casting shadows on the wave behind it**.
> You cannot simulate `8M` 3D particles across a `40 km` storm ocean in `< 4 ms` on an M1 Pro (`200 GB/s`: even one read+write of `8M × 32 B = 512 MB` takes `2.6 ms` before any physics or rendering `[guess]`).
> **The Shortcut:** Run a high-resolution 3D fluid tank simulation (`MLS-MPM` / `FLIP`) **ONCE offline**, record compact, **100% relightable** 3-track fluid clips (`~11 MB` total for 16 clips), and play back `~24` warped, live-wind-driven instances simultaneously on top of our fast `< 2.5 ms` open-sea mesh (`ROUND6-SEA-4MS.md`).
> **Core Engineering Questions Answered Here:**
> 1. What exactly gets recorded (so it relights dynamically, bends in live wind, and stays `< 15 MB`)?
> 2. **How do we hide where the recording meets our live sea?** (Six seam-killers.)
> 3. **How do we hide repeats?** (Ten anti-clone tricks turning 16 clips into thousands of unique splashes.)
> **Epistemic rules:** Every factual claim is tagged **`[read]`**, **`[remembered]`**, or **`[guess]`**. Ideas only, no engine code touched.

---

## 1. What We Record Offline (Never a Flat Video — A 3-Track Relightable Clip)

Naive pre-baked water fails because baking RGB video breaks whenever the camera orbits or the sun moves, and baking raw meshes explodes VRAM (`500 MB` per splash). Instead, record each `1.5–3.0 s` fluid event from an offline high-res tank simulation into **three tiny, geometry+physics tracks** that stay 100% relightable at runtime:

| Track | What Is Stored From the Offline Tank | Size per Clip | Why It Works at Runtime |
| :--- | :--- | :---: | :--- |
| **Track A: Liquid Core** | **Delta displacement `(Δx, Δy, Δz)`** relative to the tank's rest water plane (NOT absolute height!), encoded as a compact quantized `u16` morph mesh (`~1,200` verts × `24` keyframes, flow-interpolated to `60/120 Hz`) — or a sparse `64×32×32` density volume for overhanging barrels. **Boundary skirt strictly clamped to `Δ = 0`, `t = 0` and `t = T` clamped to `Δ = 0`.** | `~180–250 KB` | Conforms mathematically flush onto any curved live ocean swell; carries real >90° overhanging curls that heightfields cannot represent. |
| **Track B: Droplet Birth Records** | **Do NOT store 60 frames of particle positions!** Store ONLY each torn airborne droplet's **birth record**: `(t_birth, pos_0, vel_0, radius, sheet_id)` = **`16 bytes` per droplet** (`25,000` droplets/clip). | `~400 KB` | Once water leaves the surface, motion is ballistic + drag + wind! Evaluating `p(t) = pos_0 + vel_0·τ + ½g·τ² + wind_drift(τ) + curl(p)` in a 10-line GPU shader gives **smooth 120 Hz motion**, **live wind bending**, and **zero flipbook stair-stepping**! |
| **Track C: Underwater Bubbles & Surface Foam** | A tiny `64×64×4` (or 2-layer `64×64`) `R8` **scalar density sequence** (`16` keyframes) recording (1) swirling submerged air-bubble plumes plunging beneath the surface and (2) surface whitewater streaks rising back up. **Zero baked color!** | `~128 KB` | Takes 100% live sun, sky, storm-cloud, lightning, and cannon-flash lighting; delivers the thick, volumetric underwater bubble clouds that kill the "rubber cloth" look. |

### The Starter Library: `16` Tank Clips = **`~11.5 MB` Total VRAM**
- **4 Storm Breaking-Wave Curls:** steep spilling peak, hollow plunging barrel, pyramid cross-sea burst, wind-ripped crest.
- **4 Ship Bow & Hull Impacts:** sharp bow stem slice, flare-cheek upward blast, broadside hull slap, stern squat churn.
- **4 Green-Water Deck Surges:** gunwale overtopping arch, heavy deck-flood tongue, bulwark rebound spray, scupper gush.
- **4 Cannonball / Debris Water-Entry Plumes:** steep crown, tall central jet, glancing ricochet skip, heavy spar splash.

---

## 2. How We Hide Where the Recording Meets Our Sea (The 6 Seam-Killers)

Every visible seam between a recorded fluid clip and a live sea comes from one of six mismatches: **(1) height/slope jump, (2) optical/color mismatch, (3) hard intersection line, (4) velocity mismatch, (5) sudden pop-in/pop-out, or (6) hull clipping.** Kill all six together:

### Seam-Killer 1 — Curvilinear Wave-Frame Warping ("Ride the Live Swell, Never a Flat Plane")
Never place a recorded flat-tank clip on a flat horizontal plane `y = sea.level`. Instead, warp every Track-A vertex, every Track-B droplet birth point, and every Track-C bubble coordinate into the **live ocean's moving tangent frame** at `(u, v, t)`:
$$P_{\text{world}} = P_{\text{sea}}(u, v, t) + \Delta x \cdot \mathbf{T}_u + \Delta z \cdot \mathbf{T}_v + \Delta y \cdot \mathbf{N}_{\text{sea}}$$
- $P_{\text{sea}}(u, v, t)$ is our live 112-wave ocean position (height + Gerstner horizontal shift); $(\mathbf{T}_u, \mathbf{N}_{\text{sea}}, \mathbf{T}_v)$ is the live wave's orthonormal surface frame.
- Because the outer 20% skirt of every Track-A clip smoothly decays to `Δ = (0, 0, 0)`, the recorded breaking wave **mathematically merges flush** into the moving 112-wave swell — zero gaps, zero floating edges, zero clipping troughs!

### Seam-Killer 2 — Byte-for-Byte Identical Ocean BRDF (Zero Lighting/Color Seam)
**Never** shade Track A with a separate material or baked tank lighting!
- Track A's liquid core executes the **exact same `f16` ocean BRDF** as our open sea: identical sky reflection, identical sun Fresnel, identical Beer-Lambert teal-to-emerald thickness glow, identical `through_air()` storm haze, and identical `lace.png` foam curve.
- On the outer 20% skirt, blend Track A's surface normal smoothly into the live sea's normal `N_sea` via a radial cosine feather. When position, normal, and shader math match identically at the boundary, the weld disappears even under harsh grazing sunset specular!

### Seam-Killer 3 — Depth-Softened Skirt + Foam/Bubble Collar ("Bury the Weld Where Nature Puts Foam")
Where a plunging barrel or bow blast slams back down into our live sea, real physics *always* generates dense aerated foam and plunging bubble clouds right along the impact perimeter.
- Apply a **soft depth-difference fade** (`smoothstep(0.0, 0.25 m, sea_depth - clip_depth)`) along the skirt so there is never a razor-sharp triangle intersection line.
- Stamp Track C's **underwater bubble density + surface foam** into the *live ocean pass underneath* across a **`1.5×` wider footprint** than Track A's geometry! In the main ocean shader, step **2 short parallax offsets *underneath* the surface** along `refract(-V, N, 1/1.33)` to read those submerged bubbles — visually stitching the recorded splash deep into the live ocean body.

### Seam-Killer 4 — Velocity & Froude-Speed Matching
A recorded splash instantly looks "pasted on" if it drifts at the wrong speed relative to the sea or ship.
- **Breakers:** Translate the clip center across the sea at the live dominant wave's **phase speed** `c = √(g / k)` along wave direction, and modulate playback speed to match wave steepness evolution.
- **Bow slams & deck surges:** Anchor the clip in **ship-local space** (`bow` or `gunwale` frame), and add `(v_ship_world - v_water_world)` + live `WindField(x, z, t)` directly to every Track-B droplet's initial velocity `vel_0`! A bow splash on a ship plowing 9 knots into a 25-knot crosswind automatically shears downwind and streams aft across the deck.

### Seam-Killer 5 — Zero-Pop Lifecycle & Foam Handoff to the Live Sea
- **Birth:** Only trigger a breaking-wave clip when live wave Jacobian `J` crosses the breaking threshold (starting strictly from `Δ = 0` at `t = 0`), or a bow-slam clip when bow immersion velocity spikes.
- **Death & Handoff:** When the 2-second recorded splash subsides back to `Δ = 0`, it does **not** vanish into clean blue water — its Track-C foam & submerged bubble trail **writes into the live ocean's persistent wake/foam buffer** (from Round 6's `256×256` local disturbance buffer), so lacy whitewater and rising bubbles linger naturally for `10–20` seconds afterward!

### Seam-Killer 6 — Hull & Deck Conformance Without Poking Through Planks
- Record bow-slam and deck-surge clips against a **canonical smooth hull-cheek / gunwale wall** in local `(along_rail, inward_from_rail, height_above_deck)` coordinates.
- At runtime, bend `(along_rail, inward)` to follow the actual ship's gunwale spline and deck camber, clip exterior splashes against the **hardware hull-cap stencil** (zero water poking into dry cabins!), and bounce Track-B deck droplets off the ship's **existing top-down roof/deck heightmap** (`crates/eng-bevy/src/cinema/roofs.rs` `[read]`) + coarse cannon/mast capsules!

---

## 3. How We Hide Repeats (10 Anti-Clone Tricks Turning 16 Clips Into Thousands)

Human eyes are ruthless pattern detectors: two identical splashes within 5 seconds instantly destroy realism. Combine **ten orthogonal anti-clone tricks** so no two instances ever share a silhouette, timing, or spray outline:

1. **Per-Instance 3D Smooth Domain Warping (Breaks the Silhouette):**
   - Displace every Track-A vertex and Track-B birth position by a low-frequency 3D smooth noise/curl vector keyed to `(world_xz, instance_seed)` (`±15–30%` of clip width). Shifts where the highest plume peaks, twists straight crestlines into S-curves, and bends symmetric splashes into lopsided storm blasts.
2. **Froude-Scaled Size + Time Scaling (`t ∝ √L` — The Film VFX Physics Secret `[remembered]`):**
   - Vary each instance's scale (`0.6×–1.6×`) by live wave/impact energy, **and scale playback time by `√scale`**!
   - Why this matters: gravity scales as `L / t²`. Playing a `1.5×` larger splash `1.22×` slower makes it feel **massive, heavy, and thunderous**; playing a `0.6×` splash `0.77×` faster makes it feel crisp and choppy — the human brain doesn't even register them as the same clip!
3. **Mirroring + Anisotropic Stretch + Yaw Jitter (`×16` Base Variants):**
   - Randomly mirror X (`±1`), stretch width vs. height independently (`0.75×–1.35×` along crest vs. across crest), and jitter yaw (`±15°` for breakers, `±360°` for cannonball plumes).
4. **Live-Wind + Per-Droplet Drag Jitter Re-Advection (Track B Never Repeats!):**
   - Because Track B stores **birth records** and integrates trajectories live, adding gusting `WindField(x, z, t)` + per-droplet random air drag (`±35%` simulating big heavy drops vs. fine mist) + 3D curl-noise eddies guarantees **two plays of the exact same clip produce completely different lacy spray veils and wind-torn wisps!**
5. **Stochastic Droplet Thinning ("Different Holes in the Lace"):**
   - Each instance keeps a different deterministic subset (`30–90%` driven by live impact energy + `hash(droplet_id, instance_seed)` spatial mask) of its `25,000` recorded droplets. Gentle impacts keep 35% (airy lacy curtains); violent slams keep 90% (dense opaque roaring fans).
6. **"Frankenstein" Cross-Track Superposition:**
   - Never lock Track A, B, and C to the same clip ID! Mix **Liquid Core from Clip #1** + **Droplet Burst from Clip #3 (mirrored, `+0.12 s` offset)** + **Bubble Plume from Clip #2 (rotated `90°`)**.
   - Even with just `4` breaker clips, `4 × 4 × 4 × 2 = 128` structurally distinct combinations exist *before* warping or wind!
7. **Mutually-Prime Staggered Layering for Continuous Bow Waves:**
   - Continuous bow spray (`photo-1`/`photo-2`) must never look like a 2-second loop. Overlap **2–3 different bow-slam clips** at staggered phases with mutually prime playback ratios (`0.83×`, `1.00×`, `1.19×`) modulated by live bow pitch velocity — the composite interference pattern never visibly repeats!
8. **World-Space Anchored Foam & Micro-Ripples:**
   - Sample `lace.png` and micro-ripple normal maps in **advected world coordinates**, NEVER clip-local UVs — so fine surface bubbles, specular sparkles, and foam holes are 100% unique on every instance.
9. **Screen-Space Anti-Clone Director (Spatial + Temporal Cooldown):**
   - A tiny 16-entry ring buffer enforces two hard rules: **(a)** never play the same `clip_id` simultaneously within `40°` horizontal screen angle, and **(b)** never reuse the same `clip_id` on the same ship within `8 seconds`.
10. **Live Ship-Obstacle Shattering:**
    - On bow slams and deck surges, droplets colliding with the live masts, shrouds, bulwarks, and cannons naturally break symmetry depending on exact ship roll and wave angle at impact.

---

## 4. How Track B Droplets Render Without Looking Like Blurry Smoke (The Crisp-Drop Trick)

Our current `spray.rs` draws `~5,000` large alpha-blended cards with `discard` + `check_ships()` + `apply_pbr_lighting()` (`[read]` `water.wesl` lines 2224–2268) — heavy overdraw, and soft cards tend to look like fog.
- Instead, render Track B's **`200,000` active micro-droplets** across all ~24 live clips as **1–3 pixel velocity-stretched micro-splats** into a screen-space spray buffer (compute `atomicAdd` density + depth-tested against ships & sea, ZERO `discard`!):
  - **Dense zones automatically fuse into crisp lacy white sheets**; **sparse edges shatter into razor-sharp sparkling individual water drops** (`photo-1`, `photo-2`, `photo-3`!).
  - Add a **4-tap directional screen-space shadow** from the spray buffer onto the ocean behind it + warm backlit rim glow toward the sun (`photo-3`!).

---

## 5. Honest Additive Budget on M1 Pro (`2560×1440`)

Budgeting **`24` simultaneous recorded fluid events** (`12` storm breakers + `4` bow slams + `4` deck surges + `4` cannonball splashes) with **`200,000` live droplets** on top of Round 6's Rank #1 open-sea base (NO multiplied savings — strictly additive):

| Pass (Native `2560×1440`, M1 Pro `200 GB/s`) | Work Counted | Deck View (`1.65M` sea px) | Wide-Sea (`2.40M` sea px) |
| :--- | :--- | :---: | :---: |
| **Open-Sea Spine** (from `ROUND6-SEA-4MS.md`: `60K` stabilized verts × `112` waves + hull stencil + prepass + `f16` ocean BRDF + local `2K` wake splat) | `60K` verts, `1.65M`/`2.40M` visible px | `2.30 ms` | `3.00 ms` |
| **Track A — `24` Warped Recorded Liquid Cores** (curvilinear wave-frame warp + same `f16` ocean BRDF + depth-softened skirt) | `24 × 1,200 = 28.8K` verts, `~180K` px | `0.35 ms` | `0.40 ms` |
| **Track B — `200K` Live-Wind Ballistic Micro-Droplets** (`16 B` birth read = `3.2 MB` + ballistic/curl/wind integration + `1–3 px` compute micro-splat + 4-tap spray shadow) | `200K` particles, `~250K` splatted px (near-zero overdraw!) | `0.50 ms` | `0.55 ms` |
| **Track C — Submerged Bubble Clouds & Foam Handoff** (stamp `24` density slices + 2-tap parallax underwater bubble read in ocean shader) | `24 × 64²` writes + `2` extra taps on frothy sea px | `0.25 ms` | `0.30 ms` |
| **TOTAL (Additive, Native `2560×1440`, Zero Live 3D Fluid Solver!)** | **Open sea + `24` film-grade particle splashes (`~11.5 MB` VRAM)** | **`3.40 ms`** `[guess]` | **`4.25 ms`** `[guess]` |

*(With `2/3` MetalFX scaling on wide-sea if needed, even wide-sea sits comfortably around `~2.5 ms` `[guess]`.)*

---

## 6. What a Player Might Still Notice (Honest Failure Modes)

1. **Deck-flooding persistence after 3 seconds:** A recorded deck-surge clip looks spectacular crashing over the rail and racing across the planks, but once the 3-second clip ends, deep standing water sloshing back and forth on a rolling deck for 10 seconds still needs either a tiny `64×32` deck shallow-water sheet (already in `SPEED-IDEAS.md`) or Round 6's `512`-blob deck fluid to receive the handoff.
2. **Extreme close-up (`< 1.5 m`) on a Track-A mesh morph:** A `1,200`-vertex morphed liquid core looks razor-sharp at `5–50 m`, but if the player puts their face `0.5 m` from a bow-slam core, coarse mesh facets can show unless hidden behind dense Track-B micro-droplets and world-space micro-normals.
3. **Hard hull silhouette mismatch on odd ship shapes:** A bow-slam clip recorded on a classic wooden frigate bow will need a separate clip (or stronger spline warp) for a flat-nosed barge, pier wall, or rocky cliff.
4. **Offline authoring loop:** Someone (or an automated Houdini/Blender/Taichi/MPM script run by an agent!) has to generate the `16` clean tank recordings with proper `Δ = 0` skirt decay and droplet birth extraction — a 1-time pipeline tool (`tools/fluid-bake`), NOT runtime work.

---

## 7. The Two Smallest Kill Tests (Falsify Before Building a Pipeline)

1. **Kill Test 1 — The Seam Test (`< 1` day):**
   - Bake **ONE** simple offline breaking-wave tank clip (`Track A` 1,200-vert delta mesh + `Track B` 20K droplet birth records + `Track C` 64×64 bubble/foam sequence) and warp it onto our live 112-wave sea using Seam-Killers 1–3 under both bright golden-hour grazing light and overcast storm light.
   - **Killed if:** a sharp eye viewing a still `2560×1440` screenshot and a 5-second slow pan can point to the skirt boundary where the recorded wave meets the live sea, OR if Track B's `1–3 px` micro-splats flicker/shimmer worse than current `spray.rs` under TAA.
2. **Kill Test 2 — The Repeat-Blindness Test (`< 2` hours once Test 1 runs):**
   - Spawn **12 simultaneous copies** of that **SINGLE** clip across the storm field using Domain Warping + Froude Scaling + Mirroring + Live Wind + Stochastic Droplet Thinning (`§3` tricks 1–5), render a 10-second battle video from the masthead camera, and ask a human reviewer to spot which splashes came from the same recording.
   - **Killed if:** two splashes are easily spotted as clones from the masthead view (meaning we need more than `4` clips per category or stronger low-frequency warp).

---

## 8. Live vs. Recorded Boundaries (Different Sea States, Ship Sizes, Low/Sinking Ships & Shores)

Recorded 3D fluid playback is **NOT** all-or-nothing. Drawing a strict line between what stays **100% live** and what uses **1–2 s warped clips** prevents the "canned video" failure mode:

| Always 100% LIVE & Interactive | Recorded Offline (`1–2 s` Clips, Warped Live) |
| :--- | :--- |
| **The entire ocean surface** (Sea State 0 glass → Sea State 9 hurricane + shallow-water refraction). | **Overhanging curling wave lips** (the brief 1–2 s fold past 90° that heightfields cannot form). |
| **Gunwale overtopping tests** (`wave_y > gunwale_y` checked live around every ship's actual rail height — low rowboats and sinking ships naturally take on water constantly!). | **Initial 1 s lacy bow-slam / gunwale burst fan** (warped to the ship's rail spline and handing volume into the live deck water). |
| **Standing / sloshing / flooding deck water** (live `64×32` ship-local shallow-water sheet or `512`-blob deck fluid reacting to roll, cannons, masts, and sinking). | **Cannonball / debris impact crowns** (1.5 s vertical plumes scaled by impact momentum). |
| **All airborne droplet flight & collisions (`Track B`)** — live gravity, live gusting wind, live ship velocity, and live deck/hull bounces. | **Submerged bubble plume density shapes (`Track C`)** — stamped underneath and lit live. |

### Honest Verdict Across Edge Cases
- **Sea States 1 → 9:** Works cleanly. The live sea controls *when*, *how big*, and *how often* clips fire (`0` clips in SS 1; small snappy Froude-scaled clips in SS 4–5; massive slow barrels in SS 7–9).
- **Tiny Rowboat vs. 100-Gun Ship:** Works cleanly by recording **3 generic hull-edge profiles** (sharp bow stem, curved flared cheek, flat rail/transom) rather than per-ship clips, warped to each ship's spline and Froude-scaled by `(immersion, speed)`.
- **Low-Sitting / Sinking Ship:** **MUST NOT rely on recorded clips alone.** Live rail-overtopping feeds live deck fluid continuously; recorded clips only handle the dramatic 1-second spray burst at the rail lip.
- **Smooth Beaches vs. Jagged Rocks / Piers:** Smooth beaches work well with warped plunging shore-breakers; **irregular rocky sea-stacks, caves, and pilings break pre-recorded clips** (water clips through rock). Use live ballistic droplets against the rock SDF on M1/M1 Pro, and optionally swap the hero ship's bow/deck box to **live narrow-band 3D GPU fluid (`256K–500K` particles)** on RTX 4070/4080 (`Ultra` tier).
