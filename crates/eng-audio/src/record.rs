//! Sound as a file.

use crate::{AudioError, RATE};
use std::path::Path;

/// Writes left, right, left, right... as a WAV file with 16 bits per value.
pub fn write_wav(path: &Path, samples: &[f32]) -> Result<(), AudioError> {
    let problem = |e: hound::Error| AudioError::Output(format!("{}: {e}", path.display()));
    let spec =
        hound::WavSpec { channels: 2, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut file = hound::WavWriter::create(path, spec).map_err(problem)?;
    for sample in samples {
        file.write_sample((sample * f32::from(i16::MAX)).round() as i16).map_err(problem)?;
    }
    file.finalize().map_err(problem)
}
