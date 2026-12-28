//! Puts the joints of people whom nobody sees aside.
//!
//! A man has about sixty joints. They stand still while he is hidden, but Bevy goes through all joints there are several
//! times in every picture, to find out which ones move. With thousands of men below deck that alone takes milliseconds.

use super::{Gaze, moves};
use crate::{
    models::SceneStatus,
    scene::{Crowd, SceneSet, Thing, place_things},
};
use bevy::{ecs::entity_disabling::Disabled, prelude::*};

/// On a man whose joints are put aside.
#[derive(Component)]
struct Aside;

/// How many are put aside in one picture. All who come into sight are back at once.
const MOST: usize = 32;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, put.after(place_things).before(moves::choose).in_set(SceneSet::Draw));
}

/// His meshes have their own rules, see [`crate::models`].
#[allow(clippy::type_complexity)]
fn put(
    mut commands: Commands,
    (crowd, status): (Option<Res<Crowd>>, Option<Res<SceneStatus>>),
    men: Query<(Entity, &ChildOf, Has<Aside>), With<Gaze>>,
    placed: Query<Ref<Visibility>, With<Thing>>,
    below: Query<&Children, Allow<Disabled>>,
    meshes: Query<(), (With<Mesh3d>, Allow<Disabled>)>,
) {
    let crowd = crowd.map(|crowd| *crowd).unwrap_or_default();
    let wanted = !matches!(crowd, Crowd::JointsInTheWay | Crowd::HiddenUpToDate | Crowd::AllUpToDate)
        && status.is_some_and(|status| *status == SceneStatus::Ready);
    let mut left = MOST;
    for (man, above, aside) in &men {
        // One picture later, or what hangs on him would never hear that he is hidden.
        let hidden =
            wanted && placed.get(above.parent()).is_ok_and(|v| *v == Visibility::Hidden && (aside || !v.is_changed()));
        if hidden == aside || hidden && left == 0 {
            continue;
        }
        let joints = below.iter_descendants(man).filter(|part| !meshes.contains(*part));
        if hidden {
            left -= 1;
            joints.for_each(|joint| _ = commands.entity(joint).insert(Disabled));
            commands.entity(man).insert(Aside);
        } else {
            joints.for_each(|joint| _ = commands.entity(joint).remove::<Disabled>());
            commands.entity(man).remove::<Aside>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_joints_of_hidden_men_are_aside_and_they_are_back_at_once() {
        let mut world = World::new();
        world.insert_resource(SceneStatus::Ready);
        let place = world.spawn((Thing::Character("man".into()), Visibility::Hidden)).id();
        let man = world.spawn((Gaze::Idle(0), ChildOf(place))).id();
        let hip = world.spawn((Transform::default(), ChildOf(man))).id();
        let knee = world.spawn((Transform::default(), ChildOf(hip))).id();
        let mesh = world.spawn((Mesh3d::default(), ChildOf(man))).id();
        let mut schedule = Schedule::default();
        schedule.add_systems(put);
        let mut aside = |shown: Option<Visibility>, crowd: Crowd| {
            world.insert_resource(crowd);
            if let Some(shown) = shown {
                world.entity_mut(place).insert(shown);
            }
            schedule.run(&mut world);
            world.clear_trackers();
            [man, hip, knee, mesh].map(|part| world.get::<Disabled>(part).is_some())
        };
        let (none, joints) = ([false; 4], [false, true, true, false]);
        assert_eq!(aside(None, Crowd::OnlySeen), none, "just hidden");
        assert_eq!(aside(None, Crowd::OnlySeen), joints);
        assert_eq!(aside(None, Crowd::OnlySeen), joints);
        assert_eq!(aside(Some(Visibility::Inherited), Crowd::OnlySeen), none);
        assert_eq!(aside(Some(Visibility::Hidden), Crowd::OnlySeen), none, "just hidden again");
        assert_eq!(aside(None, Crowd::OnlySeen), joints);
        assert_eq!(aside(None, Crowd::JointsInTheWay), none);
    }
}
