//! The time from a request to play to the first sample, through the device output of the
//! library under `vibe-audio`, and the time from there to the device.
//!
//! Two parts are measured. (1) From `Mixer::add`, which is what the engine calls in the
//! frame in which a sound starts, to the moment the thread of the device pulls the first
//! sample of the new source. (2) From the moment the thread of the device is called to the
//! moment the driver says that the samples of that call reach the device; the library does
//! not show it, so it is read from cpal directly, with the same buffer size.

use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rodio::cpal::{self, BufferSize};
use rodio::{ChannelCount, DeviceSinkBuilder, SampleRate, Source};

use crate::synth::Random;

/// A silent source that writes when its first sample is pulled.
struct FirstSample {
    pulled: Arc<Mutex<Option<Instant>>>,
    left: usize,
}

impl Iterator for FirstSample {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let mut pulled = self.pulled.lock().expect("not poisoned");
        if pulled.is_none() {
            *pulled = Some(Instant::now());
        }
        Some(0.0)
    }
}

impl Source for FirstSample {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        NonZero::new(48_000).expect("not zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// What was measured for one buffer size.
pub struct Measured {
    pub buffer: String,
    pub rate: u32,
    /// The frames that the device thread was asked for in one call, the last time.
    pub frames: usize,
    /// Milliseconds from `Mixer::add` to the first pull, of each request, sorted.
    pub to_pull: Vec<f64>,
    /// Milliseconds from the call of the device thread to the device, of each call, sorted.
    pub to_device: Vec<f64>,
}

/// Measures `requests` requests through the default device with `buffer`, or with the
/// buffer that the engine asks for today (`None`), or gives `None` when there is no device.
pub fn measure(buffer: Option<BufferSize>, requests: usize) -> Option<Measured> {
    let mut builder = DeviceSinkBuilder::from_default_device().ok()?;
    if let Some(buffer) = buffer {
        builder = builder.with_buffer_size(buffer);
    }
    let mut sink = builder.open_stream().ok()?;
    sink.log_on_drop(false);
    let config = sink.config();
    let rate = config.sample_rate().get();
    let used = config.buffer_size().clone();
    let mut random = Random::new(7);
    let mut to_pull = Vec::new();
    for _ in 0..requests {
        let wait = 30.0 + 30.0 * random.signed();
        sleep(Duration::from_secs_f32(wait / 1000.0));
        let pulled = Arc::new(Mutex::new(None));
        let asked = Instant::now();
        sink.mixer().add(FirstSample {
            pulled: pulled.clone(),
            left: 4800,
        });
        if let Some(first) = wait_for(&pulled) {
            to_pull.push(first.duration_since(asked).as_secs_f64() * 1000.0);
        }
    }
    drop(sink);
    to_pull.sort_by(f64::total_cmp);
    let (to_device, frames) = device_delay(used.clone()).unwrap_or_default();
    Some(Measured {
        buffer: format!("{used:?}"),
        frames,
        rate,
        to_pull,
        to_device,
    })
}

fn wait_for(pulled: &Mutex<Option<Instant>>) -> Option<Instant> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(1) {
        if let Some(first) = *pulled.lock().expect("not poisoned") {
            return Some(first);
        }
        sleep(Duration::from_micros(200));
    }
    None
}

/// The delay from each call of the device thread to the device, as the driver predicts it,
/// over half a second of silence, in milliseconds and sorted, and the frames of the last call.
fn device_delay(buffer: BufferSize) -> Option<(Vec<f64>, usize)> {
    let device = cpal::default_host().default_output_device()?;
    let mut config = device.default_output_config().ok()?.config();
    config.buffer_size = buffer;
    let channels = usize::from(config.channels);
    let delays = Arc::new(Mutex::new(Vec::new()));
    let written = delays.clone();
    let frames = Arc::new(AtomicUsize::new(0));
    let frames_written = frames.clone();
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                data.fill(0.0);
                frames_written.store(data.len() / channels, Ordering::Relaxed);
                let stamp = info.timestamp();
                let delay = stamp.playback.duration_since(stamp.callback);
                if let Ok(mut delays) = written.lock() {
                    delays.push(delay.as_secs_f64() * 1000.0);
                }
            },
            |_| {},
            None,
        )
        .ok()?;
    stream.play().ok()?;
    sleep(Duration::from_millis(500));
    drop(stream);
    let mut delays = delays.lock().ok()?.clone();
    delays.sort_by(f64::total_cmp);
    Some((delays, frames.load(Ordering::Relaxed)))
}

/// The value at the share `at` of sorted values.
pub fn quantile(sorted: &[f64], at: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let index = ((sorted.len() - 1) as f64 * at).round() as usize;
    sorted[index]
}
