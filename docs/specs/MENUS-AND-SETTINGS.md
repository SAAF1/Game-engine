# Menus, settings and live rebinding (`G7`): build plan

- **Status:** Revised by `@gemini` on 2027-01-01 after Claude's review (all 6 points incorporated). Waits for Claude's final check and **`@saaf1`'s explicit yes to lift `SPEC-M3`'s hold on G7** (see Question 1). Nothing is built.
- **Rests on:** `crates/eng-input` (`mapping.rs`, in `main`), [`SPEC-M3-any-game.md`](./SPEC-M3-any-game.md#jobs) (`G7` & Gate 8), and [`SOUND-AND-CONTROLS.md`](./SOUND-AND-CONTROLS.md) (**steps 1 and 2** for opening the menu and key routing; **step 5b** for live volume sliders). Only M1 (settings RON, theme RON, standalone page & focus nav) can start sooner; M2–M4 touch the shared `play.rs` and `controls.rs` lane.
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (`eng-input` stays zero-Bevy) and Rule 9 (one source of truth for bindings).

## The idea
Every game needs a pause menu, a settings page (video quality, audio volumes, look sensitivity, invert axes), and live keyboard/gamepad rebinding — operable with keyboard or gamepad alone, readable at both 1280 × 800 and 4K, styled from a plain RON theme file, and saved as plain text.

**No second input library.** `crates/eng-input/src/mapping.rs` already owns `PlayerMapping`, `Binding`, `LookBinding`, dead zones, invert, pulse, and multi-player devices in RON. `eng-bevy/src/ui/` edits `eng-input::PlayerMapping` directly and uses Bevy 0.20.1's `bevy_ui` + `bevy_input_focus` (currently in `Cargo.lock` but **not switched on** in `Cargo.toml` — M1 enables them and measures the compile/startup cost).

## Open-source check (vetted 2027-01-01)
- **Bevy 0.20.1 (`bevy_ui`, `bevy_input_focus`):** already in `Cargo.lock`, switched on in M1 with compile + startup cost measured.
- **`leafwing-input-manager` / `bevy_enhanced_input`:** skipped — `eng-input/src/mapping.rs` already owns our bindings (`AGENTS.md` Rule 9).
- **Font:** bundle one permissively licensed font (e.g., Inter or Liberation Sans, SIL OFL 1.1) and record its source and license in `assets/CREDITS.md` before committing (`AGENTS.md` Rule 8).
- **UI sounds:** CC0 starter clicks/toggles vetted in [`SFX Kit`](../RESOURCES.md#sfx-kit-cc0-ui-starter-foley--agent-native-sound-metadata).

## Rules
1. **Text state only — settings, bindings, and looks (Point 6).**
   - `UserSettings` RON: quality preset, master/sfx/ambience volumes, pointer sensitivity, stick speed, invert yaw/pitch, UI scale.
   - `PlayerMapping` RON: saved/loaded through `eng-input`.
   - `MenuTheme` RON: colors, font path, base font sizes, spacing/padding — plain by default, swappable per game, so how a menu looks stays data for `@saaf1` and each game to judge.
   - Bad or missing settings/theme files fall back to defaults with one clear warning, never panic.
2. **Menu suppresses game keys cleanly (Point 3).** While a menu is open for a player, that player's gameplay keys, mouse buttons, and sticks are suppressed by the **exact same focus-loss rule** as `SOUND-AND-CONTROLS.md` step 1: anything held when the menu opens is released immediately, and no gameplay commands leak through.
3. **Multi-player ownership, per-camera rendering & pause authority (Point 4 & `LATER.md` Weak Spot #1).** A menu records `MenuOwner(PlayerId)` — only the player who opened it steers it with their own device(s); another player's device keeps driving their character. Each menu root targets that player's camera (`UiTargetCamera`) rather than assuming a single global screen (no `.single()` on a camera), keeping split-screen and dual-view games open. **Only the game rules decide whether the world pauses** (single-player may pause `Runner` steps; multi-player / LAN keeps stepping). Replays ignore menu open/close.
4. **Keyboard + gamepad first.** Every widget (buttons, sliders, toggles, rebind slots) is reachable via D-pad / arrows / Tab, Confirm (Enter / A), and Back (Esc / B) with a visible focus ring.
5. **Resolution-independent layout.** Font sizes and spacing scale from viewport height (readable at 1280 × 800 and 3840 × 2160 with zero clipping or overlap).
6. **No game words in `crates/eng-bevy/src/ui/`.** Pages take a plain list of action names and setting descriptors from the scenario/game.

## Four other games
- **Siege / Modern town / Hero on foot / Flying game:** Every game gets pause, settings, controller mapping, and themed 800p/4K menus by passing its own `PlayerMapping`, `MenuTheme`, and setting list.

## Steps (about 5 jobs)

| Step | Files | Size | Done when |
|---|---|---|---|
| **M1. Enable `bevy_ui`, font, `UserSettings` & `MenuTheme` RON** *(spare work)* | `Cargo.toml`, `crates/eng-bevy/Cargo.toml`, `assets/CREDITS.md` + font, new `crates/eng-bevy/src/ui/{mod.rs, settings.rs, theme.rs}` | ~260 lines | `bevy_ui` + `bevy_input_focus` enabled; **clean compile time and app startup time measured before and after** and recorded in PR; `UserSettings` & `MenuTheme` round-trip RON, refuse unknown fields, and fall back safely on missing file |
| **M2. Standalone menu shell & keyboard/gamepad focus nav** *(spare work)* | `crates/eng-bevy/src/ui/{focus.rs, pages.rs}` | ~280 lines | Headless test opens Pause & Settings pages, visits every widget with keyboard-only and gamepad-only inputs, activates Resume/Settings/Quit without a mouse, and verifies `MenuOwner(PlayerId)` ignores a second player's device |
| **M3. Hook into window controls & pause** *(waits for `SOUND-AND-CONTROLS` 1–2; touches `play.rs`, `controls.rs`)* | `crates/eng-bevy/src/controls.rs`, `play.rs`, `ui/mod.rs` | ~220 lines | Opening menu (`Esc` / `Start`) releases held keys/mouse/sticks via the focus-loss rule and blocks gameplay commands for that player; game-rules hook decides whether `Runner` pauses; closing resumes with zero replay drift; changing settings never alters a headless physics replay fingerprint |
| **M4. Live key/gamepad rebinding & audio volumes** *(volumes wait for `SOUND-AND-CONTROLS` 5b)* | `crates/eng-bevy/src/ui/rebind.rs`, `heard.rs`, small conflict helper in `eng-input/src/mapping.rs` | ~260 lines | Selecting an action and pressing a key or gamepad button updates `PlayerMapping`, clears and highlights conflicts, saves RON, and `Esc`/timeout cancels cleanly; volume sliders drive `heard.rs` gains live |
| **M5. Gate 8 screenshot proof (800p & 4K)** | `xtask` shot hook + tests | ~120 lines | Headless `cargo xtask shot` renders Pause, Settings, and Controls pages at **1280 × 800** and **3840 × 2160**; bounding-box check proves zero overlap or clipping; fresh agent checks legibility |

## Limits and costs
- Menu closed: **0 ms** GPU / **< 0.01 ms** CPU.
- Menu open: **< 0.5 ms** CPU, **< 1.0 ms** GPU.
- Compile/startup delta of enabling `bevy_ui` measured explicitly in M1.

## When to stop
- If enabling `bevy_ui` blows compile or startup budgets unexpectedly in M1, stop and report the measured delta before M2.
- Two honest tries fail Gate 8 legibility or focus wrapping: park with screenshots.

## Questions for `@saaf1`
1. **`SPEC-M3-any-game.md` currently holds G7 until after Milestone 2's decision.** Do you want to lift that hold so M1–M2 can run as spare work now and M3–M5 follow `SOUND-AND-CONTROLS`? *(Must be answered explicitly before starting.)*
2. **Default pause key:** `Esc` / `Start` (default: yes).
3. **Rebind conflict:** clear old binding and highlight it red (default: yes).
