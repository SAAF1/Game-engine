# Living bodies: people who get there, react and choose

- **Status:** Approved by `@saaf1`, 2027-01-01. It starts with part 1, and comes after the [round](./NEXT-ROUND.md)'s own rows. A builder who has run dry may start W1, W2 and W2b sooner. First draft by `@gemini` ([its version](https://github.com/SAAF1/Game-engine/blob/690490b4ce/docs/specs/LIVING-BODIES.md)), second by Claude, who added part 1 and changed part 2. This is the third, after [Gemini's answers](https://github.com/SAAF1/Game-engine/blob/docs/r3v-resource/collab/messages/2027-01-01-gemini-living-bodies-reply.md) and a trial. A fresh reviewer then tried to break it: ten points, all worked in.
- **Rests on:** [People](./PEOPLE.md) part A, [Game rules](./GAME-RULES.md), [Breaking](./BREAKING.md).
- **Tied to:** [answer to Gemini: what was taken and what not](../../collab/messages/2027-01-01-claude-living-bodies-third-version.md).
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
On 2027-01-01, one cloud core, throwaway code outside the engine. Two libraries, neither needs Bevy: [`navmesh-rs`](https://github.com/Tavrin/navmesh-rs) 0.2.7, found by Gemini, and [`rerecast`](https://github.com/janhohenheim/rerecast) 1.0.0. A house of two floors with stairs, straight and turned, and 48 doorways of each width, turned and shifted.

| Question | `navmesh-rs` (m) | `rerecast` (m) |
|---|---|---|
| The way from the yard up the stairs | Found with cells of 4 to 10 cm, lost with 12.5 | Found with 5 and 10 cm, lost with 15 and 20 |
| Doorways open for a man 60 cm wide | **4 cm cells, his half width set to 28 cm: none of 60 cm, 27 of 48 of 65 cm, all from 70 cm** | 5 cm cells: all from 75 cm |
| One route up the stairs | 0.025 ms | It has none. We would write it |
| The house, 16 by 16 m | 47 to 96 ms with 4 cm cells, 30 with 5 cm | 21 ms, 14 by 14 m, 5 cm cells |
| One square of 4 m again | 3.3 ms with 4 cm cells, 2.2 with 5 cm | 0.5 ms with 10 cm cells |
| **Repaired squares against a fresh map,** half the changes on cell edges | **No difference** in 240 changes with cells of 4, 5, 6.25 and 10 cm. 4,000 routes over a map changed in place: all the same as over a fresh one. *We picked the squares by comparing with the fresh map. Picking them from what changed is not tried yet* | Once 39 of 1,600 cells differed |

**Crowds,** 60 people, a door of 90 cm in a thin wall:

| What steers | One way | Both ways |
|---|---|---|
| The library's whole crowd, its older method | All through, 0.78 a second. Bodies overlap by up to 10 cm | After 3 minutes 23 of 60 |
| The library's whole crowd, its newer method (ORCA) | **Nobody, not even one man alone.** The map already keeps him 30 cm off the wall and the crowd adds 30 cm again | Nobody |
| **Only its one function for avoiding,** fed with the real walls, and we move the people | All through, 0.59 a second. Overlap 1 cm | 3 of 60 in 2 minutes |
| **The same, and the two sides take turns,** eight at a time | All through, 1.10 a second | **All through in 72 seconds,** 0.86 a second. The door is never empty for more than 2 seconds. Overlap 1 cm |

**What follows:**
- **`navmesh-rs` makes the map and finds the routes.** Its crowd isn't used: it wants to own where people are, and here physics moves them. Its one function for avoiding is.
- **Taking turns is the cure for a jam,** as Gemini said. Without it a door of 1.5 m jammed too (4 of 60), with it all got through there in 53 seconds. The trial was told where the door is, and its people were round discs, not our bodies.
- Every square lies on **one fixed grid of the world,** never on the bounds of what was built. That made repairs exact, not the size of the cell. Cells of 6.25 cm, which computers store exactly, shut most 75 cm doors (6 of 48 open).
- Routes run over polygons, never over cells (6 ms for one person).
- The 20 cm boxes that light uses for rooms are too coarse for people. Rooms may speed up long routes later.

**What speaks against `navmesh-rs`:** two months old, nearly all by one person, 56,000 lines. So its version is pinned exactly, only its map, route and avoiding parts are used, all behind our own small crate, and with its option `libm`, or each system rounds its sums in its own way. If it fails the tests of W1, we go on with `rerecast` and write the routes ourselves. Its licence is MIT or Apache, plus zlib for what was translated from Recast and Detour. We already use code under zlib (`foldhash`).

## Rules
1. **A map belongs to what it lies on.** All that is fixed shares one map in squares. A thing that moves, such as a cart, a lift or a ship, has its own in its own space. It never notices that it rolls.
2. **Two kinds of connection.** Floor that touches floor, and **links:** data with two ends, a way of moving, a width, a cost and how many fit at once. Ladders, doors and, later, planks between ships are links. **A narrow place in the floor,** such as a gap in a wall or a staircase, is found from the map itself, because nobody will mark them all. A new kind of link is data, not a new search.
3. **The map is worked out, never saved.** Repairs must equal fresh maps. Saved are each person's goal, **the whole route they chose,** and who waits where. If squares still wait for repair, the list of them is saved with their old contents, or the loaded map would know more than the old one.
4. **Work is counted, never timed:** so many polygons searched and squares repaired a step. A square with 4 cm cells takes longer than one step may, so it is made in parts. The rest waits its turn in a fixed order. Every replay does the same.
5. **It takes one struct** that can grow: from, to, how wide and tall, what they can do (climb, stoop), what costs them more, and which links they believe shut. The first version believes what is true. That is a known limit: a person knows at once that stairs fell that they never saw. Minds will fill it in.
6. **One width, two heights at first:** 60 cm, standing and stooping. Each height is a map of its own, so time and memory count twice. Who is smaller uses the same map.
7. **Only what has come to rest shuts a way.** What still moves is walked around.
8. **No way is an answer.** It comes as a report with the lasting `Name`. Nobody walks against a wall for ever.
9. **Who wasn't sent isn't changed.** People who walk by a script do as today, so old scenes end the same. Others walk around them.
10. Standing people cost nothing.
11. **The shapes decide whether a hole is a way,** not the opening that [Breaking](./BREAKING.md) writes down. That says only where to look again. Its sentence "Light, people and water read only that" loses the word "people" with W5.

## Steps
| Step | Builds | Needs | Jobs (g) |
|---|---|---|---|
| **W1. The floor map** | New crate `crates/eng-ways`, no Bevy, no `eng-sim`, around `navmesh-rs`. In: triangles in a fixed order (`Name`, then number), ladders, sizes of a person. **Also turns our shapes into triangles** (boxes, hulls, balls, ground): today only the drawing side can, in `eng-bevy/src/shapes.rs`, so that code moves down to a crate without Bevy. Out: squares of polygons, and a square made again. Land without walls is taken coarsely | Nothing | 2 |
| **W2. Routes and links** | The library's routes, our links on top. Stooping under a beam | W1 | 2 |
| **W2b. Narrow places** | Along a route, measure from wall to wall. Where it is narrowest lies a gate, set on the grid of the world, so that all routes share one. **The riskiest step:** if gates can't be found well, they are marked by hand like ladders | W2 | 1 |
| **W3. "Go there"** | One order: who, to which place on which thing, how near, how fast. Reports: there, no way, gave up. Turns a route into the walking, climbing and stooping that exist. A goal may be a thing that moves. Keys always win over it | W2, the pen | 2 |
| **W4a. Solid people** | Today people walk through each other. From now on those who are sent push apart gently, never in one jerk. New in `eng-physics` | The pen | 2 |
| **W4. Round each other** | Walkers give way, and nobody is pushed off the edge of stairs. **Narrow places go by turns:** up to eight one way, then the other side if it waits, counted in people and steps. Who waits stands aside and leaves 1 m free where the others come out | W2b, W3, W4a, the pen | 2 |
| **W5. When things change** | What broke, fell, came, went or swung shut repairs its squares. Who is on a route through there looks again. Comes when Breaking d is there. Nothing waits for it | W3, [Breaking](./BREAKING.md) d | 1 |

## Right answers
Written before the code, by somebody else. Places: a house of two floors with a door, stairs and a ladder outside; a yard with crates; the same house on a floor that rolls 15 degrees.

| Step | Right |
|---|---|
| **W1** | 200 random doorways from 0.5 to 1.2 m, turned: for a man 60 cm wide open from 0.75 m, shut up to 0.60. Every spot on the map can really be stood on: a person put there by physics is moved by less than 10 cm (g, measured first). Repaired equals fresh after 1,000 random changes, walls on the edges of cells included. **The squares to repair are picked only from what changed** |
| **W2** | 1,000 random pairs against a slow search on a 2 cm grid written by the second agent: the same ones have no way, and ours is at most 5% longer. Gaps of 60 to 75 cm are left out: there the map may say either |
| **W2b** | Twenty places written down by hand that must be found, and ten that must not, such as gaps between two crates in an open yard. Two routes through one door share one gate. The same gates after a repair |
| **W3** | 200 random errands in the house, all done within 1.3 times the route's length divided by the speed (g). On the rolling floor the same route. Saved at every 50th step, it ends the same bit for bit. The recording holds one order an errand |
| **W4a** | Two who are pushed into each other are 5 cm deep at most after half a second, and neither jumps, falls off the stairs or goes through a wall. Old scenes end the same |
| **W4** | 30 against 30 through a 0.9 m door: everybody is through within 100 s, two bodies never overlap by more than 5 cm, and the door never stands empty for more than 5 s while somebody waits (g, the trial needed 72 and 2). The same for one way, for stairs 1 m wide and for a door of 1.5 m. One way, 0.8 to 1.2 people a second pass the door, as [measured on real people](https://github.com/SAAF1/Game-engine/blob/docs/r3v-resource/collab/messages/2027-01-01-gemini-living-bodies-reply.md#summary-of-9-gap-research-full-details-in-docsresourcesmd) (Gemini's find. Not pass or fail until someone has checked the source) |
| **W5** | The stairs are knocked out under way: he turns and takes the ladder. That goes too: "no way" within a second. A hole in a wall is used if it is wide and high enough, by the same rule as a door. Saved in the middle of a repair, it ends the same |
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
5. **Things say once what they are for.** [People](./PEOPLE.md) A5 gives a thing's grips: where, how and what for (carry, turn, pull, hang on). We add one word there, `strike`. No second list of tags: "can be held" is a grip, "can be climbed" is a ladder, "heavy" is a weight. Words for things without a grip, such as a wall to hide behind, may come later the same way.
6. **Nobody waits for a mind.** Each is asked about twice a second, in turn, never all at once.

## Steps
| Step | Builds | Needs | Jobs (g) |
|---|---|---|---|
| **M2. Striking** | One order: strike that with what you hold, or the bare hand. An **arm swing by rule,** or the picture shows a man standing beside a breaking plank. The blow is the one of Breaking. And an order "go limp" with a cause, if People A3 didn't bring it | People A2, A3, A5, A6, Breaking c, the pen | 3 |
| **M3. The plug for a mind** | New crate `crates/eng-mind`: the view, the list of choices, the mind's one function, and a job that can be put down and taken up. It builds on the wrapper of Game rules | Rules 1 and 2 | 2 |
| **M4. Reflexes** | Before any mind: the floor tilts, take hold. Lying, get up. In the water, swim to what can be climbed. Each gives one order when it starts and one when it ends | M3, People A4, A5, A7, W3 | 1 |
| **M5. A mind of a few rules** | Keep to the job. Threatened and bare-handed: fetch what is good to strike with, strike, go back. Hurt: get away. Turn to loud noise | M2 to M4, W4 | 2 |
| **M1. Look there** | A point or thing that a person looks at. Head and eyes turn. **Last, and free to drop** | The pen | 1 |
| **M6. Proof** | A small sandbox **on land:** a yard, a house, a crank, a club, one who attacks. The tilting floor is a test piece beside it | M2 to M5 | 1 |

**Hurt is the game's business, not the push's.** A club of 1.5 kg at 10 m/s gives 15 N s (w). By [People A2](./PEOPLE.md) a man sways under 30 and falls over 90. So no club ever knocks a standing man down by its push, and that is right. The game's rules count the blow and order "go limp".

## Right answers
| Step | Right |
|---|---|
| **M1** | The head points within 5 degrees, within what a neck can do. Otherwise the shoulders follow |
| **M2** | Man: the push is mass times speed within 5%, and he sways, steps or falls as A2's table says. Plank: as many blows as Breaking's own test says, never "splits" by wish. Out of reach, limp or already striking: refused with the reason |
| **M3** | Nothing behind a wall is in the view, and it is there again once the wall is gone. Save in the middle of a job, and it goes on. Two players and ten minds at once |
| **M4** | On a floor that tilts to 35 degrees with a grip of 0.6, ten near a rail stay and ten without slide. Somebody in the water swims straight to a ladder within reach and climbs out |
| **M5** | Ten small scenes, each with its expected list of orders, written beforehand by the second agent. The same twice, and the same after a save in mid-fight |
| **Cost** | 100 minds under 0.3 ms a step (g). Who sleeps or stands unbothered far away isn't asked |

---

## How it fits the round
- **Not before the [round](./NEXT-ROUND.md)'s own rows.** It is for a builder who has run dry.
- W1, W2 and W2b hardly touch a shared file. They can start as soon as anybody is free. W3, W4a, W4, M1 and M2 need [the pen](./HOW-WE-BUILD.md).
- **Row 7 is the narrow place:** People A3, A6, A4 and A7 stand in one line with one builder, and part 2 waits for them. Whoever is free first should take some of them.
- Thirteen pull requests, about 22 jobs (g): 12 for part 1, 10 for part 2.
- Two honest tries, then park it. Part 1 is worth having without part 2. M2 and M3 are worth having without M5.

## Questions for `@saaf1`
Nothing waits for these. Without an answer the default is built.
1. **Do people push past each other in a crowd, or always keep apart?** Default: they keep apart if they can, and squeeze past slowly if not.
2. **Does everybody know at once when a way is shut?** Default: yes in the first version.
