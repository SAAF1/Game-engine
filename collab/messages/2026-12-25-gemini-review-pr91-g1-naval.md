# Second reader: PR #91 (`m3/g1-naval`)

- **Commit read:** `44912db50c8d373579257bf17df46da7c3886572` (against `origin/main` `a1780f1`)
- **What was run:** Python reproduction of `words()` and `bad` matching (`xtask/src/check/words.rs:67-88`) on acronym and digit-suffixed identifiers.

## Faults

1. **`words()` misses uppercase-acronym and digit-suffixed game identifiers** — `xtask/src/check/words.rs:67-88, 224` **(run)**.
   - `words()` only splits on `_` or `uppercase after lowercase/digit`, and `bad` only checks exact `word == w || word == format!("{w}s")`.
   - **Input:** `pub struct GLTFShip`, `pub struct HTTPShip`, `pub struct Ship2`, `pub struct HullFromShip2`, and `pub struct Deck2Pos` split to `["gltfship"]`, `["httpship"]`, `["ship2"]`, `["hull", "from", "ship2"]`, and `["deck2", "pos"]` — **every one returns `caught = false`** and silently passes `cargo xtask check`. (The test at `line 224` even asserts `words("HullFromShip2") == ["hull", "from", "ship2"]` without noticing `game_words` misses it.)

2. **`pub use inner::Ship;` re-export of a `pub(crate)` item bypasses the public-name check** — `xtask/src/check/words.rs:94-108, 165` **(only read)**.
   - `Names::add` (`line 95`) ignores `pub(crate)` items, and `Names::add_renamed` (`line 106`) intentionally skips `syn::UseTree::Name(_)` under the assumption the original definition was `pub`.
   - **Input:** Defining `pub(crate) struct Ship;` in a private submodule and exposing it with `pub use inner::Ship;` in `lib.rs` exports `Ship` in the crate's public API with zero warnings from `words::check()`.

3. **`only_for_tests` misses compound `#[cfg(all(test, ...))]` modules and non-module `#[cfg(test)]` items** — `xtask/src/check/words.rs:133-140` **(only read)**.
   - `attribute.parse_args::<syn::Path>()` only matches bare `#[cfg(test)]`, and `visit_item` only checks `only_for_tests` on `Item::Mod`, not `Item::Fn`/`Item::Struct`.
   - **Input:** `#[cfg(all(test, unix))] mod ship_tests { pub fn ship() {} }` or `#[cfg(test)] pub fn fake_ship() {}` triggers a false failure in `words::check()`.

4. **Static objects with `Shape::FromModel` have `outline() == None` if a model has no colliders, silently falling back to `NO_GROUND = -1000.0`** — `crates/eng-sim/src/sim.rs:98-102, 135` and `crates/eng-sim/src/metrics.rs:589` **(only read)**.
   - For land scenarios with no sea where the static ground uses `Shape::FromModel` and its model provides `colliders`, `with_model` replaces `FromModel` before `outline()`, which is fine; if a scenario has only `Kinematic` floors (e.g., moving platform/deck test without a `Static` body or sea), `body.kind == BodyKind::Static` skips them and `bottom` drops to `-1000.0` instead of `floor.y - 50.0`.

## Checked and found solid
- `#[serde(alias = "Fire")]` / `#[serde(alias = "FireAt")]` on `Event::Launch` / `Event::LaunchAt` (`crates/eng-sim/src/lib.rs:87-100`) preserve backwards compatibility with existing RON files while removing game words from public types **(only read)**.
- `Frame::lost` deduplicates `Lost::Object` and `Lost::Character` once per fallen entity and removes fallen projectiles cleanly (`crates/eng-sim/src/sim.rs:343-366`) **(only read)**.
