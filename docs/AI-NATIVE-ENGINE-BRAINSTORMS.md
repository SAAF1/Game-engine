# AI-Native Game Engine Brainstorms

> **Not build orders:** This is an unscheduled brainstorm of ideas for making the engine radically faster, cheaper, and more capable for AI agents to build with — and for supporting new AI-era game experiences. **Do not implement any of these** unless `@saaf1` explicitly promotes one into a milestone spec or ADR.

- **Core thesis:** Unreal and Unity optimize for **human clicks per minute** (GUI panels, binary `.uasset` blobs, long C++ rebuilds). An AI-native engine optimizes for **AI hypotheses tested per dollar and per second**, with the human acting as Film Director reviewing crisp side-by-side pictures and videos.
- **Related docs:** [`CONSIDER-LATER.md`](./CONSIDER-LATER.md) (unscheduled roadmap & [Move 37 decision-model brainstorms](./CONSIDER-LATER.md#5-semantic-physics--decision-model-brainstorms-move-37)), [`fast-ai-feedback-loops.md`](./references/fast-ai-feedback-loops.md), [`ADR-006`](./decisions/ADR-006-agent-native-design.md), [`LATER.md`](./LATER.md).

---

## 1. Practical AI-Builder Upgrades *(Faster Loops, Fewer Tokens, Fewer Retries)*

1. **"X-Ray" Diagnostic Renders (`cargo xtask shot --xray`):** Render AI-readable overlays directly onto screenshots — entity IDs printed on objects (`crate_04`, `mast_main`), 1-meter ruler grids, bright-magenta highlights wherever meshes clip or float, and depth/normal/roughness side panels. Lets an AI spot layout/lighting bugs in one glance and a fraction of the tokens.
2. **"Zero-Pixel" Scene Receipts Before Any Image:** Emit a compact JSON receipt *before* rendering PNGs: exact floating gaps, clipping overlaps, per-pass frame times, audio clipping, and whether the hero subject is actually inside the camera frustum. Catches ~80% of bugs without spending vision tokens.
3. **Hot-Reload Daemon (`xtask serve`):** Keep a lightweight headless preview process open that hot-reloads text scenes, tuning files, and WGSL shaders in < 100 ms on command — 20–50× faster look-dev iteration than full compile-and-boot loops.
4. **Deterministic "Time-Scrub & Rewind" Debugging:** Leverage [`ADR-010`](./decisions/ADR-010-keep-multiplayer-possible.md) determinism to checkpoint a simulation at `t = 46.0s`, tweak code/tuning, and re-run only `46.0s → 48.0s` into a 5-frame filmstrip instead of replaying from `t = 0`.
5. **Self-Healing Validation Errors Written for AI Agents:** Every scene, material, or asset validation error outputs **(a)** what failed, **(b)** exact file + line, and **(c)** the valid range plus 1 copy-pasteable valid example.

---

## 2. Step-to-the-Left AI-Native Engine Shifts

6. **Parametric Recipes as the Native Asset Format:** Treat clean parametric generators (`Sculta`, `Bob`, `sylva` TOML trees, procedural hull/plank recipes) as first-class engine assets instead of frozen triangle soups — so *"make the gunports 15% wider"* is a 2-line text diff that regenerates meshes, UVs, collision, LODs, and fracture seams automatically.
7. **"Intent-Annotated" Scenes:** Store semantic relationships alongside transforms (`lantern_01: mounted_on(main_mast, height=2.1m, facing=aft)`). When an AI reshapes a ship or room, attached props automatically snap and validate — and in-game AI minds immediately understand why objects exist.
8. **Built-In "Parallel Visual Tournaments" (`xtask tournament`):** Render 6 candidate shader/water/material tweaks from the exact same camera into one numbered 2×3 contact sheet with FPS/ms stamped on each tile. Replaces 15 back-and-forth chat turns with one picture and a 4-word reply (*"Tile #4, 20% darker"*).
9. **Visual Taste Anchor in the Repo (`style/`):** Store 5–10 approved reference frames + plain-English taste rules + "never look like this" negatives (*"no plastic sails," "moody Dutch Golden Age light"*). Automatically compare visual PRs against the Taste Anchor (e.g. via `gemini-decision-2` rubric scoring) so every new AI session inherits `@saaf1`'s eye on turn #1.
10. **"Token Budget" as a First-Class Engineering Metric:** Treat *tokens required for an AI to safely understand and edit a crate* as a hard budget right next to `16.6 ms` frame time — small public APIs (~150 lines in `lib.rs`), zero hidden global state, strict module boundaries.
11. **Automatic "Film Dailies" on Every PR:** Auto-generate a 3-second synced side-by-side Before/After video (`ADR-010`) plus 3 plain-English numbers (*"bow pitch −18%, spray +30%, GPU −2.1 ms"*) on every behavior/physics/visual PR so the creator directs like a Film Director without reading Rust diffs.
12. **The "Zero-GUI Editor" (Chat + Click-to-Inspect):** Skip building a 10 GB Unreal-style GUI editor. Pair a tiny live preview window (click any object to copy its ID & coordinates) with chat, parametric text, and visual tournaments — the conversation *is* the editor.

---

## 3. The 7 Master Primitives *(Small Foundations, Infinite Unlocks)*
Just as **code** became a master primitive for AI because it is composable, verifiable, and inspectable, a 3D engine stripped to first principles is a **Causality Machine** built on 7 small primitives:

1. **The Live World Patch:** Every change to the world (dev, player, or live AI) is a small, validated, reversible text patch (`add/edit/remove` entities, terrain, weather, rules, goals) — unlocking hot-reload, modding, and worlds that reshape mid-play.
2. **Affordance DNA:** Every object carries a compact plain-text identity card (material, weight, flammability, mount points, allowed verbs) so AI builders and in-game minds understand *what things are for* without hardcoded scripts.
3. **The Causality Ledger:** A lightweight, queryable stream of structured events (*who did what to whom, where, with what result*) so the world remembers its own history (mysteries, folklore, grudges, zero-softlock recovery).
4. **Subjective Perception Lenses:** Strictly separate **Objective Simulation State** from **Perceptual Views** so every camera, player, and AI mind sees only what it observes, believes, or specializes in (bluffing, camouflage, fog-of-war maps, dual-reality co-op).
5. **Branchable, Fast-Forwardable Time:** Deterministic snapshots, 1,000× headless fast-forward, and parallel timeline forks (`ADR-010`) — unlocking 3-second mid-battle debugging, overnight playtest swarms, off-screen living worlds, and AI look-ahead.
6. **Parametric DNA:** Treat text recipes + seeds (`Sculta`, `Bob`, `sylva`, procedural hulls/faces) as native runtime/cooker DNA instead of frozen triangle blobs — unlocking tiny downloads, effortless AI edits, and Darwinian mutation.
7. **The Multimodal Bus:** Treat voice audio, camera snapshots, sketches, and 3D gestures as first-class inputs/outputs through the same recorded door as button presses.

---

## 4. New AI-Era Game Types *(Beyond 1990s Genres)*
- **3D "Backyard Make-Believe" (Co-Creation):** Playing and building blur together — players invent twists mid-session and Live World Patches + Parametric DNA mutate the 3D world in seconds.
- **1-of-1 "Living Novels":** Start from a World Seed instead of a fixed campaign; the world's factions, rumors, and conflicts reshape organically around whatever life the player chooses.
- **Games of *Human* Skills (Not Reflexes/Spreadsheets):** Leadership under crisis, espionage & bluffing, true investigation of fallible witnesses, and mentorship of AI protégés.
- **Ambient "Living Terrariums":** Photorealistic 3D harbors or colonies running quietly (or fast-forwarding while away) where autonomous minds live and make history.
- **Self-Evolving / Darwinian Worlds:** Rival fleets, monsters, and towns adapt their designs and tactics across weeks so the game never gets "solved."
- **Playable "What-If" Reality:** Causally real 3D historical/scientific/dramatic simulations where any human idea triggers real physical and social ripple effects.

---

## 5. Keeping All 7 Doors Open *(Zero-Cost Habits — Not Extra Scope)*
None of the ideas above need to be built now, and Saturday's approved plan ([`NEXT-ROUND.md`](./specs/NEXT-ROUND.md)) stays unchanged. Four tiny habits (also recorded in [`LATER.md`](./LATER.md#sailors-who-decide-for-themselves)) keep all 7 primitives easy to add later:
1. **Stable entity IDs + unified `spawn` path:** Avoid fixed startup array slots so dynamic spawning, hot-reload, and Live World Patches don't require a rewrite.
2. **In-memory `snapshot()/restore()` separate from disk I/O (`G3`):** ~10 lines of separation unlocks 3-second mid-battle rewind debugging, off-screen fast-forward, and timeline forks.
3. **Optional `cause` / `actor_id` on major simulation events:** 8 bytes per event unlocks the Causality Ledger (mysteries, folklore, grudges, courts-martial).
4. **Per-camera/listener visual & audio overrides + smooth blend knobs:** Avoid global single-player singletons and binary `if in_combat` switches so Subjective Perception Lenses, Film Director pacing, and hesitation body language plug in cleanly.

