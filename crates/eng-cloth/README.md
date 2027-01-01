# eng-cloth
A net of points that hangs, fills and flaps like cloth. **It is for the eye only:** no simulation reads it, and a cloth's push on a ship or a tent comes from elsewhere. It knows nothing of Bevy. Step A3 of [Wind, cloth and rigging](../../docs/specs/WIND-AND-CLOTH.md), which says why it is built this way.

| Need | Use |
|---|---|
| A piece of cloth: points, size, weight, how hard to bend and pull askew | `Sheet`, or `Sheet::canvas` |
| The cloth that moves. Impossible sheets are refused, with the reason | `Net::new` |
| Tie a point, carry it along, untie it | `Net::hold`, `Net::let_go` |
| One step of 1/60 s | `Net::step` |
| What acts in this step: gravity, even pressure, the air at each place, poles, rounds | `Around`. Ask for the wind anew in every step |
| Where the points are | `Net::places` |

## How it works
1. Every point goes on as before, pushed by gravity, pressure and the air **as it feels it**, its own motion included.
2. Cloth that is bent or pulled askew goes back a little, once a step.
3. Then come the rounds, 8 unless told otherwise. Each pulls every thread back to its length, from edge to edge **as a whole** ([`thread.rs`](./src/thread.rs)). Threads only pull: a slack one does nothing.
4. Points that got into a pole go back out, on the side they came from ([`pole.rs`](./src/pole.rs)). That also has the last word.

Cloth takes air along, which can weigh more than the cloth. It makes a flag beat slower. How much is a chosen number between published ones (`TAKEN_ALONG`), not a measured one.

The same inputs give the same bits. It uses nothing but `+ - * /` and roots.

## Measured
`tests/expected.rs` was written from the plan by an agent that didn't see the solver. `cargo bench -p eng-cloth` prints every row.

| What | Wanted | Measured |
|---|---|---|
| Depth of the arc under even pressure, and of the hanging chain, 19 points across | Within 10 % at 8 rounds, 3 % at 16 | 0.3 % and 0.2 %, already at 4 rounds |
| The same with only 1 % of slack, where stretch shows most | The same | 0.5 % and 0.2 % at 8 rounds, 0.4 % and 0.2 % at 16 |
| Worst stretch of a sail in a 10 m/s wind, 8 rounds | Under 6 % | 4.3 %, in the jerk when a slack sail fills. Full, it is 0.6 % |
| The same for flags of 2 and 3 m, 1 to 25 m/s | Under 6 % | 0.5 % |
| The same for a flag of 1 m, 3 to 10 m/s | Under 6 % | 3.6 %. At 1 and 15 m/s 7 to 8 %, at 25 m/s 30 %: see the limits |
| A flag's beat x length / wind speed, flags of 1 to 3 m, 1 to 25 m/s | 0.1 to 1 | 0.22 to 0.74 |
| A sail of 19 x 15 points, one core of a Mac that also did other work | 0.15 ms a step in the plan | 0.09 ms |
| 12 sails | 1.8 ms in the plan | 1.1 ms |

## Limits
- A flag of 1 m with 19 x 15 points has very light points. In hardly any wind, and from 15 m/s on, 8 rounds are too few: give it 16. `tests/small.rs` holds that.
- `Sheet::canvas` is one preset for tests. When things in scenes get cloth, its numbers belong to their material in [`assets/materials`](../../assets/materials/), not to a list here.
- Only points stop at poles. A pole thinner than the gaps between points can slip through between them, and a thread can cut the corner of one.
- A pole that moves further than its own radius in one step can leave a point on the wrong side. Work in the space of the ship that carries both.
- Cloth slides on poles without rubbing, and passes through itself and through people.
- A flag that hangs perfectly flat in a perfectly even wind stays flat, as the sums say. Any gust starts it.
- The air taken along is heavy in all directions, also edge on, where real cloth slips through.
