//! REQ-AUDIO-008: a buffer size that the sound device does not take gives the size that the
//! system chooses, with one line in the log, and the sounds play. Whether the machine has a
//! sound device is told by an app with the default settings: without one, as in CI, nothing
//! more is checked. The sounds have a volume of 0.
//!
//! The logger of a test program is set once, so this file has one test that writes to it.

mod common;

use std::sync::Mutex;

use common::*;
use vibe_audio::{AudioOutputKind, AudioSettings, AudioSource, DeviceBuffer, OutputStatus};
use vibe_core::ecs::Entity;
use vibe_core::App;

/// The messages of the log.
static MESSAGES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if let Ok(mut messages) = MESSAGES.lock() {
            messages.push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// More frames than any device takes: 349 s at 48 kHz.
const TOO_LARGE: u32 = 1 << 24;

/// The status of the output of an app with `settings` and two sounds, and the two sounds.
fn opened(settings: AudioSettings) -> (App, [Entity; 2]) {
    let mut app = app(&[("hum.wav", level_wav(0.5, 1.0))]);
    app.world_mut().insert_resource(settings);
    let hum = spawn(&mut app, AudioSource::new("hum.wav").with_volume(0.0));
    let step = spawn(&mut app, AudioSource::new("hum.wav").with_volume(0.0));
    for _ in 0..3 {
        app.update();
    }
    (app, [hum, step])
}

#[test]
fn req_audio_008_a_buffer_that_the_device_does_not_take_gives_the_size_of_the_system() {
    log::set_logger(&Recorder).expect("the only logger of this program");
    log::set_max_level(log::LevelFilter::Warn);
    let (usual, _) = opened(AudioSettings::default());
    if output(&usual).status() == OutputStatus::None {
        println!("No sound device: the fallback is not checked.");
        return;
    }
    drop(usual);

    let (app, sounds) = opened(AudioSettings {
        output: AudioOutputKind::Device,
        device_buffer: DeviceBuffer::Frames(TOO_LARGE),
        ..AudioSettings::default()
    });
    assert_eq!(output(&app).status(), OutputStatus::Device);
    assert!(sounds.iter().all(|sound| output(&app).is_playing(*sound)));
    if cfg!(target_os = "windows") {
        // Windows shares the device in its own periods and takes any size of the buffer.
        return;
    }
    let messages = MESSAGES.lock().expect("the messages");
    let said = messages
        .iter()
        .filter(|m| m.contains(&format!("does not take a buffer of {TOO_LARGE} frames")))
        .count();
    assert_eq!(said, 1, "{messages:?}");
}
