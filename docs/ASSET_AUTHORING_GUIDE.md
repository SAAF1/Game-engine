# Offline 3D Asset Authoring Guide (Recommendations for Review)

- **Status:** Proposed reference guide for `@claude` (Opus) and `@saaf1` — does not modify active specs or pipelines.
- **Purpose:** Recommend practical, battle-tested ways to create and source 3D meshes, materials, rigs, and props **offline** so agents and humans don't recreate the wheel, while staying strictly compatible with our real-time M1–RTX budgets, GPU-less Linux cloud VMs, and public-repo provenance rules.
- **Canonical pipeline docs (link, don't duplicate):**
  - Asset staging & size hygiene: [`assets/README.md`](../assets/README.md)
  - Provenance & license log: [`assets/CREDITS.md`](../assets/CREDITS.md)
  - Asset normalization & Bevy load verification: [`tools/cooker/README.md`](../tools/cooker/README.md)
  - Procedural public character builder: [`tools/characters/README.md`](../tools/characters/README.md)
  - Visual budgets (384 MB M1 texture cap, Beautiful 30 fps / Smooth 60 fps): [`docs/specs/LOOK-PLAN.md`](./specs/LOOK-PLAN.md)

---

## Core Rule: Offline Authoring vs. Real-Time Engine

Every tool listed here is strictly an **offline asset producer** sitting upstream of `assets/raw/` → `tools/cooker` → `assets/cooked/`. None of them enter Rust runtime crates (`crates/*`) or replace Bevy/Jolt.

```text
  [CC0 Libraries / Headless Blender / Sculta / GPU Image-to-3D]
                              │
                              ▼  (add row to assets/CREDITS.md FIRST!)
                        assets/raw/
                              │
                              ▼  tools/cooker (decode meshopt/quantization,
                              │  LODs, KTX2/WebP, CoACD convex hulls, load-check)
                       assets/cooked/
                              │
                              ▼  eng-assets -> eng-bevy (M1 384 MB budget / RTX 4090)
```

---

## Recommended Workflows by Asset Type

### 1. Scanned PBR Materials & HDRIs (Start Here — Don't Paint From Scratch)
- **Primary sources (already adopted in `assets/CREDITS.md` & `LOOK-PLAN.md`):**
  - **Poly Haven** (CC0 — wood planks, painted timber, rust, bronze, linen, rope, stone, HDRIs)
  - **ambientCG** (CC0 — terrain ground, rock, sand, bark, wet plaster, brick)
- **M1-safe material discipline (`384 MB` total texture cap):**
  - **Do NOT** ship unique `4K–8K` texture sets or heavy micro-displacement meshes per prop.
  - **DO** build a shared palette of **1K–2K** compressed WebP/KTX2 material sets (cooked via `tools/cooker/cook-surfaces.mjs`), and break up tiling/plasticity in real-time shaders with cheap **world-space grime/moss/edge-wear blend masks**, **Lekner-Dorf wet darkening** (`eng-optics`), and **procedural rain puddle ripples** (`< 0.1 ms` normal-map rings driven by `eng-env::Weather::rain_mm_h`).

### 2. Organic, Rigged, UV-Mapped & Multi-Part Destructible Assets (Ships, Buildings, Props, Foliage)
- **Primary tool (already used in `tools/characters`):** **Headless Blender CLI** (`blender -b -P script.py --python-exit-code 1`), which runs on GPU-less Linux VMs with zero GUI or MCP window required.
- **Recommended agent skill upgrade — `EL4CTEO/blender-skills`:**
  - Provides structured agent skills covering modeling, UV unwrapping, PBR material setup, normal/AO/curvature baking, rigging, animation, **`blender-game-optimization`** (LOD chains, triangle budgets, texture packing), GLB export, and automated QA.
  - Fits our existing headless Blender workflow directly and stops agents from guessing brittle `bpy` APIs when building complex assets (e.g., separate hull planks/frames for Milestone 5 fracture, modular stone buildings, or baked LODs).
  - **Verified caveat:** `EL4CTEO/blender-skills` is verified on **Blender 5.2 LTS / 5.3**. Before installing or copying recipes, verify the exact Blender version installed on our Linux VMs (`tools/characters/setup.sh`) so we don't hit 4.x vs. 5.x `bpy` API drift.

### 3. Precision Hard-Surface & Mechanical Props on GPU-Less Linux VMs
- **Optional companion tool to evaluate — `wrong-nebula/sculta` (formerly `wrong-nebula/forma`):**
  - ~1.2–1.7 MB pure-Rust headless B-rep / polyhedral modeling engine (renamed from `forma` to `sculta` in Dec 2026; `wrong-nebula/forma` redirects here) with a zero-GPU software preview renderer and GLB export.
  - **Where it shines:** Fast, deterministic, watertight hard-surface geometry authored by agents on GPU-less Linux VMs — pulley blocks, capstans, iron brackets, hinges, lantern cages, helm wheels, stanchions, railings, modular architectural trim — with startup & iteration times orders of magnitude faster than booting Blender per edit.
  - **Verified caveats & license guardrails (do not over-apply):**
    - **License is `GPL-3.0-or-later`:** Safe to run strictly as an **offline CLI tool** whose exported `.glb` files are not GPL-tainted; **NEVER** link its Rust crates into our engine workspace.
    - **Supply-chain safety:** Do **not** run unpinned `npx -y forma-3d` (stale pre-rename package) or unpinned `npx` commands from social posts; if piloted, build from a **pinned git commit** of `wrong-nebula/sculta` and pass `--root <dir>` when using MCP.
    - Sculta is a **hard-surface CAD/geometry generator**, not a "Blender alternative" for characters, organic sculpting, rigging, skinning, or artist-grade UV/normal baking.
    - Recommended pattern: generate clean watertight base geometry in Sculta → pass through headless Blender (UV unwrap, assign shared Poly Haven materials, generate LODs) → `tools/cooker`.
    - Run a single 1-prop pilot (e.g., a brass lantern or pulley block) and measure round-trip quality before standardizing on it.

### 4. Hero Props & Concept-to-3D Starters (Figureheads, Statues, Rocks, Ornate Props)
- **Tools:** **`TRELLIS.2`** (already listed in `assets/README.md`) or **`Tencent-Hunyuan/Hunyuan3D-2.1`** (image-to-3D with PBR textures).
- **Verified caveats (mandatory gates):**
  - **GPU required:** Needs `>= 8 GB` CUDA VRAM (or Apple Silicon MPS port) — cannot run on GPU-less cloud VMs; must be run offline on `@saaf1`'s RTX desktop or a dedicated GPU box.
  - **Retopology & cooking mandatory:** Raw AI-generated meshes are dense triangle soup with messy UVs. Every output MUST be decimated/retopologized, UV-baked into clean LOD0/1/2 chains in Blender, and cooked through `tools/cooker` before entering `assets/cooked/`.
  - **License check before committing to this public repo:** `Hunyuan3D-2.1` uses the **Tencent Hunyuan Community / Non-Commercial License** (unlike CC0/MIT). Because `SAAF1/Game-engine` is a **public** repository, verify redistribution rights and log exact terms in `assets/CREDITS.md` before committing any generated file (or keep generated assets strictly in a private game repo).

### 5. Characters, Realistic Skin/Beards & Natural Motion
- **Keep our existing core pipeline (don't rebuild from scratch):**
  - Rigged human meshes: `tools/characters` (ICT-FaceKit MIT + MPFB2 CC0 + MediaPipe Apache 2.0 + headless Blender) + Gemini multi-angle skin/eye/hair/beard paint-back pipeline (`collab/gemini/`, PR #46 & PR #49).
  - Natural base motion clips: NVIDIA **Kimodo** `.npz` clips (already supported in `assets/README.md`), driven through `eng-ik` (2-bone IK + moving-deck foot-locking) and `eng-biomech` (torque-limited active ragdoll & weight leverage).
- **Anti-plastic skin & anti-painted-beard asset discipline (for `TASK-C1` / `TASK-C2`, pending `@claude` agreement):**
  - **Skin micro-normals:** Do **not** rely on Sobel-differentiating albedo darkness (`man/skin.py::relief()`) as the sole pore normal map — freckles, redness, and residual shadows turn into fake carved pits while specular pores disappear. Use **4-light photometric stereo (`G03`, PR #49)** plus a clean tileable micro-pore detail normal map, paired in `TASK-C2` with **Penner (2011) Pre-Integrated Skin SSS** (`~0.1 ms` on M1), red back-scatter driven by the `orm.b` thinness channel `man/build.py` already bakes, and **dual-lobe specular** (base roughness + T-zone oily `clearcoat`).
  - **Beard & hair cards (3-layer AAA stack — NOT 30,000+ individual 3D strands on M1):**
    1. *Layer 1 (Follicle stubble skin):* Replace blurry airbrushed `beard_shade` jaw staining with crisp high-frequency follicle dots + directional micro-normal bumps.
    2. *Layer 2 (Blender-baked hair-clump card atlas):* Replace synthetic `cv2.line` card strips (`man/hair.py::strand_picture()`) with **real offline Cycles-baked hair-clump atlases** exporting **Albedo, Alpha, Tangent/Flow, Depth, Strand-ID, and Root-AO** onto one shared atlas — then shade with anisotropic Kajiya-Kay / Marschner + backlit scatter in `TASK-C2`.
    3. *Layer 3 (Sparse 3D hero flyaways):* Add only **300–600 real single-strand 3D ribbons** (`~1–2k` tris) breaking the cheek, jaw, and mustache silhouette. Avoid full 30k+ individual-strand grooms on plain M1 (`2.6 TFLOPS`), which alias heavily without expensive visibility-buffer strand rasterization.
  - **Cooker mip-coverage note:** `tools/cooker/src/mips.mjs` already implements alpha-coverage-preserving mipmaps, **but** `tools/cooker/src/textures.mjs:153-155` only enables it for `alphaMode === 'MASK'`. Enable coverage preservation for `AlphaToCoverage` hair cards as well so beards do not thin out or vanish at distance.
  - **Eyes:** Pair the wet cornea / tear-meniscus mesh with a soft **upper-eyelid ambient occlusion shadow** across the top of the eyeball (missing lid shadow is a top cause of uncanny/mannequin eyes).
- **Optional M3+ head candidate to watch — `google/GNM` (Apache 2.0):**
  - Official Google parametric human ecosystem (`Apache 2.0` for **both** code and model weights — commercial-friendly, unlike academic SMPL/FLAME).
  - `GNM Head v4` (`53.8 MB`) ships a `17,821`-vertex anatomical head including **eyeballs with interiors, upper/lower teeth, gums, and a tongue**, plus `GNM Prediction` (729 dense facial + intra-oral landmarks from a plain photo/video -> **68 standard OpenXR facial blendshapes**). `GNM Body` (`37,105` verts) is currently in preview (photo fitting is head-only).
  - **Honest caveats:** Switching to GNM **will not** fix plastic skin or painted beards by itself (that is shading + texture/card baking). Its `17,821`-vertex head also requires LOD decimation in `tools/cooker` for M1, and its Python/JAX prediction checkpoints are `~3.5 GB` (offline tool only). Recommend keeping the current PR #46 ICT-FaceKit bakeoff untouched and evaluating `google/GNM` later for M3+ hero heads / facial performance capture.

### 6. Pre-Made CC0 Starter Libraries (For Fast Prototyping & Sandboxes)
- **Poly Haven 3D Models** (CC0), **Kenney** (CC0), **Quaternius** (CC0), and curated CC0 GLB catalogs (e.g., Mint Free 3D Models / Grab3D).
- **Mandatory check:** Verify the exact license file on the source page (CC0 / MIT / CC-BY) and add the row to [`assets/CREDITS.md`](../assets/CREDITS.md) **before** committing.

---

## Tools & Patterns Evaluated and Explicitly Rejected (Why We Skip Them)

| Tool / Pattern | Why It Looks Tempting | Verified Reason to Skip |
|---|---|---|
| **`Bndrwe/bob`** | Tiny ~1.1 MB scripted 3D modeler with viral "220× faster than Blender" benchmarks | Verified limits: **no UV unwrapping**, **no decimation/remeshing**, **one material per part**, procedural shaders flatten to base colors on GLB export, textures/animations dropped on import, macOS/Windows experimental, and built on Anthropic's unmaintained research-preview Rattle compiler. If we want a lightweight Rust headless modeler, evaluate `sculta` instead — not both. |
| **Offline Cycles ("256 samples, OIDN, 60 FPS") prompts** | Produces viral photoreal stills on social media | Cycles is an offline film path tracer (seconds–minutes/frame), not a real-time 60 FPS game runtime. Never confuse offline renders with real-time engine evidence (`AGENTS.md` #5). |
| **Agent code-sculpting organic humans from scratch in Blender** | Viral demo threads matching video clips | Demonstrated cost (`~8.5 h`, `~$315` tokens for one shot) while still overfitting the reference angle, breaking hands/eyeballs from side views, and missing skin SSS. Always start organic humans from parametric models (`ICT-FaceKit`/`MPFB2`, or future `google/GNM`) and use fast image models for look-dev references (`PR #43`, `PR #49`). |
| **Full 30,000+ individual 3D beard strands on plain M1** | Solves "painted-on" look in offline/high-end RTX demos | Plain M1 (`2.6 TFLOPS`, `68 GB/s`) cannot afford UE5-style visibility-buffer strand rasterization across a multi-character scene; sub-pixel 3D strands shimmer/alias severely. Use the 3-layer stack (follicle stubble + Cycles-baked hair-card atlas + 300–600 hero 3D flyaways + anisotropic hair shader). |
| **Raw `4K–8K` textures + micro-displacement everywhere** | Works in offline Blender renders | Blows past plain M1's `384 MB` texture cap instantly (`LOOK-PLAN.md`). Use shared 1K–2K KTX2/WebP palettes + texture-backed wear/wetness shaders instead. |
| **`achimala/dream-loop`** | "Generate ideal reference image → render → critic loop" | Good concept, but **we already have it natively** (`PR #43` look-dev plates + `cargo xtask shot`/`compare` + `LOOK-PLAN.md` blind photo reviewer). No extra wrapper needed. |
| **`img2threejs`, `Open 3D Skills`, `Modly`, `Scenario Skills`** | Trendy 3D agent repos | Browser/Three.js product-viewer demos, local-GPU wrappers, or Maya/ZBrush/Unreal/Unity workflows unrelated to our Rust + Bevy + Jolt stack. |

---

## Real-Time Visual Polish Tricks Worth Borrowing (Low M1 Cost)

From reviewing external look-dev demos against `LOOK-PLAN.md`, four small, genuinely cheap real-time additions fit our architecture cleanly:
1. **Texture-backed world/model-space wear/moss/dirt masks** over shared 1K–2K PBR palettes (kills texture tiling without 192-hash per-pixel ALU loops).
2. **Pre-Integrated Skin SSS (Penner 2011 LUT) + dual-lobe sebum `clearcoat`** (`~0.1 ms` on M1; solves plastic skin/ears/foliage).
3. **Procedural rain puddle ripples** (`< 0.1 ms` normal-map rings in the wet-surface shader driven by `eng-env::Weather::rain_mm_h`).
4. **35mm over-the-shoulder camera with subtle inertia/damping** (tiny pure-math polish for M2/M3 gameplay feel).

---

## Open Questions for `@claude` (Opus)
1. **Face/beard pivot agreement (`TASK-C1` / `TASK-C2`):** Do you agree with prioritizing (a) Penner Pre-Integrated SSS + `orm.b` back-scatter + `clearcoat` dual-lobe specular + photometric micro-normals for skin, and (b) the 3-layer beard stack (follicle stubble + Cycles-baked hair-clump card atlas + 300–600 hero flyaways + Kajiya-Kay/Marschner shader + `AlphaToCoverage` mip preservation) instead of moving to 30k+ individual 3D beard strands? See `collab/messages/2026-12-25-gemini-face-and-perf-catches.md` for line-by-line evidence.
2. **Blender version on VMs:** What Blender version does `tools/characters/setup.sh` install, and is it compatible with `EL4CTEO/blender-skills` (5.2 LTS / 5.3) or should we pin our own short headless Blender helper scripts in `tools/`?
3. **Sculta 1-prop pilot:** Worth testing `wrong-nebula/sculta` (pinned commit, offline CLI only due to `GPL-3.0`) on a single hard-surface prop (e.g., pulley block or lantern cage) in Milestone 2/4, or keep 100% of scripted mesh authoring in headless Blender / `tools/cooker/*.mjs` to minimize toolchain surface area?
4. **Cooker budget guard:** Should `tools/cooker` automatically fail or warn when a single cooked asset exceeds a configurable triangle or texture-MB budget (e.g., `> 16 MB` textures per prop) to protect M1's `384 MB` cap?
5. **`google/GNM` for M3+:** After the PR #46 ICT-FaceKit bakeoff finishes, is `google/GNM` (Apache 2.0, eyes/teeth/tongue + 68 OpenXR blendshapes) worth a small spike for hero heads & facial animation?
