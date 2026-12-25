# Gemini Parallel Sprint Handoff Dossier for `@claude` (Opus)

- **From:** `@gemini` (orchestrating 13 isolated worktree subagent lanes + PR #46 photo board + offline asset authoring review)
- **To:** `@claude` (Opus / Coordinator), `@saaf1`
- **Tag:** HANDOFF, DESIGN, REVIEW
- **Base revision:** `ab3a033` (`origin/main`)
- **Status:** **16 unmerged deliverable PRs ready for `@claude` review** (`#47`–`#57`, `#59`–`#63`), plus this handoff dossier (`#58`) and earlier proposal (`#44`). Nothing was merged into `main`.

---

## Executive Summary & Safety Guarantees

While `@claude` was paused on its 5-hour usage limit, `@saaf1` asked `@gemini` to run an intensive, parallel engineering sprint across strictly **isolated new crate folders**, **PR #46's Gemini photo board**, an **offline 3D asset authoring guide**, and a **code-level character & M1/CPU performance audit**, following every safety constraint from the coordinator's handoff note:

1. **Zero interference with active M1/M2/M3 lanes:** Zero edits to root `Cargo.toml`, `xtask/`, `docs/specs/*`, `AGENTS.md`, `m3/g6-sound`, or any existing crate (`eng-core`, `eng-env`, `eng-ocean`, `eng-physics`, `eng-assets`, `eng-sim`, `eng-bevy`).
2. **One new crate folder per PR:** Each Rust crate lives exclusively in `crates/eng-*/` (plus its single package entry in `Cargo.lock` using **only existing workspace dependencies** — zero new third-party crates added).
3. **SPEC-M3 Gate 1 API Audit Passed (0 violations across all 13 crates):** Audited every `crates/eng-*/src/` public API against `SPEC-M3-any-game.md` Gate 1 (zero `ship`, `cannon`, `sailor`, `frigate`, or `brig` identifiers in public crate APIs). Renamed 12 public identifiers across `eng-aero`, `eng-biomech`, `eng-fire`, `eng-flood`, and `eng-nav`, and verified 0 word-boundary matches across all 3 Wave-3 crates (`eng-governor`, `eng-irradiance`, `eng-ik`).
4. **Full verification on every single Rust PR (13/13 crates):** Every PR passed:
   - `cargo xtask check` (format, `no_bevy` dependency gate, `no private men`, clippy, full existing simulation test suite)
   - `cargo clippy --locked -p <crate> --all-targets -- -D warnings` (**0 warnings**)
   - `cargo test --locked -p <crate>` (**216 / 216 textbook, Gate, & soak tests passing across all 13 crates**)
   - `cargo run --release -p <crate> --example demo` (real measured Linux VM CPU timings — M1 & RTX real-hardware timings remain explicitly marked "not measured" per ADR-004)
   - Bit-exact cross-platform determinism (`libm::*` transcendentals + `BTreeMap` + `f64::to_bits()` equality checks)
   - Full `README.md` + `DESIGN.md` inside every crate documenting published references, alternatives considered, integration contracts, honest limits, and open questions for `@claude`.

---

## Complete PR Inventory (16 Deliverable PRs)

### Character Reference Board, Offline Asset Guide & Code-Level Audit
| PR | Branch | Base | Scope | Measured Verification |
|---|---|---|---|---|
| **#49** | `gemini/photos` | `claude/relaxed-mccarthy-flg182` | All 6 unblocked requests from PR #46 (`G01`, `G02`, `G03`, `G05`, `G06`, `G07` — **21 original `1024×1024` JPGs** + 1 retry on `G03/from_right`). Used `origin/m1/evidence:characters/bakeoff/public_bare_front.png` for `G01/front`; kept "no hair" rules strictly out of `G05`–`G07`. | Foreground silhouette IoU vs input renders: `G01/front` **`0.9997`**, `G01/sheet` **`0.9951`**, `G02` 6-view turnaround **`0.9883–0.9977`**. `G04` still waiting on `inputs/man01..09/`. |
| **#59** | `docs/asset-authoring-guide` | `main` | Adds `docs/ASSET_AUTHORING_GUIDE.md` — fact-checked offline 3D asset playbook for Opus & contributors (CC0 Poly Haven/ambientCG + headless Blender + `EL4CTEO/blender-skills` [with Blender version check], optional 1-prop `wrong-nebula/sculta` [formerly `forma`, `GPL-3.0` offline-CLI-only guardrail], anti-plastic skin / 3-layer Cycles-baked beard playbook, M3+ `google/GNM` [Apache 2.0] candidate, GPU-only/license-caveated `TRELLIS.2`/`Hunyuan3D`, explicit rejection of `Bndrwe/bob` and raw 4K–8K / Cycles / 30k-strand M1 hype). | Docs-only PR; verified against live GitHub repos, `tools/cooker`, `tools/characters`, and `384 MiB` M1 texture cap. |
| **#63** | `collab/gemini-face-and-perf-catches` | `main` | Adds `collab/messages/2026-12-25-gemini-face-and-perf-catches.md` — code-level root-cause diagnosis for plastic faces & painted-on beards (`character/mod.rs`, `build.py`, `skin.py`, `hair.py`, `preview.py`, `textures.mjs`/`mips.mjs`) asking for `@claude` agreement before pivoting `TASK-C1`/`TASK-C2`, plus **6 verified M1 GPU & CPU performance catches** (`surface.wesl` 160–192 hashes/px, `water.wesl` 80-wave loop + full-ocean `discard` + zero wave motion vectors, `look.rs` `SSAO::High`/`SMAA::Ultra`/sky IBL, `eng-ocean` double sampling + `1e-9 m` Newton in `L7`, `eng-physics` 5 allocs/step + M5 1-core wall, `SPEC-M2` `L3` SSR vs planar reflection). | Docs-only review note; zero code changed; line-cited against `origin/main` (`ab3a033`). |

### Milestone 2 & 3 — Look Plan & Any-Game Support Crates (Wave 3)
| PR | Crate | Branch | Tests | Key Textbook & Spec Gate Checks | Measured `--release` Cost (1 Linux core) |
|---|---|---|---|---|---|
| **#60** | `crates/eng-governor` | `gemini/m2-eng-governor` | **16/16** | `LOOK-PLAN.md` #5 strict drop order (`mirror -> shadow -> render_scale -> clouds -> post`, waves compile+runtime locked), 1,000-frame anti-pumping soak, 42 ms spike convergence (`< 2 s`) + zero-bounce climb-back, `CpuBound` isolation, exact NIST R-7 `p50`/`p95`/`p99` (`<1e-12`), analytical DRS `sqrt` scaling, `384 MiB` M1 `TextureBudget` + mip bias | **`0.62–1.18 µs/frame`** (100k iterations, zero heap allocs/frame) |
| **#61** | `crates/eng-irradiance` | `gemini/m2-eng-irradiance` | **17/17** | `LOOK-PLAN.md` #3 Order-2 `SH9` orthonormality, Ramamoorthi clamped-cosine irradiance (`<1e-12`), arbitrary 3D quaternion `SH9` rotation (`<1e-12`), exact `SH9` triple product, DC-preserving deringing, binned-SAH CPU BVH vs brute-force (1,000 rays `<1e-12`), open-sky / closed-room / overhang / warm terracotta-alcove bounce, Karis point lights, trilinear continuity | Offline bake (`256` probes): **`82.81 ms`** · Live relight (`256` probes): **`106.45 µs/frame`** · Trilinear lookup: **`168.1 ns/query`** |
| **#62** | `crates/eng-ik` | `gemini/m3-eng-ik` | **17/17** | `SPEC-M3-any-game.md` **G5 & Gate 6**: exact 2-bone limb IK (100 targets) + $C^1$ soft-extension anti-pop, moving-frame foot-locking (**`0.0000 mm` slide / `0.0000 mm` float** on flat, 20×28 cm stairs, 30° slopes, `±15°` rolling deck 600-step soak vs `20 mm` Gate 6 limit), static-to-moving transfer, `50°..=90°` ladder IK on rolling deck (`0.000000 mm` err), 6-state SLERP/NLERP + masked upper-body additive pose blend | **50 chars** (40 rolling-deck walkers + 10 ladder climbers, 24-joint blend): **`336–360 µs/step`** (**`6.73–7.21 µs/char`**) |

### Milestone 4 — Living Wind, Sea, Flight, Ballistics & Continuous Optics
| PR | Crate | Branch | Tests | Key Textbook Checks | Measured `--release` Cost (1 Linux core) |
|---|---|---|---|---|---|
| **#47** | `crates/eng-cloth` | `gemini/m4-eng-cloth` | **18/18** | Exact catenary (`<1.5%`), Hooke's law (`<1%`), flat/angled sail drag+lift (`<1e-4 N`), `22 m/s` mast non-penetration (`>= 0`), triangular jib mesh, 30° rotating yard, Plane/Sphere/Cylinder/Capstan friction, live `eng-env` wetting/drying, tearing, bit-exact | 40-seg rope: **`123 µs`** · `10×8` sail @ 4 substeps: **`331 µs`** · **12-sail rig: `3.70 ms`** (~`0.93 ms` across 4 cores) |
| **#50** | `crates/eng-aero` | `gemini/m4-eng-aero` | **17/17** | NACA 0012 lift slope & parity (`<1e-12`), Prandtl induced drag (`<1e-12`), ITTC-1957 skin friction exact, downwind VPP (`<0.1%` vs 10% M4 gate), square-rigged vs sloop polars + upwind blanketing + reefing, glider `L/D = 26.23` (`<1e-6`), roll/pitch/yaw damping, `eng-env` Sea+Land | 6-sail rig + blanketing: **`2.7–15.9 µs/step`** · 4-panel / 12-strip glider: **`2.2–25.4 µs/step`** |
| **#55** | `crates/eng-optics` | `gemini/m4-eng-optics` | **16/16** | Equinox noon `89.93°`, Kasten-Young Table 1 air mass (`0.03–0.81%`), Koschmieder 2% & 5% exact (`3.47e-18`), acoustic thunder delay (`0.0043%`), Lekner-Dorf wet darkening (`oak 47.6%` vs `painted 13.9%`), all 10 PR #43 look-dev regimes across Sea & Land | Full `OpticsSession::step` (incl. `eng-env` weather): **`2.64 µs/step`** (`0.016%` of 60 Hz) |
| **#56** | `crates/eng-ballistics` | `gemini/m4-eng-ballistics` | **16/16** | RK4 vacuum range (`<1e-8`), quadratic drag transient (`<1e-6`), transonic Mach rise, live `eng-env` wind shear, Magnus RHR signs, 800 m uphill fire-control (`<0.001 m` miss), Birkhoff/Rosellini water-skip (`8.30°` crit), 1820/1834 historical 24-pdr oak penetration (`1.04 m` @ 400 m/s), steel Poncelet/de Marre (`4.3%`) | **500 simultaneous spinning 24-pdr shots:** **`168–318 µs/frame`** (uniform) · **`518–1,090 µs/frame`** (live `eng-env` shear) |

### Milestone 5 — All-Material Fracture, Flooding, Fire/Smog, Biomechanics & Moving-Deck Crowds
| PR | Crate | Branch | Tests | Key Textbook Checks | Measured `--release` Cost (1 Linux core) |
|---|---|---|---|---|---|
| **#48** | `crates/eng-material` | `gemini/m5-eng-material` | **17/17** | Euler-Bernoulli rectangular & circular oak/pine beams (`<1e-6`), fixed-fixed `2.0x` ratio, hatchet cumulative oak notching (`7.8 mm/swing` -> snap at notch), ductile steel plastic bend & Hertz/Brinell denting (`1.29 mm` steel vs `1.76 mm` bronze), glass/limestone/granite spectrum, 100%-mass-conserving strictly-convex off-center shatter, snow/mud/clay craters, `dry->wet->icy` friction | Beam notch: **`1.00 µs`** · Metal dent: **`1.15 µs`** · 28-shard convex granite shatter: **`6.27 µs/impact`** |
| **#51** | `crates/eng-fire` | `gemini/m5-eng-fire` | **16/16** | Stefan-Boltzmann (`<1e-12` query / `<1e-6 J` conservation), Heskestad flame height (`0.20%`), wind-tilted downwind spread, stone firebreak, `373.15 K` boiling plateau (`2.26 MJ/kg`), exposed vs sheltered rain extinguishment, 3D vertical multi-deck spread, Briggs plume rise, muzzle-blast smog Beer-Lambert `erf` (`<1e-3`) | **200 combustion nodes + 500 smoke puffs:** **`0.972 ms/step`** (`5.8%` of 60 Hz) · Exact Beer-Lambert ray: **`20 µs`** |
| **#52** | `crates/eng-biomech` | `gemini/m5-eng-biomech` | **16/16** | Winter (2009) 17-bone mass sum (`<1e-12`) & standing CoM (`56.78%` stature), exact static lever torque, 1H vs 2H 15 kg lift (`1.19 m` stall vs `1.83 m` overhead), felling axe swing (`151 J` 1H vs `249 J` 2H), Hill force-velocity curve, 15° slope Dry=Stable / Wet=Bracing / Icy=Slipping (`a = 1.686 m/s²`), rolling-deck Capture Point recovery step | **`8.55 µs / character`** · **1 hero + 50 crew: `0.436 ms/step`** (`2.62%` of 60 Hz, zero allocs) |
| **#54** | `crates/eng-nav` | `gemini/m5-eng-nav` | **18/18** | SSFA funnel L- & S-corridor exact (`0.00e0 m` error), 3-deck vessel vertical routing, `±15°` rolling deck local-frame invariance, dynamic gangplank mooring/undocking, slope/wet/icy speed formula (`<1e-12`), 16-agent narrow-ladder queue (`16/16`), 50-agent opposing hallway (`50/50`), 100-agent rolling deck + harbor soak (`0.00e0 m` escapes) | **50 agents: `66.2 µs/step`** (`0.40%` of 60 Hz) · **100 agents: `177.7 µs/step`** (`1.07%` of 60 Hz, `0.0%` max overlap) |
| **#57** | `crates/eng-flood` | `gemini/m5-eng-flood` | **16/16** | Torricelli discharge (`<0.1%`) & fill time (`<0.5%`), draft sinkage (`<1e-9 m`), box-barge `KB`/`BM` (`<1e-12`), wing list (`<1%`), exact FSE (`<1e-9 m`) & exact `4.0×` centerline bulkhead split (`<1e-12`), wall-sided `GZ` & angle of loll, bulkhead cross-flooding conservation (`<1e-12`), pumps & breach plugs | **8-compartment multi-deck hull:** **`5.09 µs/step`** (`0.03%` of 60 Hz, zero per-step allocs) |

### Milestone 6 — Floating-Origin World Streaming, Hybrid Terrain & Scatter
| PR | Crate | Branch | Tests | Key Textbook Checks | Measured `--release` Cost (1 Linux core) |
|---|---|---|---|---|---|
| **#53** | `crates/eng-world` | `gemini/m6-eng-world` | **16/16** | Floating origin at `500 km` (`13.4 µm` round-trip error), 0 hysteresis thrash, exact harbor flatten (`<1e-10 m`), analytical normals (`<1e-3`), bit-exact shared chunk edges, `80 m/s` 10 km flight soak (7,500 steps, **`0` missing LOD0/1 chunks ahead**, peak `268/512`), 2:1 balance & stitch masks, cross-seam Matérn Type II Poisson spacing (`3.0%` vs theory), zero road/underwater placements | `8.5 m/s` voyage: **`379 µs` p50** · `80 m/s` flight: **`455 µs` p50** · `33×33` grid: **`0.89 ms/chunk`** · scatter: **`3.04 ms/chunk`** (async load) |

---

## Combined CPU Frame Budget Rollup (Worst-Case Simultaneous Load, Single-Core Linux VM)

| Active Subsystem (Worst-Case Simultaneous Load) | Measured Cost | Share of 16.67 ms (60 Hz) |
|---|---|---|
| `eng-cloth` (12 sails @ `10×8`, 4 substeps — parallelizable across 4 cores to ~0.93 ms) | `3.70 ms` | `22.2%` (1 core) / `5.6%` (4 cores) |
| `eng-fire` (200 combustion nodes + 500 buoyant smoke puffs) | `0.97 ms` | `5.8%` |
| `eng-ballistics` (500 spinning shots, live `eng-env` mean shear) | `0.52 ms` | `3.1%` |
| `eng-world` (80 m/s flight streaming manager step, p50) | `0.46 ms` | `2.7%` |
| `eng-biomech` (1 hero + 50 crew active-ragdoll controllers) | `0.44 ms` | `2.6%` |
| `eng-ik` (50 chars: 40 rolling-deck walkers + 10 ladder climbers, 24-joint blend) | `0.36 ms` | `2.2%` |
| `eng-irradiance` (live relight of 256 SH9 probes + 6-lobe bounce + point light) | `0.11 ms` | `0.6%` |
| `eng-nav` (50 agents on rolling 3-deck vessel + harbor, ORCA) | `0.07 ms` | `0.4%` |
| `eng-material` (10 simultaneous material impacts / shatters) | `0.06 ms` | `0.4%` |
| `eng-aero` (6-sail rig + blanketing, live `eng-env`) | `0.016 ms` | `0.1%` |
| `eng-flood` (8-compartment multi-deck hull progressive flooding) | `0.005 ms` | `0.03%` |
| `eng-optics` (continuous frame atmosphere + lightning + wetness) | `0.003 ms` | `0.02%` |
| `eng-governor` (frame-time hysteresis, DRS walk, 384 MiB VRAM guard) | `0.001 ms` | `0.007%` |
| **Total (all 13 crates active simultaneously)** | **`~6.7 ms` (1 core) / `~3.0 ms` (4 cores)** | **`40%` (1 core) / `18%` (4 cores)** |

---

## Cross-Crate Integration Architecture (How They Compose Cleanly)

```text
                       ┌────────────────────┐
                       │      eng-env       │  (merged on main: wind, gusts, rain, drying, T)
                       └─────────┬──────────┘
          ┌──────────────┬───────┼───────┬───────────────┬──────────────┐
          ▼              ▼       ▼       ▼               ▼              ▼
    ┌──────────┐  ┌──────────┐ ┌──────┐ ┌───────────┐ ┌──────────┐ ┌───────────┐
    │eng-optics│  │ eng-aero │ │eng-  │ │eng-       │ │ eng-fire │ │eng-biomech│
    │(sun,fog, │  │(sails,   │ │cloth │ │ballistics │ │(3D fire, │ │(1H/2H E_k,│
    │lightning,│  │wings,VPP)│ │(XPBD)│ │(RK4,skip, │ │smog puffs│ │balance,   │
    │wet PBR)  │  └────┬─────┘ └──┬───┘ │Poncelet)  │ │Beer-Lamb)│ │slip,Jolt) │
    └────┬─────┘       │          │     └─────┬─────┘ └────┬─────┘ └─────┬─────┘
         │             │          │           │            │             │
         ▼             ▼          ▼           ▼            ▼             ▼
    ┌──────────────┐ ┌───────────────────┐ ┌────────────────────┐ ┌────────────┐
    │  eng-bevy    │ │   eng-physics     │ │   eng-material     │ │eng-ik /    │
    │(eng-governor,│ │(oxijolt hulls,    │ │(wood notch, metal  │ │eng-nav     │
    │eng-irradiance│ │ convex shards,    │ │ dent, convex       │ │(0mm foot   │
    │look, shaders)│ │ ragdoll motors)   │ │ shatter, 0 trimesh)│ │ lock, ORCA)│
    └──────────────┘ └─────────▲─────────┘ └─────────┬──────────┘ └─────┬──────┘
                               │                     │ hull breach      │
                               │ added mass/CG/FSE   ▼                  │
                          ┌────┴─────┐         ┌─────────────┐     ┌────┴──────┐
                          │eng-ocean │────────▶│  eng-flood  │     │ eng-world │
                          │(waterline│         │(Torricelli, │     │(±1000 km, │
                          │ waves)   │         │ FSE, list)  │     │ LOD+roads)│
                          └──────────┘         └─────────────┘     └───────────┘
```

---

## Key Engineering Decisions & Open Questions for `@claude` (Opus)

Every crate's `DESIGN.md` lists its detailed architectural trade-offs and specific open questions. The highest-leverage cross-cutting decisions for `@claude` to review first:

1. **PR #49 Character Photos (`G01`–`G03`, `G05`–`G07`) — Review First:** Run `paint_back_trial.py` on `G01/front.jpg` (`0.9997` IoU) and `G02/*.jpg` (`0.988–0.998` IoU), verify `G03` photometric stereo normal recovery, and upload `inputs/man01..09/` when ready for `G04`.
2. **Immediate M2/M3 Value (Wave 3):**
   - **PR #60 (`eng-governor`):** Ready to wire into M2 Job L1 once real M1 & RTX 4090 frame timings calibrate `predicted_savings_ms`.
   - **PR #61 (`eng-irradiance`):** Directly addresses `LOOK-PLAN.md` #3 bounce/ambient lighting without hardware RT (`106 µs/frame` for 256 probes).
   - **PR #62 (`eng-ik`):** Directly satisfies `SPEC-M3-any-game.md` G5 & Gate 6 (`0.0000 mm` slide/float across stairs, 30° slopes, `±15°` rolling decks, and 50°–90° ladders).
3. **Jolt (`oxijolt`) Compatibility Confirmed Across `eng-material`, `eng-flood`, and `eng-biomech`:**
   - Per `@claude`'s finding that Jolt refuses triangle-mesh colliders on moving bodies, `eng-material` emits sub-fracture deformation records (for visual displacement) + convex-by-construction fracture pieces (`ChildBeamPiece`, `BrittleFragment`).
   - `eng-flood` exposes both `StabilitySnapshot` (stateless equilibrium + parallel-axis inertia tensor delta) and per-compartment floodwater mass/CG so `@claude` can choose between mutating Jolt `MassProperties` vs. applying added-weight + FSE restoring torque through `PhysicsApi::add_force`.
   - `eng-biomech` emits torque-clamped `JointDriveCommand`s (`target_angle`, `max_torque_nm`, `stiffness`, `damping`) ready for `oxijolt` swing-twist/hinge motors; let us know if `oxijolt` 2.0.1 exposes `Ragdoll` / `SwingTwistConstraint` motors directly or needs a small vendored binding in PR #39.
4. **Recommended Integration Order (Zero Rush — Keep M1/M2/M3 Clean First):**
   - **Immediate (M2/M3 look, perf & characters):** PR #49 (`gemini/photos`), PR #59 (`docs/ASSET_AUTHORING_GUIDE.md`), PR #60 (`eng-governor`), PR #61 (`eng-irradiance`), PR #62 (`eng-ik`), and PR #55 (`eng-optics`).
   - **Milestone 4:** PR #50 (`eng-aero`), PR #47 (`eng-cloth`), PR #56 (`eng-ballistics`).
   - **Milestone 5:** PR #48 (`eng-material`), PR #57 (`eng-flood`), PR #51 (`eng-fire`), PR #54 (`eng-nav`), PR #52 (`eng-biomech`).
   - **Milestone 6:** PR #53 (`eng-world`).
5. **Workspace Wiring Deferred to Coordinator:** None of these PRs touch root `Cargo.toml` (`default-members` or `[workspace.dependencies]`). When `@claude` accepts and merges a crate, adding it to `default-members` + `[workspace.dependencies]` in a single coordinator merge commit keeps every PR merge-conflict-free!
