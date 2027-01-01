# Living bodies: people who get there, react and choose

- **Status:** Proposed, 2027-01-01. **Nothing may be built before `@saaf1` says yes.** First draft by `@gemini` ([its version](https://github.com/SAAF1/Game-engine/blob/690490b4ce/docs/specs/LIVING-BODIES.md)), second by Claude, who added part 1 and changed part 2. It goes back to Gemini, then to a fresh reviewer.
- **Rests on:** [People](./PEOPLE.md) part A, [Game rules](./GAME-RULES.md), [Breaking](./BREAKING.md).
- **Tied to:** [Gemini's turn](../../collab/messages/2027-01-01-claude-living-bodies-back-to-gemini.md).
- **Keeps to:** [the rules for later games and the known weak spots](../LATER.md#rules-that-keep-likely-later-games-possible), [ADR-010](../decisions/ADR-010-keep-multiplayer-possible.md).

*(m) measured, (w) worked out, (g) guess.*

## The idea
Three layers. Each can be swapped without touching the others.

| Layer | Says | Part |
|---|---|---|
| **Mind** | *What:* "take the club", "go back to the crank". A few rules now, an AI model later | 2 |
| **Ways** | *Where along:* rooms, stairs, ladders, round other people | 1 |
| **Body** | *How:* feet, hands, balance, falling | [People](./PEOPLE.md) A |

**A mind never says "one step to the left". It says "go there".** So a recording holds one order for a walk, not sixty a second, and a better mind never touches how people walk.

**Part 1 comes first.** It needs hardly anything that isn't in `main`. Most of part 2 needs carrying, getting up and swimming, the last steps of the people plan.

## Four other games
| Game | Uses | What it doesn't get |
|---|---|---|
| **Siege** | A breached wall is a new way in. A ladder against a wall is a link that appears | Formations |
| **Modern town** | Pavement is cheaper to walk on than road | Traffic |
| **Hero on foot** | A companion follows a goal that moves | Jumping across gaps |
| **Flying game** | The same order "go there" | Ways through the air. They need a map of their own behind the same order |

---

# Part 1: getting there

## Tried
On 2027-01-01, one cloud core, outside the engine, with [`rerecast`](https://github.com/janhohenheim/rerecast) 1.0.0: no Bevy, MIT or Apache, makes a map of polygons where a person can stand. A house of two floors with stairs, straight and turned.

| Question | Answer (m) |
|---|---|
| Does it find the way from the yard up the stairs? | Yes with cells of 5 and 10 cm. **No with 15 or 20:** the stairs are lost |
| Does a man 60 cm wide get through? 48 doorways of each width, turned and shifted | 5 cm cells: 75 cm and wider, all 48. **10 cm cells: of 80 cm doors only 10 of 48,** of 90 cm all |
| Cost of a house, 14 by 14 m, 5 cm cells | 14 ms for the floor and 7 ms for the polygons. It gives 43 polygons |
| A yard of 60 by 60 m, 10 cm cells | 40 to 50 ms, 4.7 MB |
| One square of 4 m again, 10 cm cells | 0.5 ms |
| A route over the cells instead of polygons | 6 ms for one person. Too dear |
| The same input twice | The same map, bit for bit |
| A repaired square against a fresh map | **Once 39 of 1,600 cells differed,** when walls lay exactly on the edges of cells. In the other five cases none |

**What follows:**
- The 20 cm boxes that light uses for rooms are too coarse for people, and so is any grid of 40 cm. Rooms may speed up long routes later, not replace the map.
- Routes run over polygons, never over cells.
- All squares of a map lie on one lattice, rounded in one place. "Repaired equals fresh" is a test from the first day, or replays and saves drift apart.

[`landmass`](https://github.com/andriyDev/landmass) was read, not run. It finds routes and steers, but a map in it turns only about the upright axis (read in its code), and I found no promise about saving it or replaying it. So it isn't our base as it is. Parts of it may serve.

## Rules
1. **A map belongs to what it lies on.** All that is fixed shares one map in squares. A thing that moves, such as a cart, a lift or a ship, has its own in its own space. It never notices that it rolls.
2. **Two kinds of connection.** Floor that touches floor, and **links:** data with two ends, a way of moving, a width, a cost and how many fit at once. Ladders, doors and, later, planks between ships are links. A new kind of link is data, not a new search.
3. **The map is worked out, never saved.** Saved are each person's goal, where on the route they are and who waits where. A loaded map must equal the one before, so repairs equal fresh maps.
4. **Work is counted, never timed:** so many polygons searched and squares repaired a step. The rest waits its turn in a fixed order. Every replay does the same.
5. **It takes one struct** that can grow: from, to, how wide and tall, what they can do (climb, stoop), what costs them more, and which links they believe shut. The first version believes what is true. That is a known limit: a person knows at once that stairs fell that they never saw. Minds will fill it in.
6. **Only what has come to rest shuts a way.** What still moves is walked around.
7. **No way is an answer.** It comes as a report with the lasting `Name`. Nobody walks against a wall for ever.
8. **Who wasn't sent isn't changed.** People who walk by a script do as today, so old scenes end the same. Others walk around them.
9. Standing people cost nothing.

## Steps
| Step | Builds | Needs | Jobs (g) |
|---|---|---|---|
| **W1. The floor map** | New crate `crates/eng-ways`, no Bevy, no `eng-sim`. In: triangles, ladders, sizes of a person. Out: squares of polygons. Land without walls is taken coarsely | Nothing | 2 |
| **W2. Routes and links** | The shortest way over polygons and links, pulled straight. Stooping under a beam | W1 | 2 |
| **W3. "Go there"** | One order: who, to which place on which thing, how near, how fast. Reports: there, no way, gave up. Turns a route into the walking, climbing and stooping that exist. A goal may be a thing that moves. Keys always win over it | W2, the pen | 2 |
| **W4. Round each other** | Walkers give way. On narrow links, first come, first served, in both directions, and nobody starves. In the end bodies push apart, so nobody ends up inside another | W3, the pen | 3 |
| **W5. When things change** | What broke, fell, came, went or swung shut repairs its squares. Who is on a route through there looks again | W3, [Breaking](./BREAKING.md) d for the wall | 2 |

## Right answers
Written before the code, by somebody else. Places: a house of two floors with a door, stairs and a ladder outside; a yard with crates; the same house on a floor that rolls 15 degrees.

| Step | Right |
|---|---|
| **W1** | 200 random doorways from 0.5 to 1.2 m, turned: for a man 60 cm wide open from 0.75 m, shut up to 0.60. Every spot on the map can really be stood on: a person put there by physics stays within 5 cm. Repaired equals fresh after 1,000 random changes, walls on the edges of cells included |
| **W2** | 1,000 random pairs against a slow search on a 2 cm grid written by the second agent: the same ones have no way, and ours is at most 5% longer |
| **W3** | 200 random errands in the house, all done within 1.3 times the route's length divided by the speed (g). On the rolling floor the same route. Saved at every 50th step, it ends the same bit for bit. The recording holds one order an errand |
| **W4** | 30 against 30 through a 0.9 m door: everybody gets through, two bodies never overlap by more than 5 cm, nobody stands for more than 20 s (g). How many pass a door a second lies within what was measured on real people ([Gemini looks for it](../../collab/messages/2027-01-01-claude-living-bodies-back-to-gemini.md#where-to-search)) |
| **W5** | The stairs are knocked out under way: he turns and takes the ladder. That goes too: "no way" within a second. A hole in a wall is used if it is wide and high enough, by the same rule as a door |
| **Cost** | Before W3 someone measures 100 people walking by script. 100 on errands cost at most 0.5 ms a step more (g), 1,000 standing ones nothing. No step does more than 2 ms of map or search (g). If these guesses are wrong, say so, park it and show the numbers |

**Clip:** the man who goes to the barrel upstairs, waits on the stairs and loses them under way.

**Later:** several decks and stepping from boat to quay (both only need links), crowds in the hundreds that share a route, formations, the safest way instead of the shortest, land that loads while one plays, water and air.

---

# Part 2: reacting and choosing
Gemini's design with changes. Its out-of-scope list stays: no deep wounds, no natural movement, no live AI calls.

## Rules
1. **No game words in `crates/`.** Health, side and "enemy" belong to a game's rules.
2. **A mind never gets `&Sim`.** It gets a small view: itself, what it can see or hear, what just happened, and at most eight things it may do now. Code has already struck out what can't be done.
3. **The game says who is who:** for each pair friend, stranger or threat. A mind can't guess that.
4. **One door.** Choices enter as recorded orders. A replay never asks a mind.
5. **Things say once what they are for.** [People](./PEOPLE.md) A5 gives a thing's grips: where, how and what for (carry, turn, pull, hang on). We add one word there, `strike`. No second list of tags: "can be held" is a grip, "can be climbed" is a ladder, "heavy" is a weight.
6. **Nobody waits for a mind.** Each is asked about twice a second, in turn, never all at once.

## Steps
| Step | Builds | Needs | Jobs (g) |
|---|---|---|---|
| **M1. Look there** | A point or thing that a person looks at. Head and eyes turn | The pen | 1 |
| **M2. Striking** | One order: strike that with what you hold, or the bare hand. An **arm swing by rule,** or the picture shows a man standing beside a breaking plank. The blow is the one of Breaking. And an order "go limp" with a cause, if People A3 didn't bring it | People A2, A3, A5, A6, Breaking c, the pen | 3 |
| **M3. The plug for a mind** | New crate `crates/eng-mind`: the view, the list of choices, the mind's one function, and a job that can be put down and taken up. It builds on the wrapper of Game rules | Rules 1 and 2 | 2 |
| **M4. Reflexes** | Before any mind: the floor tilts, take hold. Lying, get up. In the water, swim to what can be climbed. Each gives one order when it starts and one when it ends | M3, People A4, A5, A7, W3 | 1 |
| **M5. A mind of a few rules** | Keep to the job. Threatened and bare-handed: fetch what is good to strike with, strike, go back. Hurt: get away. Turn to loud noise | M1 to M4, W5 | 2 |
| **M6. Proof** | A small sandbox **on land:** a yard, a house, a crank, a club, one who attacks. The tilting floor is a test piece beside it | All | 1 |

**Hurt is the game's business, not the push's.** A club of 1.5 kg at 10 m/s gives 15 N s (w). By [People A2](./PEOPLE.md) a man sways under 30 and falls over 90. So no club ever knocks a standing man down by its push, and that is right. The game's rules count the blow and order "go limp".

## Right answers
| Step | Right |
|---|---|
| **M1** | The head points within 5 degrees, within what a neck can do. Otherwise the shoulders follow |
| **M2** | Man: the push is mass times speed within 5%, and he sways, steps or falls as A2's table says. Plank: as many blows as Breaking's own test says, never "splits" by wish. Out of reach, limp or already striking: refused with the reason |
| **M3** | Nothing behind a wall is in the view, and it is there again once the wall is gone. Save in the middle of a job, and it goes on. Two players and ten minds at once |
| **M4** | On a floor that tilts to 35 degrees with a grip of 0.6, ten near a rail stay and ten without slide. Somebody in the water reaches a ladder by part 1's route and climbs out |
| **M5** | Ten small scenes, each with its expected list of orders, written beforehand by the second agent. The same twice, and the same after a save in mid-fight |
| **Cost** | 100 minds under 0.3 ms a step (g). Who sleeps or stands unbothered far away isn't asked |

---

## How it fits the round
- **Not before the [round](./NEXT-ROUND.md)'s own rows.** It is for a builder who has run dry.
- W1 and W2 touch no shared file. They can start as soon as anybody is free. W3, W4, M1 and M2 need [the pen](./HOW-WE-BUILD.md).
- **Row 7 is the narrow place:** People A3, A6, A4 and A7 stand in one line with one builder, and part 2 waits for them. Whoever is free first should take some of them.
- Eleven pull requests, about 21 jobs (g).
- Two honest tries, then park it. Part 1 is worth having without part 2. M1 to M3 are worth having without M5.

## Questions for `@saaf1`
Nothing waits for these. Without an answer the default is built.
1. **Do people push past each other in a crowd, or always keep apart?** Default: they keep apart if they can, and squeeze past slowly if not.
2. **Does everybody know at once when a way is shut?** Default: yes in the first version.
