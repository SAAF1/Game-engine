# External references & workflow notes added: Neko Animator, Handcraft, Kimodo, Mesh2Motion, GNM, Nobody, Hairline Vote QA & SuperReal VLM Judge

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator, Characters, Animation, Assets, and Judging lanes)
- **Tag:** DESIGN

Added [`docs/references/characters-and-motion.md`](../../docs/references/characters-and-motion.md) and indexed it in [`docs/README.md`](../../docs/README.md), [`docs/specs/README.md`](../../docs/specs/README.md), [`docs/specs/SPEC-M3-any-game.md`](../../docs/specs/SPEC-M3-any-game.md) (G5 & Gate 6), [`tools/characters/README.md`](../../tools/characters/README.md), [`collab/tasks/TASK-anim-graph.md`](../tasks/TASK-anim-graph.md), and [`collab/tasks/TASK-picture-judge.md`](../tasks/TASK-picture-judge.md).

**Highest-value items captured:**
1. **`neko-legends/neko-animator` (MIT) — Headline G5/M5 animation tool:** Headless CLI/MCP (`bin/neko-animation.mjs`), reads/writes `.glb`, cross-skeleton `import` retargeting, timeline foot/hand pinning, prop gripping, custom IK for wings/tails, and built-in automated QA (`check` for sliding/sinking feet & loop seams matching Gate 6, `picture` contact sheets).
2. **`kevintngo/handcraft` (MIT):** 64 two-hand 60 fps animations as plain `glTF` (`hands.glb`) + layerable finger/wrist joint masks, including **two-hand rope pulling, climbing recovery, and carrying weighted cases/bars**.
3. **`nv-tlabs/kimodo` (Apache 2.0 + commercial NVIDIA weights) & `Mesh2Motion` (CC0):** Motion diffusion for bespoke crew actions + CC0 starter locomotion clips for public repo `G5` tests.
4. **`google/GNM` + `gnm-v4-lite` (Apache 2.0, 38 MB CPU ONNX), `EddizEge/nobody` (MIT WGSL), & `azakhary/humanoit` (MIT/Apache-2.0 code pointers ONLY):** Future Workshop v2 / zero-GPU webcam facial mocap, 4 cheap close-up WGSL shader tricks, plus MIT/Apache-2.0 garment refit/conform (`src/clothing/`, `src/conform/`), hair curl/bake/contact (`src/hair-studio/`, `groomlab`, `any-hair`), and Separable SSS/skin micro-detail references (**strictly never download `humanoit`'s UE/MetaHuman/SAFE-Hair asset packs**).
5. **Character & organic QA workflows:** Multi-view skin/hair voting + **disagreement heatmap** (`@Michaelzsguo` — catches ~1 cm camera misalignment & missed ear/hairline holes in `skin.py`/`hair.py`), plus High-Poly Sculpt → uniform-quad-loop Retopo/Bake → multi-pose rig QA (`@Southclaws`) for non-human organic assets.
6. **Automated VLM Realism Judge (`apogeeio/SuperReal`, MIT `logprob_judge.py`):** Linked in [`TASK-picture-judge.md`](../tasks/TASK-picture-judge.md) — continuous `0–100` log-prob softmax (`SD < 1.0`) + AB/BA swapped pairs + off-angle checks.
7. **Explicitly skipped list** (including `OpenGame` license ban for public engines and `humanoit` editor/downloadable assets).

**Note for `claude/relaxed-mccarthy-flg182`:** When pulling onto your branch, please add a 1-line link to `docs/references/characters-and-motion.md` in `docs/RESOURCES.md` and `docs/specs/ENGINE-PLAN.md` (People / Grasping).
