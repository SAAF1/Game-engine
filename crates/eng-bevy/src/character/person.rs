//! Draws the people of a scenario: on their feet, walking or standing at ease. The simulation says where they look.

use super::{Gaze, Moves};
use crate::scene::{CurrentFrame, SceneData, SceneSet};
use bevy::{platform::collections::HashMap, prelude::*};
use eng_physics::{STEP_LENGTH, Stride};

/// Put this beside the [`Model`](crate::models::Model) of a person, with the entity that follows the
/// simulation as parent. The model faces -Z, has its origin at the feet and the clips `stand` and `walk`.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct Person(pub String);

/// Seconds from one footfall to the next in the clip `walk`. The left foot comes down as it begins.
const STEP: f64 = 0.55;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, lead.before(super::moves::choose).in_set(SceneSet::Draw));
}

/// Everything comes from this frame alone, so a moment looks the same whatever was drawn before it.
fn lead(
    mut commands: Commands,
    frame: Res<CurrentFrame>,
    data: Option<Res<SceneData>>,
    mut people: Query<(Entity, &Person, Option<&mut Moves>)>,
) {
    let strides: HashMap<_, _> = frame.0.characters.iter().map(|c| &c.name).zip(&frame.0.strides).collect();
    let all = data.iter().flat_map(|data| &data.scenario.characters);
    let stands: HashMap<_, _> = all.filter_map(|c| Some((&c.name, c.stands.as_deref()?))).collect();
    for (entity, person, old) in &mut people {
        let stride = strides.get(&person.0).copied().copied().unwrap_or_default();
        let stands = stands.get(&person.0).copied().unwrap_or("stand");
        let new = moves(&person.0, stride, stands);
        match old {
            Some(mut old) => drop(old.set_if_neq(new)),
            None => drop(commands.entity(entity).insert((Gaze::Idle(seed(&person.0)), new))),
        }
    }
}

/// A number of his own: neighbours shouldn't breathe or blink as one.
fn seed(name: &str) -> u32 {
    name.bytes().fold(0, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into()))
}

/// `stands` is the clip for standing still.
fn moves(name: &str, stride: Stride, stands: &str) -> Moves {
    if stride.walking {
        // The distance moves the clip on, not the clock, so feet don't slide and come down when they are heard.
        // In the air it stands still, until there is a clip for jumping (G5).
        Moves { start: stride.distance / STEP_LENGTH * STEP, speed: 0.0, ..Moves::new("walk") }
    } else {
        // Neighbours shouldn't breathe as one.
        Moves { start: f64::from(seed(name) % 80) * 0.1, ..Moves::new(stands) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_sim::{Frame, Named};

    /// What the man does after the pictures of these steps were drawn, one after another.
    fn after(steps: &[u32]) -> Moves {
        let mut app = App::new();
        app.add_systems(Update, lead);
        let man = app.world_mut().spawn(Person("man".into())).id();
        for step in steps {
            // He walks from step 100 to 200, faster and faster.
            let along = f64::from((*step).clamp(100, 200) - 100);
            app.insert_resource(CurrentFrame(Frame {
                time: f64::from(*step) / 60.0,
                characters: vec![Named { name: "man".into(), value: default() }],
                strides: vec![Stride { walking: (100..200).contains(step), distance: along * along * 1e-4 }],
                ..default()
            }));
            app.update();
        }
        app.world().get::<Moves>(man).unwrap().clone()
    }

    #[test]
    fn a_moment_looks_the_same_whatever_was_drawn_before() {
        for step in [50, 150, 250] {
            let alone = after(&[step]);
            assert_eq!(alone, after(&[10, 120, 130, 220, step]));
            assert_eq!(alone, after(&(0..=step).collect::<Vec<_>>()));
            assert_eq!(alone.clip, if step == 150 { "walk" } else { "stand" });
        }
    }
}
