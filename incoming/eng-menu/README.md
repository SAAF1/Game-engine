# `eng-menu`

Headless, data-driven menu pages, typed settings with limits, key/gamepad rebinding, key-based localization, and numeric layout verification — with zero renderer, zero Bevy, zero `unsafe`, and zero game words.

## Purpose

Implements **Lane 14 (`TASK-menu-model.md`, Milestone 3 G7 & gate 8)**: all menu pages, controls, settings, key bindings, and translations are validated RON text files driven exclusively by eight device-independent commands so every page works with keyboard or gamepad alone.

## Units & Axes

- **2D UI geometry (`layout.rs`):** top-left origin `(0, 0)` in pixels (`f64`), `+X` right, `+Y` down.
- **Text scale:** dimensionless multiplier (`1.0` = 100%, `2.0` = 200%).
- **Settings:** typed values (`Bool`, `Int`, `Float`, `Choice`) with explicit finite bounds (`min`, `max`, `step`) declared in `data/settings_schema.ron`.

## Public API

- **Commands:** `MenuCommand` (`Up`, `Down`, `Left`, `Right`, `Accept`, `Back`, `NextPage`, `PrevPage`).
- **Pages & Catalog:** `PageDef`, `ControlRow`, `ControlDef`, `ControlKind`, `ButtonAction`, `MenuCatalog`.
- **Settings:** `SettingsSchema`, `SettingSpec`, `SettingKind`, `SettingValue`, `SettingsStore` (`load_from_ron` recovers valid keys and falls back per damaged/unknown key with `MenuWarning`s; `save_to_ron` writes deterministic RON).
- **Bindings:** `InputCode`, `BindingActionSpec`, `KeyBindings`, `RebindPolicy`, `BindingConflict`, `LeaveBlocker`, `RebindError` (conflict surfacing, required-to-leave protection, one-button `restore_defaults()`).
- **Localization:** `LocaleTable`, `LocaleAudit`, `collect_required_locale_keys` (second language is a single RON file: `data/locale_de.ron` alongside `data/locale_en.ron`).
- **Layout:** `Viewport`, `Rect`, `TextMeasurer`, `ProportionalTextMeasurer`, `LayoutStyle`, `PageLayout`, `LayoutViolation`, `solve_page_layout`, `validate_layout`.
- **Runtime & Verification:** `MenuRuntime`, `MenuMode`, `MenuEffect`, `SaveSlotStore`, `verify_navigation`, `NavigationReport`.

## Example Data (`data/`)

- Pages: `data/pages/{main_menu,pause,graphics,sound,controls,save_load}.ron`
- Settings: `data/settings_schema.ron`, `data/settings_default.ron`
- Bindings: `data/bindings.ron`
- Locales: `data/locale_en.ron`, `data/locale_de.ron`

## Demo & Verification Commands

Run inside `incoming/eng-menu/`:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release --example demo
```

## Gate Verification Table

| Gate | Check | Measured Result | Negative Test Proof |
|---|---|---|---|
| 1 | 6-command exhaustive walk (`Up`, `Down`, `Left`, `Right`, `Accept`, `Back`) across all 6 example pages | **6/6 pages, 56/56 controls reached, 147 states explored, 0 dead ends** | Orphan page (`unreachable_pages`) and `allow_back: false` trap page (`dead_end_pages`) fail verification |
| 2 | Rebinding conflicts, required-to-leave guard (`Accept`/`Back`), one-button reset | **Conflicts surfaced; leaving `controls` blocked on required conflict; `Restore Defaults` unlocks leave** | Unbinding/clearing/stealing last `menu.back`/`menu.accept` key rejected with `RequiredActionWouldBeUnbound` |
| 3 | Numeric layout at `1280×800` & `3840×2160`, text scales `100%`–`200%` (EN & DE, sweeping every control focus) | **1,344 focused page layouts verified (120 top-level combos in demo), 0 overlaps, 0 out-of-bounds, 0 text overflows** | Injected overlap, out-of-bounds, text overflow, and `64×48` tiny viewport all fail `validate_layout` |
| 4 | Key-based localization & missing-key audit | **82/82 required keys present in `locale_en.ron` and `locale_de.ron` (`0` missing, `0` unused)** | Removing 3 keys from `de` lists exact sorted 3 missing keys; empty locale fields rejected |
| 5 | Damaged RON resilience | **10,000 deterministic random mutations across all 11 RON files: 0 panics**; oversized (`>512 KiB`) & 400-deep nested inputs rejected safely | Damaged settings/overrides fall back per key to schema defaults with explicit typed `MenuWarning`s |

## Measured Release Cost

Measured with `cargo run --release --example demo` on the Linux x86_64 cloud machine (**NOT measured on Apple M1**):

- `MenuRuntime::handle_command`: **6.91 us / command** (10,000-command loop)
- `MenuRuntime::layout_current_page` (`1280×800 @ 150%`, German): **3.88 us / solve** (1,000-solve loop)
- Full 120-combination `solve_page_layout` + `validate_layout` sweep: **15.59 ms total** (**129.92 us / layout**)
- Full 6-command exhaustive state-graph walk (`verify_navigation`, 147 states): **126.4 ms**

## Honest Limits

- **Apple M1 not measured:** All timings above are from a shared Linux x86_64 build VM; M1 hardware timings remain unmeasured.
- **No renderer / OS font shaping yet:** `ProportionalTextMeasurer` provides deterministic Latin/European character width tables for headless testing. Real glyph kerning, ligatures, and RTL/complex script shaping require plugging a real font shaper into `TextMeasurer` when Bevy rendering is added after Milestone 2's decision point.
- **Confirmation modal layout:** `MenuMode::Confirming` navigation and escape behavior are modeled and exhaustively walked in `MenuRuntime`, while `PageLayout` computes the underlying page + footer layout; overlay dialog box coordinates will be added with widget rendering.
- **Dependencies:** Strictly `serde = "1"` and `ron = "0.12"` (matching the root workspace); no `eng-input` dependency until `eng-input` merges to `main`.
