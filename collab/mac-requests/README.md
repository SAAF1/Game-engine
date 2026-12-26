# M1 Mac Local Test Queue (`gemini/mac-queue`)

Asynchronous bridge between cloud agents (Linux CPU / Lavapipe) and `@saaf1`'s local Apple M1 MacBook (real Metal GPU).

## Safety Rules (Strict)
- Runs **only** what stands verbatim in a `MAC-*.md` file written by Claude or Gemini, **one command at a time**.
- **Never** runs anything that deletes outside its own temporary folder (`/tmp/mac-test-*`), asks for a password (`sudo`), or installs software.
- **Never** edits engine source code, **never** touches or merges into `main`, **never** spends money.

## How the local Mac agent works
1. `git fetch origin && git checkout gemini/mac-queue && git pull --ff-only`
2. Check every `collab/mac-requests/MAC-*.md` that does **not** yet have a matching `collab/mac-results/MAC-*.md`.
3. Run the exact commands one at a time in a temporary folder, save the raw result file **unchanged** plus hardware info in `collab/mac-results/MAC-NNN-<slug>.md` (and raw text attachment if specified), commit ONLY `collab/mac-results/`, and `git push origin gemini/mac-queue`.
