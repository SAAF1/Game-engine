//! What the walker hears fits what happens.

use eng_audio::{Bank, Player};
use eng_core::*;
use eng_env::Climate;
use eng_sim::*;
use land::*;

#[test]
fn the_walk_sounds_like_a_walk() {
    let mut sim = Sim::load(&folder().join("land.scenario.ron")).unwrap();
    let weather = std::fs::read_to_string(folder().join("land.weather.ron")).unwrap();
    let mut ears = Ears::new(Climate::from_ron(&weather).unwrap(), 1).unwrap();
    let mut player = Player::record(Bank::load(&folder().join("land.sounds.ron")).unwrap()).unwrap();
    let steps = (sim.scenario().duration / DT).round() as usize;
    for _ in 0..steps {
        sim.step().unwrap();
        ears.listen(&sim, DQuat::IDENTITY, &mut player).unwrap();
    }
    println!("{:?}, {} without a voice", ears.heard, player.dropped());
    let length: f64 = PATH.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum();
    let feet = ears.heard["step on grass"] + ears.heard["step on wood"];
    assert!((f64::from(feet) - length / 0.75).abs() < 2.0, "{feet} footsteps for {length:.1} m");
    // From the door to the corner it is wood.
    assert!((5..10).contains(&ears.heard["step on wood"]));
    assert!(ears.heard["impact"] >= 4, "four crates land");
    assert_eq!(player.dropped(), 0);

    let level = |from: f64, to: f64| {
        let part = &player.recording()[(from * 96_000.0) as usize..(to * 96_000.0) as usize];
        (part.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / part.len() as f64).sqrt()
    };
    // Standing still at both ends: the wind outside, and hardly any of it under the roof.
    let end = steps as f64 * DT;
    let (outside, inside) = (level(0.2, 0.9), level(end - 1.0, end));
    println!("wind {outside:.4} outside, {inside:.5} in the house");
    assert!(outside > 1e-3 && inside < outside / 4.0);
}
