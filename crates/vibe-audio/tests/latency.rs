//! The latency of the sound device for each size of its buffer, and its gaps under load
//! (issue #940, ADR-0121). Ignored by default: it needs a sound device, takes about two minutes
//! and plays silence. Run it with
//!
//! ```text
//! cargo test -p vibe-audio --test latency -- --ignored --nocapture
//! ```
//!
//! `VIBE_AUDIO_LOAD=8` adds eight busy threads to the program while it measures.
//!
//! Two things are measured for each size, opened as the engine opens the device. (1) From
//! `Mixer::add`, which the engine calls in the frame in which a sound starts, to the first
//! pull of the new source by the thread of the device: 40 requests at random times. (2) For
//! some seconds of silence, from cpal directly with the same buffer: the delay that the
//! driver reports from each call of the device thread to the moment its samples are played,
//! the calls that come later than their samples are due (gaps), and the underruns that the
//! driver reports.

use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};

use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rodio::cpal::{self, BufferSize};
use rodio::{ChannelCount, DeviceSinkBuilder, SampleRate, Source};
use vibe_audio::AudioSettings;

/// The sizes measured: what the system chooses, and frames per call.
const SIZES: [Option<u32>; 6] = [
    None,
    Some(128),
    Some(256),
    Some(512),
    Some(1024),
    Some(2048),
];

/// The requests of a sound for each size.
const REQUESTS: usize = 40;

/// The seconds of silence over which the device delay and the gaps are measured.
const SECONDS: u64 = 10;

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
        pulled.get_or_insert_with(Instant::now);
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

/// One call of the device thread: when it came, when its samples play, and its frames.
#[derive(Clone, Copy)]
struct Call {
    callback: Duration,
    playback: Duration,
    frames: usize,
}

/// What the driver did over some seconds of silence.
#[derive(Default)]
struct Device {
    /// Milliseconds from each call to its samples being played, sorted.
    delays: Vec<f64>,
    /// The frames of the last call.
    frames: usize,
    /// The calls whose samples were due before they came, and their sum in milliseconds.
    gaps: usize,
    gap_ms: f64,
    /// The underruns that the driver reported.
    underruns: usize,
}

fn buffer_size(frames: Option<u32>) -> BufferSize {
    frames.map_or(BufferSize::Default, BufferSize::Fixed)
}

/// Milliseconds from `Mixer::add` to the first pull of each request, sorted; `None` when the
/// device does not open with this size.
fn to_first_pull(frames: Option<u32>) -> Option<Vec<f64>> {
    let builder = DeviceSinkBuilder::from_default_device().ok()?;
    let mut sink = builder
        .with_buffer_size(buffer_size(frames))
        .open_stream()
        .ok()?;
    sink.log_on_drop(false);
    let mut random = 7_u32;
    let mut pulls = Vec::new();
    for _ in 0..REQUESTS {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        sleep(Duration::from_micros(u64::from(random >> 16) % 60_000));
        let pulled = Arc::new(Mutex::new(None));
        let asked = Instant::now();
        sink.mixer().add(FirstSample {
            pulled: pulled.clone(),
            left: 4800,
        });
        if let Some(first) = wait_for(&pulled) {
            pulls.push(first.duration_since(asked).as_secs_f64() * 1000.0);
        }
    }
    pulls.sort_by(f64::total_cmp);
    Some(pulls)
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

/// The calls of the device thread over [`SECONDS`] of silence, and the underruns reported.
fn device_calls(frames: Option<u32>) -> Option<(Vec<Call>, usize, u32)> {
    let device = cpal::default_host().default_output_device()?;
    let mut config = device.default_output_config().ok()?.config();
    config.buffer_size = buffer_size(frames);
    let rate = config.sample_rate;
    let channels = usize::from(config.channels);
    let calls = Arc::new(Mutex::new(Vec::with_capacity(20_000)));
    let written = calls.clone();
    let underruns = Arc::new(AtomicUsize::new(0));
    let counted = underruns.clone();
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                data.fill(0.0);
                let stamp = info.timestamp();
                let call = Call {
                    callback: Duration::from_nanos(stamp.callback.as_nanos() as u64),
                    playback: Duration::from_nanos(stamp.playback.as_nanos() as u64),
                    frames: data.len() / channels,
                };
                if let Ok(mut calls) = written.lock() {
                    calls.push(call);
                }
            },
            move |err| {
                if matches!(err.kind(), cpal::ErrorKind::Xrun) {
                    counted.fetch_add(1, Ordering::Relaxed);
                }
            },
            None,
        )
        .ok()?;
    stream.play().ok()?;
    sleep(Duration::from_secs(SECONDS));
    drop(stream);
    let calls = calls.lock().ok()?.clone();
    Some((calls, underruns.load(Ordering::Relaxed), rate))
}

/// The delays, gaps and underruns of the device with a buffer size.
fn device(frames: Option<u32>) -> Option<Device> {
    let (calls, underruns, rate) = device_calls(frames)?;
    let mut measured = Device {
        underruns,
        frames: calls.last().map_or(0, |call| call.frames),
        ..Device::default()
    };
    for (before, call) in calls.iter().zip(calls.iter().skip(1)) {
        let due = before.playback + Duration::from_secs_f64(before.frames as f64 / f64::from(rate));
        let late = call.playback.saturating_sub(due).as_secs_f64() * 1000.0;
        if late > 1.0 {
            measured.gaps += 1;
            measured.gap_ms += late;
        }
    }
    // The first calls fill the buffer before the device starts; their delay is not one of
    // the running stream.
    for call in calls.iter().skip(4) {
        let delay = call.playback.saturating_sub(call.callback);
        measured.delays.push(delay.as_secs_f64() * 1000.0);
    }
    measured.delays.sort_by(f64::total_cmp);
    Some(measured)
}

/// The value at the share `at` of sorted values.
fn quantile(sorted: &[f64], at: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let index = ((sorted.len() - 1) as f64 * at).round() as usize;
    sorted[index]
}

/// Computes until `stop` is set.
fn spin(stop: &AtomicBool) {
    let mut x = 1_u64;
    while !stop.load(Ordering::Relaxed) {
        x = std::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005));
    }
}

/// Busy threads that load the machine until they are stopped.
struct Load {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Load {
    fn start(threads: usize) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let threads = (0..threads)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || spin(&stop))
            })
            .collect();
        Self { stop, threads }
    }

    fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        for thread in self.threads {
            thread.join().expect("a busy thread ends");
        }
    }
}

fn row(frames: Option<u32>) -> String {
    let name = frames.map_or("system".to_string(), |frames| frames.to_string());
    let Some(pulls) = to_first_pull(frames) else {
        return format!("| {name} | the device does not open with it |");
    };
    let device = device(frames).unwrap_or_default();
    let pull = quantile(&pulls, 0.5);
    let delay = quantile(&device.delays, 0.5);
    format!(
        "| {name} | {} | {pull:.1}, {:.1}, {:.1} | {delay:.1}, {:.1} | {:.0} | {} ({:.0} ms) | {} |",
        device.frames,
        quantile(&pulls, 0.9),
        quantile(&pulls, 1.0),
        quantile(&device.delays, 0.0),
        pull + delay,
        device.gaps,
        device.gap_ms,
        device.underruns,
    )
}

#[test]
#[ignore = "needs a sound device, takes about two minutes; run with --ignored --nocapture"]
fn latency_of_each_device_buffer() {
    if cpal::default_host().default_output_device().is_none() {
        println!("No sound device: nothing measured.");
        return;
    }
    let threads = std::env::var("VIBE_AUDIO_LOAD")
        .ok()
        .and_then(|threads| threads.parse().ok())
        .unwrap_or(0);
    let load = Load::start(threads);
    println!(
        "Host {:?}, {threads} busy threads.",
        cpal::default_host().id()
    );
    println!(
        "The engine's default: {:?}.",
        AudioSettings::default().device_buffer
    );
    println!(
        "| Buffer | Frames per call | To the first pull, ms: median, 90 %, max \
         | Call to device, ms: median, min | Request to sound, ms | Gaps | Underruns |"
    );
    println!("|---|---|---|---|---|---|---|");
    for frames in SIZES {
        println!("{}", row(frames));
    }
    load.stop();
}
