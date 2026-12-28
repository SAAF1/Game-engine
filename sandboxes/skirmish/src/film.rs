//! Cameras that follow a battle once it is known how it went.

use crate::captain::Seen;
use eng_core::*;
use eng_sim::{Camera, CameraKey, Follow};

/// How the battle stood at one moment.
pub struct Moment {
    pub at: f64,
    pub ships: Vec<Seen>,
}

/// Looks at the two that fight each other from beside them, as from another ship, and from above.
pub fn cameras(moments: &[Moment]) -> Vec<Camera> {
    let mut last = DVec3::ZERO;
    let mut raw = Vec::new();
    for moment in moments {
        let ships = &moment.ships;
        let pairs = (0..ships.len()).flat_map(|a| (a + 1..ships.len()).map(move |b| (a, b)));
        let far = |(a, b): &(usize, usize)| {
            let beaten = f64::from(u8::from(ships[*a].beaten) + u8::from(ships[*b].beaten));
            (ships[*a].place - ships[*b].place).length() + beaten * 60.0
        };
        let pair = pairs.filter(|(a, b)| ships[*a].side != ships[*b].side).min_by(|a, b| far(a).total_cmp(&far(b)));
        let Some((a, b)) = pair else { continue };
        let middle = ((ships[a].place + ships[b].place) / 2.0).with_y(0.0);
        let between = (ships[b].place - ships[a].place).with_y(0.0);
        // Across the line between them, on the side where it was before.
        let across = between.cross(DVec3::Y).normalize_or(DVec3::X);
        let across = if across.dot(last) < 0.0 { -across } else { across };
        last = across;
        raw.push((moment.at, middle, across, between.length()));
    }
    // Slow like something heavy: the mean of some seconds before and after.
    let smooth = |i: usize| {
        let window = &raw[i.saturating_sub(6)..(i + 7).min(raw.len())];
        let mean =
            |f: fn(&(f64, DVec3, DVec3, f64)) -> DVec3| window.iter().map(f).sum::<DVec3>() / window.len() as f64;
        (mean(|m| m.1), mean(|m| m.2).normalize_or(DVec3::X), mean(|m| DVec3::X * m.3).x)
    };
    let film = |name: &str, back: f64, share: f64, up: f64, look: f64, fov_deg: f64| {
        let path: Vec<CameraKey> = (0..raw.len())
            .map(|i| {
                let (middle, across, apart) = smooth(i);
                let position = middle + across * (back + share * apart) + DVec3::Y * (up + 0.1 * apart);
                CameraKey { at: raw[i].0, position, look_at: middle + DVec3::Y * look, fov_deg }
            })
            .collect();
        let (position, look_at) = path.first().map_or((DVec3::X, DVec3::ZERO), |key| (key.position, key.look_at));
        Camera { name: name.into(), follow: Follow::World, position, look_at, fov_deg, path }
    };
    if raw.is_empty() {
        return Vec::new();
    }
    vec![film("beside", 45.0, 0.6, 4.0, 7.0, 50.0), film("above", 50.0, 0.7, 45.0, 0.0, 50.0)]
}
