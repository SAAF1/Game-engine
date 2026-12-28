//! Deterministic WAV tour renderer for `ship.sounds.ron` and `land.sounds.ron`.
//!
//! Renders each bank through `eng_audio::Player::record` and `eng_audio::write_wav`
//! into a <= 60 s WAV tour whose combined size stays strictly under 6 MB, while
//! presenting every sound (and all 4 distinct variants of every footstep surface)
//! with clear separation and a timestamped listening guide.

use crate::analysis::{STEP_DT, analyze_recording, event_id_for_variant, listener_at, named_event};
use eng_audio::{AudioError, Bank, Open, Player, RATE, Weather, write_wav};
use std::path::Path;

/// One scheduled cue in an audio tour.
#[derive(Clone, Debug)]
pub struct TourCue {
    pub time_s: f64,
    pub sound: &'static str,
    pub variant: u64,
    pub position: [f64; 3],
    pub strength: f64,
    pub note: &'static str,
}

/// Complete schedule for one bank tour.
#[derive(Clone, Debug)]
pub struct TourPlan {
    pub name: &'static str,
    pub duration_s: f64,
    pub cues: Vec<TourCue>,
}

/// Summary returned after rendering a WAV tour.
#[derive(Clone, Debug)]
pub struct TourResult {
    pub name: &'static str,
    pub duration_s: f64,
    pub wav_bytes: u64,
    pub peak_abs: f64,
    pub clipped: bool,
    pub dropped_events: u64,
}

/// 17.0 s tour of `ship.sounds.ron` (~3.26 MB at 48 kHz 16-bit stereo).
pub fn ship_tour_plan() -> TourPlan {
    TourPlan {
        name: "ship",
        duration_s: 17.0,
        cues: vec![
            // Dry wood deck steps (all 4 variants, left-to-right stride)
            TourCue {
                time_s: 0.10,
                sound: "step-wood",
                variant: 0,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wood (variant 1/4, dry oak deck)",
            },
            TourCue {
                time_s: 0.45,
                sound: "step-wood",
                variant: 1,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wood (variant 2/4)",
            },
            TourCue {
                time_s: 0.80,
                sound: "step-wood",
                variant: 2,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wood (variant 3/4)",
            },
            TourCue {
                time_s: 1.15,
                sound: "step-wood",
                variant: 3,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wood (variant 4/4)",
            },
            // Wet wood deck steps (all 4 variants)
            TourCue {
                time_s: 1.65,
                sound: "step-wet-wood",
                variant: 0,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wet-wood (variant 1/4, wet deck splash)",
            },
            TourCue {
                time_s: 2.00,
                sound: "step-wet-wood",
                variant: 1,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wet-wood (variant 2/4)",
            },
            TourCue {
                time_s: 2.35,
                sound: "step-wet-wood",
                variant: 2,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wet-wood (variant 3/4)",
            },
            TourCue {
                time_s: 2.70,
                sound: "step-wet-wood",
                variant: 3,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-wet-wood (variant 4/4)",
            },
            // Stone quay steps (all 4 variants)
            TourCue {
                time_s: 3.25,
                sound: "step-stone",
                variant: 0,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 1/4, stone pier)",
            },
            TourCue {
                time_s: 3.60,
                sound: "step-stone",
                variant: 1,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 2/4)",
            },
            TourCue {
                time_s: 3.95,
                sound: "step-stone",
                variant: 2,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 3/4)",
            },
            TourCue {
                time_s: 4.30,
                sound: "step-stone",
                variant: 3,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 4/4)",
            },
            // Rigging, sail, hull, water, ordnance, watch bell
            TourCue {
                time_s: 4.85,
                sound: "rope-creak",
                variant: 0,
                position: [-1.4, 0.5, -1.5],
                strength: 1.0,
                note: "rope-creak (port rigging hawser)",
            },
            TourCue {
                time_s: 6.00,
                sound: "block-squeak",
                variant: 0,
                position: [1.4, 1.5, -1.5],
                strength: 1.0,
                note: "block-squeak (starboard pulley block)",
            },
            TourCue {
                time_s: 6.95,
                sound: "canvas-flap",
                variant: 0,
                position: [0.0, 2.5, -2.5],
                strength: 1.0,
                note: "canvas-flap (sail luffing overhead)",
            },
            TourCue {
                time_s: 7.90,
                sound: "hull-creak",
                variant: 0,
                position: [-1.8, -0.8, -2.5],
                strength: 1.0,
                note: "hull-creak (oak hull timbers working)",
            },
            TourCue {
                time_s: 9.45,
                sound: "wave-slap",
                variant: 0,
                position: [2.2, -1.2, -2.2],
                strength: 1.0,
                note: "wave-slap (chop against starboard planking)",
            },
            TourCue {
                time_s: 10.65,
                sound: "splash",
                variant: 0,
                position: [-2.0, -1.5, -2.5],
                strength: 1.0,
                note: "splash (heavy water entry off port bow)",
            },
            TourCue {
                time_s: 12.05,
                sound: "cannon-near",
                variant: 0,
                position: [3.0, 0.5, -10.0],
                strength: 1.0,
                note: "cannon-near (gun deck cannon at 10 m)",
            },
            TourCue {
                time_s: 13.75,
                sound: "cannon-far",
                variant: 0,
                position: [-10.0, 0.0, -16.0],
                strength: 1.0,
                note: "cannon-far (distant broadside boom)",
            },
            TourCue {
                time_s: 15.10,
                sound: "bell",
                variant: 0,
                position: [0.6, 0.8, -2.0],
                strength: 1.0,
                note: "bell (cast bronze ship's watch bell)",
            },
        ],
    }
}

/// 13.0 s tour of `land.sounds.ron` (~2.50 MB at 48 kHz 16-bit stereo).
pub fn land_tour_plan() -> TourPlan {
    TourPlan {
        name: "land",
        duration_s: 13.0,
        cues: vec![
            // Grass steps (all 4 variants)
            TourCue {
                time_s: 0.10,
                sound: "step-grass",
                variant: 0,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-grass (variant 1/4, meadow turf)",
            },
            TourCue {
                time_s: 0.45,
                sound: "step-grass",
                variant: 1,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-grass (variant 2/4)",
            },
            TourCue {
                time_s: 0.80,
                sound: "step-grass",
                variant: 2,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-grass (variant 3/4)",
            },
            TourCue {
                time_s: 1.15,
                sound: "step-grass",
                variant: 3,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-grass (variant 4/4)",
            },
            // Gravel steps (all 4 variants)
            TourCue {
                time_s: 1.65,
                sound: "step-gravel",
                variant: 0,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-gravel (variant 1/4, loose shingle)",
            },
            TourCue {
                time_s: 2.00,
                sound: "step-gravel",
                variant: 1,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-gravel (variant 2/4)",
            },
            TourCue {
                time_s: 2.35,
                sound: "step-gravel",
                variant: 2,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-gravel (variant 3/4)",
            },
            TourCue {
                time_s: 2.70,
                sound: "step-gravel",
                variant: 3,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-gravel (variant 4/4)",
            },
            // Earth steps (all 4 variants)
            TourCue {
                time_s: 3.25,
                sound: "step-earth",
                variant: 0,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-earth (variant 1/4, packed dirt)",
            },
            TourCue {
                time_s: 3.60,
                sound: "step-earth",
                variant: 1,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-earth (variant 2/4)",
            },
            TourCue {
                time_s: 3.95,
                sound: "step-earth",
                variant: 2,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-earth (variant 3/4)",
            },
            TourCue {
                time_s: 4.30,
                sound: "step-earth",
                variant: 3,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-earth (variant 4/4)",
            },
            // Stone steps (all 4 variants)
            TourCue {
                time_s: 4.85,
                sound: "step-stone",
                variant: 0,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 1/4, cobblestone)",
            },
            TourCue {
                time_s: 5.20,
                sound: "step-stone",
                variant: 1,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 2/4)",
            },
            TourCue {
                time_s: 5.55,
                sound: "step-stone",
                variant: 2,
                position: [-0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 3/4)",
            },
            TourCue {
                time_s: 5.90,
                sound: "step-stone",
                variant: 3,
                position: [0.3, -1.7, -0.5],
                strength: 1.0,
                note: "step-stone (variant 4/4)",
            },
            // Doors, latch, ladder climbing, dragged crate
            TourCue {
                time_s: 6.50,
                sound: "latch",
                variant: 0,
                position: [0.4, -0.2, -1.2],
                strength: 1.0,
                note: "latch (iron thumb latch snapping)",
            },
            TourCue {
                time_s: 7.40,
                sound: "door",
                variant: 0,
                position: [0.0, 0.0, -1.8],
                strength: 1.0,
                note: "door (heavy oak door closing)",
            },
            TourCue {
                time_s: 8.55,
                sound: "ladder-rung",
                variant: 0,
                position: [-0.2, -0.5, -1.2],
                strength: 1.0,
                note: "ladder-rung (climb step 1)",
            },
            TourCue {
                time_s: 9.10,
                sound: "ladder-rung",
                variant: 1,
                position: [0.2, -0.1, -1.2],
                strength: 1.0,
                note: "ladder-rung (climb step 2)",
            },
            TourCue {
                time_s: 9.65,
                sound: "ladder-rung",
                variant: 2,
                position: [-0.2, 0.3, -1.2],
                strength: 1.0,
                note: "ladder-rung (climb step 3)",
            },
            TourCue {
                time_s: 10.60,
                sound: "crate-dragged",
                variant: 0,
                position: [-1.0, -1.0, -1.8],
                strength: 1.0,
                note: "crate-dragged (heavy crate scraped across floor)",
            },
        ],
    }
}

/// Renders a `TourPlan` using `bank` via `Player::record` and writes a 48 kHz 16-bit stereo WAV file.
pub fn render_tour(bank: &Bank, plan: &TourPlan, out_path: &Path) -> Result<TourResult, AudioError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| AudioError::Output(e.to_string()))?;
    }
    let mut player = Player::record(bank.clone())?;
    let listener = listener_at(0.0, 0.0, 0.0);
    let weather = Weather::default();

    let total_steps = (plan.duration_s / STEP_DT).round() as usize;
    let scheduled: Vec<(usize, &TourCue)> =
        plan.cues.iter().map(|c| ((c.time_s / STEP_DT).round() as usize, c)).collect();

    let mut events = Vec::new();
    for step in 0..total_steps {
        events.clear();
        for (idx, &(cue_step, cue)) in scheduled.iter().enumerate() {
            if cue_step == step {
                let variant_count = match &bank.sounds[cue.sound].samples {
                    eng_audio::Samples::Made { variants, .. } => u64::from(*variants),
                    eng_audio::Samples::Files(files) => files.len() as u64,
                };
                let id = event_id_for_variant((step as u64) * 1000 + (idx as u64) * 17 + 1, cue.variant, variant_count);
                events.push(named_event(
                    id,
                    cue.sound,
                    cue.position[0],
                    cue.position[1],
                    cue.position[2],
                    cue.strength,
                ));
            }
        }
        player.step(&listener, &events, &weather, &Open)?;
    }

    let recording = player.recording();
    write_wav(out_path, recording)?;
    let wav_bytes = std::fs::metadata(out_path).map_err(|e| AudioError::Output(e.to_string()))?.len();
    let metrics = analyze_recording(recording, RATE);

    Ok(TourResult {
        name: plan.name,
        duration_s: metrics.duration_s,
        wav_bytes,
        peak_abs: metrics.peak_abs,
        clipped: metrics.clipped,
        dropped_events: player.dropped(),
    })
}

/// Formats a markdown timestamped listening guide for a `TourPlan`.
pub fn format_listening_guide(plan: &TourPlan) -> String {
    let mut out = String::new();
    out.push_str("| Time (s) | Sound | Notes |\n|---:|---|---|\n");
    for cue in &plan.cues {
        out.push_str(&format!("| `{:5.2}` | `{}` | {} |\n", cue.time_s, cue.sound, cue.note));
    }
    out
}
