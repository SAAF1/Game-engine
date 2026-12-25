//! The sound card, through `cpal`. Tests can't cover this file: the machines they run on have no sound card.

use crate::AudioError;
use crate::mixer::{Desk, Mixer, connect};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

fn failed(error: impl std::fmt::Display) -> AudioError {
    AudioError::Output(error.to_string())
}

/// Opens the sound card the system prefers. Sound plays for as long as the stream lives.
pub fn open(voices: usize) -> Result<(Desk, Stream), AudioError> {
    let device = cpal::default_host().default_output_device().ok_or_else(|| failed("there is no sound card"))?;
    let wanted = device.default_output_config().map_err(failed)?;
    let format = wanted.sample_format();
    let config: StreamConfig = wanted.into();
    let (desk, mixer) = connect(voices, config.sample_rate);
    let stream = match format {
        SampleFormat::F32 => start::<f32>(&device, &config, mixer),
        SampleFormat::I16 => start::<i16>(&device, &config, mixer),
        SampleFormat::U16 => start::<u16>(&device, &config, mixer),
        SampleFormat::I32 => start::<i32>(&device, &config, mixer),
        other => Err(failed(format!("the sound card wants {other}, which we don't make"))),
    }?;
    stream.play().map_err(failed)?;
    Ok((desk, stream))
}

fn start<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut mixer: Mixer,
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
    device.build_output_stream(config, fill, |error| eprintln!("sound: {error}"), None).map_err(failed)
}
