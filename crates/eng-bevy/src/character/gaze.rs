//! Eyes that look at something, and lids that follow them and blink. All from the simulation's clock, so the
//! same moment gives the same picture.

use super::moves::OutOfView;
use crate::scene::CurrentFrame;
use bevy::{
    ecs::{entity::EntityHashSet, entity_disabling::Disabled, query::Allow},
    mesh::morph::MorphWeights,
    prelude::*,
    transform::TransformSystems,
};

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

/// A joint of a man with a [`Gaze`].
#[derive(Component)]
struct EyeOf(Entity);

/// An eyeball of a man with a [`Gaze`]. Only his finer detail levels have them.
#[derive(Component)]
struct BallOf(Entity);

/// On a man who has any [`BallOf`].
#[derive(Component)]
struct HasBalls;

/// A face of a man with a [`Gaze`], and which of its shapes shut the lids.
#[derive(Component)]
struct LidsOf(Entity, Vec<usize>);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, (find, look).chain().before(TransformSystems::Propagate));
}

/// Looks through a man's many parts once, not for every picture.
#[allow(clippy::type_complexity)]
fn find(
    mut commands: Commands,
    men: Query<(), With<Gaze>>,
    new: Query<Entity, Added<Gaze>>,
    new_parts: Query<Entity, (Or<(Added<Name>, Added<MorphWeights>)>, Allow<Disabled>)>,
    parts: Query<(Option<&Name>, Option<&MorphWeights>, Has<Mesh3d>), Allow<Disabled>>,
    (above, below): (Query<&ChildOf, Allow<Disabled>>, Query<&Children, Allow<Disabled>>),
    meshes: Res<Assets<Mesh>>,
) {
    let of_new_men = new.iter().flat_map(|man| below.iter_descendants(man).map(move |part| (part, man)));
    let of_others =
        new_parts.iter().filter_map(|part| Some((part, above.iter_ancestors(part).find(|a| men.contains(*a))?)));
    for (part, man) in of_new_men.chain(of_others) {
        let Ok((name, face, has_mesh)) = parts.get(part) else { continue };
        let name = name.map_or("", |name| name.as_str());
        if has_mesh && name.starts_with("eye_") {
            commands.entity(part).insert(BallOf(man));
            commands.entity(man).insert(HasBalls);
        } else if matches!(name, "eye_l" | "eye_r") {
            commands.entity(part).insert(EyeOf(man));
        }
        let shapes = face.and_then(|face| meshes.get(face.first_mesh()?)?.morph_target_names());
        if let Some(shapes) = shapes {
            let lids = shapes.iter().enumerate().filter(|(_, name)| name.starts_with("blink_"));
            commands.entity(part).insert(LidsOf(man, lids.map(|(i, _)| i).collect()));
        }
    }
}

fn look(
    frame: Option<Res<CurrentFrame>>,
    men: Query<(&Gaze, Has<HasBalls>)>,
    out_of_view: OutOfView,
    balls: Query<(&BallOf, &Visibility)>,
    mut eyes: Query<(&EyeOf, &mut Transform)>,
    mut faces: Query<(&LidsOf, &mut MorphWeights)>,
) {
    let time = frame.map_or(0.0, |frame| frame.0.time);
    // Whether one of his balls is drawn. Those of other detail levels are hidden or put aside. See `models`.
    let drawn = balls.iter().filter(|(_, shown)| **shown != Visibility::Hidden);
    let sees: EntityHashSet = drawn.map(|(BallOf(man), _)| *man).collect();
    let now = |man: Entity| {
        let (gaze, _) =
            men.get(man).ok().filter(|(_, balls)| (!balls || sees.contains(&man)) && !out_of_view.has(man))?;
        let (way, shut) = match *gaze {
            Gaze::Idle(seed) => (glance(seed, time), blink(seed, time)),
            Gaze::Fixed { left, up } => (Vec2::new(left, up), 0.0),
        };
        Some((way.clamp(-FARTHEST, FARTHEST), shut))
    };
    for (EyeOf(man), mut eye) in &mut eyes {
        let Some((way, _)) = now(*man) else { continue };
        // His joints are built facing +X.
        eye.rotation = Quat::from_rotation_y(way.x.to_radians()) * Quat::from_rotation_z(way.y.to_radians());
    }
    for (LidsOf(man, lids), mut face) in &mut faces {
        let Some((way, shut)) = now(*man) else { continue };
        // The upper lid rests on the ball and goes down with it.
        let lid = (-way.y / 60.0).clamp(-0.12, 0.35);
        let lid = lid + (1.0 - lid) * shut;
        lids.iter().for_each(|&i| face.weights_mut()[i] = lid);
    }
}

/// 0 to 1, always the same for the same numbers.
pub(super) fn chance(seed: u32, step: i64, salt: u32) -> f32 {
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

    #[test]
    fn only_eyes_that_are_drawn_move() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>();
        plugin(&mut app);
        // His joint, after a picture in which his eyeballs, if he has any, are as `balls` says.
        let mut turned = |balls: &[(Visibility, bool)]| {
            let man = app.world_mut().spawn((Gaze::Fixed { left: 20.0, up: 0.0 }, Transform::default())).id();
            let joint = app.world_mut().spawn((Name::new("eye_l"), Transform::default(), ChildOf(man))).id();
            for &(shown, aside) in balls {
                let ball = (Name::new("eye_l"), Mesh3d::default(), Transform::default(), shown, ChildOf(man));
                let ball = app.world_mut().spawn(ball).id();
                if aside {
                    app.world_mut().entity_mut(ball).insert(Disabled);
                }
            }
            app.update();
            app.world().get::<Transform>(joint).unwrap().rotation != Quat::IDENTITY
        };
        assert!(turned(&[(Visibility::Inherited, false), (Visibility::Hidden, false)]));
        assert!(!turned(&[(Visibility::Hidden, false), (Visibility::Inherited, true)]));
        // Another workshop may call them something else.
        assert!(turned(&[]));
    }
}
