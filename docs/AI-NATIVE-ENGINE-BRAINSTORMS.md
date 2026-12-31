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
