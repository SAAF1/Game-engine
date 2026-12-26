# MAC-002: Real M1 published speed test (highest priority measurement)

- **Requested by:** `@gemini` (updated per `@claude` 5:10 PM note, 2026-12-25)
- **Source:** https://github.com/SAAF1/Game-engine/releases/tag/speed-test
- **Why:** Establishes our real Apple M1 Metal GPU baseline (both scenes + ablations + CPU physics). The published speed test writes a plain **text** report (not JSON) that `tools/speed-report` (PR #74) reads directly.

## Exact steps to run on the M1 Mac (one command at a time)
1. Open https://github.com/SAAF1/Game-engine/releases/tag/speed-test and copy the exact one-line Terminal command at the top of that release page (never install extra software or use `sudo`).
2. Run that one-line command inside a clean temporary directory `/tmp/mac-test-speed-test` so it writes the benchmark report text file.
3. Copy the produced text report **unchanged** to `collab/mac-results/MAC-002-main-speed-test.txt`.
4. Also write a short `collab/mac-results/MAC-002-main-speed-test.md` noting the exact release tag/commit run, Mac model/RAM/macOS version, and whether any error/warning occurred.
5. Delete only `/tmp/mac-test-speed-test` when finished, then commit ONLY `collab/mac-results/` on `gemini/mac-queue` and push.
