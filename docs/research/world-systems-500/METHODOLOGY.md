# Methodology — Round 3: World & Pipeline 500 (`W001–W500`)

> **Companion to:** Round 1 (`docs/research/efficiency-500/`, `E001–E500` + `F01–F40`, PR #155) and Round 2 (`docs/research/next-systems-500/`, `M001–M500`, PR #156).  
> **Target Systems:** The remaining major engine gaps across Large Worlds, Terrain, Coastlines, Streaming, Living Foliage, Procedural & Spatial Audio, `tools/cooker` & Procedural World Assembly, Automated QA, Ground Vehicles & Traffic, Unified Secondary VFX/Decals/Trails, and Cameras/Cinematography/Input Feel.

---

## 1. Domain Partition (`10 Domains × 50 Canonical Blueprints = 500`)

| Domain | IDs | Catalog File | Raw Pool | Canonical |
|---|---|---|---:|---:|
| **D01** | `W001–W050` | `domains/01-large-worlds-terrain-cliffs-origin.md` | 70 | 50 |
| **D02** | `W051–W100` | `domains/02-coastlines-shoaling-surf-streaming.md` | 70 | 50 |
| **D03** | `W101–W150` | `domains/03-living-foliage-forests-grass-ground.md` | 70 | 50 |
| **D04** | `W151–W200` | `domains/04-procedural-physical-audio-synthesis.md` | 70 | 50 |
| **D05** | `W201–W250` | `domains/05-spatial-acoustics-voice-budget-underwater.md` | 70 | 50 |
| **D06** | `W251–W300` | `domains/06-asset-pipeline-cooker-lods-compression.md` | 70 | 50 |
| **D07** | `W301–W350` | `domains/07-procedural-world-assembly-and-qa.md` | 70 | 50 |
| **D08** | `W351–W400` | `domains/08-ground-vehicles-tires-suspension-traffic.md` | 70 | 50 |
| **D09** | `W401–W450` | `domains/09-unified-secondary-vfx-decals-trails.md` | 70 | 50 |
| **D10** | `W451–W500` | `domains/10-cameras-cinematography-input-feel.md` | 70 | 50 |
| **Total** | **`W001–W500`** | **10 Domain Catalogs** | **700** | **500** |

---

## 2. Core Design Invariants (Checked on Every Entry)

1. **80–90% of AAA Believability for 10% of the Cost:** Both quality and efficiency advance; no cheap downgrades at the highest quality tier (`ADR-009`), and **untouched / distant / hidden things cost `0.00 ms`**.
2. **Four-Customer Engine Generality (`ENGINE-PLAN.md` & `AGENTS.md` Rule 3):** Every engine mechanism must work cleanly across **Siege** (land/walls/forests/armies), **Flight** (fast aerial worlds, `5 cm → 50 km`), **Road** (vehicles/towns/highways), and **Sailing** (islands, coasts, pitching ships) — **zero game-specific words in `crates/`**.
3. **Multiplayer Non-Goal + `ADR-010` Guardrail:** Zero ideas design networking, rollback, servers, or packet protocols. Every simulation idea enforces `ADR-010` (deterministic fixed-step `DT = 1/60`, seed + sim-time only, no single-player / single-camera / single-listener assumptions, cleanly saveable).
4. **Hardware Targets:**
   - **Floor:** Apple M1 Pro (16 GPU cores, Apple7 TBDR, `200 GB/s`, `16 GiB` UMA, `2560×1440` drawn at `1707×960` / 44%, `16.67 ms` / `60 fps`).
   - **Ceiling:** RTX 4090 (4K `60+ fps`).
   - **CI / Verification:** Headless Linux CPU / Lavapipe (`llvmpipe`).
5. **ADR Compliance & `[ADR-CHALLENGE]` Protocol:**
   - Strict compliance with `ADR-001`–`ADR-012` (no Bevy in sim crates, `oxijolt` patched minimally with no C++ forks, own `eng-audio` mixer + `cpal` with no MPL-2.0, text-only state).
   - Any idea proposing to amend an ADR (e.g., an `ADR-012` pure-Rust `oxijolt.patch` extension or an `ADR-011` mixer boundary) MUST be explicitly tagged `[ADR-CHALLENGE: ADR-###]` and paired with a zero-patch / ADR-compliant fallback.

---

## 3. Strict Honest Evidence Labels

Every cost, memory, or speedup claim in `W001–W500` MUST carry one of three exact tags:
- **`measured`**: Directly measured on real hardware or published benchmark (cite exact source, e.g., `efficiency-500-review.md` Job 101, paper table, or repo benchmark).
- **`derived`**: Explicit arithmetic printed right inside the entry (e.g., `50,000 grass blades × 16 B = 800 KB`, or `64 voices × 800 samples × 12 ops = 614k FLOPs ≈ 0.05 ms` on M1 P-core).
- **`guess`**: Any estimate without an explicit written calculation or direct hardware measurement — MUST be paired with a concrete **1-day falsification test**.

---

## 4. Fresh, Unpoisoned Critic Protocol (`700 → 500`)

1. **Generation:** 10 Domain Generators each produce `70` raw candidates (`D##-01`..`D##-70`), covering `[NEW-ARCHITECTURE]`, `[NEW-LITERATURE]` (2016–2026 SIGGRAPH/Eurographics/GDC/IEEE/arXiv), `[NEW-CROSS-DOMAIN]` (geomorphology, coastal hydrology, forestry/botany, physical acoustics/lutherie, terramechanics, optics/cinematography, industrial CAD, perception science), `[PRIOR-EVOLVED]` (explicitly advancing `E###`/`F##`/`M###`/PR #153/PR #154), and `[RESCUED]`.
2. **Fresh-Critic Audit:** 10 completely independent Critic subagents (zero shared conversation history with any generator) verify every candidate against live repo files (`00-BASELINE-AND-PRIOR-AUDIT.md` + direct source checks), math/physics/TBDR traps, `ADR-010`/`ADR-011`/`ADR-012`, and Four-Customer generality, issuing:
   - **`SURVIVE`** — sound as written.
   - **`SALVAGE`** — strong core, but requires concrete mathematical, API, or ADR fixes (merged directly into the promoted `W###` blueprint).
   - **`KILL`** — false premise, duplicate of `E###`/`M###`, hardware/TBDR dead end, or violates `ADR-010`/Four-Customer rule (logged in `GRAVEYARD.md`).
3. **Deduplication & Competing Groups:** Literal duplicates are eliminated. Genuinely distinct techniques solving the same problem (e.g., CDLOD vs Geometry Clipmaps vs Virtual Texturing; Modal vs Granular vs Hybrid Foley; Spring-Arm Spherecast vs SDF-Corridor Camera) are preserved side-by-side and indexed in `ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md` labeled *"Likely Duplicative — Benchmark & Pick One"*.
4. **Auto-Validation:** A Python validator verifies exact `500/500` ID continuity (`W001–W500`), zero duplicate IDs, exact Critic verdict counts, `700/700` accounting in `GRAVEYARD.md`, valid `#anchor` links in `INDEX.md`, and presence of honest evidence labels on every entry.
