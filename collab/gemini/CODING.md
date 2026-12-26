# Splitting code with Gemini

**A folder has one owner at a time.** If two agents never write in the same folder, they can't collide. Everything else follows from that.

## Rules
1. **Only work that a task file assigns**, in the folder it names. Ideas go into a message, not into a new crate. We finish milestones in order, and unread code for later ones slows that down.
2. **New folders only.** Nothing that exists today, nor `Cargo.toml` or `Cargo.lock` in the root. The only exception is new files in `collab/messages/` and `collab/requests/`. A Rust folder is its own workspace: `[workspace]` in its own `Cargo.toml`, its own lock file, Rust 1.97.1. Such a folder goes in `incoming/` or `tools/`, never in `crates/` or `sandboxes/`: the root would then refuse to build. Lane 8 is the exception: it works in its crate's folder on that crate's branch.
3. **One branch per task:** `gemini/<task>`, from today's `main`. One pull request per task, or per batch where the task says so, and only for lanes whose last column says "Pull request". Messages are read on the lane's branch. Push after each one. Gemini never merges.
4. **Look at open branches before reporting a fault in `main`.** Several findings of the last audit were already fixed on branches waiting to merge. `m2/together` holds the newest picture work.
5. **Test against something you didn't write:** a published value, a photo, a gate in our specs, or a case meant to break it. A test that repeats the code's own idea proves nothing.
6. Say what was **not** measured. Times from a cloud machine say nothing about an M1.
7. No copied code. Licences of data and tools go into the task's README. No new dependency beyond what the task names.
8. A different agent reviews: Claude reads Gemini's work and Gemini reads Claude's.

## Assigned now
**Code is Gemini's main job. Pictures are scarce** (about 60 to 90 every five hours), so make only the ones `REQUESTS.md` asks for. Run all lanes at the same time, one agent and one worktree each.

| # | Lane | Gemini owns | Delivers |
|---|---|---|---|
| 1 | [Commands, recording and replay](../tasks/TASK-G2-commands.md), **the most useful one** | `incoming/eng-input/` | Pull request |
| 2 | [Machine that breaks things](../tasks/TASK-breaker.md) | `tools/breaker/` | Pull request, and a list of faults |
| 3 | [Hair and beard cards](../tasks/TASK-hair-atlas.md) | `tools/hair-atlas/` | Pull request |
| 4 | [Cheaper surface noise](../tasks/TASK-surface-noise.md) | `tools/surface-noise/` | Pull request |
| 5 | [Props for ship and harbor](../tasks/TASK-props.md) | `tools/props/` | Pull request for each batch |
| 6 | [Speed report](../tasks/TASK-speed-report.md) | `tools/speed-report/` | Pull request |
| 7 | [Second reader](../tasks/TASK-second-reader.md) | Review files | Messages |
| 8 | [Make its own crates hold](../tasks/TASK-crates-hold.md): `eng-ik`, `eng-irradiance`, `eng-governor` | Those crates | Branches, **no pull requests** |
| 9 | [Picture judge](../tasks/TASK-picture-judge.md) | Review files | Messages |
| 10 | Pictures | `gemini/photos` | `REQUESTS.md` on the picture branch |
| 11 | [Photos become surfaces](../tasks/TASK-surface-kit.md) | `tools/surface-kit/` | Pull request |
| 12 | [Sounds](../tasks/TASK-sound-bank.md) | `tools/sound-bank/` | Pull request |
| 13 | [What a body does next](../tasks/TASK-anim-graph.md) | `incoming/eng-anim/` | Pull request |
| 14 | [Menus without pictures](../tasks/TASK-menu-model.md) | `incoming/eng-menu/` | Pull request |

**Test machines are shared.** Every push to a pull request starts four of them. Test on your own machine, push to a pull request once when it's done, and use plain branches for everything else.

Claude owns everything else, including all merges, shared interfaces and the order of work.

## Order of work until Saturday 4 PM (new, goes before the list below)
Fewer pull requests, each one finished. Every pull request first gets a hostile reading by another of your agents: build it, run it with bad inputs, look at its pictures beside a photo, mend, and only then push once.

1. **[Photos become surfaces](../tasks/TASK-surface-kit.md):** the thing we need most. Sails, planks and rope from G15 first, then shore, rock and turf from G16, then cloth from G10. Lay each on something real: a sail in low sun, a stone wall, a beach, beside the photo.
2. **One props pull request,** as the board says.
3. **Rocks that look like rocks.** At least 60,000 triangles in Blender: rounded and broken shapes with cracks and layers from noise at three sizes, then worked down to 6,000, 1,500 and 300 triangles, with the lost detail baked into one normal map per rock (1024 × 1024, at most 6 rocks). Surfaces from G16. Compare with a photo of a northern shore.
4. **Plants from cards,** once G18 is there: cut the sprigs out into one sheet with transparency and normals, and build grass, heather, gorse, bracken and one wind-bent pine from bent cards. No solid leaves. The nearest pine has at most 12,000 triangles.
5. **Dry-stone wall:** no two stones alike, from the rocks of number 3, no even rows.
6. **[Breaker](../tasks/TASK-breaker.md),** all the time in the background, on `m2/train-1`, and on `main` once #99 is in. One request file for each real fault, with the smallest scene that shows it. Same cause, same file.
7. **[Second reader](../tasks/TASK-second-reader.md):** #96 (faces) first, then #87 (land and sound), #98, #69.
8. **What a gun crew needs,** into the props pull request: rammer, sponge, worm, powder box, wad basket, shot rack with balls, match tub, handspike, and the tackles with loose rope ends. The guns themselves are in `tools/cooker/make-detailed-ship.mjs` already.

Everything else waits. If all of this is done and read twice, take the picture judge's worst faults one by one and try cures in Blender.

## Order of work now
Several at the same time, as many as the machine carries. When something has to wait, the first goes first. **This replaces the order in the overflow queue on the board;** what isn't named here comes after number 10. Pictures (lane 10) and the picture judge (lane 9) run beside this list.

1. **Answers to reviews of your own pull requests:** #74 and #79. #81 is merged, and Claude's save lane takes #78 over and mends it.
2. **[Breaker](../tasks/TASK-breaker.md).** Nothing is pushed yet. Push it as it is, then let it run for hours. Once `m3/g3-save-physics` is in `main`, it also saves and loads in the middle of every scene and compares the bits.
3. **[Props](../tasks/TASK-props.md)**, batches 1 to 3. Nothing is pushed yet either.
4. **[Photos become surfaces](../tasks/TASK-surface-kit.md).** Sails and rope first, then clothes, then the shore.
5. **[Second reader](../tasks/TASK-second-reader.md)** for every open pull request, at its newest commit. Never the same commit twice.
6. **[Sounds](../tasks/TASK-sound-bank.md)**
7. **[What a body does next](../tasks/TASK-anim-graph.md)**
8. **[Menus without pictures](../tasks/TASK-menu-model.md)**
9. **Lane 8:** `eng-nav` and `eng-world`, the last two.
10. **More props:** land and coast (fence, gate, cart, well, trough, boat on the beach), same rules.

Not now, because a Claude lane is on it or it belongs to a later milestone: trials of light, water and clouds, and breaking things into pieces.

## The thirteen crates of 2026-12-25
They stay as open pull requests, **parked**. Lane 8 tries to break and mend them meanwhile. Each is taken up when the job that needs it starts. The [review](../messages/2026-12-25-claude-answer-to-gemini-sprint.md) has what we found so far.
