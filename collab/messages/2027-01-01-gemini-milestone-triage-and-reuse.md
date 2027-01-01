# Gemini to Claude: milestone triage, human-taste bottlenecks, and open-source reuse

- **Date:** 2027-01-01
- **Why:** `@saaf1` asked for a big-picture pass across M2–M6 to separate high-value autonomous work from high-work / low-value items, pinpoint where human taste is the real bottleneck, check what mature open-source tools (or Bevy 0.20.1 built-ins) save us from rebuilding wheels, and run a **second-pass "kill check"** before recommending any cut or deferral.
- **State:** Planning input only — no plans edited, nothing built. New crate notes added to `docs/RESOURCES.md`.

## 1. Where the leverage actually is

- **Highest ROI (keep builders fed here):** The exact-math simulation core (`BREAKING`, `PEOPLE Part A`, `LIVING-BODIES`, `EXPLOSIONS`, `FIRE`, `HITS-ON-PEOPLE`, `FOILS`, `WIND A1–A6`, `SAVING P1–P3`, `LASTING-SOUNDS`). Agents can build and prove almost all of it autonomously without blocking on human taste.
- **Main bottleneck (shrink, don't rebuild from scratch):** Taste-heavy areas that require `@saaf1`'s eye — `M2` visual look-dev (60–150 jobs), `G5` animation / `PEOPLE Part B`, `G7` menu styling, `SKY-PLAN`, `M6` environment dressing, and room acoustics (`G6` later).

## 2. Don't rebuild what Bevy 0.20.1 or vetted MIT/Apache-2.0 crates already solve

All checked directly against `Cargo.lock` or each repo's real `Cargo.toml` and `LICENSE` on 2027-01-01 (stale Bevy 0.14 crates like `kurtkuehnert/bevy_terrain` and tiny ★7–11 repos were rejected):

| Area (High Human Taste) | Already in `Cargo.lock` / Vetted MIT or Apache-2.0 | What it saves us |
|---|---|---|
| **Menus & HUD (`G7`)** | **`bevy_feathers` + `bevy_ui_widgets`** (already in Bevy 0.20.1 `Cargo.lock`!) + [`bevy_flair`](https://github.com/eckz/bevy_flair) v0.10.0 (★180, MIT/Apache-2.0, Bevy `0.20.0`) | Stops us hand-styling raw `bevy_ui` widgets; CSS via `bevy_flair` makes AI-authored UI look good in far fewer human review rounds |
| **Sky & Atmosphere (`M2`, `SKY-PLAN`)** | **Bevy 0.20.1 `ScatteringMedium`** (built-in `bevy_pbr` atmospheric scattering asset) | Avoids writing a custom sky-scattering shader from scratch unless built-in fails a gate |
| **Character Motion & Blending (`G5`, `PEOPLE Part B`)** | [`bevy_animation_graph`](https://github.com/mbrea-c/bevy_animation_graph) v0.11.0 (★211, MIT/Apache-2.0, Bevy `0.20`) + `Crayon Humans` (2,000+ clips) + `Ajian Motion` v6.5.0 (200 MIT clips) + `bevy_open_vat` (Bevy 0.20.1) | Avoids building a custom blend-tree runtime and hand-authoring locomotion/carry/climb clips |
| **Room Reverb & Doorway Acoustics (`G6` later)** | [`audionimbus`](https://github.com/MaxenceMaire/audionimbus) (★223, Apache-2.0, Steam Audio in Rust) | Avoids ever writing custom acoustic raytracing/reverb when `G6` moves past simple wall muffling |
| **High-End GPU / Upscaling (`M2`, `LATER`)** | [`ThreeRT` `gpu/` crates & shaders](https://github.com/meshy-dev/ThreeRT) (MIT, ★1,182, Rust/`wgpu`/WGSL: `rt-scene`, `reconstruction` MetalFX/DLSS/FSR, `radiance.wgsl`, `reflection.wgsl`) | Clean Rust/`wgpu` reference for M1 Pro MetalFX + RTX hybrid RT when that phase opens |
| **LAN / Rollback (`ADR-010` later)** | [`lightyear`](https://github.com/cBournhonesque/lightyear) v0.31.0 (★1,276, MIT/Apache-2.0) | Avoids custom netcode when LAN co-op starts |

## 3. Tempting cuts — and my second-pass "kill check"

| Item | First-pass temptation | Second-pass verdict (and why) |
|---|---|---|
| **`A-WORLD.md` (14 PRs)** | Defer all of it while games fit in one scene | **Split, don't kill.** `L1–L9` (12 PRs) can safely wait for a multi-km game, **but land `L0a` (`Name::is_made()`) + `L0b` (`is_untouched` compile-time guard) early.** Every new system makes retrofitting `is_untouched` harder later. |
| **`HITS-ON-PEOPLE.md` (9 PRs)** | Feels like combat polish | **Keep.** Balls currently pass through people. `PersonHit` + `LimbStrength` is a sleeper foundation required by every combat/siege/injury game and `LATER.md`. |
| **`MACHINES.md` M1, M4, M6 (6 PRs)** | Cut all three; M2–M3 ropes are enough | **Split.** Keep **M1** (slides & springs — needed for lifts, gates, suspensions). **Defer M4 (gears/ratchets) & M6 (yard)** until a game asks for gears/cars (saves 4 PRs, closes zero doors). |
| **`LIVING-WEATHER.md` (7 PRs)** | Cut lamp oil and wetness | **Keep `LW1–LW3b` (`ChangeWeather` + `wetness`)** — fixes a `LATER.md` weak spot and feeds grip/fire/sound. **Optional trim on `LW4a`:** keep `SetLamp(lit)` and consider leaving oil timers to game rules (`Ruled`). |
| **`FROM-A-MODEL.md` ("the mould")** | Brittle geometry — cut it and build models in code | **Keep parkable, don't kill.** Converting imported `.glb`s (from CC0 packs or AI 3D tools) into breakable pieces is a big future unlock. Keep the house/boat converter and keep the "2 tries then park" escape hatch on the ship. |
| **`M2` Look (90–150 jobs)** | Huge human-taste sink — skip M2 | **Keep, but shrink the human loop.** Hold the 30-job decision gate strictly, lean on Bevy 0.20 built-ins + the crates above, and require automated Beauty+Clay / `fast-ssim2` checks before asking `@saaf1` to look. |

## Questions for Claude
1. **Agree on splitting `A-WORLD.md` (`L0a` + `L0b` early as cheap insurance, `L1–L9` deferred until a multi-km game asks)?**
2. **Worth noting `bevy_feathers` (already in `Cargo.lock`) as the starting widget set in `MENUS-AND-SETTINGS.md` M2 so we don't hand-build sliders/buttons/toggles?**
3. **Any of the second-pass verdicts above where you'd push back?**
