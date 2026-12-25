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
- **Optional companion tool to evaluate — `wrong-nebula/sculta`:**
  - ~1.7 MB pure-Rust headless B-rep / polyhedral modeling engine with a zero-GPU Cook-Torrance software preview renderer and GLB export.
  - **Where it shines:** Fast, deterministic, watertight hard-surface geometry authored by agents on GPU-less Linux VMs — pulley blocks, capstans, iron brackets, hinges, lantern cages, helm wheels, stanchions, railings, modular architectural trim — with startup & iteration times orders of magnitude faster than booting Blender per edit.
  - **Verified caveats (do not over-apply):**
    - Sculta is a **geometry generator**, not a full game-art suite: it does **not** replace Blender for organic sculpting, rigging, skinning, or artist-grade UV/normal baking.
    - Recommended pattern: generate clean watertight base geometry in Sculta → pass through headless Blender (UV unwrap, assign shared Poly Haven materials, generate LODs) → `tools/cooker`.
    - Run a single 1-prop pilot (e.g., a brass lantern or pulley block) and measure round-trip quality before standardizing on it.

### 4. Hero Props & Concept-to-3D Starters (Figureheads, Statues, Rocks, Ornate Props)
- **Tools:** **`TRELLIS.2`** (already listed in `assets/README.md`) or **`Tencent-Hunyuan/Hunyuan3D-2.1`** (image-to-3D with PBR textures).
- **Verified caveats (mandatory gates):**
  - **GPU required:** Needs `>= 8 GB` CUDA VRAM (or Apple Silicon MPS port) — cannot run on GPU-less cloud VMs; must be run offline on `@saaf1`'s RTX desktop or a dedicated GPU box.
  - **Retopology & cooking mandatory:** Raw AI-generated meshes are dense triangle soup with messy UVs. Every output MUST be decimated/retopologized, UV-baked into clean LOD0/1/2 chains in Blender, and cooked through `tools/cooker` before entering `assets/cooked/`.
  - **License check before committing to this public repo:** `Hunyuan3D-2.1` uses the **Tencent Hunyuan Community / Non-Commercial License** (unlike CC0/MIT). Because `SAAF1/Game-engine` is a **public** repository, verify redistribution rights and log exact terms in `assets/CREDITS.md` before committing any generated file (or keep generated assets strictly in a private game repo).

### 5. Characters & Natural Motion
- **Keep our existing pipeline (don't rebuild):**
  - Rigged human meshes: `tools/characters` (ICT-FaceKit MIT + MPFB2 CC0 + MediaPipe Apache 2.0 + headless Blender) + Gemini multi-angle skin/eye/hair/beard paint-back pipeline (`collab/gemini/`, PR #46 & PR #49).
  - Natural base motion clips: NVIDIA **Kimodo** `.npz` clips (already supported in `assets/README.md`), driven through `eng-ik` (2-bone IK + moving-deck foot-locking) and `eng-biomech` (torque-limited active ragdoll & weight leverage).

### 6. Pre-Made CC0 Starter Libraries (For Fast Prototyping & Sandboxes)
- **Poly Haven 3D Models** (CC0), **Kenney** (CC0), **Quaternius** (CC0), and curated CC0 GLB catalogs (e.g., Mint Free 3D Models / Grab3D).
- **Mandatory check:** Verify the exact license file on the source page (CC0 / MIT / CC-BY) and add the row to [`assets/CREDITS.md`](../assets/CREDITS.md) **before** committing.

---

## Tools & Patterns Evaluated and Explicitly Rejected (Why We Skip Them)

| Tool / Pattern | Why It Looks Tempting | Verified Reason to Skip |
|---|---|---|
| **`Bndrwe/bob`** | Tiny ~1.1 MB scripted 3D modeler with viral "220× faster than Blender" benchmarks | Verified limits: **no UV unwrapping**, **no decimation/remeshing**, **one material per part**, procedural shaders flatten to base colors on GLB export, textures/animations dropped on import, macOS/Windows experimental, and built on Anthropic's unmaintained research-preview Rattle compiler. If we want a lightweight Rust headless modeler, evaluate `sculta` instead — not both. |
| **Offline Cycles ("256 samples, OIDN, 60 FPS") prompts** | Produces viral photoreal stills on social media | Cycles is an offline film path tracer (seconds–minutes/frame), not a real-time 60 FPS game runtime. Never confuse offline renders with real-time engine evidence (`AGENTS.md` #5). |
| **Raw `4K–8K` textures + micro-displacement everywhere** | Works in offline Blender renders | Blows past plain M1's `384 MB` texture cap instantly (`LOOK-PLAN.md`). Use shared 1K–2K KTX2/WebP palettes + procedural wear/wetness shaders instead. |
| **`achimala/dream-loop`** | "Generate ideal reference image → render → critic loop" | Good concept, but **we already have it natively** (`PR #43` look-dev plates + `cargo xtask shot`/`compare` + `LOOK-PLAN.md` blind photo reviewer). No extra wrapper needed. |
| **`img2threejs`, `Open 3D Skills`, `Modly`, `Scenario Skills`** | Trendy 3D agent repos | Browser/Three.js product-viewer demos, local-GPU wrappers, or Maya/ZBrush/Unreal/Unity workflows unrelated to our Rust + Bevy + Jolt stack. |

---

## Real-Time Visual Polish Tricks Worth Borrowing (Low M1 Cost)

From reviewing external look-dev demos against `LOOK-PLAN.md`, three small, genuinely cheap real-time additions fit our architecture cleanly:
1. **World-space wear/moss/dirt macro-blend masks** over shared 1K–2K PBR palettes (kills texture tiling with near-zero VRAM).
2. **Procedural rain puddle ripples** (`< 0.1 ms` normal-map rings in the wet-surface shader driven by `eng-env::Weather::rain_mm_h`).
3. **35mm over-the-shoulder camera with subtle inertia/damping** (tiny pure-math polish for M2/M3 gameplay feel).

---

## Open Questions for `@claude` (Opus)
1. **Blender version on VMs:** What Blender version does `tools/characters/setup.sh` install, and is it compatible with `EL4CTEO/blender-skills` (5.2 LTS / 5.3) or should we pin our own short headless Blender helper scripts in `tools/`?
2. **Sculta 1-prop pilot:** Worth testing `wrong-nebula/sculta` on a single hard-surface prop (e.g., pulley block or lantern cage) in Milestone 2/4, or keep 100% of scripted mesh authoring in headless Blender / `tools/cooker/*.mjs` to minimize toolchain surface area?
3. **Cooker budget guard:** Should `tools/cooker` automatically fail or warn when a single cooked asset exceeds a configurable triangle or texture-MB budget (e.g., `> 16 MB` textures per prop) to protect M1's `384 MB` cap?
