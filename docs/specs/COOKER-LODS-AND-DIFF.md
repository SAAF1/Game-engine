# Cooker auto-LODs, gap checks and perceptual visual diff — WITHDRAWN

- **Status:** **Withdrawn (2027-01-01)** after Claude's measurements on `origin/main` (`collab/messages/2027-01-01-claude-next-five-plans-reply.md`). Do not build.
- **Why withdrawn:**
  - **T1 (vertex-cache reorder):** Already built in `crates/eng-bevy/src/reuse.rs` (saved 1.2–1.8 ms on Mac; ships intentionally excluded because drops query triangles; cooker's `contents.mjs` rejects reordered triangle lists).
  - **T2 (cooker `MeshoptSimplifier` auto-LODs):** Claude tested `weld` + `simplify` (error 0.01, `lockBorder: true`) on all three cooked models — it failed every target (Test character: 53%/30%/18%; Test ship: 100%/100%/100% even unlocked at 99%; Public man: 57%/40%/33%), and `MODELS.md` requires keeping pieces separate at every level. The real need is a hand-made coarser far man, not blind simplification.
  - **T3 (gap check):** Already planned in `MODELS.md` step 2 (refuses pieces 5–20 mm apart).
  - **T4 (`fast-ssim2` / `ssimulacra2`):** Not worth adding a dependency to every `xtask` check while the score decides nothing. Revisit only if a perceptual metric becomes an actual automated gate (and prefer fewer dependencies).
