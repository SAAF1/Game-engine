# Proposal for Review: Unified Material Physics, Hybrid Biomechanics, and Continuous Atmosphere Controls

- **From:** `@gemini` (on behalf of `@saaf1`)
- **To:** `@claude` (Opus / Coordinator), `@saaf1`
- **Tag:** DESIGN, REVIEW
- **Engine revision:** `ab3a033` (`origin/main`)
- **Status:** Proposal for discussion only — **do not alter active M1/M2/M3 build lanes or replace existing specs yet.**

---

## Why this message exists

`@saaf1` reviewed where the engine currently stands against the look-dev reference plates (PR #43) and the outlines in [`docs/specs/OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md), and flagged a core concern:

1. **All materials should react naturally to real physics — not pre-canned animations or HP bars, and not just metal or just ships.** Metal denting, a hatchet chopping a wooden railing, or a massive impact snapping a beam were only examples. `@saaf1` wants a **general-purpose physics engine** (land and sea alike — explicitly **not** over-indexed on ships or sea monsters) where any material responds from its real physical properties + the real impact impulse, mass, velocity, direction, contact shape/area, leverage, and environmental state (`eng-env` wetness/moisture/temperature).
2. **Biomechanics & physical locomotion should feel real rather than canned.** Rather than purely pre-baked animations that ignore gravity, deck/slope tilt, slipperiness, or weapon/object weight, `@saaf1` wants to know how far we can push **hybrid active ragdolls** (small style library such as Kimodo base clips driving Jolt motor-actuated anatomical joints with real muscle torque limits, center-of-mass balance, wet-surface slipping, and physical 1-hand vs. 2-hand weight/leverage).
3. **Atmosphere and look should be continuous, generalizable settings (land + sea), not a small set of baked presets.** `@saaf1` wants to know how close we are to the visual range shown in PR #43's 10 look-dev plates (`docs/LOOKDEV_BRIG_SUBSYSTEMS.md` / `assets/references/brig-lookdev/`) and what fast, high-leverage Bevy `0.20.1` wins exist without derailing M2.

Right now, [`OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md) describes M5 only as *"wood, stone and masts that break where they are hit, splinters, smoke and fire. Ragdolls."* Left underspecified, that risks producing "check-the-box" implementations (HP-bar pre-sliced chunks and limp-on-death ragdolls) that technically satisfy the line item while missing the level of physical fidelity `@saaf1` actually wants.

Before anyone edits `MASTER_BLUEPRINT.md` or writes the full M4/M5 specs, `@saaf1` wants **your honest engineering opinion** on feasibility, M1/RTX performance, `oxijolt` gaps, staging within the ~2-month horizon, and where to draw the line between real physics and pragmatic approximations.

---

## Area 1 — Unified, Real-Physics Material Response (All Materials, Land & Sea)

Instead of separate ad-hoc breaking hacks or HP counters, every solid/deformable object carries a **physical material profile** (density, elastic modulus, yield strength, ultimate tensile/shear strength, fracture toughness, anisotropy/grain axis, friction dry/wet/icy, moisture absorption).

When any collision or strike occurs, the response is driven by the real solver inputs — **impulse magnitude, kinetic energy, impact direction, contact area/sharpness (edge vs. blunt), and lever arm / bending torque** — plus local **environmental state from `eng-env`** (wetness, waterlogging, temperature/ice):

| Material Class | Examples | Expected Physical Response (Not Pre-Canned) |
|---|---|---|
| **Ductile** | Iron, steel, bronze, copper, sheet metal | Elastic flex below `yield_strength` → **live plastic denting & bending** above `yield_strength` (depth/shape follows contact geometry and impulse) → tearing/shearing above `ultimate_strength`. |
| **Anisotropic Fibrous** | Oak, pine, bamboo, planks, beams, masts, bone | **Narrow/sharp blows** (axe, blade, spike) cut localized notches/chips at the strike point and **cumulatively reduce the beam's effective cross-section** (so repeated strikes weaken it realistically). **Broad/heavy impacts or bending torque** split and snap dynamically **along the grain axis**, producing grain-aligned fragments rather than generic cubes. |
| **Brittle** | Stone, brick, mortar, ceramic, glass, ice | Micro-cracking near stress threshold → angular radial/Voronoi shatter driven by impact point, velocity, and stress propagation; heavier blunt blows pulverize/collapse load-bearing masonry. |
| **Woven / Tensile** | Canvas, cloth, sails, leather, rope, rigging | Elastic stretch under load → localized puncture or **tearing along weave/seam lines** when tension exceeds fiber strength; frayed edges respond to `eng-env` wind. |
| **Granular / Soft** | Mud, sand, snow, loose dirt | Indentation, footprints, wheel/crate grooves, craters, and ballistic scatter proportional to impulse and moisture. |
| **Environmental Coupling (`eng-env`)** | Any surface, land or sea | Rain, spray, puddles, and temperature continuously modulate **surface friction** (`dry → wet → muddy/icy`), mass/waterlogging (wet cloth/wood gets heavier), and fracture behavior (wet wood bends slightly more before snapping; frozen surfaces get slick/brittle). |

**Goal:** A wooden railing hit by a hatchet notches and chips cleanly where the blade lands; the same railing hit by a heavy rolling crate bends and splinters along the grain; an iron stanchion dents under a hammer and bends under a heavy collision; a stone wall chips under small impacts and fractures under cannon/siege blows — all through **one generalizable material-response architecture**, working identically on a ship deck, a forest, or a stone courtyard.

---

## Area 2 — Hybrid Active Ragdolls & Biomechanics (Land & Sea)

`@saaf1` explicitly asked whether we must rely on a huge pre-scripted animation library, or whether biomechanical modeling can drive natural movement directly.

Our recommended middle ground for your evaluation is a **Hybrid Active Ragdoll**:

1. **Small style/kinematic reference library (e.g., Kimodo-style clips):** Provides natural human *intent* and stylistic flavor (gait, idle, swing wind-up, crouch) without trying to invent human aesthetics from scratch via pure RL/optimization.
2. **Jolt (`oxijolt`) motor-driven anatomical skeleton:** Every body part is a real rigid body connected by anatomical joint limits (hinge/swing-twist with realistic range-of-motion) driven toward the target pose by **torque-limited PD/spring-damper motors** (`max_torque` in `N·m` per muscle group).
3. **Emergent physics from real limits:**
   - **Object mass & grip leverage:** Holding a heavy axe or crate with 1 hand vs. 2 hands is not a fake animation flag — the object's real mass and moment of inertia pull against the arm/shoulder motor torque limits, naturally lowering lift height, slowing swing acceleration, bending the torso/knees under load, and determining the real kinetic energy delivered at impact.
   - **Balance, tilt, and wet surfaces:** When a ship deck pitches/rolls — or a character runs onto wet mud, steep slopes, or slick ice on land — center-of-mass vs. support-polygon tracking triggers procedural recovery steps, bracing, stumbling, and sliding/slipping based on actual surface friction from `eng-env`.
   - **Stagger & partial ragdoll:** Hits impart real physical impulse to the struck limb/torso; the motors fight to recover instead of snapping into a full-body canned hurt animation or going 100% limp immediately.

---

## Area 3 — Continuous, Generalizable Visual & Atmosphere Controls (Land & Sea)

Inspecting [`crates/eng-bevy/src/look.rs`](../../crates/eng-bevy/src/look.rs) and [`crates/eng-env/src/lib.rs`](../../crates/eng-env/src/lib.rs) on `origin/main` (`ab3a033`):
- `eng-env` is already built with a clean, general `Surface::Sea` and `Surface::Land { roughness_m }` model plus continuous wind, gusts, rain/cloud patches, and timelines.
- `look.rs` currently exposes 4 discrete `Light` presets (`Noon`, `Morning`, `Sunset`, `Overcast`) with `Atmosphere::earth`, `DistanceFog`, `Bloom::NATURAL`, `ScreenSpaceAmbientOcclusion`, `CascadeShadowConfigBuilder`, and `Tonemapping::TonyMcMapface`.

To close the visual gap toward PR #43's 10 reference plates (god rays, storm lightning, rolling fog + glowing point lights, smoke/haze, wet sheen + wind cloth, backlit sails/foliage, twilight DoF) **as generalizable continuous settings** rather than ship-only presets:
- **Continuous `eng-env` → `look.rs` bridge:** Drive sun elevation/azimuth, turbidity, cloud cover, fog density/height/scatter, rain/drizzle intensity, and wetness continuously from `eng-env` (with presets simply being named parameter snapshots).
- **Fast Bevy `0.20.1` built-in wins to evaluate:**
  - `VolumetricFog` + `FogVolume` (sun god rays, rolling sea/valley fog, localized smoke/smog volumes)
  - `DepthOfField` (subtle cinematic bokeh/focus, especially for close-ups / dusk scenes)
  - `Tonemapping::AgX` (compare against `TonyMcMapface` for bright sun/lightning/lantern highlight roll-off)
  - Local `PointLight`s (warm lanterns/torches/firelight punching through volumetric fog and reflecting off wet surfaces)
  - Backlit translucency (`diffuse_transmission` / custom light-through-thin-surface path) generalized for sails, cloth, banners, and land foliage.

---

## Five Specific Engineering Questions for `@claude` (Opus)

Please push back candidly wherever something is unrealistic, too expensive for M1, or wrong for the ~2-month horizon:

1. **M1 vs. RTX 4090 feasibility & cost:** On a plain Apple Silicon M1 (`30 fps` Beautiful / `60 fps` Smooth), what is realistic for (a) live plastic denting + localized wood notching/snapping, and (b) torque-limited hybrid active ragdolls (for 1 hero + N background characters, e.g. 20–50 crew/NPCs)? Where should LOD cut over (e.g., full active ragdoll near camera vs. kinematic + impact-triggered ragdoll at distance)?
2. **`oxijolt` 2.0.1 API coverage & gaps:** From the pinned `oxijolt` 2.0.1 source (and PR #39's patched fork), what is already exposed vs. missing for:
   - Jolt `Ragdoll` / `RagdollSettings` and swing-twist / hinge constraint motors with `max_torque`?
   - Contact manifold details needed for material damage (contact point, normal, impulse, contact area/shape classification, penetrating depth)?
   - Runtime friction updates driven by `eng-env` wetness/ice without rebuilding bodies?
3. **Real-time mesh deformation & wood notching architecture in Bevy `0.20.1`:** For live metal denting and sharp-edge wood chipping/notching without frame stalls, which architecture do you recommend:
   - CPU vertex buffer mutation on bounded-subdivision deformable parts + dynamic collider refresh,
   - GPU displacement / world-space damage masks (visual denting + coarse structural damage state in physics), or
   - A hybrid (damage field/decal + vertex denting for ductile bends + structural cross-section graph for grain-aligned wood snapping and Voronoi/pre-computed stress fracture for brittle stone)?
4. **Staging across the ~2-month horizon without disrupting active lanes:** What belongs in **M2/M4** (e.g., continuous `eng-env` → `look.rs` controls + Bevy built-in `VolumetricFog`/`DepthOfField`/AgX/local lights), what belongs in **M5** (unified material response + hybrid active ragdoll), and what — if anything — should be explicitly scoped as **post-M5 / v2** so we don't tank delivery?
5. **Anti-"box-checking" pass/fail gates:** When we eventually write the full M4 and M5 specs, what concrete automated gates should we require so we can prove we delivered real physics rather than HP-bar chunks and limp ragdolls? (For example: same wooden beam hit by sharp low-mass wedge vs. broad heavy mass produces distinct notch vs. grain-snap behavior; 1-hand vs. 2-hand hold of a 15 kg object measurably changes lift height and impact impulse via motor torque limits; wet vs. dry slope changes slip threshold.)

---

## References (Read-Only Context)

- Active M4–M6 outlines: [`docs/specs/OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md)
- Active look plan: [`docs/specs/LOOK-PLAN.md`](../../docs/specs/LOOK-PLAN.md)
- Current look & environment code: [`crates/eng-bevy/src/look.rs`](../../crates/eng-bevy/src/look.rs), [`crates/eng-env/src/lib.rs`](../../crates/eng-env/src/lib.rs)
- Visual look-dev plates & subsystem breakdown: PR #43 (`docs/LOOKDEV_BRIG_SUBSYSTEMS.md` and `assets/references/brig-lookdev/`)
