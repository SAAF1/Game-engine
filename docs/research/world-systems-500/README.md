# World & Pipeline 500 — Remaining Engine Gaps Blueprints (`W001–W500`)

> **Start here:** Read **[`CLAUDE-DIGEST.md`](./CLAUDE-DIGEST.md)** first (5-minute executive spine, 8 verified repo traps, & 4-wave build order)!  
> **Companion to:** Round 1 ([PR #155](https://github.com/SAAF1/Game-engine/pull/155), `E001–E500` active rendering/ocean/weather/physics) and Round 2 ([PR #156](https://github.com/SAAF1/Game-engine/pull/156), `M001–M500` People & Living Physics).  
> **Branch baseline:** `docs/world-systems-500` off `origin/claude/relaxed-mccarthy-flg182` (`a3a3adff`, 2026-12-29) · **Stack:** Rust `1.97.1` (edition `2024`), Bevy `=0.20.1`, `wgpu`/`naga =30.0.2`, `oxijolt =2.0.1+jolt-5.7.0`.

This library delivers **500 Fresh-Critic-vetted architectural, algorithmic, and cross-disciplinary blueprints (`W001–W500`)** closing the remaining major engine gaps: **Large Worlds, Terrain, Coastlines & Deterministic Streaming**, **Living Foliage & Ground Ecosystems**, **Procedural & Spatial Audio (`eng-audio`)**, **Automated `tools/cooker`, `.ron` Procedural World Assembly & Automated QA**, **Ground Vehicles & 500-Vehicle Traffic**, **Unified Secondary VFX, Decals & Trails**, and **Cameras, Cinematography & Input Feel**.

Every blueprint honors **`ENGINE-PLAN.md`**'s **Four-Customer Generalization Rule** (Siege, Flight, Road, Sailing — zero game-specific code in `crates/`), **"untouched / distant / hidden things cost `0.00 ms`"**, **`ADR-001`–`ADR-012`** (including `ADR-010` multiplayer-readiness as a strict guardrail without building networking), and honest **`measured` / `derived` (with arithmetic) / `guess` (with 1-day test)** evidence labels.

---

## 1. Progressive Disclosure Reading Order

| Step | File | Purpose |
|---:|---|---|
| **1** | **[`CLAUDE-DIGEST.md`](./CLAUDE-DIGEST.md)** | **5-page executive blueprint**: 8 verified live-repo traps, Top 20 non-overlapping Day-1 spine, & 4-wave build order |
| **2** | [`00-BASELINE-AND-PRIOR-AUDIT.md`](./00-BASELINE-AND-PRIOR-AUDIT.md) | Line-cited audit of live crates, `vendor/oxijolt`, `tools/cooker`, `xtask`, Job 101 M1 Pro numbers, and PR #153/#154/#155/#156 deduplication |
| **3** | [`TOP-50-BLUEPRINTS.md`](./TOP-50-BLUEPRINTS.md) | Top 25 Day-1 Architectural Wins + Top 25 Cross-Disciplinary & Big Swing Blueprints + Four-Customer Proof Matrix |
| **4** | [`ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md`](./ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md) | All **`31` Competing Technique Groups (`133` blueprints)** explicitly labeled *"Likely Duplicative — Benchmark & Pick One"* |
| **5** | [`CROSS-DISCIPLINARY-INDEX.md`](./CROSS-DISCIPLINARY-INDEX.md) | All **`161` `[NEW-CROSS-DOMAIN]`** blueprints grouped by scientific/engineering donor discipline |
| **6** | [`ADR-CHALLENGES.md`](./ADR-CHALLENGES.md) | Verbatim `ADR-001`–`ADR-012` compliance check (**`500 / 500` compliant**, `0` C++ forks, plus 2 Critic-resolved near-challenges) |
| **7** | [`GRAVEYARD.md`](./GRAVEYARD.md) | Complete **`700 / 700`** pipeline accounting: `119` Fresh-Critic `KILL`s + `81` vetted `RESERVE` bench survivors |
| **8** | [`INDEX.md`](./INDEX.md) · [`METHODOLOGY.md`](./METHODOLOGY.md) | Auto-generated 500-row clickable table (`W001–W500`) + schema, evidence & Fresh-Critic protocol |

---

## 2. Machine-Verified Pipeline Scorecard (`700 → 500`)

- **Total Raw Candidates Audited by 10 Independent Fresh Critics:** **`700`** (`10 × 70`)
- **Fresh-Critic Outcome (`700 / 700` exact):** **`500` promoted (`W001–W500`)** · **`119` `KILL` (`17.0%`)** · **`81` vetted `RESERVE`** (`500 + 119 + 81 = 700`)
- **Promoted Breakdown (`500 / 500`, `0` QA errors):**
  - **Critic Verdicts:** **`277` `SURVIVE` (`55.4%`)** · **`223` `SALVAGE` (`44.6%`)** — all 223 Critic fixes merged directly into their canonical entries
  - **Provenance Mix:** **`172` `[NEW-ARCHITECTURE]`** · **`161` `[NEW-CROSS-DOMAIN]`** · **`126` `[NEW-LITERATURE]`** · **`41` `[PRIOR-EVOLVED]`**
  - **Confidence Tiers:** **`398` `Proven / Safe`** · **`83` `Strong Bet`** · **`19` `Big Swing (Experimental)`**
  - **Evidence Tags (`500 / 500` labeled):** **`427` `derived`** · **`36` `derived/guess`** · **`27` `guess`** · **`6` `measured`** · **`3` `measured/derived`** · **`1` `measured/guess`**
  - **ADR Compliance:** **`500 / 500` (`100.0%`)** strictly compliant with `ADR-001`–`ADR-012` on Day 1

---

## 3. The 10 Canonical Domain Catalogs (`10 × 50 = 500`)

| Domain | IDs | Catalog | SURV / SALV | Cross-Domain | Big Swings |
|---|---|---|---|---:|---:|
| **D01** | `W001–W050` | [Large Worlds, Terrain, Cliffs, Caves & Floating-Origin Precision](./domains/01-large-worlds-terrain-cliffs-origin.md) | `33` / `17` | `9` | `4` |
| **D02** | `W051–W100` | [Coastlines, Wave Shoaling, Surf & Hitch-Free Deterministic Streaming](./domains/02-coastlines-shoaling-surf-streaming.md) | `29` / `21` | `19` | `4` |
| **D03** | `W101–W150` | [Living Foliage, Forests, Grass, Ground Trample & Burnable Trees](./domains/03-living-foliage-forests-grass-ground.md) | `32` / `18` | `14` | `2` |
| **D04** | `W151–W200` | [Procedural & Physical Audio Synthesis (`eng-audio`)](./domains/04-procedural-physical-audio-synthesis.md) | `24` / `26` | `21` | `2` |
| **D05** | `W201–W250` | [Spatial Acoustics, 3,000-Source Voice Budgeting, Occlusion, Doppler & Underwater Audio](./domains/05-spatial-acoustics-voice-budget-underwater.md) | `21` / `29` | `19` | `1` |
| **D06** | `W251–W300` | [Automated `tools/cooker`, LODs, Impostors, Breakable Sub-Parts & Asset Pipelines](./domains/06-asset-pipeline-cooker-lods-compression.md) | `34` / `16` | `18` | `0` |
| **D07** | `W301–W350` | [Text-Driven (`.ron`) Procedural World Assembly & Automated Visual/Physics QA](./domains/07-procedural-world-assembly-and-qa.md) | `26` / `24` | `18` | `2` |
| **D08** | `W351–W400` | [Ground Vehicles, Tires, Tracks, Suspension, Crumpling & 500-Vehicle Traffic](./domains/08-ground-vehicles-tires-suspension-traffic.md) | `19` / `31` | `19` | `2` |
| **D09** | `W401–W450` | [Unified Secondary VFX, M1 Pro TBDR-Friendly GPU Particles, Decals & Surface Trails](./domains/09-unified-secondary-vfx-decals-trails.md) | `32` / `18` | `12` | `2` |
| **D10** | `W451–W500` | [Cameras, Cinematography, Anti-Clip/Anti-Motion-Sickness & Input Feel](./domains/10-cameras-cinematography-input-feel.md) | `27` / `23` | `12` | `0` |
