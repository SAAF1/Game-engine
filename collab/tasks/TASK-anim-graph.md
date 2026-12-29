# TASK: What a body does next

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/anim-graph`, new crate `incoming/eng-anim/`, its own workspace
- **Reviewer:** the Characters lane
- **Milestone / gate:** 3, G5 and gate 6
- **Crates touched:** none. Only the thinking part, no Bevy, so it needn't wait. Drawing comes after Milestone 2's decision point

## Goal
From the simulated motion of a person, decide which movements play, how far along each is and how strongly, so that feet never slide.

## Known facts
- Dependencies: `serde`, `ron`, `libm` and `glam` as in our workspace, and nothing else. Copy the parts of `eng-ik` you need from `gemini/hold-eng-ik` and name the commit.
- Input each step: speed and turn relative to the ground he stands on, standing height, on the ground or not, ladder or not. See `CharacterState` in `eng-physics` on `main`, and `m3/g4-crouch-climb` for crouch and ladders.
- Movements: idle, walk, run, crouch, crouch walk, climb, fall, land. Each is described in text: length, stride, the times each foot is down.
- Use the foot lock and two-bone solver of your `hold-eng-ik` branch.
- The step runs 60 times a second and must give the same bits every time; pictures come in between, so the result must blend between two steps.

## Done when
- [ ] The phase of walk and run follows the distance walked, not time. Walking at any speed from 0.3 to 6 m/s: a foot that is down slides at most 2 cm, measured
- [ ] The same on stairs, a 30° slope and a deck rolling 15° in 8 s
- [ ] Changes never jump: the largest jump of any joint between two steps is measured for every pair of movements
- [ ] State saves and loads to the same bits; bad files and not-a-number are refused with a reason
- [ ] Crowd cost: 100 people in at most 0.5 ms on one core, measured

## Vetted clip & QA tooling references
- See [`docs/references/characters-and-motion.md`](../../docs/references/characters-and-motion.md#1-motion-retargeting-grasping--automated-animation-qa-for-g5-and-m5-crew) — especially **`Neko Animator`** (MIT, headless CLI `bin/neko-animation.mjs`: cross-skeleton `import` retargeting, foot/hand pinning, automated foot-slide/sink/loop `check` & `picture` contact sheets), **`Handcraft`** (MIT rope/climbing/carrying hand grips), **`Kimodo`** (text-to-motion), and **`Mesh2Motion`** (CC0 starter cycles).
