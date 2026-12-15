//! REQ-AUDIO-005: the engine runs with the default output, whether the machine has a sound
//! device or not. The sound of the test has a volume of 0, so nothing is heard.

mod common;

use common::*;
use vibe_audio::{AudioOutputKind, AudioSettings, AudioSource, OutputStatus};

#[test]
fn req_audio_005_the_default_output_is_the_device_or_none() {
    let mut app = app(&[("hum.wav", level_wav(0.5, 0.2))]);
    app.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Device,
        ..AudioSettings::default()
    });
    let hum = spawn(&mut app, AudioSource::new("hum.wav").with_volume(0.0));
    for _ in 0..3 {
        app.update();
    }

    let status = output(&app).status();
    assert!(
        matches!(status, OutputStatus::Device | OutputStatus::None),
        "{status:?}"
    );
    if status == OutputStatus::None {
        assert!(!output(&app).is_playing(hum));
    }
}
