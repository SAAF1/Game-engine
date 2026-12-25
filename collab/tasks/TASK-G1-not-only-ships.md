# G1: Not only ships

- **Status:** IN REVIEW (first part)
- **Owner:** Sim lane
- **Owns:** `crates/eng-sim/`, `scenarios/`, `sandboxes/naval/`
- **Spec:** [SPEC-M3](../../docs/specs/SPEC-M3-any-game.md), gate 1

## Done when
- [x] The sea is optional (`m3/g1-optional-sea`): a scenario may leave out `sea`, and then no water plugin is loaded. Something that floats without a sea is a clear error
- [ ] `Fire` becomes a general launch of something
- [ ] Ship gates and hulls live in `sandboxes/naval/`, and pass unchanged
- [ ] A check fails if `crates/` names a ship, cannon or sailor in its API

## Good to know
- Beyond the last piece of ground one sees the sky's planet: grass-coloured without a sea, 200 m down, so valleys can go that deep.
- `Some(..)` may be left out in every scenario file now, with or without `#![enable(implicit_some)]`.
