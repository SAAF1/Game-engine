//! The sound card, through `cpal`. Tests can't cover most of this file: the machines they run on have no sound card.

use crate::AudioError;
use crate::mixer::{Desk, Mixer, connect};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig, StreamError};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

fn failed(error: impl std::fmt::Display) -> AudioError {
    AudioError::Output(error.to_string())
}

/// An open sound card. Sound plays for as long as this lives.
pub struct Speakers {
    _stream: Stream,
    /// Why it stopped, once it has.
    lost: Arc<OnceLock<String>>,
    /// Goes up each time the card asks for sound.
    asked: Arc<AtomicU64>,
    pulse: Pulse,
    opened: Instant,
}

impl Speakers {
    /// An error if the card has gone, such as a headset that was unplugged. Open a new [`crate::Player`] then.
    pub fn check(&mut self) -> Result<(), AudioError> {
        // Some systems never say that the card has gone. Linux repeats a vague error for ever.
        if self.pulse.stopped(self.asked.load(Relaxed), self.opened.elapsed()) {
            let _ = self.lost.set("it no longer asks for sound".into());
        }
        self.lost.get().map_or(Ok(()), |why| Err(failed(format!("the sound card has gone: {why}"))))
    }
}

/// Notices when the card stops asking for sound.
#[derive(Default)]
struct Pulse {
    asked: u64,
    /// How long it has stood still while someone was looking.
    still: Duration,
    looked: Duration,
}

impl Pulse {
    /// A card asks about a hundred times per second. Before the first time it may need a while to wake up.
    fn stopped(&mut self, asked: u64, now: Duration) -> bool {
        // While a game is paused nobody looks, and a sleeping computer stops the card too. So a long gap counts little.
        self.still += now.saturating_sub(self.looked).min(Duration::from_millis(100));
        self.looked = now;
        if asked != self.asked {
            (self.asked, self.still) = (asked, Duration::ZERO);
        }
        self.still > Duration::from_secs(if asked == 0 { 5 } else { 1 })
    }
}

/// Opens the sound card the system prefers.
pub fn open(voices: usize) -> Result<(Desk, Speakers), AudioError> {
    let device = cpal::default_host().default_output_device().ok_or_else(|| failed("there is no sound card"))?;
    let wanted = device.default_output_config().map_err(failed)?;
    let format = wanted.sample_format();
    let config: StreamConfig = wanted.into();
    let (desk, mixer) = connect(voices, config.sample_rate);
    let (lost, asked) = (Arc::new(OnceLock::new()), Arc::new(AtomicU64::new(0)));
    let stream = match format {
        SampleFormat::F32 => start::<f32>(&device, &config, mixer, lost.clone(), asked.clone()),
        SampleFormat::I16 => start::<i16>(&device, &config, mixer, lost.clone(), asked.clone()),
        SampleFormat::U16 => start::<u16>(&device, &config, mixer, lost.clone(), asked.clone()),
        SampleFormat::I32 => start::<i32>(&device, &config, mixer, lost.clone(), asked.clone()),
        other => Err(failed(format!("the sound card wants {other}, which we don't make"))),
    }?;
    stream.play().map_err(failed)?;
    Ok((desk, Speakers { _stream: stream, lost, asked, pulse: Pulse::default(), opened: Instant::now() }))
}

fn start<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut mixer: Mixer,
    lost: Arc<OnceLock<String>>,
    asked: Arc<AtomicU64>,
) -> Result<Stream, AudioError> {
    let channels = usize::from(config.channels.max(1));
    let mut frames = Vec::new();
    let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        asked.fetch_add(1, Relaxed);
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
    let mut told = String::new();
    let problem = move |error: StreamError| match error {
        StreamError::DeviceNotAvailable | StreamError::StreamInvalidated => _ = lost.set(error.to_string()),
        // A gap, or something only this system knows. The card may well go on. Linux says the same a hundred times over.
        error => {
            let error = error.to_string();
            if told != error {
                eprintln!("sound: {error}");
                told = error;
            }
        }
    };
    device.build_output_stream(config, fill, problem, None).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_that_stops_asking_is_noticed_and_a_pause_is_not() {
        let at = Duration::from_millis;
        let mut pulse = Pulse::default();
        // Slow to start.
        assert!((0..300).all(|i| !pulse.stopped(0, at(i * 16))));
        // Runs. Not every look finds a new request.
        assert!((0..600).all(|i| !pulse.stopped(1 + i / 4, at(5_000 + i * 16))));
        // The game is paused for a minute. The computer may have slept, so the card has not asked either.
        assert!(!pulse.stopped(150, at(80_000)));
        assert!(!pulse.stopped(150, at(80_500)));
        assert!(!pulse.stopped(151, at(81_000)));
        // Then it is unplugged.
        let noticed = (0..200).find(|i| pulse.stopped(151, at(81_000 + i * 16)));
        assert_eq!(noticed, Some(63), "about a second later");
        // A card that never starts is lost too.
        let mut pulse = Pulse::default();
        assert!((0..400).any(|i| pulse.stopped(0, at(i * 16))));
    }
}
