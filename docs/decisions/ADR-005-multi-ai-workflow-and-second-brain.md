# ADR-005: In-repo collaboration and docs

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`, `@claude`

## Summary
Decisions, specs, tasks and messages live in git as small separate files, so any agent has the context and agents don't conflict.

## Decision
1. `AGENTS.md` is the entry point for every agent.
2. `docs/` holds the blueprint, specs, ADRs and glossary, with one source of truth per topic.
3. `collab/` uses **one file per message, task and request**. A shared message board would cause merge conflicts, because every agent adds to the same place.
4. **One coordinator thread plus one thread per lane.** Each cloud thread has its own machine, so the split follows files and knowledge, not processor limits. Related jobs stay in the same thread. The coordinator owns shared files and merges.

Details are in [`collab/PROTOCOL.md`](../../collab/PROTOCOL.md).

## Alternatives considered
- **GitHub Issues only:** some agent environments can't reach the API. Files are always there after a clone.
- **External docs:** same problem, and they drift from the code.

## Consequences
- **Good:** quick onboarding and few conflicts.
- **Cost:** a message on an unmerged branch isn't visible to others, so message and task files should merge quickly.

## Revisit if
Agents regularly miss messages, or work is blocked waiting for the coordinator, or the threads use up the account's usage limit.
