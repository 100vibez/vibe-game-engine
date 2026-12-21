//! The tests of the staging of an import: the copy (REQ-EDITOR-190) and its share by bytes
//! (REQ-EDITOR-284).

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

    fn file(&mut self, _name: String) {}

    fn progress(&mut self, (done, _): (usize, usize), _bytes: (u64, u64)) {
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

// --- REQ-EDITOR-284: the share of an import follows the bytes ------------------------------

/// What a recording watch was told, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Told {
    files: (usize, usize),
    bytes: (u64, u64),
}

/// A watch that records every report, and runs `on_copying` when the copy starts (after
/// the files were counted), `on_file` before each file and `on_piece` after each report.
#[derive(Default)]
struct Recording {
    told: Vec<Told>,
    files: Vec<String>,
    on_copying: Option<Box<dyn FnMut()>>,
    on_file: Option<Box<dyn FnMut(&str, usize)>>,
    on_report: Option<Box<dyn FnMut(&[String], Told)>>,
}

impl Watch for Recording {
    fn stage(&mut self, stage: &'static str) {
        if stage == COPYING {
            if let Some(copying) = self.on_copying.as_mut() {
                copying();
            }
        }
    }

    fn file(&mut self, name: String) {
        if name.is_empty() {
            return;
        }
        if let Some(on_file) = self.on_file.as_mut() {
            on_file(&name, self.files.len());
        }
        self.files.push(name);
    }

    fn progress(&mut self, files: (usize, usize), bytes: (u64, u64)) {
        let told = Told { files, bytes };
        self.told.push(told);
        if let Some(on_report) = self.on_report.as_mut() {
            on_report(&self.files, told);
        }
    }

    fn go_on(&mut self) -> bool {
        true
    }
}

impl Recording {
    /// The shares told, by bytes or, without bytes, by files.
    fn shares(&self) -> Vec<f64> {
        let share = |told: &Told| {
            if told.bytes.1 > 0 {
                told.bytes.0 as f64 / told.bytes.1 as f64
            } else {
                told.files.0 as f64 / told.files.1 as f64
            }
        };
        self.told.iter().map(share).collect()
    }

    /// Checks that the share never goes down, never passes the whole, and ends whole.
    fn assert_rises_to_the_whole(&self) {
        let shares = self.shares();
        for pair in shares.windows(2) {
            assert!(pair[1] >= pair[0], "it went down: {shares:?}");
        }
        assert!(shares.iter().all(|&share| share <= 1.0), "{shares:?}");
        assert_eq!(shares.last().copied(), Some(1.0), "{shares:?}");
        let last = self.told.last().expect("told");
        assert_eq!(last.files.0, last.files.1, "every file counted once");
    }
}

const KIB: usize = 1024;

/// Files of `sizes` bytes in `dir/downloads`, each a source of its own, in that order.
fn files(dir: &Path, sizes: &[usize]) -> Vec<PathBuf> {
    let downloads = dir.join("downloads");
    fs::create_dir_all(&downloads).expect("folder");
    let names = ["rocks_4k.png", "a.png", "b.png", "c.png"];
    sizes
        .iter()
        .zip(names)
        .map(|(&size, name)| {
            let file = downloads.join(name);
            fs::write(&file, vec![7; size]).expect("file");
            file
        })
        .collect()
}

fn folder(dir: &Path) -> PathBuf {
    let folder = dir.join("Content/Textures");
    fs::create_dir_all(&folder).expect("folder");
    folder
}

#[test]
fn req_editor_284_the_share_follows_the_bytes_and_the_units_the_files() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let sources = files(dir.path(), &[7 * PIECE / 2, KIB, KIB, KIB]);
    let mut watch = Recording::default();
    let result = stage_all(
        &sources,
        &folder(dir.path()),
        &dir.path().join("s"),
        &mut watch,
    );
    assert_eq!(result.staged.len(), 4);
    let planned = (7 * PIECE / 2 + 3 * KIB) as u64;
    assert!(watch.told.iter().all(|told| told.bytes.1 == planned));
    for pair in watch.told.windows(2) {
        let step = pair[1].bytes.0 - pair[0].bytes.0;
        assert!(step <= PIECE as u64, "a step of {step} bytes");
    }
    let while_large = watch.told.iter().filter(|told| told.files.0 == 0);
    let shown = while_large.filter(|told| told.bytes.0 > 0).count();
    assert!(
        shown >= 3,
        "0 / 4 with a share while the large file is copied"
    );
    assert!(watch.told.iter().all(|told| told.files.1 == 4));
    assert_eq!(watch.files[0], "rocks_4k.png");
    watch.assert_rises_to_the_whole();
}

#[test]
fn req_editor_284_empty_files_end_whole_by_files() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let sources = files(dir.path(), &[0, 0, 0]);
    let mut watch = Recording::default();
    stage_all(
        &sources,
        &folder(dir.path()),
        &dir.path().join("s"),
        &mut watch,
    );
    assert!(watch.told.iter().all(|told| told.bytes == (0, 0)));
    watch.assert_rises_to_the_whole();
}

#[test]
fn req_editor_284_a_file_grown_or_shrunk_after_the_count_is_credited_its_count() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let sources = files(dir.path(), &[PIECE, PIECE, KIB]);
    let (grown, shrunk) = (sources[0].clone(), sources[1].clone());
    let mut watch = Recording {
        on_copying: Some(Box::new(move || {
            fs::write(&grown, vec![1; 3 * PIECE]).expect("grown");
            fs::write(&shrunk, vec![1; KIB]).expect("shrunk");
        })),
        ..Recording::default()
    };
    stage_all(
        &sources,
        &folder(dir.path()),
        &dir.path().join("s"),
        &mut watch,
    );
    let planned = (2 * PIECE + KIB) as u64;
    assert!(watch.told.iter().all(|told| told.bytes.0 <= planned));
    // The grown file is credited no more than its count, and the shrunk one only what it
    // copied until its end: neither makes up for the other.
    let mut before_last = watch.told.iter().filter(|told| told.files.0 < 2);
    assert!(before_last.all(|told| told.bytes.0 <= (PIECE + KIB) as u64));
    let whole = watch.told.iter().position(|told| told.bytes.0 == planned);
    let whole = whole.expect("the whole is reached");
    assert_eq!(
        watch.told[whole].files.0, 2,
        "only while the last file is copied"
    );
    watch.assert_rises_to_the_whole();
}

/// A folder `Rocks` of files of `sizes` bytes, `rock_0.png` and on.
fn rocks(dir: &Path, sizes: &[usize]) -> PathBuf {
    let source = dir.join("downloads/Rocks");
    fs::create_dir_all(&source).expect("folder");
    for (index, &size) in sizes.iter().enumerate() {
        fs::write(source.join(format!("rock_{index}.png")), vec![7; size]).expect("file");
    }
    source
}

#[test]
fn req_editor_284_a_source_that_fails_halfway_is_credited_once() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    // Files of one size, so that the second is the same whatever order the folder gives.
    let size = 3 * PIECE / 2;
    let source = rocks(dir.path(), &[size, size, size]);
    let staging = dir.path().join("s");
    let copies = staging.join("0/Rocks");
    let mut watch = Recording {
        // After the first piece of the second file, its copy goes: the copy then fails.
        on_report: Some(Box::new(move |files, told| {
            if files.len() == 2 && told.files.0 == 1 && told.bytes.0 > size as u64 {
                let _ = fs::remove_file(copies.join(&files[1]));
            }
        })),
        ..Recording::default()
    };
    let result = stage_all(&[source], &folder(dir.path()), &staging, &mut watch);
    assert_eq!(result.failures.len(), 1, "the source failed");
    let planned = 3 * size as u64;
    assert!(watch.told.iter().all(|told| told.bytes.0 <= planned));
    assert!(watch
        .told
        .iter()
        .any(|told| told.bytes.0 > size as u64 && told.files.0 == 1));
    watch.assert_rises_to_the_whole();
}

#[test]
fn req_editor_284_empty_files_of_a_source_whose_first_fails_count_once() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let source = rocks(dir.path(), &[0, 0, 0]);
    let inside = source.clone();
    let mut watch = Recording {
        // The first file goes before it is opened.
        on_file: Some(Box::new(move |name, index| {
            if index == 0 {
                fs::remove_file(inside.join(name)).expect("removed");
            }
        })),
        ..Recording::default()
    };
    let result = stage_all(
        &[source],
        &folder(dir.path()),
        &dir.path().join("s"),
        &mut watch,
    );
    assert_eq!(result.failures.len(), 1);
    assert!(watch.told.iter().all(|told| told.files.0 <= 3));
    watch.assert_rises_to_the_whole();
}

#[test]
fn req_editor_284_a_source_without_a_staging_folder_is_credited_whole() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let sources = files(dir.path(), &[PIECE, KIB]);
    // A file where the staging folder would be: no folder of a source can be made in it.
    let staging = dir.path().join("s");
    fs::write(&staging, "in the way").expect("file");
    let mut watch = Recording::default();
    let result = stage_all(&sources, &folder(dir.path()), &staging, &mut watch);
    assert_eq!(result.failures.len(), 2);
    assert!(watch.files.is_empty(), "no file was started");
    watch.assert_rises_to_the_whole();
}

#[test]
fn req_editor_284_the_share_of_more_than_4_gib_is_right() {
    const GIB: u64 = 1 << 30;
    let mut tally = Tally {
        planned_files: 2,
        planned_bytes: 6 * GIB,
        ..Tally::default()
    };
    tally.credit(5 * GIB);
    let mut watch = Recording::default();
    tally.report(GIB / 2, &mut watch);
    assert_eq!(watch.told[0].bytes, (5 * GIB + GIB / 2, 6 * GIB));
    let share = crate::session::Share {
        done: 5 * GIB + GIB / 2,
        planned: 6 * GIB,
    };
    assert!((share.fraction() - 11.0 / 12.0).abs() < 1e-6);
}
