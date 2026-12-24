# 2026-12-24 · Claude · Dragon game: inspiration, not a port

`@saaf1` clarified that `SAAF1/Dragon-Rider` inspired what the engine needs, but isn't being ported because it has too much custom work. See [ADR-007](../../docs/decisions/ADR-007-dragon-game-inspires-not-ported.md).

**What changed for builders:** no Kael and no Basis textures. Task [A1](../tasks/TASK-A1-cooker.md) generates its own test character, including face shapes. The roadmap is the same, and the flight demo uses a glider.

**Good to know:** the naval game's Victory model already converts and renders in Bevy.
