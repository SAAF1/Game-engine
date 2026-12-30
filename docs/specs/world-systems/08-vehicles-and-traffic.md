# Vehicles and traffic: wheels, mud, crashes and other drivers

- **Status:** Proposed. Nothing here is built, tested or promised.
- **Belongs to:** the cart belongs to brick 2 (joints) in [Milestone 4](../OUTLINE-M4-M6.md). Cars and traffic come with a driving game.
- **Read first:** [the big picture](./README.md), for what this shares with other systems and what the words in the tables mean.
- **Full text:** each number links to its entry in Gemini's research. The views and notes are ours.

## Smallest version that proves it

One cart on a hill. It rolls down, goes over a stone, is pulled by a plain force at the shaft, and stops on a slope.

- **It must stand still.** Parked on the slope for ten minutes, it doesn't creep, and it costs nothing once asleep.
- **It must save.** Save halfway down, load, and the end is the same to the last bit. Save once more with a wheel in the air.
- **Mud and stone must feel different** from one line in a text file, not from new code.

Then the same body gets a motor and a steering wheel. That is the first car.

## Must be built together

- **W351, W353, W364:** a wheel is a spring, a grip rule and a ground table. None of them can be judged alone.
- **W355 with W360:** a cart can only sleep if its wheels truly hold at standstill.
- **W361, W366 and W436:** how deep a wheel sinks is one sum. The physics keeps the depth, the picture draws it. Two sums would drift apart.
- **W033, W308 and W396:** one road line. Roads, lanes and drivers all read it.
- **W383 or W384 with M401:** a dent needs a lasting part name, or it is lost on loading.

## Can safely wait or be split off

- All traffic (W390 to W394, W397, W398). Only the road line must be ready for it.
- Tracks, aircraft wheels and the self-driving expert (W374, W377, W378, W381).
- Deep ruts. Leave room for one number, the depth, in the ground answer a wheel gets.

## Decide before starting

- **How a wheel is made.** Three rivals, not two. A real round wheel on a hinge (M355, brick 2), a ray with our own forces (W351), and the physics library's own vehicle, which already has an engine, gears, tracks and motorcycles. Test: the cart scene above, plus 20 m/s over a kerb. Compare jumps in height, lines of our own code, and time for 20 vehicles.
- **Which tyre.** W359 is the favourite, because its numbers can be read off a curve by eye. W358 and W357 are the rivals. Test: one circle, one full stop, one slope. W359 loses if it creeps on the slope or needs more tuning than W358.
- **How bodywork dents.** W384 is the favourite, W383 the rival. Test: the same car into a wall and into a post, side by side. W384 loses if the post dent looks like the wall dent.

## Wrong or risky in the research

- **"The library's vehicle can't be made save-safe from Rust" is not true.** Only today's patch doesn't do it. Three fields, 48 bytes for each wheel, stay unset until that wheel first touches the ground. The library ignores them until then, so our Rust code can write zeros there before saving. Found by reading the source. It still needs a test.
- **W398:** the convoy rule is said never to make braking grow from car to car. It does, for every setting we tried with a fixed gap. One ordinary setting makes braking 2.4 times stronger after nine cars.
- **W361:** depth has a limit, but drag doesn't. In very soft ground the drag grows larger than the cart's weight. Limit both.
- **W384, W394:** nine zones don't fit in 16 bytes, and the listed fields don't fit in 64.
- **W390, W392:** two prices for the same far-off car differ 13 times. Neither was measured.
- **W356:** solves a problem we don't have. Physics already uses exact positions.

**Checked and true:** the ray, push and contact calls that W351 needs are already in `crates/eng-physics`. One is missing: a ray can't yet be told to skip rubble and flying shot, so wheels would climb on them.

# Every idea

## Wheels, body and ground contact

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W351](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w351--save-safe-raycastforce-driven-m355-ground-vehicle-core) | A vehicle is one solid body. Each wheel is a ray to the ground with a spring and a grip force. | First | vehicle, saving, physics questions | Rival: hinged wheels (M355) and the library's vehicle. Good, and can start before joints are saved. Its reason, that the library can't be saved, is wrong. Checked: the library source. |
| [W352](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w352--multi-ray-contact-patch-fan-vs-zero-patch-swept-cylinder-wheel-cast) | Feels the ground with several rays, or with a whole wheel shape, so a wheel climbs a kerb instead of jumping. | Next | vehicle, physics questions | After W351, when one ray proves too coarse. The wheel shape must sort its hits in a fixed order. Checked: the library can already sweep shapes. |
| [W353](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w353--deterministic-4240-hz-sub-stepped-tire--suspension-integrator-with-6-dof-local-proxy) | Works out tyres and springs four times inside each physics step, so stiff springs stay calm. | First | vehicle | Built with W351. Without it, stiff springs shake at our 60 steps a second. |
| [W354](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w354--carrier-relative-vehicle-grounding-on-pitching-decks--moving-platforms) | A car or cart on a ship's deck grips the deck, not the world. | Next | vehicle, physics questions | Needed by any cart or gun on deck. Leave the ground's own speed in the wheel's sum from the start. |
| [W355](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w355--sleep-gated-vehicle-physics-island--000-ms-parked-state) | A parked vehicle falls asleep and costs nothing. | First | vehicle, saving | Needs true holding at standstill (W360). Something breaking under it must wake it. |
| [W356](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w356--floating-origin-f64-vehicle-state--rebase-safe-contact-memory) | Keeps vehicle positions exact far from the start of the world. | Doubt | origin | Not needed. Checked: `crates/eng-physics` already stores exact positions, and only the drawing shifts its origin. |

## Tyres

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W357](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w357--pacejka-magic-formula-mf-52-combined-slip-tire-model) | The motor industry's tyre curve, very true to life with measured data. | Test | vehicle, materials | Rival: W358, W359. Many numbers that nobody can guess. Best if we ever have real tyre data. |
| [W358](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w358--physical-fialadugoff-brush-tire-model-with-first-order-relaxation-length) | A tyre as a brush of small bristles, with grip that builds up as it rolls. | Test | vehicle, materials | Rival: W357, W359. The build-up stops at standstill, so it needs W360 to hold on a slope. |
| [W359](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w359--tmeasy-5-parameter-semi-empirical-tire-model-for-artist-friendly-vehicleron) | A tyre curve drawn by its peak, its slope and its slide. | Test | vehicle, materials | The favourite, easiest to tune by feel. "5 parameters" is really about 20 numbers a tyre. |
| [W360](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w360--anisotropic-implicit-damped-coulomb-friction-tire-for-rigid-rim-wagons--gun-carriages) | Simple grip for hard wooden or iron wheels: rolls easily forward, resists sideways, and truly stops. | First | vehicle, materials | What the cart and gun need, with no tyre curve. Also the standstill rule for all tyres. |

## Ground, mud and rain

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W361](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w361--bekker-wong-pressure-sinkage--janosi-hanamoto-soil-shear-terramechanics) | Wheels sink in soft ground and must pull themselves through. | Next | ground, materials, vehicle | Wrong sum: depth is limited but drag isn't, so drag passes the cart's weight. One owner with W436, which draws the same sinking. |
| [W362](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w362--reece-bulldozing-drag--rut-wall-lateral-confinement-model) | Pushing mud ahead of the wheel, and rut walls that hold the wheel in. | Later | ground, vehicle | After W361 and W366. The walls are the fun part: steering out of a rut. |
| [W363](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w363--hydroplaning--aquaplaning-wedge-lift-coupled-to-eng-env-rain--puddles) | On a wet road a fast tyre rides up on water and loses grip. | Later | ground, vehicle | Its starting speed is right, 94 km/h. Its lift lacks the tyre's width, and is only about a tenth of the load there. Use a simple curve on speed. |
| [W364](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w364--unified-surface-material-friction--rolling-resistance-table-surfaceron) | One text table: how each ground grips and slows each kind of wheel. | First | materials, ground, vehicle | Useful to feet, sleds and sound too. Belongs with the shared materials, not in a second vehicle table. |
| [W365](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w365--iso-8608-procedural-micro-roughness--cobblestone-impulse-filter) | Small roughness you feel through the wheels, such as cobbles. | Next | ground, vehicle, world recipe | Pick one: driven by place, not by distance rolled, so both axles feel the same stone. Our steps can't show bumps under 0.7 m at 20 m/s. |
| [W366](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w366--local-persistent-mudsnow-rut-depth-ring-buffer-feeding-back-to-trailing-axles) | Wheels leave ruts that the next wheel feels. | Later | ground, saving, surface marks | Small saved record of its own. Drawn trails (W432 to W438) read it, never the other way round. Holds about 1 km of track. |

## Springs and steering

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W367](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w367--closed-form-suspension-kinematics-double-wishbone-macpherson-solid-axle-leaf-spring) | How a wheel tilts and moves as its spring works, for each common type of axle. | Next | vehicle | Start with the solid axle. It suits carts, old trucks and most of the rest. |
| [W368](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w368--velocity-asymmetric-bilinear-dampers--progressive-rubber-bump-stops) | Dampers that act differently going in and out, and rubber stops at the end of travel. | Next | vehicle | Cheap, and much of what makes a car feel heavy. Do it straight after W351. |
| [W369](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w369--cross-axle-anti-roll-bar-sway-bar-torsional-coupling) | A bar that links left and right wheels, so the car leans less. | Next | vehicle | The sign is probably the wrong way round and would add lean. Test: a left turn must lean less with it. |
| [W372](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w372--ackermann-steering-geometry-speed-sensitive-ratio--caster-self-aligning-torque) | Steering angles for each wheel, slower at speed, with a wheel that straightens itself. | Next | vehicle, controls | The slowing at speed is the same idea as W495. Do it once, here. |
| [W376](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w376--2-dof-quarter-car-unsprung-wheel-hop-ode--acoustic-thump-triggering) | The wheel bounces on its own and thumps on bumps. | Later | vehicle, events | The thump is worth more than the bounce. The impact can be sent without the full sum. |

## Engine and driving aids

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W370](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w370--coupled-engine-clutch-gearbox-flywheel-powertrain-ode) | Engine, clutch and gears, with stalling and engine braking. | Next | vehicle | Compare with the library's own engine and gears first. Not needed for a cart. |
| [W371](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w371--open-torsen-viscous--locking-differentials--awd-torque-vectoring) | How the engine's push is shared between wheels, so one spinning wheel can strand you. | Next | vehicle | After W370. Two kinds are enough: open and locked. |
| [W373](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w373--slip-ratio-abs-traction-control-tcs--friction-bounded-bicycle-model-yaw-rate-esp) | Computer help against locked wheels, spinning and skidding. | Later | vehicle, controls | The help against skids is good for beginners with a gamepad. Tune the plain car first. |
| [W374](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w374--discrete-gain-scheduled-lqr-path-tracking--drift-recovery-ai-driver) | A computer driver that follows a line and catches slides. | Later | vehicle, minds | Drives through the same door as a player. A simpler look-ahead driver should come first. |
| [W375](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w375--aerodynamic-drag-axle-split-downforce--eng-env-crosswind-gust-yaw-coupling) | Air drag, being pressed to the road at speed, and side gusts. | Same | wind, vehicle | M251 and M265 already push boxes and vehicles with wind. M300 has the pressing down. The drag formula lacks its minus sign. |

## Tracks, towing, carts and special gear

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W377](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w377--continuous-track-multi-roadwheel-m355-bogie--catenary-belt-tension-model) | Tank and digger tracks as a row of wheels with a belt drawn round them. | Later | vehicle, joints | The library has tracked vehicles of its own. Try those first if a game needs one. |
| [W378](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w378--wong-tracked-skid-steering-turning-resistance-moment--neutral-pivot-dynamics) | Turning on the spot, and how hard the ground resists it. | Later | vehicle, ground | Only with W377. |
| [W379](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w379--constraint-free-baumgarte-stabilized-articulated-hitch-fifth-wheel--pintle-hook-coupler) | A trailer hitch made of forces, without a real joint. | Same | joints, vehicle | M387 is the trailer hitch. Its reason goes away once joints can be saved (M351). A real joint is simpler and stiffer. |
| [W380](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w380--draft-pulled--hand-pushed-wheeled-wagon--cart-dynamics-with-turntable-front-axle) | A cart that people or animals push and pull, with a front axle that turns. | First | vehicle, joints, strength | The proof scene. Pull it with a plain force, so a horse, a person or a rope can be added later. |
| [W381](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w381--oleo-pneumatic-aircraft-landing-gear-shimmy-damper--arresting-hook-rig) | Aircraft wheels with long springs, and a hook that catches a cable. | Later | vehicle, joints, cloth-rope solver | For Flight. Checked sum: the spring is about 30 times its starting force near the end. Needs a firm stop. |
| [W382](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w382--recoil-mounted-wheeled-gun-carriage-hydro-pneumatic-slide--breeching-tether-grounding) | A gun on wheels that rolls back when fired and is held by ropes. | Next | vehicle, joints, one blow, cloth-rope solver | Good for Siege and the sailing game. The engine part is only "a push at a point on a wheeled body". |

## Crashes and damage

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W383](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w383--bounded-regularized-kelvinlet-plastic-chassis-crumpling-linked-to-m434--m401) | Dents that spread softly from the point of the blow. | Test | changing shape, one blow, saving | Rival: W384. Any place, any shape, but more points to move. Shares M434's dents. |
| [W384](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w384--low-rank-pre-baked-modal-crumple-zones-16-b-gpu-uniform-deformation) | A few ready-made crumple shapes, mixed by how hard each zone was hit. | Test | changing shape, one blow, saving | The favourite, very cheap. Wrong sum: it lists nine zones, which need 18 bytes, not 16. |
| [W385](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w385--elasto-plastic-xpbd-space-frame-beam-crumple-sub-solver-for-hero-vehicles) | A hidden frame of beams that truly bends, for a few important cars. | Later | changing shape, one blow | The best crashes, at the highest price. At 25 m/s a car moves 0.42 m in one step, so it needs smaller steps. |
| [W386](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w386--progressive-bent-axle-wobble--shear-threshold-clean-wheel-detachment) | A hit axle wobbles, and a harder hit takes the wheel off. | Next | vehicle, one blow, events | Much drama for little work. The lost wheel becomes an ordinary body. |
| [W387](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w387--campbell-energy-absorbing-crashworthiness-restitution--post-step-crush-impulse-accounting) | Crashes absorb energy instead of bouncing. | Later | one blow, materials | Its low bounce number fails alone. Checked: the library uses the bouncier of the two bodies. Set the pair instead. |
| [W388](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w388--localized-subsystem-hitboxes-engine-radiator-fuel-driveshaft--functional-degradation) | Hits on the engine, radiator or tank each do their own harm. | Next | one blow, vehicle, events | Plain parts with health, so ships and aircraft use it too. Needs part names (M401). |
| [W389](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w389--collapsed-corner-undercarriage--wheel-hub-skid-point-ground-drag--spark-triggers) | A car without a wheel drags its corner along the ground and sparks. | Next | vehicle, events, particles | With W386. The ground's drag comes from the same table (W364). |

## Traffic

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W390](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w390--3-tier-deterministic-vehicle-lod-m355-near--kinematic-idm-mid--lwr-ctm-macro-far) | Full cars near players, simple ones further off, only numbers beyond that. | Test | less far away, vehicle, saving | The three levels are right. Rival within: W392 alone may do. Its price differs 13 times from W392's. |
| [W391](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w391--zero-pop-velocity-yaw-rate--equilibrium-sag-tier-promotiondemotion-handoff) | Cars change between those levels without a jump. | Later | less far away, vehicle | Needed on the day W390 is. Distance is from players, never from the camera. |
| [W392](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w392--intelligent-driver-model-idm--mobil-lane-changing-microscopic-traffic-kernel) | Each driver keeps a safe gap and changes lane when it helps. | Test | minds, roads, less far away | The favourite for all traffic. Well-known and simple. Test 500 cars alone before adding W393. |
| [W393](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w393--lighthill-whitham-richards-lwr--daganzo-cell-transmission-model-ctm-macro-traffic) | Far traffic flows like water through road pieces, with jams. | Later | roads, less far away | Forgets who is in each car, so a followed car can vanish. Says 2,000 pieces where W390 says 500. |
| [W394](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w394--single-draw-gpu-instanced-midfar-vehicle-fleet-with-analytic-wheel-spin--pitch) | Draws a whole fleet of far cars in one go. | Later | less far away, vehicle | Wrong sum: the listed fields need 68 bytes, not 64, and more with dents. |
| [W397](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w397--deterministic-space-time-intersection-reservation--virtual-signal-scheduler) | Cars book a time to cross a junction, or obey lights. | Later | roads, minds | Booking looks inhuman, lights look right. Start with lights and "give way". |
| [W398](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w398--string-stable-cacc-convoy-formation-accordion-damping--ambush-reaction-fsm) | Convoys that brake smoothly, and react to an ambush. | Later | minds, roads | Wrong sum: with a fixed gap braking always grows down the line, up to 2.4 times after nine cars. Let the gap grow with speed. |

## Roads

| Idea | What it does | View | Shares | Notes |
|---|---|---|---|---|
| [W395](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w395--anisotropic-least-cost-terrain-road-highway--trail-graph-synthesizer) | Finds where roads would naturally go, along easy slopes. | Later | roads, world recipe, ground | Overlaps W307, which finds routes too. Build one route finder. |
| [W396](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w396--g2-continuous-clothoid-euler-spiral-lane--intersection-centerlines) | Smooth road and lane curves that a car can really steer. | Same | roads | The same curve as W033 and W308. Build it once, and let lanes be a side step from it. |
| [W399](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w399--terrain-conforming-road-deck-cut-and-fill-embankment--crown-collider-stamping) | Cuts and fills the ground so the road lies on it, with a slight hump. | Later | roads, ground | Overlaps W034 and W309. The new part is the hump, which the wheels must feel. |
| [W400](../../research/world-systems-500/domains/08-ground-vehicles-tires-suspension-traffic.md#w400--incremental-d-lite-dynamic-rerouting-around-craters-fallen-trees--wrecks) | Drivers find another way when a crater, tree or wreck blocks the road. | Later | roads, minds, events | A plain new search may be fast enough on a small road map. Listens for "way blocked", whatever the cause. |
