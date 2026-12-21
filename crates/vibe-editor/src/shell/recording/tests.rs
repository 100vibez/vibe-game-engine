use super::*;
use egui::Key;
use egui_kittest::{kittest::Queryable, Harness};
use tempfile::TempDir;

const OFFLINE: AudioOutputKind = AudioOutputKind::Offline { sample_rate: 8000 };

// Generated with soundfile: 2,000 stereo frames at 8 kHz, sine waves of amplitude
// 0.5 at 440 Hz left and 660 Hz right. Vorbis may decode a longer final block.
const STEREO: &[u8] = include_bytes!("stereo.ogg");

fn wav(frames: u32) -> Vec<u8> {
    let n = 2 * frames;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + n).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    for value in [16u32, 1 | (1 << 16), 8000, 16000, 2 | (16 << 16)] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(b"data");
    bytes.extend(n.to_le_bytes());
    for i in 0..frames {
        let sample = if i == 0 { 16384i16 } else { -8192 };
        bytes.extend(sample.to_le_bytes());
    }
    bytes
}

fn read(bytes: &[u8]) -> Recording {
    let dir = TempDir::new().expect("temporary assets");
    let path = dir.path().join("cue");
    std::fs::write(&path, bytes).expect("fixture");
    let mut recording = Recording::read(&path).expect("decoded recording");
    assert_eq!(std::fs::read(path).expect("unchanged source"), bytes);
    assert!(recording.pending.is_none() && recording.output.is_none());
    recording.kind = OFFLINE;
    recording
}

#[test]
fn req_editor_292_duration_rounds_decoded_frames_without_output() {
    for (frames, expected) in [(839, "0.10"), (840, "0.11"), (841, "0.11")] {
        let sound = read(&wav(frames)).sound;
        assert_eq!(duration(sound.duration()), format!("Duration {expected} s"));
    }
    let sound = read(STEREO).sound;
    assert_eq!(sound.channels(), 2);
    assert_eq!(sound.sample_rate(), 8000);
    assert_eq!(duration(sound.duration()), "Duration 0.26 s");
}

#[test]
fn req_editor_292_bad_files_name_the_source_and_give_no_duration() {
    let dir = TempDir::new().expect("temporary assets");
    let path = dir.path().join("broken.wav");
    for bytes in [None, Some(b"RIFF".as_slice()), Some(b"fLaC")] {
        if let Some(data) = bytes {
            std::fs::write(&path, data).expect("fixture");
        }
        let reason = Recording::read(&path).err().expect("no playable recording");
        assert!(reason.contains("broken.wav: "));
        assert!(!reason.contains("Duration"));
    }
}

fn wait_for_open(h: &mut Harness<'_, Recording>) {
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while h.state().pending.is_some() {
        assert!(std::time::Instant::now() < end, "opening timed out");
        std::thread::yield_now();
        h.step();
    }
    h.step();
}

fn render(h: &mut Harness<'_, Recording>, frames: usize) -> Vec<[f32; 2]> {
    h.state_mut()
        .output
        .as_mut()
        .expect("playing")
        .render(frames)
        .expect("offline")
}

#[test]
fn req_editor_297_fresh_keys_only_stop_or_play_from_the_first_frame() {
    let mut h = Harness::new_ui_state(|ui, r| r.show(ui, false), read(&wav(800)));
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert!(h.get_by_label("Play").is_focused());
    for key in [Key::Enter, Key::Space] {
        h.key_down(key);
        h.step();
        wait_for_open(&mut h);
        h.get_by_label("Stop");
        assert_eq!(render(&mut h, 1), [[0.5; 2]]);
        h.key_down(key);
        h.step();
        assert_eq!(render(&mut h, 1), [[-0.25; 2]]);
        h.key_up(key);
        h.step();
        h.key_press(key);
        h.run_steps(3);
        h.get_by_label("Play");
        assert!(h.state().output.is_none() && h.state().pending.is_none());
    }
}

#[test]
fn req_editor_297_failed_open_keeps_duration_then_retry_plays_stereo_once() {
    let mut recording = read(STEREO);
    recording.kind = AudioOutputKind::Off;
    let mut h = Harness::new_ui_state(|ui, r| r.show(ui, false), recording);
    h.get_by_label("Play").click();
    h.run_steps(4);
    wait_for_open(&mut h);
    h.get_by_label("Sound output is unavailable.");
    h.get_by_label("Duration 0.26 s");
    h.state_mut().kind = OFFLINE;
    h.get_by_label("Play").click();
    h.run_steps(4);
    wait_for_open(&mut h);
    h.get_by_label("Stop");
    assert!(h.state().error.is_none());
    let frames = render(&mut h, 4096);
    assert!(frames.iter().any(|[l, r]| (l - r).abs() > 0.3));
    assert!(frames[3000..].iter().all(|f| *f == [0.0; 2]));
    h.step();
    h.get_by_label("Play");
    assert!(h.state().output.is_none());
}

#[test]
fn req_editor_297_cancelled_opens_cannot_start_even_after_game_play() {
    let mut recording = read(&wav(800));
    let (tx, rx) = mpsc::channel();
    recording.pending = Some(rx);
    recording.stop();
    assert!(tx.send(RecordingOutput::open(OFFLINE)).is_err());

    let (tx, rx) = mpsc::channel();
    recording.pending = Some(rx);
    let mut h = Harness::new_ui_state(|ui, (r, game)| r.show(ui, *game), (recording, true));
    h.get_by_label("Stop the game to preview this recording.");
    assert!(tx.send(RecordingOutput::open(OFFLINE)).is_err());
    h.state_mut().1 = false;
    h.step();
    h.get_by_label("Play");
    assert!(h.state().0.output.is_none());
}
