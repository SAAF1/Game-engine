//! The list of a model's pieces and of what holds them. Written before the code: the answers come from the plan.

use eng_assets::{AssetManifest, HeldBy, PieceList};
use eng_core::{DQuat, DVec3, Pose, Vec3};
use eng_physics::{HeightGround, Shape};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// `cap` hangs on nothing: whether all hangs together isn't asked here.
const GOOD: &str = r#"(
    pieces: [
        (name: "rib", of: "oak", grain: Some((0, 1, 0)), solid: [
            ((position: (0, 0.5, 0), rotation: (0, 0, 0, 1)), Box(half: (0.05, 0.5, 0.05))),
        ]),
        (name: "rock", of: "stone", solid: [((position: (0.55, 0.5, 0), rotation: (0, 0, 0, 1)), Sphere(radius: 0.5))]),
        (name: "plank/0", of: "pine", grain: Some((0.6, 0, -0.8)), solid: [
            ((position: (0, 0.9, 1), rotation: (0, 0.6, 0, 0.8)), Box(half: (0.1, 0.02, 1))),
            ((position: (0, 0.9, 3), rotation: (0, 0, 0, 1)), Capsule(half_height: 0.9, radius: 0.04)),
            ((position: (0, 1, 5), rotation: (0, 0, 0, 1)), Hull(points: [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 2)])),
        ]),
        (name: "cap", of: "elm", solid: [((position: (0, 2, 0), rotation: (0, 0, 0, 1)), Box(half: (0.3, 0.1, 0.3)))]),
    ],
    fastenings: [
        (a: "plank/0", b: "rib", by: "peg", at: (0, 0.9, 0.05), toward: (0, 0, -1), area: 0.002, pull: 400, slide: 900),
        (a: "rib", b: "plank/0", by: "peg", at: (0, 0.8, 0.05), toward: (0, 0, 1), area: 0.003, pull: 300, slide: 700),
        (a: "rock", b: "ground", by: "weight", at: (0.55, 0, 0), toward: (0, -1, 0), area: 0.01, pull: 0, slide: 0),
    ],
)"#;

fn good() -> PieceList {
    PieceList::read(GOOD).unwrap()
}

/// The good text with one change. What is changed has to be there exactly once.
fn changed(from: &str, to: &str) -> String {
    assert_eq!(GOOD.matches(from).count(), 1, "{from}");
    GOOD.replace(from, to)
}

/// The message has every one of `words`. Of words with `|` between them, one is enough.
fn says(error: &str, words: &str, fault: &str) {
    let message = error.to_lowercase().replace(',', "");
    for word in words.split_whitespace() {
        assert!(word.split('|').any(|word| message.contains(word)), "{fault}: nothing about {word} in: {error}");
    }
}

fn refused(from: &str, to: &str, words: &str) {
    match PieceList::read(&changed(from, to)) {
        Ok(_) => panic!("{to:?} instead of {from:?} was let through"),
        Err(error) => says(&error, words, to),
    }
}

#[test]
fn pieces_keep_their_order_and_fastenings_find_them_by_name() {
    let list = good();
    let names: Vec<_> = list.pieces.iter().map(|piece| piece.name.as_str()).collect();
    assert_eq!(names, ["rib", "rock", "plank/0", "cap"]);
    assert_eq!(["rib", "rock", "plank/0", "cap"].map(|name| list.number(name)), [Some(0), Some(1), Some(2), Some(3)]);
    assert_eq!(["ground", "plank", "Rib", ""].map(|name| list.number(name)), [None; 4]);
    let ends: Vec<_> = list.fastenings.iter().map(|f| (f.a, f.b)).collect();
    assert_eq!(ends, [(2, HeldBy::Piece(0)), (0, HeldBy::Piece(2)), (1, HeldBy::Ground)]);

    let [rib, rock, plank, _] = &list.pieces[..] else { panic!() };
    assert_eq!((rib.of.as_str(), rock.of.as_str(), plank.of.as_str()), ("oak", "stone", "pine"));
    assert_eq!((rib.grain, rock.grain, plank.grain), (Some(DVec3::Y), None, Some(DVec3::new(0.6, 0.0, -0.8))));
    let place = Pose { position: DVec3::new(0.55, 0.5, 0.0), rotation: DQuat::IDENTITY };
    assert_eq!(rock.solid, [(place, Shape::Sphere { radius: 0.5 })]);
    assert_eq!(plank.solid.len(), 3);
    assert_eq!(plank.solid[0].0.rotation, DQuat::from_xyzw(0.0, 0.6, 0.0, 0.8));
    assert_eq!(plank.solid[1].1, Shape::Capsule { half_height: 0.9, radius: 0.04 });
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z * 2.0];
    assert_eq!(plank.solid[2].1, Shape::Hull { points });

    let peg = &list.fastenings[0];
    assert_eq!((peg.by.as_str(), peg.at, peg.toward), ("peg", DVec3::new(0.0, 0.9, 0.05), DVec3::NEG_Z));
    assert_eq!((peg.area, peg.pull, peg.slide), (0.002, 400.0, 900.0));
    assert_eq!((list.fastenings[2].pull, list.fastenings[2].slide), (0.0, 0.0), "only lies there");
    list.check().unwrap();

    // The fastenings may come first in the file.
    let (pieces, fastenings) = GOOD[1..GOOD.len() - 1].split_once("    fastenings").unwrap();
    assert_eq!(PieceList::read(&format!("(fastenings{fastenings}{pieces})")).unwrap(), list);
}

#[test]
fn what_is_unknown_or_left_out_is_refused() {
    refused("fastenings: [", "ropes: [], fastenings: [", "ropes");
    refused("of: \"elm\"", "of: \"elm\", colour: 3", "colour");
    refused("slide: 0)", "slide: 0, count: 2)", "count");
    // Also inside a place and a shape.
    refused("(position: (0.55, 0.5, 0)", "(scale: 2, position: (0.55, 0.5, 0)", "scale");
    refused("radius: 0.5", "radius: 0.5, middle: (0, 1, 0)", "middle");
    refused("of: \"elm\", ", "", "of");
    refused("area: 0.01, ", "", "area");
    refused("pull: 0, ", "", "pull");
    refused(", slide: 0)", ")", "slide");
    for text in ["", "(pieces: [", "(pieces: [])", "(fastenings: [])"] {
        assert!(PieceList::read(text).is_err(), "{text}");
    }
}

#[test]
fn a_bad_piece_is_refused_by_name() {
    refused("name: \"cap\"", "name: \"rib\"", "rib twice|two|same|already|duplicate|both");
    refused("name: \"cap\"", "name: \"ground\"", "ground");
    refused("name: \"cap\"", "name: \"\"", "name");
    refused("of: \"elm\"", "of: \"\"", "cap of|material");
    for grain in ["(0, 2, 0)", "(0, 1.01, 0)", "(0, 0, 0)", "(0, NaN, 0)", "(0, inf, 0)"] {
        refused("Some((0, 1, 0))", &format!("Some({grain})"), "rib grain");
    }
    let rock = "((position: (0.55, 0.5, 0), rotation: (0, 0, 0, 1)), Sphere(radius: 0.5))";
    refused(rock, "", "rock solid");
    for place in ["(NaN, 0.5, 0)", "(0.55, inf, 0)", "(0.55, 0.5, 1e999)"] {
        refused("position: (0.55, 0.5, 0)", &format!("position: {place}"), "rock solid|position");
    }
    for turn in ["(0, 0, 0, 2)", "(0, 0, 0, 0)", "(0, 0, 0, NaN)"] {
        let to = format!("(0.55, 0.5, 0), rotation: {turn}");
        refused("(0.55, 0.5, 0), rotation: (0, 0, 0, 1)", &to, "rock solid|rotation");
    }
    for shape in [
        "FromModel",
        "Compound(parts: [((position: (0, 0, 0), rotation: (0, 0, 0, 1)), Sphere(radius: 0.5))])",
        "Mesh(vertices: [(0, 0, 0), (1, 0, 0), (0, 1, 0)], triangles: [(0, 1, 2)])",
    ] {
        refused("Sphere(radius: 0.5)", shape, "rock solid|shape|box");
    }
    for radius in ["0", "-0.5", "NaN", "inf", "1e39"] {
        refused("radius: 0.5", &format!("radius: {radius}"), "rock solid|radius|sphere");
        // Not only the first solid is looked at.
        refused("radius: 0.04", &format!("radius: {radius}"), "plank/0 solid|radius|capsule");
    }
    for half in ["(0.05, 0, 0.05)", "(0.05, 0.5, -0.05)", "(NaN, 0.5, 0.05)", "(0.05, inf, 0.05)"] {
        refused("half: (0.05, 0.5, 0.05)", &format!("half: {half}"), "rib solid|half|box");
    }
    for half in ["-0.9", "NaN", "inf"] {
        refused("half_height: 0.9", &format!("half_height: {half}"), "plank/0 solid|half|capsule");
    }
    // Nothing, too few, all in one plane, not a number.
    for points in [
        "",
        "(0, 0, 0), (1, 0, 0), (0, 1, 0)",
        "(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0)",
        "(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 2), (0, NaN, 0)",
    ] {
        let from = "(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 2)";
        refused(from, points, "plank/0 solid|hull|point");
    }
}

#[test]
fn a_bad_fastening_is_refused_by_its_pieces() {
    refused("a: \"rock\"", "a: \"rook\"", "rook");
    refused("b: \"rib\"", "b: \"mast\"", "mast");
    refused("a: \"rib\"", "a: \"ground\"", "ground plank/0");
    refused("b: \"rib\"", "b: \"plank/0\"", "plank/0 self|same|two|other");
    // The same place twice: the other way round, then with the ground, where -0 is 0.
    let twice = "same|twice|two|already|duplicate";
    refused("at: (0, 0.8, 0.05)", "at: (0, 0.9, 0.05)", &format!("rib plank/0 {twice}"));
    let more = "(a: \"rock\", b: \"ground\", by: \"rope\", at: (0.55, -0.0, 0), toward: (0, -1, 0), area: 1, pull: 5, \
                slide: 5), (a: \"rock\"";
    refused("(a: \"rock\"", more, &format!("rock ground {twice}"));
    for at in ["(NaN, 0, 0)", "(0.55, inf, 0)"] {
        refused("at: (0.55, 0, 0)", &format!("at: {at}"), "rock ground");
    }
    for toward in ["(0, -2, 0)", "(0, -1.01, 0)", "(0, 0, 0)", "(0, NaN, 0)", "(0, -inf, 0)"] {
        refused("toward: (0, -1, 0)", &format!("toward: {toward}"), "rock ground toward");
    }
    refused("area: 0.01", "area: 0", "rock ground area");
    for bad in ["-1", "NaN", "inf", "-inf", "1e999"] {
        for (from, field) in [("area: 0.01", "area"), ("pull: 0", "pull"), ("slide: 0", "slide")] {
            refused(from, &format!("{field}: {bad}"), &format!("rock ground {field}"));
        }
    }
}

#[test]
fn a_list_made_in_code_is_checked_too() {
    let refused = |change: fn(&mut PieceList), words: &str| {
        let mut list = good();
        change(&mut list);
        says(&list.check().unwrap_err(), words, words);
    };
    // Four pieces, so 4 is the first number that is nobody's.
    refused(|l| l.fastenings[2].a = 4, "4");
    refused(|l| l.fastenings[2].a = 99, "99");
    refused(|l| l.fastenings[2].b = HeldBy::Piece(4), "rock 4");
    refused(|l| l.fastenings[2].b = HeldBy::Piece(u32::MAX), "rock 4294967295");
    refused(|l| l.fastenings[2].b = HeldBy::Piece(1), "rock");
    refused(|l| l.fastenings[1].at = l.fastenings[0].at, "rib plank/0");
    refused(|l| l.fastenings[2].toward = DVec3::ZERO, "rock ground toward");
    refused(|l| l.fastenings[2].area = f64::NAN, "rock ground area");
    refused(|l| l.pieces[3].name = "rib".into(), "rib");
    refused(|l| l.pieces[3].name = "ground".into(), "ground");
    refused(|l| l.pieces[3].name.clear(), "name");
    refused(|l| l.pieces[3].of.clear(), "cap of|material");
    refused(|l| l.pieces[3].solid.clear(), "cap solid");
    refused(|l| l.pieces[3].grain = Some(DVec3::NAN), "cap grain");
    refused(|l| l.pieces[3].solid[0].0.rotation.w = f64::NAN, "cap solid|rotation");
    refused(|l| l.pieces[3].solid[0].1 = Shape::Box { half: Vec3::NAN }, "cap solid|half|box");
    refused(|l| l.pieces[3].solid[0].1 = Shape::Hull { points: vec![Vec3::ONE; 9] }, "cap solid|hull|point");
    let ground: fn(&mut PieceList) =
        |l| l.pieces[3].solid[0].1 = Shape::Ground(HeightGround::from_fn(8, 1.0, |_, _| 0.0));
    refused(ground, "cap solid|shape|box");
}

/// Half of the fastenings are between the same two pieces, so comparing each with each would take very long.
#[test]
fn as_many_pieces_as_there_are_numbers_and_not_one_more() {
    assert_eq!(PieceList::MOST, 65_536);
    let (mut pieces, mut fastenings) = (String::new(), String::new());
    for i in 0..PieceList::MOST {
        let solid = format!("((position:({i},0,0),rotation:(0,0,0,1)),Sphere(radius:0.5))");
        write!(pieces, "(name:\"s/{i}\",of:\"stone\",solid:[{solid}]),").unwrap();
        let (a, b) = if i % 2 == 0 { (0, 1) } else { (i, i - 1) };
        let rest = "by:\"mortar\",toward:(1,0,0),area:1,pull:1,slide:1";
        write!(fastenings, "(a:\"s/{a}\",b:\"s/{b}\",at:({i},0,0),{rest}),").unwrap();
    }
    let mut list = PieceList::read(&format!("(pieces:[{pieces}],fastenings:[{fastenings}])")).unwrap();
    assert_eq!((list.pieces.len(), list.fastenings.len()), (65_536, 65_536));
    assert_eq!(list.number("s/65535"), Some(65_535));
    assert_eq!((list.fastenings[65_535].a, list.fastenings[65_535].b), (65_535, HeldBy::Piece(65_534)));
    let mut more = list.pieces[0].clone();
    more.name = "one more".into();
    list.pieces.push(more);
    says(&list.check().unwrap_err(), "65536", "one more");
}

#[test]
fn a_file_that_cannot_be_used_is_named() {
    let path = std::env::temp_dir().join(format!("eng-assets-{}.pieces.ron", std::process::id()));
    let start = format!("{}: ", path.display());
    let gone = PieceList::load(&path).unwrap_err().to_string();
    assert!(gone.starts_with(&start), "{gone}");
    std::fs::write(&path, GOOD).unwrap();
    assert_eq!(PieceList::load(&path).unwrap(), good());
    std::fs::write(&path, changed("a: \"rock\"", "a: \"rook\"")).unwrap();
    let wrong = PieceList::load(&path).unwrap_err().to_string();
    assert!(wrong.starts_with(&start) && wrong.contains("rook"), "{wrong}");
    std::fs::remove_file(path).unwrap();
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// How far a point is outside a box. Below 0 inside, 0 on its surface.
fn outside((pose, shape): &(Pose, Shape), point: DVec3) -> f64 {
    let Shape::Box { half } = shape else { panic!("the bench is made of boxes") };
    (pose.point_to_local(point).abs() - half.as_dvec3()).max_element()
}

#[test]
fn the_bench_has_the_pieces_it_was_described_with() {
    let bench = PieceList::load(&root().join("scenarios/bench.pieces.ron")).unwrap();
    // Name, material, middle, size, volume, along which axis the grain runs.
    let expected = [
        ("foot/0", "stone", [-0.6, 0.15, 0.0], [0.4, 0.3, 0.4], 0.048, None),
        ("foot/1", "stone", [0.6, 0.15, 0.0], [0.4, 0.3, 0.4], 0.048, None),
        ("foot/2", "stone", [-0.6, 0.45, 0.0], [0.4, 0.3, 0.4], 0.048, None),
        ("foot/3", "stone", [0.6, 0.45, 0.0], [0.4, 0.3, 0.4], 0.048, None),
        ("seat/0", "pine", [0.0, 0.625, -0.1], [1.6, 0.05, 0.2], 0.016, Some(DVec3::X)),
        ("seat/1", "pine", [0.0, 0.625, 0.1], [1.6, 0.05, 0.2], 0.016, Some(DVec3::X)),
        ("batten", "oak", [0.0, 0.575, 0.0], [0.1, 0.05, 0.4], 0.002, Some(DVec3::Z)),
    ];
    assert_eq!(bench.pieces.len(), expected.len());
    for (piece, (name, of, middle, size, volume, grain)) in bench.pieces.iter().zip(expected) {
        assert_eq!((piece.name.as_str(), piece.of.as_str()), (name, of));
        assert!(root().join(format!("assets/materials/{of}.material.ron")).is_file(), "{of}");
        let [(pose, Shape::Box { half })] = &piece.solid[..] else { panic!("{name} isn't one box") };
        assert!(pose.position.distance(DVec3::from(middle)) < 1e-6, "{name}: {pose:?}");
        let half = half.as_dvec3();
        let turned = [DVec3::X * half.x, DVec3::Y * half.y, DVec3::Z * half.z].map(|v| (pose.rotation * v).abs());
        let found = 2.0 * (turned[0] + turned[1] + turned[2]);
        assert!(found.distance(DVec3::from(size)) < 1e-6, "{name}: {found}");
        assert!(near(8.0 * half.x * half.y * half.z, volume), "{name}");
        match (piece.grain, grain) {
            (None, None) => {}
            (Some(found), Some(axis)) => assert!(near(found.dot(axis).abs(), 1.0), "{name}: {found}"),
            (found, _) => panic!("{name}: grain {found:?}"),
        }
    }
}

#[test]
fn the_bench_is_held_as_reckoned_by_hand() {
    let bench = PieceList::load(&root().join("scenarios/bench.pieces.ron")).unwrap();
    let (up, down, back) = ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]);
    // From, to, middle of the face, direction, area, pull, slide. Mortar: 0.4 x 0.4 m at 0.1 and 0.2 MPa.
    // A plank covers 0.4 x 0.2 m of a stone and 0.1 x 0.2 m of the batten, where its two nails count together.
    let expected = [
        ("foot/0", "ground", [-0.6, 0.0, 0.0], down, 0.16, 16_000.0, 32_000.0),
        ("foot/1", "ground", [0.6, 0.0, 0.0], down, 0.16, 16_000.0, 32_000.0),
        ("foot/0", "foot/2", [-0.6, 0.3, 0.0], up, 0.16, 16_000.0, 32_000.0),
        ("foot/1", "foot/3", [0.6, 0.3, 0.0], up, 0.16, 16_000.0, 32_000.0),
        ("foot/2", "seat/0", [-0.6, 0.6, -0.1], up, 0.08, 0.0, 0.0),
        ("foot/2", "seat/1", [-0.6, 0.6, 0.1], up, 0.08, 0.0, 0.0),
        ("foot/3", "seat/0", [0.6, 0.6, -0.1], up, 0.08, 0.0, 0.0),
        ("foot/3", "seat/1", [0.6, 0.6, 0.1], up, 0.08, 0.0, 0.0),
        ("batten", "seat/0", [0.0, 0.6, -0.1], up, 0.02, 1_000.0, 1_600.0),
        ("batten", "seat/1", [0.0, 0.6, 0.1], up, 0.02, 1_000.0, 1_600.0),
        ("seat/0", "seat/1", [0.0, 0.625, 0.0], back, 0.08, 10.0, 10.0),
    ];
    // Each pair once and no more than these, so there are no others.
    assert_eq!(bench.fastenings.len(), expected.len());
    let name = |end: HeldBy| match end {
        HeldBy::Ground => "ground",
        HeldBy::Piece(number) => bench.pieces[number as usize].name.as_str(),
    };
    for (a, b, at, toward, area, pull, slide) in expected {
        let is = |x: &str, y: &str| (x, y) == (a, b) || (x, y) == (b, a);
        let found: Vec<_> = bench.fastenings.iter().filter(|f| is(name(HeldBy::Piece(f.a)), name(f.b))).collect();
        let [f] = found[..] else { panic!("{a} and {b}: {} fastenings", found.len()) };
        let from_a = if name(f.b) == b { f.toward } else { -f.toward };
        assert!(f.at.distance(DVec3::from(at)) < 1e-6, "{a} and {b}: {}", f.at);
        assert!(from_a.distance(DVec3::from(toward)) < 1e-6, "{a} and {b}: {}", f.toward);
        assert!(near(f.area, area) && near(f.pull, pull) && near(f.slide, slide), "{a} and {b}: {f:?}");
        // On the surface of both, and a step along `toward` leads out of the one and into the other.
        let step = f.toward * 0.001;
        let solid = &bench.pieces[f.a as usize].solid[0];
        assert!(near(outside(solid, f.at), 0.0) && outside(solid, f.at - step) < 0.0, "{a} and {b}: {f:?}");
        assert!(outside(solid, f.at + step) > 0.0, "{a} and {b}: {f:?}");
        if let HeldBy::Piece(other) = f.b {
            let solid = &bench.pieces[other as usize].solid[0];
            assert!(near(outside(solid, f.at), 0.0) && outside(solid, f.at + step) < 0.0, "{a} and {b}: {f:?}");
        } else {
            assert!(near(f.at.y, 0.0), "{a} stands on the ground: {f:?}");
        }
    }
}

#[test]
fn every_corner_gives_back_its_piece() {
    for number in 0..PieceList::MOST as u32 {
        let corner = PieceList::in_corner(number);
        assert!((0.0..1.0).contains(&corner));
        assert_eq!(PieceList::number_at(corner), number);
    }
    // As the cooker writes it, in `tools/cooker/src/draw.mjs`.
    assert_eq!(PieceList::in_corner(1), 40_503.5 / 65_536.0);
}

#[test]
fn a_model_of_pieces_is_as_solid_as_they_are() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("solid_as_pieces");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wall.pieces.ron"), folder.join("wall.pieces.ron"))
        .unwrap();
    let load = |pieces: &str, colliders: &str| {
        let text = format!(
            "(gltf_path: \"wall.glb\", {pieces} lods: [], colliders: {colliders}, center_of_mass: None, float: None, \
             interior_mask: None, sockets: [])"
        );
        std::fs::write(folder.join("wall.model.ron"), text).unwrap();
        AssetManifest::load(&folder.join("wall.model.ron"))
    };
    let named = "pieces: Some(\"wall.pieces.ron\"),";
    let solids: usize =
        PieceList::load(&folder.join("wall.pieces.ron")).unwrap().pieces.iter().map(|piece| piece.solid.len()).sum();
    let Some(Shape::Compound { parts }) = load(named, "None").unwrap().colliders else { panic!("no solids") };
    assert_eq!(parts.len(), solids);
    // What the manifest itself says goes first.
    let own = load(named, "Some(Sphere(radius: 1.0))").unwrap().colliders;
    assert!(matches!(own, Some(Shape::Sphere { .. })));
    assert!(load("", "None").unwrap().colliders.is_none());
    let gone = load("pieces: Some(\"gone.pieces.ron\"),", "None").unwrap_err();
    assert!(gone.path.ends_with("gone.pieces.ron"), "{gone}");
}
