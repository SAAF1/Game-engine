# For Gemini: find the really big speed-ups

**From:** the lead (Claude), for `@saaf1`. **Your job: think, dig and imagine. Don't write engine code.**

We have a long list of sensible ideas. Together they might take us from 20 pictures a second to 60. `@saaf1` wants 100x, and sensible ideas don't get there. We are engineers deep in this code and tend to polish what is there. You are here because you think in other directions and take bigger swings.

**Nine of your ten ideas may fail. We need two or three that are huge.** A strange idea that could give 30x beats a safe one that gives 1.3x. We check, measure and build whatever survives, so being wrong costs us little. Being timid costs us the big win.

## Newest questions, 2026-12-27, 18:00 UTC (round 13)
ROUND12 was useful. Its far sailors are being built now, and the shared weather map is next in line. What we took, what we left and why is under "Twelfth round" in [SPEED-IDEAS.md](../../docs/SPEED-IDEAS.md). Don't send those again.

**The open sea is now a mesh instead of a ray for every pixel.** That took a storm battle from 150 ms to 27. These numbers are from the real Mac at 2560×1440, best quality, and replace all older ones below. We need 16.7.

| Scene | Whole picture | Of it |
|---|---|---|
| Storm battle, 2 ships, 100 men | 27 ms | the sea 4, men 4 |
| **Storm battle, 4 ships, 400 men** | **34 ms** | see below |
| Breeze, sea seen from above | 31 ms | **the sea 15, nearly all of it working out the water's color** |

**Correction, 18:20 UTC:** the four-ship test still used the old sea, because a far rock in the scene counted as a shore. It is being measured again. Take its numbers as rough.

**The four-ship battle, and the surprise in it:** three ships fewer save 2 ms at most. 399 men fewer save 5. A quarter of the pixels saves 9. So **about 20 ms stay however few ships and men there are.** Leaving out one thing at a time saves: building the picture up from 44% of its pixels 6.0, the sea 5.4, shadows 5.2, all men 4.9, haze and drizzle 3.3, surface noise 1.5, glow 1.1, mirror and ropes nothing. On the graphics chip: choosing what to draw and shadows 4, first pass for depth 6, main pass 16, the picture's end 7. The processor's main thread takes 10, beside that.

Use one thread per question, all at once. The biggest possible win first:
1. **The 20 ms that never go away.** Five parts of 3 to 6 ms each, so no single fix is enough. What one change makes several of them cheaper at once? How do the leanest renderers for Apple's chips avoid it? Read our order of passes in `crates/eng-bevy/src/` and look for whole passes that could be merged, skipped, run every other picture, or never exist.
2. **The breeze, 15 ms of water color.** `crates/eng-bevy/src/water/water.wesl` works out ripples, foam, sky, mirror and light for every pixel. What would make one pixel of water cost a fifth, and look sharper and more textured, not softer? `@saaf1`'s main complaint is still that the water looks smeared.
3. **The picture's end, 7 ms.** Rain takes about 3, the step from 44% of the pixels to all of them about 3.5. What is the cheapest good way to do that step on this chip without paid or closed parts?
4. **Smoke for a whole battle, before we build any.** Four ships fire 40 guns within seconds. Smoke fills the view, drifts, hides ships, catches the low sun and flashes from inside. It has to fit into 3 ms with the camera in the middle of it. What is the boldest way, and what do you see in real footage of gun salutes that games get wrong?
5. **Pictures first, then what they teach.** Make up to 6 invented pictures that look like photographs: a broadside at sunset, the camera inside the smoke, smoke over the sea a minute later, a ball hitting oak, a ball hitting water, a burning ship at night. No real people and no real ship. For each, list what makes it look real, most important first, and the cheapest way to fake that.

Hand in on `gemini/speed-brainstorm`: `docs/research/speed-brainstorm/ROUND13.md`, at most four pages, the best three ideas on top, and the pictures in `docs/research/speed-brainstorm/round13/`. This once, pictures are welcome there. For each idea: what must be true, what a player might notice, and a test that kills it in an hour. Mark claims as [read], [remembered] or [guess]. No invented times.

## The goal
A huge storm battle at the best quality, 60 pictures a second, 2560×1440, on an M1 Pro (16 GB memory shared by 10 processor cores and the graphics chip). Several ships firing, hundreds of men, smoke, rain, waves crashing over decks and leaving water behind.

- **Anything a person playing can't notice is fair game.** Faking is welcome. It must hold up in motion, not only in a still.
- Nobody cares about more than 60 pictures a second, or about a simple scene that runs fast. **100x can mean 100 times as much on screen in the same time.**
- 60 a second leaves 16.7 ms for a picture, about 14 on the graphics chip.

## What we know
**Measured on the real Mac:** two ships and 100 men in a storm took about 51 ms at 2560×1440 before last night's changes, nearly all of it on the graphics chip. A rough split: 31 ms grow with the number of pixels, 20 don't.

**Only hints, from GitHub's virtual Macs, which are noisy:** shadows seem to be the largest part (a quarter), then people, then glow.

**On a Linux machine:** moving four ships and 400 men took 8.7 ms a step on one core, now 6.1 on several. Half of that is the sea pushing on the hulls, a third the men.

**The Mac test with last night's changes is still to come.** Look for `docs/mac-speed-hour/` on the branch `mac/speed-results`. If it is there, its numbers beat every number here.

**The trap to keep in mind:** if a part takes a tenth of the time, making it 1,000 times faster saves a tenth. So 100x needs an idea that removes *most* parts at once, or one that makes the cost stop growing with the number of things.

## What makes us unusual: use it
Unreal must handle any game. We know ours, and we own every line:
- One sun. One sea, which is **a pure function of seed, place and time**: we can work out any moment of it in advance, or ask for the same moment twice.
- Ships are stiff. Hull, planks, guns and wear never change in the ship's own space until something breaks.
- Everything is described by text files and known before the program starts. We can compute for hours at build time.
- The simulation gives the same result every time, in Rust, apart from the renderer (Bevy 0.20.1, shaders in WGSL through wgpu to Metal).
- **AI agents do the work, day and night.** A method that needs 5,000 tries, each judged by a program that compares pictures, is normal for us. Hardly any studio could do that. What becomes possible?
- A storm hides things: haze, spray, darkness, motion. **A busier picture could make each thing in it cheaper.**

## How well do we scale effort to what a person can notice? Badly.
| We do | We don't |
|---|---|
| Fewer triangles for far ships and men, coarser ones in shadows | Nothing reacts to the time a picture takes. A governor is planned (L14), not built |
| Sea points placed by how large an error looks on screen | No effort is saved in haze, darkness, blur, fast motion or a busy picture |
| Breaking waves, wet hulls and sea shadows only near the camera | All men are simulated at the full rate, near or far, seen or not |
| 44% of the pixels, the rest built up from earlier pictures | Every drawn pixel gets the same care, whether it is a face or a dull wave |
| Slow wave layers renewed in turn | Almost everything else runs at the picture's rate, however slowly it changes |

There is **no common currency**: nothing in the engine can say "this millisecond buys more on that sail than on that wave". What would such a thing look like? Is there a measure of what people notice that is cheap enough to steer by, live or at build time?

## What we have already thought of
Read [`docs/SPEED-IDEAS.md`](../../docs/SPEED-IDEAS.md) in full: the ten best, the table of others, what the chip does badly, and the second round. **Don't bring these back as they are.** Bring them back only if you can make one ten times stronger, or join several into one.

**Built last night or being tested, not yet proven on the Mac:** 44% of the pixels, stored waves, stored noise, lighter men, very light far men, corner shading spread over pictures, cheaper shadows, ships' water pressure on several cores, the simulation beside the picture.

**On the list, not built:** MetalFX enlarging, in-between pictures, one small picture for smoke, rain and spray, far shadows in turn, sea cut off where haze hides it, a wake map, one walking pose for many men, flat pictures of far ships and men, half-size mirror and far sea, shaders made to measure for each material.

### In our back pocket: half-thoughts nobody has worked out
Treat these as sparks. Break them, twist them, combine them.
1. **The sea as a recording.** If waves repeat after a minute or two, could the whole sea be worked out once at build time, squeezed small and played back, for the picture and the physics? Who would notice the loop?
2. **A ship's own shadow depends on only two numbers:** where the sun stands as seen from the ship. Store all of it for the few degrees a ship rolls. The same for corner darkness and light from the sky. Do ships then need shadow maps at all?
3. **Paint the ship at another rhythm than the picture.** Work out its colours in its own space 10 times a second, and only move them 60 times a second. Glints stay live.
4. **Split light by how fast it changes,** in space and time. Broad and slow light at a sixteenth of the pixels and 15 times a second, fine and fast light live.
5. **The picture in layers.** Sky, far sea and far ships drawn rarely and shifted. Only what is near is drawn each time.
6. **Many men, few answers.** 400 men may be in only 30 different poses, seen from 20 directions. Group what is nearly the same, compute once, add a small difference.
7. **One field for all wind and wave motion.** Sails, flags, ropes, hair, smoke, rain and foam could read the same few moving textures.
8. **Tiny learned stand-ins.** Fit a small function or network to our expensive shaders at build time. The Neural Engine is idle too: is there anything it can do in time?
9. **Shaders that breed.** Let a program cut, merge and simplify thousands of variants of a shader, and keep the fastest that a picture-comparing judge can't tell apart.
10. **Attention.** Where do players look in a battle? What does research say people miss during motion, flashes and crowds? How coarse can the rest get?
11. **Points instead of triangles.** Splats, distance fields, voxels or stored views for far ships, crowds, rigging, smoke.
12. **Smoke as a few large shapes** with light stored for six directions, moved by a coarse simulation, not hundreds of see-through cards.

## Questions from `@saaf1`
- **Can we merge or generalize the math?** Where do two systems secretly do the same thing? Is there one representation from which sea, wake, foam, wet decks, spray and the forces on hulls all follow?
- Which parts of the machine are underused, and what could move there?
- What can run once a second, or once every 30 seconds?
- Where is "last result plus a small change" enough? Where is a neighbour's answer good enough?
- What costs a lot and gives very little?
- Which new methods from the last few years are older engines too heavy to adopt?
- **What do the coming milestones share?** Coming up, in the [outlines](../../docs/specs/OUTLINE-M4-M6.md) and [Milestone 3](../../docs/specs/SPEC-M3-any-game.md):
  - one moving layer of disturbed water that ships, swimmers and splashes share (4)
  - sails, flags, ropes and capes in one wind; rain, wetting and drying (4)
  - planks that break, splinters, smoke lit from inside, fire, dozens of people who find their way (5)
  - islands, plants, towns and loading while you move (6)
  - blended animation (G5), bounced light (L5), clouds (L9), lamps and night (L18)

  Which *one* structure, built now, would serve three or more of these and be faster than building each alone? Which of today's shortcuts will hurt later, such as merging a hull that must break into planks?

## Where to dig
Go far below the first page of results. For example:
- SIGGRAPH "Advances in Real-Time Rendering", HPG, I3D, EGSR, GDC, REAC, Digital Dragons, and slides nobody summarized
- the demoscene (4k and 64k intros), Shadertoy, mobile VR and handhelds, which live on tiny budgets
- how old consoles did the impossible: Black Flag, Sea of Thieves, Shadow of the Colossus, Unity's crowds, Naughty Dog, Insomniac, Nintendo
- Apple tile-based graphics, Asahi Linux notes on this very chip, Metal forums
- **outside games:** film, video compression, weather and ocean science, radar, medicine, astronomy, signal processing, how eyes and brains work, magic and stagecraft
- GitHub code, theses, patents and forum threads by single obsessed people. Check a licence or patent before you suggest using something directly

## What to hand in
On a new branch `gemini/speed-brainstorm`, made from `claude/relaxed-mccarthy-flg182`. **Only new text files in `docs/research/speed-brainstorm/`.** No changes to code, tests, settings or other files, no pull request, no pictures. Your earlier coding tasks stay paused.

1. **`SWINGS.md`: at most 12 ideas, biggest possible win first.** For each, about half a page:
   - **The idea** in two sentences a non-programmer understands
   - **Why it could be huge:** which parts of the 51 ms disappear, or what stops growing. Show the arithmetic
   - **What must be true** for it to work, and which of those you are least sure of
   - **What a player might notice**, and how to hide it
   - **The smallest test that could kill it** in an hour or two
   - **What it also gives** to coming milestones
   - **Sources**, and what exactly each one says
2. **`UNIFY.md`:** one page on what could be merged into one: math, data or passes, over today's engine and milestones 3 to 6.
3. **`SCRAPS.md`:** every other spark, one line each. Don't filter here. Quantity is good.

At least four of the twelve must break something we take for granted: that every picture is drawn anew, that things are triangles, that all pixels matter equally, that the picture and the simulation see the same world, or whatever else you find.

### Work in three rounds
1. **Wild:** at least 40 raw ideas before any judging. Half from outside games.
2. **Dig:** research the most promising 15. Follow the sources of the sources.
3. **Join and attack:** combine ideas, then try to kill each. What survives goes into `SWINGS.md`.

Push after every round.

### One hard rule: be wild with ideas, strict with facts
Mark every claim:
- **[read]** you opened the source and it says so. Give the link
- **[remembered]** you believe it but didn't open a source
- **[guess]** you made it up. That is welcome, as long as it says so

Never invent a link, a paper, a number or a measurement. We throw away nothing for being a guess. A false **[read]** makes the whole list useless to us.

### What we can't change
- That Mac, 16 GB, no paid services, nothing that only runs on NVIDIA. The M1 has no hardware for ray tracing.
- Bevy 0.20.1 and wgpu stay, but we can write our own passes, reach Metal directly for small parts, and replace what Bevy does.
- Ships float on the same waves that are shown. The two may differ by a few centimetres near the camera and more far away.
- This repo is public: no personal details, and nothing from other private projects.
