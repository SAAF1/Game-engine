//! Sound without a sound card: what would have been heard, as numbers and as a file.

use crate::AudioError;
use kira::backend::{Backend, Renderer};
use std::path::Path;

/// Samples per second of everything we make or record. 800 in each simulation step.
pub const RATE: u32 = 48_000;

/// Keeps every sample instead of playing it. Runs only when asked, so the result never depends on the computer's speed.
pub struct Recorder {
    renderer: Option<Renderer>,
    /// Left, right, left, right...
    pub samples: Vec<f32>,
}

impl Backend for Recorder {
    type Settings = ();
    type Error = std::convert::Infallible;

    fn setup(_: (), _: usize) -> Result<(Self, u32), Self::Error> {
        Ok((Self { renderer: None, samples: Vec::new() }, RATE))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), Self::Error> {
        self.renderer = Some(renderer);
        Ok(())
    }
}

impl Recorder {
    pub(crate) fn run(&mut self, frames: usize) {
        let start = self.samples.len();
        self.samples.resize(start + frames * 2, 0.0);
        if let Some(renderer) = &mut self.renderer {
            renderer.on_start_processing();
            renderer.process(&mut self.samples[start..], 2);
        }
    }
}

/// Writes left, right, left, right... as a WAV file with 16 bits per sample.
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
