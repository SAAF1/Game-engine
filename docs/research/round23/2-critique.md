# Attack on `ONE-WATER.md`

1. **`ONE-WATER.md` is still seven systems sharing a receipt book:** It splits one wave into sea formula, `Loose layer`, `Basin`, `Lump`, stateless `Pieces`, camera-woken 3D `Liquid`, and `Film`—making one wave switch physics engines five times between the rail and the lower deck. `[worked out]`
2. **Camera-woken `Liquid` breaks your own Rule #5:** `ONE-WATER.md` says `Liquid` wakes up only "near the eye" yet also says it collides with masts, falls down hatches, and feeds back into `Lump`; if turning the camera switches between ballistic `Lump` and colliding `Liquid`, physics depends on the camera. `[worked out]`
3. **`100,000–200,000` pushing particles will blow the `+3 ms` M1 Pro budget by `3–6×`:** Even on a GPU with `~192 GB/s` bandwidth (nearly identical to M1 Pro's `200 GB/s`), `100k–128k` PBF particles took `8.4–17.2 ms` per frame for simulation alone before rendering ([Macklin & Müller 2013](https://mmacklin.com/pbf_sig_preprint.pdf) `[source]`). `[worked out]`
4. **Stateless `Pieces` will clip through masts, guns, and rails—and choke tile overdraw:** Expanding a `0.1–1 m³` `Lump` into `1,000` screen-sized pieces from `(lump, t)` alone ignores obstacles and stacks `20–80` alpha-blended quads per pixel on the ship, hammering the exact pixel-coloring stage where M1 Pro is already slow. `[worked out]` `[guess]`
5. **The fix is ruthless subtraction:** Cut `Loose layer` as a separate solver, never wake 3D physics by camera, carve ocean dents with negative **Wave Particles** that radiate and heal naturally ([Yuksel et al. 2007](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`), and give foam 3D thickness via real height lift + 4-step parallax + subsurface depth shading. `[worked out]`

---

## 1. Where `ONE-WATER.md` Is Still a Pile of Systems With a Nice Name

Sharing one `Lump` struct is good bookkeeping, **not** unified physics. Look at what happens to a single storm wave in your plan:

1. **Sea formula** (`Sheet` #1) feeds **Loose layer** (#2), a separate 2D grid holding loose water, air, and speed at `5 Hz` far / `30 Hz` near.
2. **Loose layer** spawns a `0.1–1 m³` **Lump** (#3), a single ballistic point with spin.
3. On screen, the GPU expands `Lump` into `10–1,000` stateless **Pieces** (#4) that do not collide with anything.
4. When a `Lump` nears the eye and a rail/mast/hatch, it wakes a 3D **Liquid** block (#5) of pushing particles—which then converts *back* into `Lump` or into **`Basin`** (`Sheet` #6, a separate 2D deck heightfield!).
5. **`Basin`** flows to a hatch edge, deletes height, spawns a **Lump** (#3 again), which wakes another **Liquid** block (#5 again), while **Film** (#7) records wetness on surfaces.

**This is wrong for three concrete reasons:** `[worked out]`
- **Two conflicting deck truths:** Running both `Basin` (2D grid) and `Liquid` (3D pushing particles near the eye) over the same wave-on-deck means either `Liquid` changes how water splits around the mast and drains down the hatch (violating your Rule #5: *"amounts and pushes never follow the camera"*), or `Liquid` is visual-only eye candy painted over `Basin` (literally rebuilding the "hodgepodge of two systems" `@saaf1` rejected).
- **Redundant `Loose layer`:** Why does a separate `5 Hz / 30 Hz` 2D grid sit between the sea and `Lump`? A ship sailing across the `5 Hz → 30 Hz` boundary will hit a temporal seam, and foam + detachment already belong in the **local conserved wave/perturbation patch** around active bodies and breaking crests.
- **Stateless `Pieces` lie about geometry:** A `1 m³` `Lump` is `1 m` wide. Expanding it into `1,000` visual pieces from `(lump, t)` alone means pieces pass straight through masts, shrouds, cannons, and rails whenever `Liquid` is asleep or off-block.

---

## 2. Which Joints Will Show—and What Hides Them Physically

Every boundary where water changes data structure will visibly pop unless physics and optics match across it: `[worked out]`

| Joint | Why it will visibly show | What hides it for physical reasons |
|---|---|---|
| **Sheet ↔ Lump** | A `0.1–1 m³` lump is `0.46–1.0 m` wide. Suddenly popping a discrete blob out of a mirror-smooth wave formula creates a hard silhouette and shading seam—smooth Fresnel sheet beside fuzzy sprites. | Draw the ocean sheet and coherent 3D liquid into **one shared water depth + normal + thickness + air buffer** before shading, so both use the exact same water shader ([Chentanez & Müller 2010 §2.5.3](https://matthias-research.github.io/pages/publications/hfFluid.pdf) `[source]`; [Truong & Yuksel 2018](https://ttnghia.github.io/posts/narrow-range-filter/) `[source]`). Let the sheet steepen into a stretched neck before detaching so specular breaks naturally. |
| **Lump ↔ Pieces & Liquid** | Scaling `Pieces` (`10 → 1,000`) and waking `Liquid` by camera distance causes resolution pops, obstacle-clipping glitches, and sudden trajectory bends the instant `Liquid` turns on. | **Never switch collision or trajectory by camera.** Keep ship-frame physics camera-independent; let camera distance control *only* sub-pixel visual refinement (a `1 cm` drop is `< 0.5 px` beyond `~20 m` at `1707×960`, so splitting only below sub-pixel angular size is invisible to the eye). |
| **Pieces ↔ Foam (`Loose layer`)** | Fast white airborne streaks vanishing on impact and stamping a flat 2D opacity mask looks like painted decals on a trampoline—the exact bug you are escaping. | Real impacting water **plunges below the surface** as an entrained bubble cloud (turquoise-green subsurface scatter), then buoyant bubbles **rise over `0.5–2 s`** into a raised 3D foam mound that drains outward into lace. Match impact velocity to plunge depth + rising 3D foam height. |
| **Basin ↔ Liquid / Hatch** | Handing off from 3D `Liquid` over the rail to 2D `Basin` on deck flattens turbulent 3D splashes abruptly; at a hatch lip, `Basin` snaps into discrete `Lump` beads instead of a curling sheet. | Either run **one ship-local sparse 3D brick solver** for rail + deck + hatch (no `Basin` handoff), or overlap `Basin` and `Liquid` over a 2-cell transition matching velocity + free-surface height and composite both in the same screen-space surface pass. |

---

## 3. What Will Be Too Slow—and What to Do Instead

1. **Testing `100,000–200,000` pushing `Liquid` particles on M1 Pro (`ONE-WATER.md` line 56) will miss `+3 ms` badly.**
   - In [Macklin & Müller (2013)](https://mmacklin.com/pbf_sig_preprint.pdf) `[source]`, Position Based Fluids on an NVIDIA GTX 680 (`~192 GB/s` bandwidth, very close to M1 Pro's `~200 GB/s` unified memory `[worked out]`) took **`4.2 ms/step × 2 sub-steps = 8.4–10 ms/frame` for `128k` particles** (`3` iterations) and **`4.3 ms/step × 4 sub-steps = 17.2 ms/frame` for `100k` particles**—simulation *only*, with `66–79%` spent in neighbor finding (`28%`) and constraint solves (`38–51%`). Adding rendering, ocean shading, and `Basin` pushes `100k–200k` well past budget. `[worked out]` `[guess]`
   - **Do instead:** Cap interacting 3D `Liquid` at **`16,000–40,000` active parcels** (`15–20 cm` base size in sparse `8³` ship-local bricks, [Wu et al. 2018](https://people.csail.mit.edu/kuiwu/GVDB_FLIP/gvdb_flip.pdf) `[source]`), solve pressure at **`30 Hz`** (extrapolate positions at `60 Hz`), and reserve high counts (`50k–150k`) strictly for **non-interacting** GPU ballistic/visual micro-drops. `[worked out]` `[guess]`
2. **Expanding `200–500` lumps into `10–1,000` translucent `Pieces` each (`50k–300k` alpha sprites) will crush M1 Pro fragment/tile time.**
   - Remember: coloring sea pixels is already your #1 cost. Stacking `20–80` translucent quads over the bow and deck stalls Apple Silicon tile-based deferred rendering (TBDR) and defeats hidden-surface removal. `[worked out]` `[guess]`
   - **Do instead:** Splat coherent lumps/liquid into an opaque-style depth + normal + thickness buffer (zero lighting during splat), run a fast separable Narrow-Range filter ([Truong & Yuksel 2018](https://ttnghia.github.io/posts/narrow-range-filter/) `[source]`), and shade water **once per pixel**. Draw fine translucent mist at **half resolution (`~854×480`)** with a hard per-tile overdraw cap (`≤ 4–6` layers). `[worked out]` `[guess]`
3. **Naive GPU readback (`ONE-WATER.md` line 62) stalls if synchronized, though UMA makes tiny async summaries cheap.**
   - Never read back a full grid or block the CPU waiting on the current frame. On M1 Pro shared memory, write a tiny `≤ 1 KB` summary (deck water mass, center of mass, impulse per zone) into a 3-slot ring buffer read `2` frames late—or keep coarse `Lump` / zone mass ledgers on CPU so gameplay never waits on the GPU. `[worked out]`

---

## 4. How to Take a Dent Out of a Formula Sea Without a Visible Hole or Jump

Naively subtracting a static Gaussian `-A exp(-r²/2σ²)` from an analytical ocean formula fails twice: (a) the real wave crest travels forward at phase speed $c_p$ while the static dent stays behind and carves a bizarre pit in the trough `0.5 s` later; (b) fading the dent out over time creates a visible pop and invents water out of thin air. `[worked out]`

**Do this instead — Volume-Conserving Negative Wave Particles + Local SWE Ring:**
- **Open sea (anywhere, O(1) per breaking event):** Use **negative-amplitude Wave Particles** ([Yuksel, House & Keyser 2007 §3 & §4.1](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`; `100,000` wave particles took `5.87 ms` total on a 2007 GeForce 7900, and `< 10,000` looked nearly identical `[source]`).
  1. When volume $V$ tears off a crest moving at $\mathbf{c}$, spawn a smooth $C^2$ radial depression ($D_i = \frac{a_i}{2}(\cos(\pi r / R_i)+1)$ for $r < R_i$) whose integral equals $-V$, with initial drift matching the local wave group/orbital flow so it **rides the breaking crest** instead of falling into the trough.
  2. Immediately split it into an **expanding circular wavefront** of `6–12` negative wave particles (each subdividing into 3 children when spacing exceeds $R_i/2$, with amplitude divided by 3, [Yuksel et al. 2007 §3.2](https://www.cemyuksel.com/research/waveparticles/waveparticles.pdf) `[source]`).
  3. **Why there is zero hole and zero jump:** As the ring expands in 2D, amplitude decays physically as $1/\sqrt{r}$ while total displaced volume stays conserved over the widening ring! Within `2–4 s` the height drop falls below `2 mm` (invisible under storm chop) and can be retired cleanly with zero pop. When the lump lands back in the sea, inject a **positive** wave particle ring of integral $+V$! `[worked out]`
- **Around ships (where wakes and reflections matter):** Run a small local Shallow-Water perturbation grid $(\Delta\eta, \Delta\mathbf{u})$ with 10-cell Perfectly Matched Layer (PML) absorbing borders laid over the formula sea ([Chentanez & Müller 2010 §2.1.4](https://matthias-research.github.io/pages/publications/hfFluid.pdf) `[source]`). Subtracting $-V/\Delta x^2$ from `Δη` physically draws surrounding water inward and radiates a smooth trough ring that exits the PML without reflecting. `[source]` `[worked out]`

*(Note on `ONE-WATER.md` line 27: [Barthelemy et al. 2015/2017](https://arxiv.org/abs/1508.06002) `[source]` confirms $U_{\text{fluid}}/C_{\text{crest}} \approx 0.85$ warns of breaking up to `1/5` of a wave period early—great for deep-water crest lookahead, but note it is for deep-to-intermediate flat bottoms $d/\lambda \in [0.2, 1.0]$, not shallow shoaling surf or hull slams.)*

---

## 5. What Should Decide How a Lump Breaks Into Threads, Sheets, and Drops (Not Balls or Fog)

Random spherical scatter creates **balls** (if big) or **fog** (if tiny). Real liquid fragmentation is a deterministic three-stage cascade driven by **strain orientation**, **aerodynamic Weber number**, and **capillary retraction** ([Villermaux 2020](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/fragmentation-versus-cohesion/B21FBC08A4C64585FFE4D594316B5AF4) `[source]`):

1. **Carry a deformation frame, not just spin:** Give each `Lump` three principal stretch axes $(\mathbf{e}_1, \mathbf{e}_2, \mathbf{e}_3)$ (or APIC matrix `C`) initialized by the birth event—a hull impact flattens along impact normal $\mathbf{n}$ into a thin fan sheet; wind-sheared crest tearing stretches along $\mathbf{v}_{\text{rel}} = \mathbf{v}_{\text{lump}} - \mathbf{v}_{\text{wind}}$. `[worked out]`
2. **Drive breakup regime by Weber number $\mathrm{We} = \rho_{\text{air}} |\mathbf{v}_{\text{rel}}|^2 d / \sigma$ and breakup age $\tau = t / t_b$:**
   - Critical breakup occurs around $\mathrm{We}_{\text{cr}} \approx 11 \pm 2$ ([Ling & Mahmood 2023](https://arxiv.org/html/2305.00124v1) `[source]`).
   - **$\mathrm{We} < 11$:** Stays coherent (thick sheet or oscillating glob—zero spray). `[source]`
   - **$11 \le \mathrm{We} \lesssim 60$ (Rayleigh-Taylor / bag-and-rim):** Flattens into a thin curved veil; holes open and retract at the Taylor-Culick speed $u_{\text{TC}} = \sqrt{2\sigma / (\rho h)}$ ([JFM 2023](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/nongalilean-taylorculick-law-governs-sheet-dynamics-in-unsteady-fragmentation/9A35C48C86EEFC7A116F3D57CE568B55) `[source]`), gathering water into a web of **thick rims and threads** before pinching off. `[source]` `[worked out]`
   - **$\mathrm{We} \gtrsim 80$ (shear-induced stripping):** Wind strips fine ribbons and mist continuously off the rim along $-\mathbf{v}_{\text{rel}}$ ([Ling & Mahmood 2023](https://arxiv.org/html/2305.00124v1) `[source]`).
   - Breakup timescale scales with $t_b \propto (d / |\mathbf{v}_{\text{rel}}|) \sqrt{\rho_l / \rho_g}$ (`~28.5 × d / |v_rel|` for water/air, Pilch-Erdman scaling `[source]`). `[worked out]`
3. **Render the three stages in order as $\tau$ advances (`0 → 1+`):**
   - **$\tau < 0.3$ (Sheet):** Anisotropic flattened ellipsoid/ribbon in the unified surface pass (glossy green-white water veil).
   - **$0.3 \le \tau < 1.0$ (Threads):** Voronoi-rim filaments along $(\mathbf{e}_1, \mathbf{e}_2)$—aligned chains of stretched capsules, never isotropic noise.
   - **$\tau \ge 1.0$ (Drops + mist):** Corrugated ligaments pinch into a **broad Gamma drop-size distribution** ([Villermaux 2020](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/fragmentation-versus-cohesion/B21FBC08A4C64585FFE4D594316B5AF4) `[source]`) spaced along each thread curve: heavy `3–10 mm` drops arc cleanly forward, while `< 0.5 mm` droplets experience much higher drag acceleration ($\propto 1/d$) and peel off into wind-streaked mist! `[worked out]`

---

## 6. How Foam Gets Real 3D Thickness Cheaply (Open Sea & Deck)

Foam looks painted on when you store a single `foam_amount` scalar and `lerp(water, white, foam)`. Real sea foam is **aerated volume** with physical height $h_f$ above the clear water surface (`2–15 cm` fresh pillows; `1–3 mm` draining lace) and **depth-dependent light transport**. `[worked out]`

You can get real 3D foam on **both** open sea and deck inside the same single water shader for tiny cost:
1. **Store foam height $h_f$ and air fraction $\phi$ (not flat opacity):** On open sea, $h_f$ comes from landing/breaking air injection and decays via exponential drainage ($\dot{h}_f = -k_d h_f$); on deck, high-$\phi$ parcels expand in radius by $(1-\phi)^{-1/3}$ and ride buoyantly on top of clear deck water. `[worked out]`
2. **Real vertex lift + 4-step Parallax Occlusion Mapping (POM) at close range:**
   - Within `~60 m` (open sea) and across the entire deck, lift the rendered water surface upward by $+h_f$ so thick foam pillows (`3–12 cm`) have a **real 3D silhouette** over the clear leading edge of a wave or deck bore.
   - Inside `< 20 m`, run **4-step POM** on a 2-channel `bubble_height + lace_hole` map scaled by $h_f$. That adds scalloped `2–5 mm` 3D bubble rims **and** offsets a **micro contact-shadow** onto the dark water or wet oak underneath—instantly breaking the "sticker" look. `[worked out]`
3. **Height-gradient normals + Beer-Lambert multiple-scattering shading:**
   - Perturb the water normal by $\nabla(\eta + h_f)$ plus bubble-dome micro-normals so foam pillows have a **bright sunlit face** and a **cool self-shadowed leeward face** (matching our Round 15/20 target measurements: overcast foam sits mostly at luma `140–214`, never uniform `255`).
   - Compute optical opacity from thickness via $1 - e^{-\sigma_t h_f}$: thick `> 5 cm` pillows are opaque creamy white with warm backlit rim glow; thin `< 5 mm` lace is semi-translucent so dark teal water and mirror-wet oak shine through every bubble hole. `[worked out]`
