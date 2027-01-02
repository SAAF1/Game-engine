//! A shed that the cooker made out of pieces: untouched it stands, and with a corner post gone, what hung only on that lies
//! on the ground. Written before the shed. `tests/shed` is what `cook.mjs` writes from `tools/cooker/shed.build.json`:
//! `shed.pieces.ron`, `shed_door.pieces.ron` and `shed.scenario.ron`. Of names it needs the objects `shed` and `shed door`,
//! and that the four corner posts, and nothing else, have names that begin with `post`.

use eng_core::*;
use eng_physics::Shape;
use eng_sim::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const SECOND: usize = (1.0 / DT) as usize;
/// When the post lets go, s.
const CUT: f64 = 1.0;
/// Two that are so close touch, m. Physics lets them sink in by up to 2 cm, and holds them apart by less.
const TOUCH: f64 = 0.015;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/shed")
}

/// The cooked scene with these orders. Its models are left out, as they only change the picture.
fn scene(name: &str, events: Vec<Event>) -> (Sim, PathBuf) {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shed").join(name);
    std::fs::create_dir_all(&out).unwrap();
    let mut scene = Scenario::load(&folder().join("shed.scenario.ron")).unwrap();
    for object in &mut scene.objects {
        object.model = None;
        if let Some(pieces) = &object.pieces {
            let file = format!("{pieces}.pieces.ron");
            std::fs::copy(folder().join(&file), out.join(&file)).unwrap();
        }
    }
    scene.materials = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/materials"));
    scene.events = events;
    let path = out.join("scene.scenario.ron");
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    (Sim::load(&path).unwrap(), path)
}

/// A `.pieces.ron`, read by this test alone: each piece's name with the corners of its solids, and which two hold together.
struct List {
    pieces: Vec<(String, Vec<Vec<DVec3>>)>,
    holds: Vec<(String, String)>,
}

fn list(file: &str) -> List {
    let text = std::fs::read_to_string(folder().join(file)).unwrap();
    let mut list = List { pieces: vec![], holds: vec![] };
    for line in text.lines().map(str::trim) {
        let mut words = line.split('"').skip(1).step_by(2).map(str::to_owned);
        if line.starts_with("(name: ") {
            let (from, to) = (line.find("solid: ").unwrap() + 7, line.find(", grain: ").unwrap_or(line.len() - 2));
            let solids: Vec<(Pose, Shape)> = ron::from_str(&line[from..to]).unwrap();
            let solids =
                solids.iter().map(|(pose, shape)| corners(shape).iter().map(|at| pose.point_to_world(*at)).collect());
            list.pieces.push((words.next().unwrap(), solids.collect()));
        } else if line.starts_with("(a: ") {
            list.holds.push((words.next().unwrap(), words.next().unwrap()));
        }
    }
    assert!(!list.pieces.is_empty(), "no pieces in {file}");
    list
}

fn corners(shape: &Shape) -> Vec<DVec3> {
    match shape {
        Shape::Box { half } => {
            let sign = |corner: u32, axis: u32| if corner >> axis & 1 == 0 { -1.0 } else { 1.0 };
            let corner = |i| half.as_dvec3() * DVec3::new(sign(i, 0), sign(i, 1), sign(i, 2));
            (0..8).map(corner).collect()
        }
        Shape::Hull { points } => points.iter().map(|point| point.as_dvec3()).collect(),
        other => panic!("the cooker gives boxes and hulls, not {other:?}"),
    }
}

/// What hangs together once all that holds `gone` has let go: first what still hangs on to the ground, then each other group.
fn groups(list: &List, gone: Option<&str>) -> (BTreeSet<String>, BTreeSet<BTreeSet<String>>) {
    let mut beside: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (a, b) in &list.holds {
        if Some(&**a) != gone && Some(&**b) != gone {
            beside.entry(a).or_default().push(b);
            beside.entry(b).or_default().push(a);
        }
    }
    let walk = |from: &str| {
        let (mut found, mut next) = (BTreeSet::from([from.to_owned()]), vec![from.to_owned()]);
        while let Some(piece) = next.pop() {
            for other in beside.get(&*piece).into_iter().flatten() {
                // Two that both stand on the ground don't hang together by that. Only the walk that begins there passes it.
                if found.insert((*other).to_owned()) {
                    next.push((*other).to_owned());
                }
            }
        }
        found
    };
    let mut stays = walk("ground");
    stays.remove("ground");
    let loose = list.pieces.iter().filter(|(name, _)| !stays.contains(name)).map(|(name, _)| walk(name)).collect();
    (stays, loose)
}

fn posts(list: &List) -> Vec<String> {
    let posts: Vec<_> =
        list.pieces.iter().map(|(name, _)| name.clone()).filter(|name| name.starts_with("post")).collect();
    assert_eq!(posts.len(), 4, "the four corner posts: {posts:?}");
    posts
}

fn let_go(post: &str) -> Vec<Event> {
    vec![Event::LetGo { at: CUT, object: "shed".into(), pieces: vec![post.into()], between: vec![] }]
}

/// Which thing has each piece of the shed now.
fn holders(sim: &Sim, list: &List) -> BTreeMap<String, Name> {
    let made_in = Name::made("shed");
    let holder = |piece: u32| sim.holder_of(PieceName { made_in, piece, stretch: 0 });
    let all = list.pieces.iter().enumerate();
    all.map(|(i, (name, _))| (name.clone(), holder(i as u32).unwrap_or_else(|| panic!("`{name}` has gone")))).collect()
}

/// What came off is what the walk says, in the same groups.
fn came_loose(sim: &Sim, list: &List, post: &str) {
    let (stays, loose) = groups(list, Some(post));
    let mut things: BTreeMap<Name, BTreeSet<String>> = BTreeMap::new();
    for (piece, thing) in holders(sim, list) {
        things.entry(thing).or_default().insert(piece);
    }
    assert_eq!(things.remove(&Name::made("shed")).unwrap_or_default(), stays, "what stays without {post}");
    assert_eq!(things.into_values().collect::<BTreeSet<_>>(), loose, "what comes off with {post}");
}

/// A thing with its solids where they are now.
struct Thing {
    text: String,
    name: Name,
    fixed: bool,
    solids: Vec<Vec<DVec3>>,
}

/// The shed, all that came off it, and the door.
fn things(sim: &Sim, shed: &List, door: &List) -> Vec<Thing> {
    let whole = Name::made("shed");
    let mut pieces: BTreeMap<Name, Vec<&Vec<DVec3>>> = BTreeMap::new();
    let holders = holders(sim, shed);
    for (name, solids) in &shed.pieces {
        pieces.entry(holders[name]).or_default().extend(solids);
    }
    pieces.insert(Name::made("shed door"), door.pieces.iter().flat_map(|(_, solids)| solids).collect());
    let now = |(name, solids): (Name, Vec<&Vec<DVec3>>)| {
        let object = sim.frame().object(name).unwrap();
        let place = |solid: &Vec<DVec3>| solid.iter().map(|at| object.value.point_to_world(*at)).collect();
        Thing { text: object.name.clone(), name, fixed: name == whole, solids: solids.into_iter().map(place).collect() }
    };
    pieces.into_iter().map(now).collect()
}

/// Whether two solids without dents are at most [`TOUCH`] apart. It walks towards the nearest point of all that lies
/// between a corner of one and a corner of the other (Gilbert's way), until it is close enough or a plane parts them.
fn touch(one: &[DVec3], other: &[DVec3]) -> bool {
    let reach = |solid: &[DVec3]| {
        solid.iter().fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), at| (low.min(*at), high.max(*at)))
    };
    let ((low, high), (least, most)) = (reach(one), reach(other));
    if (low - most).max(least - high).max_element() > TOUCH {
        return false;
    }
    let furthest =
        |solid: &[DVec3], way: DVec3| solid.iter().copied().max_by(|a, b| a.dot(way).total_cmp(&b.dot(way))).unwrap();
    let mut at = one[0] - other[0];
    for _ in 0..100_000 {
        let long = at.length();
        if long <= TOUCH {
            return true;
        }
        let next = furthest(one, -at) - furthest(other, at);
        if next.dot(at) / long > TOUCH {
            return false;
        }
        let step = next - at;
        at += step * (-at.dot(step) / step.length_squared()).clamp(0.0, 1.0);
    }
    // Just at the limit.
    true
}

/// Everything rests on the ground, on what still stands, on something that does, or hangs on a joint to such a thing.
fn nothing_floats(sim: &Sim, shed: &List, door: &List, post: &str) {
    let all = things(sim, shed, door);
    let low = |thing: &Thing| thing.solids.iter().flatten().map(|at| at.y).fold(f64::INFINITY, f64::min);
    for thing in all.iter().filter(|thing| !thing.fixed) {
        assert!(low(thing) > -0.03, "without {post}, `{}` is {} m deep in the ground", thing.text, -low(thing));
    }
    let tied = |a: &Thing, b: &Thing| {
        sim.frame().joints.iter().any(|joint| {
            let ends = joint.ends.map(|(name, _)| name);
            ends == [a.name, b.name] || ends == [b.name, a.name]
        })
    };
    let meet = |a: &Thing, b: &Thing| a.solids.iter().any(|one| b.solids.iter().any(|other| touch(one, other)));
    let (mut rests, mut open): (Vec<_>, Vec<_>) = all.iter().partition(|thing| thing.fixed || low(thing) <= TOUCH);
    let mut next = 0;
    while next < rests.len() {
        let on = rests[next];
        let (more, left) = open.into_iter().partition(|thing| tied(thing, on) || meet(thing, on));
        rests.extend::<Vec<_>>(more);
        open = left;
        next += 1;
    }
    let float: Vec<_> = open.iter().map(|thing| format!("{}, {:.3} m high", thing.text, low(thing))).collect();
    assert!(float.is_empty(), "without {post} these float: {float:?}");
}

fn run(sim: &mut Sim, steps: usize) {
    for _ in 0..steps {
        sim.step().unwrap();
        let frame = sim.frame();
        assert!(
            frame.lost.is_empty() && frame.broken.is_empty(),
            "{} s: {:?} {:?}",
            frame.time,
            frame.lost,
            frame.broken
        );
    }
}

/// The furthest that a corner of each thing that is there in both went, m.
fn moved(before: &[Thing], after: &[Thing]) -> Vec<(String, f64)> {
    let of = |thing: &Thing| {
        let was = before.iter().find(|was| was.name == thing.name)?;
        let pairs = was.solids.iter().flatten().zip(thing.solids.iter().flatten());
        Some((thing.text.clone(), pairs.map(|(a, b)| a.distance(*b)).fold(0.0, f64::max)))
    };
    after.iter().filter_map(of).collect()
}

/// Every place and turn, each joint and every blow, to the last bit. Without `news`, as in `moving.rs`.
fn seen(sim: &Sim) -> String {
    format!("{:?}", Frame { news: Default::default(), ..sim.frame().clone() })
}

/// The corner that takes the most along.
fn worst(list: &List) -> String {
    let falls = |post: &String| groups(list, Some(post)).1.iter().map(BTreeSet::len).sum::<usize>();
    posts(list).into_iter().max_by_key(falls).unwrap()
}

#[test]
fn two_solids_touch_up_to_a_centimetre_and_not_at_three() {
    let solid = |at: DVec3, turn: DQuat, half: Vec3| -> Vec<DVec3> {
        corners(&Shape::Box { half }).iter().map(|corner| at + turn * *corner).collect()
    };
    let board = solid(DVec3::ZERO, DQuat::IDENTITY, Vec3::new(1.0, 0.0125, 0.1));
    let turn = DQuat::from_rotation_z(0.7) * DQuat::from_rotation_y(0.4);
    let other = solid(DVec3::ZERO, turn, Vec3::new(0.05, 0.9, 0.05));
    let low = other.iter().map(|at| at.y).fold(f64::INFINITY, f64::min);
    // Its lowest corner so far above the board, and then in it.
    for (gap, touches) in [(0.01, true), (0.03, false), (0.2, false), (-0.1, true)] {
        let above: Vec<_> = other.iter().map(|at| *at + DVec3::Y * (0.0125 + gap - low)).collect();
        let corner = above.iter().copied().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        let above: Vec<_> = above.iter().map(|at| *at - DVec3::new(corner.x, 0.0, corner.z)).collect();
        assert_eq!((touch(&board, &above), touch(&above, &board)), (touches, touches), "{gap} m apart");
    }
}

#[test]
fn every_piece_hangs_on_to_the_ground_and_a_corner_bears_something() {
    let list = list("shed.pieces.ron");
    let (stays, loose) = groups(&list, None);
    assert!(loose.is_empty(), "held by nothing from the start: {loose:?}");
    assert_eq!(stays.len(), list.pieces.len());
    // Or there is nothing to see when a corner goes. A piece that two others hold stays: what comes off is what has lost
    // every way to the ground, however weak. Whether the rest is strong enough isn't asked yet.
    let worst = worst(&list);
    let (stays, loose) = groups(&list, Some(&worst));
    let falls: Vec<_> = loose.into_iter().flatten().filter(|piece| *piece != worst).collect();
    assert!(falls.len() >= 3, "only {falls:?} hang on {worst} alone: no corner takes three pieces along");
    assert!(stays.len() * 2 > list.pieces.len(), "without {worst} only {stays:?} stay");
}

#[test]
fn untouched_it_stands_still() {
    let (shed, door) = (list("shed.pieces.ron"), list("shed_door.pieces.ron"));
    let (mut sim, _) = scene("untouched", vec![]);
    let (before, objects, joints) = (things(&sim, &shed, &door), sim.frame().objects.len(), sim.frame().joints.len());
    assert!(joints >= 2, "the door hangs on {joints} hinges");
    for second in 1..=10 {
        run(&mut sim, SECOND);
        let after = things(&sim, &shed, &door);
        assert_eq!(
            (after.len(), sim.frame().objects.len(), sim.frame().gone.len()),
            (2, objects, 0),
            "nothing came off"
        );
        assert_eq!(sim.frame().joints.len(), joints);
        for (name, far) in moved(&before, &after) {
            assert!(far < 0.01, "after {second} s `{name}` has moved by {far} m");
        }
        for hinge in &sim.frame().strained {
            assert!(hinge.open.to_degrees().abs() < 0.5, "the door is {} degrees open", hinge.open.to_degrees());
        }
    }
}

#[test]
fn without_a_corner_what_hung_on_it_comes_to_lie_and_nothing_floats() {
    let (shed, door) = (list("shed.pieces.ron"), list("shed_door.pieces.ron"));
    for (number, post) in posts(&shed).iter().enumerate() {
        let (mut sim, _) = scene(&format!("corner {number}"), let_go(post));
        let joints = sim.frame().joints.len();
        run(&mut sim, (CUT / DT) as usize - 1);
        assert!(holders(&sim, &shed).values().all(|thing| *thing == Name::made("shed")), "all is whole until then");
        run(&mut sim, 10);
        came_loose(&sim, &shed, post);
        run(&mut sim, 10 * SECOND);
        let then = things(&sim, &shed, &door);
        run(&mut sim, SECOND);
        // Nothing else has come off since, and the door still hangs on its hinges.
        came_loose(&sim, &shed, post);
        assert_eq!(sim.frame().joints.len(), joints);
        let now = things(&sim, &shed, &door);
        for (name, far) in moved(&then, &now) {
            assert!(far < 0.01, "without {post}, `{name}` still moves: {far} m in a second");
        }
        nothing_floats(&sim, &shed, &door, post);
        assert_eq!(sim.frame().object(Name::made("shed")).unwrap().value, Pose::IDENTITY, "what stays stays in place");
    }
}

#[test]
fn what_hung_on_the_corner_has_come_down() {
    let (shed, door) = (list("shed.pieces.ron"), list("shed_door.pieces.ron"));
    let post = worst(&shed);
    let (mut sim, _) = scene("down", let_go(&post));
    let heights = |sim: &Sim| -> BTreeMap<String, f64> {
        let holders = holders(sim, &shed);
        let high = |(name, solids): &(String, Vec<Vec<DVec3>>)| {
            let pose = sim.frame().object(holders[name]).unwrap().value;
            let all: Vec<_> = solids.iter().flatten().map(|at| pose.point_to_world(*at).y).collect();
            (name.clone(), all.iter().sum::<f64>() / all.len() as f64)
        };
        shed.pieces.iter().map(high).collect()
    };
    let before = heights(&sim);
    run(&mut sim, 11 * SECOND);
    let after = heights(&sim);
    nothing_floats(&sim, &shed, &door, &post);
    // No more is asked: a wall that ends 5 cm above the ground drops by that much and may well stay upright.
    let fell =
        before.iter().filter(|(name, _)| **name != post).map(|(name, high)| high - after[name]).fold(0.0, f64::max);
    assert!(fell > 0.02, "without {post} nothing but the post comes down, at most by {fell} m");
}

#[test]
fn saved_while_it_falls_it_ends_the_same() {
    let shed = list("shed.pieces.ron");
    let post = worst(&shed);
    let (mut live, path) = scene("saved", let_go(&post));
    run(&mut live, (CUT / DT) as usize + SECOND / 4);
    came_loose(&live, &shed, &post);
    let Resumed { sim: mut saved, exact } = Sim::resume(&path, &live.save().unwrap()).unwrap();
    assert!(exact);
    for step in 1..=6 * SECOND {
        live.step().unwrap();
        saved.step().unwrap();
        let (one, other) = (seen(&live), seen(&saved));
        if let Some(at) = one.bytes().zip(other.bytes()).position(|(a, b)| a != b) {
            let around = |text: &str| text[at.saturating_sub(150)..text.len().min(at + 80)].to_owned();
            panic!("{step} steps after saving:\n{}\n{}", around(&one), around(&other));
        }
    }
    assert!(live.physics().save().unwrap() == saved.physics().save().unwrap(), "the physics saves the same");
    assert_eq!(holders(&live, &shed), holders(&saved, &shed));
}
