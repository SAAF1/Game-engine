# P4: People among loose crates

- **Status:** IN REVIEW
- **Owner:** Physics lane
- **Gates:** None. Gates 6 to 8 must stay as good as before
- **Owns:** `crates/eng-physics/`
- **Depends on:** P3

## Goal
Someone who walks, jumps and stops among loose crates doesn't fling them or end up with one inside them.

## Progress and result

| Test | Before | Now |
|---|---|---|
| 16 minutes of walking and jumping in a pen with ten crates | 119 crates flung, one at 18 m/s | 0 |
| Stopping among crates, 120 times | 10 looked over 10 mm deep, measured with sharp corners | 0, measured with Jolt's rounded ones |
| Crate of 2 t that slides into someone at 4 and 8 m/s | Stopped dead | Shoves them along, 86 mm deep at most |
| 3,302 hard hits by a 20 kg crate at up to 9 m/s | Not measured | Nobody moves over 5 cm, at most 30 mm deep |
| Gate 8: 84 stands beside the stacks, 60 at sea | 0.0 mm, 0.2 mm | 0.0 mm, 0.2 mm |

"Flung" means from under 2 to over 2.5 m/s in one step. What is still open: [REQ-people-and-loose-things](../requests/REQ-people-and-loose-things.md).
