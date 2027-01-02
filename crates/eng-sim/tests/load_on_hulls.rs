//! What touches a floating hull has to move the water that she carries along too. The expected numbers are sums by hand
//! for box hulls in flat calm water. Her origin is the middle of the floor that loads stand on.
//!
//! In heave a metre of a hull `B` wide carries half a circle of water, `rho pi B^2 / 8` (Lewis 1929), at any draught.

mod common;

use common::*;
use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use eng_sim::*;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

/// Columns across and along her.
const COLUMNS: (usize, usize) = (6, 8);

#[derive(Clone, Copy, Debug)]
struct Hull {
    wide: f64,
    long: f64,
    /// Of her sides, from the keel. Only the water knows them: things stand inside on the floor.
    high: f64,
    /// How thick the floor is, which is all that others can touch.
    floor: f64,
    /// How far above the keel her centre of mass is.
    center: f64,
    /// How many times her own weight she carries in water when she heaves.
    carries: f64,
}

/// 1025 * pi * 4^2 / 8 * 12 = 77,283 kg of water, and she weighs as much. She floats pi B / 8 = 1.571 m deep.
const EVEN: Hull = Hull { wide: 4.0, long: 12.0, high: 4.0, floor: 0.5, center: 0.25, carries: 1.0 };
/// 1025 * pi * 8^2 / 8 * 16 = 412,177 kg of water, and she weighs 29,441 kg. She floats pi B / 8 / 14 = 0.224 m deep.
const LIGHT: Hull = Hull { wide: 8.0, long: 16.0, high: 1.2, floor: 0.2, center: 0.1, carries: 14.0 };

impl Hull {
    fn carried(&self) -> f64 {
        WATER_DENSITY * PI * self.wide * self.wide / 8.0 * self.long
    }

    fn mass(&self) -> f64 {
        self.carried() / self.carries
    }

    /// Her waterline, m2.
    fn area(&self) -> f64 {
        self.wide * self.long
    }

    /// By Archimedes, for her and what is aboard.
    fn draught(&self, total: f64) -> f64 {
        total / (WATER_DENSITY * self.area())
    }

    /// From the centre of the lift up to where it turns about, for a hull `across` in that direction: B^2 / 12 T.
    /// `n` columns instead of a smooth hull have 1 - 1 / n^2 of that.
    fn turns_about(&self, across: f64, n: usize, total: f64) -> f64 {
        across * across / (12.0 * self.draught(total)) * (1.0 - 1.0 / (n * n) as f64)
    }

    /// Tangent of her heel with the common centre of mass at this place, as seen from her origin. With upright sides the
    /// centre of lift goes BM t to the side and BM t^2 / 2 up (Attwood 1796). It is right above or below the centre of mass
    /// when t (KB - KG + BM + BM t^2 / 2) = how far that is to the side.
    fn heel(&self, total: f64, center: DVec3) -> f64 {
        let (bm, kg) = (self.turns_about(self.wide, COLUMNS.0, total), center.y + self.floor / 2.0);
        let upright = self.draught(total) / 2.0 - kg + bm;
        let mut t = 0.0;
        for _ in 0..50 {
            t = center.x / (upright + bm * t * t / 2.0);
        }
        t
    }

    /// How she lies at rest: the middle of her keel is as deep as upright, measured along her own mast.
    fn rests(&self, total: f64, center: DVec3) -> Pose {
        let angle = self.heel(total, center).atan();
        let rotation = DQuat::from_rotation_z(-angle);
        let keel = DVec3::NEG_Y * self.draught(total) * angle.cos();
        Pose { position: keel + rotation * DVec3::Y * (self.floor / 2.0), rotation }
    }

    /// The draught and the heel in degrees of a hull that lies like this.
    fn lies(&self, pose: Pose) -> (f64, f64) {
        let heel = -(pose.rotation * DVec3::X).y.asin();
        let keel = pose.point_to_world(DVec3::NEG_Y * (self.floor / 2.0));
        (-keel.y / heel.cos(), heel.to_degrees())
    }

    /// Where the middle of something so high is when it stands on her floor, this far aside.
    fn aboard(&self, x: f64, high: f64, z: f64) -> DVec3 {
        DVec3::new(x, (self.floor + high) / 2.0, z)
    }

    /// How she heaves with so much aboard: the speed of turning of her rhythm, and how fast it dies out, both per second.
    /// The water line lifts with rho g B L per metre, against all that moves. The waves she makes take away
    /// rho (g h)^2 / w^3 per metre of hull, with h = 2 sin(k B / 2) exp(-k T) and k = w^2 / g (Yamamoto and others 1980).
    fn heaves(&self, total: f64) -> (f64, f64) {
        let moves = total + self.carried();
        let free = (WATER_DENSITY * GRAVITY * self.area() / moves).sqrt();
        let k = free * free / GRAVITY;
        let waves = 2.0 * (k * self.wide / 2.0).sin() * (-k * self.draught(total)).exp();
        let held = WATER_DENSITY * (GRAVITY * waves).powi(2) / free.powi(3) * self.long;
        let dies = held / (2.0 * moves);
        ((free * free - dies * dies).sqrt(), dies)
    }

    /// Empty, at this place in the world and moving like this.
    fn object(&self, like: &Object, name: &str, pose: Pose, speed: DVec3) -> Object {
        let keel = -self.floor / 2.0;
        let half = DVec3::new(self.wide, self.floor, self.long) / 2.0;
        let (low, top) = (DVec3::new(-half.x, keel, -half.z), DVec3::new(half.x, keel + self.high, half.z));
        let mut object = Object { name: name.into(), ..like.clone() };
        (object.body.layer, object.body.shape) = (Layer::Hull, Shape::Box { half: half.as_vec3() });
        (object.body.pose, object.body.motion.linear, object.body.mass) = (pose, speed, self.mass());
        object.body.center_of_mass = Some(DVec3::Y * (self.center + keel));
        object.float = Some(HullFloat {
            columns: HullFloat::box_columns(low, top, COLUMNS.0, COLUMNS.1),
            drag_vertical: 0.0,
            drag_horizontal: 0.0,
            slices: Some(Slices { bow: -half.z, stern: half.z, count: COLUMNS.1 }),
        });
        object
    }
}

/// A box of this mass and size, in the world.
fn crate_of(like: &Object, name: &str, mass: f64, size: DVec3, pose: Pose) -> Object {
    let mut object = Object { name: name.into(), ..like.clone() };
    object.body.shape = Shape::Box { half: (size / 2.0).as_vec3() };
    (object.body.mass, object.body.pose, object.body.restitution) = (mass, pose, 0.0);
    object
}

fn placed(hull: Pose, at: DVec3) -> Pose {
    Pose { position: hull.point_to_world(at), ..hull }
}

fn upright(position: DVec3) -> Pose {
    Pose { position, ..Pose::IDENTITY }
}

/// Flat calm water with what `fill` puts in it, given something to copy.
fn calm(name: &str, fill: impl Fn(&mut Scenario, &Object)) -> (Sim, PathBuf) {
    sim_at(&format!("laden-{name}"), |scene| {
        let like = scene.objects[1].clone();
        scene.objects.clear();
        (scene.sea, scene.duration) = (Some(scenario("calm.sea.ron").canonicalize().unwrap()), 1000.0);
        let ashore = scene.characters[0].value.position;
        fill(scene, &like);
        // Only who was brought aboard stays.
        scene.characters.retain(|person| person.value.position != ashore);
    })
}

fn state(sim: &Sim, object: usize) -> BodyState {
    sim.physics().body(sim.bodies()[object]).unwrap()
}

fn seconds(sim: &mut Sim, seconds: f64) {
    steps(sim, (seconds / DT).round() as usize);
}

/// Her draught and heel, on average over the next five seconds.
fn floats(sim: &mut Sim, hull: &Hull) -> (f64, f64) {
    let mut sum = (0.0, 0.0);
    for _ in 0..300 {
        sim.step().unwrap();
        let (deep, heel) = hull.lies(state(sim, 0).pose);
        sum = (sum.0 + deep / 300.0, sum.1 + heel / 300.0);
    }
    sum
}

/// The size of the load where nothing else is said. High enough to matter, and too wide to fall over.
const LOAD: DVec3 = DVec3::new(2.0, 1.0, 2.0);

/// (a) She starts as she should lie, so whatever pulls her elsewhere shows within 20 s. Draughts for 0, 5, 20 and 100%:
/// EVEN 1.571, 1.649, 1.885 and 3.142 m, LIGHT 0.224, 0.236, 0.269 and 0.449 m. Heels are up to 8.4 and 3.8 degrees.
#[test]
fn a_load_sinks_and_heels_her_as_if_she_were_that_much_heavier() {
    let mut wrong = Vec::new();
    for (hull, which, side) in [(EVEN, "even", 0.4), (LIGHT, "light", 1.5)] {
        for share in [0.05, 0.2, 1.0] {
            for aside in [0.0, side] {
                let (mass, more) = (hull.mass(), share * hull.mass());
                let (total, at) = (mass + more, hull.aboard(aside, LOAD.y, 0.0));
                // Her own centre of mass is at 0 here, in the middle of the floor.
                let common = at * more / total;
                let pose = hull.rests(total, common);
                let case = format!("{which}-{:.0}-{aside}", share * 100.0);
                let (mut laden, _) = calm(&case, |scene, like| {
                    scene.objects.push(hull.object(like, "hull", pose, DVec3::ZERO));
                    scene.objects.push(crate_of(like, "load", more, LOAD, placed(pose, at)));
                });
                let (mut heavier, _) = calm(&format!("{case}-heavier"), |scene, like| {
                    let mut heavy = hull.object(like, "hull", pose, DVec3::ZERO);
                    (heavy.body.mass, heavy.body.center_of_mass) = (total, Some(common));
                    scene.objects.push(heavy);
                });
                let should = (hull.draught(total), hull.heel(total, common).atan().to_degrees());
                let found = [("laden", &mut laden), ("heavier", &mut heavier)].map(|(what, sim)| {
                    seconds(sim, 15.0);
                    let is = floats(sim, &hull);
                    println!(
                        "{case}, {what}: {:.4} m and {:.3} degrees, not {:.4} and {:.3}",
                        is.0, is.1, should.0, should.1
                    );
                    (what, is)
                });
                // Contacts may sink in by a millimetre or so, and a roll dies out slowly.
                let near = |a: (f64, f64), b: (f64, f64)| {
                    (a.0 - b.0).abs() < 0.002 + 0.01 * hull.draught(more) && (a.1 - b.1).abs() < 0.1 + 0.02 * should.1
                };
                for (what, is) in found {
                    if !near(is, should) {
                        wrong.push(format!("{case}, {what}: {is:.4?}, not {should:.4?}"));
                    }
                }
                if !near(found[0].1, found[1].1) {
                    wrong.push(format!("{case}: laden and heavier differ: {found:.4?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (b) A fifth of her weight falls 0.46 m, so it comes at about 3 m/s.
#[test]
fn a_load_that_lands_or_goes_moves_the_water_too() {
    let mut wrong = Vec::new();
    for (hull, which) in [(EVEN, "even"), (LIGHT, "light")] {
        let mut within = |what: &str, is: f64, from: f64, to: f64| {
            println!("{which}: {what}: {is:.4}, should be {from:.4} to {to:.4}");
            if !(from..=to).contains(&is) {
                wrong.push(format!("{which}: {what} is {is:.4}, not {from:.4} to {to:.4}"));
            }
        };
        let (mass, load) = (hull.mass(), 0.2 * hull.mass());
        let floating = hull.rests(mass, DVec3::ZERO);
        let (mut sim, _) = calm(&format!("drop-{which}"), |scene, like| {
            scene.objects.push(hull.object(like, "hull", floating, DVec3::ZERO));
            let at = hull.aboard(0.0, LOAD.y, 0.0) + DVec3::Y * 0.46;
            scene.objects.push(crate_of(like, "load", load, LOAD, placed(floating, at)));
        });
        // Downwards, of all that moves: she and her water, and the load.
        let momentum = |sim: &Sim| {
            let [hers, its] = [0, 1].map(|n| -state(sim, n).motion.linear.y);
            (mass + hull.carried()) * hers + load * its
        };
        // It falls free until the floor holds it back.
        let mut before = momentum(&sim);
        let mut free = 0;
        loop {
            let speed = state(&sim, 1).motion.linear.y;
            sim.step().unwrap();
            if state(&sim, 1).motion.linear.y > speed - 0.5 * GRAVITY * DT {
                break;
            }
            before = momentum(&sim);
            free += 1;
            assert!(free < 60, "{which}: it never lands");
        }
        // What she should do from there: all at one speed m v / (M + water + m), and then the load's weight pulls, the lift
        // grows as she gets deeper and the waves take 2 * `dies` of it per second: 1.2% a step for EVEN, 3.6% for LIGHT.
        //
        // One step's speed by itself is nothing that anyone aboard notices: where she is and the speed she keeps are.
        // Physics shares a knock with her alone, and the water gets its part a step later. So her speed is asked for from
        // 0.1 s on, as when the load goes, and in every step up to 0.25 s, so that no lucky moment will do. It may be off
        // by what one step of weight and waves changes, for touching early or late in a step: 5 to 9%. The lift for it is
        // taken where she really is.
        //
        // Her place is asked for in every step from the first. A push J that the water doesn't know of yet makes her
        // J water / (M (M + water + m)) too fast. Too deep by that come:
        // - The knock. If it comes at the start of a step she has it for all of that step, and for 3/8 of the next
        //   one, which takes it back bit by bit in its 4 parts: (3 + 2 + 1 + 0) / 16. The fall ends too close to the
        //   border between two parts to say in which one it lands, so this takes the worst.
        // - The load hits her again when she is slowed down and it isn't. Each time that is m / (M + m) of what the
        //   water took back, water / (M + water) of the push before. Such a push counts for one step in all.
        // - Its weight for the 4 steps in which nothing can tell that it stays: the knock, the step in which it hits
        //   again, and the two that are judged by these.
        // Lift and waves only make it less. That allows 6.3 mm for EVEN and 13.7 mm for LIGHT.
        //
        // This limit was worked out a second time, by someone who didn't know what the engine gives. The first one,
        // 5.4 and 10.2 mm, had the knock for one step and two steps of weight. That was wrong: the knock isn't gone
        // at once when the next step begins, the load hits her again, and the knock hides for longer that the load
        // stays.
        //
        // From the 5th step on the weight is expected, so she must not get further off. One step of weight is left
        // for the first time that it is expected. If it never were, each of the 10 steps would add that much, less
        // what waves take.
        let (total, moves) = (mass + load, mass + hull.carried() + load);
        let waves = 2.0 * hull.heaves(total).1;
        let too_far = |push: f64, steps: f64| push * hull.carried() / (mass * moves) * steps * DT;
        let again = load / total * hull.carried() / (mass + hull.carried());
        let knock = before * mass / total;
        let weight = too_far(load * GRAVITY * DT * (mass + hull.carried()) / moves, 1.0);
        let too_deep = too_far(knock, 1.0 + 3.0 / 8.0) + too_far(knock * again / (1.0 - again), 1.0) + 4.0 * weight;
        // How she should go from where she is, and where she should be if she had gone right all along.
        let goes = |speed: f64, deep: f64| {
            let lift = WATER_DENSITY * GRAVITY * hull.area() * deep;
            speed + ((load * GRAVITY - lift) / moves - waves * speed) * DT
        };
        let sunk = |sim: &Sim| floating.position.y - state(sim, 0).pose.position.y;
        let (mut speed, mut right, mut deep) = (before / moves, before / moves, 0.0);
        let (mut was, mut after_5) = (0.0, 0.0);
        for n in 1..=15 {
            if n > 1 {
                sim.step().unwrap();
            }
            (speed, right) = (goes(speed, was), goes(right, deep));
            deep += right * DT;
            was = sunk(&sim);
            within(&format!("too deep after step {n}, m"), was - deep, -right * DT, too_deep);
            if n == 5 {
                after_5 = was - deep;
            }
            if n >= 6 {
                let off = (load * GRAVITY / moves + waves * speed) * DT;
                let hers = -state(&sim, 0).motion.linear.y;
                within(&format!("her speed after step {n}, m/s"), hers, speed - off, speed + off);
                let all = momentum(&sim) / (moves * speed);
                within(
                    &format!("momentum after step {n}, of what it should be"),
                    all,
                    1.0 - off / speed,
                    1.0 + off / speed,
                );
            }
        }

        within("how much deeper still from step 5 to 15, m", was - deep - after_5, -too_deep, weight);

        // 0.2 M / (rho B L): 0.314 m for EVEN and 0.045 m for LIGHT.
        let (level, sinks) = (floating.position.y, hull.draught(load));
        seconds(&mut sim, 25.0);
        let low = state(&sim, 0).pose.position.y;
        within("how far she sank, m", level - low, sinks - 0.003, sinks + 0.003);

        // Nothing holds her down now, so its weight lifts her and her water: after t = 0.1 s she rises with
        // m g t / (M + water), less what waves and the shallower water take, about 11% for LIGHT.
        let event = vanish(&sim, "load");
        assert_eq!(order(&mut sim, vec![event]), [Answer::Done]);
        steps(&mut sim, 5);
        let speed = load * GRAVITY * 0.1 / (mass + hull.carried());
        within("how fast she rises, m/s", state(&sim, 0).motion.linear.y, 0.82 * speed, 1.05 * speed);
        seconds(&mut sim, 25.0);
        let rose = state(&sim, 0).pose.position.y - low;
        within("how far she rose, m", rose, sinks - 0.003, sinks + 0.003);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (c) She starts 5 cm too deep. Half her period is from the first time that she comes through her level to the second.
/// Laden with her own weight, EVEN takes 2 pi / sqrt(1.443^2 - 0.152^2) = 4.38 s, and LIGHT 4.60 s. Empty, 3.63 and 4.76 s.
#[test]
fn she_heaves_in_the_rhythm_of_all_that_moves() {
    let mut wrong = Vec::new();
    for (hull, which, share, most) in
        [(EVEN, "even", 0.0, 0.03), (EVEN, "even", 1.0, 0.03), (LIGHT, "light", 0.0, 0.05), (LIGHT, "light", 1.0, 0.05)]
    {
        let (total, at) = (hull.mass() * (1.0 + share), hull.aboard(0.0, LOAD.y, 0.0));
        let (mut sim, _) = calm(&format!("heave-{which}-{share}"), |scene, like| {
            let mut pose = hull.rests(total, DVec3::ZERO);
            pose.position.y -= 0.05;
            scene.objects.push(hull.object(like, "hull", pose, DVec3::ZERO));
            if share > 0.0 {
                scene.objects.push(crate_of(like, "load", hull.mass() * share, LOAD, placed(pose, at)));
            }
        });
        let heights: Vec<f64> = (0..2400)
            .map(|_| {
                sim.step().unwrap();
                state(&sim, 0).pose.position.y
            })
            .collect();
        // Around where she ends up, so that this is about time alone.
        let level = heights[2100..].iter().sum::<f64>() / 300.0;
        let comes: Vec<f64> = heights
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| (pair[0] < level) != (pair[1] < level))
            .map(|(n, pair)| (n as f64 + (level - pair[0]) / (pair[1] - pair[0])) * DT)
            .take(2)
            .collect();
        let (rhythm, _) = hull.heaves(total);
        let (is, should) = (2.0 * (comes[1] - comes[0]), 2.0 * PI / rhythm);
        println!("{which} with {share} of her weight: {is:.3} s, should be {should:.3}");
        // The step is taken from the forces at its beginning, which shifts a rhythm by under 1%. LIGHT comes through her
        // level slowly the second time, with a tenth of her swing left.
        if (is / should - 1.0).abs() > most {
            wrong.push(format!("{which} with {share} of her weight: {is:.3} s, not {should:.3}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (d) With a load off the middle and someone who walks.
#[test]
fn a_laden_run_goes_the_same_twice_and_from_a_save() {
    for (hull, which) in [(EVEN, "even"), (LIGHT, "light")] {
        let (mut first, path) = calm(&format!("again-{which}"), |scene, like| {
            let pose = hull.rests(hull.mass(), DVec3::ZERO);
            scene.objects.push(hull.object(like, "hull", pose, DVec3::ZERO));
            let at = hull.aboard(0.7, LOAD.y, 2.0) + DVec3::Y * 0.2;
            scene.objects.push(crate_of(like, "load", 0.2 * hull.mass(), LOAD, placed(pose, at)));
            scene.characters[0].value.position = pose.point_to_world(hull.aboard(-1.0, 0.02, -2.0));
            let input = CharacterInput { walk: DVec3::Z * 0.5, ..CharacterInput::default() };
            scene.events.push(Event::Walk { at: 1.0, character: "walker".into(), input });
        });
        let mut second = Sim::load(&path).unwrap();
        // A step in the middle of her first heave, and one later on.
        let mut copies = Vec::new();
        for step in 0..600 {
            if [40, 300].contains(&step) {
                let Resumed { sim, exact } = Sim::resume(&path, &first.save().unwrap()).unwrap();
                assert!(exact);
                copies.push(sim);
            }
            first.step().unwrap();
            second.step().unwrap();
            copies.iter_mut().for_each(|copy| copy.step().unwrap());
        }
        for other in copies.iter().chain([&second]) {
            assert_eq!(other.fingerprint().unwrap(), first.fingerprint().unwrap(), "{which}");
            // Not `assert_eq`, which would print both.
            assert!(other.save().unwrap() == first.save().unwrap(), "{which}: the saves differ");
        }
    }
}

/// (d) **To be made before anything else is built**, by the engine as it was when this test was written. Commit the file:
/// `KEEP_LADEN=1 cargo test -p eng-sim --test load_on_hulls earlier_version`
/// It is `laden.ron` beside it after 2 s, saved while loads still acted on her bare mass. Never make it anew later.
#[test]
fn a_laden_save_from_an_earlier_version_still_loads() {
    let kept = |name: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kept").join(name);
    let (path, file) = (kept("laden.ron"), kept("laden.save"));
    if std::env::var_os("KEEP_LADEN").is_some() {
        assert!(!file.exists(), "it is there already, and only the earlier engine can make it");
        let mut sim = Sim::load(&path).unwrap();
        seconds(&mut sim, 2.0);
        std::fs::write(&file, sim.save().unwrap()).unwrap();
    }
    let save = std::fs::read_to_string(&file).expect("the comment on this test says how to make `laden.save`");
    let mut sim = Sim::resume(&path, &save).unwrap().sim;
    assert_eq!(sim.tick(), 120);
    // Whatever was wrong in the save, she comes to lie as she should: 1.2 * 1.571 m deep.
    seconds(&mut sim, 30.0);
    let (is, should) = (floats(&mut sim, &EVEN).0, EVEN.draught(1.2 * EVEN.mass()));
    println!("{is:.4} m deep, should be {should:.4}");
    assert!((is - should).abs() < 0.005, "{is:.4} m deep, not {should:.4}");
}

/// Something in the water or aboard, with hulls first in the list of objects and then loads.
struct Scene {
    sim: Sim,
    hulls: Vec<Hull>,
    /// Mass and size of each.
    loads: Vec<(f64, DVec3)>,
}

impl Scene {
    /// Of all that moves, and of what lies high or is pressed under water, J.
    fn energy(&self) -> (f64, f64) {
        let mut sum = (0.0, 0.0);
        for (n, hull) in self.hulls.iter().enumerate() {
            let body = state(&self.sim, n);
            // The middle of her floor isn't always her centre of mass.
            let off = hull.center - hull.floor / 2.0;
            let turns = DVec3::new(off * off, 0.0, off * off);
            let hers = box_energy(&body, hull.mass(), DVec3::new(hull.wide, hull.floor, hull.long), turns);
            let water = water_energy(hull, &body);
            sum = (sum.0 + hers.0 + water.0, sum.1 + hers.1 + water.1);
        }
        for (n, (mass, size)) in self.loads.iter().enumerate() {
            let its = box_energy(&state(&self.sim, self.hulls.len() + n), *mass, *size, DVec3::ZERO);
            sum = (sum.0 + its.0, sum.1 + its.1);
        }
        sum
    }

    fn total(&self) -> f64 {
        let (moving, lying) = self.energy();
        moving + lying
    }

    /// Runs for 60 s. Says what is wrong if all its energy is ever more than `spare` above that at the start, or if the
    /// speed of a hull shakes.
    fn runs(&mut self, what: &str, spare: f64, mut before: impl FnMut(&mut Sim)) -> Vec<String> {
        let (start, mut most) = (self.total(), f64::MIN);
        // For each hull in turn, her speed and that of her side from rolling and turning.
        let mut speeds = vec![Vec::new(); self.hulls.len()];
        for _ in 0..3600 {
            before(&mut self.sim);
            self.sim.step().unwrap();
            let more = self.total() - start;
            assert!(more.is_finite(), "{what}: no energy at {:.2} s", self.sim.time());
            most = most.max(more);
            for (n, hull) in self.hulls.iter().enumerate() {
                let Motion { linear, angular } = state(&self.sim, n).motion;
                speeds[n].push([linear, angular * hull.wide / 2.0]);
            }
        }
        let mut wrong = Vec::new();
        println!("{what}: at most {most:.1} J above the start, may be {spare:.1}");
        if most > spare {
            wrong.push(format!("{what}: {most:.1} J came from nowhere, {spare:.1} may"));
        }
        for (n, speeds) in speeds.iter().enumerate() {
            let [early, late, end] = [(10.0, 20.0), (40.0, 50.0), (55.0, 60.0)]
                .map(|(from, to)| shaking(&speeds[steps_in(from)..steps_in(to)]));
            println!("{what}, hull {n}: shakes by {:.3}, {:.3} and {:.3} mm/s", early * 1e3, late * 1e3, end * 1e3);
            if late > 2.0 * early + SHAKES {
                wrong.push(format!("{what}, hull {n}: shaking grew from {early:.5} to {late:.5} m/s"));
            }
            if end > SHAKES {
                wrong.push(format!("{what}, hull {n}: still shakes by {end:.5} m/s"));
            }
        }
        wrong
    }
}

/// The speed that may go to and fro from step to step, m/s. In one step gravity alone gives 0.16 m/s, so a load that is held
/// and let go by turns shows far more. This is 0.6% of that and moves her by 17 micrometres, which nobody sees.
const SHAKES: f64 = 0.001;

fn steps_in(seconds: f64) -> usize {
    (seconds / DT).round() as usize
}

/// How much the speed goes to and fro from one step to the next, at most. The fourth difference over 16 is the size of what
/// changes sign in every step. Of a real movement it leaves (w dt)^4 / 16: a 100,000th of a roll with 6.6 radians a second,
/// the quickest here.
fn shaking(speeds: &[[DVec3; 2]]) -> f64 {
    let of = |v: &[[DVec3; 2]], n: usize| (v[0][n] - 4.0 * v[1][n] + 6.0 * v[2][n] - 4.0 * v[3][n] + v[4][n]).length();
    speeds.windows(5).map(|v| of(v, 0).max(of(v, 1)) / 16.0).fold(0.0, f64::max)
}

/// How much the sum of energies may be off. A step that moves with its new speed has the energy of a swing wrong by up to
/// w dt / 2, to and fro: 5.5% for the quickest roll here, 6.6 radians a second, and 1.5% for heaving. `swings` is all that can
/// swing, J. Contacts and joints give way by a millimetre or so under `weight`, N, and come back.
fn spare(swings: f64, weight: f64) -> f64 {
    0.06 * swings + 0.001 * weight
}

/// Of a box, with `more` inertia per kg about its own axes.
fn box_energy(body: &BodyState, mass: f64, size: DVec3, more: DVec3) -> (f64, f64) {
    let squares = size * size;
    let turns =
        DVec3::new(squares.y + squares.z, squares.x + squares.z, squares.x + squares.y) * mass / 12.0 + more * mass;
    let turning = body.pose.rotation.inverse() * body.motion.angular;
    let moving = mass * body.motion.linear.length_squared() + (turns * turning * turning).element_sum();
    (moving / 2.0, mass * GRAVITY * body.center_of_mass.y)
}

/// Of the water around a hull: what she carries along moves, and what she pushed away lies higher than where she is now.
/// For each slice half a circle under her width when she moves up or down, and half one of her depth, mirrored in the
/// surface, when she moves aside (Lewis 1929; Newman 1977). Ahead, a share of her volume (Lamb 1932, article 114).
fn water_energy(hull: &Hull, body: &BodyState) -> (f64, f64) {
    let (pose, metre) = (body.pose, hull.long / COLUMNS.1 as f64);
    let [right, up, ahead] = [DVec3::X, DVec3::Y, DVec3::NEG_Z].map(|axis| pose.rotation * axis);
    let area = hull.area() / (COLUMNS.0 * COLUMNS.1) as f64;
    let speed = |point: DVec3, along: DVec3| body.motion.at(point, body.center_of_mass).dot(along);
    let plate = |span: f64, upright: f64| WATER_DENSITY * PI * span * span * (0.5 - 0.375 * upright * upright);
    let (mut moving, mut lying) = (0.0, 0.0);
    let (mut volume, mut middle, mut wet, mut widest) = (0.0, DVec3::ZERO, 0.0, 0.0_f64);
    for slice in 0..COLUMNS.1 {
        let z = (slice as f64 + 0.5) * metre - hull.long / 2.0;
        let (mut section, mut center, mut wide, mut deep, mut half_deep) = (0.0, DVec3::ZERO, 0.0, 0.0, 0.0);
        for column in 0..COLUMNS.0 {
            let x = ((column as f64 + 0.5) / COLUMNS.0 as f64 - 0.5) * hull.wide;
            let bottom = DVec3::new(x, -hull.floor / 2.0, z);
            let [low, high] = [bottom, bottom + DVec3::Y * hull.high].map(|p| -pose.point_to_world(p).y);
            // Its wet part, in shares of its length.
            let (from, to) = match (low > 0.0, high > 0.0) {
                (true, true) => (0.0, 1.0),
                (true, false) => (0.0, low / (low - high)),
                (false, true) => (low / (low - high), 1.0),
                (false, false) => continue,
            };
            let length = (to - from) * hull.high;
            let at = bottom + DVec3::Y * (hull.high * (from + to) / 2.0);
            lying += WATER_DENSITY * GRAVITY * area * length * -pose.point_to_world(at).y;
            section += area / metre * length;
            center += at * (area / metre * length);
            // The engine lets the last tenth fade out.
            wide += area / metre * ((to - from) / 0.1).min(1.0);
            if length > deep {
                (deep, half_deep) = (length, at.y);
            }
        }
        if section == 0.0 {
            continue;
        }
        center /= section;
        (volume, middle) = (volume + section * metre, middle + center * (section * metre));
        (wet, widest) = (wet + metre, widest.max(section));
        moving += plate(wide, up.y) * metre * speed(pose.point_to_world(center), up).powi(2);
        // Two points that turn as hard as the whole depth does.
        for side in [-1.0, 1.0] {
            let point = pose.point_to_world(center.with_y(half_deep + side * deep / 12.0_f64.sqrt()));
            moving += plate(deep, right.y) * metre / 2.0 * speed(point, right).powi(2);
        }
    }
    if volume > 0.0 {
        let slender = (wet / (8.0 * widest / PI).sqrt()).max(1.0);
        let share = 0.5 * slender.powf(-1.4);
        moving += WATER_DENSITY * volume * share * speed(pose.point_to_world(middle / volume), ahead).powi(2);
    }
    (moving / 2.0, lying)
}

const BOTH: [(Hull, &str); 2] = [(EVEN, "even"), (LIGHT, "light")];

/// (e) Each a tenth of her weight, put down at once on a hull that floats empty, and off her middle. She goes down by
/// 0.2 M / (rho B L), so what swings is at most their weight times that: 47.6 kJ for EVEN and 2.6 kJ for LIGHT.
#[test]
fn two_crates_on_top_of_each_other_do_not_shake() {
    let mut wrong = Vec::new();
    for (hull, which) in BOTH {
        let (mass, size) = (0.1 * hull.mass(), DVec3::ONE);
        let (sim, _) = calm(&format!("crates-{which}"), |scene, like| {
            let pose = hull.rests(hull.mass(), DVec3::ZERO);
            scene.objects.push(hull.object(like, "hull", pose, DVec3::ZERO));
            for (name, up) in [("lower", 0.0), ("upper", 1.0)] {
                let at = hull.aboard(0.3, size.y, 0.5) + DVec3::Y * up;
                scene.objects.push(crate_of(like, name, mass, size, placed(pose, at)));
            }
        });
        let mut scene = Scene { sim, hulls: vec![hull], loads: vec![(mass, size); 2] };
        let weight = 2.0 * mass * GRAVITY;
        wrong.extend(scene.runs(&format!("crates, {which}"), spare(weight * hull.draught(2.0 * mass), weight), |_| {}));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (e) 80 kg walk 5.6 m ahead and astern at 1.4 m/s, and stand still for the last ten seconds. Legs do work that nobody counts,
/// so this is about her and her water alone. At rest she would have, with someone at most 3 m from her middle:
/// (m g)^2 / (2 rho g B L) from sinking, (m g 3)^2 / (2 M g GM) from trimming, and (2 m v)^2 / (2 M) from the shove when they
/// turn round. Put on all at once, each can swing to twice as far, with four times as much: 6 J for EVEN and 5 J for LIGHT.
#[test]
fn someone_who_walks_to_and_fro_does_not_shake_her() {
    let mut wrong = Vec::new();
    for (hull, which) in BOTH {
        let (mass, person, pace) = (hull.mass(), 80.0, 1.4);
        let (sim, _) = calm(&format!("walk-{which}"), |scene, like| {
            let pose = hull.rests(mass, DVec3::ZERO);
            scene.objects.push(hull.object(like, "hull", pose, DVec3::ZERO));
            let value = &mut scene.characters[0].value;
            (value.mass, value.position) = (person, pose.point_to_world(hull.aboard(0.0, 0.002, 0.0)));
        });
        let mut scene = Scene { sim, hulls: vec![hull], loads: vec![] };
        let weight = person * GRAVITY;
        let sinks = weight.powi(2) / (2.0 * WATER_DENSITY * GRAVITY * hull.area());
        let upright = hull.draught(mass) / 2.0 - hull.center + hull.turns_about(hull.long, COLUMNS.1, mass);
        let trims = (weight * 3.0).powi(2) / (2.0 * mass * GRAVITY * upright);
        let shoves = (2.0 * person * pace).powi(2) / (2.0 * mass);
        let most = 4.0 * (sinks + trims + shoves);
        wrong.extend(scene.runs(&format!("walking, {which}"), most, |sim| {
            // From the middle for two seconds, and then four each way.
            let walk = match sim.tick() {
                3000.. => DVec3::ZERO,
                tick if ((tick + 120) / 240).is_multiple_of(2) => DVec3::NEG_Z * pace,
                _ => DVec3::Z * pace,
            };
            let input = CharacterInput { walk, ..CharacterInput::default() };
            sim.order(Event::Walk { at: sim.time(), character: "walker".into(), input }).unwrap();
        }));
        let feet = state(&scene.sim, 0).pose.point_to_local(scene.sim.frame().characters[0].value.position);
        assert!(feet.z.abs() < 3.5 && (feet.y - hull.floor / 2.0).abs() < 0.1, "{which}: nobody walks aboard: {feet}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (e) Five links of 100 kg from a place 0.3 m ahead of her bow, straight down. That place goes down by their weight times
/// (1 / (rho g B L) + l^2 / (M g GM)), and what swings is at most their weight times that: 206 J for EVEN, 80 J for LIGHT.
#[test]
fn a_chain_that_hangs_from_her_does_not_shake() {
    let mut wrong = Vec::new();
    for (hull, which) in BOTH {
        let (link, size) = (100.0, DVec3::new(0.1, 0.5, 0.1));
        let hook = DVec3::new(0.0, 0.0, -hull.long / 2.0 - 0.3);
        let (sim, _) = calm(&format!("chain-{which}"), |scene, like| {
            let pose = hull.rests(hull.mass(), DVec3::ZERO);
            scene.objects.push(hull.object(like, "hull", pose, DVec3::ZERO));
            let mut above = "hull".to_owned();
            for n in 0..5 {
                let (name, at) = (format!("link {n}"), hook - DVec3::Y * (0.25 + 0.5 * f64::from(n)));
                scene.objects.push(crate_of(like, &name, link, size, placed(pose, at)));
                let at = if n == 0 { hook } else { DVec3::Y * -0.25 };
                scene.joints.push(joint(&format!("joint {n}"), &above, &name, at, Tie::Ball));
                above = name;
            }
        });
        let mut scene = Scene { sim, hulls: vec![hull], loads: vec![(link, size); 5] };
        let (mass, weight) = (hull.mass(), 5.0 * link * GRAVITY);
        let upright = hull.draught(mass) / 2.0 - hull.center + hull.turns_about(hull.long, COLUMNS.1, mass);
        let gives = 1.0 / (WATER_DENSITY * GRAVITY * hull.area()) + hook.z.powi(2) / (mass * GRAVITY * upright);
        wrong.extend(scene.runs(&format!("chain, {which}"), spare(weight * weight * gives, weight), |_| {}));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn joint(name: &str, a: &str, b: &str, at: DVec3, kind: Tie) -> Joint {
    let (name, a, b) = (name.into(), a.into(), b.into());
    Joint { name, a, b, at, kind, grip: 0.0, drive: Turns::Off, effort: 0.0, strength: None, touch: None, made: None }
}

/// (e) She drifts aside at 1 m/s, until after 0.8 m a rope from a post stops her side, a metre from her middle. Only what
/// she moves with at first can swing.
#[test]
fn a_rope_that_pulls_tight_does_not_shake_her() {
    let mut wrong = Vec::new();
    for (hull, which) in BOTH {
        let (sim, _) = calm(&format!("rope-{which}"), |scene, like| {
            let pose = hull.rests(hull.mass(), DVec3::ZERO);
            scene.objects.push(hull.object(like, "hull", pose, DVec3::NEG_X));
            let ring = DVec3::new(hull.wide / 2.0, 0.0, 1.0);
            let post = upright(pose.point_to_world(ring + DVec3::X * 3.0));
            let mut post = crate_of(like, "post", 1.0, DVec3::splat(0.5), post);
            (post.body.kind, post.body.layer) = (BodyKind::Static, Layer::World);
            scene.objects.push(post);
            let kind = Tie::Rope { to: ring, longest: 3.8, gives: 0.03 };
            scene.joints.push(joint("rope", "post", "hull", DVec3::ZERO, kind));
        });
        let mut scene = Scene { sim, hulls: vec![hull], loads: vec![] };
        let most = spare(scene.energy().0, hull.mass() * GRAVITY);
        wrong.extend(scene.runs(&format!("rope, {which}"), most, |_| {}));
        let side = state(&scene.sim, 0).pose.point_to_world(DVec3::new(hull.wide / 2.0, 0.0, 1.0));
        let far = side.distance(state(&scene.sim, 1).pose.position);
        assert!(far < 3.85, "{which}: the rope doesn't hold: {far:.2} m");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (e) 20 kg at 400 m/s over her side, a little upwards, so the recoil is 8,000 N s aside and down. A push that changes the
/// speed of its place from v to w does the work J (v + w) / 2, and no more can be in her and her water.
#[test]
fn a_gun_fired_aboard_gives_no_more_than_its_recoil() {
    let mut wrong = Vec::new();
    for (hull, which) in BOTH {
        let (sim, _) = calm(&format!("gun-{which}"), |scene, like| {
            scene.objects.push(hull.object(like, "hull", hull.rests(hull.mass(), DVec3::ZERO), DVec3::ZERO));
        });
        let mut scene = Scene { sim, hulls: vec![hull], loads: vec![] };
        seconds(&mut scene.sim, 1.0);
        let (at, direction) = (DVec3::new(hull.wide / 2.0 + 1.0, 1.0, 1.0), DVec3::new(1.0, 0.3, 0.0).normalize());
        let (speed, mass) = (400.0, 20.0);
        let muzzle = |sim: &Sim| {
            let body = state(sim, 0);
            body.motion.at(body.pose.point_to_world(at), body.center_of_mass)
        };
        let (before, energy) = (muzzle(&scene.sim), scene.total());
        let shot = Event::Launch {
            at: scene.sim.time(),
            from: "hull".into(),
            offset: at,
            direction,
            speed,
            radius: 0.1,
            mass,
        };
        let answers = order(&mut scene.sim, vec![shot]);
        assert!(matches!(answers[..], [Answer::Added(_)]), "{answers:?}");
        let work = (before + muzzle(&scene.sim)).dot(-direction) * speed * mass / 2.0;
        let got = scene.total() - energy;
        println!("gun, {which}: {got:.1} J from a push that does {work:.1}");
        if got > 1.06 * work {
            wrong.push(format!("gun, {which}: she and her water got {got:.1} J from a push that does {work:.1}"));
        }
        // Nothing weighs on her, so there is nothing to give way.
        let most = spare(got.max(work), 0.0);
        wrong.extend(scene.runs(&format!("gun, {which}"), most, |_| {}));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (e) Another like her comes at 2 m/s, bow first into her side, 2 m from her middle. Both have high sides here.
#[test]
fn a_hull_that_rams_another_does_not_shake_them() {
    let mut wrong = Vec::new();
    for (hull, which) in BOTH {
        let hull = Hull { floor: hull.high, ..hull };
        // Her centre of mass is as low as before.
        let center = DVec3::Y * (hull.center - hull.floor / 2.0);
        let (sim, _) = calm(&format!("ram-{which}"), |scene, like| {
            let pose = hull.rests(hull.mass(), center);
            scene.objects.push(hull.object(like, "hull", pose, DVec3::ZERO));
            // Turned to the left, her bow is towards -x.
            let rotation = DQuat::from_rotation_y(PI / 2.0);
            let position = pose.position + DVec3::new((hull.wide + hull.long) / 2.0 + 0.5, 0.0, 2.0);
            scene.objects.push(hull.object(like, "ram", Pose { position, rotation }, DVec3::NEG_X * 2.0));
        });
        let mut scene = Scene { sim, hulls: vec![hull; 2], loads: vec![] };
        let most = spare(scene.energy().0, hull.mass() * GRAVITY);
        wrong.extend(scene.runs(&format!("ramming, {which}"), most, |_| {}));
        assert!(state(&scene.sim, 0).pose.position.x < -0.1, "{which}: she was never rammed");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// (e) She runs at 2 m/s onto a beach that rises 1 in 10. Her keel meets it after 2 m.
#[test]
fn a_hull_that_strands_lies_still() {
    let mut wrong = Vec::new();
    for (hull, which) in BOTH {
        let (sim, _) = calm(&format!("beach-{which}"), |scene, like| {
            let pose = hull.rests(hull.mass(), DVec3::ZERO);
            scene.objects.push(hull.object(like, "hull", pose, DVec3::NEG_Z * 2.0));
            let meets = DVec3::new(0.0, -hull.draught(hull.mass()), -hull.long / 2.0 - 2.0);
            let (rotation, size) = (DQuat::from_rotation_x(0.1_f64.atan()), DVec3::new(40.0, 2.0, 60.0));
            // It begins a metre before that place.
            let position = meets + rotation * DVec3::new(0.0, -1.0, -29.0);
            let mut beach = crate_of(like, "beach", 1.0, size, Pose { position, rotation });
            (beach.body.kind, beach.body.layer) = (BodyKind::Static, Layer::World);
            scene.objects.push(beach);
        });
        let mut scene = Scene { sim, hulls: vec![hull], loads: vec![] };
        let most = spare(scene.energy().0, hull.mass() * GRAVITY);
        wrong.extend(scene.runs(&format!("stranding, {which}"), most, |_| {}));
        let BodyState { pose, motion, .. } = state(&scene.sim, 0);
        let bow = pose.point_to_world(DVec3::new(0.0, -hull.floor / 2.0, -hull.long / 2.0));
        assert!(bow.z < -hull.long / 2.0 - 2.0, "{which}: she never got there: {bow}");
        if motion.linear.length() > 0.01 {
            wrong.push(format!("stranding, {which}: still goes {:.3} m/s", motion.linear.length()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
