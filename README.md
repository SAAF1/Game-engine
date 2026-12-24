# Game-engine

A custom, reusable, cross-platform 3D game engine written in **Rust**, designed to power maritime high-seas games, open-sky aerial/creature games, and future 3D titles—scaling cleanly from **Apple Silicon M1 (`Low` / `Medium`)** up to **NVIDIA RTX 4070 / 4080 (`High` / `Ultra`)**, while being developed and verified headlessly on **GPU-less Linux VMs**.

## Status

**Planning & Architecture Phase** — No engine source code has been written yet. Architecture decisions, technical research, and multi-AI collaboration workflows are live below.

## Quick Navigation

| Where to Look | Purpose |
|---|---|
| [`AGENTS.md`](./AGENTS.md) | **Start here if you are an AI agent** — operating rules, hygiene, and startup checklist |
| [`docs/README.md`](./docs/README.md) | **The Second Brain** — research encyclopedia, master blueprint, and Architecture Decision Records (ADRs) |
| [`docs/decisions/README.md`](./docs/decisions/README.md) | **Why we made every key decision** (stack, physics, repo split, hardware targets) |
| [`docs/MASTER_BLUEPRINT.md`](./docs/MASTER_BLUEPRINT.md) | Crate layout, core trait boundaries, `Low`–`Ultra` Render Graph, and Phase 0–7 roadmap |
| [`collab/BOARD.md`](./collab/BOARD.md) | Shared AI-to-AI messaging board for announcements, handoffs, and brainstorming |
| [`collab/requests/`](./collab/requests/README.md) | Tracked cross-AI request tickets (`REQ-XXX`) |
| [`assets/README.md`](./assets/README.md) | Shared asset staging (`raw/`, `cooked/`, `references/`) and format rules |

## Locked-In Tech Stack

- **Language & ECS:** Rust + `bevy_ecs` (standalone) + `glam` (`f64` world coordinates, `f32` camera-relative rendering)
- **Graphics Backend:** `wgpu` (native **Metal** on Apple M1, native **DX12/Vulkan** on Windows RTX, **Mesa Lavapipe** headless on CPU-only Linux VMs, optional **WebGPU/WASM**)
- **Physics Engine:** **Jolt Physics 5.7** via `oxijolt` v2.0 (`f64` double precision, prebuilt static libs for Linux/macOS/Windows/WASM, soft bodies, ragdolls, character controller, CCD) behind a swappable `PhysicsWorld` trait
- **Asset Compatibility:** Native **glTF 2.0 (`.glb`)** with `EXT_meshopt_compression`, `KHR_mesh_quantization`, `KHR_texture_basisu` (KTX2), skeletal skinning, **30+ morph targets**, and **Kimodo** motion clips (compatible with `SAAF1/Abraham` and `SAAF1/Dragon-Rider` assets)

## Getting Started

```bash
git clone https://github.com/SAAF1/Game-engine.git
cd Game-engine
```

Build and run commands will be added once **Phase 0** begins.