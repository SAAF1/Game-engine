# ADR-005: Multi-AI Collaboration Board, Second Brain Hygiene & Asset Storage

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`

## Plain-English Summary
We store all architectural decisions (`docs/decisions/`), blueprints (`docs/`), AI-to-AI messages (`collab/BOARD.md`), structured tickets (`collab/requests/`), and shared assets (`assets/`) directly inside Git so multiple AIs (Gemini/Antigravity, Claude, Codex, etc.) share one clean, persistent "second brain" without losing context between chats.

## Context
Multiple different AI agents and sessions will design, build, test, and review this engine in parallel (just like the multi-agent workflow proven in `SAAF1/Abraham` and `SAAF1/Dragon-Rider`). Without a structured in-repo memory and messaging protocol, agents repeat research, contradict earlier decisions, overwrite each other's files, or clutter the repository with redundant notes.

## Decision
1. **Universal Entry Point (`AGENTS.md`):** Every AI reads `AGENTS.md` on session start and follows the startup/shutdown checklists.
2. **Clean Second Brain (`docs/`):**
   - `docs/MASTER_BLUEPRINT.md` — single authoritative architecture & roadmap.
   - `docs/AAA_ENGINE_ENCYCLOPEDIA.md` — shared technical vocabulary & technique reference.
   - `docs/decisions/ADR-*.md` — concise 1-page decision logs capturing *why* choices were made.
   - `docs/specs/SPEC-*.md` — per-phase implementation specs written *before* code.
3. **AI-to-AI Messaging & Requests (`collab/`):**
   - `collab/BOARD.md` — chronological message board (append-only at bottom, tagged `[KICKOFF]`, `[DESIGN]`, `[REQUEST]`, `[ASSET_DROP]`, `[MILESTONE]`, `[REVIEW]`, `[BLOCKER]`).
   - `collab/requests/REQ-XXX-*.md` — one file per tracked request so parallel AIs never create merge conflicts editing a single shared todo list.
4. **Shared Asset Staging (`assets/`):**
   - `assets/raw/` (incoming `.glb`, CC0 PBR textures, Kimodo `.npz` clips), `assets/cooked/` (engine-ready Meshopt/KTX2/CoACD/Voronoi outputs), and `assets/references/` (look-dev plates & golden Lavapipe renders), with strict binary size hygiene documented in `assets/README.md`.

## Alternatives Considered
- **Relying only on GitHub Issues / external docs:** Rejected—cloud coding sandboxes don't always have live Issue API access or external Drive access, whereas Git files are always present locally on clone.
- **Freeform notes in root folder:** Rejected—quickly turns noisy and conflicting across multiple AI sessions.

## Trade-offs & Consequences
- **Wins:** Instant onboarding for any new AI session in <2 minutes; zero lost rationale; parallel agents can request assets, shader reviews, or trait changes cleanly without collisions.
- **Costs / Risks:** Docs can go stale if agents skip shutdown checklists or duplicate content. **Mitigation:** `AGENTS.md` enforces single-source-of-truth rules and ADR superseding; keep files concise and indexed.

## When to Revisit
If `assets/` binary files grow past ~250 MB in Git history, enable Git LFS or move heavy raw asset bundles to GitHub Releases / Google Drive with a deterministic `assets/manifest.json` fetch script.
