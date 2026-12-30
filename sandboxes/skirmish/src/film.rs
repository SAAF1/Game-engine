//! Cameras that follow a battle once it is known how it went.

use crate::captain::Seen;
use eng_core::*;
use eng_sim::{Camera, CameraKey, Follow};

/// How the battle stood at one moment.
pub struct Moment {
    pub at: f64,
    pub ships: Vec<Seen>,
}

/// Looks at the two that fight each other: from beside them, as from another ship, from above, and over the shoulder of
/// each side.
pub fn cameras(moments: &[Moment]) -> Vec<Camera> {
    let mut last = DVec3::ZERO;
    let mut raw = Vec::new();
    for moment in moments {
        let ships = &moment.ships;
        let pairs = (0..ships.len()).flat_map(|a| (0..ships.len()).map(move |b| (a, b)));
        let far = |(a, b): &(usize, usize)| {
            let beaten = f64::from(u8::from(ships[*a].beaten) + u8::from(ships[*b].beaten));
            (ships[*a].place - ships[*b].place).length() + beaten * 60.0
        };
        let pair = pairs.filter(|(a, b)| ships[*a].side < ships[*b].side).min_by(|a, b| far(a).total_cmp(&far(b)));
        let Some((a, b)) = pair else { continue };
        let (a, b) = (ships[a].place.with_y(0.0), ships[b].place.with_y(0.0));
        // Across the line between them, on the side where it was before.
        let across = (b - a).cross(DVec3::Y).normalize_or(DVec3::X);
        let across = if across.dot(last) < 0.0 { -across } else { across };
        last = across;
        raw.push((moment.at, [a, b, across]));
    }
    if raw.is_empty() {
        return Vec::new();
    }
    // Slow like something heavy: the mean of some seconds before and after.
    let smooth = |i: usize| {
        let window = &raw[i.saturating_sub(6)..(i + 7).min(raw.len())];
        [0, 1, 2].map(|part| window.iter().map(|(_, all)| all[part]).sum::<DVec3>() / window.len() as f64)
    };
    let film = |name: &str, place: &dyn Fn(DVec3, DVec3, DVec3) -> (DVec3, DVec3)| {
        let key = |i: usize| {
            let [a, b, across] = smooth(i);
            let (position, look_at) = place(a, b, across.normalize_or(DVec3::X));
            CameraKey { at: raw[i].0, position, look_at, fov_deg: 50.0 }
        };
        let path: Vec<CameraKey> = (0..raw.len()).map(key).collect();
        let (position, look_at) = (path[0].position, path[0].look_at);
        Camera { name: name.into(), follow: Follow::World, position, look_at, fov_deg: 50.0, path }
    };
    let beside = |back: f64, share: f64, up: f64, look: f64| {
        move |a: DVec3, b: DVec3, across: DVec3| {
            let (middle, apart) = ((a + b) / 2.0, (b - a).length());
            (middle + across * (back + share * apart) + DVec3::Y * (up + 0.05 * apart), middle + DVec3::Y * look)
        }
    };
    // Behind one of them and a little to the side, with the other beyond her.
    let shoulder = |own: DVec3, other: DVec3, across: DVec3| {
        let way = (other - own).normalize_or(DVec3::X);
        (own - way * 24.0 + across * 20.0 + DVec3::Y * 8.0, own.lerp(other, 0.4) + DVec3::Y * 7.0)
    };
    vec![
        film("beside", &beside(25.0, 0.5, 3.0, 9.0)),
        film("above", &beside(50.0, 0.7, 45.0, 0.0)),
        film("from side 0", &shoulder),
        film("from side 1", &|a, b, across| shoulder(b, a, across)),
    ]
}
