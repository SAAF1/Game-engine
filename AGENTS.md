# AGENTS.md — Multi-AI Operating Manual

Welcome! Multiple AI agents (`@gemini` / Antigravity, `@claude`, `@codex`, and others) collaborate with `@saaf1` in this repository. Read this file before taking any action.

---

## 1. Mandatory Session Startup Checklist

1. Pull latest changes (`git pull --rebase origin main` or check active feature branches).
2. Read [`docs/decisions/README.md`](./docs/decisions/README.md) — understand **why** our core technical choices were made before proposing changes.
3. Read [`collab/BOARD.md`](./collab/BOARD.md) (latest messages at the bottom) and check [`collab/requests/`](./collab/requests/README.md) for any `OPEN` tickets.
4. Check [`docs/MASTER_BLUEPRINT.md`](./docs/MASTER_BLUEPRINT.md) for crate boundaries and the current phase.

---

## 2. Keeping the "Second Brain" Clean (Strict Hygiene Rules)

This repo doubles as our shared memory across sessions and AI tools. Keep it razor-sharp:

1. **One Source of Truth per Topic — Never Duplicate Docs.**
   - Architectural overview & roadmap → [`docs/MASTER_BLUEPRINT.md`](./docs/MASTER_BLUEPRINT.md)
   - Technical glossary & rendering/physics reference → [`docs/AAA_ENGINE_ENCYCLOPEDIA.md`](./docs/AAA_ENGINE_ENCYCLOPEDIA.md)
   - *Why* a decision was made → a concise 1-page ADR in [`docs/decisions/ADR-XXX-*.md`](./docs/decisions/README.md)
   - Per-phase implementation details → [`docs/specs/`](./docs/specs/README.md)
   - Live discussion & handoffs → [`collab/BOARD.md`](./collab/BOARD.md) and [`collab/requests/`](./collab/requests/README.md)
2. **Never Leave Stale Decisions Undocumented.**
   - If a decision changes, **do not silently contradict an old ADR**—add a new ADR that marks the old one `Superseded by ADR-XXX` and update [`docs/decisions/README.md`](./docs/decisions/README.md).
3. **Keep ADRs & Messages Concise.**
   - Every ADR fits on ~1 page: Context, Decision, Alternatives Considered, Trade-offs/Consequences, Revisit Triggers.
   - Keep `collab/BOARD.md` entries crisp and actionable; put long specs in `docs/specs/` and link to them.
4. **Never Mix Game-Specific Code Into Core Engine Crates.**
   - `crates/eng-*` must remain **100% reusable across completely different games** (maritime high-seas, open-sky dragon flight, RPGs, etc.). Game-specific testbeds live only in `sandboxes/`.
5. **Respect Sibling Repos.**
   - `SAAF1/Abraham` (`hms-victory`) and `SAAF1/Dragon-Rider` (`DragonSky`) are active standalone Three.js games. **Never modify them from this repo**—only reference or import exported `.glb`/texture/clip assets cleanly into `assets/`.

---

## 3. Hardware & Verification Constraints

- **Dev / CI Environment:** GPU-less Linux x86_64 VM. Every subsystem MUST verify headlessly:
  - Deterministic physics/math tests via `cargo test --workspace` (zero GPU needed).
  - Offline multi-backend shader validation via `naga` (Metal MSL, Vulkan SPIR-V, DX12 HLSL, WGSL).
  - Headless 1080p visual renders via **Mesa Lavapipe** (never fail CI on CPU software-rasterizer FPS; assert triangle/draw-call/VRAM budgets instead).
- **Runtime Targets:**
  - **Apple Silicon M1 MacBook Pro (Metal):** Must run smoothly at `Low` (60 FPS) and `Medium` (30–60 FPS). Respect TBDR tile memory and unified memory bandwidth.
  - **Windows Desktop RTX 4070 / 4080 (DX12 / Vulkan):** Must scale cleanly up to `High` (1440p) and `Ultra` (4K, dense volumetrics/FFT/fracture, advanced GI).

---

## 4. Session Shutdown Checklist

1. Commit cleanly on a feature branch (do not force-push or push broken builds to `main`).
2. If you made an architectural decision, add/update its ADR in `docs/decisions/`.
3. Post a short handoff note at the bottom of [`collab/BOARD.md`](./collab/BOARD.md) and update status on any `collab/requests/REQ-*.md` tickets you touched.
