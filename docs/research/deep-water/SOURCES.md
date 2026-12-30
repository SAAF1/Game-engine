# Sources

How far each was read: **full** = the page or file itself; **part** = the part with the facts; **excerpt** = only a search result's summary (the site could not be opened from this machine). Treat excerpts as leads, not proof.

## Measured by this project
| What | Where | Read |
|---|---|---|
| Real Mac timings of the liquid (cells, move, draw, sorting) and of whole scenes | branch `mac/speed-results` | full |
| How the present liquid works, and its fault (upright streaks) | last commit on `night/liquid`, `crates/eng-bevy/src/water/liquid/` | full |
| Present plan, basin, lumps, sea | `docs/specs/ONE-WATER.md`, `docs/specs/WATER-ABOARD.md`, `docs/OCEAN.md`, `crates/eng-ocean/src/` | full or part |
| Earlier research and the critique "still seven systems sharing a receipt book" | `docs/research/round23/`, `docs/research/water-rendering-tricks.md` | part; many of their numbers are guesses |

## Measured by me, on this server (one core, Intel Xeon 2.6 GHz, not a Mac)
Code: [`prototype/`](./prototype) (`main.rs`, `draw.rs`, `bench.rs`: quick and plain, to learn from, not to ship). [Pictures](https://github.com/SAAF1/Game-engine/tree/4454381791c1a538a6cbaa930e43e7fb6d0821e8/docs/pictures/2026-12-28-one-water). Results are in DESIGN.md, section 2.

## Moving water
| Source | Used for | Read | Licence of code |
|---|---|---|---|
| [ST-FLIP, Braun, Winchenbach, Bender, Thuerey, 2026](https://ge.in.tum.de/download/ST-FLIP.pdf), [page](https://animation.rwth-aachen.de/publication/05101/) | Pieces scattered in time as well as place; steps about ten times longer than usual, 2 to 8 times faster in the authors' tests, almost no extra cost per step | excerpt | not checked |
| [Implicit Density Projection, Kugelstadt et al.](https://animation.rwth-aachen.de/publication/0566/) | A second solve that gives crowded pieces room, so long steps lose no water | excerpt | - |
| [Mass-full FLIP, Gerszewski and Bargteil 2013](https://cal.cs.umbc.edu/Papers/Gerszewski-2013-PAO) | Pressure that only pushes, never pulls: water tears freely in large splashes | excerpt | - |
| Narain et al. 2009 (crowds), 2010 (sand) | Same push-only rule in other fields | excerpt | - |
| [blub](https://github.com/Wumpf/blub) | FLIP/APIC with density projection in Rust and wgpu; its notes say the projection "improves quality tremendously" at long steps; not working on Mac | full README | MIT |
| [Nbickford FluidSimulation](https://github.com/Nbickford/FluidSimulation) | 900,000 FLIP pieces at 30 pictures/s on a laptop | full README | none stated: do not copy |
| [PB-MPM](https://github.com/electronicarts/pbmpm) | Stable at any step, but every pass still touches every piece | full README | BSD-3 |
| [Splash](https://github.com/matsuoka-601/Splash), [WebGPU-Ocean](https://github.com/matsuoka-601/WebGPU-Ocean) | MLS-MPM with 1 or 2 steps a picture; about 100,000 pieces on built-in graphics | full README | MIT |
| [FLIP on sparse GPU grids, Wu 2018](https://people.csail.mit.edu/kuiwu/GVDB_FLIP/gvdb_flip.pdf) | 29 million pieces, 1.8 s a picture on a workstation card | excerpt | - |
| [FLIP on CPU and GPU, 2024 thesis](https://arxiv.org/abs/2404.01931) | Exists on both; timings not seen | excerpt | - |
| Position Based Fluids, Macklin and Müller 2013 | 128,000 pieces, 8.4 ms on a GTX 680 (as quoted in the project's own research) | second hand | - |
| Chentanez and Müller 2010, 2011; Chentanez, Müller, Kim 2014/15 | Height field + 3D cells + pieces, bulk water changing form | excerpt | - |
| Fujisawa 2017; Ojeda and Susín 2013; Thürey 2006; Suchde 2024 | Joining shallow water or thin film to 3D pieces | excerpt | - |
| Casulli; SWASH | One solver whose single layer becomes shallow water | excerpt | - |

## Drawing water
| Source | Used for | Read |
|---|---|---|
| [Narrow-Range Filter, Truong and Yuksel 2018](https://www.cemyuksel.com/research/papers/narrowrangefilter.pdf) | Smooths the drawn surface without smearing across real edges; no milliseconds seen | excerpt |
| [Narrow-Band Screen-Space Fluid Rendering, Oliveira and Paiva 2022](https://diglib.eg.org/handle/10.1111/cgf14510) | Draws only pieces near the surface: 2.4 times faster on average, 44% less memory | excerpt |
| [Screen-space fluids in VTK](https://kitware.com/screen-space-fluid-rendering-vtk) | Narrow-range is its default, judged better than the bilateral filter | excerpt |
| Yu and Turk 2013 (stretched kernels) | Flattened grains make flat water | known work, not re-read |
| Ihmsen 2012 (spray, foam, bubbles) | Air as something water carries | excerpt |

## The machine
| Source | Used for | Read |
|---|---|---|
| wgpu-hal, wgpu-types and naga 30.0.2, local source | Float atomic add and subgroups are offered on M1; 64-bit atomics are not | part |
| [metal-benchmarks](https://github.com/philipturner/metal-benchmarks) | Small caches on Apple chips: keep pieces in order | part |

Two searches for shipped games with timed loose water on the processor found none. That gap is real, not an oversight.
