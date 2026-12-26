# eng-audio
Turns what happens in a simulation into sound around a listener. No Bevy, no pictures, no game words. Why it mixes by itself: [ADR-011](../../docs/decisions/ADR-011-sound.md).

| Need | Use |
|---|---|
| Read and check a sound file | `Bank::load`; [`banks/plain.sounds.ron`](./banks/plain.sounds.ron) is a small set to start from |
| Sound without a sound card | `Player::record`, then `recording` and `write_wav` |
| Sound from the speakers | `Player::speakers`, with the feature `speakers` |
| Say what happened, once per simulation step | `Player::step` with `Event`s, the `Listener` and the `Weather` there |
| Hits and footsteps of a physics world | `Foley`: say what each body is made of, then `listen` after every physics step |
| Sounds that go on, such as water along a wall or wind past a rope | `Player::flows`, whenever one moves, changes speed, starts or ends |
| Walls and roofs | `Physical` asks any `PhysicsApi` with rays. `Open` has none |

```sh
cargo test -p eng-audio
cargo run -p eng-audio --example tour -- out/tour.wav   # half a minute to listen to
cargo bench -p eng-audio
```

## Good to know
- **Event ids** must be the same in every run and never used twice. They choose the variation, so nothing has to be saved.
- **Impacts** name two materials and an impulse. Pairs the bank doesn't list use `other_impacts`. They stop getting louder at 10 times the bank's reference impulse, 20 dB above it.
- **`Foley`** finds what can be heard in any `PhysicsApi`. Which materials sound how is in the bank, under `impacts` and `steps`.
  - One landing is one thud, however many corners touch and however many planks it lands on: the strongest blow counts. On several materials the blow is shared among them.
  - A hit is as hard as the change of the thing's own speed. Rolling and lying still are silent, and so are falls of a centimetre. What rolls off a kerb of 8 cm or more is heard, except big barrels at walking pace, which need 12 cm. At 6 m/s and more a rolling thing can hop, and then its landing is heard. A ball of 5 cm knocks between planks, because physics rounds their edges.
  - Sometimes a hit is heard one step after physics reports it, because physics can report a contact just before the two touch.
  - A crate that lands on loose planks is too quiet.
  - What was hit muffles the hit for those behind it, so one body can be ground, walls and roof. The thing that fell never does.
  - A footstep sounds when `CharacterState::stride` counts a footfall, which is when a foot comes down in the picture. So standing on a moving deck makes none. It is louder at a higher speed. On a ladder every rung is heard, 0.3 m apart. Falling and sliding are silent, and landing is one step, as loud as the speed against the ground.
  - Until there is a clip for running, runners take the same short steps as walkers, only faster: about 9 a second at 6 m/s.
  - Things that hit a person make no sound: `eng-physics` doesn't report those contacts.
  - It isn't in a saved game. After loading, footsteps go on as before, and what is about to land still thuds.
  - A material belongs to a whole body. Make floors of another material a body of their own.
- **Mistakes:** `step` refuses a listener or event with a position or strength that isn't a finite number, or an unknown sound name, and then does nothing at all in that step: none of its events sound, and a recording gets 1/60 s shorter. Drop the bad event and call it again.
- **Creaks and squeaks** are recipes with `slips`: one strike becomes a row of them, faster or slower towards the end.
- **Flows** are endless noise at a place that may move. Its level and pitch follow a speed, as the bank says under `flows`. They stay until the next call of `Player::flows`, start and end softly, and never repeat. The loudest 16 are heard. Give each its own `id` for as long as it lasts.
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
3. **Only flows can move.** An event's sound stays where it began, so a voice or an engine that isn't noise can't travel yet.
4. **No long music.** WAV only, held in memory.
5. **No echo.** A cave sounds like a field.
6. **Left and right only.** Ahead, behind and above sound the same.
7. **Sound arrives at once,** however far away. Real sound takes 3 s per kilometre, which matters for distant blasts and thunder.
