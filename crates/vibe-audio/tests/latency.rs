//! The latency of the sound device for each size of its buffer, and its gaps under load
//! (issue #940, ADR-0122). Ignored by default: it needs a sound device, takes about two minutes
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
//! pull of the new source off the asking thread: 40 requests at random times. (2) For some
//! seconds of silence, from cpal directly with the same buffer: the delay from each call of
//! the device thread to the time of play that cpal gives with it (computed by cpal from what
//! the driver reports; on CoreAudio, a fixed latency added to the time of the call), the calls
//! that come later than their samples are due (gaps), and the underruns that the driver
//! reports.
//!
//! The new source plays at the rate of the device. At another rate, rodio converts it, and
//! the converter reads its first samples in `Mixer::add` itself, on the thread that asks: the
//! first pull would then say nothing about the device thread (issue #954). A first pull is
//! counted only when it is made off the asking thread; that excludes the asker, but does not
//! prove which thread pulled.
//!
//! A size that the device does not open is reported as unavailable. The test fails when a
//! first pull is made on the asking thread, when a request is never pulled, when the device
//! thread is called four times or fewer, when the stream reports an error other than an
//! underrun, when the stream and the sink run at different rates, or when no size is measured.
//!
//! "Request to sound" adds the medians of two measurements made in different streams: it is an
//! estimate. "Gaps" are the calls whose time of play, as cpal reports it, comes more than 1 ms
//! after the end of the call before. Nothing is measured at the speakers.

use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, JoinHandle, ThreadId};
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

/// When, and on which thread, a source was first pulled.
type Pulled = Arc<Mutex<Option<(Instant, ThreadId)>>>;

/// A silent source that writes when, and on which thread, its first sample is pulled.
struct FirstSample {
    pulled: Pulled,
    left: usize,
    rate: SampleRate,
}

impl FirstSample {
    /// A tenth of a second of silence at `rate`.
    fn new(pulled: Pulled, rate: SampleRate) -> Self {
        let left = rate.get() as usize / 10;
        Self { pulled, left, rate }
    }
}

impl Iterator for FirstSample {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let mut pulled = self.pulled.lock().expect("not poisoned");
        pulled.get_or_insert_with(|| (Instant::now(), std::thread::current().id()));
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
        self.rate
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
    /// The other errors that the stream reported.
    errors: usize,
    /// The calls of the device thread.
    calls: usize,
    /// The rate of the stream.
    rate: u32,
}

/// The first pulls of the requests of a sound with one size.
struct Pulls {
    /// Milliseconds from `Mixer::add` to the first pull, sorted, of the requests pulled by
    /// another thread than the one that asked.
    ms: Vec<f64>,
    /// The requests whose first pull was made on the thread that asked.
    on_asking_thread: usize,
    /// The requests that were not pulled within a second.
    missing: usize,
    /// The rate of the device, and of the requests.
    rate: SampleRate,
}

fn buffer_size(frames: Option<u32>) -> BufferSize {
    frames.map_or(BufferSize::Default, BufferSize::Fixed)
}

/// Adds a request of a sound at `rate` to `mixer`, whose first pull is written into `pulled`.
/// The measurement passes the rate of the sink that it opened, so that rodio does not convert
/// the sound and read it in `Mixer::add`.
fn request(mixer: &rodio::mixer::Mixer, pulled: &Pulled, rate: SampleRate) {
    mixer.add(FirstSample::new(pulled.clone(), rate));
}

/// The first pull of each request, at the rate of the sink; `None` when the device does not
/// open with this size.
fn to_first_pull(frames: Option<u32>) -> Option<Pulls> {
    let builder = DeviceSinkBuilder::from_default_device().ok()?;
    let mut sink = builder
        .with_buffer_size(buffer_size(frames))
        .open_stream()
        .ok()?;
    sink.log_on_drop(false);
    let rate = sink.config().sample_rate();
    let asking = std::thread::current().id();
    let mut random = 7_u32;
    let mut pulls = Pulls {
        ms: Vec::new(),
        on_asking_thread: 0,
        missing: 0,
        rate,
    };
    for _ in 0..REQUESTS {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        sleep(Duration::from_micros(u64::from(random >> 16) % 60_000));
        let pulled = Arc::new(Mutex::new(None));
        let asked = Instant::now();
        request(sink.mixer(), &pulled, rate);
        match wait_for(&pulled) {
            Some((_, thread)) if thread == asking => pulls.on_asking_thread += 1,
            Some((first, _)) => pulls
                .ms
                .push(first.duration_since(asked).as_secs_f64() * 1000.0),
            None => pulls.missing += 1,
        }
    }
    pulls.ms.sort_by(f64::total_cmp);
    Some(pulls)
}

fn wait_for(pulled: &Mutex<Option<(Instant, ThreadId)>>) -> Option<(Instant, ThreadId)> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(1) {
        if let Some(first) = *pulled.lock().expect("not poisoned") {
            return Some(first);
        }
        sleep(Duration::from_micros(200));
    }
    None
}

/// The calls of the device thread over [`SECONDS`] of silence, the underruns and the other
/// errors reported, and the rate.
fn device_calls(frames: Option<u32>) -> Option<(Vec<Call>, [usize; 2], u32)> {
    let device = cpal::default_host().default_output_device()?;
    let mut config = device.default_output_config().ok()?.config();
    config.buffer_size = buffer_size(frames);
    let rate = config.sample_rate;
    let channels = usize::from(config.channels);
    let calls = Arc::new(Mutex::new(Vec::with_capacity(20_000)));
    let written = calls.clone();
    let underruns = Arc::new(AtomicUsize::new(0));
    let counted = underruns.clone();
    let errors = Arc::new(AtomicUsize::new(0));
    let erred = errors.clone();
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
                } else {
                    erred.fetch_add(1, Ordering::Relaxed);
                }
            },
            None,
        )
        .ok()?;
    stream.play().ok()?;
    sleep(Duration::from_secs(SECONDS));
    drop(stream);
    let calls = calls.lock().ok()?.clone();
    let reported = [
        underruns.load(Ordering::Relaxed),
        errors.load(Ordering::Relaxed),
    ];
    Some((calls, reported, rate))
}

/// The delays, gaps and underruns of the device with a buffer size.
fn device(frames: Option<u32>) -> Option<Device> {
    let (calls, [underruns, errors], rate) = device_calls(frames)?;
    let mut measured = Device {
        underruns,
        errors,
        calls: calls.len(),
        rate,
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

/// The row of the table for a size, and what makes its measurement invalid.
/// The outcome of one size: not opened by the device, or measured, with what makes the
/// measurement invalid.
enum Size {
    Unavailable(String),
    Measured(String, Vec<String>),
}

fn row(frames: Option<u32>) -> Size {
    let name = frames.map_or("system".to_string(), |frames| frames.to_string());
    let Some(pulls) = to_first_pull(frames) else {
        return Size::Unavailable(format!(
            "| {name} | unavailable: the device does not open with this size |"
        ));
    };
    let Some(device) = device(frames) else {
        let invalid = format!("{name}: the sink opened, but the stream of cpal did not");
        return Size::Measured(format!("| {name} | not measured |"), vec![invalid]);
    };
    let mut invalid = Vec::new();
    if pulls.on_asking_thread > 0 {
        invalid.push(format!(
            "{name}: {} first pulls on the asking thread",
            pulls.on_asking_thread
        ));
    }
    if pulls.missing > 0 {
        invalid.push(format!("{name}: {} requests not pulled", pulls.missing));
    }
    if device.calls <= 4 {
        invalid.push(format!(
            "{name}: the device thread was called {} times, so no delay is measured",
            device.calls
        ));
    }
    if device.rate != pulls.rate.get() {
        invalid.push(format!(
            "{name}: the stream runs at {} Hz and the sink at {} Hz",
            device.rate, pulls.rate
        ));
    }
    if device.errors > 0 {
        invalid.push(format!("{name}: {} stream errors", device.errors));
    }
    println!(
        "{name}: sink {} Hz, stream {} Hz, {} of {REQUESTS} first pulls off the asking thread, \
         {} calls of the device",
        pulls.rate,
        device.rate,
        pulls.ms.len(),
        device.calls
    );
    Size::Measured(table_row(&name, &pulls.ms, &device), invalid)
}

/// A row of the table from the first pulls and the calls of the device.
fn table_row(name: &str, pulls: &[f64], device: &Device) -> String {
    let pull = quantile(pulls, 0.5);
    let delay = quantile(&device.delays, 0.5);
    format!(
        "| {name} | {} | {pull:.1}, {:.1}, {:.1} | {delay:.1}, {:.1} | {:.0} | {} ({:.0} ms) | {} |",
        device.frames,
        quantile(pulls, 0.9),
        quantile(pulls, 1.0),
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
    // Run by hand, as it is ignored: without a device it measures nothing, which is a failure.
    assert!(
        cpal::default_host().default_output_device().is_some(),
        "No sound device: nothing measured"
    );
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
        "| Buffer | Frames per call | First pull off the asking thread, ms: median, 90 %, max \
         | Call to device computed by cpal, ms: median, min \
         | Request to sound, estimate: sum of the medians, ms \
         | Gaps: times of play later by more than 1 ms | Underruns |"
    );
    println!("|---|---|---|---|---|---|---|");
    let mut invalid = Vec::new();
    let mut measured = 0;
    for frames in SIZES {
        match row(frames) {
            Size::Unavailable(row) => println!("{row}"),
            Size::Measured(row, problems) => {
                println!("{row}");
                measured += usize::from(problems.is_empty());
                invalid.extend(problems);
            }
        }
    }
    load.stop();
    assert!(
        invalid.is_empty(),
        "the measurement is not valid: {invalid:?}"
    );
    assert!(measured > 0, "the device opened with none of the sizes");
}

/// The fault of #954, without a device: a source at another rate than the mixer is pulled by
/// `Mixer::add` itself, on the asking thread, while a source at the mixer's rate is first
/// pulled by the thread that plays the mixer.
#[test]
fn a_source_at_the_rate_of_the_mixer_is_not_pulled_by_add() {
    let stereo = NonZero::new(2).expect("not zero");
    for (mixer_rate, source_rate) in [(44_100, 44_100), (48_000, 48_000), (44_100, 48_000)] {
        let mixer_rate = NonZero::new(mixer_rate).expect("not zero");
        let (mixer, mut played) = rodio::mixer::mixer(stereo, mixer_rate);
        let pulled = if source_rate == mixer_rate.get() {
            // As the measurement asks: at the rate of the mixer that it opened.
            let pulled = Arc::new(Mutex::new(None));
            request(&mixer, &pulled, mixer_rate);
            pulled
        } else {
            // As the test asked before #954: at 48 kHz, whatever the rate of the device.
            let pulled = Arc::new(Mutex::new(None));
            let rate = NonZero::new(source_rate).expect("not zero");
            mixer.add(FirstSample::new(pulled.clone(), rate));
            pulled
        };
        let by_add = pulled.lock().expect("not poisoned").is_some();
        assert_eq!(
            by_add,
            mixer_rate.get() != source_rate,
            "{mixer_rate} Hz, {source_rate} Hz"
        );
        let player = std::thread::spawn(move || {
            played.next();
            std::thread::current().id()
        });
        let player = player.join().expect("the player thread ends");
        let (_, first) = pulled.lock().expect("not poisoned").expect("pulled");
        assert_eq!(
            first == player,
            !by_add,
            "{mixer_rate} Hz, {source_rate} Hz"
        );
    }
}
