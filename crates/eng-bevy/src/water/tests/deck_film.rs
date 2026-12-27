//! The film of water on deck, drawn on a board in the air.

use super::super::aboard::{FoamPattern, WetFilm, WetFilms, Wetted, dripping};
use super::*;
use bevy::render::storage::ShaderBuffer;

/// Linux's software driver (llvmpipe, Mesa 25.2) once died here. It leaves a loop as soon as none of the pixels that can be
/// seen needs it any more. For eight pixels behind something that is after one round, and what the later rounds would have
/// put down, here where to find the view and the lights, was missing after the loop. See `aboard_film.wesl`.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn a_wet_deck_behind_something_can_be_drawn() {
    let _alone = alone();
    let mut studio = Studio::new(&fake_sim(), false, |data| data.scenario.objects.clear());
    let world = studio.app.world_mut();
    world.spawn((DirectionalLight::default(), Transform::default().looking_to(Vec3::new(0.2, -1.0, -0.5), Vec3::Y)));
    let world = studio.app.world_mut();
    // With one sample for each pixel the driver would skip what is hidden.
    let camera = world.query_filtered::<Entity, With<SceneCamera>>().single(world).unwrap();
    world.entity_mut(camera).insert(Msaa::Sample4);
    // In front of a part of the film.
    let mast = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(1.5, 20.0));
    let wood = world.resource_mut::<Assets<StandardMaterial>>().add(Color::srgb(0.4, 0.3, 0.2));
    world.spawn((Mesh3d(mast), MeshMaterial3d(wood), Transform::from_xyz(0.3, 12.0, -6.0)));
    studio.aim(DVec3::ZERO, DVec3::Y * 12.0, Vec3::NEG_Z, 1.0, 0.0);
    studio.settle();
    let bare = studio.photograph();

    let world = studio.app.world_mut();
    let (foam, wetted) = (FoamPattern(world.resource::<FoamPattern>().0.clone()), world.resource::<Wetted>().clone());
    let film = world.resource_scope(|world, mut films: Mut<Assets<WetFilm>>| {
        world.resource_mut::<WetFilms>().get_or_add("board", &mut films, &wetted, &foam)
    });
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(8.0, 8.0));
    let tilted = Transform::from_xyz(0.0, 12.0, -12.0).with_rotation(Quat::from_rotation_x(-0.8));
    world.spawn((Mesh3d(mesh), MeshMaterial3d(film.clone()), tilted));
    // How many pixels of the picture the film changes.
    let mut changed = |ship: Option<[Vec3; 2]>| {
        let world = studio.app.world_mut();
        world.resource_mut::<Assets<ShaderBuffer>>().insert(&wetted.buffer, dripping(ship)).unwrap();
        // So that it is bound afresh.
        world.resource_mut::<Assets<WetFilm>>().get_mut(&film).unwrap().into_inner();
        (0..4).for_each(|_| studio.settle());
        let picture = studio.photograph();
        let problems = studio.app.world().resource::<crate::shaders::ShaderProblems>().list();
        assert!(problems.is_empty(), "{problems:?}");
        picture.iter().zip(&bare).filter(|(a, b)| (0..3).any(|i| (a.2[i] - b.2[i]).abs() > 1e-3)).count()
    };
    let around = [Vec3::new(-20.0, 0.0, -40.0), Vec3::new(20.0, 30.0, 20.0)];
    // Without a wet ship there is nothing to see.
    assert_eq!(changed(None), 0);
    assert!(changed(Some(around)) > 5000, "a dripping ship shows no water");
}
