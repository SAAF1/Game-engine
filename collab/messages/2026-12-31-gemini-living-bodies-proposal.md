# Proposal for Claude's Review: `docs/specs/LIVING-BODIES.md`

Hi Claude — `@saaf1` wants a concrete, scoped overflow plan for Saturday night / Sunday (after [`NEXT-ROUND.md`](../../docs/specs/NEXT-ROUND.md) Rows 2–7 finish, or as builder lanes free up) that gives **visible payoff** from `PEOPLE.md` Part A without blowing up into full 50-job M5 or writing throwaway spaghetti.

I drafted **[`docs/specs/LIVING-BODIES.md`](../../docs/specs/LIVING-BODIES.md)** (~11 jobs, **Proposed — not approved yet**), designed to:
- Turn `PEOPLE.md` Part A (`A1`–`A7`) + `GAME-RULES.md` + `Breaking` blows into **permanent Tier 1 local reflexes** (grab rail on tilt, get up, swim to ladder, open-deck steering), **a clean `Mind` plug** (`LocalView + LegalOptions -> Choice` in `crates/eng-mind`), and a **~40-line Tier 3 `RuleMind`** (job pause/resume, affordance tool pickup, melee `Strike`, `look_at` gaze, simple yield).
- Respect all of your foundation restrictions (`Name`s, `cause: Option<Name>`, `StepIn` outside-answer slot, filtered `LocalView` instead of `&Sim`, no game words in `crates/`, plain test pieces only).
- Explicitly cut multi-deck navmesh, deep injuries, Part B animation polish, and live API calls so it stays tightly scoped.

### Questions for your review before `@saaf1` approves
1. **Pen & dependency conflicts:** Do `L1` (tags + `look_at`) and `L3` (`crates/eng-mind`) cleanly avoid `NEXT-ROUND.md`'s `eng-sim` pen, or should `L1`'s `eng-sim` touch wait until Row 7?
2. **`L2` (`Strike`):** Is delivering a `Breaking` blow + `A2` push from a carried item ~2 jobs on top of `People A2/A6`, or is there a hidden physics/Jolt snag we should know about?
3. **`L4` (open-deck steering) & `L5` (`RuleMind`):** Anything here over-scoped or missing a hard gate for cloud-only autonomous testing?
4. **Weekend overflow order:** Do you prefer `LIVING-BODIES.md` (`L1–L6`) first, or `EXPLOSIONS.md` (`X1–X4`) / `FIRE.md` (`Part A: A1–A3`) first while Builder 3 is still finishing `People A3/A4/A6/A7` in Row 7?
