//! The part of an import that runs on its own thread (REQ-EDITOR-190): it counts the files
//! of the sources, then copies them into a staging folder outside the content folders, a
//! piece at a time, so that a cancel stops it within a moment. Nothing reaches the folder of
//! the import before every file of a source is copied; a cancelled import leaves nothing.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use super::super::jobs::{io_reason, Outcome, Reporter};

/// The stage while the files of the sources are counted.
pub(in crate::session) const COUNTING: &str = "Counting the files";

/// The stage while the files are copied.
pub(in crate::session) const COPYING: &str = "Copying the files";

/// How much of a file is copied between two checks for a cancel.
const PIECE: usize = 1024 * 1024;

/// A source copied into the staging folder, whole.
#[derive(Debug)]
pub(in crate::session) struct Staged {
    /// What was imported.
    pub(in crate::session) source: PathBuf,
    /// The name it takes in the folder of the import, before a number makes it free.
    pub(in crate::session) name: OsString,
    /// Its copy in the staging folder.
    pub(in crate::session) path: PathBuf,
}

/// A source that could not be copied, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct Failure {
    /// What was to be imported.
    pub(in crate::session) source: PathBuf,
    /// Why it was not, in words.
    pub(in crate::session) reason: String,
}

/// What the thread of an import did.
#[derive(Debug, Default)]
pub(in crate::session) struct StageResult {
    /// The sources copied whole into the staging folder, in the order of the sources.
    pub(in crate::session) staged: Vec<Staged>,
    /// The sources that could not be copied.
    pub(in crate::session) failures: Vec<Failure>,
    /// Whether the import was cancelled; nothing is staged then.
    pub(in crate::session) cancelled: bool,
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
pub(in crate::session) trait Watch {
    /// The import is at `stage`.
    fn stage(&mut self, stage: &'static str);
    /// The file `name` is copied now; an empty name once the files of a source are copied.
    fn file(&mut self, name: String);
    /// How far the copy is: the files done of those planned, and the bytes done of those
    /// planned (REQ-EDITOR-284).
    fn progress(&mut self, files: (usize, usize), bytes: (u64, u64));
    /// Whether to go on; `false` once the import was cancelled.
    fn go_on(&mut self) -> bool;
}

impl Watch for &Reporter<StageResult> {
    fn stage(&mut self, stage: &'static str) {
        Reporter::stage(self, stage);
    }

    fn file(&mut self, name: String) {
        self.detail(name);
    }

    fn progress(&mut self, (done, planned): (usize, usize), bytes: (u64, u64)) {
        self.units(done, planned);
        // Without bytes, the share is that of the files, which the units give.
        if bytes.1 > 0 {
            self.share(bytes.0, bytes.1);
        }
    }

    fn go_on(&mut self) -> bool {
        !self.cancelled()
    }
}

/// What is done of a copy, by files and by bytes (REQ-EDITOR-284). A file is credited once,
/// with the size counted for it, when it is copied or when its source fails; the file in
/// work is credited with what is copied of it, never more than its size.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) struct Tally {
    files: usize,
    planned_files: usize,
    bytes: u64,
    planned_bytes: u64,
}

impl Tally {
    /// Reports the tally, with `copying` bytes of the file in work.
    fn report(&self, copying: u64, watch: &mut impl Watch) {
        let files = (self.files, self.planned_files);
        watch.progress(files, (self.bytes + copying, self.planned_bytes));
    }

    /// Credits a file of `size` counted bytes as done.
    fn credit(&mut self, size: u64) {
        self.files += 1;
        self.bytes += size;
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
    /// The files to copy.
    files: Vec<PlannedFile>,
}

impl Plan {
    /// The one file `source` with the name `name`.
    fn of_file(source: &Path, name: &OsStr) -> Self {
        Self {
            source: source.to_path_buf(),
            name: name.to_os_string(),
            single: true,
            folders: Vec::new(),
            files: vec![PlannedFile::new(source.to_path_buf(), PathBuf::from(name))],
        }
    }
}

/// A file to copy.
struct PlannedFile {
    from: PathBuf,
    /// Where, relative to the copy.
    relative: PathBuf,
    /// Its size when the files were counted.
    size: u64,
}

impl PlannedFile {
    fn new(from: PathBuf, relative: PathBuf) -> Self {
        // A file that cannot be read now fails when it is copied, as a file of its source.
        let size = fs::metadata(&from).map_or(0, |meta| meta.len());
        Self {
            from,
            relative,
            size,
        }
    }
}

/// Copies each of `sources`, meant for `folder`, into a folder of its own in `staging`.
/// When the import is cancelled, `staging` is removed and nothing is staged.
pub(in crate::session) fn stage_all(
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
    copy_plans(plans, staging, result, watch)
}

/// Copies the file `source`, without the files that it names, into `staging`, as
/// [`stage_all`] does.
pub(in crate::session) fn stage_file(
    source: &Path,
    staging: &Path,
    watch: &mut impl Watch,
) -> StageResult {
    let name = source.file_name().unwrap_or_default();
    let plan = Plan::of_file(source, name);
    copy_plans(vec![plan], staging, StageResult::default(), watch)
}

/// Copies the files of `plans` into `staging`, and adds what came of each to `result`.
fn copy_plans(
    plans: Vec<Plan>,
    staging: &Path,
    mut result: StageResult,
    watch: &mut impl Watch,
) -> StageResult {
    let all = plans.iter().flat_map(|plan| &plan.files);
    let mut tally = Tally {
        planned_files: plans.iter().map(|plan| plan.files.len()).sum(),
        planned_bytes: all.map(|file| file.size).sum(),
        ..Tally::default()
    };
    watch.stage(COPYING);
    for (index, plan) in plans.into_iter().enumerate() {
        let root = staging.join(index.to_string());
        match copy_plan(&plan, &root, &mut tally, watch) {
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
pub(in crate::session) fn remove_staging(staging: &Path) {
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
        return Ok(Plan::of_file(source, name));
    }
    // A model with the files it names goes into a folder named after it (ADR-0050).
    plan.name = source.file_stem().unwrap_or(name).to_os_string();
    let from = source.parent().unwrap_or(Path::new(""));
    for file in std::iter::once(source).chain(companions.iter().map(PathBuf::as_path)) {
        let relative = file.strip_prefix(from).unwrap_or(file);
        let file = PlannedFile::new(file.to_path_buf(), relative.to_path_buf());
        plan.files.push(file);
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
            plan.files.push(PlannedFile::new(child, inside));
        }
    }
    Ok(())
}

/// Copies the files of `plan` into `root`, counting them in `tally`. Gives the copy of the
/// source. When the source fails, each of its files not yet credited is credited once, so
/// that the share still reaches the whole (REQ-EDITOR-284).
fn copy_plan(
    plan: &Plan,
    root: &Path,
    tally: &mut Tally,
    watch: &mut impl Watch,
) -> Result<PathBuf, Stop> {
    let mut credited = 0;
    let copied = copy_files(plan, root, (tally, &mut credited), watch);
    if matches!(copied, Err(Stop::Failed(_))) {
        for file in &plan.files[credited..] {
            tally.credit(file.size);
        }
        tally.report(0, watch);
    }
    copied
}

/// Copies the files of `plan` into `root`, crediting each in `tally` and counting them in
/// `credited`.
fn copy_files(
    plan: &Plan,
    root: &Path,
    (tally, credited): (&mut Tally, &mut usize),
    watch: &mut impl Watch,
) -> Result<PathBuf, Stop> {
    let copy = root.join(&plan.name);
    fs::create_dir_all(if plan.single { root } else { &copy })?;
    for folder in &plan.folders {
        fs::create_dir_all(copy.join(folder))?;
    }
    for file in &plan.files {
        let name = file.from.file_name().unwrap_or_default().to_string_lossy();
        watch.file(name.into_owned());
        tally.report(0, watch);
        let to = if plan.single {
            copy.clone()
        } else {
            copy.join(&file.relative)
        };
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        copy_file(&file.from, &to, (*tally, file.size), watch)?;
        tally.credit(file.size);
        *credited += 1;
        tally.report(0, watch);
    }
    watch.file(String::new());
    Ok(copy)
}

/// Copies the file `from` to `to` a piece at a time, and gives it the permissions of `from`.
/// After each piece it reports `tally` with what is copied of the file, up to its counted
/// `size`.
fn copy_file(
    from: &Path,
    to: &Path,
    (tally, size): (Tally, u64),
    watch: &mut impl Watch,
) -> Result<(), Stop> {
    let mut reader = File::open(from)?;
    let mut writer = File::create(to)?;
    let mut piece = vec![0; PIECE];
    let mut copied: u64 = 0;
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
        copied += read as u64;
        tally.report(copied.min(size), watch);
    }
    writer.flush()?;
    fs::set_permissions(to, reader.metadata()?.permissions())?;
    Ok(())
}

#[cfg(test)]
mod tests;
