//! The sound card, through `cpal`. Tests can't cover this file: the machines they run on have no sound card.

use crate::AudioError;
use crate::mixer::{Desk, Mixer, connect};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig, StreamError};
use std::sync::{Arc, OnceLock};

fn failed(error: impl std::fmt::Display) -> AudioError {
    AudioError::Output(error.to_string())
}

/// An open sound card. Sound plays for as long as this lives.
pub struct Speakers {
    _stream: Stream,
    /// Why it stopped, once it has.
    lost: Arc<OnceLock<String>>,
}

impl Speakers {
    /// An error if the card has gone, such as a headset that was unplugged. Open a new [`crate::Player`] then.
    pub fn check(&self) -> Result<(), AudioError> {
        self.lost.get().map_or(Ok(()), |why| Err(failed(format!("the sound card has gone: {why}"))))
    }
}

/// Opens the sound card the system prefers.
pub fn open(voices: usize) -> Result<(Desk, Speakers), AudioError> {
    let device = cpal::default_host().default_output_device().ok_or_else(|| failed("there is no sound card"))?;
    let wanted = device.default_output_config().map_err(failed)?;
    let format = wanted.sample_format();
    let config: StreamConfig = wanted.into();
    let (desk, mixer) = connect(voices, config.sample_rate);
    let lost = Arc::new(OnceLock::new());
    let stream = match format {
        SampleFormat::F32 => start::<f32>(&device, &config, mixer, lost.clone()),
        SampleFormat::I16 => start::<i16>(&device, &config, mixer, lost.clone()),
        SampleFormat::U16 => start::<u16>(&device, &config, mixer, lost.clone()),
        SampleFormat::I32 => start::<i32>(&device, &config, mixer, lost.clone()),
        other => Err(failed(format!("the sound card wants {other}, which we don't make"))),
    }?;
    stream.play().map_err(failed)?;
    Ok((desk, Speakers { _stream: stream, lost }))
}

fn start<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut mixer: Mixer,
    lost: Arc<OnceLock<String>>,
) -> Result<Stream, AudioError> {
    let channels = usize::from(config.channels.max(1));
    let mut frames = Vec::new();
    let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        frames.resize(out.len() / channels, [0.0; 2]);
        mixer.mix(&mut frames);
        for (out, [left, right]) in out.chunks_mut(channels).zip(&frames) {
            for (i, out) in out.iter_mut().enumerate() {
                let value = match (channels, i) {
                    (1, _) => (left + right) / 2.0,
                    (_, 0) => *left,
                    (_, 1) => *right,
                    _ => 0.0,
                };
                *out = T::from_sample(value as f32);
            }
        }
    };
    let problem = move |error: StreamError| match error {
        StreamError::DeviceNotAvailable | StreamError::StreamInvalidated => _ = lost.set(error.to_string()),
        // A gap, or something only this system knows. The card may well go on.
        error => eprintln!("sound: {error}"),
    };
    device.build_output_stream(config, fill, problem, None).map_err(failed)
}
