//! Pictures of water in a tray, for looking at. `BEADS` says where to put them.

use super::{
    drawer::{Drawer, Spares},
    field::Room,
    handfuls::{Asks, Without},
    stage::{Stage, View},
    tray::{Tray, VIEWS, boxes},
};
use crate::water::liquid::{card, read};
use bevy::math::{UVec2, Vec3};
use std::{env, fs, str::FromStr};
use wgpu::*;

fn setting<T: FromStr>(name: &str, usual: T) -> T {
    env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(usual)
}

fn save(device: &Device, queue: &Queue, picture: &Texture, name: &str) {
    let size = picture.size();
    let row = size.width * 4;
    let to = device.create_buffer(&BufferDescriptor {
        label: Some("picture"),
        size: (row * size.height) as u64,
        usage: BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
    encoder.copy_texture_to_buffer(picture.as_image_copy(), TexelCopyBufferInfo { buffer: &to, layout }, size);
    queue.submit([encoder.finish()]);
    let data = read(device, queue, &to, to.size());
    let mut out = format!("P6 {} {} 255\n", size.width, size.height).into_bytes();
    out.extend(data.chunks_exact(4).flat_map(|pixel| &pixel[..3]));
    fs::write(name, out).expect("a picture");
}

#[test]
#[ignore = "makes pictures, only to look at"]
fn pictures() {
    let to: String = setting("BEADS", String::new());
    assert!(!to.is_empty(), "set BEADS to a folder");
    let names: String = setting("VIEWS", String::new());
    let (first, last, every) = (setting("FIRST", 0.8f32), setting("LAST", 3.0f32), setting("EVERY", 24));
    let size = UVec2::new(setting("WIDTH", 320), setting("WIDTH", 320) * 9 / 16);
    let (device, queue, _) = card().expect("a graphics card");
    let mut water = Tray::new(setting("LITRES", 2.0));
    let room = Room::of(&water.tank);
    let wanted = |name: &str| names.is_empty() || names.split(',').any(|part| name.contains(part));
    let most = setting("MOST", 100_000);
    let level = setting("LEVEL", true);
    let spares = Spares { plates: setting("PLATES", true), level, coarse: setting("COARSE", 2) };
    let without = Without { lying: level, hidden: true };
    let mut drawers: Vec<_> = VIEWS
        .into_iter()
        .filter(|(name, ..)| wanted(name))
        .map(|(name, eye, at)| {
            let mut drawer = Drawer::new(&device, &queue, room.clone(), [16_000, most], Stage::LIT, spares);
            let stage = Stage::new(&device, &queue, &boxes(), size, spares);
            drawer.stand(&device, stage.around.clone());
            drawer.tuning.draws_together = setting("DRAWS", drawer.tuning.draws_together);
            drawer.tuning.stirs = setting("STIRS", drawer.tuning.stirs);
            drawer.tuning.rides = setting("RIDES", drawer.tuning.rides);
            let view = View { eye: Vec3::from_array(eye), at: Vec3::from_array(at), lens: 1.05 };
            drawer.look(&queue, view.look(size));
            let asks = Asks { eye: view.eye, ahead: view.ahead(), without, wishes: 1.0, room: most };
            (name, asks, drawer, stage)
        })
        .collect();
    for step in 0..(last * 60.0) as u32 {
        let moment = water.step();
        let shown = step as f32 / 60.0 >= first && step % every == 0;
        for (name, asks, drawer, stage) in &mut drawers {
            drawer.take(&queue, &moment, asks);
            let mut encoder = device.create_command_encoder(&Default::default());
            drawer.move_beads(&mut encoder);
            if shown {
                stage.draw_scene(&device, drawer, &mut encoder);
                drawer.copy_scene(&mut encoder);
                drawer.draw_plates(&mut encoder);
                drawer.draw_softly(&mut encoder);
                drawer.even_out(&mut encoder);
                stage.color(&device, drawer, &mut encoder);
                stage.develop(&mut encoder);
            }
            queue.submit([encoder.finish()]);
            if shown {
                save(&device, &queue, &stage.picture, &format!("{to}/{name}_{step:04}.ppm"));
            }
        }
        device.poll(PollType::wait_indefinitely()).expect("the card answers");
    }
}
