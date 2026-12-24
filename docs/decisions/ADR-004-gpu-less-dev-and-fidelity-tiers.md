# ADR-004: GPU-Less Linux Development Pipeline & `Low`–`Ultra` Fidelity Scaling (M1 → RTX 4080)

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`

## Plain-English Summary
We design the engine to be **100% buildable and verifiable on a GPU-less Linux VM** (using headless CPU physics tests, offline shader compilation, and Mesa Lavapipe software renders), while scaling smoothly via a **Render Graph** from **Apple M1 MacBook Pro (`Low`/`Medium`)** up to **NVIDIA RTX 4070 / 4080 (`High`/`Ultra`)**.

## Context
- AI agents develop and test on a **Linux x86_64 cloud VM with NO dedicated GPU**.
- The player plays locally on **two very different GPUs**:
  1. **Apple Silicon M1 MacBook Pro** (~2.6 TFLOPS, unified memory ~68 GB/s, Tile-Based Deferred Renderer [TBDR], native Metal, no hardware RT cores).
  2. **Windows Desktop with NVIDIA RTX 4070 / 4080** (~29–49 TFLOPS, 12–16 GB fast VRAM, dedicated RT cores, DX12/Vulkan).
- We must avoid NVIDIA-only lock-in (no CUDA, no proprietary PhysX GPU features) while still letting an RTX 4080 shine on Ultra.

## Decision
1. **4-Pillar GPU-Less Verification (`tools/verify`):**
   - **Deterministic Physics & Simulation Tests (`cargo test`):** Pure CPU; enforces `< 2 mm` max penetration, 100% CCD cannonball catch rate, buoyancy stability, and zero `NaN`s in 80-knot sails.
   - **Offline Multi-Backend Shader Check (`naga`):** Compiles every shader to Metal MSL, SPIR-V, DX12 HLSL, and WGSL on Linux CI to catch Mac/Windows shader bugs immediately.
   - **Headless Visual Captures (`--headless --backend lavapipe`):** Executes the exact `wgpu` Render Graph on CPU via **Mesa Lavapipe** (Vulkan 1.3 software rasterizer) to save 1080p PNGs + debug passes (Normals, Wetness, Shadows, GTAO, Ocean Foam, Fog). **Never fail CI on Lavapipe FPS.**
   - **Hardware Budgets + Telemetry:** Enforce static budgets (`Low`: `≤ 400k` tris / `150` draws / `384 MB`; `Medium`: `≤ 650k` / `200` / `512 MB`; `High`: `≤ 2M`; `Ultra`: `4M+`) plus an in-app JSON GPU timestamp profiler for real M1/RTX playtest runs.
2. **Declarative Render Graph & 4 Fidelity Presets (`Low`, `Medium`, `High`, `Ultra`):**
   - Quality tiers swap or disable Render Graph nodes cleanly (e.g., `Gerstner` → `4-cascade 512² FFT`, `Height Fog` → `160×90×128 Froxels`, `Sky IBL` → `SSGI/Probe/RT GI`, `Half-res GTAO` → `Full GTAO`).
   - M1 TBDR hygiene baked in from day one: compact G-Buffer, `R11G11B10F` HDR targets, KTX2 ASTC/BC7 textures, `LoadOp::DontCare` / `StoreOp::Discard` on transient targets, and FSR/MetalFX upscaling.

## Alternatives Considered
- **Building blindly without headless rendering:** Rejected—shader and lighting regressions would pile up until manual Mac/Windows testing.
- **Targeting RTX 4080 first and trying to optimize for M1 later:** Rejected—retrofitting TBDR bandwidth efficiency and LOD budgets onto an unbudgeted renderer is notoriously painful.

## Trade-offs & Consequences
- **Wins:** Every AI commit is visually and physically verified on a $0 CPU VM; zero NVIDIA lock-in; crisp 30–60 FPS on M1 and jaw-dropping 4K showcase on RTX 4080 from one codebase.
- **Costs / Risks:** Lavapipe renders a complex 1080p frame in ~2–8 seconds on CPU, and cannot measure real M1/RTX frame times. **Mitigation:** Use Lavapipe for fixed-frame visual/regression captures, and run quick periodic `cargo run --release` profiler sessions on real M1 and RTX hardware.

## When to Revisit
If CI capture times grow too slow as Ultra passes expand, run `Low`+`Medium` captures on every PR and `Ultra` captures nightly or on milestone tags.
