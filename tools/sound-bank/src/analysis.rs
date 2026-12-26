//! Pure-Rust acoustic measurement and variant comparison for `eng-audio` recordings.
//!
//! Computes peak/clipping status, IEC Fast-style short-term RMS loudness (125 ms window),
//! active-window RMS loudness, Schroeder backward-integrated decay time (`T60`),
//! FFT strongest tones with quadratic sub-bin peak interpolation, spectral centroid (Hz),
//! high-frequency energy ratio, Wiener spectral flatness, and pairwise variant differences.

use eng_audio::{AudioError, Bank, Event, Kind, Listener, Open, Player, RATE, Weather};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Simulation step duration matching `eng-core::DT` (1 / 60 s).
pub const STEP_DT: f64 = 1.0 / 60.0;

/// Exact SplitMix64 finalizer used by `eng-audio` to select sample variants from `event.id`.
pub fn eng_audio_mix(mut h: u64) -> u64 {
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

/// Finds the first deterministic `event.id >= base` that selects `variant` out of `variant_count`
/// in `eng_audio::Player`.
pub fn event_id_for_variant(base: u64, variant: u64, variant_count: u64) -> u64 {
    assert!(variant_count > 0 && variant < variant_count, "invalid variant index");
    let mut id = base;
    loop {
        if eng_audio_mix(id ^ 0x5bd1_e995) % variant_count == variant {
            return id;
        }
        id = id.wrapping_add(1);
    }
}

/// Constructs a `Listener` at `(x, y, z)` looking along `-Z` (`+X` right, `+Y` up).
pub fn listener_at(x: f64, y: f64, z: f64) -> Listener {
    let mut listener = Listener { position: Default::default(), rotation: Default::default() };
    listener.position.x = x;
    listener.position.y = y;
    listener.position.z = z;
    listener
}

/// Constructs a named `Event` at `(x, y, z)`.
pub fn named_event(id: u64, sound: &str, x: f64, y: f64, z: f64, strength: f64) -> Event {
    let mut event = Event {
        id,
        position: Default::default(),
        kind: Kind::Named { sound: sound.to_string(), strength },
        bodies: Vec::new(),
    };
    event.position.x = x;
    event.position.y = y;
    event.position.z = z;
    event
}

/// Builds a single-sound [`Bank`] preserving all acoustic settings of `bank` and the exact
/// `sound_name` key (which determines `eng-audio`'s deterministic synthesis seed).
fn single_sound_bank(bank: &Bank, sound_name: &str) -> Result<Bank, AudioError> {
    let sound =
        bank.sounds.get(sound_name).ok_or_else(|| AudioError::Invalid(format!("unknown sound `{sound_name}`")))?;
    let mut sounds = std::collections::BTreeMap::new();
    sounds.insert(sound_name.to_string(), sound.clone());
    Ok(Bank {
        voices: bank.voices,
        sounds,
        impacts: Vec::new(),
        other_impacts: sound_name.to_string(),
        impact_reference: bank.impact_reference,
        impact_least: bank.impact_least,
        walls: bank.walls,
        weather: bank.weather,
    })
}

/// Records a batch of independent events of `sound_name` through a single `Player::record`,
/// draining completely to silence between events so each recording is isolated without
/// re-synthesizing the bank on every call.
pub fn record_sound_batch(
    bank: &Bank,
    sound_name: &str,
    event_ids: &[u64],
    distance_m: f64,
    duration_s: f64,
) -> Result<Vec<Vec<f32>>, AudioError> {
    let subset = single_sound_bank(bank, sound_name)?;
    let mut player = Player::record(subset)?;
    let listener = listener_at(0.0, 0.0, 0.0);
    let weather = Weather::default();
    let steps = ((duration_s / STEP_DT).ceil() as usize).max(1) + 4;
    let mut recordings = Vec::with_capacity(event_ids.len());

    for &event_id in event_ids {
        // Ensure previous voice and limiter recovery have fully settled before recording the next event.
        while player.playing() > 0 {
            player.step(&listener, &[], &weather, &Open)?;
        }
        for _ in 0..12 {
            player.step(&listener, &[], &weather, &Open)?;
        }
        let start = player.recording().len();
        let event = named_event(event_id, sound_name, 0.0, 0.0, -distance_m, 1.0);
        for step in 0..steps {
            let events = if step == 0 { std::slice::from_ref(&event) } else { &[] };
            player.step(&listener, events, &weather, &Open)?;
        }
        recordings.push(player.recording()[start..].to_vec());
    }
    Ok(recordings)
}

/// Records a single sound event through `eng_audio::Player::record` in open, calm space.
pub fn record_single_sound(
    bank: &Bank,
    sound_name: &str,
    event_id: u64,
    distance_m: f64,
    duration_s: f64,
) -> Result<Vec<f32>, AudioError> {
    let mut batch = record_sound_batch(bank, sound_name, &[event_id], distance_m, duration_s)?;
    Ok(batch.pop().unwrap_or_default())
}

/// A prominent spectral peak measured via FFT with quadratic log-magnitude interpolation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpectralPeak {
    pub hz: f64,
    /// Level in dB relative to the strongest peak (0 dB for the top peak).
    pub rel_db: f64,
    /// Height in dB above the local spectral neighborhood.
    pub prominence_db: f64,
}

/// Complete acoustic profile measured from a recorded stereo buffer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AcousticMetrics {
    pub sample_rate: u32,
    pub duration_s: f64,
    pub onset_s: f64,
    pub all_finite: bool,
    pub peak_abs: f64,
    pub peak_db: f64,
    pub clipped: bool,
    pub flat_tops: usize,
    /// Peak short-term RMS over a 125 ms sliding window (IEC 61672 Fast-like), dBFS.
    pub loudness_db: f64,
    /// RMS over the active energy window (onset to 95% cumulative energy), dBFS.
    pub active_rms_db: f64,
    /// Schroeder backward-integrated 60 dB decay time (s).
    pub fade_t60_s: f64,
    /// Spectral centroid over 20–18,000 Hz (brightness, Hz).
    pub centroid_hz: f64,
    /// Fraction of spectral energy above 2,000 Hz (0..=1).
    pub hf_ratio: f64,
    /// Wiener spectral flatness (0 = tonal, 1 = flat noise).
    pub spectral_flatness: f64,
    /// Top prominent spectral peaks sorted by amplitude descending.
    pub strongest_tones: Vec<SpectralPeak>,
    /// Energy-normalized 16 log-spaced frequency bands (40 Hz–14 kHz) in dB.
    pub band_energy_db: [f64; 16],
}

/// Pairwise acoustic difference between two variant recordings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairwiseDifference {
    pub variant_a: usize,
    pub variant_b: usize,
    pub loudness_diff_db: f64,
    /// RMS dB distance across 16 normalized log-spaced spectral bands.
    pub spectral_distance_db: f64,
    /// `1 - max_lag |normalized cross-correlation|` over ±1 ms lag window.
    pub waveform_dissimilarity: f64,
}

/// Summary across all variants of a single sound.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VariantReport {
    pub sound: String,
    pub metrics: Vec<AcousticMetrics>,
    pub pairs: Vec<PairwiseDifference>,
    pub loudness_spread_db: f64,
    pub active_rms_spread_db: f64,
    pub min_spectral_distance_db: f64,
    pub mean_spectral_distance_db: f64,
    pub min_waveform_dissimilarity: f64,
    pub mean_waveform_dissimilarity: f64,
}

/// Analyzes an interleaved stereo (`L, R, L, R...`) recording at `sample_rate` Hz.
pub fn analyze_recording(stereo: &[f32], sample_rate: u32) -> AcousticMetrics {
    let all_finite = stereo.iter().all(|v| v.is_finite());
    let frames = stereo.len() / 2;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let mut mono = Vec::with_capacity(frames);
    let mut peak_abs = 0.0f64;

    for pair in stereo.chunks_exact(2) {
        let l = f64::from(pair[0]);
        let r = f64::from(pair[1]);
        if l.is_finite() {
            peak_abs = peak_abs.max(l.abs());
        }
        if r.is_finite() {
            peak_abs = peak_abs.max(r.abs());
        }
        left.push(l);
        right.push(r);
        mono.push(0.5 * (l + r));
    }

    let flat_tops = count_flat_tops(&left) + count_flat_tops(&right);
    let clipped = !all_finite || peak_abs > 0.999 || flat_tops > 0;
    let peak_db = to_db(peak_abs);

    if frames == 0 || peak_abs < 1e-12 || !all_finite {
        return AcousticMetrics {
            sample_rate,
            duration_s: frames as f64 / f64::from(sample_rate.max(1)),
            onset_s: 0.0,
            all_finite,
            peak_abs,
            peak_db,
            clipped,
            flat_tops,
            loudness_db: -240.0,
            active_rms_db: -240.0,
            fade_t60_s: 0.0,
            centroid_hz: 0.0,
            hf_ratio: 0.0,
            spectral_flatness: 0.0,
            strongest_tones: Vec::new(),
            band_energy_db: [-120.0; 16],
        };
    }

    // Locate onset (accounting for eng-audio's 4 ms lookahead limiter latency).
    let onset_thresh = 0.05 * peak_abs;
    let first_above = mono.iter().position(|v| v.abs() >= onset_thresh).unwrap_or(0);
    let onset = first_above.saturating_sub(24);
    let active = &mono[onset..];

    let loudness_db = max_window_rms_db(&mono, (sample_rate as usize * 125) / 1000);
    let active_rms_db = active_window_rms_db(active);
    let fade_t60_s = schroeder_t60(active, sample_rate);

    let (centroid_hz, hf_ratio, spectral_flatness, strongest_tones, band_energy_db) =
        spectral_analysis(active, sample_rate);

    AcousticMetrics {
        sample_rate,
        duration_s: frames as f64 / f64::from(sample_rate),
        onset_s: onset as f64 / f64::from(sample_rate),
        all_finite,
        peak_abs,
        peak_db,
        clipped,
        flat_tops,
        loudness_db,
        active_rms_db,
        fade_t60_s,
        centroid_hz,
        hf_ratio,
        spectral_flatness,
        strongest_tones,
        band_energy_db,
    }
}

/// Records and compares all `variants` of `sound_name` from `bank` at `distance_m`.
pub fn analyze_sound_variants(
    bank: &Bank,
    sound_name: &str,
    distance_m: f64,
    base_event_id: u64,
) -> Result<VariantReport, AudioError> {
    let sound =
        bank.sounds.get(sound_name).ok_or_else(|| AudioError::Invalid(format!("unknown sound `{sound_name}`")))?;
    let (variant_count, duration_s) = match &sound.samples {
        eng_audio::Samples::Made { recipe, variants } => (u64::from(*variants), recipe.seconds + 0.15),
        eng_audio::Samples::Files(files) => (files.len() as u64, 2.0),
    };
    let event_ids: Vec<u64> =
        (0..variant_count).map(|v| event_id_for_variant(base_event_id + v * 97, v, variant_count)).collect();
    let recordings = record_sound_batch(bank, sound_name, &event_ids, distance_m, duration_s)?;
    Ok(compare_variant_recordings(sound_name, &recordings, RATE))
}

/// Compares multiple stereo variant recordings of the same sound.
pub fn compare_variant_recordings(sound_name: &str, recordings: &[Vec<f32>], sample_rate: u32) -> VariantReport {
    let metrics: Vec<AcousticMetrics> = recordings.iter().map(|r| analyze_recording(r, sample_rate)).collect();
    let monos: Vec<Vec<f64>> = recordings.iter().map(|r| active_mono_slice(r)).collect();

    let (mut min_l, mut max_l) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_a, mut max_a) = (f64::INFINITY, f64::NEG_INFINITY);
    for m in &metrics {
        min_l = min_l.min(m.loudness_db);
        max_l = max_l.max(m.loudness_db);
        min_a = min_a.min(m.active_rms_db);
        max_a = max_a.max(m.active_rms_db);
    }
    let loudness_spread_db = if metrics.is_empty() { 0.0 } else { max_l - min_l };
    let active_rms_spread_db = if metrics.is_empty() { 0.0 } else { max_a - min_a };

    let mut pairs = Vec::new();
    let max_lag = (sample_rate as usize) / 1000; // ±1 ms lag search
    for i in 0..metrics.len() {
        for j in (i + 1)..metrics.len() {
            let loudness_diff_db = (metrics[i].loudness_db - metrics[j].loudness_db).abs();
            let spectral_distance_db = band_rms_distance_db(&metrics[i].band_energy_db, &metrics[j].band_energy_db);
            let waveform_dissimilarity = waveform_dissimilarity(&monos[i], &monos[j], max_lag);
            pairs.push(PairwiseDifference {
                variant_a: i,
                variant_b: j,
                loudness_diff_db,
                spectral_distance_db,
                waveform_dissimilarity,
            });
        }
    }

    let min_spectral_distance_db = pairs.iter().map(|p| p.spectral_distance_db).fold(f64::INFINITY, f64::min);
    let mean_spectral_distance_db = if pairs.is_empty() {
        0.0
    } else {
        pairs.iter().map(|p| p.spectral_distance_db).sum::<f64>() / pairs.len() as f64
    };
    let min_waveform_dissimilarity = pairs.iter().map(|p| p.waveform_dissimilarity).fold(f64::INFINITY, f64::min);
    let mean_waveform_dissimilarity = if pairs.is_empty() {
        0.0
    } else {
        pairs.iter().map(|p| p.waveform_dissimilarity).sum::<f64>() / pairs.len() as f64
    };

    VariantReport {
        sound: sound_name.to_string(),
        metrics,
        pairs,
        loudness_spread_db,
        active_rms_spread_db,
        min_spectral_distance_db: if min_spectral_distance_db.is_finite() { min_spectral_distance_db } else { 0.0 },
        mean_spectral_distance_db,
        min_waveform_dissimilarity: if min_waveform_dissimilarity.is_finite() {
            min_waveform_dissimilarity
        } else {
            0.0
        },
        mean_waveform_dissimilarity,
    }
}

fn to_db(linear: f64) -> f64 {
    20.0 * linear.max(1e-12).log10()
}

fn count_flat_tops(channel: &[f64]) -> usize {
    channel.windows(3).filter(|w| w[0].abs() > 0.3 && (w[0] - w[1]).abs() < 1e-7 && (w[1] - w[2]).abs() < 1e-7).count()
}

/// Sliding-window peak RMS in dBFS (125 ms IEC Fast integration window).
fn max_window_rms_db(mono: &[f64], window: usize) -> f64 {
    let w = window.clamp(1, mono.len().max(1));
    let mut sum_sq: f64 = mono[..w].iter().map(|v| v * v).sum();
    let mut max_sq = sum_sq;
    for i in w..mono.len() {
        sum_sq += mono[i] * mono[i] - mono[i - w] * mono[i - w];
        if sum_sq > max_sq {
            max_sq = sum_sq;
        }
    }
    to_db((max_sq / w as f64).max(0.0).sqrt())
}

/// RMS over the window from onset to 95% cumulative energy.
fn active_window_rms_db(active: &[f64]) -> f64 {
    let total_energy: f64 = active.iter().map(|v| v * v).sum();
    if total_energy <= 1e-24 {
        return -240.0;
    }
    let target = 0.95 * total_energy;
    let mut acc = 0.0;
    let mut end = active.len();
    for (i, v) in active.iter().enumerate() {
        acc += v * v;
        if acc >= target {
            end = (i + 1).max(1);
            break;
        }
    }
    to_db((acc / end as f64).sqrt())
}

/// Schroeder backward-integrated energy decay curve (M. R. Schroeder, JASA 37(3), 1965).
/// Extrapolates `T60` from the -5 dB to -25 dB range (`T20 * 3`) or -3 dB to -18 dB for short transients.
fn schroeder_t60(active: &[f64], sample_rate: u32) -> f64 {
    if active.len() < 16 {
        return 0.0;
    }
    let mut edc = vec![0.0f64; active.len()];
    let mut acc = 0.0;
    for i in (0..active.len()).rev() {
        acc += active[i] * active[i];
        edc[i] = acc;
    }
    let e0 = edc[0];
    if e0 <= 1e-24 {
        return 0.0;
    }

    let crossing = |db_drop: f64| -> Option<f64> {
        let ratio = 10.0f64.powf(db_drop / 10.0);
        let threshold = e0 * ratio;
        let idx = edc.iter().position(|&e| e <= threshold)?;
        if idx == 0 {
            return Some(0.0);
        }
        let prev = edc[idx - 1];
        let curr = edc[idx];
        let frac = if (prev - curr).abs() > 1e-30 { (prev - threshold) / (prev - curr) } else { 0.0 };
        Some(((idx - 1) as f64 + frac.clamp(0.0, 1.0)) / f64::from(sample_rate))
    };

    // Prefer T30 (-5 to -35 dB) when the signal finishes cleanly before the final 10% tail fade,
    // otherwise T20 (-5 to -25 dB), falling back to -3 to -18 dB.
    let tail_guard = (active.len() as f64 * 0.85) / f64::from(sample_rate);
    if let (Some(t5), Some(t35)) = (crossing(-5.0), crossing(-35.0))
        && t35 > t5
        && t35 <= tail_guard
    {
        return 2.0 * (t35 - t5);
    }
    if let (Some(t5), Some(t25)) = (crossing(-5.0), crossing(-25.0))
        && t25 > t5
    {
        return 3.0 * (t25 - t5);
    }
    if let (Some(t3), Some(t18)) = (crossing(-3.0), crossing(-18.0))
        && t18 > t3
    {
        return 4.0 * (t18 - t3);
    }
    active.len() as f64 / f64::from(sample_rate)
}

fn active_mono_slice(stereo: &[f32]) -> Vec<f64> {
    let mono: Vec<f64> = stereo.chunks_exact(2).map(|p| 0.5 * (f64::from(p[0]) + f64::from(p[1]))).collect();
    let peak = mono.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if peak < 1e-12 {
        return mono;
    }
    let onset = mono.iter().position(|v| v.abs() >= 0.05 * peak).unwrap_or(0).saturating_sub(24);
    mono[onset..].to_vec()
}

fn band_rms_distance_db(a: &[f64; 16], b: &[f64; 16]) -> f64 {
    let sq: f64 = a.iter().zip(b.iter()).map(|(x, y)| (x - y) * (x - y)).sum();
    (sq / 16.0).sqrt()
}

fn waveform_dissimilarity(a: &[f64], b: &[f64], max_lag: usize) -> f64 {
    let n = a.len().min(b.len()).min(12_000);
    if n == 0 {
        return 0.0;
    }
    let norm_a = a[..n].iter().map(|v| v * v).sum::<f64>().sqrt();
    let norm_b = b[..n].iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm_a < 1e-12 || norm_b < 1e-12 {
        return 0.0;
    }
    let lag_bound = max_lag.min(n / 4) as isize;
    let mut best_corr = 0.0f64;
    for lag in -lag_bound..=lag_bound {
        let mut dot = 0.0;
        let (start_a, start_b, len) = if lag >= 0 {
            let l = lag as usize;
            (l, 0, n - l)
        } else {
            let l = (-lag) as usize;
            (0, l, n - l)
        };
        for k in 0..len {
            dot += a[start_a + k] * b[start_b + k];
        }
        let corr = (dot / (norm_a * norm_b)).abs().min(1.0);
        if corr > best_corr {
            best_corr = corr;
        }
    }
    (1.0 - best_corr).clamp(0.0, 1.0)
}

/// Computes spectrum via radix-2 FFT and extracts centroid, HF ratio, flatness, top peaks, and 16-band profile.
fn spectral_analysis(active: &[f64], sample_rate: u32) -> (f64, f64, f64, Vec<SpectralPeak>, [f64; 16]) {
    let min_fft = 65_536usize;
    let max_fft = 131_072usize;
    let target_len = active.len().min(max_fft);
    let fft_len = target_len.next_power_of_two().clamp(min_fft, max_fft);

    let mut re = vec![0.0f64; fft_len];
    let mut im = vec![0.0f64; fft_len];

    // Half-Hann fade-out on the last 10% of the captured slice preserves transient onset energy
    // while avoiding truncation sidelobes.
    let fade_len = (target_len / 10).max(1);
    for i in 0..target_len {
        let w = if i + fade_len >= target_len {
            let pos = (i + fade_len - target_len) as f64 / fade_len as f64;
            0.5 * (1.0 + (PI * pos).cos())
        } else {
            1.0
        };
        re[i] = active[i] * w;
    }

    fft_in_place(&mut re, &mut im);

    let half = fft_len / 2;
    let bin_hz = f64::from(sample_rate) / fft_len as f64;
    let mut mag = vec![0.0f64; half + 1];
    let mut power = vec![0.0f64; half + 1];
    for k in 0..=half {
        let p = re[k] * re[k] + im[k] * im[k];
        power[k] = p;
        mag[k] = p.sqrt();
    }

    let k_low = ((20.0 / bin_hz).ceil() as usize).clamp(1, half);
    let k_high = ((18_000.0 / bin_hz).floor() as usize).clamp(k_low, half);

    // Power-weighted spectral centroid (energy center of gravity, Hz) over [20 Hz, 18 kHz].
    let mut weighted_hz = 0.0;
    let mut total_power = 0.0;
    let mut hf_power = 0.0;
    let mut log_power_sum = 0.0;
    let mut bin_count = 0usize;

    for (k, &p) in power.iter().enumerate().take(k_high + 1).skip(k_low) {
        let f = k as f64 * bin_hz;
        weighted_hz += f * p;
        total_power += p;
        if f >= 2000.0 {
            hf_power += p;
        }
        log_power_sum += p.max(1e-30).ln();
        bin_count += 1;
    }

    let centroid_hz = if total_power > 1e-30 { weighted_hz / total_power } else { 0.0 };
    let hf_ratio = if total_power > 1e-30 { hf_power / total_power } else { 0.0 };
    let spectral_flatness = if bin_count > 0 && total_power > 1e-30 {
        let geo = (log_power_sum / bin_count as f64).exp();
        let arith = total_power / bin_count as f64;
        (geo / arith).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // 16 log-spaced frequency bands from 40 Hz to 14,000 Hz, normalized to total band power.
    let f_min = 40.0f64;
    let f_max = 14_000.0f64;
    let ratio = (f_max / f_min).powf(1.0 / 16.0);
    let mut band_power = [0.0f64; 16];
    let mut band_total = 0.0;
    for (b, slot) in band_power.iter_mut().enumerate() {
        let lo = f_min * ratio.powi(b as i32);
        let hi = lo * ratio;
        let b_lo = ((lo / bin_hz).floor() as usize).clamp(1, half);
        let b_hi = ((hi / bin_hz).ceil() as usize).clamp(b_lo, half);
        let e: f64 = power[b_lo..=b_hi].iter().sum();
        *slot = e;
        band_total += e;
    }
    let mut band_energy_db = [-120.0f64; 16];
    for (dst, &e) in band_energy_db.iter_mut().zip(band_power.iter()) {
        let share = if band_total > 1e-30 { e / band_total } else { 1e-12 };
        *dst = 10.0 * share.max(1e-12).log10();
    }

    let strongest_tones = extract_spectral_peaks(&mag, bin_hz, k_low, k_high);

    (centroid_hz, hf_ratio, spectral_flatness, strongest_tones, band_energy_db)
}

fn extract_spectral_peaks(mag: &[f64], bin_hz: f64, k_low: usize, k_high: usize) -> Vec<SpectralPeak> {
    let max_mag = mag[k_low..=k_high].iter().fold(0.0f64, |a, &b| a.max(b));
    if max_mag <= 1e-18 {
        return Vec::new();
    }

    let mut candidates: Vec<(f64, f64, f64)> = Vec::new(); // (hz, mag, prominence_db)

    for k in (k_low + 1)..k_high {
        let m = mag[k];
        if m <= mag[k - 1] || m < mag[k + 1] {
            continue;
        }
        let rel_db = 20.0 * (m / max_mag).max(1e-12).log10();
        if rel_db < -42.0 {
            continue;
        }

        // Parabolic interpolation on log-magnitude around bin k.
        let y_l = mag[k - 1].max(1e-24).ln();
        let y_0 = m.max(1e-24).ln();
        let y_r = mag[k + 1].max(1e-24).ln();
        let denom = y_l - 2.0 * y_0 + y_r;
        let delta = if denom.abs() > 1e-12 { (0.5 * (y_l - y_r) / denom).clamp(-0.5, 0.5) } else { 0.0 };
        let hz = (k as f64 + delta) * bin_hz;

        // Frequency-adaptive neighborhood (±max(100 Hz, 22% of f)) so broad, fast-decaying
        // modes (fade ~30-100 ms, FWHM ~15-50 Hz) are compared against the true spectral floor
        // rather than their own Lorentzian shoulders.
        let half_span_hz = (0.22 * hz).max(100.0);
        let neighborhood_bins = ((half_span_hz / bin_hz).round() as usize).max(16);
        let lo = k.saturating_sub(neighborhood_bins).max(k_low);
        let hi = (k + neighborhood_bins).min(k_high);
        let step = ((hi - lo) / 64).max(1);
        let mut local: Vec<f64> = (lo..=hi).step_by(step).map(|idx| mag[idx]).collect();
        local.sort_by(|a, b| a.total_cmp(b));
        let median = local[local.len() / 2].max(1e-24);
        let prominence_db = 20.0 * (m / median).log10();

        if prominence_db >= 4.0 {
            candidates.push((hz, m, prominence_db));
        }
    }

    // Sort strongest first and suppress duplicates within 3.5% or 18 Hz.
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut peaks: Vec<SpectralPeak> = Vec::new();
    let top_mag = candidates.first().map_or(max_mag, |c| c.1);

    for (hz, m, prominence_db) in candidates {
        let too_close = peaks.iter().any(|p| (p.hz - hz).abs() < (0.035 * p.hz).max(18.0));
        if too_close {
            continue;
        }
        peaks.push(SpectralPeak { hz, rel_db: 20.0 * (m / top_mag).max(1e-12).log10(), prominence_db });
        if peaks.len() >= 14 {
            break;
        }
    }
    peaks
}

/// Iterative Cooley-Tukey radix-2 decimation-in-time FFT in place.
pub fn fft_in_place(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    assert_eq!(n, im.len());
    assert!(n.is_power_of_two(), "FFT length must be a power of two");

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Butterfly stages.
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -2.0 * PI / len as f64;
        let w_len_re = angle.cos();
        let w_len_im = angle.sin();
        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0;
            let mut w_im = 0.0;
            for k in 0..half {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * w_re - im[start + k + half] * w_im;
                let v_im = re[start + k + half] * w_im + im[start + k + half] * w_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;

                let next_re = w_re * w_len_re - w_im * w_len_im;
                let next_im = w_re * w_len_im + w_im * w_len_re;
                w_re = next_re;
                w_im = next_im;
            }
            start += len;
        }
        len <<= 1;
    }
}
