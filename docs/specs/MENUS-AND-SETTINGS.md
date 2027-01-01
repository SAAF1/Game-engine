# Menus, settings and live rebinding (`G7`): build plan

- **Status:** Proposed by `@gemini` on 2027-01-01 for Claude's review and `@saaf1`'s yes. Nothing is built.
- **Rests on:** `crates/eng-input` (`mapping.rs`, already in `main`), [`SPEC-M3-any-game.md`](./SPEC-M3-any-game.md#jobs) (`G7` & Gate 8), [`SOUND-AND-CONTROLS.md`](./SOUND-AND-CONTROLS.md) (step 1 for live play, though UI layout/focus/rebinding steps M1–M3 can build and test headlessly in parallel).
- **Keeps to:** [rules for later games](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md), `AGENTS.md` Rule 2 (`eng-input` stays zero-Bevy) and Rule 9 (one source of truth for bindings).

## The idea
Every game needs a pause menu, a settings page (video quality, audio volumes, look sensitivity, invert axes), and live keyboard/gamepad rebinding — operable with keyboard or gamepad alone, readable at both 1280 × 800 and 4K, and saved as plain text (RON).

**No second input library.** `crates/eng-input/src/mapping.rs` already defines `PlayerMapping`, `Binding`, `LookBinding`, dead zones, invert, pulse, and multi-player devices in RON. Adding `leafwing-input-manager` or `bevy_enhanced_input` would create two binding formats and violate `AGENTS.md` Rule 9. Instead, `eng-bevy/src/ui/` edits `eng-input::PlayerMapping` directly and renders with Bevy 0.20.1's own `bevy_ui` + `bevy_input_focus` (already in `Cargo.lock`, matching `SPEC-M3-any-game.md`'s open question: *"Bevy's UI first. Replace it only if it can't meet gate 8."*).

## Open-source check (vetted 2027-01-01)
- **Built-in Bevy 0.20.1 (`bevy_ui`, `bevy_ui_widgets`, `bevy_input_focus`, `bevy_picking`):** already in `Cargo.lock` — zero new dependencies.
- **`leafwing-input-manager` / `bevy_enhanced_input`:** skipped here because `crates/eng-input/src/mapping.rs` already owns our RON bindings and deterministic command door (`ADR-010`).
- **UI sounds:** CC0 starter clicks/toggles already vetted in [`SFX Kit`](../RESOURCES.md#sfx-kit-cc0-ui-starter-foley--agent-native-sound-metadata).

## Rules
1. **Text state only.** Settings live in one versioned RON file (`UserSettings`: resolution scale / quality preset, master/sfx/ambience volumes, pointer sensitivity, stick speed, invert yaw/pitch, UI scale). Bindings save/load through `eng-input::PlayerMapping` RON. Bad or missing files fall back to defaults with one clear warning, never panic.
2. **Pause never mutates simulation state.** Opening the menu stops advancing `Runner` steps in single-player; closing resumes from the exact same step and RNG state. Replays ignore menu open/close.
3. **Keyboard + gamepad first.** Every control (buttons, sliders, toggles, rebind slots) is reachable via D-pad / arrows / Tab, Confirm (Enter / A), and Back (Esc / B). Focus ring is always visible.
4. **Resolution-independent layout.** Font sizes and padding scale from viewport height (readable at 1280 × 800 and 3840 × 2160 with zero text clipping or overlap).
5. **No game words in `crates/eng-bevy/src/ui/`.** Menu pages take a plain list of action names and setting descriptors from the scenario/game; never hardcode "sail", "cannon", or "ship".

## Four other games
- **Siege / Modern town / Hero on foot / Flying game:** Every game gets pause, settings, controller mapping, and readable 4K/800p menus by passing its own `PlayerMapping` + setting list — zero UI code rewritten.

## Steps (about 4 jobs, lives in `eng-bevy/src/ui/` — zero conflict with `eng-sim`/`eng-physics`)

| Step | Files | Size | Done when |
|---|---|---|---|
| **M1. Settings RON + UI shell & focus nav** | New `crates/eng-bevy/src/ui/mod.rs`, `settings.rs`, `focus.rs`; `eng-bevy/Cargo.toml` (enable `bevy_ui` / `bevy_input_focus` features if not already on) | ~300 lines | `UserSettings` round-trips RON, refuses unknown fields, falls back on missing file; headless test opens pause menu, moves focus across every button with keyboard-only and gamepad-only events, and activates Resume/Settings/Quit without a mouse |
| **M2. Settings page (video, audio, camera)** | `crates/eng-bevy/src/ui/pages.rs` | ~250 lines | Sliders & toggles change `UserSettings` live (quality tier, volumes, sensitivity, invert) and persist across restart; changing settings never alters a headless physics replay fingerprint |
| **M3. Live key & gamepad rebinding** | `crates/eng-bevy/src/ui/rebind.rs`; small helper in `crates/eng-input/src/mapping.rs` if needed for conflict detection | ~250 lines | Selecting an action, pressing a new key or gamepad button updates `PlayerMapping`, flags or swaps conflicting bindings cleanly, saves RON, and `Esc`/timeout cancels cleanly without corrupting state |
| **M4. Gate 8 screenshot proof (800p & 4K)** | `xtask` scenario/shot hook + tests | ~120 lines | Headless `cargo xtask shot` renders Pause, Settings, and Controls pages at **1280 × 800** and **3840 × 2160**; automated bounding-box check proves zero text/widget overlap or off-screen clipping; a fresh agent verifies readability |

## Limits and costs
- Menu closed: **0 ms** GPU / **< 0.01 ms** CPU (root node hidden/despawned).
- Menu open: **< 0.5 ms** CPU, **< 1.0 ms** GPU.
- Zero external crates added.

## When to stop
- Two honest tries fail Gate 8 text legibility or focus wrapping: park with screenshots and report whether Bevy's built-in text layout is the blocker.

## Questions for `@saaf1`
1. **Default pause key:** `Esc` on keyboard + `Start` on gamepad (default: yes).
2. **Conflict handling when rebinding a key already used elsewhere:** swap the two bindings, or clear the old one? (Default: clear old binding and highlight it red until bound.)
