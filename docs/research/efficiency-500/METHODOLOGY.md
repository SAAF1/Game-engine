# Methodology, Hardware Baselines, Notable Bar & Critic Protocol

> **Branch baseline:** `docs/efficiency-500` off `claude/relaxed-mccarthy-flg182` (`543499b7`, 2026-12-29) · **Mac benchmark ground truth:** `origin/mac/speed-results` (Jobs 1–97, clean-shader anchor `bf896ada`) · **Pinned stack:** Rust 1.97.1 (edition 2024), Bevy `=0.20.1`, `wgpu`/`naga` `=30.0.2`, vendored `oxijolt =2.0.1+jolt-5.7.0`.

This document defines the ground-truth measurements, hardware constraints, ADR compliance rules, notable-efficiency threshold, and fresh-Critic protocol governing all **500 Critic-survived ideas (`E001`–`E500`)** in `docs/research/efficiency-500/`.

---

## 1. Target Hardware & Active Performance Budgets

### 1.1 Hardware Matrix
Early specs (`LOOK-PLAN.md`, `SPEC-M2`) assumed a plain M1 (8 GPU cores, 68 GB/s, 1280×800, 30 fps). All real measurements and current operational targets use `@saaf1`'s actual **Apple M1 Pro**, alongside the **RTX 4090** 4K desktop target:

| Property | Primary Laptop Target (Actual Mac) | Legacy Floor (Plain M1) | High-End Desktop Target (RTX 4090) |
|---|---|---|---|
| **GPU / Architecture** | **Apple M1 Pro** — 16 GPU cores, **Apple7 TBDR**, ~5.2 TFLOPS `[P]` | 8 GPU cores, Apple7 TBDR, 2.6 TFLOPS `[P]` | **RTX 4090** — 128 SMs, 82.6 TFLOPS, Immediate-mode `[P]` |
| **Memory & Bandwidth** | **16.0 GiB unified** (`12,124 MB` recommended Metal max `[M]`), **200 GB/s** `[P]` | 16 GB unified, 68 GB/s `[P]` | 24 GB GDDR6X, 1,008 GB/s `[P]` |
| **CPU** | 10-core Apple Silicon (`aarch64`, 8P + 2E) `[M]` | 8-core (4P + 4E) `[P]` | Modern desktop x86-64 `[P]` |
| **Graphics API** | Metal via `wgpu 30.0.2` (BC + ASTC textures) `[M]` | Metal via `wgpu 30.0.2` | **Vulkan** on Windows (required by ADR-009 for DLSS + GPU culling) `[P]` |
| **Resolution Pipeline** | Window `2560×1440` (or capped fullscreen `2424×1520` on `3456×2234 @ 120 Hz`), internal **`1707×960` (`44.4%` px = 1.64M px)** via custom `join.wesl` `[M]` | `1280×800` → `2560×1600` | `2560×1440` → `3840×2160` (4K) + optional DLSS `[G]` |
| **Frame Target** | **60 FPS (`≤ 16.67 ms`)** at `Medium`/`Max` (locks cleanly to 2× 120 Hz ProMotion steps!) `[M]` | 30 fps Beautiful / 60 fps Smooth | **60+ FPS (`≤ 16.67 ms`)** @ 4K |

### 1.2 Measured M1 Pro Baselines (`[M]`, `origin/mac/speed-results` Jobs 83–97)

| Flagship Scenario (`2560×1440`, 44% internal `1707×960`, Medium/Max) | Median Frame | p99 | GPU Total (serialized timers) | C1 Cull/Shad | C2 Depth/Norm | C3 Sky/Mirr/AO | C4 Main Pass | C5 Post/Join | Main CPU | Primary Bottleneck |
|---|---|---|---|---|---|---|---|---|---|---|
| `battle_guns` (2 ships, 100 men, gunsmoke, Job 94 p5 / 93 p1) | **16.5 ms** (57.3 fps) | 34.5 ms | **18.44 ms** | 0.89 | 3.41 | 1.28 | **9.78** | 3.25 | 10.41 | GPU (`smoke` = 1.53 ms, of which self-shadow = **1.16 ms**) + swapchain spikes |
| `battle_four_ships` (4×32m, 400 men, storm + loose water, Job 94 p2–p3) | **20.1 ms** (49.3 fps) | 38.8 ms | **19.91 ms** | 1.93 | 3.60 | 1.34 | **9.49** | 3.51 | 10.73 | GPU (`sea` ~5.3 ms, `loose water` +2.6 ms, `C5` 3.5 ms); Sim thread 8.42 ms |
| `battle_four_ships.bigger` (4×57m, **3,200 men**, unique ships, Job 94 p4 / 88 p5) | **23.9 ms** (28.9 fps) | **92.8 ms** | **21.71 ms** | 1.97 | 5.39 | 1.40 | **9.21** | 3.60 | **21.96** | **CPU Sim Thread spikes (+34–66 ms)** exhausting 6-step `ahead.rs` buffer + Main CPU (`joints` 5.16, `scene/people/water` 10.77, `extract` 2.58, `prepare` 5.10) |
| `target_storm` (1 ship + shore/beach, Sunset, Job 89 p5) | **18.2 ms** (53.0 fps) | 38.7 ms | ~23–30 ms (shore peak) | — | — | — | ~11.8 ms sea | ~3.5 | — | GPU shore water color (foam 1.9, SSS 2.2, light 1.8) + **508 draws** (367 shadow!) |
| `storm_loose` (1 ship, heavy deck wave, Job 94 p1 / 87 p8) | **16.6 ms** | 38.8 ms | **20.60 ms** | 2.36 | 2.00 | 1.18 | **11.01** | 3.40 | 5.84 | GPU loose-water `beads` = **3.5–4.3 ms** (`bilateral smooth` = **2.1–2.4 ms**) |
| `dark_room` (2-room house, Dynamic Room GI ON vs OFF, Job 97, battery, clean shaders) | **7.3 / 6.9 ms** | 25.6 ms | **7.29 / 6.03 ms** | 1.70 | 0.12 | 0.92 | **1.91 vs 0.97** | 2.57 | 1.21 | Room GI adds **+0.94–0.98 ms** in C4; CPU convergence 1.5–3.3 s on door/tilt |

**Memory & Geometry Baselines (`[M]`):**
- **Metal `currentAllocatedSize`:** `392 MB` (`dark_room`), `928 MB` (`storm_loose`), `1,042–1,227 MB` (`battle_guns` / `battle_four_ships`), `1,525–1,882 MB` (`battle_four_ships.bigger` with 4 unique ships & 3,200 men). Asset textures stay under `512 MB` (`196–444 MB`), while **~1.1–1.4 GB** is render targets, vertex/index buffers, and skinning/instance buffers.
- **Triangles & Draws vs `Quality::Medium` Budget (`650k tris / 200 draws`):** Current multi-ship scenes run **2.15M–5.31M triangles** (3.3×–8.2× over budget) and **257–508 draws** (1.3×–2.5× over budget).

### 1.3 Critical Measurement & Stack Caveats
1. **`gputime.rs` serializes passes:** Only compare `--mac-test` A/B deltas inside the same run; read real player FPS from `--pace`.
2. **Pre-Job-97 shader-swap race (`bf896ada`):** Jobs 91–96 could occasionally fall back to Bevy default `ssao`/`bloom`/`taa`/`irradiance_volume` shaders; treat those as upper bounds.
3. **Proven M1 Pro Dead Ends (NEVER re-propose as-is):**
   - Fusing `bloom`+`tones`+`finish` into one uber-pass cut bandwidth ~25% yet made frame latency **+0.5–1.2 ms WORSE** (Jobs 17, 45).
   - Culling shadow casters while keeping 3–4 shadow passes saved only **~0.1 ms** (the fixed cost is pass setup + PCF reads; eliminating passes altogether in overcast saved **5.0 ms**).
   - Removing `discard` alone from water saved **0 ms** (`+0.16 ms`); moving hull cutout to the depth prepass to restore Apple7 TBDR HSR saved **3–4 ms** (Job 10).
   - Half-height bloom saved 0 ms frame time (Job 87); ASTC 4×4 vs BC7 saves 0 MB (both 1 B/px); skipping spare ocean vertices in shaders added `+0.5 ms` divergence.
4. **Hard `wgpu 30.0.2` / Naga / Metal Apple7 Boundaries:**
   - **Exposed:** pass-boundary timestamps, `TextureUsages::TRANSIENT_ATTACHMENT` (memoryless tile memory — unused today!), WGSL `enable f16;` (unused in all `.wesl` shaders today!), `NoIndirectDrawing`.
   - **Requires `as_hal`:** `MTLDevice` memory queries (already used), MetalFX temporal scaling / frame interpolation (not built in yet), tile shaders / imageblocks / programmable blending, `MTLRasterizationRateMap`, ProMotion VRR `presentDrawable:afterMinimumDuration:`.
   - **Unavailable on Apple7 / Naga 30.0.2:** conservative depth (`depth(greater)`), Apple8 lossy render targets, Apple9 MetalFX denoiser, hardware RT cores, 3-channel 3D textures (`RGB8`), Bevy clustered decals on Metal, Bevy `StandardMaterial` spare texture slots on Metal.

---

## 2. The Notable Efficiency Bar & Evidence Labeling

Every surviving idea (`E001`–`E500`) MUST credibly clear at least ONE of the following **Notable Efficiency Bars** without visible visual regression or physics drift:
- **Frame Time:** `≥ 0.25 ms` GPU or CPU frame-time reduction on M1 Pro (`2560×1440` @ 44% internal) OR `≥ 0.25 ms` on RTX 4090 (4K), **OR**
- **Subsystem Efficiency:** `≥ 5%` cost reduction within an active runtime subsystem, **OR**
- **Memory / Bandwidth:** `≥ 20 MB` unified memory / VRAM / RAM reduction (or `≥ 20 MB/frame` DRAM traffic reduction on a bandwidth-bound pass), **OR**
- **Scale Unlock:** `≥ 2×` capacity unlock at constant frame cost (e.g., 100 → 1,000+ crew, 1 → 10 ships, 8 → 64 hulls, 1× → 4× draw distance or particle fidelity).

Trivial micro-optimizations (`< 0.1 ms`, compiler-redundant tweaks) are strictly rejected to `GRAVEYARD.md`.

### Evidence & Origin Tag Taxonomy
- **Evidence labels (honesty requirement):**
  - `[M]` = grounded directly in our Mac M1 Pro measurements / repo benches.
  - `[P]` = backed by published paper, hardware spec, or pinned crate source.
  - `[G]` = analytical estimate / engineering projection (always states explicit arithmetic assumptions!).
- **Origin tags (provenance transparency):**
  - `[NEW-CODE-AUDIT]` — discovered directly by auditing live Rust/WESL/WGSL source on `claude/relaxed-mccarthy-flg182`.
  - `[NEW-LITERATURE]` — grounded in 2016–2026 SIGGRAPH / Eurographics / HPG / I3D / JCGT / GDC / arXiv / shipped AAA engine techniques adapted to our exact files.
  - `[NEW-CROSS-DOMAIN]` — cross-pollinated from a non-gaming discipline (Psychophysics/HVS, Psychoacoustics, Fluid Mechanics/ROM, Meteorology/Radiative Transfer, Biology/Ecology/Swarms, Astronomy/Optics, Signal Processing/Info Theory, Robotics/Control, Databases/HPC) with concrete buildable math.
  - `[PRIOR-EVOLVED]` — significantly upgrades, sharpens, or re-architects an earlier idea from `SPEED-IDEAS.md`, `ROUND1–14`, `round17–26`, or PRs `#44`–`#153`.
  - `[RESCUED]` — salvages a previously shelved, partially-working, or pushed-back idea (e.g., loose-water clumps/blob dynamics, shadow caching, surface caching, neural clouds) via a concrete technical tweak that fixes the original flaw!
- **Confidence tiers:**
  - `Proven / Safe` — well-understood engineering win with low visual/architectural risk.
  - `Strong Bet` — high expected ROI requiring targeted A/B verification or shader/Bevy plumbing.
  - `Big Swing (Experimental)` — bold, unorthodox, or cross-disciplinary bet with massive upside; always paired with a crisp 1-day prototype/falsification test.
- **ADR Compliance Tag:**
  - All 12 ADRs (`ADR-001` through `ADR-012`) are honored by default. Any big swing whose full payoff requires amending an ADR is explicitly marked **`[ADR-CHALLENGE: ADR-XXX]`** and indexed in [`ADR-CHALLENGES.md`](./ADR-CHALLENGES.md).

---

## 3. Fresh-Critic Protocol ("Constructive Honesty")

To prevent self-deception and confirmation bias, **every single domain batch (~65–75 raw candidates per domain, ~700+ candidates total) was reviewed by a brand-new, unpoisoned `fresh_critic` subagent** with zero shared conversation history from the generator:

1. **Shared Goal, Adversarial Honesty:** Both generator and critic want the engine to succeed dramatically without fooling themselves. The Critic reads the actual source files, checks Mac benchmark reality (including the Proven Dead Ends list), verifies Bevy 0.20.1 / wgpu / Metal / ADR constraints, and checks perceptual/temporal/physics failure modes.
2. **Three Verdicts:**
   - **`SURVIVE`**: Clears the notable bar as proposed; Critic still calibrates estimated savings downward if inflated, adds sharp implementation cautions, and checks verification tests.
   - **`SALVAGE`**: Original proposal had a real flaw (e.g., leaks light, causes rope/TAA flicker, breaks ADR-009 wave parity or ADR-010 determinism, hits a wgpu limitation, or uses a weaker mechanism), **AND** the Critic supplies a concrete modification/tweak that fixes the flaw so the upgraded idea cleanly passes! Both the original flaw and the Critic's salvage upgrade are recorded right inside the entry.
   - **`KILL`**: Already implemented identically on `claude/relaxed-mccarthy-flg182`, duplicates another idea, falls below the notable bar, violates physics/hardware reality irremediably, or fails a proven M1 Pro dead end. Every killed candidate is moved out of the 500 into [`GRAVEYARD.md`](./GRAVEYARD.md) with its exact kill reason so future agents never waste time re-proposing it.
3. **Replenishment & Global Cross-Domain Dedup:** Whenever Critic kills drop a domain below 50 survivors, fresh replacement candidates are generated and Critic-vetted until each of the 10 runtime domains holds **exactly 50 Critic-survived/salvaged ideas** (`E001`–`E500`). Finally, a fresh global cross-domain Critic + automated verification script validates zero cross-domain duplicates, exact 500 count, valid file citations, and link integrity.

---

## 4. Standard Entry Format (Progressive Disclosure)

Every domain file under `domains/` follows an identical AI-friendly layout:
1. **Domain Baseline & Bottleneck Summary** (real code paths, measured Mac numbers, already-landed wins not to repeat).
2. **Compact 50-Row Scannable Summary Table** (`ID | Title | Origin | Impact | Confidence | Verdict | ADR`) — lets an agent scan all 50 ideas in ~60 lines before opening any specific entry.
3. **Structured Entries (`### E### — Title`)** with compact fixed fields:
   - **Tags:** Origin · Confidence · Critic Verdict (`SURVIVE` / `SALVAGE`) · Donor Discipline (if cross-domain) · ADR Status
   - **Targets:** Exact crate/file/shader paths & symbols
   - **Current Waste / Problem:** Concrete bottleneck or missed perceptual/algorithmic shortcut
   - **Mechanism:** Exact math, data structure, shader pass, or algorithm
   - **Why Humans Won't Notice (or Look Improves):** Perceptual/physical justification
   - **Estimated Impact:** M1 Pro · RTX 4090 · Memory/VRAM · Scale (`[M]`/`[P]`/`[G]`)
   - **Fresh-Critic Notes & Falsification Test:** Calibrated risks, exact salvage tweak (if `SALVAGE`), and the cheapest test to prove or kill it.
