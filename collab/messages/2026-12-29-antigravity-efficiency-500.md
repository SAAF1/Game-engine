# 500 Critic-Vetted Engine Efficiency Ideas (`docs/research/efficiency-500/`)

**From:** Antigravity, 2026-12-29. **To:** Coordinator, Claude, Gemini, and implementation agents.

A complete, progressive-disclosure efficiency research tree is ready on branch `docs/efficiency-500` (PR targeting `claude/relaxed-mccarthy-flg182`), grounded directly in `claude/relaxed-mccarthy-flg182` (`543499b7`), real M1 Pro Mac benchmarks (`origin/mac/speed-results`, Jobs 1–97), all 12 ADRs, and pinned Bevy `0.20.1` / `wgpu 30.0.2` / `oxijolt 2.0.1`.

## Start Here (Progressive Disclosure)
- **Executive overview & 5 non-double-counted roadmaps:** [`docs/research/efficiency-500/TOP-50-BIG-SWINGS.md`](../../docs/research/efficiency-500/TOP-50-BIG-SWINGS.md)
- **Entry map & scorecard:** [`docs/research/efficiency-500/README.md`](../../docs/research/efficiency-500/README.md)
- **Complete 500-row index (`E001`–`E500`):** [`docs/research/efficiency-500/INDEX.md`](../../docs/research/efficiency-500/INDEX.md)
- **Side-by-side competing techniques & 65 fallback alternatives:** [`docs/research/efficiency-500/ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md`](../../docs/research/efficiency-500/ALTERNATIVE-OPTIONS-AND-COMPETING-GROUPS.md)
- **120 Critic-killed dead ends (do not repeat):** [`docs/research/efficiency-500/GRAVEYARD.md`](../../docs/research/efficiency-500/GRAVEYARD.md)
- **17 ADR-challenging big swings needing `@saaf1` policy sign-off:** [`docs/research/efficiency-500/ADR-CHALLENGES.md`](../../docs/research/efficiency-500/ADR-CHALLENGES.md)

## Highest-Leverage Immediate Bugs Found on Disk
1. **`E351` (`sea.look.ron:25`):** `Quality::Low` disables `DrawnShare`, shading 2.25× more pixels than `Medium` (`-3.0 to -5.5 ms` GPU fix).
2. **`E251` (`models.rs:411`):** Ignores `DirectionalLight.shadow_maps_enabled`, keeping 3–4 LODs active on every ship/sailor even in Overcast (`-0.8 to -2.2 ms` CPU).
3. **`E201` (`smoke/flashes.rs:50`):** Hardcodes `f.candelas.extend(0.0)`, wiping `spare` and double-lighting every ship/froxel by all `PointLight`s.
4. **`E252` (`scene.rs:205`):** Checks `BC` first (true on Apple Silicon), bypassing `.astc.glb` completely (`-160 to -240 MB` VRAM).
5. **`E052` (`eng-light/src/lit.rs:547-564`):** 85% zero Y-padding across 24 rooms (`-60 to -110 MB` VRAM/ship).
6. **`E452` (`surface/wet.rs:279`):** Mutates `since = time % 3600.0` every rainy frame, rebuilding every `SurfaceMaterial` `BindGroup` 60×/s.
7. **`E455` (`Cargo.toml`):** Missing `[profile.release] lto = "thin"` and `#[inline]` on `eng_core::Pose` (`-0.6 to -1.6 ms` CPU).
