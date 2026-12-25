# REQ: The reported blow is off when a body also moves sideways

- **Status:** OPEN
- **From:** Physics lane, from the review of PR #4
- **Engine revision:** `4e871a4`
- **Crate:** `eng-physics`

## Problem
`Contact::impulse` of a new contact is 10 to 25% off in some bounces of a ball that also moves sideways at about 4 m/s (measured by the reviewer). Only the reported number is wrong; the motion itself is right. Bodies with `continuous: true`, such as cannonballs, aren't affected.

The likely cause: `blow` in `contacts.rs` measures the lever arm from where the body was before the step, but the hit happens up to one step later. At 4 m/s that is 7 cm.

It matters once sounds or damage use the impulse of slower things. No Milestone 1 gate does.

## Reproduction
In `every_bounce_is_a_new_hit` in `crates/eng-physics/tests/bodies.rs`, give the ball a sideways speed of 4 m/s and tighten the leeway.

## Already tried
Using the body's change of momentum over the step whenever it has only one contact. It fixes the ball but breaks two tests: a plank landing on its end came out 15% too high, and a dropped crate's landing no longer reported a blow over 50 N s. The change over a whole step includes more than the first hit.

An idea not tried: work out from the gap and the closing speed when in the step the hit happened, and move the body there first.

## Done when
- [ ] The reproduction is an automated test and passes
- [ ] `an_off_centre_hit_is_softer` and `waking_up_is_not_a_new_contact` still pass

## Result
*(PR link)*
