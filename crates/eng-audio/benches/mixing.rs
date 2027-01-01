//! What sound costs per simulation step, with every voice busy, wind and rain.

use eng_audio::*;
use eng_core::*;
use std::time::Instant;

fn main() {
    let bank = || Bank::from_ron(include_str!("../banks/plain.sounds.ron")).unwrap();
    let started = Instant::now();
    let mut player = Player::record(bank()).unwrap();
    println!("making every sound of the bank: {:.0} ms", started.elapsed().as_secs_f64() * 1e3);
    let listener = Listener { position: DVec3::ZERO, rotation: DQuat::IDENTITY };
    for (name, per_step, weather) in [
        ("silence", 0, Weather::default()),
        ("wind and rain", 0, Weather { wind: 15.0, rain_mm_h: 10.0 }),
        ("32 voices, wind and rain", 4, Weather { wind: 15.0, rain_mm_h: 10.0 }),
    ] {
        let mut micros: Vec<f64> = (0..600u64)
            .map(|step| {
                let events: Vec<_> = (0..per_step)
                    .map(|i| Event {
                        id: step * 100 + i,
                        position: DVec3::new((step % 17) as f64 - 8.0, 0.0, -3.0),
                        kind: Kind::Named { sound: "metal-on-metal".into(), strength: 1.0 },
                        bodies: vec![],
                        mass: None,
                    })
                    .collect();
                let started = Instant::now();
                player.step(&listener, &events, &weather, &Open).unwrap();
                started.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        micros.sort_by(f64::total_cmp);
        println!("{name}: median {:.0} us per step, {} voices", micros[300], player.playing());
    }
}
