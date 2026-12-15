//! A thread that looks at the sources of the game twice a second and says when they changed
//! (REQ-EDITOR-257, ADR-0114). It finds them with `cargo metadata` when it starts and again
//! when a manifest changed; the session decides what to do about a change.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::sources::{changed_files, metadata_command, sources_of, Snapshot, Sources};
use super::BuildWaker;

/// How often the thread looks at the sources.
pub(crate) const LOOK_INTERVAL: Duration = Duration::from_millis(500);

/// How long the thread waits before it asks Cargo again, after Cargo could not describe the
/// workspace, for example while a manifest has a mistake.
const METADATA_RETRY: Duration = Duration::from_secs(5);

/// What is watched: the game's package, and the project that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WatchedGame {
    /// The folder of the project, in which Cargo runs.
    pub(crate) root: PathBuf,
    /// The package of the game.
    pub(crate) package: String,
    /// The program of the package that the section `[game]` names, if any.
    pub(crate) bin: Option<String>,
    /// The manifest that the section `[game]` names, if any.
    pub(crate) manifest: Option<PathBuf>,
    /// The arguments that the section `[game]` gives the program.
    pub(crate) arguments: Vec<String>,
    /// What is left out of the look: the folders and files of the project that are not
    /// sources, should the project be in the folder of the package.
    pub(crate) left_out: Vec<PathBuf>,
}

/// What the thread says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WatchEvent {
    /// It looked at the sources: this many files.
    Watching(usize),
    /// A file of the sources changed at this time, or one was added or removed.
    Changed(Instant),
    /// Cargo could not say what the sources are, for this reason.
    Failed(String),
}

/// The thread, and what it said.
pub(crate) struct SourceWatch {
    events: Receiver<WatchEvent>,
    stop: Arc<AtomicBool>,
}

impl SourceWatch {
    /// Starts watching `game`; `wake`, when given, is called after each change and each
    /// failure that the thread says, so that the window takes it up.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub(crate) fn start(game: WatchedGame, wake: Option<BuildWaker>) -> std::io::Result<Self> {
        let (send, events) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let looker = Looker::new(game, send, stopped, wake);
        std::thread::Builder::new()
            .name("watch game sources".to_owned())
            .spawn(move || looker.run())?;
        Ok(Self { events, stop })
    }

    /// What the thread said since the last call. Never waits.
    pub(crate) fn take(&self) -> Vec<WatchEvent> {
        self.events.try_iter().collect()
    }
}

impl Drop for SourceWatch {
    /// The thread ends after its next look; nothing waits for it.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The state of the thread.
struct Looker {
    game: WatchedGame,
    send: Sender<WatchEvent>,
    stop: Arc<AtomicBool>,
    wake: Option<BuildWaker>,
    sources: Option<Sources>,
    /// When Cargo is asked again, after it could not describe the workspace.
    retry_at: Option<Instant>,
    /// The last look, from which a change is seen.
    last: Option<Snapshot>,
    /// Whether a manifest changed, which is said as a change once Cargo has described the
    /// sources again: a manifest that cannot be read is often being edited.
    missed: bool,
}

impl Looker {
    fn new(
        game: WatchedGame,
        send: Sender<WatchEvent>,
        stop: Arc<AtomicBool>,
        wake: Option<BuildWaker>,
    ) -> Self {
        Self {
            game,
            send,
            stop,
            wake,
            sources: None,
            retry_at: None,
            last: None,
            missed: false,
        }
    }

    /// Looks at the sources until the watch is dropped.
    fn run(mut self) {
        while !self.stop.load(Ordering::Relaxed) {
            if !self.look() {
                return;
            }
            std::thread::sleep(LOOK_INTERVAL);
        }
    }

    /// One look. Returns `false` when nobody listens any more.
    fn look(&mut self) -> bool {
        if self.sources.is_none() && !self.describe() {
            return false;
        }
        let Some(sources) = &self.sources else {
            return true;
        };
        let snapshot = sources.snapshot();
        let Some(last) = self.last.take() else {
            let count = snapshot.len();
            self.last = Some(snapshot);
            let mut heard = self.send.send(WatchEvent::Watching(count)).is_ok();
            if std::mem::take(&mut self.missed) {
                heard &= self.say(WatchEvent::Changed(Instant::now()));
            }
            return heard;
        };
        let changed = changed_files(&last, &snapshot);
        if changed.is_empty() {
            self.last = Some(snapshot);
            return true;
        }
        log::debug!("The sources of the game changed: {changed:?}");
        if changed.iter().any(|path| Sources::is_manifest(path)) {
            // A package may have been added or removed: Cargo is asked again at the next
            // look, which says the change once it has the sources.
            self.sources = None;
            self.missed = true;
            return true;
        }
        self.last = Some(snapshot);
        self.say(WatchEvent::Changed(Instant::now()))
    }

    /// Says `event` and wakes the window to take it up. Returns `false` when nobody listens
    /// any more.
    fn say(&self, event: WatchEvent) -> bool {
        let heard = self.send.send(event).is_ok();
        if let Some(wake) = &self.wake {
            wake();
        }
        heard
    }

    /// Asks Cargo for the sources, unless it failed a short while ago; a failure is said.
    /// Returns `false` when nobody listens any more.
    fn describe(&mut self) -> bool {
        if self.retry_at.is_some_and(|at| Instant::now() < at) {
            return true;
        }
        match describe(&self.game) {
            Ok(sources) => {
                self.sources = Some(sources);
                self.retry_at = None;
                true
            }
            Err(reason) => {
                self.retry_at = Some(Instant::now() + METADATA_RETRY);
                self.say(WatchEvent::Failed(reason))
            }
        }
    }
}

/// The sources of `game`, from `cargo metadata`.
fn describe(game: &WatchedGame) -> Result<Sources, String> {
    let mut command = metadata_command(&game.root, game.manifest.as_deref());
    command.stdin(Stdio::null()).stderr(Stdio::piped());
    let output = command
        .output()
        .map_err(|error| format!("Cargo cannot be started: {error}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        let first = error.lines().find(|line| !line.trim().is_empty());
        return Err(format!(
            "Cargo cannot describe the workspace of the game ({}): {}",
            output.status,
            first.unwrap_or_default().trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    sources_of(&text, &game.package, game.left_out.clone())
}
