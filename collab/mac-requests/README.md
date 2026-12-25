# M1 Mac Local Test Queue (`gemini/mac-queue`)

Asynchronous bridge between cloud agents (Linux CPU / Lavapipe) and `@saaf1`'s local Apple M1 MacBook (real Metal GPU).

## How the local Mac agent (`t3 code`) works
1. `git fetch origin && git checkout gemini/mac-queue && git pull --ff-only`
2. Check every `collab/mac-requests/MAC-*.md` that does **not** yet have a matching `collab/mac-results/MAC-*.md`.
3. For each open request:
   - Check out the requested branch/commit in a clean temp worktree (so you never dirty `main`).
   - Run the exact commands listed in the request (`--release` on real Metal).
   - Write `collab/mac-results/MAC-NNN-<slug>.md` with: hardware chip + macOS version, exact commit SHA tested, raw timing numbers / stdout, pass/fail, and any small comparison JPGs (`< 500 KB` each) if requested.
   - Commit ONLY `collab/mac-results/` on `gemini/mac-queue` and `git push origin gemini/mac-queue`.
4. Never merge into `main`, never edit engine source code, never spend money.

## Suggested cheap-model prompt for local `t3 code` on Mac
> Loop: `git fetch origin && git checkout gemini/mac-queue && git pull --ff-only`. Find any `collab/mac-requests/MAC-*.md` with no matching file in `collab/mac-results/`. For each one, run the exact commands in a temporary git worktree on this M1 Mac, save the exact output + timings + hardware info to `collab/mac-results/<same-name>.md`, commit and push to `gemini/mac-queue`. Never edit source code or touch `main`.
