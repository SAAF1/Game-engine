//! A scene for two players, and what they do in it.

#![allow(dead_code)]

use eng_core::*;
use eng_input::{Command, Look, PlayerId};
use eng_physics::*;
use eng_sim::*;
use std::path::{Path, PathBuf};

pub fn at(x: f64, y: f64, z: f64) -> Pose {
    Pose { position: DVec3::new(x, y, z), rotation: DQuat::IDENTITY }
}

/// The land scene with a tower that has a ladder, for ann, and a round trip on a heavy, turning platform, for ben.
pub fn scene(name: &str) -> PathBuf {
    let land = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/land.scenario.ron");
    let mut scene = Scenario::load(&land).unwrap();
    let mut add = |name: &str, half: Vec3, pose: Pose, body: BodyDesc| {
        let body = BodyDesc { shape: Shape::Box { half }, pose, ..body };
        let object = Object { name: name.into(), body, ..scene.objects[0].clone() };
        scene.objects.push(object);
        scene.objects.len() - 1
    };
    let field = Scenario::load(&land).unwrap().objects[0].body.clone();
    let tower = add("tower", Vec3::new(1.0, 1.5, 1.0), at(-20.0, 1.5, -2.0), field.clone());
    let motion = Motion { linear: DVec3::ZERO, angular: DVec3::Y * 0.3 };
    let heavy = BodyDesc {
        kind: BodyKind::Dynamic,
        layer: Layer::Hull,
        motion,
        mass: 200_000.0,
        friction: 0.0,
        ..field.clone()
    };
    add("platform", Vec3::new(8.0, 0.5, 8.0), at(20.0, 0.5, 0.0), heavy);
    // Beside the field, so it falls out of the world.
    let loose = BodyDesc { kind: BodyKind::Dynamic, layer: Layer::Prop, mass: 20.0, ..field.clone() };
    add("lost", Vec3::splat(0.4), at(80.0, 5.0, 0.0), loose);
    let (bottom, top) = (DVec3::new(0.0, -1.5, 1.0), DVec3::new(0.0, 1.5, 1.0));
    scene.objects[tower].ladders.push(LadderDesc { bottom, top, facing: DVec3::Z, width: 0.6 });
    let walker = scene.characters[0].clone();
    for (name, position) in [("ann", DVec3::new(-20.0, 0.05, 1.0)), ("ben", DVec3::new(20.0, 1.05, 4.0))] {
        let value = CharacterDesc { position, ..walker.value };
        scene.characters.push(Person { name: name.into(), value, speed: 2.0, ..walker.clone() });
    }
    // Beside the field as well.
    let fallen = CharacterDesc { position: DVec3::new(-80.0, 5.0, 0.0), ..walker.value };
    scene.characters.push(Person { name: "fallen".into(), value: fallen, ..walker.clone() });
    let path = std::env::temp_dir().join(format!("players-{name}-{}.scenario.ron", std::process::id()));
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    path
}

pub fn names() -> Vec<String> {
    vec!["ann".into(), "ben".into()]
}

/// ann climbs, rests, goes on, looks around and crouches. ben wanders over the platform, jumping.
pub fn script(step: u64) -> [Command; 2] {
    let time = step as f64 * DT;
    let ann = Command {
        walk: if !(290..=700).contains(&step) { [0.0, 1.0] } else { [0.0; 2] },
        climb: Some(match step {
            100..160 => 0.0,
            0..330 => 1.0,
            _ => 0.0,
        }),
        look: Look { yaw: if step > 400 { time * 0.7 } else { 0.0 }, pitch: 0.1 },
        height: (400..600).contains(&step).then_some(1.1),
        ..Command::idle(step, PlayerId(0))
    };
    let ben = Command {
        walk: [0.3, 0.6],
        look: Look { yaw: time, pitch: -0.2 },
        jump: step % 250 == 249,
        ..Command::idle(step, PlayerId(1))
    };
    [ann, ben]
}
