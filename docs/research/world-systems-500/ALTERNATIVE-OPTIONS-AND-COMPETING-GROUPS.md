# Alternative Options & Competing Technique Groups (31 Groups, 133 Blueprints)

> **Likely Duplicative — Benchmark & Pick One:** Every group below contains genuinely distinct algorithms or architectures that solve the **same** engineering problem. They are preserved side-by-side so implementation agents can benchmark them head-to-head on M1 Pro / RTX 4090 without double-counting their savings or VRAM budgets.

## Summary of All 31 Competing Groups

| Group | Domain | Members | Count | Status |
|---|---|---|---:|---|
| `CG-D01-A` | D01 | [`W001`](./domains/01-large-worlds-terrain-cliffs-origin.md#w001--observer-agnostic-cdlod-quadtree-with-continuous-vertex-morphing--f64-node-origins), [`W002`](./domains/01-large-worlds-terrain-cliffs-origin.md#w002--toroidal-gpu-geometry-clipmaps-with-incremental-l-strip-updates--1616-sub-tile-hi-z-culling), [`W003`](./domains/01-large-worlds-terrain-cliffs-origin.md#w003--gpu-concurrent-binary-trees-cbt-longest-edge-bisection-leb-terrain), [`W004`](./domains/01-large-worlds-terrain-cliffs-origin.md#w004--sparse-virtual-heightfield-meshlets-64-triangle-compute-clusters-with-error-metric-lod) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D01-B` | D01 | [`W026`](./domains/01-large-worlds-terrain-cliffs-origin.md#w026--sparse-hermite-dual-contouring-voxel-chunks-16³-bricks-for-arbitrary-overhangs--caves), [`W027`](./domains/01-large-worlds-terrain-cliffs-origin.md#w027--heightfield-hole-cut--modular-analytical-sdf-csg-tunnel--cavern-shells), [`W028`](./domains/01-large-worlds-terrain-cliffs-origin.md#w028--layered-depth-map-ldm--multi-value-heightfield-stack-for-arches--shallow-overhangs), [`W029`](./domains/01-large-worlds-terrain-cliffs-origin.md#w029--sparse-8³-quantized-sdf-octree-brick-map-with-marching-tetrahedra-extraction) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D01-C` | D01 | [`W039`](./domains/01-large-worlds-terrain-cliffs-origin.md#w039--runtime-baked-sparse-virtual-texture-svt-terrain-material-cache-128128-physical-pages), [`W040`](./domains/01-large-worlds-terrain-cliffs-origin.md#w040--dominant-plane-stochastic-hex-tiled-triplanar-shading-zero-3-axis-fetch-blowup), [`W041`](./domains/01-large-worlds-terrain-cliffs-origin.md#w041--visibility-buffer-deferred-terrain--cliff-material-resolve-pass), [`W042`](./domains/01-large-worlds-terrain-cliffs-origin.md#w042--height-modulated-top-2-layer-splatting-with-packed-rgba8-control-map) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D02-A` | D02 | [`W051`](./domains/02-coastlines-shoaling-surf-streaming.md#w051--fenton-mckee-explicit-finite-depth-dispersion--greens-law-shoaling-bridge-for-eng-ocean), [`W052`](./domains/02-coastlines-shoaling-surf-streaming.md#w052--precomputed-multi-direction-mild-slope--parabolic-refraction-diffraction-maps-swan-lite-offline-cook), [`W053`](./domains/02-coastlines-shoaling-surf-streaming.md#w053--gpucpu-hybrid-airy-wavelet-phase-field-advection-evolving-e140-to-sim-coupled-coastal-dispersion) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D02-B` | D02 | [`W073`](./domains/02-coastlines-shoaling-surf-streaming.md#w073--multi-resolution-nested-ring-paged-sector-grid-256-m--1-km--4-km-with-dwell-cooldown), [`W074`](./domains/02-coastlines-shoaling-surf-streaming.md#w074--hilbert-curve-space-filling-b-tree-spatial-cache-for-non-uniform-world-density), [`W075`](./domains/02-coastlines-shoaling-surf-streaming.md#w075--velocity-extruded-frustum-cone--ballistic-horizon-prefetcher-evolving-f29), [`W076`](./domains/02-coastlines-shoaling-surf-streaming.md#w076--hierarchical-hlod-merged-super-chunk-dependency-dag-single-draw-call-horizon-folding) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D02-C` | D02 | [`W095`](./domains/02-coastlines-shoaling-surf-streaming.md#w095--event-driven-macro-discrete-event-queue-for-unloaded-sectors-zero-per-tick-polling), [`W096`](./domains/02-coastlines-shoaling-surf-streaming.md#w096--closed-form-analytical-catch-up-integrator-on-sector-reload-evolving-f31), [`W097`](./domains/02-coastlines-shoaling-surf-streaming.md#w097--hierarchical-coarse-grid-continuum-proxy-for-large-scale-off-screen-flows), [`W098`](./domains/02-coastlines-shoaling-surf-streaming.md#w098--sparse-checkpointed-actor-summary-table-1-hz-kinematic-rail-stepping-for-named-entities) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D03-A` | D03 | [`W101`](./domains/03-living-foliage-forests-grass-ground.md#w101--analytic-quadratic-bezier-opaque-grass-ribbons-zero-discard-tbdr-vertex-pull), [`W102`](./domains/03-living-foliage-forests-grass-ground.md#w102--area-conserving-blade-widening--sub-pixel-quad-overdraw-prevention), [`W107`](./domains/03-living-foliage-forests-grass-ground.md#w107--compute-software-rasterized-sub-pixel-grass-splats-into-u32-visibility-buffer-35150-m) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D03-B` | D03 | [`W134`](./domains/03-living-foliage-forests-grass-ground.md#w134--tight-hull-wind-phase-warped-hemi-octahedral-tree-impostors-with-depth-parallax-self-shadowing), [`W135`](./domains/03-living-foliage-forests-grass-ground.md#w135--multi-tree-stand-cluster-canopy-shells-1664-trees-merged-beyond-400-m), [`W136`](./domains/03-living-foliage-forests-grass-ground.md#w136--tight-hull-silhouette-preserving-billboard-cloud-mid-lod-80350-m) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D03-C` | D03 | [`W108`](./domains/03-living-foliage-forests-grass-ground.md#w108--sparse-chunk-delta-trample-grid-0-b-untouched-adr-010-saveable), [`W109`](./domains/03-living-foliage-forests-grass-ground.md#w109--multi-observer-toroidal-gpu-trample-clipmap-fed-by-sim-stamp-stream), [`W111`](./domains/03-living-foliage-forests-grass-ground.md#w111--polyline-swept-capsule-analytical-trail-buffer-for-sharp-wheel--hoof-ruts) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D04-A` | D04 | [`W160`](./domains/04-procedural-physical-audio-synthesis.md#w160--soa-4-wide-simd-complex-phasor-modal-bank-64-modesbody-with-continuous-re-excitation), [`W161`](./domains/04-procedural-physical-audio-synthesis.md#w161--hertzian-contact-duration-impact-exciter-pulse-hardness-dependent-brightness), [`W162`](./domains/04-procedural-physical-audio-synthesis.md#w162--analytical-kirchhoff-love-plate--timoshenko-beam-parametric-modal-generator), [`W163`](./domains/04-procedural-physical-audio-synthesis.md#w163--offline-tet-mesh-fem-eigen-solver-to-compact-modesron-sidecar-in-toolscooker), [`W164`](./domains/04-procedural-physical-audio-synthesis.md#w164--physics-driven-brittle-fracture--shatter-cascade-synthesizer-glass-ceramic-masonry), [`W165`](./domains/04-procedural-physical-audio-synthesis.md#w165--anisotropic-wood-splinter--fiber-snap-acoustic-synthesizer), [`W167`](./domains/04-procedural-physical-audio-synthesis.md#w167--modal-plus-residual-stochastic-transient-hybrid-impact-synthesizer), [`W170`](./domains/04-procedural-physical-audio-synthesis.md#w170--compact-2d-finite-difference-time-domain-fdtd-membrane--drumhead-kernel-1616), [`W171`](./domains/04-procedural-physical-audio-synthesis.md#w171--micro-collision-chatter--resting-bounce-settling-synthesizer-coins-pebbles-shell-casings-shrapnel), [`W200`](./domains/04-procedural-physical-audio-synthesis.md#w200--real-time-frequency-domain-overlap-add-ola-modal-bank-for-ultra-high-density-impacts-256-modes) | `10` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D04-B` | D04 | [`W172`](./domains/04-procedural-physical-audio-synthesis.md#w172--dynamic-lugre-bristle-stick-slip-friction-synthesizer-hinges-brakes-rigging-dragging), [`W173`](./domains/04-procedural-physical-audio-synthesis.md#w173--power-spectral-density-psd-surface-roughness-scrape--rolling-synthesizer), [`W174`](./domains/04-procedural-physical-audio-synthesis.md#w174--real-time-granular-impact-cloud-synthesizer-for-loose-media-gravel-snow-sand-dry-leaves), [`W175`](./domains/04-procedural-physical-audio-synthesis.md#w175--biomechanical-ground-reaction-force-grf-two-peak-footstep--hoof-synthesizer), [`W176`](./domains/04-procedural-physical-audio-synthesis.md#w176--wet-surface-suction-squelch--puddle-splash-formant-synthesizer-mud-wet-cobbles-deck-wash), [`W177`](./domains/04-procedural-physical-audio-synthesis.md#w177--tire-road-acoustic-synthesizer-tread-block-pitch-impact-air-pumping--toroidal-cavity-resonance), [`W178`](./domains/04-procedural-physical-audio-synthesis.md#w178--parametric-bowedrubbed-stick-slip-waveguide-for-metallic-groans--ship-hulldock-fenders), [`W179`](./domains/04-procedural-physical-audio-synthesis.md#w179--hybrid-granular-concatenative-micro-loop-scrubbing-for-ultra-complex-surfaces-deep-mud-brushwood) | `8` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D04-C` | D04 | [`W181`](./domains/04-procedural-physical-audio-synthesis.md#w181--aeolian-vortex-shedding-cylinder-tone-synthesizer-rigging-cables-struts-antennas-arrows), [`W182`](./domains/04-procedural-physical-audio-synthesis.md#w182--cloth-sail--flag-luffing-flutter--whip-crack-impulse-synthesizer), [`W183`](./domains/04-procedural-physical-audio-synthesis.md#w183--curle-dipole-trailing-edge--airfoilblade-whoosh-synthesizer-wings-swings-projectiles), [`W184`](./domains/04-procedural-physical-audio-synthesis.md#w184--rossiter-cavity-flow-resonance-synthesizer-open-windows-cockpits-canyons-gunports-hatches), [`W185`](./domains/04-procedural-physical-audio-synthesis.md#w185--turbulent-boundary-layer-tbl-wind-rush--gust-envelope-upgrade-for-weatherrs), [`W186`](./domains/04-procedural-physical-audio-synthesis.md#w186--foliage-canopy-leaf-rustle--branch-creak-spectral-texture-synthesizer), [`W187`](./domains/04-procedural-physical-audio-synthesis.md#w187--rotating-blade-passing-harmonic--broadband-vortex-synthesizer-propellers-rotors-turbines-windmills) | `7` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D05-A` | D05 | [`W201`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w201--listener-relative-geodesic-shell-emitter-aggregation-300048-voices), [`W202`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w202--auditory-scene-analysis-bregman-common-fate-stream-grouping), [`W203`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w203--stochastic-importance-sampled-voice-reservoir-restir-audio), [`W204`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w204--multiband-erb-spectral-envelope-virtualization-bed-telecom-codec-crowd-floor) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D05-B` | D05 | [`W211`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w211--order-3-spherical-harmonic-compressed-hrtf-sh-hrtf-with-woodworth-itd), [`W212`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w212--parametric-structural-pinna-torso-binaural-model-zero-table-pure-math), [`W213`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w213--hybrid-partitioned-fft-hrir-top-16-hero-voices--parametric-fallback-voices-1764), [`W214`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w214--2nd-order-ambisonics-9-ch-soa-virtual-speaker-binaural-decoder-beyond-e490) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D05-C` | D05 | [`W225`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w225--stochastic-sparse-image-source-ray-cache-with-temporal-coherence--24-raystick), [`W226`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w226--heightfield-horizon-profile-slapback-echo-estimator-zero-raycast-terrain-echoes), [`W227`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w227--compact-directional-acoustic-probe-grid-parametric-early-reflection-baking-beyond-e500), [`W228`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w228--radarsonar-clutter-cell-specular-cluster-tapped-delay-network) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D06-A` | D06 | [`W251`](./domains/06-asset-pipeline-cooker-lods-compression.md#w251--view-sphere-silhouette-weighted-attribute-qem-decimation), [`W252`](./domains/06-asset-pipeline-cooker-lods-compression.md#w252--volumetric-morphological-closing-hlod-proxy-remesher), [`W253`](./domains/06-asset-pipeline-cooker-lods-compression.md#w253--curvature-preserving-sloppy-qem-with-thin-feature-inflation), [`W258`](./domains/06-asset-pipeline-cooker-lods-compression.md#w258--tight-convex-cutout-polygon-trimming-for-hemi-octahedral-impostor-cards), [`W259`](./domains/06-asset-pipeline-cooker-lods-compression.md#w259--automated-multi-plane-billboard-cloud-baker-with-greedy-plane-cover-optimization) | `5` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D06-B` | D06 | [`W274`](./domains/06-asset-pipeline-cooker-lods-compression.md#w274--robotics-friction-cone--force-closure-climb-hold--handhold-extractor), [`W275`](./domains/06-asset-pipeline-cooker-lods-compression.md#w275--voxelized-humanoid-capsule-sweep-vault-ledge--mantle-clearance-graph), [`W276`](./domains/06-asset-pipeline-cooker-lods-compression.md#w276--analytical-dihedral-crease--convex-edge-ledgecover-detector-zero-voxel) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D06-C` | D06 | [`W281`](./domains/06-asset-pipeline-cooker-lods-compression.md#w281--per-texture-rate-distortion-astc-block-size-auto-selector-astcenc-44556688), [`W282`](./domains/06-asset-pipeline-cooker-lods-compression.md#w282--vmf--toksvig-normal-map-mip-variance-baking-into-roughness-mips), [`W283`](./domains/06-asset-pipeline-cooker-lods-compression.md#w283--lean--clean-anisotropic-normal-covariance-mip-baking-for-brushedgrooved-materials), [`W284`](./domains/06-asset-pipeline-cooker-lods-compression.md#w284--rate-distortion-optimized-rdo-uastc--bc7-pre-pass-for-existing-zstd-ktx2-supercompression) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D06-D` | D06 | [`W266`](./domains/06-asset-pipeline-cooker-lods-compression.md#w266--stress-aligned-laguerrevoronoi-pre-fracture-slicer-with-material-anisotropy), [`W269`](./domains/06-asset-pipeline-cooker-lods-compression.md#w269--coacd-collision-aware-convex-decomposition-for-non-walkable-concave-props), [`W270`](./domains/06-asset-pipeline-cooker-lods-compression.md#w270--ftetwild-volumetric-tetrahedral-pre-meshing-for-dirty-artist-breakables) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D07-A` | D07 | [`W316`](./domains/07-procedural-world-assembly-and-qa.md#w316--cga-inspired-ron-split-grammar-interpreter-for-modular-facades--roofs), [`W317`](./domains/07-procedural-world-assembly-and-qa.md#w317--ac-3--backjumping-constrained-wave-function-collapse-wfc-for-3d-modular-kits), [`W318`](./domains/07-procedural-world-assembly-and-qa.md#w318--mixed-integer--sat-floorplan--room-adjacency-graph-solver) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D07-B` | D07 | [`W330`](./domains/07-procedural-world-assembly-and-qa.md#w330--pure-rust-ldr-flip-nvidia-2020-perceptual-error-map--spatial-clustered-jnd-gate), [`W331`](./domains/07-procedural-world-assembly-and-qa.md#w331--saliency-weighted-multi-scale-ssim-ms-ssim-with-bounded-contrast-masking--luminance-adaptation), [`W332`](./domains/07-procedural-world-assembly-and-qa.md#w332--analytical-oriented-gabor--steerable-pyramid-patch-embedding-feature-distance) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D07-C` | D07 | [`W339`](./domains/07-procedural-world-assembly-and-qa.md#w339--structure-aware-coverage-guided-eng-sim-replay--physics-scenario-fuzzer), [`W340`](./domains/07-procedural-world-assembly-and-qa.md#w340--hierarchical-delta-debugging-ddmin-input--world-patch-minimizer-for-failing-physics-replays), [`W341`](./domains/07-procedural-world-assembly-and-qa.md#w341--metamorphic-physics-invariant-oracles-translation-90-yaw-rotation--rebase-equivariance) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D08-A` | D08 | [`W357`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w357--pacejka-magic-formula-mf-52-combined-slip-tire-model), [`W358`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w358--physical-fialadugoff-brush-tire-model-with-first-order-relaxation-length), [`W359`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w359--tmeasy-5-parameter-semi-empirical-tire-model-for-artist-friendly-vehicleron), [`W360`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w360--anisotropic-implicit-damped-coulomb-friction-tire-for-rigid-rim-wagons--gun-carriages) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D08-B` | D08 | [`W390`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w390--3-tier-deterministic-vehicle-lod-m355-near--kinematic-idm-mid--lwr-ctm-macro-far), [`W391`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w391--zero-pop-velocity-yaw-rate--equilibrium-sag-tier-promotiondemotion-handoff), [`W392`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w392--intelligent-driver-model-idm--mobil-lane-changing-microscopic-traffic-kernel), [`W393`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w393--lighthill-whitham-richards-lwr--daganzo-cell-transmission-model-ctm-macro-traffic), [`W394`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w394--single-draw-gpu-instanced-midfar-vehicle-fleet-with-analytic-wheel-spin--pitch) | `5` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D08-C` | D08 | [`W383`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w383--bounded-regularized-kelvinlet-plastic-chassis-crumpling-linked-to-m434--m401), [`W384`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w384--low-rank-pre-baked-modal-crumple-zones-16-b-gpu-uniform-deformation), [`W385`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w385--elasto-plastic-xpbd-space-frame-beam-crumple-sub-solver-for-hero-vehicles), [`W386`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w386--progressive-bent-axle-wobble--shear-threshold-clean-wheel-detachment) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D09-A` | D09 | [`W401`](./domains/09-unified-secondary-vfx-decals-trails.md#w401--forward-clustered-obb-decal-evaluation-via-standalone-frustum-grid-compute-pass), [`W402`](./domains/09-unified-secondary-vfx-decals-trails.md#w402--single-draw-instanced-surface-snapped-decal-mesh-pool-direct-marksrs-replacement), [`W403`](./domains/09-unified-secondary-vfx-decals-trails.md#w403--demand-allocated-object-space-damage--weathering-atlas-for-dynamic-bodies) | `3` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D09-B` | D09 | [`W413`](./domains/09-unified-secondary-vfx-decals-trails.md#w413--unified-soa-indirect-compute-gpu-particle-pool-000-ms-idle-fast-path), [`W414`](./domains/09-unified-secondary-vfx-decals-trails.md#w414--quarter-res--half-res-nearest-depth-bilateral-upsampled-soft-particles), [`W415`](./domains/09-unified-secondary-vfx-decals-trails.md#w415--compute-1616-tile-binned-front-to-back-particle-compositor-packed-u32-indices), [`W416`](./domains/09-unified-secondary-vfx-decals-trails.md#w416--offline-tight-convex-hull-cutout-meshes-68-gon-for-particle-flipbooks), [`W417`](./domains/09-unified-secondary-vfx-decals-trails.md#w417--opaque--early-z-instanced-micro-mesh-pool-for-solid-clods-gravel--debris) | `5` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D09-C` | D09 | [`W432`](./domains/09-unified-secondary-vfx-decals-trails.md#w432--toroidal-3-ring-nested-trail--deformation-clipmap-32-m--128-m--512-m), [`W433`](./domains/09-unified-secondary-vfx-decals-trails.md#w433--sparse-virtual-trail-tile-cache-64²-pages-in-2048²-2d-atlas-or-raised-layer-limit), [`W434`](./domains/09-unified-secondary-vfx-decals-trails.md#w434--gpu-spatial-hashed-analytical-capsule-ribbon-trail-buffer), [`W435`](./domains/09-unified-secondary-vfx-decals-trails.md#w435--hybrid-near-clipmap-deformation--far-spline-macro-track-architecture) | `4` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D10-A` | D10 | [`W461`](./domains/10-cameras-cinematography-input-feel.md#w461--physicsapicastshape--layer-masked-sphere-sweep-spring-arm), [`W462`](./domains/10-cameras-cinematography-input-feel.md#w462--multi-whisker-frustum-corner-near-plane-ray-bundle-sweep), [`W463`](./domains/10-cameras-cinematography-input-feel.md#w463--asymmetric-fast-pull-in--slow-recover-hysteresis--occluder-persistence), [`W464`](./domains/10-cameras-cinematography-input-feel.md#w464--destructible-breach-aware-occlusion-layer-masking-debris-ignore--m452-opening-update), [`W465`](./domains/10-cameras-cinematography-input-feel.md#w465--screen-space-dithered-foreground-occluder-cutout-dedicated-occludercutout-pso) | `5` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D10-B` | D10 | [`W467`](./domains/10-cameras-cinematography-input-feel.md#w467--complementary-filter-horizon-lock-ahrs-mahonymadgwick-roll-pitch-decoupling), [`W468`](./domains/10-cameras-cinematography-input-feel.md#w468--dual-cutoff-frequency-split-carrier-tilt-filter-nauseogenic-0103-hz-band-attenuation), [`W469`](./domains/10-cameras-cinematography-input-feel.md#w469--so3-lie-algebra-so3-exponential-map-gimbal-stabilizer-with-angular-rate-saturation), [`W470`](./domains/10-cameras-cinematography-input-feel.md#w470--optical-flow-driven-dynamic-peripheral-vignette-rest-frame-fov-tunneling), [`W471`](./domains/10-cameras-cinematography-input-feel.md#w471--distance-stratified-carrier-coupling-spline-continuous-aboard-transition) | `5` | *Likely Duplicative — Benchmark & Pick One* |
| `CG-D10-C` | D10 | [`W493`](./domains/10-cameras-cinematography-input-feel.md#w493--radial-scaled--axial-bowtie-hybrid-deadzone-with-elliptical-anti-snap), [`W494`](./domains/10-cameras-cinematography-input-feel.md#w494--dual-zone-piecewise-power--outer-ring-turn-acceleration-response-curve), [`W495`](./domains/10-cameras-cinematography-input-feel.md#w495--speed-sensitive-steering--control-surface-authority-damping-q-scheduling), [`W496`](./domains/10-cameras-cinematography-input-feel.md#w496--fov-invariant-focal-length-sensitivity-scaling-tanfov2-monitor-distance-match), [`W497`](./domains/10-cameras-cinematography-input-feel.md#w497--data-driven-optional-aim--camera-magnetism-friction--rotational-assist-cone) | `5` | *Likely Duplicative — Benchmark & Pick One* |

## `CG-D01-A` — Terrain LOD Geometry` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W001`](./domains/01-large-worlds-terrain-cliffs-origin.md#w001--observer-agnostic-cdlod-quadtree-with-continuous-vertex-morphing--f64-node-origins) | Observer-Agnostic CDLOD Quadtree with Continuous Vertex Morphing & `f64` Node Origins | `SALVAGE` | Proven / Safe | `derived/guess` |
| [`W002`](./domains/01-large-worlds-terrain-cliffs-origin.md#w002--toroidal-gpu-geometry-clipmaps-with-incremental-l-strip-updates--1616-sub-tile-hi-z-culling) | Toroidal GPU Geometry Clipmaps with Incremental L-Strip Updates & `16×16` Sub-Tile Hi-Z Culling | `SALVAGE` | Proven / Safe | `derived` |
| [`W003`](./domains/01-large-worlds-terrain-cliffs-origin.md#w003--gpu-concurrent-binary-trees-cbt-longest-edge-bisection-leb-terrain) | GPU Concurrent Binary Trees (CBT) Longest-Edge Bisection (LEB) Terrain | `SURVIVE` | Big Swing (Experimental) | `guess` |
| [`W004`](./domains/01-large-worlds-terrain-cliffs-origin.md#w004--sparse-virtual-heightfield-meshlets-64-triangle-compute-clusters-with-error-metric-lod) | Sparse Virtual Heightfield Meshlets (`64`-Triangle Compute Clusters with Error-Metric LOD) | `SALVAGE` | Strong Bet | `derived` |

## `CG-D01-B` — Overhangs & Caves` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W026`](./domains/01-large-worlds-terrain-cliffs-origin.md#w026--sparse-hermite-dual-contouring-voxel-chunks-16³-bricks-for-arbitrary-overhangs--caves) | Sparse Hermite Dual-Contouring Voxel Chunks (`16³` Bricks) for Arbitrary Overhangs & Caves | `SURVIVE` | Proven / Safe | `derived` |
| [`W027`](./domains/01-large-worlds-terrain-cliffs-origin.md#w027--heightfield-hole-cut--modular-analytical-sdf-csg-tunnel--cavern-shells) | Heightfield Hole-Cut + Modular Analytical SDF CSG Tunnel & Cavern Shells | `SURVIVE` | Proven / Safe | `derived` |
| [`W028`](./domains/01-large-worlds-terrain-cliffs-origin.md#w028--layered-depth-map-ldm--multi-value-heightfield-stack-for-arches--shallow-overhangs) | Layered Depth-Map (`LDM` / Multi-Value Heightfield Stack) for Arches & Shallow Overhangs | `SURVIVE` | Strong Bet | `derived` |
| [`W029`](./domains/01-large-worlds-terrain-cliffs-origin.md#w029--sparse-8³-quantized-sdf-octree-brick-map-with-marching-tetrahedra-extraction) | Sparse `8³` Quantized SDF Octree Brick-Map with Marching Tetrahedra Extraction | `SURVIVE` | Big Swing (Experimental) | `guess` |

## `CG-D01-C` — Terrain Splatting & Cliff Strata` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W039`](./domains/01-large-worlds-terrain-cliffs-origin.md#w039--runtime-baked-sparse-virtual-texture-svt-terrain-material-cache-128128-physical-pages) | Runtime-Baked Sparse Virtual Texture (`SVT`) Terrain Material Cache (`128×128` Physical Pages) | `SALVAGE` | Proven / Safe | `derived` |
| [`W040`](./domains/01-large-worlds-terrain-cliffs-origin.md#w040--dominant-plane-stochastic-hex-tiled-triplanar-shading-zero-3-axis-fetch-blowup) | Dominant-Plane Stochastic Hex-Tiled Triplanar Shading (Zero 3-Axis Fetch Blowup) | `SALVAGE` | Proven / Safe | `derived` |
| [`W041`](./domains/01-large-worlds-terrain-cliffs-origin.md#w041--visibility-buffer-deferred-terrain--cliff-material-resolve-pass) | Visibility-Buffer Deferred Terrain & Cliff Material Resolve Pass | `SALVAGE` | Big Swing (Experimental) | `guess` |
| [`W042`](./domains/01-large-worlds-terrain-cliffs-origin.md#w042--height-modulated-top-2-layer-splatting-with-packed-rgba8-control-map) | Height-Modulated Top-2 Layer Splatting with Packed `RGBA8` Control Map | `SURVIVE` | Proven / Safe | `derived` |

## `CG-D02-A` — Coastlines, Wave Shoaling, Surf & Hitch-Free Deterministic Streaming *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W051`](./domains/02-coastlines-shoaling-surf-streaming.md#w051--fenton-mckee-explicit-finite-depth-dispersion--greens-law-shoaling-bridge-for-eng-ocean) | Fenton-McKee Explicit Finite-Depth Dispersion & Green's Law Shoaling Bridge for `eng-ocean` | `SALVAGE` | Proven / Safe | `derived` |
| [`W052`](./domains/02-coastlines-shoaling-surf-streaming.md#w052--precomputed-multi-direction-mild-slope--parabolic-refraction-diffraction-maps-swan-lite-offline-cook) | Precomputed Multi-Direction Mild-Slope / Parabolic Refraction-Diffraction Maps (SWAN-Lite Offline Cook) | `SALVAGE` | Proven / Safe | `derived` |
| [`W053`](./domains/02-coastlines-shoaling-surf-streaming.md#w053--gpucpu-hybrid-airy-wavelet-phase-field-advection-evolving-e140-to-sim-coupled-coastal-dispersion) | GPU/CPU Hybrid Airy-Wavelet Phase-Field Advection (Evolving `E140` to Sim-Coupled Coastal Dispersion) | `SALVAGE` | Big Swing (Experimental) | `guess` |

## `CG-D02-B` — Coastlines, Wave Shoaling, Surf & Hitch-Free Deterministic Streaming *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W073`](./domains/02-coastlines-shoaling-surf-streaming.md#w073--multi-resolution-nested-ring-paged-sector-grid-256-m--1-km--4-km-with-dwell-cooldown) | Multi-Resolution Nested Ring-Paged Sector Grid (`256 m / 1 km / 4 km`) with Dwell Cooldown | `SURVIVE` | Proven / Safe | `derived` |
| [`W074`](./domains/02-coastlines-shoaling-surf-streaming.md#w074--hilbert-curve-space-filling-b-tree-spatial-cache-for-non-uniform-world-density) | Hilbert-Curve Space-Filling B-Tree Spatial Cache for Non-Uniform World Density | `SALVAGE` | Strong Bet | `derived/guess` |
| [`W075`](./domains/02-coastlines-shoaling-surf-streaming.md#w075--velocity-extruded-frustum-cone--ballistic-horizon-prefetcher-evolving-f29) | Velocity-Extruded Frustum-Cone & Ballistic-Horizon Prefetcher (Evolving `F29`) | `SURVIVE` | Proven / Safe | `derived` |
| [`W076`](./domains/02-coastlines-shoaling-surf-streaming.md#w076--hierarchical-hlod-merged-super-chunk-dependency-dag-single-draw-call-horizon-folding) | Hierarchical HLOD-Merged Super-Chunk Dependency DAG (Single-Draw-Call Horizon Folding) | `SURVIVE` | Strong Bet | `derived` |

## `CG-D02-C` — Coastlines, Wave Shoaling, Surf & Hitch-Free Deterministic Streaming *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W095`](./domains/02-coastlines-shoaling-surf-streaming.md#w095--event-driven-macro-discrete-event-queue-for-unloaded-sectors-zero-per-tick-polling) | Event-Driven Macro Discrete-Event Queue for Unloaded Sectors (Zero Per-Tick Polling) | `SURVIVE` | Proven / Safe | `derived` |
| [`W096`](./domains/02-coastlines-shoaling-surf-streaming.md#w096--closed-form-analytical-catch-up-integrator-on-sector-reload-evolving-f31) | Closed-Form Analytical Catch-Up Integrator on Sector Reload (Evolving `F31`) | `SURVIVE` | Proven / Safe | `derived` |
| [`W097`](./domains/02-coastlines-shoaling-surf-streaming.md#w097--hierarchical-coarse-grid-continuum-proxy-for-large-scale-off-screen-flows) | Hierarchical Coarse-Grid Continuum Proxy for Large-Scale Off-Screen Flows | `SURVIVE` | Big Swing (Experimental) | `guess` |
| [`W098`](./domains/02-coastlines-shoaling-surf-streaming.md#w098--sparse-checkpointed-actor-summary-table-1-hz-kinematic-rail-stepping-for-named-entities) | Sparse Checkpointed Actor-Summary Table (1 Hz Kinematic Rail-Stepping for Named Entities) | `SURVIVE` | Proven / Safe | `derived` |

## `CG-D03-A` — Million-Blade Grass Rendering` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W101`](./domains/03-living-foliage-forests-grass-ground.md#w101--analytic-quadratic-bezier-opaque-grass-ribbons-zero-discard-tbdr-vertex-pull) | Analytic Quadratic-Bezier Opaque Grass Ribbons (Zero-Discard TBDR Vertex-Pull) | `SALVAGE` | Proven / Safe | `derived/guess` |
| [`W102`](./domains/03-living-foliage-forests-grass-ground.md#w102--area-conserving-blade-widening--sub-pixel-quad-overdraw-prevention) | Area-Conserving Blade Widening & Sub-Pixel Quad-Overdraw Prevention | `SALVAGE` | Proven / Safe | `derived` |
| [`W107`](./domains/03-living-foliage-forests-grass-ground.md#w107--compute-software-rasterized-sub-pixel-grass-splats-into-u32-visibility-buffer-35150-m) | Compute Software-Rasterized Sub-Pixel Grass Splats into `u32` Visibility Buffer (`35–150 m`) | `SALVAGE` | Big Swing (Experimental) | `guess` |

## `CG-D03-B` — Distant Forest Impostors & Canopy LOD` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W134`](./domains/03-living-foliage-forests-grass-ground.md#w134--tight-hull-wind-phase-warped-hemi-octahedral-tree-impostors-with-depth-parallax-self-shadowing) | Tight-Hull Wind-Phase-Warped Hemi-Octahedral Tree Impostors with Depth-Parallax Self-Shadowing | `SALVAGE` | Proven / Safe | `derived/guess` |
| [`W135`](./domains/03-living-foliage-forests-grass-ground.md#w135--multi-tree-stand-cluster-canopy-shells-1664-trees-merged-beyond-400-m) | Multi-Tree Stand Cluster Canopy Shells (`16–64` Trees Merged beyond `400 m`) | `SURVIVE` | Proven / Safe | `derived` |
| [`W136`](./domains/03-living-foliage-forests-grass-ground.md#w136--tight-hull-silhouette-preserving-billboard-cloud-mid-lod-80350-m) | Tight-Hull Silhouette-Preserving Billboard-Cloud Mid-LOD (`80–350 m`) | `SALVAGE` | Proven / Safe | `derived/guess` |

## `CG-D03-C` — Persistent Trample & Rut Storage` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W108`](./domains/03-living-foliage-forests-grass-ground.md#w108--sparse-chunk-delta-trample-grid-0-b-untouched-adr-010-saveable) | Sparse Chunk-Delta Trample Grid (`0 B` Untouched, `ADR-010` Saveable) | `SALVAGE` | Proven / Safe | `derived` |
| [`W109`](./domains/03-living-foliage-forests-grass-ground.md#w109--multi-observer-toroidal-gpu-trample-clipmap-fed-by-sim-stamp-stream) | Multi-Observer Toroidal GPU Trample Clipmap Fed by Sim Stamp Stream | `SURVIVE` | Proven / Safe | `derived` |
| [`W111`](./domains/03-living-foliage-forests-grass-ground.md#w111--polyline-swept-capsule-analytical-trail-buffer-for-sharp-wheel--hoof-ruts) | Polyline-Swept Capsule Analytical Trail Buffer for Sharp Wheel & Hoof Ruts | `SALVAGE` | Strong Bet | `derived` |

## `CG-D04-A` — Real-Time Impact & Fracture Synth` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W160`](./domains/04-procedural-physical-audio-synthesis.md#w160--soa-4-wide-simd-complex-phasor-modal-bank-64-modesbody-with-continuous-re-excitation) | SoA 4-Wide SIMD Complex-Phasor Modal Bank (`64` Modes/Body) with Continuous Re-Excitation | `SALVAGE` | Proven / Safe | `derived` |
| [`W161`](./domains/04-procedural-physical-audio-synthesis.md#w161--hertzian-contact-duration-impact-exciter-pulse-hardness-dependent-brightness) | Hertzian Contact-Duration Impact Exciter Pulse (Hardness-Dependent Brightness) | `SALVAGE` | Proven / Safe | `derived` |
| [`W162`](./domains/04-procedural-physical-audio-synthesis.md#w162--analytical-kirchhoff-love-plate--timoshenko-beam-parametric-modal-generator) | Analytical Kirchhoff-Love Plate & Timoshenko Beam Parametric Modal Generator | `SALVAGE` | Strong Bet | `derived` |
| [`W163`](./domains/04-procedural-physical-audio-synthesis.md#w163--offline-tet-mesh-fem-eigen-solver-to-compact-modesron-sidecar-in-toolscooker) | Offline Tet-Mesh FEM Eigen-Solver to Compact `.modes.ron` Sidecar in `tools/cooker` | `SALVAGE` | Strong Bet | `derived` |
| [`W164`](./domains/04-procedural-physical-audio-synthesis.md#w164--physics-driven-brittle-fracture--shatter-cascade-synthesizer-glass-ceramic-masonry) | Physics-Driven Brittle Fracture & Shatter Cascade Synthesizer (Glass, Ceramic, Masonry) | `SALVAGE` | Strong Bet | `derived` |
| [`W165`](./domains/04-procedural-physical-audio-synthesis.md#w165--anisotropic-wood-splinter--fiber-snap-acoustic-synthesizer) | Anisotropic Wood Splinter & Fiber-Snap Acoustic Synthesizer | `SALVAGE` | Strong Bet | `derived` |
| [`W167`](./domains/04-procedural-physical-audio-synthesis.md#w167--modal-plus-residual-stochastic-transient-hybrid-impact-synthesizer) | Modal-Plus-Residual (Stochastic Transient) Hybrid Impact Synthesizer | `SURVIVE` | Proven / Safe | `derived` |
| [`W170`](./domains/04-procedural-physical-audio-synthesis.md#w170--compact-2d-finite-difference-time-domain-fdtd-membrane--drumhead-kernel-1616) | Compact 2D Finite-Difference Time-Domain (FDTD) Membrane & Drumhead Kernel (`16×16`) | `SALVAGE` | Big Swing (Experimental) | `derived` |
| [`W171`](./domains/04-procedural-physical-audio-synthesis.md#w171--micro-collision-chatter--resting-bounce-settling-synthesizer-coins-pebbles-shell-casings-shrapnel) | Micro-Collision Chatter & Resting-Bounce Settling Synthesizer (Coins, Pebbles, Shell Casings, Shrapnel) | `SURVIVE` | Strong Bet | `derived` |
| [`W200`](./domains/04-procedural-physical-audio-synthesis.md#w200--real-time-frequency-domain-overlap-add-ola-modal-bank-for-ultra-high-density-impacts-256-modes) | Real-Time Frequency-Domain Overlap-Add (OLA) Modal Bank for Ultra-High-Density Impacts (`256+` Modes) | `SALVAGE` | Big Swing (Experimental) | `derived` |

## `CG-D04-B` — Continuous Surface Friction & Footstep/Tire Synth` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W172`](./domains/04-procedural-physical-audio-synthesis.md#w172--dynamic-lugre-bristle-stick-slip-friction-synthesizer-hinges-brakes-rigging-dragging) | Dynamic LuGre Bristle Stick-Slip Friction Synthesizer (Hinges, Brakes, Rigging, Dragging) | `SALVAGE` | Strong Bet | `derived` |
| [`W173`](./domains/04-procedural-physical-audio-synthesis.md#w173--power-spectral-density-psd-surface-roughness-scrape--rolling-synthesizer) | Power-Spectral-Density (PSD) Surface-Roughness Scrape & Rolling Synthesizer | `SURVIVE` | Proven / Safe | `derived` |
| [`W174`](./domains/04-procedural-physical-audio-synthesis.md#w174--real-time-granular-impact-cloud-synthesizer-for-loose-media-gravel-snow-sand-dry-leaves) | Real-Time Granular Impact-Cloud Synthesizer for Loose Media (Gravel, Snow, Sand, Dry Leaves) | `SURVIVE` | Proven / Safe | `derived` |
| [`W175`](./domains/04-procedural-physical-audio-synthesis.md#w175--biomechanical-ground-reaction-force-grf-two-peak-footstep--hoof-synthesizer) | Biomechanical Ground-Reaction-Force (GRF) Two-Peak Footstep & Hoof Synthesizer | `SURVIVE` | Proven / Safe | `derived` |
| [`W176`](./domains/04-procedural-physical-audio-synthesis.md#w176--wet-surface-suction-squelch--puddle-splash-formant-synthesizer-mud-wet-cobbles-deck-wash) | Wet-Surface Suction, Squelch & Puddle-Splash Formant Synthesizer (Mud, Wet Cobbles, Deck Wash) | `SURVIVE` | Strong Bet | `derived` |
| [`W177`](./domains/04-procedural-physical-audio-synthesis.md#w177--tire-road-acoustic-synthesizer-tread-block-pitch-impact-air-pumping--toroidal-cavity-resonance) | Tire-Road Acoustic Synthesizer (Tread-Block Pitch Impact, Air-Pumping & Toroidal Cavity Resonance) | `SALVAGE` | Strong Bet | `derived` |
| [`W178`](./domains/04-procedural-physical-audio-synthesis.md#w178--parametric-bowedrubbed-stick-slip-waveguide-for-metallic-groans--ship-hulldock-fenders) | Parametric Bowed/Rubbed Stick-Slip Waveguide for Metallic Groans & Ship Hull/Dock Fenders | `SURVIVE` | Strong Bet | `derived` |
| [`W179`](./domains/04-procedural-physical-audio-synthesis.md#w179--hybrid-granular-concatenative-micro-loop-scrubbing-for-ultra-complex-surfaces-deep-mud-brushwood) | Hybrid Granular-Concatenative Micro-Loop Scrubbing for Ultra-Complex Surfaces (Deep Mud, Brushwood) | `SURVIVE` | Strong Bet | `derived` |

## `CG-D04-C` — Wind/Cloth/Aeroacoustic Synth` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W181`](./domains/04-procedural-physical-audio-synthesis.md#w181--aeolian-vortex-shedding-cylinder-tone-synthesizer-rigging-cables-struts-antennas-arrows) | Aeolian Vortex-Shedding Cylinder-Tone Synthesizer (Rigging, Cables, Struts, Antennas, Arrows) | `SALVAGE` | Proven / Safe | `derived` |
| [`W182`](./domains/04-procedural-physical-audio-synthesis.md#w182--cloth-sail--flag-luffing-flutter--whip-crack-impulse-synthesizer) | Cloth, Sail & Flag Luffing, Flutter & Whip-Crack Impulse Synthesizer | `SURVIVE` | Strong Bet | `derived` |
| [`W183`](./domains/04-procedural-physical-audio-synthesis.md#w183--curle-dipole-trailing-edge--airfoilblade-whoosh-synthesizer-wings-swings-projectiles) | Curle Dipole Trailing-Edge & Airfoil/Blade Whoosh Synthesizer (Wings, Swings, Projectiles) | `SALVAGE` | Proven / Safe | `derived` |
| [`W184`](./domains/04-procedural-physical-audio-synthesis.md#w184--rossiter-cavity-flow-resonance-synthesizer-open-windows-cockpits-canyons-gunports-hatches) | Rossiter Cavity-Flow Resonance Synthesizer (Open Windows, Cockpits, Canyons, Gunports, Hatches) | `SURVIVE` | Strong Bet | `derived` |
| [`W185`](./domains/04-procedural-physical-audio-synthesis.md#w185--turbulent-boundary-layer-tbl-wind-rush--gust-envelope-upgrade-for-weatherrs) | Turbulent Boundary-Layer (TBL) Wind-Rush & Gust-Envelope Upgrade for `weather.rs` | `SALVAGE` | Proven / Safe | `measured/derived` |
| [`W186`](./domains/04-procedural-physical-audio-synthesis.md#w186--foliage-canopy-leaf-rustle--branch-creak-spectral-texture-synthesizer) | Foliage Canopy Leaf-Rustle & Branch-Creak Spectral-Texture Synthesizer | `SURVIVE` | Strong Bet | `derived` |
| [`W187`](./domains/04-procedural-physical-audio-synthesis.md#w187--rotating-blade-passing-harmonic--broadband-vortex-synthesizer-propellers-rotors-turbines-windmills) | Rotating Blade-Passing Harmonic & Broadband Vortex Synthesizer (Propellers, Rotors, Turbines, Windmills) | `SALVAGE` | Strong Bet | `derived` |

## `CG-D05-A` — 3,000-Source Voice Aggregation` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W201`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w201--listener-relative-geodesic-shell-emitter-aggregation-300048-voices) | Listener-Relative Geodesic-Shell Emitter Aggregation (3,000→48 Voices) | `SALVAGE` | Proven / Safe | `derived` |
| [`W202`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w202--auditory-scene-analysis-bregman-common-fate-stream-grouping) | Auditory Scene Analysis (Bregman) Common-Fate Stream Grouping | `SURVIVE` | Strong Bet | `derived` |
| [`W203`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w203--stochastic-importance-sampled-voice-reservoir-restir-audio) | Stochastic Importance-Sampled Voice Reservoir (ReSTIR-Audio) | `SALVAGE` | Big Swing (Experimental) | `guess` |
| [`W204`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w204--multiband-erb-spectral-envelope-virtualization-bed-telecom-codec-crowd-floor) | Multiband ERB Spectral-Envelope Virtualization Bed (Telecom-Codec Crowd Floor) | `SALVAGE` | Proven / Safe | `derived` |

## `CG-D05-B` — Binaural/HRTF Spatialization` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W211`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w211--order-3-spherical-harmonic-compressed-hrtf-sh-hrtf-with-woodworth-itd) | Order-3 Spherical-Harmonic Compressed HRTF (SH-HRTF) with Woodworth ITD | `SALVAGE` | Proven / Safe | `derived` |
| [`W212`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w212--parametric-structural-pinna-torso-binaural-model-zero-table-pure-math) | Parametric Structural Pinna-Torso Binaural Model (Zero-Table Pure Math) | `SALVAGE` | Proven / Safe | `derived` |
| [`W213`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w213--hybrid-partitioned-fft-hrir-top-16-hero-voices--parametric-fallback-voices-1764) | Hybrid Partitioned-FFT HRIR (Top-16 Hero Voices) + Parametric Fallback (Voices 17–64) | `SALVAGE` | Proven / Safe | `derived` |
| [`W214`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w214--2nd-order-ambisonics-9-ch-soa-virtual-speaker-binaural-decoder-beyond-e490) | 2nd-Order Ambisonics (9-Ch SOA) Virtual-Speaker Binaural Decoder (Beyond `E490`) | `SURVIVE` | Proven / Safe | `derived` |

## `CG-D05-C` — Outdoor & Dynamic Early Reflections` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W225`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w225--stochastic-sparse-image-source-ray-cache-with-temporal-coherence--24-raystick) | Stochastic Sparse Image-Source Ray Cache with Temporal Coherence (`<= 24` Rays/Tick) | `SALVAGE` | Proven / Safe | `derived` |
| [`W226`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w226--heightfield-horizon-profile-slapback-echo-estimator-zero-raycast-terrain-echoes) | Heightfield Horizon-Profile Slapback Echo Estimator (Zero-Raycast Terrain Echoes) | `SALVAGE` | Proven / Safe | `derived` |
| [`W227`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w227--compact-directional-acoustic-probe-grid-parametric-early-reflection-baking-beyond-e500) | Compact Directional Acoustic Probe Grid (Parametric Early-Reflection Baking, Beyond `E500`) | `SURVIVE` | Strong Bet | `derived` |
| [`W228`](./domains/05-spatial-acoustics-voice-budget-underwater.md#w228--radarsonar-clutter-cell-specular-cluster-tapped-delay-network) | Radar/Sonar Clutter-Cell Specular Cluster Tapped Delay Network | `SURVIVE` | Strong Bet | `derived` |

## `CG-D06-A` — Automated `tools/cooker`, LODs, Impostors, Breakable Sub-Parts & Asset Pipelines *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W251`](./domains/06-asset-pipeline-cooker-lods-compression.md#w251--view-sphere-silhouette-weighted-attribute-qem-decimation) | View-Sphere Silhouette-Weighted Attribute QEM Decimation | `SALVAGE` | Proven / Safe | `derived` |
| [`W252`](./domains/06-asset-pipeline-cooker-lods-compression.md#w252--volumetric-morphological-closing-hlod-proxy-remesher) | Volumetric Morphological-Closing HLOD Proxy Remesher | `SURVIVE` | Proven / Safe | `derived` |
| [`W253`](./domains/06-asset-pipeline-cooker-lods-compression.md#w253--curvature-preserving-sloppy-qem-with-thin-feature-inflation) | Curvature-Preserving Sloppy-QEM with Thin-Feature Inflation | `SALVAGE` | Proven / Safe | `derived` |
| [`W258`](./domains/06-asset-pipeline-cooker-lods-compression.md#w258--tight-convex-cutout-polygon-trimming-for-hemi-octahedral-impostor-cards) | Tight Convex-Cutout Polygon Trimming for Hemi-Octahedral Impostor Cards | `SURVIVE` | Proven / Safe | `derived` |
| [`W259`](./domains/06-asset-pipeline-cooker-lods-compression.md#w259--automated-multi-plane-billboard-cloud-baker-with-greedy-plane-cover-optimization) | Automated Multi-Plane Billboard-Cloud Baker with Greedy Plane-Cover Optimization | `SURVIVE` | Strong Bet | `derived` |

## `CG-D06-B` — Automated `tools/cooker`, LODs, Impostors, Breakable Sub-Parts & Asset Pipelines *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W274`](./domains/06-asset-pipeline-cooker-lods-compression.md#w274--robotics-friction-cone--force-closure-climb-hold--handhold-extractor) | Robotics Friction-Cone & Force-Closure Climb-Hold / Handhold Extractor | `SURVIVE` | Proven / Safe | `derived` |
| [`W275`](./domains/06-asset-pipeline-cooker-lods-compression.md#w275--voxelized-humanoid-capsule-sweep-vault-ledge--mantle-clearance-graph) | Voxelized Humanoid Capsule-Sweep Vault-Ledge & Mantle-Clearance Graph | `SURVIVE` | Proven / Safe | `derived` |
| [`W276`](./domains/06-asset-pipeline-cooker-lods-compression.md#w276--analytical-dihedral-crease--convex-edge-ledgecover-detector-zero-voxel) | Analytical Dihedral-Crease & Convex-Edge Ledge/Cover Detector (Zero-Voxel) | `SURVIVE` | Proven / Safe | `derived` |

## `CG-D06-C` — Automated `tools/cooker`, LODs, Impostors, Breakable Sub-Parts & Asset Pipelines *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W281`](./domains/06-asset-pipeline-cooker-lods-compression.md#w281--per-texture-rate-distortion-astc-block-size-auto-selector-astcenc-44556688) | Per-Texture Rate-Distortion ASTC Block-Size Auto-Selector (`astcenc` `4×4`/`5×5`/`6×6`/`8×8`) | `SALVAGE` | Proven / Safe | `derived` |
| [`W282`](./domains/06-asset-pipeline-cooker-lods-compression.md#w282--vmf--toksvig-normal-map-mip-variance-baking-into-roughness-mips) | vMF / Toksvig Normal-Map Mip-Variance Baking into Roughness Mips | `SURVIVE` | Proven / Safe | `derived` |
| [`W283`](./domains/06-asset-pipeline-cooker-lods-compression.md#w283--lean--clean-anisotropic-normal-covariance-mip-baking-for-brushedgrooved-materials) | LEAN / CLEAN Anisotropic Normal-Covariance Mip Baking for Brushed/Grooved Materials | `SURVIVE` | Strong Bet | `derived` |
| [`W284`](./domains/06-asset-pipeline-cooker-lods-compression.md#w284--rate-distortion-optimized-rdo-uastc--bc7-pre-pass-for-existing-zstd-ktx2-supercompression) | Rate-Distortion Optimized (RDO) UASTC / BC7 Pre-Pass for Existing Zstd KTX2 Supercompression | `SALVAGE` | Proven / Safe | `measured` |

## `CG-D06-D` — Automated `tools/cooker`, LODs, Impostors, Breakable Sub-Parts & Asset Pipelines *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W266`](./domains/06-asset-pipeline-cooker-lods-compression.md#w266--stress-aligned-laguerrevoronoi-pre-fracture-slicer-with-material-anisotropy) | Stress-Aligned Laguerre/Voronoi Pre-Fracture Slicer with Material Anisotropy | `SURVIVE` | Proven / Safe | `derived` |
| [`W269`](./domains/06-asset-pipeline-cooker-lods-compression.md#w269--coacd-collision-aware-convex-decomposition-for-non-walkable-concave-props) | CoACD Collision-Aware Convex Decomposition for Non-Walkable Concave Props | `SALVAGE` | Proven / Safe | `measured` |
| [`W270`](./domains/06-asset-pipeline-cooker-lods-compression.md#w270--ftetwild-volumetric-tetrahedral-pre-meshing-for-dirty-artist-breakables) | fTetWild Volumetric Tetrahedral Pre-Meshing for Dirty Artist Breakables | `SURVIVE` | Strong Bet | `measured` |

## `CG-D07-A` — Text-Driven (`.ron`) Procedural World Assembly & Automated Visual/Physics QA *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W316`](./domains/07-procedural-world-assembly-and-qa.md#w316--cga-inspired-ron-split-grammar-interpreter-for-modular-facades--roofs) | CGA-Inspired `.ron` Split-Grammar Interpreter for Modular Facades & Roofs | `SURVIVE` | Proven / Safe | `derived` |
| [`W317`](./domains/07-procedural-world-assembly-and-qa.md#w317--ac-3--backjumping-constrained-wave-function-collapse-wfc-for-3d-modular-kits) | AC-3 / Backjumping Constrained Wave Function Collapse (WFC) for 3D Modular Kits | `SURVIVE` | Strong Bet | `derived` |
| [`W318`](./domains/07-procedural-world-assembly-and-qa.md#w318--mixed-integer--sat-floorplan--room-adjacency-graph-solver) | Mixed-Integer / SAT Floorplan & Room-Adjacency Graph Solver | `SURVIVE` | Big Swing (Experimental) | `guess` |

## `CG-D07-B` — Text-Driven (`.ron`) Procedural World Assembly & Automated Visual/Physics QA *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W330`](./domains/07-procedural-world-assembly-and-qa.md#w330--pure-rust-ldr-flip-nvidia-2020-perceptual-error-map--spatial-clustered-jnd-gate) | Pure-Rust LDR-FLIP (`NVIDIA 2020`) Perceptual Error Map & Spatial-Clustered JND Gate | `SALVAGE` | Proven / Safe | `derived` |
| [`W331`](./domains/07-procedural-world-assembly-and-qa.md#w331--saliency-weighted-multi-scale-ssim-ms-ssim-with-bounded-contrast-masking--luminance-adaptation) | Saliency-Weighted Multi-Scale SSIM (`MS-SSIM`) with Bounded Contrast-Masking & Luminance-Adaptation | `SALVAGE` | Proven / Safe | `derived` |
| [`W332`](./domains/07-procedural-world-assembly-and-qa.md#w332--analytical-oriented-gabor--steerable-pyramid-patch-embedding-feature-distance) | Analytical Oriented Gabor / Steerable-Pyramid Patch-Embedding Feature Distance | `SALVAGE` | Big Swing (Experimental) | `guess` |

## `CG-D07-C` — Text-Driven (`.ron`) Procedural World Assembly & Automated Visual/Physics QA *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W339`](./domains/07-procedural-world-assembly-and-qa.md#w339--structure-aware-coverage-guided-eng-sim-replay--physics-scenario-fuzzer) | Structure-Aware, Coverage-Guided `eng-sim` Replay & Physics Scenario Fuzzer | `SURVIVE` | Proven / Safe | `derived` |
| [`W340`](./domains/07-procedural-world-assembly-and-qa.md#w340--hierarchical-delta-debugging-ddmin-input--world-patch-minimizer-for-failing-physics-replays) | Hierarchical Delta-Debugging (`ddmin`) Input & World-Patch Minimizer for Failing Physics Replays | `SURVIVE` | Proven / Safe | `derived` |
| [`W341`](./domains/07-procedural-world-assembly-and-qa.md#w341--metamorphic-physics-invariant-oracles-translation-90-yaw-rotation--rebase-equivariance) | Metamorphic Physics Invariant Oracles (Translation, `90°` Yaw-Rotation & Rebase Equivariance) | `SALVAGE` | Proven / Safe | `derived` |

## `CG-D08-A` — Ground Vehicles, Tires, Tracks, Suspension, Crumpling & 500-Vehicle Traffic *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W357`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w357--pacejka-magic-formula-mf-52-combined-slip-tire-model) | Pacejka Magic Formula (MF-5.2) Combined-Slip Tire Model | `SALVAGE` | Proven / Safe | `derived` |
| [`W358`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w358--physical-fialadugoff-brush-tire-model-with-first-order-relaxation-length) | Physical Fiala/Dugoff Brush Tire Model with First-Order Relaxation Length | `SALVAGE` | Proven / Safe | `derived` |
| [`W359`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w359--tmeasy-5-parameter-semi-empirical-tire-model-for-artist-friendly-vehicleron) | TMeasy 5-Parameter Semi-Empirical Tire Model for Artist-Friendly `.vehicle.ron` | `SALVAGE` | Proven / Safe | `derived` |
| [`W360`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w360--anisotropic-implicit-damped-coulomb-friction-tire-for-rigid-rim-wagons--gun-carriages) | Anisotropic Implicit-Damped Coulomb Friction Tire for Rigid-Rim Wagons & Gun Carriages | `SURVIVE` | Proven / Safe | `derived` |

## `CG-D08-B` — Ground Vehicles, Tires, Tracks, Suspension, Crumpling & 500-Vehicle Traffic *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W390`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w390--3-tier-deterministic-vehicle-lod-m355-near--kinematic-idm-mid--lwr-ctm-macro-far) | 3-Tier Deterministic Vehicle LOD (`M355` Near / Kinematic IDM Mid / LWR-CTM Macro Far) | `SURVIVE` | Proven / Safe | `derived` |
| [`W391`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w391--zero-pop-velocity-yaw-rate--equilibrium-sag-tier-promotiondemotion-handoff) | Zero-Pop Velocity, Yaw-Rate & Equilibrium-Sag Tier Promotion/Demotion Handoff | `SALVAGE` | Proven / Safe | `derived` |
| [`W392`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w392--intelligent-driver-model-idm--mobil-lane-changing-microscopic-traffic-kernel) | Intelligent Driver Model (IDM) + MOBIL Lane-Changing Microscopic Traffic Kernel | `SALVAGE` | Proven / Safe | `derived` |
| [`W393`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w393--lighthill-whitham-richards-lwr--daganzo-cell-transmission-model-ctm-macro-traffic) | Lighthill-Whitham-Richards (LWR) / Daganzo Cell Transmission Model (CTM) Macro Traffic | `SURVIVE` | Proven / Safe | `derived` |
| [`W394`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w394--single-draw-gpu-instanced-midfar-vehicle-fleet-with-analytic-wheel-spin--pitch) | Single-Draw GPU-Instanced Mid/Far Vehicle Fleet with Analytic Wheel Spin & Pitch | `SALVAGE` | Proven / Safe | `guess` |

## `CG-D08-C` — Ground Vehicles, Tires, Tracks, Suspension, Crumpling & 500-Vehicle Traffic *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W383`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w383--bounded-regularized-kelvinlet-plastic-chassis-crumpling-linked-to-m434--m401) | Bounded Regularized Kelvinlet Plastic Chassis Crumpling Linked to `M434` & `M401` | `SALVAGE` | Proven / Safe | `guess` |
| [`W384`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w384--low-rank-pre-baked-modal-crumple-zones-16-b-gpu-uniform-deformation) | Low-Rank Pre-Baked Modal Crumple Zones (`16 B` GPU Uniform Deformation) | `SALVAGE` | Proven / Safe | `guess` |
| [`W385`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w385--elasto-plastic-xpbd-space-frame-beam-crumple-sub-solver-for-hero-vehicles) | Elasto-Plastic XPBD Space-Frame Beam Crumple Sub-Solver for Hero Vehicles | `SALVAGE` | Big Swing (Experimental) | `guess` |
| [`W386`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w386--progressive-bent-axle-wobble--shear-threshold-clean-wheel-detachment) | Progressive Bent-Axle Wobble & Shear-Threshold Clean Wheel Detachment | `SURVIVE` | Proven / Safe | `derived` |

## `CG-D09-A` — Decal Rendering Architecture on Apple7 TBDR` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W401`](./domains/09-unified-secondary-vfx-decals-trails.md#w401--forward-clustered-obb-decal-evaluation-via-standalone-frustum-grid-compute-pass) | Forward+ Clustered OBB Decal Evaluation via Standalone Frustum-Grid Compute Pass | `SALVAGE` | Proven / Safe | `derived/guess` |
| [`W402`](./domains/09-unified-secondary-vfx-decals-trails.md#w402--single-draw-instanced-surface-snapped-decal-mesh-pool-direct-marksrs-replacement) | Single-Draw Instanced Surface-Snapped Decal Mesh Pool (Direct `marks.rs` Replacement) | `SALVAGE` | Strong Bet | `derived/guess` |
| [`W403`](./domains/09-unified-secondary-vfx-decals-trails.md#w403--demand-allocated-object-space-damage--weathering-atlas-for-dynamic-bodies) | Demand-Allocated Object-Space Damage & Weathering Atlas for Dynamic Bodies | `SALVAGE` | Strong Bet | `derived/guess` |

## `CG-D09-B` — Low-Overdraw GPU Particle Rendering` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W413`](./domains/09-unified-secondary-vfx-decals-trails.md#w413--unified-soa-indirect-compute-gpu-particle-pool-000-ms-idle-fast-path) | Unified SoA Indirect-Compute GPU Particle Pool (`0.00 ms` Idle Fast-Path) | `SURVIVE` | Proven / Safe | `derived/guess` |
| [`W414`](./domains/09-unified-secondary-vfx-decals-trails.md#w414--quarter-res--half-res-nearest-depth-bilateral-upsampled-soft-particles) | Quarter-Res / Half-Res Nearest-Depth Bilateral-Upsampled Soft Particles | `SURVIVE` | Proven / Safe | `derived/guess` |
| [`W415`](./domains/09-unified-secondary-vfx-decals-trails.md#w415--compute-1616-tile-binned-front-to-back-particle-compositor-packed-u32-indices) | Compute `16×16` Tile-Binned Front-to-Back Particle Compositor (Packed `u32` Indices) | `SALVAGE` | Strong Bet | `derived/guess` |
| [`W416`](./domains/09-unified-secondary-vfx-decals-trails.md#w416--offline-tight-convex-hull-cutout-meshes-68-gon-for-particle-flipbooks) | Offline Tight Convex-Hull Cutout Meshes (`6–8`-Gon) for Particle Flipbooks | `SURVIVE` | Proven / Safe | `derived/guess` |
| [`W417`](./domains/09-unified-secondary-vfx-decals-trails.md#w417--opaque--early-z-instanced-micro-mesh-pool-for-solid-clods-gravel--debris) | Opaque / Early-Z Instanced Micro-Mesh Pool for Solid Clods, Gravel & Debris | `SURVIVE` | Proven / Safe | `derived/guess` |

## `CG-D09-C` — Persistent Ground Trail & Accumulation Storage` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W432`](./domains/09-unified-secondary-vfx-decals-trails.md#w432--toroidal-3-ring-nested-trail--deformation-clipmap-32-m--128-m--512-m) | Toroidal 3-Ring Nested Trail & Deformation Clipmap (`32 m / 128 m / 512 m`) | `SURVIVE` | Proven / Safe | `derived/guess` |
| [`W433`](./domains/09-unified-secondary-vfx-decals-trails.md#w433--sparse-virtual-trail-tile-cache-64²-pages-in-2048²-2d-atlas-or-raised-layer-limit) | Sparse Virtual Trail Tile Cache (`64²` Pages in `2048²` 2D Atlas or Raised Layer Limit) | `SALVAGE` | Proven / Safe | `derived/guess` |
| [`W434`](./domains/09-unified-secondary-vfx-decals-trails.md#w434--gpu-spatial-hashed-analytical-capsule-ribbon-trail-buffer) | GPU Spatial-Hashed Analytical Capsule-Ribbon Trail Buffer | `SURVIVE` | Strong Bet | `derived/guess` |
| [`W435`](./domains/09-unified-secondary-vfx-decals-trails.md#w435--hybrid-near-clipmap-deformation--far-spline-macro-track-architecture) | Hybrid Near-Clipmap Deformation + Far-Spline Macro-Track Architecture | `SURVIVE` | Proven / Safe | `derived/guess` |

## `CG-D10-A` — Dynamic Camera Occlusion & Anti-Clip` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W461`](./domains/10-cameras-cinematography-input-feel.md#w461--physicsapicastshape--layer-masked-sphere-sweep-spring-arm) | `PhysicsApi::cast_shape` & Layer-Masked Sphere-Sweep Spring-Arm | `SALVAGE` | Proven / Safe | `derived` |
| [`W462`](./domains/10-cameras-cinematography-input-feel.md#w462--multi-whisker-frustum-corner-near-plane-ray-bundle-sweep) | Multi-Whisker Frustum-Corner Near-Plane Ray-Bundle Sweep | `SALVAGE` | Proven / Safe | `derived` |
| [`W463`](./domains/10-cameras-cinematography-input-feel.md#w463--asymmetric-fast-pull-in--slow-recover-hysteresis--occluder-persistence) | Asymmetric Fast-Pull-In / Slow-Recover Hysteresis & Occluder Persistence | `SURVIVE` | Proven / Safe | `derived` |
| [`W464`](./domains/10-cameras-cinematography-input-feel.md#w464--destructible-breach-aware-occlusion-layer-masking-debris-ignore--m452-opening-update) | Destructible Breach-Aware Occlusion Layer Masking (`Debris` Ignore + `M452` Opening Update) | `SURVIVE` | Proven / Safe | `derived` |
| [`W465`](./domains/10-cameras-cinematography-input-feel.md#w465--screen-space-dithered-foreground-occluder-cutout-dedicated-occludercutout-pso) | Screen-Space Dithered Foreground Occluder Cutout (Dedicated `OccluderCutout` PSO) | `SALVAGE` | Strong Bet | `guess` |

## `CG-D10-B` — Pitching-Carrier Anti-Motion-Sickness Stabilization` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W467`](./domains/10-cameras-cinematography-input-feel.md#w467--complementary-filter-horizon-lock-ahrs-mahonymadgwick-roll-pitch-decoupling) | Complementary-Filter Horizon Lock (`AHRS` Mahony/Madgwick Roll-Pitch Decoupling) | `SURVIVE` | Proven / Safe | `derived` |
| [`W468`](./domains/10-cameras-cinematography-input-feel.md#w468--dual-cutoff-frequency-split-carrier-tilt-filter-nauseogenic-0103-hz-band-attenuation) | Dual-Cutoff Frequency-Split Carrier Tilt Filter (Nauseogenic `0.1–0.3 Hz` Band Attenuation) | `SALVAGE` | Proven / Safe | `derived` |
| [`W469`](./domains/10-cameras-cinematography-input-feel.md#w469--so3-lie-algebra-so3-exponential-map-gimbal-stabilizer-with-angular-rate-saturation) | `SO(3)` Lie-Algebra (`so(3)`) Exponential-Map Gimbal Stabilizer with Angular-Rate Saturation | `SALVAGE` | Proven / Safe | `derived` |
| [`W470`](./domains/10-cameras-cinematography-input-feel.md#w470--optical-flow-driven-dynamic-peripheral-vignette-rest-frame-fov-tunneling) | Optical-Flow-Driven Dynamic Peripheral Vignette (Rest-Frame FOV Tunneling) | `SURVIVE` | Proven / Safe | `derived` |
| [`W471`](./domains/10-cameras-cinematography-input-feel.md#w471--distance-stratified-carrier-coupling-spline-continuous-aboard-transition) | Distance-Stratified Carrier-Coupling Spline (Continuous `ABOARD` Transition) | `SURVIVE` | Proven / Safe | `derived` |

## `CG-D10-C` — Gamepad & Mouse Aim/Steering Response Shaping` *(Likely Duplicative — Benchmark & Pick One)*

| ID | Option / Technique | Verdict | Confidence | Evidence |
|---|---|---|---|---|
| [`W493`](./domains/10-cameras-cinematography-input-feel.md#w493--radial-scaled--axial-bowtie-hybrid-deadzone-with-elliptical-anti-snap) | Radial Scaled + Axial Bowtie Hybrid Deadzone with Elliptical Anti-Snap | `SURVIVE` | Proven / Safe | `derived` |
| [`W494`](./domains/10-cameras-cinematography-input-feel.md#w494--dual-zone-piecewise-power--outer-ring-turn-acceleration-response-curve) | Dual-Zone Piecewise Power + Outer-Ring Turn-Acceleration Response Curve | `SURVIVE` | Proven / Safe | `derived` |
| [`W495`](./domains/10-cameras-cinematography-input-feel.md#w495--speed-sensitive-steering--control-surface-authority-damping-q-scheduling) | Speed-Sensitive Steering & Control-Surface Authority Damping ($q$-Scheduling) | `SURVIVE` | Proven / Safe | `derived` |
| [`W496`](./domains/10-cameras-cinematography-input-feel.md#w496--fov-invariant-focal-length-sensitivity-scaling-tanfov2-monitor-distance-match) | FOV-Invariant Focal-Length Sensitivity Scaling (`tan(fov/2)` Monitor-Distance Match) | `SALVAGE` | Proven / Safe | `derived` |
| [`W497`](./domains/10-cameras-cinematography-input-feel.md#w497--data-driven-optional-aim--camera-magnetism-friction--rotational-assist-cone) | Data-Driven Optional Aim & Camera Magnetism (Friction + Rotational Assist Cone) | `SALVAGE` | Strong Bet | `derived` |
