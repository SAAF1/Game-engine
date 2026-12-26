//! Draws the people of a scenario: on their feet, facing where they walk, standing at ease otherwise.

use super::{Gaze, Moves};
use crate::scene::{CurrentFrame, SceneData, SceneSet};
use bevy::prelude::*;
use eng_core::{DVec3, Pose};
use eng_physics::Layer;
use eng_sim::{Event, Named};

/// Put this beside the [`Model`](crate::models::Model) of a person, with the entity that follows the
/// simulation as parent. The model faces -Z, has its origin at the feet and the clips `stand` and `walk`.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct Person(pub String);

/// Slower than this is standing, m/s.
const STANDING: f64 = 0.15;
/// Seconds to turn round.
const TURN: f64 = 0.6;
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
        commands
            .entity(entity)
            .insert((Gaze::Idle(start), Moves { start: f64::from(start) * 0.1, ..Moves::new("stand") }));
    }
}

fn lead(data: Res<SceneData>, frame: Res<CurrentFrame>, mut people: Query<(&Person, &mut Transform, &mut Moves)>) {
    for (person, mut place, mut moves) in &mut people {
        let Some(feet) = frame.0.characters.iter().find(|c| c.name == person.0) else { continue };
        let (now, start) = ships(&data, &frame, feet.value.position);
        let way = facing(&data.scenario.events, &person.0, frame.0.time);
        // Without any walking he looks to where the ship is going. After it he turns along with her.
        let turned = now.map_or(0.0, |ship| yaw(ship.rotation * DVec3::NEG_Z));
        let angle = match way {
            None => turned,
            Some(way) => way.angle + turned - now.and(start).map_or(0.0, |ship| yaw(ship.rotation * DVec3::NEG_Z)),
        };
        place.rotation = Quat::from_rotation_y(angle as f32);
        let speed = way.map_or(0.0, |way| way.speed);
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

/// The hull he is on now, and the same hull when the scene began.
fn ships(data: &SceneData, frame: &CurrentFrame, feet: DVec3) -> (Option<Pose>, Option<Pose>) {
    let on = |ship: &Named<Pose>| {
        let at = ship.value.rotation.inverse() * (feet - ship.value.position);
        (at.y > -5.0 && at.y < 60.0).then(|| at.with_y(0.0).length()).filter(|far| *far < 40.0)
    };
    let hull = |name: &str| data.scenario.objects.iter().find(|o| o.name == name && o.body.layer == Layer::Hull);
    let nearest = frame
        .0
        .objects
        .iter()
        .filter_map(|ship| Some((ship, hull(&ship.name)?, on(ship)?)))
        .min_by(|a, b| a.2.total_cmp(&b.2));
    nearest.map_or((None, None), |(ship, began, _)| (Some(ship.value), Some(began.body.pose)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    /// Round the vertical from -Z towards -X.
    angle: f64,
    speed: f64,
}

/// Where someone looks and how fast they walk at `time`, from what they were told to do.
fn facing(events: &[Event], who: &str, time: f64) -> Option<Way> {
    let mut last: Option<Way> = None;
    for event in events {
        let Event::Walk { at, character, input } = event else { continue };
        if character != who || *at > time {
            continue;
        }
        let speed = input.walk.with_y(0.0).length();
        let before = last.map(|way| way.angle);
        let angle = if speed > STANDING { yaw(input.walk) } else { before.unwrap_or(0.0) };
        let part = ((time - at) / TURN).clamp(0.0, 1.0);
        let eased = part * part * (3.0 - 2.0 * part);
        let from = before.unwrap_or(angle);
        last = Some(Way { angle: from + nearest_turn(angle - from) * eased, speed });
    }
    last
}

fn yaw(way: DVec3) -> f64 {
    f64::atan2(-way.x, -way.z)
}

/// The same turn, but never more than half way round.
fn nearest_turn(angle: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DQuat;
    use eng_physics::CharacterInput;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn walk(at: f64, x: f64, z: f64) -> Event {
        let input = CharacterInput { walk: DVec3::new(x, 0.0, z), jump: false, ..Default::default() };
        Event::Walk { at, character: "man".into(), input }
    }

    #[test]
    fn turns_to_where_he_walks_and_stays_so() {
        let events = [walk(1.0, 0.0, -1.0), walk(5.0, 1.0, 0.0), walk(8.0, 0.0, 0.0)];
        assert_eq!(facing(&events, "man", 0.5), None);
        assert_eq!(facing(&events, "someone", 9.0), None);
        assert!(facing(&events, "man", 3.0).unwrap().angle.abs() < 1e-9);
        let half = facing(&events, "man", 5.0 + TURN / 2.0).unwrap();
        assert!((half.angle + FRAC_PI_2 / 2.0).abs() < 1e-9 && half.speed == 1.0);
        let after = facing(&events, "man", 10.0).unwrap();
        assert!((after.angle + FRAC_PI_2).abs() < 1e-9 && after.speed == 0.0);
    }

    #[test]
    fn angles_match_the_engine() {
        for way in [DVec3::X, DVec3::NEG_X, DVec3::Z, DVec3::new(0.6, 0.0, -0.8)] {
            assert!((DQuat::from_rotation_y(yaw(way)) * DVec3::NEG_Z).distance(way) < 1e-9);
        }
        assert!((nearest_turn(1.5 * PI) + 0.5 * PI).abs() < 1e-9);
    }
}
