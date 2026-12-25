# Milestone 2: the ship and shore scene

- **Status:** IN PROGRESS
- **Owner:** Sim lane
- **Owns:** `scenarios/m2*`, `crates/eng-sim/`
- **Depends on:** [the look plan's spec](https://github.com/SAAF1/Game-engine/blob/m1/plan-ahead/docs/specs/SPEC-M2-one-breathtaking-scene.md), and #28, which this branch (`m2/decision-scene`) starts from

## Goal
The scene Milestone 2 is judged on, with stand-ins that the look jobs swap out one line at a time.

## Done when
- [x] Three fixed views: the ship from the water, on deck at eye level, the shore without a ship
- [x] Low sun, noon and overcast, with `--light sunset`, `noon` or `overcast`
- [x] Every stand-in marked in `scenarios/m2.scenario.ron`, with the line that replaces it
- [x] View A fits the whole rig, 22 m high
- [ ] Every stand-in replaced

## Where it stands
She sails west-southwest at almost 4 m/s along a shore to port, so the low western sun strikes her starboard side at an angle. `push`, a new field, stands in for her sails.

**Wind:** 8 m/s (mean at 10 m) towards 210 degrees, over her starboard quarter and slanting onto the shore, as decided by the coordinator. It is two constants in `tests/scenes.rs`, and both seas follow from them. The sea floor goes down to -8 m for shallow water (L8b).

Each swap was tried on 2026-12-25 with the other branch merged locally. Pictures: `sim/m2-*.jpg` on `m1/evidence`.

| Stand-in | Swap | Tried |
|---|---|---|
| Sea | `sea: "m2_breeze_wind.sea.ron"` | Works with L7. Same ship, up to 7 degrees of heel |
| Sky | one more line, `look: "../assets/looks/sea.look.ron"` | Works with L2 |
| Wake, mirror | none; the mirror still needs `ENG_MIRROR=1` | Works with L8a |
| Ship | Use `m2_detailed.scenario.ron`, after `npm run detailed-ship` in `tools/cooker` | Works with PR #25 and L2 together, and with her rig and sails from PR #30: [view A](https://raw.githubusercontent.com/SAAF1/Game-engine/m1/evidence/sim/m2-rigged-a.jpg), [view B](https://raw.githubusercontent.com/SAAF1/Game-engine/m1/evidence/sim/m2-rigged-b.jpg) |
| Shore, boathouse | `shape: FromModel` and `model` in their lines | Assets is making both to this outline, ground and sea floor included (`m2/l11c-shore`) |
| Man | `model: "../assets/cooked/public_man/public_man"` in his line | The field is there. Characters is drawing it on `m2/l12-people` |

## Open
- **She heels too far on the wind's sea:** 17.2 degrees within 30 s, and `the_ship_sails_along_the_shore` allows 15. The limit stays. Not the cause: the swell (without it 15.6), the push (she doesn't roll in calm water), missing sails (without them 17.7). Lying still in the same sea she reaches 7.4. Her roll period is 7 s, and with the sea on her quarter many waves reach her at nearly that pace. Next idea: a moving keel resists rolling, which the hull forces leave out.
- **`m2/together`** has every branch merged with this scene. Its merge commits say how each clash was solved. Pictures: `sim/together/` on `m1/evidence`.
