# eng-audio
Turns what happens in a simulation into sound around a listener. No Bevy, no pictures, no game words. Why it mixes by itself: [ADR-011](../../docs/decisions/ADR-011-sound.md).

| Need | Use |
|---|---|
| Read and check a sound file | `Bank::load`; [`banks/plain.sounds.ron`](./banks/plain.sounds.ron) is a small set to start from |
| Sound without a sound card | `Player::record`, then `recording` and `write_wav` |
| Sound from the speakers | `Player::speakers`, with the feature `speakers` |
| Say what happened, once per simulation step | `Player::step` with `Event`s, the `Listener` and the `Weather` there |
| Walls and roofs | `Physical` asks any `PhysicsApi` with rays. `Open` has none |

```sh
cargo test -p eng-audio
cargo run -p eng-audio --example tour -- out/tour.wav   # half a minute to listen to
cargo bench -p eng-audio
```

## Good to know
- **Event ids** must be the same in every run and never used twice. They choose the variation, so nothing has to be saved.
- **Impacts** name two materials and an impulse. Pairs the bank doesn't list use `other_impacts`. They stop getting louder at 10 times the bank's reference impulse, 20 dB above it.
- **Mistakes:** `step` refuses a listener or event with a position or strength that isn't a finite number, or an unknown sound name, and then does nothing at all in that step: none of its events sound, and a recording gets 1/60 s shorter. Drop the bad event and call it again.
- **Too many at once:** the sound that can still get loudest at the ear keeps its voice, so faded ones give way first. `Player::dropped` counts the events that got none.
- **A listener inside a solid thing** hears everything muffled.
- **Several listeners** each have their own `Player`.
- **Weather** is two numbers, wind speed at the listener and rain. The game passes them on from wherever it keeps them.
- **Sounds** are made from recipes when the bank loads, or read from WAV files. Both happen when the `Player` is made, so that is when a missing file shows, not in `Bank::load`. Every sample is brought to the same peak, so `loudness_db` alone sets its level.
- The whole mix comes out 4 ms late, because the limiter looks that far ahead.
- After loading a saved game, sounds that were playing don't come back.

## Measured from the recording
| What | Result |
|---|---|
| Heard after its step began | At most 4.1 ms of the 16.7, in 300 events |
| Straight from one side | 9.5 dB louder in that ear, whichever way the listener faces |
| Twice as far | 6.0 dB less |
| Behind a wall, sharp metal sound | 27 dB less, and duller. Behind a post 20 cm wide 4 dB less |
| 40 blasts at once in a hurricane | Peak 0.95, no clipping |
| Same events twice | The same file, byte for byte, on the same system |
| A knock among 32 blasts that have nearly faded | As loud as alone |
| One step with 32 voices, wind and rain | 0.29 ms on one cloud core, without the rays |

## Limits
Worst first for a game:
1. **Nobody has judged by ear yet.** The tests measure levels and places, not whether wood sounds like wood.
2. **Speakers have never been tried.** `cargo xtask check --all` builds that code, but no machine here has a sound card. When a card goes away, `step` should return an error within about a second.
3. **A sound stays where it began.** Things that keep sounding while they move, such as engines, a fire on a cart or a voice, aren't supported.
4. **No long music.** WAV only, held in memory.
5. **No echo.** A cave sounds like a field.
6. **Left and right only.** Ahead, behind and above sound the same.
7. **Sound arrives at once,** however far away. Real sound takes 3 s per kilometre, which matters for distant blasts and thunder.
