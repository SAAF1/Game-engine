//! Eyes that look at something, and lids that follow them and blink. All from the simulation's clock, so the
//! same moment gives the same picture.

use crate::scene::CurrentFrame;
use bevy::{mesh::morph::MorphWeights, prelude::*, transform::TransformSystems};

/// Put it beside a man's [`Model`](crate::models::Model). His joints are called `eye_l` and `eye_r`, and his face
/// has the shapes `blink_l` and `blink_r`.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Gaze {
    /// Looks here and there, and blinks. Each number gives other glances.
    Idle(u32),
    /// Degrees to his left and up, without blinking.
    Fixed { left: f32, up: f32 },
}

/// Further than this he would turn his head, in degrees.
const FARTHEST: Vec2 = Vec2::new(28.0, 18.0);
/// Seconds an eye takes to jump, and a lid to close and open again.
const JUMP: f64 = 0.05;
const BLINK: f64 = 0.22;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, look.before(TransformSystems::Propagate));
}

fn look(
    frame: Option<Res<CurrentFrame>>,
    men: Query<(Entity, &Gaze)>,
    children: Query<&Children>,
    mut eyes: Query<(&Name, &mut Transform)>,
    mut faces: Query<&mut MorphWeights>,
    meshes: Res<Assets<Mesh>>,
) {
    let time = frame.map_or(0.0, |frame| frame.0.time);
    for (man, gaze) in &men {
        let (way, shut) = match *gaze {
            Gaze::Idle(seed) => (glance(seed, time), blink(seed, time)),
            Gaze::Fixed { left, up } => (Vec2::new(left, up), 0.0),
        };
        let way = way.clamp(-FARTHEST, FARTHEST);
        // The upper lid rests on the ball and goes down with it.
        let lid = (-way.y / 60.0).clamp(-0.12, 0.35);
        let lid = lid + (1.0 - lid) * shut;
        for part in children.iter_descendants(man) {
            if let Ok((name, mut eye)) = eyes.get_mut(part)
                && matches!(name.as_str(), "eye_l" | "eye_r")
            {
                // His joints are built facing +X.
                eye.rotation = Quat::from_rotation_y(way.x.to_radians()) * Quat::from_rotation_z(way.y.to_radians());
            }
            let Ok(mut weights) = faces.get_mut(part) else { continue };
            let names =
                weights.first_mesh().and_then(|mesh| meshes.get(mesh)).and_then(|mesh| mesh.morph_target_names());
            let lids: Vec<usize> = names
                .into_iter()
                .flatten()
                .enumerate()
                .filter(|(_, n)| n.starts_with("blink_"))
                .map(|(i, _)| i)
                .collect();
            for i in lids {
                weights.weights_mut()[i] = lid;
            }
        }
    }
}

/// 0 to 1, always the same for the same numbers.
fn chance(seed: u32, step: i64, salt: u32) -> f32 {
    let mut n =
        seed.wrapping_mul(0x9E37_79B9) ^ (step as u32).wrapping_mul(0x85EB_CA6B) ^ salt.wrapping_mul(0xC2B2_AE35);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    ((n ^ (n >> 15)) >> 8) as f32 / (1 << 24) as f32
}

/// Where he looks: a place for a second or two, then a jump to the next.
fn glance(seed: u32, time: f64) -> Vec2 {
    const STAY: f64 = 1.7;
    let at = |step| {
        // Mostly near the middle, now and then aside, a little down on average.
        let far = |salt: u32| (chance(seed, step, salt) + chance(seed, step, salt + 1) - 1.0).powi(3) * 0.6;
        let near = |salt: u32| (chance(seed, step, salt + 2) - 0.5) * 0.35;
        Vec2::new((far(0) + near(0)) * 40.0, (far(4) + near(4)) * 18.0 - 2.0)
    };
    // Each stay ends at its own moment.
    let end = |step: i64| (step as f64 + 0.35 * f64::from(chance(seed, step, 9))) * STAY;
    let mut step = (time / STAY).floor() as i64;
    if time < end(step) {
        step -= 1;
    }
    let part = ((time - end(step)) / JUMP).clamp(0.0, 1.0) as f32;
    at(step - 1).lerp(at(step), part)
}

/// How far the lids are shut, 0 to 1.
fn blink(seed: u32, time: f64) -> f32 {
    const EVERY: f64 = 4.1;
    let step = (time / EVERY).floor();
    let start = (step + 0.8 * f64::from(chance(seed, step as i64, 20))) * EVERY;
    let part = (time - start) / BLINK;
    // Closes faster than it opens.
    let shut = if part < 0.35 { part / 0.35 } else { (1.0 - part) / 0.65 };
    shut.clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_rest_then_jump_and_lids_blink() {
        let steps = 6000;
        let at = |i: i32| f64::from(i) * 0.01;
        let moving = (1..steps).filter(|&i| glance(7, at(i)).distance(glance(7, at(i - 1))) > 1e-4).count();
        // 60 s hold about 35 jumps of 5 hundredths each.
        assert!((60..400).contains(&moving), "{moving}");
        let shut = (0..steps).filter(|&i| blink(7, at(i)) > 0.5).count();
        assert!((50..400).contains(&shut), "{shut}");
        assert!((0..steps).all(|i| glance(7, at(i)).abs().cmple(FARTHEST).all()));
        assert_ne!(glance(7, 10.0), glance(8, 10.0));
        assert_eq!(glance(7, 10.0), glance(7, 10.0));
    }
}
