//! Writes half a minute of sound to listen to: `cargo run -p eng-audio --example tour -- out/tour.wav`
//!
//! 0 s wind and footsteps, 4 s crates fall on the left, 9 s a metal ball lands on stone on the right, 13 s a blast
//! straight ahead and another behind a wall, 20 s rain, 25 s the listener steps under a roof.

use eng_audio::*;
use eng_core::*;
use eng_physics::*;
use std::collections::HashMap;

fn body(kind: BodyKind, shape: Shape, position: DVec3, mass: f64) -> BodyDesc {
    BodyDesc {
        kind,
        layer: if kind == BodyKind::Static { Layer::World } else { Layer::Prop },
        shape,
        pose: Pose { position, ..Pose::IDENTITY },
        motion: Motion::default(),
        mass,
        center_of_mass: None,
        friction: 0.6,
        restitution: 0.2,
        continuous: false,
    }
}

type Materials = HashMap<BodyId, &'static str>;

fn add(world: &mut World, materials: &mut Materials, desc: BodyDesc, of: &'static str) -> Result<(), PhysicsError> {
    materials.insert(world.add_body(&desc)?, of);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or("out/tour.wav".into()));
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut player = Player::record(Bank::from_ron(include_str!("../banks/plain.sounds.ron"))?)?;
    let mut world = World::new();
    let mut materials = HashMap::new();
    let slab = |x, y, z| Shape::Box { half: Vec3::new(x, y, z) };
    add(&mut world, &mut materials, body(BodyKind::Static, slab(100.0, 0.5, 100.0), DVec3::NEG_Y * 0.5, 0.0), "stone")?;
    // A wall ahead on the left, and a roof to the right.
    add(
        &mut world,
        &mut materials,
        body(BodyKind::Static, slab(6.0, 6.0, 0.2), DVec3::new(-8.0, 6.0, -20.0), 0.0),
        "stone",
    )?;
    add(
        &mut world,
        &mut materials,
        body(BodyKind::Static, slab(4.0, 0.1, 4.0), DVec3::new(10.0, 3.0, 0.0), 0.0),
        "wood",
    )?;
    let mut events = Vec::new();
    for step in 0..30 * 60u64 {
        let t = step as f64 * DT;
        events.clear();
        let mut say = |sound: &str, position: DVec3, strength: f64| {
            let id = step * 1000 + 900 + events.len() as u64;
            let kind = Kind::Named { sound: sound.into(), strength };
            events.push(Event { id, position, kind, bodies: vec![], mass: None });
        };
        // Walks to the right under the roof at the end.
        let x = (t - 23.0).clamp(0.0, 5.0) * 2.0;
        let listener = Listener { position: DVec3::new(x, 1.7, 0.0), rotation: DQuat::IDENTITY };
        if step % 32 == 0 && (t < 4.0 || (23.0..28.0).contains(&t)) {
            say("step", listener.position - DVec3::Y * 1.7, 1.0);
        }
        match step {
            780 => say("blast", DVec3::new(0.0, 1.0, -40.0), 1.0),
            960 => say("blast", DVec3::new(-15.0, 1.0, -40.0), 1.0),
            _ => {}
        }
        if (240..330).contains(&step) && step % 15 == 0 {
            let place = DVec3::new(-4.0, 2.5 + (step - 240) as f64 / 40.0, -2.0);
            add(&mut world, &mut materials, body(BodyKind::Dynamic, slab(0.3, 0.3, 0.3), place, 20.0), "wood")?;
        }
        if step == 540 {
            let ball = body(BodyKind::Dynamic, Shape::Sphere { radius: 0.12 }, DVec3::new(5.0, 3.0, -2.0), 14.0);
            add(&mut world, &mut materials, ball, "metal")?;
        }
        world.step()?;
        for (i, hit) in world.contacts().iter().filter(|c| c.started).enumerate() {
            let kind =
                Kind::Impact { materials: [hit.a, hit.b].map(|id| materials[&id].to_owned()), impulse: hit.impulse };
            let (id, bodies) = (step * 1000 + i as u64, vec![hit.a, hit.b]);
            events.push(Event { id, position: hit.point, kind, bodies, mass: None });
        }
        let gust = 6.0 + 2.5 * (t * 0.7).sin() + 1.5 * (t * 1.9).sin();
        let rain_mm_h = ((t - 19.0) * 8.0).clamp(0.0, 25.0);
        let weather = Weather { wind: gust, rain_mm_h };
        player.step(&listener, &events, &weather, &Physical { world: &world, ignore: &[] })?;
    }
    write_wav(&path, player.recording())?;
    println!("wrote {}", path.display());
    Ok(())
}
