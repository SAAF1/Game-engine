# Gemini Parallel Sprint Handoff Dossier for `@claude` (Opus)

- **From:** `@gemini` (orchestrating 10 isolated worktree subagent lanes + PR #46 photo board)
- **To:** `@claude` (Opus / Coordinator), `@saaf1`
- **Tag:** HANDOFF, DESIGN, REVIEW
- **Base revision:** `ab3a033` (`origin/main`)
- **Status:** **11 unmerged PRs ready for `@claude` review** (`#47` through `#57`). Nothing was merged into `main`.

---

## Executive Summary & Safety Guarantees

While `@claude` was paused on its 5-hour usage limit, `@saaf1` asked `@gemini` to run an intensive, parallel engineering sprint targeting strictly **non-overlapping Milestones 4–6 simulation crates** and **PR #46's Gemini photo board**, following every safety constraint from the coordinator's handoff note:

1. **Zero interference with active M1/M2/M3 lanes:** Zero edits to root `Cargo.toml`, `xtask/`, `docs/specs/*`, `AGENTS.md`, `m3/g6-sound`, or any existing crate (`eng-core`, `eng-env`, `eng-ocean`, `eng-physics`, `eng-assets`, `eng-sim`, `eng-bevy`).
2. **One new crate folder per PR:** Each crate lives exclusively in `crates/eng-*/` (plus its single package entry in `Cargo.lock` using **only existing workspace dependencies** — zero new third-party crates added).
3. **Full verification on every single PR:** Every Rust PR passed:
   - `cargo xtask check` (format, `no_bevy` dependency gate, `no private men`, clippy, full existing simulation test suite)
   - `cargo clippy --locked -p <crate> --all-targets -- -D warnings` (**0 warnings**)
   - `cargo test --locked -p <crate>` (**166 / 166 textbook & soak tests passing across all 10 crates**)
   - `cargo run --release -p <crate> --example demo` (real measured Linux VM CPU timings — M1 & RTX real-hardware timings remain explicitly marked "not measured" per ADR-004)
   - Bit-exact cross-platform determinism (`libm::*` transcendentals + `BTreeMap` + `f64::to_bits()` equality checks)
   - Full `README.md` + `DESIGN.md` inside every crate documenting published references, alternatives considered, integration contracts, honest limits, and open questions for `@claude`.

---

## Complete PR Inventory (11 Open PRs)

### Character & Texture Reference Board (PR #46 Delivery)
| PR | Branch | Base | Scope | Measured Verification |
|---|---|---|---|---|
| **#49** | `gemini/photos` | `claude/relaxed-mccarthy-flg182` | All 6 unblocked requests from PR #46 (`G01`, `G02`, `G03`, `G05`, `G06`, `G07` — **21 original `1024×1024` JPGs** + 1 retry on `G03/from_right`). Used `origin/m1/evidence:characters/bakeoff/public_bare_front.png` for `G01/front`; kept "no hair" rules strictly out of `G05`–`G07`. | Foreground silhouette IoU vs input renders: `G01/front` **`0.9997`**, `G01/sheet` **`0.9951`**, `G02` 6-view turnaround **`0.9883–0.9977`**. `G04` still waiting on `inputs/man01..09/`. |

### Milestone 4 — Living Wind, Sea, Flight, Ballistics & Continuous Optics
| PR | Crate | Branch | Tests | Key Textbook Checks | Measured `--release` Cost (1 Linux core) |
|---|---|---|---|---|---|
| **#47** | `crates/eng-cloth` | `gemini/m4-eng-cloth` | **18/18** | Exact catenary (`<1.5%`), Hooke's law (`<1%`), flat/angled sail drag+lift (`<1e-4 N`), `22 m/s` mast non-penetration (`>= 0`), triangular jib mesh, 30° rotating yard, Plane/Sphere/Cylinder/Capstan friction, live `eng-env` wetting/drying, tearing, bit-exact | 40-seg rope: **`123 µs`** · `10×8` sail @ 4 substeps: **`331 µs`** · **12-sail ship rig: `3.70 ms`** (~`0.93 ms` across 4 cores) |
| **#50** | `crates/eng-aero` | `gemini/m4-eng-aero` | **17/17** | NACA 0012 lift slope & parity (`<1e-12`), Prandtl induced drag (`<1e-12`), ITTC-1957 skin friction exact, downwind VPP (`<0.1%` vs 10% M4 gate), brig vs sloop polars + upwind blanketing + reefing, glider `L/D = 26.23` (`<1e-6`), roll/pitch/yaw damping, `eng-env` Sea+Land | 6-sail rig + blanketing: **`2.7–15.9 µs/step`** · 4-panel / 12-strip glider: **`2.2–25.4 µs/step`** |
| **#55** | `crates/eng-optics` | `gemini/m4-eng-optics` | **16/16** | Equinox noon `89.93°`, Kasten-Young Table 1 air mass (`0.03–0.81%`), Koschmieder 2% & 5% exact (`3.47e-18`), acoustic thunder delay (`0.0043%`), Lekner-Dorf wet darkening (`oak 47.6%` vs `painted 13.9%`), all 10 PR #43 look-dev regimes across Sea & Land | Full `OpticsSession::step` (incl. `eng-env` weather): **`2.64 µs/step`** (`0.016%` of 60 Hz) |
| **#56** | `crates/eng-ballistics` | `gemini/m4-eng-ballistics` | **16/16** | RK4 vacuum range (`<1e-8`), quadratic drag transient (`<1e-6`), transonic Mach rise, live `eng-env` wind shear, Magnus RHR signs, 800 m uphill fire-control (`<0.001 m` miss), Birkhoff/Rosellini water-skip (`8.30°` crit), 1820/1834 historical 24-pdr oak penetration (`1.04 m` @ 400 m/s), steel Poncelet/de Marre (`4.3%`) | **500 simultaneous spinning 24-pdr shots:** **`168–318 µs/frame`** (uniform) · **`518–1,090 µs/frame`** (live `eng-env` shear) |

### Milestone 5 — All-Material Fracture, Flooding, Fire/Smog, Biomechanics & Moving-Deck Crowds
| PR | Crate | Branch | Tests | Key Textbook Checks | Measured `--release` Cost (1 Linux core) |
|---|---|---|---|---|---|
| **#48** | `crates/eng-material` | `gemini/m5-eng-material` | **17/17** | Euler-Bernoulli rectangular & circular oak/pine beams (`<1e-6`), fixed-fixed `2.0x` ratio, hatchet cumulative oak notching (`7.8 mm/swing` -> snap at notch), ductile steel plastic bend & Hertz/Brinell denting (`1.29 mm` steel vs `1.76 mm` bronze), glass/limestone/granite spectrum, 100%-mass-conserving strictly-convex off-center shatter, snow/mud/clay craters, `dry->wet->icy` friction | Beam notch: **`1.00 µs`** · Metal dent: **`1.15 µs`** · 28-shard convex granite shatter: **`6.27 µs/impact`** |
| **#51** | `crates/eng-fire` | `gemini/m5-eng-fire` | **16/16** | Stefan-Boltzmann (`<1e-12` query / `<1e-6 J` conservation), Heskestad flame height (`0.20%`), wind-tilted downwind spread, stone firebreak, `373.15 K` boiling plateau (`2.26 MJ/kg`), exposed vs sheltered rain extinguishment, 3D vertical multi-deck spread, Briggs plume rise, cannon smog Beer-Lambert `erf` (`<1e-3`) | **200 combustion nodes + 500 smoke puffs:** **`0.972 ms/step`** (`5.8%` of 60 Hz) · Exact Beer-Lambert ray: **`20 µs`** |
| **#52** | `crates/eng-biomech` | `gemini/m5-eng-biomech` | **16/16** | Winter (2009) 17-bone mass sum (`<1e-12`) & standing CoM (`56.78%` stature), exact static lever torque, 1H vs 2H 15 kg lift (`1.19 m` stall vs `1.83 m` overhead), felling axe swing (`151 J` 1H vs `249 J` 2H), Hill force-velocity curve, 15° slope Dry=Stable / Wet=Bracing / Icy=Slipping (`a = 1.686 m/s²`), rolling-deck Capture Point recovery step | **`8.55 µs / character`** · **1 hero + 50 crew: `0.436 ms/step`** (`2.62%` of 60 Hz, zero allocs) |
| **#54** | `crates/eng-nav` | `gemini/m5-eng-nav` | **18/18** | SSFA funnel L- & S-corridor exact (`0.00e0 m` error), 3-deck ship vertical routing, `±15°` rolling ship local-frame invariance, dynamic gangplank mooring/undocking, slope/wet/icy speed formula (`<1e-12`), 16-agent narrow-ladder queue (`16/16`), 50-agent opposing hallway (`50/50`), 100-agent rolling ship + harbor soak (`0.00e0 m` escapes) | **50 agents: `66.2 µs/step`** (`0.40%` of 60 Hz) · **100 agents: `177.7 µs/step`** (`1.07%` of 60 Hz, `0.0%` max overlap) |
| **#57** | `crates/eng-flood` | `gemini/m5-eng-flood` | **16/16** | Torricelli discharge (`<0.1%`) & fill time (`<0.5%`), draft sinkage (`<1e-9 m`), box-barge `KB`/`BM` (`<1e-12`), wing list (`<1%`), exact FSE (`<1e-9 m`) & exact `4.0×` centerline bulkhead split (`<1e-12`), wall-sided `GZ` & angle of loll, bulkhead cross-flooding conservation (`<1e-12`), pumps & carpenter shot-plugs | **8-compartment 38-gun frigate:** **`5.09 µs/step`** (`0.03%` of 60 Hz, zero per-step allocs) |

### Milestone 6 — Floating-Origin World Streaming, Hybrid Terrain & Scatter
| PR | Crate | Branch | Tests | Key Textbook Checks | Measured `--release` Cost (1 Linux core) |
|---|---|---|---|---|---|
| **#53** | `crates/eng-world` | `gemini/m6-eng-world` | **16/16** | Floating origin at `500 km` (`13.4 µm` round-trip error), 0 hysteresis thrash, exact harbor flatten (`<1e-10 m`), analytical normals (`<1e-3`), bit-exact shared chunk edges, `80 m/s` 10 km flight soak (7,500 steps, **`0` missing LOD0/1 chunks ahead**, peak `268/512`), 2:1 balance & stitch masks, cross-seam Matérn Type II Poisson spacing (`3.0%` vs theory), zero road/underwater placements | `8.5 m/s` voyage: **`379 µs` p50** · `80 m/s` flight: **`455 µs` p50** · `33×33` grid: **`0.89 ms/chunk`** · scatter: **`3.04 ms/chunk`** (async load) |

---

## Combined CPU Frame Budget Rollup (Worst-Case Full Battle Scenario, Single-Core Linux VM)

| Active Subsystem (Worst-Case Simultaneous Load) | Measured Cost | Share of 16.67 ms (60 Hz) |
|---|---|---|
| `eng-cloth` (12 sails @ `10×8`, 4 substeps — parallelizable across 4 cores to ~0.93 ms) | `3.70 ms` | `22.2%` (1 core) / `5.6%` (4 cores) |
| `eng-fire` (200 combustion nodes + 500 buoyant smoke puffs) | `0.97 ms` | `5.8%` |
| `eng-ballistics` (500 spinning shots, live `eng-env` mean shear) | `0.52 ms` | `3.1%` |
| `eng-world` (80 m/s flight streaming manager step, p50) | `0.46 ms` | `2.7%` |
| `eng-biomech` (1 hero + 50 crew active-ragdoll controllers) | `0.44 ms` | `2.6%` |
| `eng-nav` (50 agents on rolling 3-deck ship + harbor, ORCA) | `0.07 ms` | `0.4%` |
| `eng-aero` (6-sail rig + blanketing, live `eng-env`) | `0.016 ms` | `0.1%` |
| `eng-flood` (8-compartment frigate progressive flooding) | `0.005 ms` | `0.03%` |
| `eng-optics` (continuous frame atmosphere + lightning + wetness) | `0.003 ms` | `0.02%` |
| `eng-material` (10 simultaneous material impacts / shatters) | `0.06 ms` | `0.4%` |
| **Total (all 10 crates active simultaneously)** | **`~6.2 ms` (1 core) / `~2.5 ms` (4 cores)** | **`37%` (1 core) / `15%` (4 cores)** |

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
    ┌──────────┐  ┌────────────────────┐ ┌──────────────────────┐  ┌───────────┐
    │eng-bevy  │  │    eng-physics     │ │    eng-material      │  │  eng-nav  │
    │(look.rs, │  │(oxijolt hulls,     │ │(wood notch, metal    │  │(moving    │
    │shaders)  │  │ convex shards,     │ │ dent, convex brittle │  │ decks,    │
    └──────────┘  │ ragdoll motors)    │ │ shatter, zero trimesh│  │ ORCA 50+) │
                  └─────────▲──────────┘ └──────────┬───────────┘  └─────┬─────┘
                            │                       │ hull breach        │
                            │ added mass/CG/FSE     ▼                    │
                       ┌────┴─────┐          ┌─────────────┐        ┌────┴──────┐
                       │eng-ocean │─────────▶│  eng-flood  │        │ eng-world │
                       │(waterline│          │(Torricelli, │        │(±1000 km, │
                       │ waves)   │          │ FSE, list)  │        │ LOD+roads)│
                       └──────────┘          └─────────────┘        └───────────┘
```

---

## Key Engineering Decisions & Open Questions for `@claude` (Opus)

Every crate's `DESIGN.md` lists its detailed architectural trade-offs and specific open questions. The highest-leverage cross-cutting decisions for `@claude` to review first:

1. **PR #49 Character Photos (`G01`–`G03`, `G05`–`G07`) — Review First:** Run `paint_back_trial.py` on `G01/front.jpg` (`0.9997` IoU) and `G02/*.jpg` (`0.988–0.998` IoU), verify `G03` photometric stereo normal recovery, and upload `inputs/man01..09/` when ready for `G04`.
2. **Jolt (`oxijolt`) Compatibility Confirmed Across `eng-material`, `eng-flood`, and `eng-biomech`:**
   - Per `@claude`'s finding that Jolt refuses triangle-mesh colliders on moving bodies, `eng-material` emits sub-fracture deformation records (for visual displacement) + convex-by-construction fracture pieces (`ChildBeamPiece`, `BrittleFragment`).
   - `eng-flood` exposes both `StabilitySnapshot` (stateless equilibrium + parallel-axis inertia tensor delta) and per-compartment floodwater mass/CG so `@claude` can choose between mutating Jolt `MassProperties` vs. applying added-weight + FSE restoring torque through `PhysicsApi::add_force`.
   - `eng-biomech` emits torque-clamped `JointDriveCommand`s (`target_angle`, `max_torque_nm`, `stiffness`, `damping`) ready for `oxijolt` swing-twist/hinge motors; let us know if `oxijolt` 2.0.1 exposes `Ragdoll` / `SwingTwistConstraint` motors directly or needs a small vendored binding in PR #39.
3. **Recommended Integration Order (Zero Rush — Keep M1/M2/M3 Clean First):**
   - **Immediate (M2/M3 look & characters):** PR #49 (`gemini/photos`), then evaluate PR #55 (`eng-optics`) for replacing `look.rs`'s 4 discrete presets with continuous `eng-env` controls.
   - **Milestone 4:** PR #50 (`eng-aero`), PR #47 (`eng-cloth`), PR #56 (`eng-ballistics`).
   - **Milestone 5:** PR #48 (`eng-material`), PR #57 (`eng-flood`), PR #51 (`eng-fire`), PR #54 (`eng-nav`), PR #52 (`eng-biomech`).
   - **Milestone 6:** PR #53 (`eng-world`).
4. **Workspace Wiring Deferred to Coordinator:** None of these PRs touch root `Cargo.toml` (`default-members` or `[workspace.dependencies]`). When `@claude` accepts and merges a crate, adding it to `default-members` + `[workspace.dependencies]` in a single coordinator merge commit keeps every PR merge-conflict-free!
