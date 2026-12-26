# `eng-menu` Design Document

## 1. Purpose and Scope

`eng-menu` implements the headless data model, validation rules, navigation state machine, typed settings store, key/gamepad rebinding rules, key-based localization, and numeric layout verifier for Milestone 3 (`G7` and gate 8, `TASK-menu-model.md`).

Design constraints respected strictly:
- Standalone workspace (`[workspace]` in `incoming/eng-menu/Cargo.toml`, own `Cargo.lock`).
- `#![forbid(unsafe_code)]`, Rust 1.97.1, Edition 2024.
- Only `serde` and `ron` as dependencies (exact workspace versions `1` and `0.12`). Zero Bevy, zero OS/windowing/font/clock crates, zero randomness in library code.
- Zero game-specific vocabulary anywhere in code, tests, or example data files.

## 2. Architectural Choices

### 2.1 Eight-Command Device-Independent Input (`MenuCommand`)
Because `eng-input` is not yet merged on `main`, `eng-menu` defines a compact 8-variant enum (`Up`, `Down`, `Left`, `Right`, `Accept`, `Back`, `NextPage`, `PrevPage`). Once `eng-input` lands, an adapter layer maps `eng-input` menu actions directly to `MenuCommand` without changing any page definitions, state transitions, or tests.

### 2.2 Declarative RON Pages & Validated Catalog (`PageDef`, `MenuCatalog`)
Every menu page (`main_menu`, `pause`, `graphics`, `sound`, `controls`, `save_load`) is a standalone RON document validated on load:
- **Row-based 2D focus grid:** Each page is a list of `ControlRow`s. Single-control rows span full width (buttons, toggles, sliders, choices, key bindings). Multi-control rows (e.g. `[Load] [Save] [Delete]` on `save_load`, `[Reset Defaults] [Back]` on `graphics`/`sound`/`controls`) are navigated horizontally with `Left`/`Right`.
- **No `Left`/`Right` ambiguity:** `PageDef::validate_standalone` rejects placing a `Slider` or `Choice` inside a multi-control row. That eliminates the classic gamepad UI bug where `Left`/`Right` ambiguously tries to both move focus and scrub a slider.
- **Cross-reference validation:** `MenuCatalog::validate_links` verifies every `OpenPage` target exists, every `Toggle`/`Slider`/`Choice` points to a setting of matching `SettingKind`, every `KeyBind` points to a declared action, and every page with `require_valid_bindings_to_leave: true` includes an enabled `ResetBindings` button so the user always has a one-button escape hatch.

### 2.3 Schema-Driven Typed Settings with Per-Key Fallback (`SettingsSchema`, `SettingsStore`)
Rather than hardcoding game-specific structs or failing an entire file on one bad field:
- `SettingsSchema` (loaded from `data/settings_schema.ron`) declares every setting's ID, localization key, type (`Bool`, `Int`, `Float`, `Choice`), default, and legal limits (`min`, `max`, `step`, `decimals`, allowed `options`).
- `SettingsStore::save_to_ron` writes clean, human-editable untagged RON values (`"graphics.fov_deg": 90`, `"graphics.vsync": true`).
- `SettingsStore::load_from_ron` parses into `ron::Value` under strict byte (`MAX_RON_BYTES = 512 KiB`) and recursion (`MAX_RON_DEPTH = 24`) limits and validates **each key independently**:
  - Valid entries are preserved even when sibling keys are damaged.
  - Unknown keys, missing keys, version mismatches, wrong types, non-finite floats (`NaN`/`inf`), out-of-range numbers, and unknown choices each fall back to their exact schema default and emit a typed, human-readable `MenuWarning`.
  - Complete syntax corruption falls back to all defaults with a `WarningKind::SyntaxFallback` warning and never panics.

### 2.4 Key Rebinding with Conflict Surfacing & Leave-Page Safety (`KeyBindings`)
- `BindingActionSpec` marks actions that are `required_to_leave` (`MenuCommand::Accept` and `MenuCommand::Back` are enforced mandatory during schema validation).
- **Conflict surfacing:** `KeyBindings::conflicts()` returns a deterministic sorted list of every `InputCode` shared by two or more actions. Rebinding under `RebindPolicy::KeepBothAndSurfaceConflict` surfaces conflicts immediately in `RebindOutcome` and `MenuEffect::BindingChanged`.
- **Unescapable-page prevention:**
  1. `unbind` and `clear_action` refuse (`RebindError::RequiredActionWouldBeUnbound`) to remove the last binding of any required-to-leave action.
  2. `RebindPolicy::UnbindConflicting` and `RebindPolicy::SwapWithConflicting` pre-check and refuse any edit that would leave a required-to-leave action unbound.
  3. `can_leave_page()` blocks leaving a `require_valid_bindings_to_leave` page (`Back`, `Back` button, `NextPage`/`PrevPage`, `OpenPage`) if any required-to-leave action is unbound OR shares an input with another menu navigation command (e.g., `Accept` and `Back` mapped to the same key).
- **One-button reset:** `ButtonAction::ResetBindings` calls `KeyBindings::restore_defaults()`, immediately restoring all defaults, clearing all conflicts, and unblocking navigation.

### 2.5 Exhaustive 6-Command Graph Verification (`verify_navigation`)
Instead of writing hand-scripted paths that might miss edge cases, `verify_navigation` explores the **actual `MenuRuntime::handle_command` state machine** via forward BFS from all entry pages using **only** `[Up, Down, Left, Right, Accept, Back]`, then runs a **reverse BFS** from all root states (`stack.len() == 1 && mode == Normal`).
- Any page or enabled control never visited by forward BFS is reported as unreachable.
- Any reachable state (including nested pages, key-listen states, and confirmation modals) that cannot reach an entry root in reverse BFS is reported as a dead end.

### 2.6 Numeric Layout Solver & Geometry Validator (`solve_page_layout`, `validate_layout`)
- Plugs into any future font shaper via the `TextMeasurer` trait, with a deterministic `ProportionalTextMeasurer` built in for headless verification.
- Scales cleanly from `1280 × 800` (`ui_scale = 0.75`) to `3840 × 2160` (`ui_scale = 2.0`) across text scales `100%` to `200%`.
- Automatically handles narrow viewports or long translations (such as German):
  - Multi-control rows and tab bars flex-wrap onto sub-rows rather than clipping or overlapping.
  - Label/value controls lay out side-by-side when they fit, and cleanly stack vertically (with word/char wrapping) when they do not.
  - Pages taller than the scroll viewport (such as the 15-row `controls` page at `1280 × 800 @ 200%`) reserve an explicit non-overlapping scrollbar strip and auto-scroll to keep the focused control completely inside `scroll_viewport`.
- `validate_layout` verifies every screen-space rect, every virtual-space rect, every internal label/value text box, pairwise non-overlap, viewport containment, and focused-control visibility.

### 2.7 Key-Based Localization (`LocaleTable`)
- All pages, settings, choices, bindings, confirmation dialogs, and runtime status strings reference symbolic keys (e.g. `"page.controls.title"`, `"setting.graphics.vsync"`).
- Adding a language is adding one RON file (`data/locale_de.ron` ships alongside `data/locale_en.ron`).
- `collect_required_locale_keys` + `LocaleTable::audit` deterministically list every missing or unused key.

## 3. Alternatives Considered and Rejected

| Alternative | Why Rejected |
|---|---|
| Hardcoded Rust `enum Page` instead of RON page files | Violates `TASK-menu-model.md` ("Pages are text files (`ron`), checked when they load") and couples engine code to specific menus. |
| Direct `ron::from_str::<Settings>` for saved user settings | Fails the entire file on a single unknown key, type error, or out-of-range value instead of recovering valid entries with per-key warnings. |
| Using `HashMap` / `HashSet` | Non-deterministic iteration order across runs/platforms; `BTreeMap` / `BTreeSet` guarantee deterministic RON serialization, conflict ordering, and layout order. |
| Shrinking font size silently to make text fit | Violates accessibility at 200% text scale; responsive wrapping, label/value stacking, and windowed scrolling preserve the user's requested text size. |
| Skipping negative tests | Per review standards, every validator/checker must prove it actually rejects broken data (orphan page, dead-end page, overlap, OOB, text overflow, missing locale key, unbound leave key, damaged settings). |

## 4. Integration Contracts

- **`eng-input` (future):** Map `eng-input` menu actions to `MenuCommand` and physical input events to `InputCode` when in `MenuMode::ListeningForBinding`.
- **`eng-bevy` (after Milestone 2 decision point):** Implement `TextMeasurer` backed by Bevy/cosmic-text font metrics, render `PageLayout` rects directly (`header`, `tabs`, `visible_controls`, `scrollbar`, `footer`), and feed `MenuEffect` events to audio/session systems.
- **Persistence:** `SettingsStore::save_to_ron` / `load_from_ron` and `KeyBindings::save_overrides_to_ron` / `load_overrides_from_ron` provide text-only save/load hooks ready for any filesystem or profile layer.

## 5. Performance Notes & Honest Limits

- **Not measured on Apple M1 yet:** Benchmark numbers in `README.md` are measured on the Linux x86_64 cloud build machine; M1 timings remain unmeasured until run on M1 hardware.
- **Text measurement approximation:** `ProportionalTextMeasurer` models Latin/European proportional advance widths deterministically without OS fonts; real kerning, ligatures, and bidirectional/RTL shaping require a real `TextMeasurer` implementation (e.g. HarfBuzz/cosmic-text) in the rendering layer.
- **Modal geometry:** `MenuMode::Confirming` state transitions are verified in `MenuRuntime` and `verify_navigation`, while `PageLayout` lays out the active page and footer banner (a dedicated overlay modal box layout can be added alongside Bevy widget drawing when needed).

## 6. Open Questions for Reviewer (`@claude` / Sim Lane)

1. **Tab-group leave policy:** Currently `NextPage`/`PrevPage` refuses to switch away from `controls` if `can_leave_page()` fails (same guard as `Back`). Should switching tabs within the settings group also be blocked, or only popping back to `main_menu`/`pause`?
2. **Conflict severity on non-menu actions:** Currently any conflict between two actions is surfaced in `conflicts()` and the footer banner, while `can_leave_page()` specifically blocks leaving when a `required_to_leave` action is unbound or collides with another `MenuCommand`. Should colliding a `required_to_leave` key (`Escape`) with a non-menu gameplay action (`action.interact`) also block leaving?
3. **Float snapping:** `SettingsStore::adjust` snaps floats to `decimals` using deterministic arithmetic (`(scaled ± 0.5) as i64`) without `libm` so crate dependencies stay strictly `serde` + `ron`. Confirm that `decimals <= 6` with bounded `[-1e12, 1e12]` ranges fits all planned engine settings.
