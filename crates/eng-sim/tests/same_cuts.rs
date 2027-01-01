//! What a right cut gives, worked out here the slow, plain way and compared exactly. Written before cutting is made
//! cheaper, so that it ends as before: the same pieces, numbers, names, order and saves.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");
const COLUMNS: usize = 40;
const ROWS: usize = 30;
/// How many come off in one step at most.
const LOOSE: usize = 256;
const KINDS: [BodyKind; 2] = [BodyKind::Static, BodyKind::Dynamic];

fn name(column: usize, row: usize) -> String {
    format!("s/{column}/{row}")
}

fn number(column: usize, row: usize) -> usize {
    row * COLUMNS + column
}

/// The wall as the test knows it, and what has happened to it.
struct Model {
    kind: BodyKind,
    /// What each fastening holds: a piece to another, or to the ground.
    holds: Vec<(usize, Option<usize>)>,
    /// The fastenings that have let go.
    lost: BTreeSet<usize>,
    /// Of each piece, the numbers of its solids.
    solids: Vec<Vec<u32>>,
    /// Of each piece, kg and the middle of its weight.
    weights: Vec<(f64, DVec3)>,
    /// The pieces of each thing, in order.
    things: BTreeMap<String, Vec<usize>>,
    next: u32,
    /// The things that something has come off.
    changed: BTreeSet<String>,
}

/// What one cut does.
struct Cut {
    of: String,
    stays: Vec<usize>,
    /// Each with its name, in the order in which they come.
    loose: Vec<(String, Vec<usize>)>,
}

impl Model {
    fn mass_and_center(&self, pieces: &[usize]) -> (f64, DVec3) {
        let (mut mass, mut sum) = (0.0, DVec3::ZERO);
        for piece in pieces {
            let (m, center) = self.weights[*piece];
            mass += m;
            sum += center * m;
        }
        (mass, sum / mass)
    }

    fn holder(&self, piece: usize) -> String {
        self.things.iter().find(|(_, pieces)| pieces.contains(&piece)).unwrap().0.clone()
    }

    /// What hangs together: every piece takes the lowest number it is fastened to, until none changes.
    fn groups(&self, pieces: &[usize]) -> Vec<Vec<usize>> {
        let mut label: BTreeMap<usize, usize> = pieces.iter().map(|piece| (*piece, *piece)).collect();
        let mut changed = true;
        while changed {
            changed = false;
            for (number, (a, b)) in self.holds.iter().enumerate() {
                let Some(b) = b else { continue };
                let (Some(&x), Some(&y)) = (label.get(a), label.get(b)) else { continue };
                if x != y && !self.lost.contains(&number) {
                    label.insert(*a, x.min(y));
                    label.insert(*b, x.min(y));
                    changed = true;
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        label.into_iter().for_each(|(piece, lowest)| groups.entry(lowest).or_default().push(piece));
        groups.into_values().collect()
    }

    /// Lets go, all of one thing.
    fn cut(&mut self, pieces: &[usize], between: &[(usize, Option<usize>)]) -> Cut {
        let of = self.holder(pieces.first().copied().unwrap_or_else(|| between[0].0));
        for (number, (a, b)) in self.holds.iter().enumerate() {
            let one = pieces.contains(a) || b.is_some_and(|b| pieces.contains(&b));
            let pair = between.iter().any(|(x, y)| (*a, *b) == (*x, *y) || (Some(*a), *b) == (*y, Some(*x)));
            if one || pair {
                self.lost.insert(number);
            }
        }
        let mut loose = self.groups(&self.things[&of]);
        // Only the wall itself can hang on the ground.
        let stays = if of == "it" && self.kind == BodyKind::Static {
            let grounded: BTreeSet<usize> = self
                .holds
                .iter()
                .enumerate()
                .filter(|(number, (_, b))| b.is_none() && !self.lost.contains(number))
                .map(|(_, (a, _))| *a)
                .collect();
            let (on, off): (Vec<_>, Vec<_>) =
                loose.into_iter().partition(|group| group.iter().any(|piece| grounded.contains(piece)));
            let mut on = on.concat();
            on.sort_unstable();
            loose = off;
            on
        } else {
            let mut heaviest = (0, 0.0);
            for (place, group) in loose.iter().enumerate() {
                let (mass, _) = self.mass_and_center(group);
                // As heavy but for the last digits is as heavy.
                if mass > heaviest.1 * (1.0 + 1e-9) {
                    heaviest = (place, mass);
                }
            }
            loose.remove(heaviest.0)
        };
        let mut named = Vec::new();
        for group in loose {
            let name = format!("it {}", self.next);
            self.next += 1;
            self.things.insert(name.clone(), group.clone());
            named.push((name, group));
        }
        if !named.is_empty() {
            self.changed.insert(of.clone());
        }
        if stays.is_empty() {
            self.things.remove(&of);
        } else {
            self.things.insert(of.clone(), stays.clone());
        }
        Cut { of, stays, loose: named }
    }
}

/// How a thing is made now.
fn now(sim: &Sim, name: &str) -> Object {
    let born = sim.frame().there().iter().find(|born| born.text() == name);
    let made = || sim.scenario().objects.iter().find(|object| object.name == name).unwrap().clone();
    born.map_or_else(made, |born| {
        let Thing::Object(object) = &born.what else { panic!("{born:?}") };
        (**object).clone()
    })
}

/// The names of what came in the last step, in order.
fn came(sim: &Sim) -> Vec<String> {
    let Since::Changes(changes) = sim.frame().since(Some(sim.frame().step - 1)) else { panic!("no news") };
    let born = changes.into_iter().filter_map(|change| if let Change::Came(born) = change { Some(born) } else { None });
    born.map(|born| born.text().to_string()).collect()
}

fn parts(object: &Object) -> &Parts {
    let Shape::Parts(parts) = &object.body.shape else { panic!("`{}` has no parts", object.name) };
    parts
}

/// A thing has just these pieces, and weighs what they do.
fn check(sim: &Sim, model: &Model, name: &str, pieces: &[usize]) {
    let object = now(sim, name);
    let solids: Vec<u32> = pieces.iter().flat_map(|piece| model.solids[*piece].clone()).collect();
    assert_eq!(parts(&object).numbers().collect::<Vec<_>>(), solids, "the pieces of `{name}`");
    let (mass, mut center) = model.mass_and_center(pieces);
    // Of what moves and has had something come off it, the thing says the middle as physics has it, which is in `f32`.
    // So a body of its own, given the plain middle, says what that is.
    if object.body.kind == BodyKind::Dynamic && model.changed.contains(name) {
        let mut world = World::new();
        let id = world.add_body(&object.body).unwrap();
        let shape = NewShape { shape: object.body.shape.clone(), mass, center_of_mass: Some(center) };
        center = world.change_body(id, &shape, &[]).unwrap().center_of_mass;
    }
    assert_eq!((object.body.mass, object.body.center_of_mass), (mass, Some(center)), "the weight of `{name}`");
}

fn check_all(sim: &Sim, model: &Model) {
    // Also what is gone keeps its place in the list.
    let there = names(sim).into_iter().enumerate().filter(|(place, _)| sim.is_there(*place)).map(|(_, name)| name);
    let there: BTreeSet<&str> = there.filter(|name| *name == "it" || name.starts_with("it ")).collect();
    assert_eq!(there, model.things.keys().map(|name| &**name).collect(), "the things there are");
    model.things.iter().for_each(|(name, pieces)| check(sim, model, name, pieces));
}

fn let_go(sim: &Sim, of: &str, pieces: &[usize], between: &[(usize, Option<usize>)]) -> Event {
    let named = |piece: usize| name(piece % COLUMNS, piece / COLUMNS);
    let pieces = pieces.iter().map(|piece| named(*piece)).collect();
    let between = between.iter().map(|(a, b)| (named(*a), b.map_or("ground".into(), named))).collect();
    Event::LetGo { at: sim.time(), object: of.into(), pieces, between }
}

/// Cuts both, steps until nothing waits, and compares what came at each step.
fn cut(sim: &mut Sim, model: &mut Model, pieces: &[usize], between: &[(usize, Option<usize>)]) -> Cut {
    let done = model.cut(pieces, between);
    assert_eq!(order(sim, vec![let_go(sim, &done.of, pieces, between)]), [Answer::Done]);
    let expected: Vec<&str> = done.loose.iter().map(|(name, _)| &**name).collect();
    let mut steps_of = expected.chunks(LOOSE);
    assert_eq!(came(sim), steps_of.next().unwrap_or_default(), "what came of `{}`", done.of);
    for chunk in steps_of {
        assert!(!sim.waiting().is_empty());
        sim.step().unwrap();
        assert_eq!(came(sim), chunk, "what came later of `{}`", done.of);
    }
    assert!(sim.waiting().is_empty());
    check_all(sim, model);
    done
}

/// Writes a wall of stones, each held by those beside, above and below it, and the lowest by the ground. Unless `plain`,
/// they differ in size and in what they are made of, so that sums aren't round, and some are of two solids.
fn write_list(path: &Path, plain: bool) -> Vec<(usize, Option<usize>)> {
    let mut text = String::from("(pieces: [\n");
    let mut holds = Vec::new();
    for i in 0..COLUMNS * ROWS {
        let (column, row) = (i % COLUMNS, i / COLUMNS);
        let (x, y) = (column as f64 * 0.5, row as f64 * 0.5 + 0.25);
        let odd = if plain { 0.0 } else { (i * 37 % 101) as f64 * 3e-4 };
        let of = if !plain && i * 7 % 11 < 3 { "oak" } else { "stone" };
        let solid = |x: f64, y: f64, wide: f64, high: f64| {
            format!("((position: ({x}, {y}, 0), rotation: (0, 0, 0, 1)), Box(half: ({wide}, {high}, 0.25)))")
        };
        let solids = if !plain && i % 9 == 4 {
            let half = 0.125 - odd / 4.0;
            format!("{}, {}", solid(x - 0.125, y, half, 0.25 - odd), solid(x + 0.125, y, half, 0.2 - odd))
        } else {
            solid(x, y, 0.25 - odd, 0.25 - odd / 2.0)
        };
        writeln!(text, "(name: {:?}, of: {of:?}, solid: [{solids}]),", name(column, row)).unwrap();
    }
    text += "], fastenings: [\n";
    for i in 0..COLUMNS * ROWS {
        let (column, row) = (i % COLUMNS, i / COLUMNS);
        let (x, y) = (column as f64 * 0.5, row as f64 * 0.5 + 0.25);
        let mut hold = |other: Option<usize>, x: f64, y: f64, toward: &str| {
            let b = other.map_or("ground".into(), |b| name(b % COLUMNS, b / COLUMNS));
            let bears = "area: 0.25, pull: 25000, slide: 50000";
            let (a, at) = (name(column, row), format!("({x}, {y}, 0)"));
            writeln!(text, "(a: {a:?}, b: {b:?}, by: \"lime\", at: {at}, toward: {toward}, {bears}),").unwrap();
            holds.push((i, other));
        };
        hold(i.checked_sub(COLUMNS), x, y - 0.25, "(0, -1, 0)");
        if column > 0 {
            hold(Some(i - 1), x - 0.25, y, "(-1, 0, 0)");
        }
    }
    std::fs::write(path, text + "])").unwrap();
    holds
}

/// A field with `it`, made of the wall. One that is loose is high up, where it falls on nothing. Each test has a name of
/// its own.
fn built(test: &str, kind: BodyKind, plain: bool) -> (Sim, PathBuf, Model) {
    let list = format!("same-cuts-{test}-{kind:?}");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    let holds = write_list(&path, plain);
    let (sim, scene) = sim_at(&list, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(MATERIALS.into());
        let mut object = Object { name: "it".into(), pieces: Some(list.clone()), ..scene.objects[1].clone() };
        (object.body.kind, object.body.shape, object.body.mass) = (kind, Shape::FromModel, 0.0);
        let high = if kind == BodyKind::Dynamic { 500.0 } else { 0.0 };
        object.body.pose.position = DVec3::new(0.0, high, 10.0);
        scene.objects.push(object);
    });

    // What each piece weighs, from its solids and what it is made of.
    let read = eng_assets::PieceList::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let density = |of: &str| -> f64 {
        let text = std::fs::read_to_string(format!("{MATERIALS}/{of}.material.ron")).unwrap();
        text.split("density:").nth(1).unwrap().split(',').next().unwrap().trim().parse().unwrap()
    };
    let densities: BTreeMap<&str, f64> = ["oak", "stone"].into_iter().map(|of| (of, density(of))).collect();
    let whole = now(&sim, "it");
    let all = parts(&whole);
    let (mut solids, mut weights, mut next) = (Vec::new(), Vec::new(), 0);
    for piece in &read.pieces {
        let own: Vec<u32> = (next..next + piece.solid.len() as u32).collect();
        next += piece.solid.len() as u32;
        let (mut mass, mut sum) = (0.0, DVec3::ZERO);
        for solid in &own {
            let one = all.volume(*solid) * densities[piece.of.as_str()];
            mass += one;
            sum += all.center(*solid) * one;
        }
        weights.push((mass, sum / mass));
        solids.push(own);
    }
    let things = BTreeMap::from([("it".to_string(), (0..COLUMNS * ROWS).collect())]);
    let model =
        Model { kind, holds, lost: BTreeSet::new(), solids, weights, things, next: 0, changed: BTreeSet::new() };
    check_all(&sim, &model);
    (sim, scene, model)
}

/// Between each of these columns of a row and the row below it.
fn level(columns: std::ops::Range<usize>, row: usize) -> Vec<(usize, Option<usize>)> {
    columns.map(|column| (number(column, row), Some(number(column, row - 1)))).collect()
}

/// Between each of these rows of a column and the column before it.
fn upright(column: usize, rows: std::ops::Range<usize>) -> Vec<(usize, Option<usize>)> {
    rows.map(|row| (number(column, row), Some(number(column - 1, row)))).collect()
}

/// The stones around the nine from this one up and to the right.
fn around(column: usize, row: usize) -> Vec<usize> {
    let ring = (0..5).flat_map(|y| (0..5).map(move |x| (x, y)));
    let ring = ring.filter(|(x, y)| [0, 4].contains(x) || [0, 4].contains(y));
    ring.map(|(x, y)| number(column + x - 1, row + y - 1)).collect()
}

#[test]
fn every_cut_of_many_leaves_what_hangs_together() {
    for kind in KINDS {
        let (mut sim, _, mut model) = built("many", kind, false);
        let (sim, model) = (&mut sim, &mut model);
        // One at a time, from the middle, the foot and the top.
        cut(sim, model, &[number(10, 15)], &[]);
        cut(sim, model, &[number(0, 0)], &[]);
        cut(sim, model, &[number(39, 29)], &[]);
        // Several at once, which leaves nine in the middle of them as one thing.
        cut(sim, model, &around(5, 20), &[]);
        let nine = model.holder(number(6, 21));
        assert_eq!(model.things[&nine].len(), 9);
        // A corner, by what is between its stones and the others.
        let corner = [level(30..39, 24), upright(30, 24..30)].concat();
        cut(sim, model, &[], &corner);
        // Through the middle, into two big halves.
        let halves = cut(sim, model, &[], &level(0..COLUMNS, 14));
        let (_, top) = halves.loose.iter().max_by_key(|(_, pieces)| pieces.len()).unwrap();
        assert!(halves.stays.len() > 400 && top.len() > 400, "{} and {}", halves.stays.len(), top.len());
        // What came off, again and again.
        cut(sim, model, &[number(6, 21)], &[]);
        cut(sim, model, &[number(7, 21), number(7, 22)], &[]);
        cut(sim, model, &[], &upright(20, 14..ROWS));
        cut(sim, model, &[number(33, 27)], &[]);
        // What has been cut many times already.
        for i in 0..12 {
            cut(sim, model, &[number(2 + i * 3, 3 + i % 7), number(3 + i * 3, 11)], &[]);
        }
        cut(sim, model, &[], &upright(23, 0..14));
        cut(sim, model, &[], &level(0..23, 7));
        // All that holds a stone at the foot but the ground, and then, of what stands on it, the ground.
        cut(sim, model, &[], &[(number(1, 0), Some(number(1, 1))), (number(1, 0), Some(number(2, 0)))]);
        if kind == BodyKind::Static {
            cut(sim, model, &[], &[(number(1, 0), None)]);
        }
        // All of the foot: nothing that is `Static` stays.
        // Of what is loose, its own lowest row.
        let lowest = model.things["it"][0] / COLUMNS;
        let foot: Vec<usize> = model.things["it"].iter().copied().filter(|piece| *piece / COLUMNS == lowest).collect();
        cut(sim, model, &foot, &[]);
        assert_eq!(model.things.contains_key("it"), kind == BodyKind::Dynamic);
    }
}

#[test]
fn of_two_halves_as_heavy_the_one_with_the_lowest_piece_stays() {
    let (mut sim, _, mut model) = built("halves", BodyKind::Dynamic, true);
    let halves = cut(&mut sim, &mut model, &[], &upright(20, 0..ROWS));
    assert_eq!((halves.stays.len(), halves.stays[0], halves.loose[0].1[0]), (600, 0, 20));
    let quarters = cut(&mut sim, &mut model, &[], &level(20..COLUMNS, 15));
    assert_eq!((quarters.of.as_str(), quarters.stays[0], quarters.loose[0].1.len()), ("it 0", 20, 300));
}

#[test]
fn more_than_come_off_in_one_step_end_the_same() {
    for kind in KINDS {
        let (mut sim, _, mut model) = built("crumbs", kind, false);
        let crumbs: Vec<usize> = (number(0, 15)..number(0, 30)).collect();
        let done = model.cut(&crumbs, &[]);
        assert!(done.loose.len() > 2 * LOOSE);
        let event = let_go(&sim, "it", &crumbs, &[]);
        assert_eq!(order(&mut sim, vec![event]), [Answer::Done]);
        for (step, chunk) in done.loose.chunks(LOOSE).enumerate() {
            if step > 0 {
                sim.step().unwrap();
            }
            assert_eq!(came(&sim), chunk.iter().map(|(name, _)| &**name).collect::<Vec<_>>());
            // The others stay in it until their turn.
            let later = done.loose.iter().skip((step + 1) * LOOSE).flat_map(|(_, pieces)| pieces);
            let mut left: Vec<usize> = done.stays.iter().chain(later).copied().collect();
            left.sort_unstable();
            check(&sim, &model, "it", &left);
        }
        assert!(sim.waiting().is_empty());
        check_all(&sim, &model);
    }
}

/// Some cuts, and then very many loose stones of which the last still wait.
fn broken(test: &str, kind: BodyKind) -> (Sim, PathBuf, Model) {
    let (mut sim, path, mut model) = built(test, kind, false);
    cut(&mut sim, &mut model, &around(5, 5), &[]);
    cut(&mut sim, &mut model, &[], &upright(20, 0..ROWS));
    let crumbs: Vec<usize> = (15..ROWS).flat_map(|row| (0..20).map(move |column| number(column, row))).collect();
    let of = model.cut(&crumbs, &[]).of;
    let event = let_go(&sim, &of, &crumbs, &[]);
    order(&mut sim, vec![event]);
    assert!(!sim.waiting().is_empty());
    (sim, path, model)
}

/// Thirty steps with more cuts, and the save after them.
fn go_on(sim: &mut Sim, mut model: Model) -> String {
    for step in 0..30 {
        let events = match step {
            // While the others still wait, of something that doesn't: the nine that came off first.
            0 => vec![let_go(sim, &model.cut(&[number(7, 7)], &[]).of, &[number(7, 7)], &[])],
            8 => {
                let pairs = level(0..20, 9);
                vec![let_go(sim, &model.cut(&[], &pairs).of, &[], &pairs)]
            }
            // Of what came off.
            16 => vec![let_go(sim, &model.cut(&[number(6, 6)], &[]).of, &[number(6, 6)], &[])],
            _ => vec![],
        };
        order(sim, events);
    }
    assert!(sim.waiting().is_empty());
    check_all(sim, &model);
    sim.save().unwrap()
}

/// A save without its first line, which sums up the rest, and without the middles of weight that objects say. Of what
/// moves and was cut before a save, the loaded run says that as the pieces give it, and the other run as physics has it.
fn without_middles(save: &str) -> String {
    let (_, rest) = save.split_once('\n').unwrap();
    let mut each = rest.split("center_of_mass: Some((");
    let first = each.next().unwrap().to_string();
    each.fold(first, |text, part| text + "center_of_mass: " + part.split_once("))").unwrap().1)
}

#[test]
fn a_save_after_cuts_goes_on_the_same() {
    for kind in KINDS {
        let (mut sim, path, model) = broken("saved", kind);
        let mut resumed = Sim::resume(&path, &sim.save().unwrap()).unwrap();
        assert!(resumed.exact);
        let copy = Model {
            holds: model.holds.clone(),
            lost: model.lost.clone(),
            solids: model.solids.clone(),
            weights: model.weights.clone(),
            things: model.things.clone(),
            // After a load, a thing says the middle as its pieces give it, until something comes off it again.
            changed: BTreeSet::new(),
            ..model
        };
        let mut ends = [go_on(&mut sim, model), go_on(&mut resumed.sim, copy)];
        if kind == BodyKind::Dynamic {
            ends = ends.map(|save| without_middles(&save));
        }
        assert!(ends[0] == ends[1], "{kind:?} went on another way");
    }
}

#[test]
fn the_same_cuts_give_the_same_save() {
    for kind in KINDS {
        let [first, second] = [(), ()].map(|()| {
            let (mut sim, _, model) = broken("twice", kind);
            go_on(&mut sim, model)
        });
        assert!(first == second, "{kind:?} ended another way");
    }
}
