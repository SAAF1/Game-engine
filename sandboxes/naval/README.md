# Naval
Milestone 1's physics gates: two test hulls, crates, people and a volley at sea.

```sh
cargo xtask sim --soak                       # every gate, 10 simulated minutes each
cargo test -p naval                          # most of them, for half a minute to two
cargo test -p naval --test scenes -- --ignored   # write the scene files again
```

- [`src/lib.rs`](./src/lib.rs) holds the limits. Loosening one is its own pull request, approved by `@saaf1`. A gate marked `known_failure` is played and printed, but doesn't make the command fail.
- [`scenarios/`](./scenarios) holds a scene per gate and the two hulls. They are written by [`tests/scenes.rs`](./tests/scenes.rs), like the `m1` scenes in [`scenarios/`](../../scenarios/README.md). Change them there.
- `lifted_*` scenes keep the forces from before waves pushed ships ([`src/lifted.rs`](./src/lifted.rs)). Only `cargo xtask sim` and the tests play them that way; `shot`, `view` and the rest use the new forces and say so.

## How movements die out in calm water
`cargo test --release -p naval --test calm_water -- --nocapture` lets go of a ship in the shape of the cooked test ship: 345 t, 29 m long, 7.7 m wide, 2.9 m deep.

| Movement | One linear drag (before) | [Water on her shape](../../crates/eng-ocean/README.md#the-water-around-a-hull) | A real brig of this size |
|---|---|---|---|
| Heave from 0.3 m | swing 2.6 s, held back 14% of critical | 4.4 s, 28% | 3.4 to 4.8 s [1], 20 to 45% [2] |
| Pitch from 3° | 3.1 s, 14% | 4.5 s, 27% | 3.2 to 4.8 s [1], 20 to 45% [2] |
| Roll from 10° | 6.9 s, 16% | 7.6 s, 4.2% | 6 to 8.5 s [3], 2 to 10% [4] |
| 5 m/s ahead, after 30 and 60 s | 0.1 and 0.0 m/s | 3.7 and 3.2 m/s | 2.9 to 4.0 and 2.1 to 3.2 m/s [5] |
| 1 m/s aside, after 10 and 60 s | 0.27 and 0.0 m/s | 0.64 and 0.23 m/s | 0.5 to 0.8 and 0.1 to 0.35 m/s [6] |

The drag in rolling was chosen to land in its range. The other rates weren't fitted. The test ship herself still has the one drag, because the `m1` scenes were made for it: with the water on her shape she rolls to 11° there instead of 6°, and crates creep 19 cm where 10 are allowed.

No measurements of a real brig were found, so most ranges are worked out from her size. "From memory" means that the source couldn't be opened from here.

1. Lifting force of the water line against her mass plus the water she carries along. That is half a circle of water below each slice, ρπB²/8 per metre (Lewis 1929; Newman, *Marine Hydrodynamics*, 1977), here about as much as she weighs. From memory.
2. From the waves each slice makes (Yamamoto, Fujino, Fukasawa 1980; used by Jensen, Mansour, Olsen 2004, [DOI](https://doi.org/10.1016/S0029-8018(03)00108-2)). The method is from memory, the range is ours.
3. 2π·k/√(g·GM), with GM 0.9 m and k 0.38 to 0.45 of her width: textbook rule, from memory.
4. Typical ships without bilge keels: 5 to 10%, [Aalto University lecture notes](https://mycourses.aalto.fi/pluginfile.php/1402792/mod_folder/content/0/SD06/01.%20SD06_Lecture%20notes.pdf). A 10 m yacht let go in calm water: 2.5% without sail and 7.9% with, [Curtin University](https://cmst.curtin.edu.au/wp-content/uploads/sites/4/2016/05/2000-21.pdf). Both seen as search extracts only.
5. Friction by the ITTC 1957 line plus waves as in Froude's towing of HMS Greyhound, 1874. From memory.
6. ½ρ·C·L·T·v² with C 0.7 to 1.2 (Hoerner, *Fluid-Dynamic Drag*, 1965), against her mass plus the water beside her. From memory.

Under sail a brig slips aside by about 5 to 12°: 8° up to six knots by Mossel, 6 to 12° by Dick and Kretchmer, both in [Willis, *The Northern Mariner* 13](https://cnrs-scrn.org/northern_mariner/vol13/tnm_13_4_29-39.pdf), seen as a search extract only.

### How she rides the waves
The detailed ship over 180 s, before with one linear drag and after with the water on her shape and push and helm tuned again, in lines of 20 s from `cargo run --release -p eng-sim --example rides -- scenarios/<scene>.scenario.ron 180`:

| Scene | | Slides aside, means | Slides aside, most | Pitch, most | Heel, most | Speed ahead, means |
|---|---|---|---|---|---|---|
| `seas_calm` | before | 1 to 46° | 75° | 2.2° | 9° | 1.5 to 4.1 m/s |
| | after | 0 to 13° | 17° | 1.4° | 9.6° | 3.3 to 5.3 m/s |
| `breeze` | before | 0 to 21° | 34° | 7.9° | 13° | 2.7 to 4.0 m/s |
| | after | 1 to 8° | 14° | 3.5° | 14° | 3.8 to 5.2 m/s |
| `seas_storm` | before | 3 to 50° | 90° | 14° | 24° | 1.5 to 3.9 m/s |
| | after | 0 to 13° | 53° | 8.9° | 26° | 2.7 to 5.0 m/s |

A real brig: 5 to 12° aside, see above. The short peaks in the storm are waves carrying her sideways, not the hull slipping. No measured pitch of a brig was found. In every scene she stays up from start to end, but a storm of this size can roll her over: in one try with more push, a 6.6 m wave from the side did. Her righting arm is at most 0.25 m, at 30° of heel, and gone at 52°.
