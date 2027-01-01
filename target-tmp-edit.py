def edit(p, pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a)
        s=s.replace(a,b,1)
    open(p,'w').write(s)
edit('crates/eng-sim/src/snapping.rs',[
("""    fn is_long(&self) -> bool {""","""    pub fn is_long(&self) -> bool {"""),
])
edit('crates/eng-sim/src/sim/breaking.rs',[
("""        let bending = Bending { wide, thick, ..bends.bending };
""","""        let mut bending = Bending { wide, thick, ..bends.bending };
        if !stick.is_long() && material.fails != Fails::Tears {
            // It can't break in two, so nothing may get through it that way.
            bending.lever = 0.0;
        }
"""),
("""            (true, false) => vec![along],
        };
""","""            (true, false) => vec![along],
        };
        // Nothing breaks off that is next to nothing, so close to an end it breaks a little further in.
        let least = whole.least(unit);
        let (first, last) = (from + least, to - least);
        let mut fits: Vec<_> = places.iter().copied().filter(|place| (first..=last).contains(place)).collect();
        if fits.is_empty() && !places.is_empty() && first <= last {
            fits.push(along.clamp(first, last));
        }
"""),
("        for along in places {\n","        for along in fits {\n"),
])
p='crates/eng-sim/tests/marks.rs'
s=open(p).read()
s=s.replace("/// A scenario may hold it as text,","""/// What isn't long can't break in two yet, so a ball that isn't strong enough to get through it comes back.
#[test]
fn what_is_not_long_only_gets_marks() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/bench.pieces.ron");
    std::fs::copy(from, Path::new(env!("CARGO_TARGET_TMPDIR")).join("marks-bench.pieces.ron")).unwrap();
    let mut sim = sim("marks-bench", |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(MATERIALS.into());
        let mut it = Object { name: "it".into(), pieces: Some("marks-bench".into()), ..scene.objects[1].clone() };
        (it.body.kind, it.body.shape, it.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
        it.body.pose.position = DVec3::new(0.0, 0.0, 10.0);
        scene.objects.push(it);
    });
    for blow in 0..3 {
        let outcome = strike(&mut sim, DVec3::new(0.6, 0.15, 0.2), ball(60.0));
        assert!(!outcome.snaps && outcome.end != End::Through, "blow {blow}: {outcome:?}");
    }
    let foot = PieceName { made_in: it(), piece: 1, stretch: 0 };
    assert!(sim.breaks(it()).is_empty() && sim.scars(foot).len() == 1 && sim.holder_of(foot) == Some(it()));
}

/// Close to an end it breaks a little further in, and whatever breaks a board gets through.
#[test]
fn near_its_end_a_board_breaks_too() {
    for y in [0.01, 0.1, 1.9, 1.99] {
        let mut sim = fence(&format!("end-{y}"), 1, BodyKind::Static, 0.0);
        let outcome = strike(&mut sim, DVec3::new(0.0, y, 0.015), ball(300.0));
        assert!(outcome.snaps && outcome.end == End::Through, "{y}: {outcome:?}");
        let breaks = sim.breaks(it());
        assert!(!breaks.is_empty() && breaks.iter().all(|snapped| (snapped.along - y).abs() < 0.2), "{breaks:?}");
    }
}

/// A scenario may hold it as text,""",1)
open(p,'w').write(s)
