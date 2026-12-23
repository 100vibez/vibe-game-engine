//! Listen to the same fixed-step game and spatial mixer as the walkthrough, without a device.
use super::{enter_bridge, KeyCode, Walk};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use vibe_engine::audio::{AudioOutput, AudioOutputKind, AudioSource};
use vibe_engine::prelude::{Entity, Name, World};

const RATE: u32 = 48_000;
#[derive(Default)]
pub(super) struct Recording {
    samples: Vec<[f32; 2]>,
    whole: Vec<[f32; 2]>,
    voices: BTreeSet<String>,
    stone_steps: bool,
    shadow_steps: bool,
}
impl Recording {
    pub(super) fn frame(&mut self, world: &mut World) {
        let sources = world
            .query::<(Entity, &Name, &AudioSource)>()
            .iter(world)
            .map(|(e, n, _)| (e, n.as_str().to_owned()))
            .collect::<Vec<_>>();
        let mut mixer = world.resource_mut::<AudioOutput>();
        self.voices.extend(
            sources
                .into_iter()
                .filter(|(e, _)| mixer.is_playing(*e))
                .map(|(_, n)| n),
        );
        for step in mixer.steps() {
            use vibe_engine::audio::synth::StepsDescription;
            self.shadow_steps |= matches!(step.description, StepsDescription::Board(_));
            self.stone_steps |= matches!(step.description, StepsDescription::Grains(_));
        }
        if let Some(frames) = mixer.render(RATE as usize / 60) {
            self.whole.extend_from_slice(&frames);
            self.samples.extend(frames);
        }
    }
}

fn clip(w: &mut Walk, name: &str, expected: &[&str]) {
    let rec = w.recording.as_mut().expect("offline run");
    for cue in expected {
        assert!(
            rec.voices.contains(*cue),
            "{cue} missing from {name}: {:?}",
            rec.voices
        );
    }
    let peak = rec
        .samples
        .iter()
        .flatten()
        .map(|s| s.abs())
        .fold(0.0, f32::max);
    assert!((0.00001..1.0).contains(&peak), "{name} peak {peak}");
    if let Some(folder) = std::env::var_os("VIBE_FIRST_MINUTE_WAV") {
        wav(
            &Path::new(&folder).join(format!("{name}.wav")),
            &rec.samples,
        );
    }
    rec.samples.clear();
    rec.voices.clear();
}

fn wav(path: &Path, samples: &[[f32; 2]]) {
    let mut out = std::io::BufWriter::new(std::fs::File::create(path).expect("create WAV"));
    let bytes = u32::try_from(samples.len() * 4).expect("short clip");
    for part in [
        &b"RIFF"[..],
        &(36 + bytes).to_le_bytes(),
        b"WAVEfmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &2_u16.to_le_bytes(),
        &RATE.to_le_bytes(),
        &(RATE * 4).to_le_bytes(),
        &4_u16.to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &bytes.to_le_bytes(),
    ] {
        out.write_all(part).expect("WAV header");
    }
    for value in samples.iter().flatten() {
        out.write_all(&((value * 32767.0).round() as i16).to_le_bytes())
            .expect("PCM sample");
    }
    out.flush().expect("complete WAV");
}

#[test]
fn the_chamber_and_six_actions_sound_in_the_offline_game() {
    let mut w = Walk::with_audio(AudioOutputKind::Offline { sample_rate: RATE });
    w.wait(40);
    let bed = &w.recording.as_ref().expect("record").samples;
    assert!(bed
        .iter()
        .take(RATE as usize)
        .flatten()
        .any(|s| s.abs() > 0.00001));
    w.wait(300);
    clip(&mut w, "01-chamber", &[]);
    w.press(KeyCode::F);
    w.wait(210);
    clip(
        &mut w,
        "02-first-opening",
        &["Clasp click", "Hinge", "Sun tone"],
    );
    w.wait(8);
    w.press(KeyCode::E);
    w.wait(60);
    clip(&mut w, "03-take", &["Bowl lifted"]);
    seat_and_catch(&mut w);
    w.wait(8);
    w.press(KeyCode::F);
    w.wait(50);
    clip(&mut w, "05-close", &["Lid closes"]);
    w.press(KeyCode::E);
    w.wait(60);
    w.recording.as_mut().expect("record").samples.clear();
    enter_bridge(&mut w);
    assert!(w.recording.as_ref().expect("record").shadow_steps);
    clip(&mut w, "06-shadow-steps", &[]);
    w.walk(-0.15, -6.8);
    w.walk(0.5, -9.4);
    w.wait(210);
    w.walk(7.0, -9.4);
    w.wait(180);
    w.recording.as_mut().expect("record").samples.clear();
    w.press(KeyCode::F);
    w.wait(450);
    clip(
        &mut w,
        "07-answer",
        &["Great bowl answers", "Second partial", "Third partial"],
    );
    finish(&mut w);
}

fn seat_and_catch(w: &mut Walk) {
    w.walk(-10.0, 1.66);
    w.wait(270);
    w.walk(-5.3, 1.66);
    w.wait(180);
    w.walk(-1.0, 1.66);
    w.walk(0.0, 2.65);
    let rec = w.recording.as_mut().expect("record");
    assert!(rec.stone_steps, "stone sounded on the way down");
    assert!(!rec.shadow_steps, "stone has its own sound");
    rec.samples.clear();
    rec.voices.clear();
    w.press(KeyCode::E);
    w.wait(85);
    clip(w, "04-seat-and-catch", &["Bowl seated", "Shadow catches"]);
}

fn finish(w: &mut Walk) {
    w.wait(300);
    let whole = &w.recording.as_ref().expect("continuous take").whole;
    assert!(
        (60..=90).contains(&(whole.len() / RATE as usize)),
        "{} seconds",
        whole.len() / RATE as usize
    );
    assert!(
        whole.iter().flatten().all(|s| s.abs() < 0.70),
        "whole take needs headroom"
    );
    if let Some(dir) = std::env::var_os("VIBE_FIRST_MINUTE_WAV") {
        wav(&Path::new(&dir).join("08-first-minute.wav"), whole);
    }
}

#[test]
fn the_two_bowls_answer_an_octave_apart() {
    use vibe_engine::audio::SoundDescription;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../Content/Sounds");
    let read = |file: &str| {
        let text = std::fs::read_to_string(folder.join(file)).expect("authored cue");
        SoundDescription::parse(&text).expect("synth description")
    };
    let sun = read("sun-tone.vsound");
    let great = read("great-bowl-answers.vsound");
    assert_eq!(sun.pitch, great.pitch * 2.0);
    assert!(great.envelope.attack > sun.envelope.attack);
    let Some(folder) = std::env::var_os("VIBE_FIRST_MINUTE_WAV") else {
        return;
    };
    for file in ["bowl-seated", "shadow-catches"] {
        let mono = read(&format!("{file}.vsound")).render(1, RATE);
        let samples: Vec<_> = mono.iter().map(|&s| [s, s]).collect();
        wav(
            &Path::new(&folder).join(format!("{file}-solo.wav")),
            &samples,
        );
    }
}
