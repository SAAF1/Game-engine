//! A cart, a gate and a post that the cooker made out of pieces: wheels and hinges are joints, a board that comes off takes
//! none of them along, and ropes hold a post that nothing else holds. `tests/moving` is what `cook.mjs` writes from
//! `cart`, `gate`, `held-post` and `ship-mast.build.json` in `tools/cooker`.

use eng_core::*;
use eng_sim::*;
use std::path::{Path, PathBuf};

const SECOND: usize = (1.0 / DT) as usize;

/// The cooked scene with these orders. Its models are left out, as they only change the picture.
fn scene(name: &str, events: Vec<Event>) -> (Sim, PathBuf) {
    changed(name, name, |scene| scene.events = events)
}

/// The cooked scene `name`, changed, in a folder of its own called `into`.
fn changed(name: &str, into: &str, change: impl FnOnce(&mut Scenario)) -> (Sim, PathBuf) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/moving");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("moving").join(into);
    std::fs::create_dir_all(&out).unwrap();
    let mut scene = Scenario::load(&folder.join(format!("{name}.scenario.ron"))).unwrap();
    for object in &mut scene.objects {
        object.model = None;
        if let Some(pieces) = &object.pieces {
            let file = format!("{pieces}.pieces.ron");
            std::fs::copy(folder.join(&file), out.join(&file)).unwrap();
        }
    }
    scene.materials = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/materials"));
    change(&mut scene);
    let path = out.join("scene.scenario.ron");
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    (Sim::load(&path).unwrap(), path)
}

fn turn(at: f64, joint: &str, speed: f64) -> Event {
    Event::Work { at, joint: joint.into(), grip: None, drive: Some(Turns::Speed(speed)), effort: Some(60.0) }
}

fn place(sim: &Sim, name: &str) -> DVec3 {
    let all = &sim.frame().objects;
    all.iter().find(|object| &*object.name == name).unwrap_or_else(|| panic!("no `{name}`")).value.position
}

fn joints(sim: &Sim) -> Vec<String> {
    let mut names: Vec<_> = sim.frame().joints.iter().map(|joint| joint.text.clone()).collect();
    names.sort();
    names
}

fn run(sim: &mut Sim, steps: usize) {
    (0..steps).for_each(|_| sim.step().unwrap());
}

/// Every place and turn, each joint and every blow, to the last bit. Without `news`: it repeats the whole list of things, and
/// there a middle is rounded otherwise after loading (by 0.00003 mm).
fn seen(sim: &Sim) -> String {
    format!("{:?}", Frame { news: Default::default(), ..sim.frame().clone() })
}

/// The rest of a run from here is the same after saving.
fn goes_on_the_same(mut live: Sim, path: &Path, steps: usize) -> Sim {
    let Resumed { sim: mut saved, exact } = Sim::resume(path, &live.save().unwrap()).unwrap();
    assert!(exact);
    for step in 1..=steps {
        live.step().unwrap();
        saved.step().unwrap();
        let (one, other) = (seen(&live), seen(&saved));
        if let Some(at) = one.bytes().zip(other.bytes()).position(|(a, b)| a != b) {
            let around = |text: &str| text[at.saturating_sub(150)..text.len().min(at + 80)].to_owned();
            panic!("{step} steps after saving:\n{}\n{}", around(&one), around(&other));
        }
    }
    assert!(live.physics().save().unwrap() == saved.physics().save().unwrap(), "the physics saves the same");
    live
}

#[test]
fn a_cart_rolls_on_and_loses_a_board_but_no_wheel() {
    let wheels: Vec<_> = (0..4).map(|i| format!("cart wheel/{i} hinge")).collect();
    let mut events: Vec<_> = wheels.iter().map(|wheel| turn(1.0, wheel, -90.0)).collect();
    events.push(Event::LetGo { at: 2.0, object: "cart".into(), pieces: vec!["floor/8".into()], between: vec![] });
    let (mut sim, path) = scene("cart", events);
    let (before, things) = (place(&sim, "cart"), sim.frame().objects.len());
    run(&mut sim, SECOND);
    assert!((place(&sim, "cart") - before).length() < 0.02, "it stands still on its wheels: {}", place(&sim, "cart"));
    run(&mut sim, SECOND + SECOND / 2);
    assert_eq!(sim.frame().objects.len(), things + 1, "one board is a thing of its own");
    assert_eq!(joints(&sim), wheels);
    let mut sim = goes_on_the_same(sim, &path, 2 * SECOND);
    assert_eq!(joints(&sim), wheels);
    let went = place(&sim, "cart") - before;
    // 90 degrees a second on a radius of 35 cm is 0.55 m/s, for 3.5 s.
    assert!((-2.1..-1.4).contains(&went.z) && went.y.abs() < 0.03 && went.x.abs() < 0.2, "it went {went}");
    run(&mut sim, 1);
    for wheel in 0..4 {
        let high = place(&sim, &format!("cart wheel/{wheel}")).y;
        assert!((high - 0.35).abs() < 0.03, "wheel {wheel} is {high} m high");
    }
}

/// A push to 3 m/s. The air takes 5% of a loose thing's spin each second and nothing else slows it. The cart weighs 173 kg
/// with four wheels of 17 kg, each as hard to turn as half of that at its rim: 0.05 * 34 v / (173 + 34) = 0.008 v each
/// second. So after 5 s it has gone 14.7 m and still does 2.88 m/s. Wheels with flat sides stopped it after 4.7 m.
#[test]
fn a_cart_rolls_on_after_a_push() {
    let (mut sim, _) = changed("cart", "pushed", |scene| {
        for object in scene.objects.iter_mut().filter(|object| object.name.starts_with("cart")) {
            object.body.motion.linear.z = -3.0;
            if object.name.contains("wheel") {
                object.body.motion.angular.x = -3.0 / 0.35;
            }
        }
    });
    let before = place(&sim, "cart");
    run(&mut sim, 5 * SECOND);
    let (went, last) = (place(&sim, "cart") - before, place(&sim, "cart"));
    run(&mut sim, SECOND / 2);
    let speed = (place(&sim, "cart") - last).length() * 2.0;
    assert!((-15.0..-14.0).contains(&went.z) && went.x.abs() < 0.5, "it went {went}");
    assert!((2.7..3.0).contains(&speed), "it does {speed} m/s");
}

#[test]
fn a_gate_swings_100_degrees_and_keeps_its_hinges_without_a_board() {
    let hinges = ["gate stile hinge 1", "gate stile hinge 2"];
    let mut events: Vec<_> = hinges.iter().map(|hinge| turn(1.0, hinge, 60.0)).collect();
    events.push(Event::LetGo {
        at: 1.5,
        object: "gate stile".into(),
        pieces: vec!["board/11".into()],
        between: vec![],
    });
    let (mut sim, path) = scene("gate", events);
    let things = sim.frame().objects.len();
    run(&mut sim, SECOND);
    assert!(sim.frame().strained.iter().all(|hinge| hinge.open.abs() < 0.01), "it hangs still");
    run(&mut sim, SECOND);
    assert_eq!(sim.frame().objects.len(), things + 1, "one board is a thing of its own");
    let sim = goes_on_the_same(sim, &path, 3 * SECOND);
    assert_eq!(joints(&sim), hinges);
    for hinge in &sim.frame().strained {
        let open = hinge.open.to_degrees();
        assert!((open - 100.0).abs() < 2.0, "it is {open} degrees open");
    }
}

/// How far the head of the post is from where it stood, after a shove that turns it about its foot.
fn shoved(into: &str, shove: DVec3, ropes: impl Fn(&str) -> bool) -> (f64, Sim, PathBuf) {
    shoved_over(("held-post", "post", DVec3::ZERO, 4.0), into, shove, ropes)
}

/// The same for any cooked scene: its name, what it is that stands, where its foot is and how high its head is above it.
fn shoved_over(
    (name, what, foot, high): (&str, &str, DVec3, f64),
    into: &str,
    shove: DVec3,
    ropes: impl Fn(&str) -> bool,
) -> (f64, Sim, PathBuf) {
    let what = format!("{name} {what}");
    let (mut sim, path) = changed(name, into, |scene| {
        scene.joints.retain(|rope| ropes(&rope.name));
        let post = scene.objects.iter_mut().find(|object| object.name == what).unwrap();
        post.body.motion.angular = shove;
        post.body.motion.linear = shove.cross(DVec3::Y * high / 2.0);
    });
    let head = |sim: &Sim| {
        let all = &sim.frame().objects;
        let post = all.iter().find(|object| object.name.as_ref() == what).unwrap().value;
        post.position + post.rotation * (foot + DVec3::Y * high)
    };
    let before = head(&sim);
    run(&mut sim, 6 * SECOND);
    ((head(&sim) - before).length(), sim, path)
}

#[test]
fn a_post_stands_by_its_ropes_alone() {
    for (into, shove) in
        [("east", -DVec3::Z), ("west", DVec3::Z), ("north", DVec3::X), ("corner", DVec3::new(0.7, 0.0, 0.7))]
    {
        let shove = shove * 0.4;
        let (held, sim, path) = shoved(into, shove, |_| true);
        assert!(held < 0.1, "{into}: with its ropes the head is {held} m off");
        assert_eq!(joints(&sim).len(), 4, "{into}: no rope broke");
        goes_on_the_same(sim, &path, SECOND);
        let (loose, ..) = shoved(into, shove, |_| false);
        assert!(loose > 2.0, "{into}: without ropes it falls, but its head is only {loose} m off");
    }
    // Only the rope on the far side holds it back.
    let (one, ..) = shoved("one", -DVec3::Z * 0.4, |rope| rope != "held-post side/1");
    assert!(one > 2.0, "without the rope that it pulls on it falls, but its head is only {one} m off");
}

#[test]
fn the_ships_mast_stands_by_its_shrouds_and_stays() {
    let mast = ("ship-mast", "lower", DVec3::new(0.0, 1.4, 3.5), 20.0);
    for (into, shove) in [("ahead", -DVec3::X), ("astern", DVec3::X), ("abeam", DVec3::Z)] {
        let (held, sim, path) = shoved_over(mast, into, shove * 0.1, |_| true);
        assert!(held < 0.5, "{into}: with its ropes the head is {held} m off");
        assert_eq!(joints(&sim).len(), 17, "{into}: no rope broke");
        goes_on_the_same(sim, &path, SECOND / 2);
        let (loose, ..) = shoved_over(mast, into, shove * 0.1, |_| false);
        assert!(loose > 8.0, "{into}: without ropes it falls, but its head is only {loose} m off");
    }
}
