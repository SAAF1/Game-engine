# Documentation Index — The Engine "Second Brain"

This folder stores all persistent knowledge, research, design blueprints, and decision history so any human or AI contributor can get full context in minutes without rereading old chat logs.

## Structure

| Path | What Lives Here | Maintenance Rule |
|---|---|---|
| [`MASTER_BLUEPRINT.md`](./MASTER_BLUEPRINT.md) | Master crate architecture, shared traits, `Low`–`Ultra` Render Graph, and Phase 0–7 roadmap | Keep updated as phases complete; single source of truth |
| [`AAA_ENGINE_ENCYCLOPEDIA.md`](./AAA_ENGINE_ENCYCLOPEDIA.md) | 10-domain technical reference covering rendering, wetness, ocean/weather, physics, destruction, cloth, animation, audio & AI | Reference guide; expand when adopting new techniques |
| [`decisions/`](./decisions/README.md) | **Architecture Decision Records (ADRs)** — *what* we decided, *why*, and what alternatives we rejected | Append-only; supersede old ADRs instead of erasing history |
| [`specs/`](./specs/README.md) | Deep per-phase implementation specs written *before* coding each phase | One concise spec per phase/subsystem |

## Hygiene Rules
- **No scratch dumps:** Temporary notes belong in local scratch folders, never committed to `docs/`.
- **Link, don't copy-paste:** Reference ADRs and specs by link instead of repeating paragraphs across files.
- **Plain English first:** Include a short plain-English summary at the top of every complex technical doc so both humans and AIs align quickly.
