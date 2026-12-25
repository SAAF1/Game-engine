//! Statistical parity, autocorrelation/tiling analysis, timing summaries, and PNG output.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

/// Summary moments of a scalar noise layer or luminance image.
#[derive(Clone, Copy, Debug)]
pub struct Moments {
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub count: usize,
}

impl Moments {
    /// Two-pass `f64` mean and population standard deviation.
    pub fn from_slice(values: &[f32]) -> Self {
        assert!(!values.is_empty(), "cannot compute moments of empty slice");
        let mut sum = 0.0_f64;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for &v in values {
            let x = f64::from(v);
            assert!(x.is_finite(), "non-finite sample encountered: {v}");
            sum += x;
            if x < min {
                min = x;
            }
            if x > max {
                max = x;
            }
        }
        let n = values.len() as f64;
        let mean = sum / n;
        let mut var_sum = 0.0_f64;
        for &v in values {
            let d = f64::from(v) - mean;
            var_sum += d * d;
        }
        Self { mean, std_dev: (var_sum / n).sqrt(), min, max, count: values.len() }
    }
}

/// Percentage difference `|value - reference| / |reference| * 100`.
/// Returns `0.0` when both values are zero (e.g., std-dev of a completely faded-out octave).
pub fn relative_diff_pct(value: f64, reference: f64) -> f64 {
    if reference.abs() < 1e-9 && value.abs() < 1e-9 {
        return 0.0;
    }
    if reference.abs() < 1e-9 {
        return f64::INFINITY;
    }
    ((value - reference).abs() / reference.abs()) * 100.0
}

/// Normalized horizontal and vertical autocorrelation peaks beyond the local lump-width radius.
#[derive(Clone, Copy, Debug)]
pub struct AutocorrSummary {
    /// Peak positive horizontal autocorrelation for lags in `[min_lag_m, max_lag_m]`.
    pub peak_x_r: f64,
    /// Horizontal lag (in metres) where `peak_x_r` occurred.
    pub peak_x_lag_m: f64,
    /// Peak positive vertical autocorrelation for lags in `[min_lag_m, max_lag_m]`.
    pub peak_y_r: f64,
    /// Vertical lag (in metres) where `peak_y_r` occurred.
    pub peak_y_lag_m: f64,
    /// Horizontal autocorrelation specifically at `3.7 m` (the period a naive baked 32^3 texture hits).
    pub r_at_3_7m: f64,
}

/// Measures normalized zero-mean 2D autocorrelation along X and Y of a `width x height` scalar field
/// spanning `width_m x height_m`.
///
/// Lags below `min_lag_m` are skipped because they measure the intended local lump radius (~1 m for
/// `broad`), not periodic tiling.
pub fn analyze_autocorrelation(
    field: &[f32],
    width: usize,
    height: usize,
    width_m: f64,
    height_m: f64,
    min_lag_m: f64,
) -> AutocorrSummary {
    assert_eq!(field.len(), width * height);
    let m = Moments::from_slice(field);
    let var = m.std_dev * m.std_dev;
    if var < 1e-12 {
        return AutocorrSummary { peak_x_r: 0.0, peak_x_lag_m: 0.0, peak_y_r: 0.0, peak_y_lag_m: 0.0, r_at_3_7m: 0.0 };
    }
    let zero_mean: Vec<f64> = field.iter().map(|&v| f64::from(v) - m.mean).collect();

    let px_per_m_x = (width as f64) / width_m;
    let px_per_m_y = (height as f64) / height_m;

    let min_dx = (min_lag_m * px_per_m_x).ceil().max(1.0) as usize;
    let max_dx = ((width_m * 0.9) * px_per_m_x).floor() as usize;
    let min_dy = (min_lag_m * px_per_m_y).ceil().max(1.0) as usize;
    let max_dy = ((height_m * 0.9) * px_per_m_y).floor() as usize;

    // Sample every 2nd row/column for fast O(N * lags) exact autocorrelation on 512x320 or 1280x800.
    let stride_y = if height >= 400 { 2 } else { 1 };
    let stride_x = if width >= 640 { 2 } else { 1 };

    let corr_x = |dx: usize| -> f64 {
        let mut num = 0.0_f64;
        let mut den_a = 0.0_f64;
        let mut den_b = 0.0_f64;
        for y in (0..height).step_by(stride_y) {
            let row = &zero_mean[y * width..(y + 1) * width];
            for x in (0..width - dx).step_by(stride_x) {
                let a = row[x];
                let b = row[x + dx];
                num += a * b;
                den_a += a * a;
                den_b += b * b;
            }
        }
        let denom = (den_a * den_b).sqrt();
        if denom > 1e-15 { num / denom } else { 0.0 }
    };

    let corr_y = |dy: usize| -> f64 {
        let mut num = 0.0_f64;
        let mut den_a = 0.0_f64;
        let mut den_b = 0.0_f64;
        for y in (0..height - dy).step_by(stride_y) {
            let row_a = &zero_mean[y * width..(y + 1) * width];
            let row_b = &zero_mean[(y + dy) * width..(y + dy + 1) * width];
            for x in (0..width).step_by(stride_x) {
                let a = row_a[x];
                let b = row_b[x];
                num += a * b;
                den_a += a * a;
                den_b += b * b;
            }
        }
        let denom = (den_a * den_b).sqrt();
        if denom > 1e-15 { num / denom } else { 0.0 }
    };

    let mut peak_x_r = f64::NEG_INFINITY;
    let mut peak_x_dx = min_dx;
    for dx in min_dx..=max_dx.min(width - 1) {
        let r = corr_x(dx);
        if r > peak_x_r {
            peak_x_r = r;
            peak_x_dx = dx;
        }
    }

    let mut peak_y_r = f64::NEG_INFINITY;
    let mut peak_y_dy = min_dy;
    for dy in min_dy..=max_dy.min(height - 1) {
        let r = corr_y(dy);
        if r > peak_y_r {
            peak_y_r = r;
            peak_y_dy = dy;
        }
    }

    let dx_3_7 = (3.7 * px_per_m_x).round().clamp(1.0, (width - 1) as f64) as usize;
    let r_at_3_7m = corr_x(dx_3_7);

    AutocorrSummary {
        peak_x_r,
        peak_x_lag_m: (peak_x_dx as f64) / px_per_m_x,
        peak_y_r,
        peak_y_lag_m: (peak_y_dy as f64) / px_per_m_y,
        r_at_3_7m,
    }
}

/// Converts an `Rgba8UnormSrgb` image buffer to perceptual luminance in `[0, 1]`.
pub fn rgba_to_luminance(rgba: &[u8]) -> Vec<f32> {
    assert_eq!(rgba.len() % 4, 0);
    rgba.chunks_exact(4)
        .map(|px| {
            let r = f32::from(px[0]) / 255.0;
            let g = f32::from(px[1]) / 255.0;
            let b = f32::from(px[2]) / 255.0;
            0.2126 * r + 0.7152 * g + 0.0722 * b
        })
        .collect()
}

/// Summary statistics over `N` benchmark runs (in milliseconds).
#[derive(Clone, Debug)]
pub struct TimingStats {
    pub runs_ms: Vec<f64>,
    pub median_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
}

impl TimingStats {
    pub fn from_runs(runs_ms: Vec<f64>) -> Self {
        assert!(!runs_ms.is_empty());
        let mut sorted = runs_ms.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let mid = sorted.len() / 2;
        let median_ms = if sorted.len() % 2 == 1 { sorted[mid] } else { 0.5 * (sorted[mid - 1] + sorted[mid]) };
        Self { runs_ms, median_ms, min_ms: sorted[0], max_ms: sorted[sorted.len() - 1] }
    }
}

/// Writes a compact side-by-side comparison PNG (2x box-downsampled left | 2 px white bar | right).
pub fn write_side_by_side_png(
    path: &Path,
    width: u32,
    height: u32,
    left_rgba: &[u8],
    right_rgba: &[u8],
) -> Result<(), String> {
    let w = width as usize;
    let h = height as usize;
    assert_eq!(left_rgba.len(), w * h * 4);
    assert_eq!(right_rgba.len(), w * h * 4);

    let half_w = w / 2;
    let half_h = h / 2;
    let divider = 2_usize;
    let out_w = half_w * 2 + divider;
    let out_h = half_h;
    let mut rgb = vec![0_u8; out_w * out_h * 3];

    let sample_2x2 = |src: &[u8], ox: usize, oy: usize| -> [u8; 3] {
        let sx = ox * 2;
        let sy = oy * 2;
        let mut acc = [0_u32; 3];
        for dy in 0..2 {
            for dx in 0..2 {
                let i = ((sy + dy) * w + (sx + dx)) * 4;
                acc[0] += u32::from(src[i]);
                acc[1] += u32::from(src[i + 1]);
                acc[2] += u32::from(src[i + 2]);
            }
        }
        [(acc[0] / 4) as u8, (acc[1] / 4) as u8, (acc[2] / 4) as u8]
    };

    for y in 0..out_h {
        for x in 0..half_w {
            let p = sample_2x2(left_rgba, x, y);
            let dst = (y * out_w + x) * 3;
            rgb[dst..dst + 3].copy_from_slice(&p);
        }
        for d in 0..divider {
            let dst = (y * out_w + half_w + d) * 3;
            rgb[dst..dst + 3].copy_from_slice(&[240, 240, 240]);
        }
        for x in 0..half_w {
            let p = sample_2x2(right_rgba, x, y);
            let dst = (y * out_w + half_w + divider + x) * 3;
            rgb[dst..dst + 3].copy_from_slice(&p);
        }
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    let file = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), out_w as u32, out_h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| format!("png header: {e}"))?;
    writer.write_image_data(&rgb).map_err(|e| format!("png write: {e}"))?;
    Ok(())
}
