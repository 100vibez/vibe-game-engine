//! REQ-AUDIO-005: without a sound output the engine runs, plays nothing and says so once in
//! the log; an app without sounds does not open the output.
//!
//! The logger of a test program is set once, so this file has one test that writes to it.

mod common;

use std::sync::Mutex;

use common::*;
use vibe_audio::{AudioOutputKind, AudioSettings, AudioSource, OutputStatus};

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

#[test]
fn req_audio_005_without_an_output_nothing_plays_and_the_log_says_so_once() {
    log::set_logger(&Recorder).expect("the only logger of this program");
    log::set_max_level(log::LevelFilter::Warn);
    let mut app = app(&[("hum.wav", level_wav(0.5, 1.0))]);
    app.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Off,
        ..AudioSettings::default()
    });
    let hum = spawn(&mut app, AudioSource::new("hum.wav").looping());
    app.update();
    let step = spawn(&mut app, AudioSource::new("hum.wav"));
    for _ in 0..10 {
        app.update();
    }
    app.world_mut()
        .get_mut::<AudioSource>(step)
        .expect("a source")
        .play();
    app.update();

    assert_eq!(output(&app).status(), OutputStatus::None);
    assert!(!output(&app).is_playing(hum));
    assert!(!output(&app).is_playing(step));
    assert_eq!(output(&app).voices(), 0);
    let messages = MESSAGES.lock().expect("the messages");
    let said = messages
        .iter()
        .filter(|m| m.contains("No sound is played"))
        .count();
    assert_eq!(said, 1, "{messages:?}");
}

#[test]
fn req_audio_005_an_app_without_sounds_does_not_open_the_output() {
    let mut app = app(&[]);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(output(&app).status(), OutputStatus::NotOpen);

    spawn(&mut app, AudioSource::new("missing.wav"));
    app.update();
    assert_eq!(output(&app).status(), OutputStatus::Offline);
}
