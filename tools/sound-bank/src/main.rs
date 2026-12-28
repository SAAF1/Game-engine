//! CLI for analyzing, verifying, and rendering tours of `ship.sounds.ron` and `land.sounds.ron`.
//!
//! Usage:
//!   cargo run -- analyze        # Print measured acoustic tables & physics ratio checks for both banks
//!   cargo run -- verify         # Exit non-zero if any target or physics ratio check fails
//!   cargo run -- tours          # Render tours/ship-tour.wav and tours/land-tour.wav + listening guide
//!   cargo run -- all            # Run analyze + verify + tours (default)

use eng_audio::Bank;
use sound_bank::analysis::analyze_sound_variants;
use sound_bank::compare::{AcousticTarget, compare_against_target, land_targets, mean_metrics, ship_targets};
use sound_bank::physics::{RatioSpec, check_measured_ratios, check_recipe_ratios, land_ratio_specs, ship_ratio_specs};
use sound_bank::tour::{format_listening_guide, land_tour_plan, render_tour, ship_tour_plan};
use std::path::{Path, PathBuf};

fn root_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn run_bank_analysis(
    label: &str,
    bank_path: &Path,
    targets: &[AcousticTarget],
    ratio_specs: &[RatioSpec],
) -> Result<bool, Box<dyn std::error::Error>> {
    let bank = Bank::load(bank_path)?;
    println!("=== {label} ({}) ===", bank_path.display());
    println!(
        "{:<16} {:>7} {:>9} {:>9} {:>7} {:>8} {:>9} {:>9} {:>8}  Status",
        "Sound", "T60(s)", "Cent(Hz)", "Loud(dB)", "Peak", "VarSprd", "SpecDiff", "WaveDiff", "TopHz"
    );

    let mut all_ok = true;
    let mut reports = std::collections::BTreeMap::new();
    for (idx, target) in targets.iter().enumerate() {
        let report = analyze_sound_variants(&bank, &target.sound, 1.0, 1000 + (idx as u64) * 500)?;
        let (fade, centroid, loudness, peak, _hf) = mean_metrics(&report.metrics);
        let top_hz =
            report.metrics[0].strongest_tones.first().map_or_else(|| "-".to_string(), |p| format!("{:.0}", p.hz));
        let cmp = compare_against_target(&report, target);
        if !cmp.passed {
            all_ok = false;
        }
        let status = if cmp.passed { "OK".to_string() } else { format!("FAIL: {}", cmp.failures.join("; ")) };
        println!(
            "{:<16} {:>7.3} {:>9.1} {:>9.1} {:>7.3} {:>7.2}dB {:>7.2}dB {:>9.3} {:>8}  {status}",
            target.sound,
            fade,
            centroid,
            loudness,
            peak,
            report.loudness_spread_db,
            report.min_spectral_distance_db,
            report.min_waveform_dissimilarity,
            top_hz,
        );
        reports.insert(target.sound.clone(), report);
    }

    println!("\n--- Published Modal Ratio Verification ({label}) ---");
    for spec in ratio_specs {
        let sound = &bank.sounds[&spec.sound];
        let recipe_res = check_recipe_ratios(sound, spec);
        let report = &reports[&spec.sound];
        let measured_res = check_measured_ratios(&report.metrics[0], spec);
        let ok = recipe_res.passed && measured_res.passed;
        if !ok {
            all_ok = false;
        }
        println!(
            "{:<14} recipe_max_err={:>5.2}% ({})  fft_max_err={:>5.2}% ({})  [{}]",
            spec.sound,
            recipe_res.max_rel_err * 100.0,
            if recipe_res.passed { "OK" } else { "FAIL" },
            measured_res.max_rel_err * 100.0,
            if measured_res.passed { "OK" } else { "FAIL" },
            spec.source,
        );
    }
    println!();
    Ok(all_ok)
}

fn run_tours(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let ship_bank = Bank::load(&root.join("banks/ship.sounds.ron"))?;
    let land_bank = Bank::load(&root.join("banks/land.sounds.ron"))?;

    let ship_plan = ship_tour_plan();
    let land_plan = land_tour_plan();

    let ship_wav = root.join("tours/ship-tour.wav");
    let land_wav = root.join("tours/land-tour.wav");

    let ship_res = render_tour(&ship_bank, &ship_plan, &ship_wav)?;
    let land_res = render_tour(&land_bank, &land_plan, &land_wav)?;
    let total_bytes = ship_res.wav_bytes + land_res.wav_bytes;

    println!("=== Rendered WAV Tours ===");
    println!(
        "ship-tour.wav: {:.2} s, {} bytes ({:.2} MB), peak={:.3}, clipped={}, dropped={}",
        ship_res.duration_s,
        ship_res.wav_bytes,
        ship_res.wav_bytes as f64 / 1_000_000.0,
        ship_res.peak_abs,
        ship_res.clipped,
        ship_res.dropped_events,
    );
    println!(
        "land-tour.wav: {:.2} s, {} bytes ({:.2} MB), peak={:.3}, clipped={}, dropped={}",
        land_res.duration_s,
        land_res.wav_bytes,
        land_res.wav_bytes as f64 / 1_000_000.0,
        land_res.peak_abs,
        land_res.clipped,
        land_res.dropped_events,
    );
    println!(
        "Combined size: {} bytes ({:.2} MB / {:.2} MiB; limit <= 6.00 MB)",
        total_bytes,
        total_bytes as f64 / 1_000_000.0,
        total_bytes as f64 / (1024.0 * 1024.0),
    );
    println!("\nShip Listening Guide:\n{}", format_listening_guide(&ship_plan));
    println!("Land Listening Guide:\n{}", format_listening_guide(&land_plan));

    if ship_res.clipped || land_res.clipped || total_bytes > 6_000_000 {
        return Err("tour violated clipping or 6 MB combined size limit".into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let root = root_dir();
    let ship_path = root.join("banks/ship.sounds.ron");
    let land_path = root.join("banks/land.sounds.ron");

    match cmd.as_str() {
        "analyze" => {
            run_bank_analysis("ship.sounds.ron", &ship_path, &ship_targets(), &ship_ratio_specs())?;
            run_bank_analysis("land.sounds.ron", &land_path, &land_targets(), &land_ratio_specs())?;
        }
        "verify" => {
            let ok_ship = run_bank_analysis("ship.sounds.ron", &ship_path, &ship_targets(), &ship_ratio_specs())?;
            let ok_land = run_bank_analysis("land.sounds.ron", &land_path, &land_targets(), &land_ratio_specs())?;
            if !(ok_ship && ok_land) {
                return Err("one or more acoustic targets or physics ratio checks failed".into());
            }
        }
        "tours" => {
            run_tours(&root)?;
        }
        "all" => {
            let ok_ship = run_bank_analysis("ship.sounds.ron", &ship_path, &ship_targets(), &ship_ratio_specs())?;
            let ok_land = run_bank_analysis("land.sounds.ron", &land_path, &land_targets(), &land_ratio_specs())?;
            run_tours(&root)?;
            if !(ok_ship && ok_land) {
                return Err("one or more acoustic targets or physics ratio checks failed".into());
            }
        }
        other => {
            return Err(format!("unknown subcommand `{other}` (expected analyze | verify | tours | all)").into());
        }
    }
    Ok(())
}
