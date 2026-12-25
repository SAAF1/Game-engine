# ADR-004: Testing without a GPU, CI and quality tiers

- **Status:** Accepted
- **Date:** 2026-12-24
- **Deciders:** `@saaf1`, `@gemini`, `@claude`

## Summary
Agents work on Linux machines without a GPU, so most checks run on the CPU. CI adds Mac and Windows. Only the real M1 and RTX machines can tell us about speed, and we will rarely have those results.

## Decision

| Check | Where | Proves | Doesn't prove |
|---|---|---|---|
| Simulation tests | Everywhere | Physics and math behave | Anything visual |
| Headless renders with Mesa Lavapipe | Linux | The scene looks right | Speed, or Mac/Windows driver bugs |
| `xcrun metal` and `dxc` | macOS, Windows CI | Shaders compile with the real compilers | They run correctly |
| Adapter probe and one render | macOS CI | Whether the runner has usable Metal | Speed |
| Fixed benchmark scene | `@saaf1`'s M1, later RTX | Real frame times | |

1. Never fail CI on Lavapipe frame rate. Check triangle, draw and memory budgets instead.
2. **The macOS runner has usable Metal.** Tested 2026-12-25 on `macos-15`: Bevy sees an "Apple Paravirtual device" and drew three 1280 × 720 pictures of the fake scene in about 12 s, start-up included. It is a virtual GPU, so its speed says nothing about a real M1.
3. Compare images with a tolerance on a pinned Mesa version, not byte for byte.
4. Four quality tiers, starting with Bevy's **clustered Forward+** on the M1. Budgets are in [the blueprint](../MASTER_BLUEPRINT.md#quality-tiers) and are guesses until measured.
5. No NVIDIA-only requirements. DLSS is optional.
6. **No work waits for a Mac test.** `@saaf1` runs builds rarely. CI keeps one ready, and real M1 speed is reported as "not measured" until then.

## Alternatives considered
- **No headless rendering:** visual bugs would pile up until someone looks.
- **RTX first, M1 later:** retrofitting performance is harder than starting with the slower machine.

## Consequences
- **Good:** agents can check nearly every change themselves.
- **Cost:** software rendering is slow, so big scenes are captured at milestones rather than on every commit.

## Revisit if
Image captures make PR checks too slow, or the M1 results show the budgets are wrong.
