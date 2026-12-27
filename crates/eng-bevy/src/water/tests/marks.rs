//! What things that fell into the sea leave on it.

use super::super::splash::MARKS;
use super::*;
use crate::play::{Splashed, Trails};
use eng_sim::{Lost, Splash};

/// There is room for [`MARKS`]. Each fades as it comes near to being left out, or it would vanish from one picture to the
/// next.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "only the Linux machines are sure to have a GPU driver")]
fn marks_about_to_be_left_out_have_faded() {
    let _alone = alone();
    let mut studio = Studio::new(&fake_sim(), false, |data| data.scenario.objects.clear());
    // When all drops have fallen.
    let (time, now) = (10.0, 15.0);
    let mut picture = |count: usize| {
        let (what, velocity) = (Lost::Projectile(0), DVec3::NEG_Y * 10.0);
        let splash = Splash { what, point: DVec3::ZERO, velocity, water: DVec3::ZERO, radius: 0.08, energy: 4e5 };
        let world = studio.app.world_mut();
        world.resource_mut::<Trails>().1 = (0..count).map(|_| Splashed { time, splash: splash.clone() }).collect();
        studio.aim(DVec3::ZERO, DVec3::Y * 20.0, Vec3::new(0.0, -1.0, -0.2), 1.0, now);
        studio.settle();
        studio.photograph()
    };
    let bare = picture(0);
    let changed = |picture: Vec<(u32, u32, [f32; 4])>| {
        picture.iter().zip(&bare).filter(|(a, b)| (0..3).any(|i| (a.2[i] - b.2[i]).abs() > 1e-3)).count()
    };
    let one = changed(picture(1));
    assert!(one > 500, "a splash leaves nothing: {one}");
    // All are as plain as the first one that there is no room for.
    assert_eq!(changed(picture(MARKS + 1)), 0);
}
