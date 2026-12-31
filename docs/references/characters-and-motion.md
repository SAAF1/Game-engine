# External References & Workflow Notes: Characters, Animation, Hands & Organic Assets

- **Reviewed:** 2026-12-28 to 2026-12-29 by `@gemini` for `@saaf1`.
- **Status:** Vetted external references and workflow guidelines (commercial-safe licenses verified). Nothing here is adopted yet; each item enters through its task/spec or an ADR.
- **Applies to:** [`tools/characters/`](../../tools/characters/README.md) ([`ADR-008`](../decisions/ADR-008-character-workshop.md)), [`SPEC-M3` G5 Animation](../specs/SPEC-M3-any-game.md), `L12` close-up faces, M4/M5 crew & grasping, and future non-human organic assets (creatures, ship figureheads, sculpted rocks/trees).

---

## 1. Motion, Retargeting, Grasping & Automated Animation QA (for `G5` and M5 Crew)

**Recommended G5/M5 pipeline:** `Kimodo` (bespoke AI motion) + `Handcraft` (rope/climb/carry hand grips) + `Mesh2Motion` (CC0 starter cycles) → **`Neko Animator`** (headless MIT CLI to retarget onto our skeleton, pin feet/hands, splice/layer, run automated foot-slide/loop `check` + `picture` contact sheets, and export clean `.glb` clips into `tools/characters/`) + **`Karada Pose`** (CC0 biomechanical pose solver ported to Rust for runtime procedural reaching, picking up objects, rope/rail gripping, rolling-deck foot grounding, anatomical joint limits, and self-collision avoidance).

| Resource | License | What we like & why | When to use |
|---|---|---|---|
| **[Karada Pose](https://github.com/hanageruge/karada-pose)**<br>`model/` (`figure.js`, `limits.js`, `foot.js`, `grip.js`, `ground.js`), `docs/how-it-works.md`, `data/poses.json`, `data/hands.json` | **CC0 1.0** (code, 1,972 poses, hand shapes, MakeHuman woman + man bodies; provenance in `data/sources.json`) | **Runtime procedural IK & biomechanics reference + 1,972 CC0 poses.** Not a clip player — solves natural single poses from hand/foot targets: (1) **pose-dependent anatomical joint limits** (NASA-STD-3000 / CDC: e.g., hip stops earlier with straight knee, shoulder twist depends on elevation); (2) **automatic follow-through** of clavicle/scapula, spine, pelvis, and foot; (3) **limb/trunk self-collision separation**; (4) **foot-on-floor balance** and **hand grip shapes**; (5) **1,972 size-independent 17-joint quaternion poses** (matches `LATER.md`: movements belong to joints, not one man's size). Unlocks procedural interactions (picking up a musket/crate at any height, pulling a moving rope, bracing on a tilted deck) on top of locomotion clips; does *not* generate walk/fight timing by itself. Note: 17-joint core rig needs mapping to our 60-joint skeleton; shoulder creasing at extreme overhead angles is a known limit. | **`G5 Animation`** (runtime IK/constraints), **M5 crew interactions** (`LATER.md`: general object use), and **`tools/characters` `man.check`** multi-pose cloth/skin QA |
| **[Neko Animator](https://github.com/neko-legends/neko-animator)**<br>`bin/neko-animation.mjs`, `scripts/ninja-moves.mjs`, `--mcp` | **MIT** | **Headline headless AI animation workbench.** Runs headlessly in cloud Linux VMs over CLI/SSH/MCP, reads/writes our `.glb` directly without disturbing materials/textures, and bakes IK + foot/hand pins into standard bone keys. Killer features for autonomous AI hill-climbing: (1) **`check`** mathematically detects sliding/sinking feet (directly matching `SPEC-M3` Gate 6 ≤ 2 cm!), unreachable pins, frame pops, and broken loops; (2) **`picture`** renders multi-frame/multi-angle contact sheets; (3) **`import`** retargets Mixamo/Rigify/Unreal/VRM clips onto our skeleton while keeping standing feet planted and two-hand grips together; (4) timeline foot/hand pinning, prop gripping, `join`/`borrow`/hit-pause editing, gridded photo posing (`reference`/`pose_from`/`compare`), text-scriptable moves, and custom IK chains for **wings, tails & animal legs** (future *Flight* creature). | **Immediate for `G5 Animation` & Gate 6**, M5 crew, and future non-human rigs |
| **[Handcraft](https://github.com/kevintngo/handcraft)**<br>`library/hands.glb`, `library/bindings.json`, `blender/Interactions.blend` | **MIT** | **64 two-hand animations at 60 fps** as plain `glTF` + Blender + layerable finger/wrist joint masks. Designed to layer finger/wrist grips on top of our own arm IK reach, and specifically includes **two-hand rope pulling (`HC_AdvanceLine_r`), climbing recovery, and carrying weighted cases/bars** with finger-tightening before lift and wrist yield under load. | **Soon — `G5 Animation`** & hands-on-rails/ropes/crates (`ENGINE-PLAN`: grasping & carrying) |
| **[Kimodo](https://github.com/nv-tlabs/kimodo)**<br>Checkpoints: `nvidia/Kimodo-SOMA-RP` / `SEED` | **Apache 2.0** (code) + **NVIDIA Open Model License** (commercial-friendly weights) | Kinematic motion diffusion model generating 3D skeletal body motion from text + pose/waypoint/path constraints. Needs a GPU (run via Colab / HF Space, like Marigold in ADR-008) and retargeting onto our MPFB2 skeleton (e.g., via `Neko Animator`). Strongest option for bespoke sailing/climbing/combat clips that stock packs lack. | **`G5` / Milestone 5** crew actions |
| **[Mesh2Motion](https://github.com/Mesh2Motion/mesh2motion-app)** | **MIT** (code) + **CC0** (rigs & animations) | 40+ basic locomotion GLB cycles under **CC0** (safe to commit even into public `SAAF1/Game-engine`). Author notes animations are indie-grade, so not final AAA quality—but ideal zero-risk CC0 starter clips to build and test `G5` blending & foot-lock IK before upgrading. Ignore its auto-rigger (we already have MPFB2 weights). | **`G5 Animation`** starter test clips |

---

## 2. Close-Up Faces, Facial Mocap & Character Shaders (Post-M2 / Workshop v2)

| Resource | License | What we like & why | When to use |
|---|---|---|---|
| **[Google GNM Head v4](https://github.com/google/GNM)** + **[`gnm-v4-lite`](https://huggingface.co/sayakaaiart/gnm-v4-lite)** | **Apache 2.0** (code + weights) | **GNM Head v4** (Dec 2026): 53.8 MB parametric head from ~5,000 light-stage scans (17,821 verts including **eyeball interiors, teeth, gums, and a 32-component tongue**; 253 identity + 383 expression shapes; official mapper to **68 OpenXR blendshapes**; geometry-only, no skin/pores). **`gnm-v4-lite`**: 38 MB CPU ONNX (~34 ms/frame, no GPU) turning webcam video into head pose, eye gaze, and expression curves (note: strong expressions come out damped). **Do NOT replace ICT-FaceKit during M2**; save `gnm-v4-lite` for zero-GPU webcam facial mocap / expression QC, and full `GNM Head v4` for a future "Workshop v2" talking close-up upgrade. | **Post-M2 / M5** talking close-ups & CPU facial mocap |
| **[Nobody](https://github.com/EddizEge/nobody)**<br>`src/goz/kostik.ts`, `kapak.wgsl`, `src/cizici/renk.ts`, `src/hucre/kubbe.wgsl`, `src/su/deri.wgsl` | **MIT** (WGSL + TS) | **Do NOT adopt its runtime** (165k verts, 51k FEM tets, 197k hairs = entire desktop GPU for one head). **Do cherry-pick 4 cheap WGSL shader tricks** for [`crates/eng-bevy/src/character/`](../../crates/eng-bevy/src/character/): (1) tiny **corneal iris caustic LUT** (`kostik.ts`), (2) **wet eyelid meniscus & pupil brightness response** (`kapak.wgsl`), (3) **stretch-free 3D millimetre-space skin micro-relief** (`kubbe.wgsl`) + **melanin/blood tinting** (`renk.ts`) for crew skin variety without blowing texture memory, and (4) **wet skin film & running drops** (`src/su/deri.wgsl`) for M4 rain/spray. | **Post-M2** close-up faces ("5 close people" goal) & **M4** wet skin |

---

## 3. Character & Organic Asset QA Workflows

### A. Multi-View Skin/Hair Voting & Disagreement Diagnostics (`tools/characters/skin.py`, `hair.py`)
From `@Michaelzsguo`'s multi-view hairline study (2026-12-29) — pure geometry/camera math, zero external dependency:
- Project each bald 3D scalp/face vertex into **every available reference photo** and vote *skin* vs. *hair*.
- **Automatic hairline extraction:** The 3D red/green (skin/hair) vote boundary on the scalp gives the true hairline/beard boundary automatically instead of hand-tuning `[sideways, up]` coordinates.
- **Disagreement heatmap (the killer diagnostic):** Flag vertices where photos **disagree** (one angle votes skin, another votes hair). A cluster of disagreeing vertices immediately exposes **~1 cm camera/pose misalignment between views or missing hair coverage behind ears** before skin delighting or strand grooming bakes the error in.

### B. Organic & Sculptural Asset Workflow (High-Poly Sculpt → Retopo/Bake → Pose-Sweep Rig QA)
Distilled from production 3D character workflow notes (`@Southclaws`, 2026-12-29) and adapted to our headless Blender (`bpy`) pipeline:

- **For humans — keep our current shortcut:** Do **not** sculpt humans from scratch. `ICT-FaceKit` + `MPFB2` (`ADR-008`) already give us scan-grade facial anatomy and animation-ready quad edge loops.
- **Where the Sculpt → Retopo → Bake workflow *does* apply to us:**
  1. **Non-human organic / hero sculptural assets:** Creatures (e.g. `ENGINE-PLAN`'s future *Flight* customer), carved ship figureheads and stern ornaments, gnarled trees, coastal rock arches/cliffs (M6), and detailed organic props (barrels, chests, lanterns). **Headless tool to try alongside `bpy`:** [openSculpt](../RESOURCES.md#opensculpt-headless-digital-sculpting-for-organic-props-and-creatures) (GPL-3.0 offline authoring CLI/MCP like Blender — text `steps.json`, separable closed parts, fast quad retopo, UVs, and GLB export).
  2. **The 3-stage rule for agents authoring organic assets in headless Blender (`bpy`):**
     - **Stage 1 — High-poly sculpt first:** Establish silhouette, anatomy, and large/medium/fine form on a dense subdivided/multires mesh (hundreds of thousands to millions of polygons) without fighting low-poly topology. It is far easier for both humans and agents to refine real geometry than to hand-paint normal/displacement maps.
     - **Stage 2 — Retopo + bake:** Project onto a clean low-poly LOD mesh sized to camera distance, baking **normal, AO, curvature, and height maps** from the high-poly sculpt. **Critical for anything animated:** explicitly enforce uniform, deforming **quad edge-loops around every joint** (elbows, knees, neck, wings, jaw) before baking so skinning doesn't collapse, pinch, or cast broken shadows.
     - **Stage 3 — Automated multi-pose skin-weight & seam QA:** During rigging and garment fitting, automatically sweep the rig across dozens of extreme test poses (deep bends, twists, reaches, crouching, ladder climbs, two-hand rope pulls) and check for volume collapse, self-intersection/skin poke-through, flipped normals, and seam splits—iterating weights automatically before human visual review. (Directly extends `python -m man.check` in [`tools/characters/README.md`](../../tools/characters/README.md#checks).)

---

## 4. Explicitly Skipped / Not Used (so agents don't re-evaluate or pull them in)

| Resource | Why skipped |
|---|---|
| **[OpenGame Game Character Database](https://github.com/opengamehq/game-character-database)** | **License blocks redistribution in game engines, templates, and starter kits** — strictly forbidden in public `SAAF1/Game-engine`. (Allowed only inside a private finished game repo if ever wanted for stock Mixamo GLB clips.) |
| **`directed-games/charbaby`** | Overlaps our CPU `tools/characters/` (MPFB2 + Blender + Marigold), requires 24 GB NVIDIA CUDA, Windows-first WIP, unreviewed. |
| **`azakhary/humanoit`**, **`ahujasid/mcp-for-blender`** | Interactive GUI workflows; conflict with our headless text-recipe pipeline (`AGENTS.md`). |
| **`vibegameengine/mesh-2-hair`** | Extracts strands from fused AI sculpt blobs (Tripo/Meshy); we grow strands directly on clean head meshes (`hair.py`). |
| **`Arminando/GameRig`** | GPLv2 Blender Rigify add-on; unnecessary with MPFB2 / custom game skeletons. |
| **Spectral / Wavelength Path Tracing (Manuka-style)** | Offline VFX technique (prismatic dispersion); real-time engines pre-integrate spectral physics into tiny RGB LUTs (sky, water, skin). |
