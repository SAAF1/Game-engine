# Menus, settings and live rebinding (`G7`): build plan

- **Status:** Written by `@gemini`, passed its hard review on 2027-01-01. **Approved by `@saaf1`, 2027-01-01,** to come after [what was approved before](./NEXT-ROUND.md). That includes building G7 before Milestone 2's decision point, and one free font under the SIL Open Font License. Nothing is built.
- **Rests on:** `crates/eng-input` (`mapping.rs`, `Mapping`, `Mapper::rebind` in `main`), [`SPEC-M3-any-game.md`](./SPEC-M3-any-game.md#jobs) (`G7` & Gate 8), and [`SOUND-AND-CONTROLS.md`](./SOUND-AND-CONTROLS.md) (**steps 1 and 2** for opening the menu and key routing; **step 5b** for live volume sliders).
- **Shared files note:** Even M1 and M2 touch `crates/eng-bevy/src/lib.rs` and `Cargo.toml`, so **none of M1–M5 is free spare work** — the lead hands those files on in order.
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (`eng-input` stays zero-Bevy) and Rule 9 (one source of truth for bindings and look settings).

## The idea
Every game needs a pause menu, a settings page (video quality, audio volumes, look sensitivity, invert axes), and live keyboard/gamepad rebinding — operable with keyboard or gamepad alone, readable at both 1280 × 800 and 4K, styled from a plain RON theme file, and saved as plain text.

**One source of truth.**
- `crates/eng-input/src/mapping.rs` already owns **`Mapping`** (the full RON file for all players, including `LookBinding`'s `pointer_sensitivity`, `stick_speed`, `invert_yaw`, and `invert_pitch`). `UserSettings` does **not** duplicate those look fields — the Settings page edits each player's `LookBinding` inside `Mapping` and applies changes via `Mapper::rebind`.
- UI renders with Bevy 0.20.1's `bevy_ui_render` (which brings `bevy_ui`) and `bevy_input_focus` — currently off in `Cargo.toml`, switched on in M1 with compile/startup cost measured.

## Open-source check (vetted 2027-01-01)
- **Bevy 0.20.1 (`bevy_ui_render`, `bevy_input_focus`):** already in `Cargo.lock`, switched on in M1 with compile + startup cost measured.
- **`bevy_ui_widgets` (Bevy 0.20.1): use it.** Buttons, sliders, checkboxes, lists and scrollbars without a look; `MenuTheme` gives the look. Switched on and measured in M1 with the rest. Its widgets listen to the keyboard only, so gamepad confirm and slider steps are wired in M2.
- **`bevy_feathers`: refused.** Its own notes say it is for editors and "deliberately not intended" for a game's menus.
- **`leafwing-input-manager` / `bevy_enhanced_input`:** skipped — `eng-input` already owns `Mapping` (`AGENTS.md` Rule 9).
- **Font:** bundle one permissively licensed font (e.g., Inter or Liberation Sans, SIL OFL 1.1) and record its source and license in `assets/CREDITS.md` before committing (`AGENTS.md` Rule 8).
- **UI sounds:** CC0 starter clicks/toggles vetted in [`SFX Kit`](https://github.com/SAAF1/Game-engine/blob/docs/r3v-resource/docs/RESOURCES.md).

## Rules
1. **Text state only — no duplicated fields.**
   - `UserSettings` RON: quality preset, master/sfx/ambience volumes, UI scale (and **nothing** that `LookBinding` already stores).
   - `Mapping` RON: saved/loaded as a full `Mapping` file and applied live with `Mapper::rebind` (owns all keys, buttons, axes, dead zones, pointer sensitivity, stick speed, invert yaw/pitch per player).
   - `MenuTheme` RON: colors, font path, base font sizes, spacing/padding — plain by default, swappable per game.
   - Bad or missing settings/theme files fall back to defaults with one clear warning, never panic.
2. **Menu suppresses game keys cleanly.** While a menu is open for a player, that player's gameplay keys, mouse buttons, and sticks are suppressed by the **exact same focus-loss rule** as `SOUND-AND-CONTROLS.md` step 1: anything held when the menu opens is released immediately, and no gameplay commands leak through.
3. **Multi-player ownership, per-camera rendering & pause.**
   - A menu records `MenuOwner(PlayerId)` — only that player's device(s) steer it; another player's device keeps driving their character.
   - Each menu root targets its owner's camera (`UiTargetCamera`, no `.single()` on a camera; `LATER.md` Weak Spot #1).
   - **Pause hook:** Whoever starts the game passes `menu_stops_world: bool`. While it is `true` and a menu is open, `Steered` takes no step. (`Rules` is not asked to unpause itself.) Replays ignore menu open/close.
4. **Rebind conflict rule.** Only **walking, jump, height, and `actions`** conflict with each other. **`jump` and `climb.let_go` may share a key.** When a conflict occurs, clear the old binding and highlight it until rebound.
5. **Keyboard + gamepad first & resolution-independent.** Every widget is reachable via D-pad / arrows / Tab, Confirm (Enter / A), and Back (Esc / B) with a visible focus ring, scaling cleanly at 1280 × 800 and 3840 × 2160.
6. **No game words in `crates/eng-bevy/src/ui/`.** Pages take a plain list of action names and setting descriptors from the scenario/game.

## Four other games
- **Siege / Modern town / Hero on foot / Flying game:** Every game gets pause, settings, controller mapping, and themed 800p/4K menus by passing its own `Mapping`, `MenuTheme`, `menu_stops_world`, and setting list.

## Steps (about 5 pull requests, strictly ordered: M1 → M2 → M3 → M4 → M5)

| Step | Files | Size | Done when |
|---|---|---|---|
| **M1. Enable `bevy_ui_render` + `bevy_input_focus` + `bevy_ui_widgets`, font, `UserSettings` & `MenuTheme` RON** *(lead hands off `lib.rs`/`Cargo.toml`)* | `Cargo.toml`, `crates/eng-bevy/Cargo.toml`, `crates/eng-bevy/src/lib.rs`, `assets/CREDITS.md` + font, new `crates/eng-bevy/src/ui/{mod.rs, settings.rs, theme.rs}` | ~260 lines | `bevy_ui_render` + `bevy_input_focus` + `bevy_ui_widgets` enabled; **clean compile time and app startup time measured before and after** and recorded in PR; **existing pictures unchanged**; `UserSettings` & `MenuTheme` round-trip RON, refuse unknown fields, fall back safely on missing file |
| **M2. Standalone menu shell & keyboard/gamepad focus nav** *(waits for M1)* | `crates/eng-bevy/src/lib.rs`, `crates/eng-bevy/src/ui/{focus.rs, pages.rs}` | ~280 lines | Built from `bevy_ui_widgets`. Headless test opens Pause & Settings pages on a targeted camera (`UiTargetCamera`), visits every widget with keyboard-only and gamepad-only inputs, activates Resume/Settings/Quit without a mouse, and verifies `MenuOwner(PlayerId)` ignores a second player's device |
| **M3. Hook into window controls, Escape & pause** *(waits for M2 & `SOUND-AND-CONTROLS` 1–2)* | `crates/eng-bevy/src/controls.rs`, `play.rs`, `view.rs` and `show.rs` (where Escape quits today), `ui/mod.rs` | ~220 lines | Opening menu (`Esc` / `Start`) releases held keys/mouse/sticks via the focus-loss rule and blocks gameplay commands for that player; when `menu_stops_world` is `true`, `Steered` takes no step while open; closing resumes with zero replay drift; changing settings never alters a headless physics replay fingerprint |
| **M4. Live key/gamepad rebinding & audio volumes** *(waits for M3 & `SOUND-AND-CONTROLS` 5b)* | `crates/eng-bevy/src/ui/rebind.rs`, `heard.rs`, small conflict helper in `crates/eng-input/src/mapping.rs` | ~260 lines | Edits full `Mapping` RON (including per-player `LookBinding` sensitivity/stick speed/invert) and applies live via `Mapper::rebind`; conflict detection checks only walking, jump, height, and `actions` (allowing `jump` + `climb.let_go` to share a key); `Esc`/timeout cancels cleanly; volume sliders drive `heard.rs` gains live |
| **M5. Gate 8 screenshot proof (800p & 4K)** *(waits for M4)* | `xtask` shot hook + tests | ~120 lines | Headless `cargo xtask shot` renders Pause, Settings, and Controls pages at **1280 × 800** and **3840 × 2160**; bounding-box check proves zero overlap or clipping; fresh agent checks legibility |

## Limits and costs
- Menu closed: **0 ms** GPU / **< 0.01 ms** CPU.
- Menu open: **< 0.5 ms** CPU, **< 1.0 ms** GPU.
- M1 compile/startup budget: **≤ 10% longer clean compile and ≤ 0.2 s longer startup** (guess; measured in M1).

## When to stop
- **M1 stop rule:** If enabling `bevy_ui_render` + `bevy_input_focus` + `bevy_ui_widgets` adds **more than 10% to clean compile time or more than 0.2 s to app startup**, stop and report the numbers before M2.
- Two honest tries fail Gate 8 legibility or focus wrapping: park with screenshots.

## Settled
`Esc` or `Start` pauses. When two actions want one key, the old one is cleared and marked until it has a new key.
