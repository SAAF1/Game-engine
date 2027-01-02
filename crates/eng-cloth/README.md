# eng-cloth
A net of points that hangs, fills and flaps like cloth, and the same one point wide: ropes, cables, chains. **It is for the eye only:** no simulation reads it, and a cloth's push on a ship or a tent comes from elsewhere. It knows nothing of Bevy. Steps A3 and A4b of [Wind, cloth and rigging](../../docs/specs/WIND-AND-CLOTH.md), which says why they are built this way.

| Need | Use |
|---|---|
| A piece of cloth: points, size, weight, how hard to bend and pull askew | `Sheet`, or `Sheet::canvas` |
| The cloth that moves. Impossible sheets are refused, with the reason | `Net::new` |
| Tie a point, carry it along, untie it | `Net::hold`, `Net::let_go` |
| One step of 1/60 s | `Net::step` |
| What acts in this step: gravity, even pressure, the air at each place, poles, rounds | `Around`. Ask for the wind anew in every step |
| Where the points are | `Net::places` |
| How a rope, a cable or a chain is made, from a [`*.line.ron`](../../assets/lines/) file | `LineKind::read`, then `line` with the density and stiffness of its material |
| A line that moves. Hold, let go, step and places are as for a net | `Rope::new` |
| What it lies on, also a deck that rocks | `Around::floor` |
| A tight line that was cut: how fast the free end springs back | `Rope::spring_back` |
| Torn in the middle, it is two | `Rope::tear` |
| Whether it lies still | `Rope::resting`. It wakes by itself |

## How it works
1. Every point goes on as before, pushed by gravity, pressure and the air **as it feels it**, its own motion included.
2. Cloth that is bent or pulled askew goes back a little, once a step.
3. Then come the rounds, 8 unless told otherwise. Each pulls every thread back to its length, from edge to edge **as a whole** ([`thread.rs`](./src/thread.rs)). Threads only pull: a slack one does nothing.
4. Points that got into a pole go back out, on the side they came from ([`pole.rs`](./src/pole.rs)). That also has the last word.

Cloth takes air along, which can weigh more than the cloth. It makes a flag beat slower. How much is a chosen number between published ones (`TAKEN_ALONG`), not a measured one.

A rope does the same in another order ([`rope.rs`](./src/rope.rs)): the 8 rounds become 8 small steps of one round each, and more while its end is faster than that can follow. It bends as its strands do, worked out for all points at once ([`stiff.rs`](./src/stiff.rs)), lies on a floor and rubs on it. Ties that are further apart than the line is long stretch it by just as much, and it lies still at that length. A tie that changes its speed by more than 50 m/s in one step was put there: the line comes along and isn't thrown. What makes a rope a chain is only its numbers. Once it lies still it only looks whether the wind, the floor, a pole or a tie has changed.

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

Ropes, by `tests/thin.rs` and `tests/taut.rs`, also written beforehand by other agents: hemp of 4.6 m torn at 65 m/s, 10 m of steel cable at 29, 5 m of chain at 15.

| What | Wanted | Measured |
|---|---|---|
| How far a hanging rope, cable or chain is off the book's curve | 3 % of its length | 0.1 % |
| Energy after the tear | Never more than it got and its fall brings | 91 to 98 % of it after one step, then less |
| Worst stretch, 10 to 400 points on 1 to 10 m | Half its length | 2 % up to 64 points, 5 % with more |
| Ties 0 to 5 % further apart than it is long | No more stretch than that, at rest after 2 s | 0.05 % more, 1.1 to 1.9 s |
| A stiff line held like a shelf, against the sum for a beam | | Sinks 1.3 times as far with 10 points, 1.1 with 20, 1.0 with 64 |
| Slower than 5 cm/s, never touching anything | After 12 s | After 7.5 to 11.6 s |
| 20 torn ropes of 16 points over flat ground, one core in the cloud | 0.07 ms a step for a simpler trial | 0.2 ms |
| One of 20, 100, 200 or 400 points while it whips | | 0.01, 0.1, 0.3 and 1 to 2 ms |
| The same at rest | Nothing | 0.001 ms |

## Limits
- A flag of 1 m with 19 x 15 points has very light points. In hardly any wind, and from 15 m/s on, 8 rounds are too few: give it 16. `tests/small.rs` holds that.
- `Sheet::canvas` is one preset for tests. When things in scenes get cloth, its numbers belong to their material in [`assets/materials`](../../assets/materials/), not to a list here.
- Only points stop at poles. A pole thinner than the gaps between points can slip through between them, and a thread can cut the corner of one.
- A pole that moves further than its own radius in one step can leave a point on the wrong side. Work in the space of the ship that carries both.
- Cloth slides on poles without rubbing, and passes through itself and through people.
- A flag that hangs perfectly flat in a perfectly even wind stays flat, as the sums say. Any gust starts it.
- The air taken along is heavy in all directions, also edge on, where real cloth slips through.
- **A whip cracks too softly.** Towards its thin end the speed grows 1.5 times for hemp; a sum with very small steps gives 2.0. Nothing is tuned to hide it.
- **A rope's brake is chosen, not real** (`WASTED`, `MOST_WASTED`, `STICKS`): with air and bending alone, 4.6 m of hemp still swings at 7 m/s after 10 s and at 0.7 after two minutes. The brake ends the slow swinging and takes at most 1.8 m/s from the whip in a second. Nobody has measured a real one well. Slack that is still tied at one end falls at only 0.83 to 0.85 g because of it. What falls free isn't braked.
- **Rest within 12 s holds for the plan's lengths.** 20 m take 13 to 17 s, 50 m 20 to 27 s, and a cable of only 8 points 12.4 s.
- A rope stretches only as its ties ask, and by nothing if a pole pushes a tight one aside. It rubs on no pole. It passes through other ropes. Cloth doesn't lie on a floor yet, only ropes do.
- A rope looks at three of its points in each step while it rests. So a 60-point one may notice after 20 steps that the floor under one point has gone.
- A tight rope whose tie moves to and fro gets slack and tight in turn, and then its middle is much faster than the tie, as a real one's.
- A rope over the edge of a ledge can twitch for long: only its points lie on a floor, not what is between them.
