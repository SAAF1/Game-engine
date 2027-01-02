# gate
A lever that opens a gate: the smallest game on [`eng-rules`](../../crates/eng-rules/README.md), and a pattern for the next one. Step 3 of [Rules](../../docs/specs/GAME-RULES.md).

- [`scene/gate.scenario.ron`](./scene/gate.scenario.ron) is the world: a field, a gate, a lever and two people.
- [`scene/gate.game.ron`](./scene/gate.game.ron) says what things in it mean: who plays, which thing is the lever, how near one has to stand, how far the gate swings. Every name in it is looked up when it is loaded, and a gate that can't swing is refused.
- [`src/lib.rs`](./src/lib.rs) holds the rules, under 100 lines. They order nothing but [`Turn`](../../crates/eng-sim/README.md).
- [`tests/gate.rs`](./tests/gate.rs) has the angles, the counts and the steps, worked out before the rules were written by an agent that never saw them.

`Turn` counts from where a thing is now. So the gate takes no order while it moves, or it would end up askew.

Nothing shows it in a window yet: that comes with the controls.

Known gap: if something else takes the gate away, a press still counts as an opening. The order itself lands in `missed()`.
