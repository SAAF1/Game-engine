# eng-sim
Runs a text scenario (`*.scenario.ron`) and produces a `Frame` per step. No renderer.

**Before you change how people move, act, look or get hurt, or how things are hit and break:** read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

- `Sim` is ocean and physics together: `Runner<World>`. `Runner::with` takes any other physics, ocean and buoyancy.
- `play` runs a scenario and returns a `Report`: every number gates 4, 6, 7 and 8 need, explained in [`metrics.rs`](./src/metrics.rs). `cargo xtask sim <scenario>` prints it.
- The limits, scenes and hulls of Milestone 1's gates live in [`sandboxes/naval`](../../sandboxes/naval/README.md). `cargo test -p naval` tests them. Nothing in here knows about ships.
- `Launch` and `LaunchAt` send off a ball: a shot, a throw, a kick. Old files may still say `Fire` and `FireAt`.
- `Steer` gives an object with a `helm` a new course, and `Drive` sets the share of its `push` that works, from 0 to 1. `Runner::order` takes any event while the scene runs: a launch, smoke, a course. Whoever decides, a player or a rule, uses the same door. Orders that are written into the scene's `events` give the same run again ([`skirmish`](../../sandboxes/skirmish/README.md) does so).
- Without a `sea` a scene is on land, and nothing can float.
- `Frame::splashes` lists what met the water in this step: where, how fast, and how much energy the water took from it. It only looks and pushes nothing. What floats and bobs makes none.
- `Frame::lost` names what fell out of the world: 50 m below the lowest fixed thing. The game decides what happens then.
- `fake::FakeSim` plays **any** scenario with scripted motion: the hull rocks, everything rides along stiffly, people walk, balls fly. Nothing collides and `impacts` is always empty.
- `Object::loose` lets an object hold water ([`eng_ocean::pieces`](../eng-ocean/README.md)). It is off unless a scenario says `loose: ()`.
  - The collision shape and the interior mask of the model say what is wall, room and sea, to half a 20 cm cell: a floor can be 10 cm off, and a thinner opening may be shut. Openings that the shape doesn't have are the `holes` of the model file, which the [cooker](../../tools/cooker/README.md#ships) finds, and any `holes` that the scenario adds.
  - The sea comes in where it stands higher than an edge. A side that meets moving water, or comes down on it, piles it up, and what is fast enough leaps over. It leaps over the top of a side only: what shoots up goes past a hole in it, through which water just runs. `Sim::came` lists what came in during the last step: time, place, speed, width, litres, and whether over an edge or through a hole.
  - The water pushes back on the object one step later, so all of it (`most`) may weigh no more than the object.
  - `pump` takes so many litres a second out: `loose: (pump: 50)`. It takes the lowest water first, and none above the lowest opening, where it runs out by itself. It is 0 unless you say so. That water is gone; nobody sees it leave.
  - `Sim::loose` shows it, `Runner::pour` puts more in. What leaves is in `Sim::flying`, in the world, until it meets the sea. Then it is there once more with `landed`. It flies through everything else, and nobody draws it yet.
- `Sim::time_parts` switches a stopwatch on, and `Sim::parts` then says how long each [part](./src/parts.rs) of the last step took and how many questions the sea was asked. It changes nothing about the run and is off otherwise. `cargo xtask sim --parts` prints it for four fixed scenes.
- `Sim::fingerprint` is one number for how everything is now, with speeds and loose water. The one in a `Report` is about where things were in every frame.
- [`bigger`](./src/bigger.rs) writes a heavier copy of a scene: larger floating models, more people on each.
- A model called `x` is read from `x.model.ron` beside the scenario file.

**Names:** `Sim::register` says what exists and what has gone. Every object and person has a `Name` made from its text, which is never used again, and a sequence number: objects as in the file, then people. The simulation's own lists go by sequence and hold only what they are about. Look a name up where it comes in, never in a loop over a crowd: [`register.rs`](./src/register.rs), [the design](../../docs/specs/COME-AND-GO.md).

**Coming and going:** the orders `Add`, `AddPerson`, `Vanish`, `Away`, `Back`, `Change` and `LetGo` work in a scenario's `events` and live through `Runner::order`. A step carries out its orders in turn, at its start.
- `Runner::answers` says what became of each: done, gone, full, not now and so on. `Refused` is for what is wrong whenever it is asked. That alone stops a scenario. Nothing is added or brought back where it would stick in something solid. Announce a model first with `Runner::announce`, or the answer is `NotReady`.
- What the scenario itself has keeps its place in `Frame::objects` when it goes or is away, and `Frame::gone` names it. Everything born vanishes without a trace, so its place in a list says nothing.
- Whoever follows along asks `Frame::since` with the last step it read: the changes in order, or the whole list if that was too long ago. A `Born` brings its model along.
- `Vanish` takes a text or a `Name`. The name is safer for what is born, as another of the same text may be there by then, and a ball has nothing else. When a spent ball goes is up to the game: physics has room for 10,240 bodies in all.
- `Away` takes the body and leaves the name, which costs nothing per step. A `holder` carries it along, and `Back` lets it go there, thrown if you say so. What a thing holds vanishes with it, unless `drop` is set.
- `Change` gives an object another body in place, with the pieces that came off and the ladders that go along. [What is worked out again and what stays](../../docs/specs/COME-AND-GO.md#how-hard-it-is).

**Joints:** a scenario's `joints`, and the orders `Join` and `Work`, hold two objects together: a hinge, a ball, fixed or a rope. `Add` can bring joints along. [How it works](../../docs/specs/JOINTS.md), and one of each in [`yard.scenario.ron`](../../scenarios/yard.scenario.ron).
- A joint has a name like a thing, and `Vanish` takes it off. It waits while one of its two is away. In a `Change`, each piece names the joints that go along with it, and `lost_joints` those that go.
- `Frame::joints` lists those that hold, `Frame::strained` how far open each is and how hard it held, in the same order. One with a `strength` breaks when it had to hold more. `Frame::broken` tells once of each that went without being asked: where, which way it was pulled and why.
- A joint that was just made, and all that hangs together with it, [bears more for 1.5 s](../../docs/specs/JOINTS.md#what-building-it-changed).
- Careful with `Turn` and `Move` on what joints hold: a post that is turned against two hinges with limits can blow a run up.
- Two joints that contradict each other are a mistake in the scene, and nothing catches it: [a known limit](../../docs/specs/JOINTS.md#what-building-it-changed).

**Things made of pieces:** an object with `pieces: "bench"` is made from `bench.pieces.ron` beside the scenario ([the list](../eng-assets/README.md#pieces-and-what-holds-them)), and the scenario's `materials` names the folder that says what each material weighs. In the file it has `shape: FromModel` and `mass: 0`. Its pieces are its shape and give its mass.
- The order `LetGo` takes off all that holds some pieces, or what is `between` two. Whatever no longer hangs on is a thing of its own from then on, called after the whole with a number, with the motion it had. What is `Static` keeps what hangs on to the ground, and vanishes if nothing does. Of anything else the heaviest part stays.
- Every fastening holds both ways, also one that only lies there: a stone with nothing below it stays up while a plank lies on it that rests elsewhere. Falling by weight (part e) has to see to that.
- **One big thing falls apart in a step,** more only while all of them have no more than 4,096 solids. `Runner::waiting` lists the others, and a save holds them. At most 256 things come off one in a step, and never more than physics has room for (10,240 bodies in all). The rest follow in later steps.
- Physics moves nothing above 10,000 tonnes or below 10 grams. Such a thing is refused by name when it is made. What comes off something fixed moves as if it weighed just that.
- A piece keeps its name, `PieceName`, for good: where it was made and its number there. `Runner::holder_of` says which thing has it now, and `Impact::piece` which one a ball struck. What a piece breaks into is a stretch of it, with a number that is never used again.
- Ladders and joints go along with the piece that is nearest to them.
- 20,000 pieces cost a step nothing more than a plain shape of as many parts. A cut adds 0.7 ms to a step if the thing is fixed, 0.9 if it isn't (Mac, with little else running). Once cut, a save holds which pieces are where, never their shapes.
- Not yet: `Change` refuses such a thing, and a list that the scenario doesn't use can't be added while it runs (`NotReady`).

**Snapping:** the order `Strike` gives one blow at a place, all in the thing's own space. `Answer::Struck` says how the striker goes on. Whoever swings something gives this order. Balls from `Launch` and heavy things that physics moves strike by themselves, see below.
- It leaves a `Scar`: at most four a piece, each with its depth in 8 strips across. The next blow there starts at its bottom. `Runner::left` is the share of the section that is still there.
- A piece at least twice as long as it is wide snaps when less than 12% is left, or when the blow bends it further than the rest bears. It is held where its fastenings are. A blade parts it, something thick takes a bit out.
- A break is a short note, `Snapped`. `Frame::snapped` has those of the step, `Runner::breaks` all of them, `Runner::openings` the holes. The picture is made from the note alone, by [`eng-bevy`](../eng-bevy/README.md#what-breaks-and-lets-go).
- The solids are cut flat and square. The slant and the splinters are only for who draws them.
- A save holds the notes and the scars, and cuts again when loaded.
- At most about 200 bits lie about. Twice a second the smallest that lie still go. Still is meant in the world, so on a moving deck none goes yet.
- 2,000 boards (Mac): a mark adds 0.02 ms to its step, a hole 1.1.
- Not yet: what is less than twice as long as it is wide never breaks, such as a square pane of glass. A blow on the end of a stick leaves no mark, and a load doesn't help to snap it.

**Letting go:** whatever holds a load is stretched or bent like a spring, and letting go sets that free ([rule 10](../../docs/specs/BREAKING.md#10-when-something-lets-go)). [`letting_go`](./src/letting_go.rs) has the sums, one way for all.
- The order `Cut` parts a joint where it says. A joint's `made` says what it is of and how thick. Then it gives by its own stiffness, and its break knows what was stored and how fast the ends spring back. Without `made` all is as before. What is pulled can't have a `strength` above its material's: that is refused by name.
- `Frame::let_go` lists what came apart in this step, joints and sticks alike. Sound, dust and bits only need to read that. A plain `Vanish` isn't in it.
- `Frame::remains` has the ends that stay, at most 200, the oldest go first. A save holds them.
- `Frame::bends` says how far each stick gives under what hangs on it now, and `Frame::swinging` which ones just lost that and swing back. `Frame::bent` puts both together for one moment. Only for drawing: nothing collides with a bent stick.
- [`section`](./src/snapping/section.rs) measures what a piece looks like cut across, so nobody has to say that it is round or hollow. A joint can say it with `Other(area, stiff, half)`.
- Not yet: a blow goes into a hollow piece as if it were full, a load that fades over some time is followed without a swing, a scar doesn't make a stick bend more, and a changed material file isn't noticed when a saved run orders a new joint made of it.

**What strikes what is made of pieces:**
- A striker wider than a piece meets all in its way at once, each by the area it covers (`snapping/front.rs`). `Blow::high` makes it a flat front, such as a car. Without it, it is an edge or a ball.
- What is struck gives way where its fastenings hold less than the blow. Then it comes off whole, with the speed that this gives it. Nothing knocked out is faster than what is left behind it allows.
- **Balls** go through piece by piece, in one step if they are fast enough. What one piece leaves of a ball goes into the next. What they take along is theirs: a slow ball knocks a brick out of a wall that it barely dents.
- **Heavy slow things** strike through the contacts that physics reports, and go on through what they break. One rule holds for both sides (`Runner::answer` in `sim/hits.rs`): what physics moved between the two goes back once, and the push of the blow takes its place. If nothing broke, physics' own push stands and the blow gives none. Nothing leaves faster than what struck it. `tests/strikers.rs` adds it all up after every step.
- **Not limited yet:** balls. At most 16 heavy hits are worked out in a step, but every ball is. 20 balls of 0.3 m radius that hit a wall in one step took 192 ms. The limit should be about 2 ms of work for all balls in a step, counted in pieces met and not in time, so that it ends the same everywhere. Those over it would wait for the next step, in the order they were launched. Its place is the loop over the balls in `sim/balls.rs`.
- `Frame::pieces` lists which pieces a thing holds, once it has lost some or came off another. Also right after loading.
- **Two walls, or none, don't change a blow:** what comes loose and how the ball goes on is the same to the bit. What flies about afterwards can differ in the last digits if there are other bodies in the scene, as Jolt solves contacts in the order of their bodies.
- A wall of 2,000 bricks (cloud machine): a ball through it adds 0.3 ms to its step. A car that knocks 139 out adds about 11, and then 5 in every step while they tumble, which is physics itself. Nobody limits yet how much may come loose at once.
- **Cracking:** something brittle breaks through where it was struck once the blows brought enough for its strength and size, and twice at five times that. A blow with less than a tenth of the need never counts, and a front that covers most of it doesn't crack it. A save remembers how near it is.
- Not yet: thick walls slow a ball too little, as each leaf counts for itself. A ball that stops inside a wall falls out in front.

**Blows:** [`blows`](./src/blows.rs) says what one blow does to one piece: how deep, stuck, bounced or through, how fast it goes on, how far it split.
- `Struck::strike` for one piece, `strike_held` for one that is held and can be bent, `strike_all` for one behind another. A blow is a mass, a velocity, a width, how blunt it is and which way its edge lies.
- A material is a [text file](../../assets/materials). A new one needs no code. What a thing is filled with, such as sand in a sack, is a material of its own. Bending strength and stiffness count only for what is held.
- Four kinds of failing have a few numbers of their own, held against [answers written before the code](../../docs/research/breaking/expected-blows.md). Never add a number for one material.
- It takes 2 to 8 µs for a piece.
- What it can't do yet stands in [steps c and d](../../docs/specs/BREAKING.md#the-order-and-when-each-is-done).

**Players:** `Runner::set_players` gives people to players by name, and `Runner::command` takes what they want in the coming step ([`eng-input`](../eng-input/README.md)), live or from a file. `replay` plays a whole recording and compares the fingerprint; so does `cargo xtask sim <scenario> --replay <recording>`. A yaw of 0 is ahead on what a player stands on. It turns along with that, and stepping onto something else doesn't make the view jump: `Runner::ahead` gives it for the camera. A person's `speed` is how fast a player makes them walk, and an object's `ladders` are where people can climb it.

**Joining:** the order `Play` gives a player a person, another person, or none, at any time. Whoever is put away keeps their player.

**Saving:** `Sim::save` gives a text, `Sim::resume` goes on from it with the same scenario and models, bit for bit if `exact` is true. Loose water can't be saved yet: the error names what holds it. What a game's own rules remember, it keeps beside the save. A new field of `Runner` has to be dealt with in [`save.rs`](./src/sim/save.rs).

**Recording:** call `Runner::record` before each step. It writes orders, players and commands. `Replay` gives them again, from the start or from a save. It announces models itself, so don't do that before. A recording of another scenario or other players is refused at once.

**Cameras** stand still or follow a `path`. Ask `Camera::view` where one is.

**Each step:** start the events that are due, sample the ocean and push the hulls, step physics, build the `Frame`. An event at time `t` belongs to the step that starts nearest to `t`.

**Loading** checks names, times, sizes and spelling, and lists every problem with its line. New fields need a check in [`load.rs`](./src/load.rs) if a wrong value would only show up later.
