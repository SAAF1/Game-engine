//! The fixed benchmark: every camera of a scenario for a few seconds, then a text report to paste in chat.

use crate::{
    look::Look,
    models::SceneStatus,
    scene::{ActiveCamera, SceneData, SceneSet},
    stats::{LastStats, Stats},
};
use bevy::{prelude::*, render::renderer::RenderAdapterInfo, time::Real, window::PrimaryWindow};
use std::{fmt::Write, path::PathBuf};

/// Before each measurement, so that shaders and textures are ready.
const SETTLE: f32 = 2.0;

pub struct Benchmark {
    pub report: PathBuf,
    /// Measured per camera.
    pub seconds: f32,
    /// What is played, for the report.
    pub scene: String,
}

#[derive(Resource)]
struct Bench {
    scene: String,
    report: PathBuf,
    seconds: f32,
    camera: usize,
    elapsed: f32,
    frames: Vec<f32>,
    results: Vec<(String, Vec<f32>, Stats)>,
}

impl Plugin for Benchmark {
    fn build(&self, app: &mut App) {
        app.insert_resource(Bench {
            scene: self.scene.clone(),
            report: self.report.clone(),
            seconds: self.seconds,
            camera: 0,
            elapsed: 0.0,
            frames: Vec::new(),
            results: Vec::new(),
        })
        .add_systems(Update, measure.before(SceneSet::Camera));
    }
}

#[allow(clippy::too_many_arguments)]
fn measure(
    mut bench: ResMut<Bench>,
    time: Res<Time<Real>>,
    data: Res<SceneData>,
    status: Res<SceneStatus>,
    stats: Res<LastStats>,
    look: Res<Look>,
    adapter: Res<RenderAdapterInfo>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    match &*status {
        SceneStatus::Ready => {}
        SceneStatus::Loading => return,
        SceneStatus::Failed(problem) => {
            eprintln!("the scene can't be drawn: {problem}");
            exit.write(AppExit::error());
            return;
        }
    }
    let bench = &mut *bench;
    let Some(camera) = data.scenario.cameras.get(bench.camera) else {
        let mut text = format!(
            "Benchmark\nscene: {}\nmodels missing, drawn as collision shapes: {}\ncommit: {}\nsystem: {} {}\ngraphics: {} ({}, {:?})\npicture: {} x {}, {:?}, {:?}\n",
            bench.scene,
            if data.stand_ins.is_empty() { "none".into() } else { data.stand_ins.join(", ") },
            option_env!("ENG_COMMIT").unwrap_or("unknown"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            adapter.name,
            adapter.backend,
            adapter.device_type,
            window.physical_width(),
            window.physical_height(),
            look.quality,
            look.light,
        );
        if format!("{:?}", adapter.device_type) == "Cpu" {
            text += "NOT A SPEED MEASUREMENT: this machine draws without a graphics card.\n";
        }
        for (name, frames, stats) in &mut bench.results {
            text += &describe(name, frames, stats, look.quality);
        }
        print!("{text}");
        exit.write(match std::fs::write(&bench.report, &text) {
            Ok(()) => {
                println!("saved in {}", bench.report.display());
                AppExit::Success
            }
            Err(error) => {
                eprintln!("{}: {error}", bench.report.display());
                AppExit::error()
            }
        });
        return;
    };
    if bench.elapsed == 0.0 {
        commands.insert_resource(ActiveCamera(camera.name.clone()));
    }
    bench.elapsed += time.delta_secs().max(f32::EPSILON);
    if bench.elapsed > SETTLE {
        bench.frames.push(time.delta_secs() * 1000.0);
    }
    if bench.elapsed > SETTLE + bench.seconds {
        bench.results.push((camera.name.clone(), std::mem::take(&mut bench.frames), stats.get()));
        bench.camera += 1;
        bench.elapsed = 0.0;
    }
}

/// `frames` are in milliseconds.
fn describe(name: &str, frames: &mut [f32], stats: &Stats, quality: crate::look::Quality) -> String {
    frames.sort_by(f32::total_cmp);
    let share = |part: f32| frames[((frames.len() - 1) as f32 * part).round() as usize];
    let mean = frames.iter().sum::<f32>() / frames.len() as f32;
    let mut text = format!("\ncamera {name}: {:.1} FPS on average, {} frames\n", 1000.0 / mean, frames.len());
    let (half, most, nearly, worst) = (share(0.5), share(0.95), share(0.99), share(1.0));
    writeln!(text, "  frame time: median {half:.1} ms, 95% {most:.1}, 99% {nearly:.1}, worst {worst:.1}").unwrap();
    let Stats { view, shadows, texture_bytes } = stats;
    let megabytes = *texture_bytes as f64 / (1 << 20) as f64;
    writeln!(
        text,
        "  triangles {} + {} in shadows, draws {} + {}, textures {megabytes:.1} MB",
        view.triangles, shadows.triangles, view.draws, shadows.draws
    )
    .unwrap();
    let over = stats.over_budget(quality);
    let verdict = if over.is_empty() { "within budget".into() } else { format!("OVER BUDGET: {}", over.join("; ")) };
    writeln!(text, "  {verdict}").unwrap();
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{look::Quality, stats::Cost};

    #[test]
    fn a_report_shows_slow_frames_and_broken_budgets() {
        let mut frames = vec![10.0; 99];
        frames.insert(0, 110.0);
        let stats = Stats { view: Cost { triangles: 500_000, draws: 10 }, ..Stats::default() };
        let text = describe("deck", &mut frames, &stats, Quality::Low);
        assert!(text.contains("90.9 FPS") && text.contains("median 10.0 ms") && text.contains("worst 110.0"), "{text}");
        assert!(text.contains("OVER BUDGET: 500000 triangles, budget 400000"), "{text}");
        assert!(describe("deck", &mut frames, &stats, Quality::Medium).contains("within budget"));
    }
}
