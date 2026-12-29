# Methodology, Four-Game Generalization Rule, Evidence Labels & Fresh-Critic Protocol

> **Branch baseline:** `docs/next-systems-500` off `origin/claude/relaxed-mccarthy-flg182` (`e9ac3d9c`, 2026-12-29) · **Mac hardware target:** Apple M1 Pro (16 GPU cores, Apple7 TBDR, 10-core CPU 8P+2E, 16 GiB unified memory, 60 FPS @ `2560×1440` drawn at `1707×960`) & RTX 4090 (4K 60+ FPS) · **Pinned stack:** Rust 1.97.1 (edition 2024), Bevy `=0.20.1`, `wgpu`/`naga` `=30.0.2`, vendored `oxijolt =2.0.1+jolt-5.7.0`.

This document defines the strict design bar, engine-generality rules, honest evidence labels, and Fresh-Critic protocol governing all **500 Critic-vetted architectural & efficiency ideas (`M001`–`M500`)** for the engine's unbuilt and early-stage systems: **People (Motion, Physical Reactions, Modularity, Actions, Plug-In AI Minds)** and **Living Physics (Wind/Aero, Cloth, Ropes/Joints, Material-Driven Breaking, Fire & Consequences)**.

---

## 1. Core Design Philosophy ("80–90% of AAA Believability for 10% of the Cost")

Unlike Round 1 (`docs/research/efficiency-500/`, [PR #155](https://github.com/SAAF1/Game-engine/pull/155)) — which optimized already-coded rendering and simulation loops — the systems here are **mostly unbuilt or early-stage**. Designing them right *before* code is written avoids massive rewrites (such as parked PR #100 animation) and unlocks 10×–100× efficiency from Day 1.

Every surviving idea (`M001`–`M500`) obeys **`ENGINE-PLAN.md`** and **`LATER.md`**:

1. **The Four-Customer Generalization Rule (`ENGINE-PLAN.md` §1):**
   Every engine mechanism MUST work identically — with the same data structures and zero game-specific names (`AGENTS.md` Rule 3) — across **four completely different genres**:
   - **Siege** (on land, on foot: walls, gates, carts, trees, siege engines, thousands of soldiers)
   - **Flight** (fast aerial creatures/aircraft: wings, airflow, mid-air impacts, riders)
   - **Road** (cars, trucks, trailers, wheels, crashes, glass & steel in towns)
   - **Sailing** (Customer #4: pitching/rolling decks, sails, rigging, wooden hulls, flooding, crews)
   *(No `Ship`, `Cannon`, `Sailor`, or `Helm` types in simulation crates — use plain physical inputs: carrier frame, lifting surface, tether, opening, material properties, affordance descriptor, blow energy/sharpness!)*
2. **Untouched Things Cost Zero (`ENGINE-PLAN.md` Brick 4 & `LATER.md`):**
   Static bonds, uninjured limbs, unfractured walls, unburnt fuel, and idle crowds must consume **`0.00 ms`** until actually stressed, struck, ignited, or observed.
3. **Both Quality AND Efficiency Move Forward:**
   Believable beats brute-force exact (`ENGINE-PLAN.md` Rule 4), **and** we never accept cheap visual downgrades at the highest quality tier (`ADR-009` §1). Every win either (a) hits 80–90% of film/robotics realism at ≤10% of brute-force cost, or (b) cuts runtime CPU/GPU/RAM by ≥5× while *eliminating* classic game jank (foot sliding, cloth clipping, ragdoll explosions, ants-bumping-into-ants AI, 30 ms fracture freezes).
4. **Hard Architecture Invariants (`ADR-001`–`ADR-012` & `LATER.md`):**
   - **Bevy-free simulation (`ADR-001`, `AGENTS.md` Rule 2):** All motion kinematics, affordances, AI decision hooks, aero, cloth/rope physics, fracture, fire, and consequence graphs live in pure-Rust Bevy-free crates (`eng-core`, `eng-physics`, `eng-sim`, `eng-env`, or clean new crates like `eng-aero`/`eng-mind`/`eng-break`).
   - **Deterministic & Saveable (`ADR-010`):** Fixed-step simulation, recorded inputs/AI choices, bit-exact replays, zero wall-clock or nondeterministic thread ordering inside sim state.
   - **Text-only state & materials (`ADR-006`, `AGENTS.md` Rule 4):** Materials, affordances, body recipes, and fracture/fire rules are validated text files (`.ron`), never hardcoded switch statements.
   - **Minimal `vendor/oxijolt` (`ADR-012`):** Prefer APIs already exposed in `vendor/oxijolt` (`oxijolt-sys` stays on crates.io — zero C++ forks!). Any idea requiring a pure-Rust `vendor/oxijolt.patch` wrapper MUST be tagged `[ADR-CHALLENGE: ADR-012]`.

---

## 2. Notable Efficiency & Design Bar + Honest Evidence Labels

Applying Claude's key Round 1 feedback directly: **NEVER label today's baseline cost as a measured saving!** Every single cost or saving claim in `M001`–`M500` MUST carry one of three explicit labels on the **claim itself**:

- **`measured`** — directly measured in a cited Mac Job (`origin/mac/speed-results`), repo benchmark (`PR #100`, `SPEED-IDEAS.md`), or published peer-reviewed/GDC benchmark (citing exact hardware & scale).
- **`derived`** — explicitly calculated via transparent arithmetic shown right in the entry (e.g., `500 agents × 60 joints × 24 flops = 0.72M flops ≈ 0.04 ms on 1 M1 P-core`).
- **`guess`** — honest engineering estimate where only a prototype benchmark can tell (explicitly paired with a 1-day falsification test!).

Every surviving idea (`M001`–`M500`) must credibly clear at least ONE **Notable Bar**:
- **≥ 3×–100× cheaper** than the standard textbook/brute-force implementation for the same mechanic (e.g., `0.2 ms` vs `5 ms` for 20 sails, or `0.3 ms` vs `25 ms` for live fracture), **OR**
- **≥ 0.25 ms** CPU/GPU savings at target scale (50–8,000 people, 1–10 multi-part vehicles/ships/buildings), **OR**
- **≥ 20 MB** RAM/VRAM savings across multi-character/multi-object libraries, **OR**
- **≥ 2× scale unlock** (e.g., 50 → 500 active ragdolls/nav agents, 10 → 100 burning/breaking assemblies) **OR** resolves a known architectural blocker (`PR #100` foot-slide/ladder bugs, `ENGINE-PLAN.md` §"Not sure yet" #1–5, `LATER.md` wishes) cleanly.

### Provenance & Confidence Taxonomy
- **Origins:** `[NEW-ARCHITECTURE]` (fresh Day-1 design grounded in our live crates/interfaces) · `[NEW-LITERATURE]` (2016–2026 SIGGRAPH/GDC/IEEE/arXiv/AAA) · `[NEW-CROSS-DOMAIN]` (non-gaming science/engineering: Biomechanics, Robotics, Control Theory, Textile/Origami Engineering, Fracture Mechanics, Structural Engineering, Forestry/Wildfire, Linguistics, Neuroethology, Operations Research, Naval Hydrostatics) · `[PRIOR-EVOLVED]` (upgrades `ENGINE-PLAN`, `OUTLINE-M4-M6`, `round18/2-breaking`, `PR #150`, or `F01`–`F22`) · `[RESCUED]` (rescues parked `PR #100` animation or earlier discarded designs via a concrete fix).
- **Confidence Tiers:** `Proven / Safe` · `Strong Bet` · `Big Swing (Experimental)` (always with a crisp 1-day prove-or-kill trial on land first per `ENGINE-PLAN.md` Rule 1!).

---

## 3. Fresh-Critic Protocol & Competing Alternatives Policy

1. **Unpoisoned Fresh Critic per Domain:** Every domain generates **70 raw candidates** (`700` total across 10 domains), independently audited by a brand-new `fresh_critic` subagent with zero shared history from the generator. The Critic checks live crate interfaces (`eng-physics`, `eng-sim`, `vendor/oxijolt`, `eng-bevy/src/character`), `ADR-001`–`ADR-012`, `ENGINE-PLAN.md`'s 4-game test, `LATER.md` invariants, and numerical/physical stability — issuing `SURVIVE`, `SALVAGE` (with concrete technical fix merged into the final entry), or `KILL` (moved to `GRAVEYARD.md`).
2. **Preserve Competing Techniques Without Double-Counting (`@saaf1`'s Rule):** Literal duplicates are never counted twice inside `M001`–`M500`. Distinct techniques solving the same problem (e.g., Learned Motion Matching vs Inertialized Phase Graphs vs CPGs; XPBD cloth vs Jolt SoftBody vs Neural Super-Resolution; Voronoi vs Eigenmode vs Narrow-Band SDF cutting) are **kept and explicitly grouped side-by-side** in [`ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md`](./ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md) labeled *Likely Duplicative — Benchmark & Pick One*.

---

## 4. Standard Domain Catalog Schema (Validated Automatically)

Each of the 10 domain files under `domains/` (`M001`–`M500`, 50 entries each) follows the identical progressive-disclosure layout:
1. `## 1. Domain Baseline, Existing Crates, Invariants & Competing Groups`
2. `## 2. Scannable 50-Idea Summary Table` (`ID | Title | Origin | Cost/Impact | Confidence | Verdict | ADR`)
3. `## 3. Detailed Critic-Vetted Entries (M###–M###)` — each with exact 7 bold fields:
   - `**Tags:**` Origin · Confidence · `**Critic: SURVIVE/SALVAGE**` · *(Donor if cross-domain)* · ADR status · *(Competes group if applicable)*
   - `**Targets & 4-Game Proof:**` Exact crate/file/module path(s) + 1-line proof across Siege / Flight / Road / Sailing
   - `**Problem / Brute-Force Trap:**` What fails or blows the budget in naive implementations (or parked PR #100 / current stubs)
   - `**Mechanism:**` Exact Critic-verified/salvaged algorithm, math, data layout, and `ADR-010` deterministic contract
   - `**Why Believable (Quality + Efficiency):**` Why it delivers 80–90% realism for 10% cost (or improves quality over standard approaches)
   - `**Estimated Budget & Savings:**` Target M1 Pro / 4090 CPU/GPU/RAM cost + saving vs brute-force, strictly labeled `measured` / `derived` (with arithmetic) / `guess`
   - `**Fresh-Critic Notes & 1-Day Land Trial:**` Raw source ID; flaw caught & salvage upgrade if `SALVAGE`; main risk; cheapest land-first falsification test (`ENGINE-PLAN.md` Rule 1 & Rule 3)
