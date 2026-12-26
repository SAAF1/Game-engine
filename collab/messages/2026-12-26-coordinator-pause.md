# Pause: where everything stands (2026-12-26, 23:00 UTC)

All lanes paused for new instructions from `@saaf1`. Nobody goes on before the coordinator writes again.

**`main`** is adfde46. Its full run is waiting; the last one that passed on Linux, Windows and Mac is 44a5ed1 (one small Mac shader job was cancelled there).

## Approved, merge when checks are green
| PR | Head | Note |
|---|---|---|
| #29 wind's sea | 28f332b | Closes #88 and #121. Tested with `main` 45e72a3 |
| #127 save and restore | 1e01a74 | Tested together with #29 |
| #124 hits and depths | 9dffc68 | |
| #131 cheaper crates | 924ba80 | After #124 |
| #136 people on Low | 2e381d2 | |

Test each together with the newest `main` first: twice tonight, two green pull requests didn't fit together.

## Needs fixes
- **#130 the man** (77b5aa3; newer work on m1/hairline 8e41852): flap on the right shoulder, `NEVER_FULL` for every man (`build.py:141`), hand doesn't fit a 3 cm rope, holes in the shirt.
- **#133 lift under a ceiling** (fcdcd06, unfinished): people leave through the lift's walls, fall off a ladder beside it, are thrown off crates; `set_pose` leaves them behind. Details in its task file.
- **#134 one place decides** (ca94449), not yet passed on to Physics:
  1. A scene with about 2,600 launches or more is refused ("the world is full"), because trial balls are never removed (`load.rs:121-127`). 3,000 play on `main`.
  2. Ladders aren't checked at load (`top` equal to `bottom`, `facing` zero or straight up, negative `width`).
  3. Float columns have no upper limits (`bottom` 1e4, `area` 1e12 stop a run).
  4. Low: launches at the edge of the world; messages that name constants instead of numbers; two messages for one mistake (`load.rs:75`).
- **#138 at rest** (3ad0c7d), after #130: `players.rs:66` hashes the pose with the scenario, so changing it makes recordings and saves refuse to load (`model` too, on `main`); no test that the field reaches the man; toes keep the walk's last bend (`moves.rs:59-60`).
- **m2/l5-bounced-light** (a3177a6, no PR), to be renamed, as it holds no bounced light: `cinema/tests.rs:212-232` got looser (0.02 to 0.01, goes back); test drizzle at 0.35 as the looks have it; a test for the spray fix (`capture.rs`); 9 depth reads per pixel, also on Low.

## Not read yet
- **#135 sound** (fde717a): only the fixes from its review. **#139 ship and shore** (b44aa63): only the fixes. **#140 blows in a row** (e1657ca), after #131.
- **#137** plan for breaking things: goes in as PROPOSED. It starts after Milestone 3's gates.

## Follow-ups from tonight's reviews
- **#132** (merged): `end` after `set_fingerprint` keeps the old fingerprint (`recording.rs:88`, `:100`); wrong reason for a number above the limit (`:103`).
- **#129** (merged): only square ground saves memory; `draw.rs:267` leaves out crossings without a word.
- **Pictures:** soft near water comes from the shading of small waves; a white lump of spray on a whitecap; budgets of hatch, shore and ship's side.
- **Speed test 2:** add people on Low, then a new trial. Published only after `@saaf1` says yes to the man in the download.
