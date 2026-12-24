# ADR-001: Core Stack — Rust + `wgpu` + `bevy_ecs`

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`

## Plain-English Summary
We are building the engine in **Rust** with **`wgpu`** for cross-platform graphics and standalone **`bevy_ecs`** for scene/system organization, because it gives us native speed on both Apple M1 and Windows RTX 4070/4080 with dramatically smoother development and fewer crashes than C++—while unlocking far more physics and graphics headroom than browser JavaScript.

## Context
We want a reusable AAA-caliber 3D engine that:
- Runs natively on **Apple Silicon M1 MacBook Pro** (non-NVIDIA, Metal GPU) AND **Windows NVIDIA RTX 4070/4080** desktops.
- Can be developed and verified headlessly on a **GPU-less Linux VM**.
- Allows multiple AI agents to build subsystems in parallel cleanly and quickly.
- Can borrow open-source libraries from *both* Rust and C++ ecosystems.

## Decision
1. **Language:** **Rust** (Cargo workspace of modular `eng-*` crates).
2. **Graphics HAL:** **`wgpu`** (native **Metal** on macOS M1, native **DX12/Vulkan** on Windows RTX, **Vulkan + Mesa Lavapipe** headless on Linux CI, and optional **WebGPU/WASM** browser export).
3. **Shaders:** **WGSL** (with optional **Slang** compilation pipeline), validated offline across all backends via `naga`.
4. **ECS / Organizer:** Standalone **`bevy_ecs`** crate (without adopting Bevy's monolithic renderer) + **`glam`** (`DVec3` `f64` world coordinates, `Vec3` `f32` camera-relative rendering).

## Alternatives Considered
- **C++20 + Vulkan (MoltenVK) / `SDL3_gpu` + Slang:** Offers the absolute highest desktop RTX ceiling (direct zero-FFI access to NVIDIA Blast, hardware RT, Mesh Shaders, native DLSS/MetalFX SDKs), **rejected as primary stack** because CMake/MSVC/Xcode cross-platform setup slows down multi-AI iteration, memory-safety bugs cost more debug time, and it drops optional browser reach.
- **TypeScript + Browser WebGPU + WASM:** Fastest initial prototype and matches `SAAF1/Abraham` & `SAAF1/Dragon-Rider`, **rejected** because single-threaded JS, GC pauses, ~2–4 GB browser RAM caps, and lack of native multithreading/RT severely bottleneck an RTX 4070/4080 and heavy destruction physics.

## Trade-offs & Consequences
- **Wins:** Single `cargo run --release` on Mac and Windows; fearless multithreading; zero GC stutter; native Metal on M1 (no MoltenVK translation penalty); can still wrap C++ titans (`Jolt Physics`, `meshoptimizer`, `CoACD`, `Steam Audio`) via crates.
- **Costs / Risks:** `wgpu`'s hardware ray-tracing APIs (`EXPERIMENTAL_RAY_QUERY`) are less mature than raw Vulkan/DX12. **Mitigation:** Keep `eng-render`'s GI pass modular so Low–High use Sky IBL / GTAO / SSR / SSGI / Probe-SDF GI, and Ultra can enable `wgpu` ray queries or a dedicated Vulkan/DX12 RT hook later without changing game code.

## When to Revisit
If Ultra-tier RTX 4080 hardware ray tracing or native DLSS/MetalFX integration hits a hard wall inside `wgpu`, we can add an optional native Vulkan/Metal backend behind `eng-render`'s Render Graph without touching any other crate.
