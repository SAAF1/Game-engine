//! Water with a height on a ship's deck.

use super::super::{aboard_surface::lay, held};
use super::*;
use eng_ocean::basin::{Held, SOLID, Square, Squares};

/// What lies on the hull's deck, instead of what the sea brings.
#[derive(Resource)]
struct Laid(Held);

/// Three metres by three, half a metre deep, seen from the ship's own camera.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn water_on_deck_is_drawn_and_a_dry_deck_is_not() {
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = Studio::new(&sim, true, |_| {});
    studio.app.insert_resource(ActiveCamera("deck".into()));
    let put = |laid: Option<Res<Laid>>, mut loose: ResMut<held::Loose>| {
        if let Some(laid) = laid {
            loose.0.insert("hull".into(), laid.0.clone());
        }
    };
    studio.app.add_systems(Update, put.after(held::carry).before(lay));
    let world = studio.app.world_mut();
    // Four samples are what kills Linux's software driver if the shader leaves a loop early.
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    world.entity_mut(camera).insert(Msaa::Sample4);
    world.spawn((DirectionalLight::default(), Transform::default().looking_to(Vec3::new(0.2, -1.0, -0.5), Vec3::Y)));
    (0..4).for_each(|_| studio.settle());
    let bare = studio.photograph();

    let squares = Squares { count: [17, 17], size: 0.2, corner: [1.0, 5.0] };
    let floor = (0..squares.len()).map(|i| {
        let edge = |i: usize| i == 0 || i == 16;
        if edge(i % 17) || edge(i / 17) { SOLID } else { 0.0 }
    });
    let dry = Held::dry(squares, floor.collect(), 0.0);
    let mut changed = |depth: f32| {
        let mut held = dry.clone();
        let water = Square { depth, foam: 0.3, speed: [1.0, -2.0] };
        for step in &mut held.steps {
            step.iter_mut()
                .zip(&dry.floor)
                .filter(|(_, floor)| **floor < SOLID)
                .for_each(|(square, _)| *square = water);
        }
        held.volume = f64::from(depth) * 9.0;
        studio.app.insert_resource(Laid(held));
        (0..4).for_each(|_| studio.settle());
        let picture = studio.photograph();
        let problems = studio.app.world().resource::<crate::shaders::ShaderProblems>().list();
        assert!(problems.is_empty(), "{problems:?}");
        assert!(picture.iter().all(|(.., color)| color.iter().all(|c| c.is_finite())), "a color is no number");
        picture.iter().zip(&bare).filter(|(a, b)| (0..3).any(|i| (a.2[i] - b.2[i]).abs() > 1e-3)).count()
    };
    assert_eq!(changed(0.0), 0);
    let wet = changed(0.5);
    println!("{wet} pixels of water on deck");
    assert!(wet > 1000, "there is no water on deck");
    assert_eq!(changed(0.0), 0, "it stays after the deck is dry");
}

/// It writes its depth and leaves pixels out, which the other sheets of water don't.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_wave_over_the_rail_is_drawn() {
    let _alone = alone();
    let sim = fake_sim();
    let mut studio = Studio::new(&sim, true, |_| {});
    studio.app.insert_resource(ActiveCamera("deck".into()));
    let world = studio.app.world_mut();
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    world.entity_mut(camera).insert(Msaa::Sample4);
    (0..4).for_each(|_| studio.settle());
    let bare = studio.photograph();
    studio.app.insert_resource(crate::water::EveryShader);
    (0..4).for_each(|_| studio.settle());
    let picture = studio.photograph();
    let problems = studio.app.world().resource::<crate::shaders::ShaderProblems>().list();
    assert!(problems.is_empty(), "{problems:?}");
    assert!(picture.iter().all(|(.., color)| color.iter().all(|c| c.is_finite())), "a color is no number");
    // It hangs in the middle of the picture. The puddle on deck, which comes with it, is lower.
    let middle = |x: u32, y: u32| x.abs_diff(WIDTH / 2) < 50 && y.abs_diff(HEIGHT / 2) < 15;
    let near: Vec<_> = picture.iter().zip(&bare).filter(|(a, _)| middle(a.0, a.1)).collect();
    let wet = near.iter().filter(|(a, b)| (0..3).any(|i| (a.2[i] - b.2[i]).abs() > 1e-3)).count();
    println!("{wet} of {} pixels", near.len());
    assert!(2 * wet > near.len(), "there is no sheet of water");
}
