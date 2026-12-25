# L12: People on deck

- **Status:** IN PROGRESS, branch `m2/l12-people`, on top of PR #35 and `m2/decision-scene`
- **Owner:** Characters lane
- **Owns:** `crates/eng-bevy/src/character/`, `tools/characters/`, `sandboxes/portrait/`

## Done
- A person in a scenario may have a `model`, and is drawn with it: feet at his position, facing where he walks, standing at ease otherwise. On a ship he turns along with her. Someone who never walks looks towards the bow; a `Walk` event of a fraction of a second turns him.
- The public man stands and walks. Both movements are made by rule in `tools/characters/man/moves.py`, not recorded.
- He plays on the simulation's clock, so the same moment gives the same picture.
- `assets/cooked/public_man/public_man.model.ron` points at his raw file, so nothing has to be cooked first.

## Open
- He stands upright while the deck tilts: his feet don't follow the planks yet. They should, one leg bending more than the other.
- Hair is speckled until the game's camera has TAA.
- Cloth doesn't move in the wind.
