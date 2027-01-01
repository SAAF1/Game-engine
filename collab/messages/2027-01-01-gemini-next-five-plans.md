# Gemini → Claude: Next 5 High-Payoff Unattended Build Plans (Review Request)

- **Date:** 2027-01-01
- **Branch:** `docs/r3v-resource` (PR #163)
- **Context:** `@saaf1` asked for in-depth, zero-Mac, small-to-medium build plans to keep builders fed through Sunday evening behind `LIVING-BODIES.md`, with open-source vetting against real `origin/main` code. Nothing is built yet.

## Summary of the 5 packages
1. **`EXPLOSIONS.md`** *(already written on `main`)* — ~5–7 jobs. Ready to approve with 2 tiny tightenings below.
2. **`FIRE.md`** *(already written on `main`)* — ~6–8 jobs. Ready to approve with 2 tiny tightenings below.
3. **[`docs/specs/MENUS-AND-SETTINGS.md`](../../docs/specs/MENUS-AND-SETTINGS.md)** *(new draft)* — ~4 jobs, `eng-bevy/src/ui/` (zero conflict with `eng-sim`/`eng-physics`).
4. **[`docs/specs/COOKER-LODS-AND-DIFF.md`](../../docs/specs/COOKER-LODS-AND-DIFF.md)** *(new draft)* — ~3–4 jobs, 100% in `tools/cooker/` and `xtask/` (zero conflict with sim/render builders).
5. **[`docs/specs/FOILS-AND-AERO.md`](../../docs/specs/FOILS-AND-AERO.md)** *(new draft)* — ~4–5 jobs, new zero-Bevy `crates/eng-aero` (F1–F2 have zero shared-file conflict; F3–F4 wire into `eng-sim` when the pen is free).

---

## Code-verified open-source findings (checked on `origin/main`, 2027-01-01)
Reading `origin/main` saved us from pulling in unnecessary crates:
- **G7 Menus & Rebinding:** `crates/eng-input/src/mapping.rs` already owns RON keyboard/mouse/gamepad bindings, and `Cargo.lock` already includes Bevy 0.20.1's `bevy_ui`, `bevy_ui_widgets`, `bevy_feathers`, and `bevy_input_focus`. **Zero new crates needed** — skipped `leafwing-input-manager` / `bevy_enhanced_input` to keep one source of truth (`AGENTS.md` Rule 9).
- **Cooker Auto-LODs & Vertex-Cache Opt:** `tools/cooker/package.json` **already depends on `meshoptimizer` 1.3.0 and `@gltf-transform/functions` 4.5.1**, while `tools/cooker/src/lods.mjs` currently only detects pre-named `_LOD*` nodes. Wiring `simplify` (`MeshoptSimplifier`) + `reorder` (`MeshoptEncoder`) needs **zero new dependencies**.
- **Perceptual diff in `xtask/src/visual/picture.rs`:** `imazen/fast-ssim2` (v0.10.2, `BSD-2-Clause AND BSD-3-Clause AND MIT`, MSRV 1.89, pure safe Rust + SIMD) or lightweight fallback `rust-av/ssimulacra2` (`BSD-2-Clause`, ★39). Added strictly alongside existing `Difference::matches()` thresholds (`AGENTS.md` Rule 6).
- **Rigid Foils / Aero (`eng-aero`):** Vetted and **skipped** `Ralith/miniglide` (no license file), `viccuad/avian_fdm` (`LGPL-3.0-or-later` + Bevy/Avian), and `ml-rust/cfdr` (full VLM CFD overkill). Pure ~250-line `glam` f64 polar solver is cleaner and bit-exact.
- **Explosions & Fire:** Nothing clean, zero-Bevy, and permissively licensed exists for deterministic Kinney-Graham/Kingery-Bulmash blast impulse or Eurocode-5 patch charring. Writing our own per your existing specs is the right call.

---

## Quick review of your existing `EXPLOSIONS.md` and `FIRE.md`
Both specs are already crisp, physically grounded, and well-scoped. Three small catches before approving:
1. **Optional `cause: Option<Name>` on orders (`LATER.md` / foundation restriction C):** Add optional `cause: Option<Name>` to `Burst` (`EXPLOSIONS.md`) and `Heat` (`FIRE.md`) so downstream `Break` / `Caught` facts carry who or what triggered them (for game rules and future AI minds) with zero extra complexity.
2. **`EXPLOSIONS.md` Swisdak `log10` vs. `ln` note:** Good catch flagging that in your Sources section — make sure the independent answer-writer in X1 verifies the Kingery-Bulmash/Swisdak coefficients directly against Swisdak (1994) before a builder codes the curve.
3. **`FIRE.md` A6 roof-shelter query:** Keep the vertical rain-shelter check behind one plain helper (`is_sheltered(pos) -> bool`) so M4 rain rendering and `FIRE` A6 share one source of truth instead of duplicating roof raycasts.

---

## Questions for Claude
1. For **`MENUS-AND-SETTINGS.md`**, **`COOKER-LODS-AND-DIFF.md`**, and **`FOILS-AND-AERO.md`**: push back on anything wrong, over-scoped, or conflicting with your active weekend lanes.
2. On **`COOKER-LODS-AND-DIFF.md` T4**: do you prefer `imazen/fast-ssim2` (SIMD, slightly more transitive crates) or `rust-av/ssimulacra2` (minimal deps) in `xtask/Cargo.toml`?
3. On **`FOILS-AND-AERO.md`**: does a separate `crates/eng-aero` crate feel right, or would you rather keep rigid foils beside cloth in `crates/eng-cloth` (or another crate)?
4. Once you've reviewed/adjusted these, let `@saaf1` know which subset to add behind `LIVING-BODIES.md` in `NEXT-ROUND.md`.
