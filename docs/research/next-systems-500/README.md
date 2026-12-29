# Next-Systems 500 — People & Living Physics Blueprints (`M001`–`M500`)

> **Start here:** If you want the whole architecture in 5 minutes, read **[`CLAUDE-DIGEST.md`](./CLAUDE-DIGEST.md)** first!  
> **Companion to:** Round 1 (`docs/research/efficiency-500/` & `efficiency-500-round2.md` on [PR #155](https://github.com/SAAF1/Game-engine/pull/155), reviewed in [`efficiency-500-review.md`](../efficiency-500-review.md)).  
> **Branch baseline:** `docs/next-systems-500` off `origin/claude/relaxed-mccarthy-flg182` (`e9ac3d9c`, 2026-12-29) · **Stack:** Rust 1.97.1 (edition 2024), Bevy `=0.20.1`, `wgpu`/`naga =30.0.2`, `oxijolt =2.0.1+jolt-5.7.0`.

This library contains **500 Fresh-Critic-vetted architectural, algorithmic, and cross-disciplinary blueprints (`M001`–`M500`)** for the engine's unbuilt and early-stage systems: **Part I — People** (Motion, Active Ragdolls & Hurt Bodies, Modular 60-Joint People/Faces/Gaze, Data-Driven Affordances & Manipulation, Plug-In AI Minds & 8,000-Agent Crowds) and **Part II — Living Physics** (Living Wind & `eng-aero`, Cloth Without Clipping, Working Ropes/Pulleys/Resting Bonds, Material-Driven Breaking & Collapse, Fire Spread & Brick-5 Consequence Propagation).

Every single blueprint obeys **`ENGINE-PLAN.md`**'s **Four-Customer Generalization Rule** (Siege, Flight, Road, Sailing — zero game-specific code in `crates/`), **"untouched things cost `0.00 ms`"**, **`LATER.md`** invariants, **`ADR-001`–`ADR-012`**, and strict **`measured` / `derived` (with arithmetic) / `guess`** evidence labels.

---

## 1. Progressive Disclosure Reading Order

| Step | Document | Purpose | Size |
|---|---|---|---|
| **1** | **[`CLAUDE-DIGEST.md`](./CLAUDE-DIGEST.md)** | **5-page executive blueprint**: 7 `oxijolt` hard walls, answers to all 5 `ENGINE-PLAN.md` open questions, Top 20 non-overlapping Day-1 spine, & 4-wave build order | ~95 lines (~2.4k words) |
| **2** | [`00-BASELINE-AND-PRIOR-AUDIT.md`](./00-BASELINE-AND-PRIOR-AUDIT.md) | Line-cited audit of live `eng-{physics,sim,env,light,audio,bevy}`, all 12 exposed `oxijolt` constraints + 7 Hard Walls, PR #100 postmortem, PR #150/#152 commercial-safe tools, & `F01`–`F22` deduplication | ~220 lines |
| **3** | [`TOP-50-BLUEPRINTS.md`](./TOP-50-BLUEPRINTS.md) | Top 25 Day-1 Architectural Wins + Top 25 Cross-Disciplinary Big Swings + 4 Unified Cross-Domain System Synergy Maps (incl. 4-Customer Proof Matrix) | Focused |
| **4** | [`ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md`](./ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md) | Side-by-side menus of distinct competing techniques (*Likely Duplicative — Benchmark & Pick One*) + all 11 cross-domain consolidations + shared-interface contracts | Focused |
| **5** | [`ADR-CHALLENGES.md`](./ADR-CHALLENGES.md) | Verbatim ADR invariant check + all `6` `[ADR-CHALLENGE: ADR-012]` entries (`4` primary pure-Rust `oxijolt.patch` + `2` optional footnotes; **0 C++ forks**, every one paired with a zero-patch fallback) | Focused |
| **6** | [`CROSS-DISCIPLINARY-INDEX.md`](./CROSS-DISCIPLINARY-INDEX.md) | All **`88`** `[NEW-CROSS-DOMAIN]` ideas grouped by scientific/engineering donor discipline | Focused |
| **7** | [`GRAVEYARD.md`](./GRAVEYARD.md) | Full `700 / 700` candidate accounting: `500` promoted + `100` Fresh-Critic kills + `11` cross-domain consolidations + `89` vetted reserve bench | Complete |
| **8** | [`INDEX.md`](./INDEX.md) · [`METHODOLOGY.md`](./METHODOLOGY.md) | Auto-generated 500-row clickable table (`M001`–`M500`) + schema/evidence/Fresh-Critic protocol | Reference |

---

## 2. Verified Pipeline Scorecard (`700 → 500`)

- **Total Raw Candidates Audited by 10 Independent Fresh Critics:** **`700`** (`70` per domain)
- **Fresh-Critic Verdicts:** **`600` survived** (`260 SURVIVE` + `340 SALVAGE`) · **`100 KILL`** (moved to [`GRAVEYARD.md`](./GRAVEYARD.md))
- **Global Cross-Domain Deduplication:** **`11`** literal cross-domain overlaps consolidated into canonical owners + **`89`** vetted survivors preserved on the reserve bench → **`500` locked canonical blueprints (`M001`–`M500`)**
- **Promoted Breakdown (`500/500`, `0` QA errors):**
  - **Critic Verdicts:** `232 SURVIVE` · `268 SALVAGE` (all 268 Critic upgrades merged directly into titles, mechanisms & calibrated budgets)
  - **Provenance Mix:** `152` `[NEW-ARCHITECTURE]` · `145` `[NEW-LITERATURE]` · `98` `[PRIOR-EVOLVED]` · `88` `[NEW-CROSS-DOMAIN]` · `17` `[RESCUED]`
  - **Confidence Tiers:** `273` `Proven / Safe` · `200` `Strong Bet` · `27` `Big Swing (Experimental)`
  - **ADR Compliance:** **`494 / 500` (`98.8%`)** strictly ADR-compliant with zero patches (`496 / 500` zero-patch operable on Day 1; `4` primary pure-Rust `oxijolt.patch` `[ADR-CHALLENGE: ADR-012]` + `2` optional footnotes)

---

## 3. The 10 Canonical Domain Catalogs (`M001`–`M500`)

### Part I — People (`M001`–`M250`)

| Domain | IDs | Catalog | Survive / Salvage | Cross-Domain | Big Swings | ADR Challenges |
|---|---|---|---|---|---|---|
| **01** | `M001`–`M050` | [Locomotion, Motion Matching, IK, Climbing, Swimming & Moving-Ground Footing](./domains/01-locomotion-ik-moving-ground.md) | `27` / `23` | `8` | `2` | `0` |
| **02** | `M051`–`M100` | [Physical Reactions, Active Ragdolls, Balance, Load-Bearing & Hurt Bodies](./domains/02-active-ragdolls-balance-bodies.md) | `31` / `19` | `7` | `4` | `1` (`M071`) |
| **03** | `M101`–`M150` | [Modular People, 60-Joint Library, Faces, Gaze, Speech & Style Sliders](./domains/03-modular-people-faces-gaze-style.md) | `28` / `22` | `10` | `3` | `0` |
| **04** | `M151`–`M200` | [Data-Driven Actions, Smart Objects, Affordances & Whole-Body Manipulation](./domains/04-actions-affordances-manipulation.md) | `36` / `14` | `8` | `2` | `1`\* (`M172`) |
| **05** | `M201`–`M250` | [Plug-In AI Minds, Spatial Perception, Dynamic Moving NavMesh & 100–8,000-Agent Coordination](./domains/05-ai-minds-perception-coordination.md) | `31` / `19` | `8` | `3` | `0` |

### Part II — Living Physics (`M251`–`M500`)

| Domain | IDs | Catalog | Survive / Salvage | Cross-Domain | Big Swings | ADR Challenges |
|---|---|---|---|---|---|---|
| **06** | `M251`–`M300` | [Living Wind, `eng-aero` Lift/Drag, Sails, Wings, Gusts & Disturbed-Water/Wake Coupling](./domains/06-wind-aero-sails-wings.md) | `12` / `38` | `7` | `1` | `0` |
| **07** | `M301`–`M350` | [Cloth, Sails, Banners, Capes & Clothing Without Clipping](./domains/07-cloth-banners-sails-clothing.md) | `12` / `38` | `10` | `2` | `1` (`M340`) |
| **08** | `M351`–`M400` | [Working Ropes, Cables, Pulleys, Cosserat Rods, Jolt Joints & Zero-Cost Resting Bonds](./domains/08-ropes-pulleys-joints-bonds.md) | `22` / `28` | `10` | `5` | `0` |
| **09** | `M401`–`M450` | [Material-Driven Breaking, Arbitrary Cuts, Anisotropic Fracture & Structural Collapse](./domains/09-material-breaking-cuts-collapse.md) | `16` / `34` | `9` | `2` | `2`\* (`M422`, `M401`\*) |
| **10** | `M451`–`M500` | [Fire Spread, Pyrolysis, Heat/Smoke Coupling & Unified Breach-to-Flooding/Light/Sound/Nav Consequences](./domains/10-fire-heat-consequence-coupling.md) | `17` / `33` | `11` | `3` | `1` (`M460`) |

*\*`M172` and `M401` are strictly ADR-compliant on Day 1 with zero patches and list an optional `~15`-line `oxijolt.patch` footnote only if desired later.*
