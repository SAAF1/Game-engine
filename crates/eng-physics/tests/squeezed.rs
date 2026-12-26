//! Someone on a lift under a ceiling, or on a deck that rises under a beam. Nothing gives, so they stay below it.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;

/// The underside of the slab overhead, metres. It is half a metre thick.
const CEILING: f64 = 2.75;
const HEIGHT: f64 = 1.8;

struct Scene {
    world: World,
    lift: BodyId,
    who: CharacterId,
}

impl Scene {
    /// The slab reaches `reach` metres to each side along x.
    fn new(layer: Layer, reach: f32) -> Self {
        let mut world = World::new();
        let slab = at(0.0, CEILING + 0.25, 0.0);
        world.add_body(&body(BodyKind::Static, Layer::World, cuboid(reach, 0.25, 5.0), slab, 0.0)).unwrap();
        let lift = body(BodyKind::Kinematic, layer, cuboid(1.5, 0.1, 1.5), at(0.0, -0.1, 0.0), 1000.0);
        let lift = world.add_body(&lift).unwrap();
        let who = CharacterDesc { height: HEIGHT, radius: 0.3, mass: 80.0, position: DVec3::Z * 0.4 };
        let who = world.add_character(&who).unwrap();
        Self { world, lift, who }
    }

    fn input(&mut self, input: CharacterInput) {
        self.world.set_character_input(self.who, input).unwrap();
    }

    fn state(&self) -> CharacterState {
        self.world.character(self.who).unwrap()
    }

    /// The lift's floor is at `floor` after the step.
    fn step(&mut self, floor: f64) -> CharacterState {
        let before = self.state().position;
        self.world.move_kinematic(self.lift, at(0.0, floor - 0.1, 0.0)).unwrap();
        self.world.step().unwrap();
        let now = self.state();
        // A jump from a lift at 6 m/s is 0.15 m in a step.
        assert!(now.position.distance(before) < 0.16, "from {before} to {} in a step", now.position);
        now
    }
}

#[test]
fn a_lift_does_not_push_people_through_a_ceiling() {
    for layer in [Layer::Hull, Layer::Prop] {
        for speed in [0.5, 1.5, 3.0, 6.0] {
            for top in [0.9, 1.0, 2.0, 2.1, 3.0, 4.5] {
                for walk in [0.0, 1.4] {
                    let mut scene = Scene::new(layer, 5.0);
                    for tick in 1..=400 {
                        // To and fro, so they stay on the lift.
                        let walk = DVec3::X * if tick / 30 % 2 == 0 { walk } else { -walk };
                        scene.input(CharacterInput { walk, ..Default::default() });
                        let floor = (speed * f64::from(tick) * DT).min(top);
                        let now = scene.step(floor);
                        let head = now.position.y + HEIGHT;
                        let what = format!("{layer:?}, {speed} m/s to {top} m, walking {walk}, step {tick}");
                        assert!(head < CEILING + 0.01, "{what}: their head is at {head}");
                        let through = floor + HEIGHT - CEILING;
                        assert!(now.squeezed < through.max(0.0) + 0.01, "{what}: {now:?}");
                        assert!(through < 0.02 || (now.grounded && now.squeezed > through - 0.01), "{what}: {now:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn jumping_does_not_get_anyone_through() {
    for speed in [0.5, 1.5, 3.0, 6.0] {
        let mut scene = Scene::new(Layer::Hull, 5.0);
        for tick in 1..=400 {
            scene.input(CharacterInput { jump: tick % 7 == 0, ..Default::default() });
            let now = scene.step((speed * f64::from(tick) * DT).min(3.0));
            let head = now.position.y + HEIGHT;
            assert!(head < CEILING + 0.03, "{speed} m/s, step {tick}: their head is at {head}");
        }
    }
}

#[test]
fn squeezed_people_get_up_again_or_walk_out() {
    let mut scene = Scene::new(Layer::Hull, 5.0);
    let floor = |tick: i32| 2.0 - (f64::from(tick - 200) * DT).abs().min(2.0);
    for tick in 80..=320 {
        let now = scene.step(floor(tick));
        assert!(now.grounded, "step {tick}");
    }
    let now = scene.state();
    assert!(now.squeezed == 0.0 && now.position.y.abs() < 0.01, "{now:?}");

    // Under a beam 1 m wide.
    let mut scene = Scene::new(Layer::Hull, 0.5);
    (1..=132).for_each(|tick| _ = scene.step(f64::from(tick) * DT * 0.6));
    assert!(scene.state().squeezed > 0.3);
    scene.input(CharacterInput { walk: DVec3::X, ..Default::default() });
    let steps = (1..=120).map(|_| scene.step(1.32)).take_while(|now| now.squeezed > 0.0).count();
    assert!((10..80).contains(&steps), "{steps}");
    // And stop before the edge of the lift.
    scene.input(CharacterInput::default());
    (0..30).for_each(|_| _ = scene.step(1.32));
    let now = scene.state();
    assert!(now.grounded && (now.position.y - 1.32).abs() < 0.01, "{now:?}");
}

#[test]
fn stooping_makes_room() {
    let mut scene = Scene::new(Layer::Hull, 5.0);
    (1..=120).for_each(|tick| _ = scene.step(f64::from(tick) * DT * 0.6));
    assert!(scene.state().squeezed > 0.2);
    scene.input(CharacterInput { height: Some(1.2), ..Default::default() });
    (0..60).for_each(|_| _ = scene.step(1.2));
    let now = scene.state();
    assert!(now.squeezed == 0.0 && (now.position.y - 1.2).abs() < 0.01, "{now:?}");
}

#[test]
fn someone_squeezed_is_saved_too() {
    let mut scene = Scene::new(Layer::Hull, 5.0);
    (1..=120).for_each(|tick| _ = scene.step(f64::from(tick) * DT));
    let loaded = World::load(&scene.world.save().unwrap(), &|_| None).unwrap();
    assert!(loaded.exact && scene.state().squeezed > 1.0, "{:?}", scene.state());
    let mut other = Scene { world: loaded.world, lift: scene.lift, who: scene.who };
    for tick in 121..=300 {
        let floor = 2.0 - f64::from(tick - 120) * DT;
        assert_eq!(format!("{:?}", scene.step(floor)), format!("{:?}", other.step(floor)));
    }
}

/// The lift takes its ladder on through the slab. Whoever climbs it stays below.
#[test]
fn a_ladder_does_not_pull_people_through_a_ceiling() {
    for speed in [0.5, 1.5, 3.0] {
        for climb in [0.0, 0.5, 1.4] {
            let mut scene = Scene::new(Layer::Hull, 5.0);
            let (bottom, top) = (DVec3::Y * 0.1, DVec3::Y * 4.1);
            scene.world.add_ladder(scene.lift, &LadderDesc { bottom, top, facing: DVec3::Z, width: 0.6 }).unwrap();
            let mut held = false;
            for tick in 1..=400 {
                let climb = Some(if tick < 20 { 1.0 } else { climb });
                scene.input(CharacterInput { climb, ..Default::default() });
                let now = scene.step((speed * f64::from(tick) * DT).min(4.0));
                held |= now.ladder.is_some();
                let head = now.position.y + HEIGHT;
                assert!(head < CEILING + 0.03, "{speed} m/s, climbing {climb:?}, step {tick}: head at {head}");
            }
            assert!(held, "{speed} m/s: never held the ladder");
        }
    }
}
