# eng-audio
Turns what happens in a simulation into sound around a listener. No Bevy, no pictures, no game words. Why it mixes by itself: [ADR-011](../../docs/decisions/ADR-011-sound.md).

**Making this faster, or building on it:** see the proposed savings in [SAVINGS.md](../../docs/SAVINGS.md). Optional.

| Need | Use |
|---|---|
| Read and check a sound file | `Bank::load`; [`banks/plain.sounds.ron`](./banks/plain.sounds.ron) is a small set to start from |
| Sound without a sound card | `Player::record`, then `recording` and `write_wav` |
| Sound from the speakers | `Player::speakers`, with the feature `speakers` |
| Say what happened, once per simulation step | `Player::step` with `Event`s, the `Listener` and the `Weather` there |
| Hear a running `Sim` | `Hearing`: give it the `Sounds` of a folder, then call `step` with `Now::of` after every step of the simulation |
| Hits and footsteps of any physics world | `Foley`: say what each body is made of, then `listen` after every physics step |
| Walls and roofs | `Physical` asks any `PhysicsApi` with rays. `Open` has none |

```sh
cargo test -p eng-audio
cargo run -p eng-audio --example tour -- out/tour.wav   # half a minute to listen to
cargo bench -p eng-audio
```

## Good to know
- **Event ids** must be the same in every run and never used twice. They choose the variation, so nothing has to be saved.
- **Impacts** name two materials and an impulse. Pairs the bank doesn't list use `other_impacts`. Up to 10 times the bank's reference impulse twice as hard is 6 dB louder, from there to 1000 times each ten times harder is 5 dB louder, and then no more.
- **Far sounds come later,** at 343 m/s, in the first step in which they have got to where the listener is by then. Nearer than 2 m they come at once. When the listener jumps, more than 5.7 m in a step as at a camera's cut, what has passed the new place already is forgotten. At most 256 are on their way: then the quietest at the listener go, and count in `Player::dropped`. They aren't in a saved game either.
- **Heavy things sound lower.** `Event::mass` is that of what fell, and `Foley` fills it in. The bank says how strongly (`pitch_falls`, 0 turns it off) and at which mass a sample stays as it is (`pitch_mass_kg`). The mass alone never makes a sample slower than a quarter or faster than one and a half times. The sound's own `pitch_spread` comes on top.
- **`Hearing`** reads one `*.sounds.ron` and, if there, a `*.surfaces.ron` and a `*.weather.ron`. Things without a material get the bank's ordinary sound, a wrong name is an error, and without weather the air is still.
  - It follows what comes, goes, is put away or gets another body. Say what something new is made of with `Hearing::made_of` and its lasting `Name`, before the next `Hearing::step`.
  - It listens as a person, or from a place such as a camera, whose own speed makes no wind.
- **`Foley`** finds what can be heard in any `PhysicsApi`. Which materials sound how is in the bank, under `impacts` and `steps`.
  - One landing is one thud, however many corners touch and however many planks it lands on: the strongest blow counts. On several materials the blow is shared among them.
  - A hit is as hard as the change of the thing's own speed. Rolling and lying still are silent, and so are falls of a centimetre. What rolls off a kerb of 8 cm or more is heard, except big barrels at walking pace, which need 12 cm. At 6 m/s and more a rolling thing can hop, and then its landing is heard. A ball of 5 cm knocks between planks, because physics rounds their edges.
  - Sometimes a hit is heard one step after physics reports it, because physics can report a contact just before the two touch.
  - A crate that lands on loose planks is too quiet.
  - What was hit muffles the hit for those behind it, so one body can be ground, walls and roof. The thing that fell never does.
  - Footsteps follow the way over the ground someone stands on, so standing on a moving deck makes none. Faster people take longer steps, and more of them. Falling, sliding and climbing ladders are silent, and landing is one step, as loud as the speed against the ground.
  - Things that hit a person make no sound: `eng-physics` doesn't report those contacts.
  - It isn't in a saved game. After loading, the next footstep comes at most a stride late, and what is about to land still thuds.
  - A material belongs to a whole body. Make floors of another material a body of their own.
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
| Heard after the step in which it arrives began | At most 4.1 ms of the 16.7, in 300 events |
| A bang 171.5 m away | Heard after 30 steps, by someone who flies away at 100 m/s after 42, by someone who comes after 23, give or take one |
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
2. **Nobody has listened to speakers yet.** They were tried with a made-up sound server on Linux: sound arrives, and when the server goes away, `step` returns an error after about a second. No machine here has a sound card, and on macOS and Windows nobody has tried it at all.
3. **A sound stays where it began.** Things that keep sounding while they move, such as engines, a fire on a cart or a voice, aren't supported. Before you change how sounds start or end, read [LATER.md](../../docs/LATER.md), the wishes this must leave possible.
4. **No long music.** WAV only, held in memory.
5. **No echo.** A cave sounds like a field.
6. **Left and right only.** Ahead, behind and above sound the same.
