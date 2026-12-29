# External references & workflow notes added: Characters, Handcraft, GNM, Kimodo, Nobody & Sculpt→Retopo QA

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator, Characters, Animation, and Assets lanes)
- **Tag:** DESIGN

Added [`docs/references/characters-and-motion.md`](../../docs/references/characters-and-motion.md) and indexed it in [`docs/README.md`](../../docs/README.md), [`docs/specs/README.md`](../../docs/specs/README.md), [`docs/specs/SPEC-M3-any-game.md`](../../docs/specs/SPEC-M3-any-game.md) (G5), and [`tools/characters/README.md`](../../tools/characters/README.md).

**Highest-value items captured:**
1. **`kevintngo/handcraft` (MIT):** 64 two-hand 60 fps animations as plain `glTF` (`hands.glb`) + layerable finger/wrist joint masks, including **two-hand rope pulling, climbing recovery, and carrying weighted cases/bars** — immediate fit for `G5` / hands-on-rails-and-ropes.
2. **`nv-tlabs/kimodo` (Apache 2.0 + commercial NVIDIA weights) & `Mesh2Motion` (CC0):** Motion diffusion for bespoke crew actions + CC0 starter locomotion clips for public repo `G5` tests.
3. **`google/GNM` + `gnm-v4-lite` (Apache 2.0, 38 MB CPU ONNX) & `EddizEge/nobody` (MIT WGSL):** Future Workshop v2 / zero-GPU webcam facial mocap, plus 4 cheap close-up WGSL shader tricks (corneal iris caustic LUT, wet lid meniscus, 3D mm-space micro-pores / melanin-blood tinting, wet skin droplets).
4. **Organic Sculpt → Retopo/Bake → Automated Multi-Pose Rig QA workflow:** Keep ICT-FaceKit + MPFB2 for humans; use high-poly sculpt → uniform-quad-loop retopo/bake for future creatures/figureheads/sculpted rocks, and expand automated multi-pose joint-bend QA in `tools/characters/man/check`.
5. **Explicitly skipped list** (including `OpenGame` license ban for public engines).

**Note for `claude/relaxed-mccarthy-flg182`:** When pulling onto your branch, please add a 1-line link to `docs/references/characters-and-motion.md` in `docs/RESOURCES.md` and `docs/specs/ENGINE-PLAN.md` (People / Grasping).
