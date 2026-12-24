# Architecture Decision Records (`docs/decisions/`)

This folder is the engine's **"Why" Second Brain**. Every major architectural choice is recorded here in a concise 1-page document so any human or AI joining later immediately understands *what* was decided, *why*, *what was rejected*, and *when to revisit it*.

## Index

| ID | Title | Status | Date |
|---|---|---|---|
| [ADR-001](./ADR-001-rust-wgpu-stack.md) | Core Stack: Rust + `wgpu` + `bevy_ecs` | Accepted | 2026-12-24 |
| [ADR-002](./ADR-002-jolt-physics-oxijolt.md) | Primary Physics Engine: Jolt Physics 5.7 via `oxijolt` v2.0 | Accepted | 2026-12-24 |
| [ADR-003](./ADR-003-dedicated-repo-and-game-reuse.md) | Dedicated Repo (`SAAF1/Game-engine`), Protecting `Abraham` & `Dragon-Rider`, and Asset Compatibility | Accepted | 2026-12-24 |
| [ADR-004](./ADR-004-gpu-less-dev-and-fidelity-tiers.md) | GPU-Less Linux Dev Pipeline (Mesa Lavapipe) & `Low`–`Ultra` Scaling (M1 → RTX 4080) | Accepted | 2026-12-24 |
| [ADR-005](./ADR-005-multi-ai-workflow-and-second-brain.md) | Multi-AI Collaboration Board, Second Brain Hygiene & Asset Storage | Accepted | 2026-12-24 |

## Rules for Adding / Updating ADRs
1. Copy [`TEMPLATE.md`](./TEMPLATE.md) to `ADR-XXX-short-slug.md` using the next sequential number.
2. Keep each ADR **under ~1 page**—crisp context, clear decision, honest trade-offs.
3. **Never delete or silently contradict an accepted ADR.** If we change direction later, create a new ADR and mark the old one `Superseded by ADR-XXX`.
4. Always add the new row to the index table above and mention it on [`../../collab/BOARD.md`](../../collab/BOARD.md).
