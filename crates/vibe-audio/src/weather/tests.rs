//! A fading voice can outlive its entity. Another branch changing state must
//! neither silence it early nor leave its player permanently on hold.
use super::*;
use crate::sounds::Play;
use crate::voice::Samples as FileSamples;
use crate::{AudioOutputKind, AudioPlugin, AudioSettings, AudioSource, Sound};
use vibe_core::{App, CorePlugin};

fn app() -> App {
    let mut app = App::new();
    app.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: 48000 },
        max_voices: 1,
        ..Default::default()
    });
    app.add_plugin(CorePlugin);
    app.add_plugin(AudioPlugin);
    app
}

fn render(app: &mut App) -> Vec<[f32; 2]> {
    app.world_mut()
        .resource_mut::<AudioOutput>()
        .render(512)
        .expect("offline")
}

fn check_tail(app: &mut App) {
    assert_eq!(app.world().resource::<AudioOutput>().fading.len(), 1);
    let other = app.world_mut().spawn(());
    assert!(app.world_mut().set_active(other, false));
    app.update();
    assert!(!app.world().is_active(other));
    let samples = render(app);
    assert!(samples[..239].iter().flatten().any(|&v| v != 0.));
    assert!(samples[240..].iter().flatten().all(|&v| v == 0.));
    app.update();
    assert!(app.world().resource::<AudioOutput>().fading.is_empty());
}

#[test]
fn req_audio_023_despawned_rain_finishes_fading_when_another_branch_suspends() {
    let mut app = app();
    let entity = app.world_mut().spawn(RainSound {
        drops_per_second: 2200.,
        priority: 0,
    });
    app.update();
    for _ in 0..5 {
        render(&mut app);
    }
    app.world_mut().despawn(entity);
    app.update();
    check_tail(&mut app);
}

#[test]
fn req_audio_012_displaced_source_finishes_fading_after_despawn_and_suspension_elsewhere() {
    let mut app = app();
    let source = AudioSource::new("hum").not_spatial();
    let entity = app.world_mut().spawn(source.clone());
    let sound = Sound {
        samples: vec![0.5; 1024],
        channels: std::num::NonZero::new(1).expect("mono"),
        rate: std::num::NonZero::new(48000).expect("rate"),
        made: None,
    };
    let settings = *app.world().resource::<AudioSettings>();
    let play = Play::File(Box::new(FileSamples::new(Arc::new(sound), true)));
    {
        let mut output = app.world_mut().resource_mut::<AudioOutput>();
        output.open(settings);
        output.start(entity, &source, (play, false), (1., 1.));
        output.render(512).expect("offline");
        let stronger = Rank {
            kept: false,
            priority: 1,
            level: 1.,
        };
        assert_eq!(output.make_room(&[stronger]), [true]);
    }
    app.world_mut().despawn(entity);
    check_tail(&mut app);
}
