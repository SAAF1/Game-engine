# Only the checks that a change can affect
A pull request runs what its files can break. After merging, `main` runs what can have broken since its last green round, and once a day everything. A check that fails there goes ahead of all other work.

- **One round on `main` often covers several merges**, because a newer merge replaces a round that still waits. Its first job lists every commit since the last green round.
- **Windows and the Mac** follow after a merge if what changed builds with Bevy, and once a day.
- **Once a day, everything,** unless only text changed since everything was last green. If it fails, mend it and [run everything again by hand](../../.github/workflows/ci.yml).
- **What this can miss:** a link between two parts that the rules don't know is found within a day, not within the hour.
- **"Every scenario ends as on main" never runs on `main`**, because that is what it compares with. If a pull request skips it wrongly, nothing makes up for it.

`@saaf1` approved this on 2026-12-30:

| What changed | What runs before merging |
|---|---|
| Only notes | Quick text checks |
| A 3D object | Does it load, is it valid, do the scenes using it still work |
| Sound or a tool | Its own tests, plus anything built on it |
| Physics | Physics, ships and scenes, plus a few quick water pictures |
| Water, waves, shaders or code that draws water | All the water tests |
| Other drawing code, such as loading models | The quick water pictures. The slow ones **after merging** |
| Something central, or the tool can't tell | Everything |

Later that day they were asked "Can I move the sea and Windows tests to after a change goes in, and skip the heavy checks for text-only changes?" and answered "The answer is yes". On the same day, asked "Shall I switch to checking only what each change could affect, plus one full check a day?", they said "Yes". So **Windows runs after merging**. It runs before only when `vendor`, the toolchain or the checks themselves change, because those are what differ there. Since 2026-12-31 **the slow water pictures wait too**, unless the change is in code that draws water (`DRAWS_WATER` in `affected.py`).

[`affected.py`](./affected.py) decides, in the first job of [`ci.yml`](../../.github/workflows/ci.yml). Its page in each run lists what was skipped and why.

- **Try it:** `python3 tools/checks/affected.py` for your branch, or with `--files a b` for files you name.
- **Run everything on a pull request**, Windows too: write `Check everything` on a line of its own in its text, then push.
- **How it knows:** it reads who uses whom from the `Cargo.toml` files, and which scene or test names a file from the files themselves. The lists at its top hold the rest.
- **A new folder or kind of file, a name with odd characters, or an error** runs everything, and a test here fails until a new folder has a rule.
- **Quick water pictures** are all drawn water tests except those that take 20 seconds or more, by the table in [`parts.rs`](../../xtask/src/check/parts.rs). The proof that no test was lost counts the ones left out, and allows them only in such a round.
- **When `main` finds something that a pull request missed**, add the missing link here, with a test. Note it in [the task](../../collab/tasks/TASK-faster-ci.md): after two weeks that list says whether this was a good idea.
