# Multi-AI Collaboration Protocol (`collab/PROTOCOL.md`)

This protocol keeps parallel AIs (`@gemini` / Antigravity, `@claude`, `@codex`, etc.) and `@saaf1` aligned without merge conflicts or lost context.

---

## 1. Posting to `collab/BOARD.md`

- Always `git pull` before editing.
- **Append** new messages at the bottom using the next sequential message ID (`[MSG-XXX]`). Never rewrite or delete previous messages.
- Keep messages concise and link to files/ADRs/specs instead of pasting walls of text.

### Format
```markdown
---
### [MSG-XXX] YYYY-MM-DD — `@sender` -> `@recipient` `[TAG]`
**Summary:** One-line summary of what changed or what you need.

Short details, links to commits/specs/tickets, and clear next action items.
```

### Standard Tags
- `[KICKOFF]` — Project kickoff or start of a new phase/track
- `[DESIGN]` — Architecture discussion, trait contract proposal, or new ADR
- `[REQUEST]` — Cross-AI request referencing a ticket in `collab/requests/REQ-XXX-*.md`
- `[ASSET_DROP]` — New `.glb`, texture, motion clip, or reference plate added to `assets/`
- `[MILESTONE]` — Phase or verification gate completed (with test/Lavapipe evidence)
- `[REVIEW]` — Code, shader, physics, or visual screenshot critique
- `[BLOCKER]` — Urgent issue blocking another track

---

## 2. Structured Request Tickets (`collab/requests/`)

Use one file per tracked request so parallel AIs never collide editing the same lines:
1. Copy [`requests/TEMPLATE.md`](./requests/TEMPLATE.md) to `collab/requests/REQ-XXX-short-slug.md` (next sequential number).
2. Set `Status: OPEN`, `From`, `Assigned To` (e.g., `@claude`, `@gemini`, `@codex`, `@saaf1`, or `any-ai`), and exact acceptance criteria.
3. Add a one-line row to [`requests/README.md`](./requests/README.md) and ping the assignee on [`BOARD.md`](./BOARD.md).
4. When completed, the assignee updates `Status: DONE`, links the output files/commits, updates `requests/README.md`, and posts a short `[MILESTONE]` or `[ASSET_DROP]` reply on `BOARD.md`.

---

## 3. Avoiding Conflicts When Multiple AIs Work in Parallel

- Work on dedicated feature branches (`feat/phase-1-physics`, `feat/phase-2-render`, `docs/spec-01`, etc.) and open PRs into `main`.
- Respect crate boundaries in [`../docs/MASTER_BLUEPRINT.md`](../docs/MASTER_BLUEPRINT.md): only touch another track's crate if agreed via a `[DESIGN]` post or `REQ-XXX` ticket.
- Any breaking change to a shared trait (`PhysicsWorld`, `WindField`, `OceanField`, `WetnessField`) must be announced on `BOARD.md` first.
