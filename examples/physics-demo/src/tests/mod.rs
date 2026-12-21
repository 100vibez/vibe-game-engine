//! The tests of REQ-AUDIO-030: the demo as `main` builds it, without a window, a GPU or a sound
//! device. The drops use fixed random choices, physics takes one 1/60 s step per frame and the
//! offline mixer gives 800 stereo frames at 48 kHz per frame. Every test starts a fresh demo.

mod controls;
mod drops;
mod walk;
mod weather;

use std::path::{Path as FilePath, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use vibe_engine::audio::AudioOutputKind;
use vibe_engine::core::{Clock, WindowReport};
use vibe_engine::ecs::EventReader;
use vibe_engine::prelude::*;
use vibe_engine::{Footstep, ImpactHit};

use super::configure;
use rand::SeedableRng;

use super::scene::{DropRng, Walker, GRAVEL, METAL, STONE, WOOD};

/// The seed of the random choices of the drops.
const SEED: u64 = 30;
/// The sample rate of the offline mixer.
const RATE: usize = 48_000;
/// The stereo frames of sound per frame of the demo: 1/60 s.
const PER_FRAME: usize = RATE / 60;
/// The frames of the demo in one second.
pub(super) const SECOND: usize = 60;
/// The text of a malformed surface file.
const MALFORMED: &[u8] = b"[impact\nnot a surface";
/// The reason the reader gives for a removed file.
const REMOVED: &str = "removed by the test";

/// What happens to `surfaces/wood.vsurface` when it is read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WoodFile {
    Shipped,
    /// Read only once the test lets it go.
    HeldBack,
    Missing,
    Malformed,
}

/// The reader of the shipped files, with the gate of a held-back wood file.
#[derive(Clone)]
struct Reader {
    wood: WoodFile,
    gate: Arc<(Mutex<bool>, Condvar)>,
}

impl Reader {
    fn read(&self, file: &FilePath) -> std::io::Result<Vec<u8>> {
        if !file.ends_with(WOOD) {
            return std::fs::read(file);
        }
        match self.wood {
            WoodFile::Shipped => std::fs::read(file),
            WoodFile::HeldBack => {
                let (open, opened) = &*self.gate;
                let mut open = open.lock().expect("the gate");
                while !*open {
                    open = opened.wait(open).expect("the gate");
                }
                std::fs::read(file)
            }
            WoodFile::Missing => Err(std::io::Error::new(std::io::ErrorKind::NotFound, REMOVED)),
            WoodFile::Malformed => Ok(MALFORMED.to_vec()),
        }
    }

    fn release(&self) {
        *self.gate.0.lock().expect("the gate") = true;
        self.gate.1.notify_all();
    }
}

/// The hits and steps that the engine released, each with the frame it was released in, and
/// the ground under the character at each step. Frame `f` gave the samples of
/// `frames(samples, f, f + 1)`.
#[derive(Default)]
pub(super) struct Heard {
    /// The frame being run.
    frame: usize,
    pub(super) hits: Vec<(usize, ImpactHit)>,
    pub(super) steps: Vec<(usize, Footstep, Option<Entity>)>,
}
vibe_engine::resource!(Heard);

fn hear(
    mut hits: EventReader<ImpactHit>,
    mut steps: EventReader<Footstep>,
    states: Query<&CharacterState, With<Walker>>,
    mut heard: ResMut<Heard>,
) {
    let frame = heard.frame;
    let ground = states.iter().next().and_then(|state| state.ground);
    let hits: Vec<_> = hits.read().map(|hit| (frame, hit.clone())).collect();
    heard.hits.extend(hits);
    let steps: Vec<_> = steps.read().map(|step| (frame, *step, ground)).collect();
    heard.steps.extend(steps);
}

/// The two halves of the path.
#[derive(Clone, Copy)]
pub(super) struct Path {
    pub(super) gravel: Entity,
    pub(super) wood: Entity,
}

/// The static body of the demo with the surface `file`.
fn ground_of(world: &mut World, file: &str) -> Entity {
    let mut query = world.query::<(Entity, &Surface, &RigidBodyType)>();
    let mut found = query
        .iter(world)
        .filter(|(_, surface, body)| surface.file == file && matches!(body, RigidBodyType::Static));
    found
        .next()
        .map(|(entity, _, _)| entity)
        .expect("a half of the path")
}

/// The demo, the samples it gave so far, the surfaces sounding after each frame and the
/// reader of its files.
pub(super) struct Demo {
    pub(super) app: App,
    pub(super) samples: Vec<[f32; 2]>,
    /// For each frame, the surface files whose hits or steps play after it.
    pub(super) playing: Vec<Vec<&'static str>>,
    known: Vec<(&'static str, SurfaceSounds)>,
    path: Path,
    reader: Reader,
}

impl Drop for Demo {
    fn drop(&mut self) {
        self.reader.release();
    }
}

impl Demo {
    /// A fresh demo whose surfaces are loaded, the wood file as `wood` says, before any time
    /// passes.
    pub(super) fn start(wood: WoodFile) -> Self {
        let reader = Reader {
            wood,
            gate: Arc::new((Mutex::new(false), Condvar::new())),
        };
        let reading = reader.clone();
        let settings = AudioSettings {
            output: AudioOutputKind::Offline {
                sample_rate: u32::try_from(RATE).expect("the rate fits"),
            },
            ..AudioSettings::default()
        };
        let mut app = App::new();
        app.insert_resource(AssetReader::new(move |file: &FilePath| reading.read(file)))
            .insert_resource(settings)
            .insert_resource(Clock::with_frames_of(Duration::ZERO))
            .add_plugin(DefaultPlugins);
        configure(&mut app, DropRng(rand::rngs::StdRng::seed_from_u64(SEED)));
        app.insert_resource(Heard::default());
        app.add_system_in(Phase::Derive, hear);
        let known = [STONE, WOOD, METAL, GRAVEL];
        let path = Path {
            gravel: ground_of(app.world_mut(), GRAVEL),
            wood: ground_of(app.world_mut(), WOOD),
        };
        let mut demo = Self {
            app,
            samples: Vec::new(),
            playing: Vec::new(),
            known: known
                .into_iter()
                .map(|file| (file, shipped(file)))
                .collect(),
            path,
            reader,
        };
        demo.settle(usize::from(wood == WoodFile::HeldBack));
        demo.app
            .world_mut()
            .resource_mut::<Clock>()
            .set_frame(Duration::from_secs_f64(1.0 / 60.0));
        demo
    }

    /// Runs frames with the clock still until only `held` files are still being read.
    fn settle(&mut self, held: usize) {
        self.app.update();
        for _ in 0..5000 {
            self.app.update();
            let queue = self.app.world().resource::<AssetQueue>();
            if queue.reading() == held && queue.copying() == 0 {
                self.app.update();
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the surfaces did not finish loading");
    }

    /// Lets the held-back wood file be read, and waits, with the clock still, until it is.
    pub(super) fn release_wood(&mut self) {
        self.reader.release();
        let frame = Duration::from_secs_f64(1.0 / 60.0);
        self.app
            .world_mut()
            .resource_mut::<Clock>()
            .set_frame(Duration::ZERO);
        self.settle(0);
        self.app
            .world_mut()
            .resource_mut::<Clock>()
            .set_frame(frame);
    }

    /// Runs `frames` frames, keeping their samples.
    pub(super) fn run(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(&[]);
        }
    }

    /// Runs one frame with what the window reported, keeping its samples.
    pub(super) fn frame(&mut self, reports: &[WindowReport]) {
        for report in reports {
            self.app.world_mut().send_event(*report);
        }
        self.app.world_mut().resource_mut::<Heard>().frame = self.frames();
        self.app.update();
        let mut output = self.app.world_mut().resource_mut::<AudioOutput>();
        let playing = sounding(&self.known, &output);
        let samples = output
            .render(PER_FRAME)
            .expect("the offline output renders");
        assert!(
            samples.iter().flatten().all(|sample| sample.is_finite()),
            "every sample is finite"
        );
        self.samples.extend(samples);
        self.playing.push(playing);
    }

    /// Whether `file` sounded after any frame of `from..to`.
    pub(super) fn sounded(&self, file: &str, from: usize, to: usize) -> bool {
        let frames = &self.playing[from..to.min(self.playing.len())];
        frames.iter().any(|files| files.contains(&file))
    }

    /// Presses `key` in one frame and lets it go in the next.
    pub(super) fn tap(&mut self, key: KeyCode) {
        self.frame(&[WindowReport::Key { key, pressed: true }]);
        self.frame(&[WindowReport::Key {
            key,
            pressed: false,
        }]);
    }

    /// Presses or lets go of `key` in the next frame.
    pub(super) fn key(&mut self, key: KeyCode, pressed: bool) {
        self.frame(&[WindowReport::Key { key, pressed }]);
    }

    /// Runs frames until `done` holds, at most `limit` of them; panics after the limit.
    pub(super) fn run_until(&mut self, limit: usize, mut done: impl FnMut(&Self) -> bool) {
        for _ in 0..limit {
            if done(self) {
                return;
            }
            self.frame(&[]);
        }
        assert!(done(self), "the demo did not get there in {limit} frames");
    }

    /// The frames run so far with the clock moving.
    pub(super) fn frames(&self) -> usize {
        self.samples.len() / PER_FRAME
    }

    pub(super) fn heard(&self) -> &Heard {
        self.app.world().resource::<Heard>()
    }

    pub(super) fn path(&self) -> Path {
        self.path
    }

    /// The character.
    pub(super) fn walker(&mut self) -> Entity {
        let world = self.app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Walker>>();
        query.iter(world).next().expect("the demo has a character")
    }

    /// The surface file of `entity`, if it has one.
    pub(super) fn surface_of(&self, entity: Entity) -> Option<String> {
        let surface = self.app.world().get::<Surface>(entity)?;
        Some(surface.file.clone())
    }

    /// The surface files of the voices of a hit, in the order of the hit.
    pub(super) fn voices_of(&self, hit: &ImpactHit) -> Vec<String> {
        let voices = hit.voices.iter();
        voices
            .filter_map(|voice| self.surface_of(voice.entity))
            .collect()
    }
}

/// The files of the surfaces whose hits or steps play.
fn sounding(known: &[(&'static str, SurfaceSounds)], output: &AudioOutput) -> Vec<&'static str> {
    let mut files = Vec::new();
    for (file, sounds) in known {
        let hit = sounds.impact.as_ref();
        let step = sounds.steps.as_ref();
        let hits = output
            .impacts()
            .any(|voice| Some(&voice.description) == hit);
        let steps = output.steps().any(|voice| Some(&voice.description) == step);
        if hits || steps {
            files.push(*file);
        }
    }
    files
}

fn shipped(file: &str) -> SurfaceSounds {
    let at: PathBuf = [env!("CARGO_MANIFEST_DIR"), "../../assets", file]
        .iter()
        .collect();
    let text = std::fs::read_to_string(at).expect("the shipped surface file");
    SurfaceSounds::parse(&text).expect("the shipped surface file is valid")
}

/// The root mean square of `samples`, over both channels.
pub(super) fn rms(samples: &[[f32; 2]]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().flatten().map(|sample| sample * sample).sum();
    #[allow(clippy::cast_precision_loss)]
    let count = (samples.len() * 2) as f32;
    (sum / count).sqrt()
}

/// The samples of frames `from..to` of the demo.
pub(super) fn between(samples: &[[f32; 2]], from: usize, to: usize) -> &[[f32; 2]] {
    &samples[from * PER_FRAME..(to * PER_FRAME).min(samples.len())]
}

/// Whether every sample is zero.
pub(super) fn silent(samples: &[[f32; 2]]) -> bool {
    samples.iter().flatten().all(|sample| *sample == 0.0)
}

/// The lines the demo wrote to the log, from every test of this binary.
pub(super) fn logged() -> Vec<String> {
    LOG.get_or_init(install_log)
        .lock()
        .expect("the log")
        .clone()
}

/// Starts keeping the log lines; call it before the demo starts.
pub(super) fn keep_log() {
    LOG.get_or_init(install_log);
}

static LOG: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

struct Kept;

impl log::Log for Kept {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record) {
        if let Some(lines) = LOG.get() {
            if self.enabled(record.metadata()) {
                let line = record.args().to_string();
                lines.lock().expect("the log").push(line);
            }
        }
    }

    fn flush(&self) {}
}

fn install_log() -> Mutex<Vec<String>> {
    log::set_logger(&Kept).expect("no other logger in the tests");
    log::set_max_level(log::LevelFilter::Warn);
    Mutex::new(Vec::new())
}
