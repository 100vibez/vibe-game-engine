//! The part of an import that runs on its own thread (REQ-EDITOR-190): it counts the files
//! of the sources, then copies them into a staging folder outside the content folders, a
//! piece at a time, so that a cancel stops it within a moment. Nothing reaches the folder of
//! the import before every file of a source is copied; a cancelled import leaves nothing.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use super::super::jobs::{io_reason, Outcome, Reporter};

/// The stage while the files of the sources are counted.
pub(super) const COUNTING: &str = "Counting the files";

/// The stage while the files are copied.
pub(super) const COPYING: &str = "Copying the files";

/// How much of a file is copied between two checks for a cancel.
const PIECE: usize = 1024 * 1024;

/// A source copied into the staging folder, whole.
#[derive(Debug)]
pub(super) struct Staged {
    /// What was imported.
    pub(super) source: PathBuf,
    /// The name it takes in the folder of the import, before a number makes it free.
    pub(super) name: OsString,
    /// Its copy in the staging folder.
    pub(super) path: PathBuf,
}

/// A source that could not be copied, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Failure {
    /// What was to be imported.
    pub(super) source: PathBuf,
    /// Why it was not, in words.
    pub(super) reason: String,
}

/// What the thread of an import did.
#[derive(Debug, Default)]
pub(super) struct StageResult {
    /// The sources copied whole into the staging folder, in the order of the sources.
    pub(super) staged: Vec<Staged>,
    /// The sources that could not be copied.
    pub(super) failures: Vec<Failure>,
    /// Whether the import was cancelled; nothing is staged then.
    pub(super) cancelled: bool,
}

impl Outcome for StageResult {
    fn stopped() -> Self {
        Self {
            cancelled: true,
            ..Self::default()
        }
    }
}

/// What the copying reports, and whether it goes on.
pub(super) trait Watch {
    /// The import is at `stage`.
    fn stage(&mut self, stage: &'static str);
    /// The file `name` is copied now, after `done` of `planned` files.
    fn file(&mut self, name: String, done: usize, planned: usize);
    /// Whether to go on; `false` once the import was cancelled.
    fn go_on(&mut self) -> bool;
}

impl Watch for &Reporter<StageResult> {
    fn stage(&mut self, stage: &'static str) {
        Reporter::stage(self, stage);
    }

    fn file(&mut self, name: String, done: usize, planned: usize) {
        self.detail(name);
        self.units(done, planned);
    }

    fn go_on(&mut self) -> bool {
        !self.cancelled()
    }
}

/// How a copy ended other than well.
enum Stop {
    /// It was cancelled.
    Cancelled,
    /// A file could not be read or written.
    Failed(io::Error),
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

/// The files of one source.
struct Plan {
    source: PathBuf,
    /// The name it takes in the folder of the import.
    name: OsString,
    /// Whether the source is one file, copied as it is.
    single: bool,
    /// The folders to make, relative to the copy.
    folders: Vec<PathBuf>,
    /// The files to copy, and where, relative to the copy.
    files: Vec<(PathBuf, PathBuf)>,
}

/// Copies each of `sources`, meant for `folder`, into a folder of its own in `staging`.
/// When the import is cancelled, `staging` is removed and nothing is staged.
pub(super) fn stage_all(
    sources: &[PathBuf],
    folder: &Path,
    staging: &Path,
    watch: &mut impl Watch,
) -> StageResult {
    let mut result = StageResult::default();
    watch.stage(COUNTING);
    let mut plans = Vec::new();
    for source in sources {
        if !watch.go_on() {
            return cancelled(staging);
        }
        match plan(source, folder) {
            Ok(plan) => plans.push(plan),
            Err(error) => result.failures.push(failure(source, &error)),
        }
    }
    let planned = plans.iter().map(|plan| plan.files.len()).sum();
    watch.stage(COPYING);
    let mut done = 0;
    for (index, plan) in plans.into_iter().enumerate() {
        let root = staging.join(index.to_string());
        match copy_plan(&plan, &root, (&mut done, planned), watch) {
            Ok(path) => result.staged.push(Staged {
                source: plan.source,
                name: plan.name,
                path,
            }),
            Err(Stop::Cancelled) => return cancelled(staging),
            Err(Stop::Failed(error)) => {
                // What was copied of the source is left out with it.
                let _ = fs::remove_dir_all(&root);
                result.failures.push(failure(&plan.source, &error));
            }
        }
    }
    result
}

fn cancelled(staging: &Path) -> StageResult {
    remove_staging(staging);
    StageResult::stopped()
}

/// Removes the staging folder and what is in it.
pub(super) fn remove_staging(staging: &Path) {
    match fs::remove_dir_all(staging) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            log::warn!("Cannot remove {}: {error}", staging.display());
        }
        _ => {}
    }
}

fn failure(source: &Path, error: &io::Error) -> Failure {
    Failure {
        source: source.to_path_buf(),
        reason: io_reason(error),
    }
}

/// The files to copy for `source`, meant for `folder`.
fn plan(source: &Path, folder: &Path) -> io::Result<Plan> {
    let name = source
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it has no name"))?;
    if folder.starts_with(source) {
        let reason = "a folder cannot be copied into itself";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, reason));
    }
    let mut plan = Plan {
        source: source.to_path_buf(),
        name: name.to_os_string(),
        single: false,
        folders: Vec::new(),
        files: Vec::new(),
    };
    if fs::metadata(source)?.is_dir() {
        walk(source, Path::new(""), &mut plan)?;
        return Ok(plan);
    }
    let companions = if super::is_gltf(source) {
        crate::gltf_uris::companions(source)
    } else {
        Vec::new()
    };
    let companions: Vec<PathBuf> = companions.into_iter().filter(|c| c.is_file()).collect();
    if companions.is_empty() {
        plan.single = true;
        plan.files.push((source.to_path_buf(), PathBuf::from(name)));
        return Ok(plan);
    }
    // A model with the files it names goes into a folder named after it (ADR-0050).
    plan.name = source.file_stem().unwrap_or(name).to_os_string();
    let from = source.parent().unwrap_or(Path::new(""));
    for file in std::iter::once(source).chain(companions.iter().map(PathBuf::as_path)) {
        let relative = file.strip_prefix(from).unwrap_or(file);
        plan.files
            .push((file.to_path_buf(), relative.to_path_buf()));
    }
    Ok(plan)
}

/// Adds the folders and files inside `folder`, at `relative` in the copy, to `plan`.
fn walk(folder: &Path, relative: &Path, plan: &mut Plan) -> io::Result<()> {
    plan.folders.push(relative.to_path_buf());
    for child in fs::read_dir(folder)? {
        let child = child?.path();
        let Some(name) = child.file_name() else {
            continue;
        };
        let inside = relative.join(name);
        if child.is_dir() {
            walk(&child, &inside, plan)?;
        } else {
            plan.files.push((child, inside));
        }
    }
    Ok(())
}

/// Copies the files of `plan` into `root`, counting them in `done` of `planned`. Gives the
/// copy of the source.
fn copy_plan(
    plan: &Plan,
    root: &Path,
    (done, planned): (&mut usize, usize),
    watch: &mut impl Watch,
) -> Result<PathBuf, Stop> {
    let copy = root.join(&plan.name);
    fs::create_dir_all(if plan.single { root } else { &copy })?;
    for folder in &plan.folders {
        fs::create_dir_all(copy.join(folder))?;
    }
    for (from, relative) in &plan.files {
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        watch.file(name.into_owned(), *done, planned);
        let to = if plan.single {
            copy.clone()
        } else {
            copy.join(relative)
        };
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        copy_file(from, &to, watch)?;
        *done += 1;
    }
    watch.file(String::new(), *done, planned);
    Ok(copy)
}

/// Copies the file `from` to `to` a piece at a time, and gives it the permissions of `from`.
fn copy_file(from: &Path, to: &Path, watch: &mut impl Watch) -> Result<(), Stop> {
    let mut reader = File::open(from)?;
    let mut writer = File::create(to)?;
    let mut piece = vec![0; PIECE];
    loop {
        if !watch.go_on() {
            return Err(Stop::Cancelled);
        }
        let read = match reader.read(&mut piece) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        writer.write_all(&piece[..read])?;
    }
    writer.flush()?;
    fs::set_permissions(to, reader.metadata()?.permissions())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Watches a copy, and cancels it once `stop_after` files are done.
    struct Counting {
        stop_after: usize,
        done: usize,
        stages: Vec<&'static str>,
    }

    impl Watch for Counting {
        fn stage(&mut self, stage: &'static str) {
            self.stages.push(stage);
        }

        fn file(&mut self, _name: String, done: usize, _planned: usize) {
            self.done = done;
        }

        fn go_on(&mut self) -> bool {
            self.done < self.stop_after
        }
    }

    fn watch(stop_after: usize) -> Counting {
        Counting {
            stop_after,
            done: 0,
            stages: Vec::new(),
        }
    }

    /// A folder of `count` files to import, beside a folder to import into.
    fn sources(dir: &Path, count: usize) -> (PathBuf, PathBuf) {
        let source = dir.join("downloads/Rocks");
        fs::create_dir_all(source.join("Detail")).expect("folder");
        for index in 0..count {
            let file = source.join(format!("Detail/rock_{index}.png"));
            fs::write(file, vec![7; 3 * PIECE / 2]).expect("file");
        }
        let folder = dir.join("Content/Textures");
        fs::create_dir_all(&folder).expect("folder");
        (source, folder)
    }

    #[test]
    fn req_editor_190_a_source_is_staged_whole() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let (source, folder) = sources(dir.path(), 3);
        let staging = dir.path().join("staging");
        let mut watch = watch(usize::MAX);
        let result = stage_all(&[source], &folder, &staging, &mut watch);
        assert_eq!(watch.stages, [COUNTING, COPYING]);
        assert!(result.failures.is_empty() && !result.cancelled);
        let copy = &result.staged[0].path;
        assert_eq!(result.staged[0].name, "Rocks");
        let file = fs::read(copy.join("Detail/rock_2.png")).expect("copied");
        assert_eq!(file.len(), 3 * PIECE / 2, "the whole file, in pieces");
        assert_eq!(fs::read_dir(&folder).expect("folder").count(), 0);
    }

    #[test]
    fn req_editor_190_an_import_cancelled_halfway_leaves_no_files() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let (source, folder) = sources(dir.path(), 4);
        let staging = dir.path().join("staging");
        let result = stage_all(&[source], &folder, &staging, &mut watch(2));
        assert!(result.cancelled && result.staged.is_empty());
        assert!(!staging.exists(), "the copies so far are removed");
        assert_eq!(fs::read_dir(&folder).expect("folder").count(), 0);
    }

    #[test]
    fn req_editor_190_a_source_that_fails_leaves_the_others() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let (source, folder) = sources(dir.path(), 1);
        let missing = dir.path().join("downloads/missing.png");
        let staging = dir.path().join("staging");
        let into_itself = folder.clone();
        let all = [missing.clone(), into_itself, source];
        let result = stage_all(&all, &folder, &staging, &mut watch(usize::MAX));
        let failed: Vec<&Path> = result.failures.iter().map(|f| f.source.as_path()).collect();
        assert_eq!(failed, [missing.as_path(), folder.as_path()]);
        assert_eq!(result.staged.len(), 1);
    }
}
