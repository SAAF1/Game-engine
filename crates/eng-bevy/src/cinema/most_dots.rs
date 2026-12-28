//! Never draws more dots than a screen of a certain size has.

use super::{finish::Finish, join::DrawnShare};
use bevy::{
    camera::{CameraUpdateSystems, NormalizedRenderTarget, RenderTarget},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        camera::MipBias,
        view::{ExtractedWindow, create_surfaces},
    },
    window::PrimaryWindow,
};

/// The finished picture has at most this many dots, however large the window is, and is stretched to the rest.
/// A Mac's screen stretches it for nothing. Elsewhere only the scene is drawn with fewer, and built up to every dot.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MostDots(pub Option<u32>);

impl MostDots {
    /// As many as a window of 2560 x 1440.
    pub const WINDOW: Self = Self(Some(2560 * 1440));

    /// `full` or, if that is too much, a smaller picture of the same shape.
    fn within(self, full: UVec2) -> UVec2 {
        let dots = full.as_vec2().element_product();
        match self.0 {
            Some(most) if dots > most as f32 => {
                (full.as_vec2() * (most as f32 / dots).sqrt()).floor().as_uvec2().max(UVec2::ONE)
            }
            _ => full,
        }
    }

    /// How large the finished picture is.
    pub(super) fn finished(self, full: UVec2) -> UVec2 {
        if STRETCHES { self.within(full) } else { full }
    }

    /// How much narrower than the finished picture the one is that the drawn share counts from.
    pub(super) fn narrower(self, full: UVec2) -> f32 {
        self.within(full).x as f32 / self.finished(full).x as f32
    }
}

/// Whether the system enlarges a picture that is smaller than its window. Vulkan demands the window's own size.
const STRETCHES: bool = cfg!(target_os = "macos");

pub(super) struct MostDotsPlugin;

impl Plugin for MostDotsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MostDots>()
            .add_systems(PostUpdate, shrink_target.after(CameraUpdateSystems).before(super::last::fit_glow));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        if STRETCHES {
            render
                .init_resource::<MostDots>()
                .add_systems(ExtractSchedule, extract)
                .add_systems(Render, shrink_window.after(RenderSystems::ExtractCommands).before(create_surfaces));
        }
    }
}

/// Textures stay as sharp as the finished picture needs them, and the picture as sharp as with every dot.
pub(super) fn tune(finish: Option<Mut<Finish>>, bias: Option<Mut<MipBias>>, before: f32, now: f32) {
    if let Some(mut finish) = finish {
        finish.sharpness += DrawnShare(now).sharpness() - DrawnShare(before).sharpness();
    }
    if let Some(mut bias) = bias {
        bias.0 = now.log2() - 1.0;
    }
}

/// Bevy takes a camera's size from the window.
fn shrink_target(
    most: Res<MostDots>,
    mut cameras: Query<(&mut Camera, &RenderTarget)>,
    windows: Query<&Window>,
    primary: Query<Entity, With<PrimaryWindow>>,
) {
    for (mut camera, target) in &mut cameras {
        let Some(NormalizedRenderTarget::Window(window)) = target.normalize(primary.iter().next()) else { continue };
        let Ok(window) = windows.get(window.entity()) else { continue };
        let full = window.physical_size();
        let size = most.finished(full);
        if size != full && camera.computed.target_info.as_ref().is_some_and(|info| info.physical_size != size) {
            let info = camera.computed.target_info.as_mut().unwrap();
            info.physical_size = size;
            // Places in the window stay the same.
            info.scale_factor = window.scale_factor() * size.x as f32 / full.x as f32;
        }
    }
}

fn extract(from: Extract<Res<MostDots>>, mut into: ResMut<MostDots>) {
    *into = **from;
}

/// How large the window's pictures were last time.
#[derive(Component)]
struct Shrunk(UVec2);

/// Bevy sets it to the window's own size again before each picture.
fn shrink_window(
    mut commands: Commands,
    most: Res<MostDots>,
    mut windows: Query<(Entity, &mut ExtractedWindow, Option<&Shrunk>)>,
) {
    for (entity, mut window, shrunk) in &mut windows {
        let full = UVec2::new(window.physical_width, window.physical_height);
        let size = most.finished(full);
        if size == full && shrunk.is_none() {
            continue;
        }
        (window.physical_width, window.physical_height) = size.into();
        window.size_changed = shrunk.is_none_or(|before| before.0 != size);
        commands.entity(entity).insert(Shrunk(size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_screen_gets_no_more_dots_than_a_window() {
        let most = MostDots::WINDOW;
        let (window, full) = (UVec2::new(2560, 1440), UVec2::new(3456, 2168));
        assert_eq!(most.within(window), window);
        let less = most.within(full);
        assert!(less.element_product() <= 2560 * 1440 && less.element_product() > 3_670_000, "{less}");
        assert!((less.x as f32 / less.y as f32 - 3456.0 / 2168.0).abs() < 0.002, "{less}");
        assert_eq!(MostDots(None).within(full), full);
        // Whoever stretches it, the scene has as many dots.
        let wide = most.finished(full).x as f32 * most.narrower(full);
        assert!((wide - less.x as f32).abs() < 0.01);
    }
}
