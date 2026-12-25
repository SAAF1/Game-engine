//! Draws the people of a scenario: on their feet, walking or standing at ease. The simulation says where they look.

use super::Moves;
use crate::scene::{CurrentFrame, SceneData, SceneSet};
use bevy::prelude::*;
use eng_sim::Event;

/// Put this beside the [`Model`](crate::models::Model) of a person, with the entity that follows the
/// simulation as parent. The model faces -Z, has its origin at the feet and the clips `stand` and `walk`.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct Person(pub String);

/// Slower than this is standing, m/s.
const STANDING: f64 = 0.15;
/// The `walk` clip is made for this speed, m/s.
const WALK_SPEED: f64 = 1.15;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (name_moves, lead).chain().in_set(SceneSet::Draw).run_if(resource_exists::<SceneData>));
}

#[allow(clippy::type_complexity)]
fn name_moves(mut commands: Commands, new: Query<(Entity, &Person), (Added<Person>, Without<Moves>)>) {
    for (entity, person) in &new {
        // Neighbours shouldn't breathe as one.
        let start = person.0.bytes().fold(0u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into())) % 80;
        commands.entity(entity).insert(Moves { start: f64::from(start) * 0.1, ..Moves::new("stand") });
    }
}

fn lead(data: Res<SceneData>, frame: Res<CurrentFrame>, mut people: Query<(&Person, &mut Moves)>) {
    for (person, mut moves) in &mut people {
        let speed = speed(&data.scenario.events, &person.0, frame.0.time);
        let walking = speed > STANDING;
        let clip = if walking { "walk" } else { "stand" };
        if moves.clip != clip {
            moves.clip = clip.into();
        }
        let pace = if walking { speed / WALK_SPEED } else { 1.0 };
        if moves.speed != pace {
            // Carry on from the same point of the clip.
            moves.start += frame.0.time * (moves.speed - pace);
            moves.speed = pace;
        }
    }
}

/// How fast someone walks at `time`, from what they were told to do. Where they look is in the frame.
fn speed(events: &[Event], who: &str, time: f64) -> f64 {
    let told = events.iter().rev().find_map(|event| match event {
        Event::Walk { at, character, input } if character == who && *at <= time => Some(input.walk),
        _ => None,
    });
    told.map_or(0.0, |walk| walk.with_y(0.0).length())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DVec3;
    use eng_physics::CharacterInput;

    #[test]
    fn walks_as_fast_as_last_told() {
        let walk = |at: f64, x: f64| {
            let input = CharacterInput { walk: DVec3::new(x, 0.0, 0.0), jump: false, ..Default::default() };
            Event::Walk { at, character: "man".into(), input }
        };
        let events = [walk(1.0, 1.4), walk(5.0, 0.0)];
        assert_eq!([0.5, 3.0, 6.0].map(|time| speed(&events, "man", time)), [0.0, 1.4, 0.0]);
        assert_eq!(speed(&events, "someone", 3.0), 0.0);
    }
}
