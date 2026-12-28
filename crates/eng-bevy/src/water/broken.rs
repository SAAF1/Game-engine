//! Crests of the open sea that really break near the eye, instead of white painted on by a pattern: `eng_ocean`'s
//! breaking sea and the patch over it, for the shader. Off unless [`OneWater`] says so.
//!
//! What breaks follows from the sea and the time alone, so a picture of any moment shows the same water, however it was
//! reached: after a jump the last [`REPLAYED`] seconds are worked out again.

use super::{
    Prepared,
    spray::{AllTorn, MOST_LUMPS, Torn},
    update,
};
use crate::scene::{CurrentFrame, Origin, SceneCamera, SceneSet};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use eng_ocean::{
    SeaState,
    breaking::{BreakingSea, Change, Crests, Watched, whitecap_coverage},
    lumps::Lump,
    patch::{Laid, Patch, SIDE, WIDE},
};
use half::f16;

/// Whether crests break off the open sea near the eye, fly and leave their foam there. `--one-water` of
/// `cargo xtask shot` and `view` turns it on.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct OneWater(pub bool);

/// Seconds before a picture that still show in it. Foam older than that is too thin.
const REPLAYED: f64 = 15.0;
/// How far from the eye crests are looked for, metres. The patch fades out before its edge, see the shader.
const REACH: f32 = 72.0;
/// Seconds after a lump landed in which some of its pieces are still in the air.
const HANGS: f64 = 1.3;
/// Metres that the eye can move in one picture before everything is worked out again.
const JUMP: f64 = 30.0;

#[derive(Resource)]
pub(super) struct Broken {
    sea: BreakingSea,
    patch: Patch,
    middle: [f64; 2],
    /// Lumps of the last seconds with when they land. Fine pieces hang in the air for longer than the lump itself.
    torn: Vec<(Lump, f64)>,
    pub picture: Handle<Image>,
}

impl Broken {
    /// `None` for a sea that never breaks, or that no wind made: how much of those breaks nobody has measured.
    pub fn new(sea: &SeaState, images: &mut Assets<Image>) -> Option<Self> {
        let crests = Crests::new(sea, whitecap_coverage(sea.wind.as_ref()?.wind_speed_10m))?;
        let picture = images.add(picture(SIDE as u32, vec![0; SIDE * SIDE * 8]));
        Some(Self {
            sea: BreakingSea::new(crests),
            patch: Patch::new([0.0; 2], 0.0),
            middle: [0.0; 2],
            torn: Vec::new(),
            picture,
        })
    }

    /// Goes on to `time`, seen from `eye`. Says whether anything changed.
    fn go_on(&mut self, eye: [f64; 2], time: f64) -> bool {
        let known = self.sea.time();
        let moved = (eye[0] - self.middle[0]).hypot(eye[1] - self.middle[1]);
        let mut now = match known {
            Some(known) if time >= known && time < known + 0.5 * REPLAYED && moved < JUMP => known,
            _ => {
                self.sea = BreakingSea::new(self.sea.crests.clone());
                self.patch = Patch::new(eye, time - REPLAYED);
                self.torn.clear();
                time - REPLAYED
            }
        };
        if known == Some(time) && moved == 0.0 {
            return false;
        }
        self.middle = eye;
        self.patch.follow(eye);
        let wind = self.sea.crests.wind();
        let watched = [Watched { x: eye[0], z: eye[1], reach: f64::from(REACH) }];
        loop {
            now = (now + 1.0).min(time);
            for change in self.sea.go_on(&watched, now) {
                self.patch.add(&change, [wind.x, wind.z]);
                if let Change::Tore { lump, lands, .. } = change {
                    self.torn.push((lump, lands));
                }
            }
            self.patch.go_on(now, &self.sea.flying());
            if now >= time {
                self.torn.retain(|(_, lands)| lands + HANGS > time);
                return true;
            }
        }
    }

    /// Where the patch's picture lies, and its middle, in Bevy's space. Then how far it reaches.
    pub fn place(&self, origin: &Origin) -> (Vec4, f32) {
        let first = [origin.0.x, origin.0.z].map(|o| (o / WIDE).rem_euclid(1.0) as f32);
        let middle = [self.middle[0] - origin.0.x, self.middle[1] - origin.0.z].map(|m| m as f32);
        (Vec4::new(first[0], first[1], middle[0], middle[1]), REACH)
    }

    /// The nearest lumps in the air, for [`super::spray`].
    pub fn torn(&self, origin: &Origin, time: f64) -> AllTorn {
        let mut near: Vec<_> = self.torn.iter().collect();
        let away = |lump: &Lump| (lump.place.x - self.middle[0]).hypot(lump.place.z - self.middle[1]);
        near.sort_by(|a, b| away(&a.0).total_cmp(&away(&b.0)));
        near.truncate(MOST_LUMPS);
        let term = |(lump, lands): &(Lump, f64)| Torn {
            place: (lump.place - origin.0).as_vec3().extend((time - lump.born) as f32),
            speed: lump.speed.as_vec3().extend(lump.drag as f32),
            reach: lump.reach.as_vec3().extend(lump.size() as f32),
            wind: lump.wind.as_vec3().extend((lump.seed % 4096) as f32),
            lands: Vec4::new((lands - lump.born) as f32, lump.spread as f32, 0.0, 0.0),
        };
        let lumps = std::array::from_fn(|i| near.get(i).map_or_else(Torn::default, |lump| term(lump)));
        AllTorn { lumps, count: near.len() as u32 }
    }

    /// Metres that anything stands above or below the waves.
    pub fn highest(&self) -> f32 {
        self.patch.highest()
    }
}

pub(super) fn picture(side: u32, data: Vec<u8>) -> Image {
    let size = Extent3d { width: side, height: side, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba16Float, RenderAssetUsages::default())
}

fn encoded(squares: &[Laid]) -> Vec<u8> {
    squares.iter().flat_map(|s| [s[0], s[1], s[2], 0.0]).flat_map(|v| f16::from_f32(v).to_le_bytes()).collect()
}

fn go_on(
    broken: Option<ResMut<Broken>>,
    frame: Res<CurrentFrame>,
    origin: Res<Origin>,
    camera: Query<&Transform, With<SceneCamera>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mut broken), Some(place)) = (broken, camera.iter().next()) else { return };
    let eye = place.translation.as_dvec3() + origin.0;
    if broken.go_on([eye.x, eye.z], frame.0.time)
        && let Some(mut image) = images.get_mut(&broken.picture)
    {
        image.data = Some(encoded(broken.patch.squares()));
    }
}

pub(super) struct BrokenPlugin;

impl Plugin for BrokenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OneWater>()
            .add_systems(Update, go_on.before(update).in_set(SceneSet::Draw).run_if(resource_exists::<Prepared>));
    }
}
