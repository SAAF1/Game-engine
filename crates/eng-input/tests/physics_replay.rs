use eng_core::{DT, DVec3, Motion, Pose, Vec3};
use eng_input::{Action, Command, DEFAULT_DT, Look, PlayerId, Recording};
use eng_physics::{
    BodyDesc, BodyKind, CharacterDesc, CharacterId, CharacterInput, CharacterState, LadderDesc, Layer, PhysicsApi,
    Shape, World,
};
use std::collections::BTreeMap;

const WALK_SPEED: f64 = 4.0;
const STEPS: u64 = 600; // 10 seconds at 60 Hz

fn make_world() -> (World, [CharacterId; 2]) {
    let mut world = World::new();
    let floor = BodyDesc {
        kind: BodyKind::Static,
        layer: Layer::World,
        shape: Shape::Box { half: Vec3::new(100.0, 0.5, 100.0) },
        pose: Pose { position: DVec3::new(0.0, -0.5, 0.0), rotation: eng_core::DQuat::IDENTITY },
        motion: Motion::default(),
        mass: 0.0,
        center_of_mass: None,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    };
    world.add_body(&floor).expect("add floor");
    // A platform 3 m high with a ladder on its south side, for ben.
    let half = Vec3::new(1.0, 1.5, 1.0);
    let pose = Pose { position: DVec3::new(2.0, 1.5, -2.0), rotation: eng_core::DQuat::IDENTITY };
    let platform = world.add_body(&BodyDesc { shape: Shape::Box { half }, pose, ..floor }).expect("add platform");
    let (bottom, top) = (DVec3::new(0.0, -1.5, 1.0), DVec3::new(0.0, 1.5, 1.0));
    world.add_ladder(platform, &LadderDesc { bottom, top, facing: DVec3::Z, width: 0.5 }).expect("add ladder");
    let ann = world
        .add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(-2.0, 0.0, 0.0) })
        .expect("add ann");
    let ben = world
        .add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(2.0, 0.0, 0.0) })
        .expect("add ben");
    (world, [ann, ben])
}

fn to_physics_input(cmd: &Command) -> CharacterInput {
    let w = cmd.walk_world(WALK_SPEED);
    CharacterInput { walk: DVec3::new(w[0], 0.0, w[2]), jump: cmd.jump, height: cmd.height, climb: cmd.climb }
}

fn hash_states(mut h: u64, states: &[CharacterState; 2]) -> u64 {
    for st in states {
        for v in [st.position.x, st.position.y, st.position.z, st.velocity.x, st.velocity.y, st.velocity.z] {
            for b in v.to_bits().to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        h ^= u64::from(st.grounded);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        for b in st.ground.map_or(0, |id| id.0).to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn assert_state_bits_eq(step: u64, player: usize, a: CharacterState, b: CharacterState) {
    assert_eq!(a.position.x.to_bits(), b.position.x.to_bits(), "step {step} p{player} pos.x");
    assert_eq!(a.position.y.to_bits(), b.position.y.to_bits(), "step {step} p{player} pos.y");
    assert_eq!(a.position.z.to_bits(), b.position.z.to_bits(), "step {step} p{player} pos.z");
    assert_eq!(a.velocity.x.to_bits(), b.velocity.x.to_bits(), "step {step} p{player} vel.x");
    assert_eq!(a.velocity.y.to_bits(), b.velocity.y.to_bits(), "step {step} p{player} vel.y");
    assert_eq!(a.velocity.z.to_bits(), b.velocity.z.to_bits(), "step {step} p{player} vel.z");
    assert_eq!(a.ground, b.ground, "step {step} p{player} ground");
    assert_eq!(a.grounded, b.grounded, "step {step} p{player} grounded");
}

#[test]
fn two_people_on_ground_record_and_replay_bit_exact() {
    assert_eq!(DEFAULT_DT.to_bits(), DT.to_bits());

    // Record live run.
    let (mut world_rec, chars_rec) = make_world();
    let mut rec = Recording::new(DT, "flat_two_players", "flat-ground-v1", vec!["ann".into(), "ben".into()]).unwrap();
    let mut trace: Vec<[CharacterState; 2]> = Vec::with_capacity(STEPS as usize);
    let mut fp = 0xcbf2_9ce4_8422_2325u64;

    for step in 0..STEPS {
        let t = step as f64 * DT;
        let mut actions_ann = BTreeMap::new();
        if (100..250).contains(&step) {
            actions_ann.insert("sprint".into(), Action::Hold(1.0));
        }
        if step == 180 {
            actions_ann.insert("use".into(), Action::Pulse(1.0));
        }
        let ann_cmd = Command {
            step,
            player: PlayerId(0),
            walk: if step < 480 { [0.25, 0.75] } else { [0.0, 0.0] },
            look: Look { yaw: t * 0.45, pitch: -0.1 },
            jump: step == 90 || step == 300,
            height: (330..420).contains(&step).then_some(1.1),
            climb: None,
            actions: actions_ann,
        };
        let ben_cmd = Command {
            step,
            player: PlayerId(1),
            walk: if step < 300 { [0.0, 0.6] } else { [0.0, 0.0] },
            look: Look { yaw: t * 0.01, pitch: 0.05 },
            jump: step == 540,
            height: None,
            // Up, a rest halfway, and on.
            climb: (step < 420).then_some(if (100..160).contains(&step) { 0.0 } else { 1.0 }),
            actions: BTreeMap::new(),
        };
        rec.record(&ann_cmd).unwrap();
        rec.record(&ben_cmd).unwrap();
        world_rec.set_character_input(chars_rec[0], to_physics_input(&ann_cmd)).unwrap();
        world_rec.set_character_input(chars_rec[1], to_physics_input(&ben_cmd)).unwrap();
        world_rec.step().unwrap();
        let st = [world_rec.character(chars_rec[0]).unwrap(), world_rec.character(chars_rec[1]).unwrap()];
        fp = hash_states(fp, &st);
        trace.push(st);
    }

    // Confirm both players actually moved meaningfully across the ground.
    assert!((trace[599][0].position - DVec3::new(-2.0, 0.0, 0.0)).length() > 3.0);
    let (tall, ben) = (|s: usize| trace[s][0].height, |s: usize| trace[s][1].clone());
    assert!(tall(400) < 1.2 && tall(599) > 1.7, "ann crouched and stood up: {} {}", tall(400), tall(599));
    assert!(ben(110).ladder.is_some() && ben(110).position == ben(150).position, "ben held still on the ladder");
    assert!((ben(500).position.y - 3.0).abs() < 0.05, "ben got to the top: {}", ben(500).position);

    rec.set_fingerprint(Some(format!("{fp:016x}")));
    let ron_text = rec.to_ron().unwrap();

    // Parse back from RON and verify byte-for-byte round-trip.
    let parsed = Recording::from_ron(&ron_text).unwrap();
    assert_eq!(ron_text.as_bytes(), parsed.to_ron().unwrap().as_bytes());
    assert!(parsed.matches_scenario_hash("flat-ground-v1"));

    // Replay in a fresh eng-physics World and assert bit-exact state at every step.
    let (mut world_play, chars_play) = make_world();
    let mut player = parsed.player(0);
    let mut fp_play = 0xcbf2_9ce4_8422_2325u64;
    assert_eq!(parsed.steps(), STEPS);
    for (step, want) in trace.iter().enumerate() {
        assert!(!player.is_over());
        let cmds = player.next_step();
        world_play.set_character_input(chars_play[0], to_physics_input(&cmds[0])).unwrap();
        world_play.set_character_input(chars_play[1], to_physics_input(&cmds[1])).unwrap();
        world_play.step().unwrap();
        let got = [world_play.character(chars_play[0]).unwrap(), world_play.character(chars_play[1]).unwrap()];
        assert_state_bits_eq(step as u64, 0, want[0].clone(), got[0].clone());
        assert_state_bits_eq(step as u64, 1, want[1].clone(), got[1].clone());
        fp_play = hash_states(fp_play, &got);
    }
    assert!(player.is_over());
    assert_eq!(parsed.fingerprint(), Some(format!("{fp_play:016x}").as_str()));
}
