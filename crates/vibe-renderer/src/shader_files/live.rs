//! The shader files read from the folder of the sources, in a build with debug assertions.
//!
//! The folder is the one that `SHADER_SOURCES` names when the program starts. A thread looks at
//! the size and the time of each file that was read, ten times a second, and reads a file
//! again when they changed. Something that is made from the files is made in an attempt: the
//! files that it reads, and the number of the change of each, are its record, and the GPU's
//! errors while it is made are caught, so that a file that does not compile neither ends the
//! program nor loses the device.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant, SystemTime};

use wgpu::Device;

use super::report::{self, Fallback};
use super::{Record, SHADER_SOURCES};

/// How often the thread looks at the files.
pub(super) const LOOK_INTERVAL: Duration = Duration::from_millis(100);

/// How long a file that changed must stay as it is before it is read.
const SETTLE: Duration = Duration::from_millis(20);

/// The size and the time of the last change of a file; `None` when it cannot be read.
type Look = Option<(u64, SystemTime)>;

/// A file of the folder that was read.
struct File {
    /// Its text; `None` when it cannot be read, and the copy in the program is used.
    text: Option<Arc<str>>,
    look: Look,
    /// The number of its last change; 0 for the text that was read first.
    change: u64,
}

/// The folder of the shaders, with the files that were read from it.
pub(crate) struct Folder {
    path: PathBuf,
    files: Mutex<HashMap<&'static str, File>>,
    /// How many changes of files were seen.
    changes: AtomicU64,
    /// When the file of the newest change was saved.
    saved: Mutex<Option<SystemTime>>,
}

impl Folder {
    pub(super) fn new(path: PathBuf) -> Self {
        Self {
            path,
            files: Mutex::new(HashMap::new()),
            changes: AtomicU64::new(0),
            saved: Mutex::new(None),
        }
    }

    /// The folder.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The text of the file `path` and the number of its change. The first call reads it.
    pub(super) fn file(&self, path: &'static str) -> (Option<Arc<str>>, u64) {
        let mut files = self.files.lock().expect("shader files lock poisoned");
        let file = files.entry(path).or_insert_with(|| {
            let full = self.path.join(path);
            let text = fs::read_to_string(&full).map(Arc::from);
            if let Err(error) = &text {
                log::error!(
                    "Cannot read the shader {}: {error}. The copy in the program is used",
                    full.display()
                );
            }
            File {
                text: text.ok(),
                look: look_at(&full),
                change: 0,
            }
        });
        (file.text.clone(), file.change)
    }

    /// The number of the last change of the file `path`.
    fn change_of(&self, path: &str) -> u64 {
        let files = self.files.lock().expect("shader files lock poisoned");
        files.get(path).map_or(0, |file| file.change)
    }

    /// How many changes of files were seen.
    pub(super) fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }

    /// When the file of the newest change was saved.
    pub(super) fn saved(&self) -> Option<SystemTime> {
        *self.saved.lock().expect("shader files lock poisoned")
    }

    /// Looks at the files that were read, and reads again those whose size or time changed
    /// and then stayed for a moment ([`SETTLE`]): a file that an editor is writing may be
    /// empty or cut short. Returns those whose text changed. A file that cannot be read keeps
    /// its text: an editor may be replacing it.
    pub(super) fn look(&self) -> Vec<&'static str> {
        let known: Vec<(&'static str, Look)> = {
            let files = self.files.lock().expect("shader files lock poisoned");
            files
                .iter()
                .map(|(path, file)| (*path, file.look))
                .collect()
        };
        let look = |path: &str| look_at(&self.path.join(path));
        let moved: Vec<(&'static str, Look)> = known
            .into_iter()
            .filter_map(|(path, before)| Some((path, look(path))).filter(|(_, now)| *now != before))
            .collect();
        if moved.is_empty() {
            return Vec::new();
        }
        std::thread::sleep(SETTLE);
        moved
            .into_iter()
            .filter(|(path, now)| look(path) == *now)
            .filter_map(|(path, now)| self.read_again(path, now))
            .collect()
    }

    /// Reads the file `path` again, which looks as `now`. Returns it when its text changed.
    fn read_again(&self, path: &'static str, now: Look) -> Option<&'static str> {
        let text = fs::read_to_string(self.path.join(path))
            .ok()
            .map(Arc::<str>::from);
        let mut files = self.files.lock().expect("shader files lock poisoned");
        let file = files.get_mut(path)?;
        file.look = now;
        if text.is_none() || text == file.text {
            return None;
        }
        file.text = text;
        file.change = self.changes.load(Ordering::Acquire) + 1;
        self.changes.store(file.change, Ordering::Release);
        *self.saved.lock().expect("shader files lock poisoned") = now.map(|(_, time)| time);
        Some(path)
    }
}

/// The size and the time of the last change of the file at `path`.
fn look_at(path: &Path) -> Look {
    let meta = fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// The folder that the variable names, if it is one. The first call starts the look.
pub(super) fn folder() -> Option<&'static Folder> {
    static FOLDER: OnceLock<Option<Folder>> = OnceLock::new();
    static LOOK: Once = Once::new();
    let folder = FOLDER.get_or_init(from_environment).as_ref()?;
    LOOK.call_once(|| start_look(folder));
    Some(folder)
}

fn from_environment() -> Option<Folder> {
    let path = PathBuf::from(std::env::var_os(SHADER_SOURCES)?);
    if !path.is_dir() {
        log::error!(
            "{SHADER_SOURCES} names {}, which is not a folder: the shaders in the program are \
             used",
            path.display()
        );
        return None;
    }
    log::info!(
        "The shaders are read from {}, and their passes are made again when a file changes",
        path.display()
    );
    Some(Folder::new(path))
}

fn start_look(folder: &'static Folder) {
    let look = move || loop {
        std::thread::sleep(LOOK_INTERVAL);
        for path in folder.look() {
            log::info!("The shader {path} changed");
        }
    };
    let started = std::thread::Builder::new()
        .name("look at shader files".to_owned())
        .spawn(look);
    if let Err(error) = started {
        log::error!("Cannot look at the shader files: {error}. A change is not seen");
    }
}

/// The files that something was made from, with the change of each, and the number of
/// changes that it saw.
#[derive(Debug, Default)]
pub(crate) struct Read {
    files: BTreeMap<&'static str, u64>,
    seen: u64,
}

impl Read {
    /// Whether a file changed since it was read.
    pub(super) fn outdated(&mut self, folder: &Folder) -> bool {
        let changes = folder.changes();
        if changes == self.seen {
            return false;
        }
        let outdated = self
            .files
            .iter()
            .any(|(path, change)| folder.change_of(path) != *change);
        if !outdated {
            self.seen = changes;
        }
        outdated
    }
}

/// What one attempt to make something read and made.
#[derive(Default)]
pub(super) struct Attempt {
    /// Each file that was read, with the number of its change and its text.
    pub(super) read: BTreeMap<&'static str, (u64, Arc<str>)>,
    /// The whole text of each shader module that was made, after its label.
    pub(super) modules: Vec<(String, String)>,
    /// Whether the copies in the program are read, after the files did not compile.
    embedded: bool,
    /// The number of changes when the attempt began.
    seen: u64,
}

impl Attempt {
    fn record(&self) -> Read {
        Read {
            files: self.read.iter().map(|(path, (c, _))| (*path, *c)).collect(),
            seen: self.seen,
        }
    }
}

thread_local! {
    /// The attempts of this thread, the innermost last.
    static ATTEMPTS: RefCell<Vec<Attempt>> = const { RefCell::new(Vec::new()) };
}

/// The text of `path` for the attempt of this thread. Outside of an attempt, and in an
/// attempt with the copies of the program, it is `embedded`.
pub(super) fn text(path: &'static str, embedded: &'static str) -> Cow<'static, str> {
    let Some(folder) = folder() else {
        return Cow::Borrowed(embedded);
    };
    ATTEMPTS.with_borrow_mut(|attempts| {
        let Some(attempt) = attempts.last_mut() else {
            log::debug!("The shader {path} is read outside of a pass: the copy in the program");
            return Cow::Borrowed(embedded);
        };
        let (text, change) = folder.file(path);
        let text = match text {
            Some(text) if !attempt.embedded => text,
            _ => Arc::from(embedded),
        };
        attempt.read.insert(path, (change, Arc::clone(&text)));
        Cow::Owned(text.to_string())
    })
}

/// Notes a shader module that the attempt of this thread made.
pub(super) fn note_module(label: &str, source: &str) {
    if folder().is_none() {
        return;
    }
    ATTEMPTS.with_borrow_mut(|attempts| {
        if let Some(attempt) = attempts.last_mut() {
            attempt.modules.push((label.to_owned(), source.to_owned()));
        }
    });
}

/// Makes `make` in an attempt: with the files of the folder, or with the copies of the
/// program when `embedded`. Returns the first error of the GPU while it was made.
fn try_make<T>(
    device: &Device,
    folder: &Folder,
    embedded: bool,
    make: &impl Fn() -> T,
) -> (T, Attempt, Option<wgpu::Error>) {
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let seen = folder.changes();
    ATTEMPTS.with_borrow_mut(|attempts| {
        attempts.push(Attempt {
            embedded,
            seen,
            ..Attempt::default()
        });
    });
    let value = make();
    let attempt = ATTEMPTS.with_borrow_mut(Vec::pop).unwrap_or_default();
    let internal = now(internal.pop());
    let validation = now(validation.pop());
    (value, attempt, validation.or(internal))
}

/// The result of a future that is ready, as the errors of the device are on native backends.
fn now<F: Future<Output = Option<wgpu::Error>>>(future: F) -> Option<wgpu::Error> {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(error) => error,
        Poll::Pending => None,
    }
}

/// See [`super::made`].
pub(super) fn made<T>(device: &Device, what: &str, make: impl Fn() -> T) -> (T, Record) {
    let Some(folder) = folder() else {
        return (make(), Record::default());
    };
    let (value, attempt, error) = try_make(device, folder, false, &make);
    let record = Record {
        read: attempt.record(),
    };
    let Some(error) = error else {
        return (value, record);
    };
    report::failed(folder, what, &error, &attempt, Fallback::Program);
    drop(value);
    let (value, _, error) = try_make(device, folder, true, &make);
    if let Some(error) = error {
        log::error!("The pass '{what}' cannot be made from the shaders in the program: {error}");
    }
    (value, record)
}

/// See [`super::remade`].
pub(super) fn remade<T>(
    device: &Device,
    what: &str,
    record: &mut Record,
    make: impl Fn() -> T,
) -> Option<T> {
    let folder = folder()?;
    if !record.read.outdated(folder) {
        return None;
    }
    let start = Instant::now();
    let (value, attempt, error) = try_make(device, folder, false, &make);
    record.read = attempt.record();
    if let Some(error) = error {
        report::failed(folder, what, &error, &attempt, Fallback::Kept);
        return None;
    }
    report::made_again(what, start.elapsed(), folder.saved());
    Some(value)
}
