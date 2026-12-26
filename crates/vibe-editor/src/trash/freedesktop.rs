//! The trash of Linux and other systems, as version 1.0 of the trash specification of
//! freedesktop.org has it: a folder with the files in `files` and, in `info`, where each was and
//! when it went. A file goes to the trash of the home folder when that is on the same disk, and
//! else to a trash at the top of its own disk. No file is copied from one disk to another.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::Trashed;

/// How many names are tried for one file.
const NAMES: u32 = 10_000;
/// The bit of a folder in which each person can remove their own files only.
const STICKY: u32 = 0o1000;

/// The trash of the home folder: `Trash` in `$XDG_DATA_HOME`, which is `~/.local/share` when
/// it is not set.
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn home_trash() -> Option<PathBuf> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let data = folder("XDG_DATA_HOME").filter(|data| data.is_absolute());
    let data = data.or_else(|| Some(folder("HOME")?.join(".local/share")))?;
    Some(data.join("Trash"))
}

/// Moves `file` to the trash. `home` is the trash of the home folder, and `now` the local time.
pub(super) fn put(file: &Path, home: Option<&Path>, now: &str) -> io::Result<Trashed> {
    let unusable = || io::Error::new(io::ErrorKind::InvalidInput, "Its path cannot be used");
    let name = file.file_name().ok_or_else(unusable)?;
    // A link goes itself, and not what it leads to.
    let folder = fs::canonicalize(file.parent().ok_or_else(unusable)?)?;
    let real = folder.join(name);
    let owner = fs::symlink_metadata(&real)?;
    let disk = fs::metadata(&folder)?.dev();
    let home = home.filter(|home| disk_of(home) == Some(disk));
    let (trash, path) = if let Some(home) = home {
        (home.to_owned(), real.clone())
    } else {
        let top = top_of(&folder, disk);
        let path = real.strip_prefix(top).unwrap_or(&real).to_owned();
        (trash_at(top, user(&owner, home_owner())), path)
    };
    let (files, records) = (trash.join("files"), trash.join("info"));
    for folder in [&files, &records] {
        let mut builder = DirBuilder::new();
        builder.recursive(true).mode(0o700).create(folder)?;
    }
    let text = format!(
        "[Trash Info]\nPath={}\nDeletionDate={now}\n",
        escaped(&path)
    );
    let (is, record) = reserve(&files, &records, name.as_bytes(), &text)?;
    if let Err(error) = fs::rename(&real, &is) {
        let _ = fs::remove_file(&record);
        return Err(error);
    }
    Ok(Trashed {
        was: file.to_owned(),
        is,
        record: Some(record),
    })
}

/// The number of the person who runs the editor: the owner of their home folder, or of the file
/// when that is not known.
fn user(file: &fs::Metadata, home: Option<u32>) -> u32 {
    home.unwrap_or_else(|| file.uid())
}

fn home_owner() -> Option<u32> {
    let home = std::env::var_os("HOME")?;
    fs::metadata(home).ok().map(|home| home.uid())
}

/// The disk of `folder`, or of the nearest folder above it that exists.
fn disk_of(folder: &Path) -> Option<u64> {
    let mut found = folder
        .ancestors()
        .filter_map(|above| fs::metadata(above).ok());
    found.next().map(|above| above.dev())
}

/// The highest folder above `folder` that is on the disk `disk`.
fn top_of(folder: &Path, disk: u64) -> &Path {
    let is_there = |above: &&Path| fs::metadata(above).is_ok_and(|above| above.dev() == disk);
    folder
        .ancestors()
        .take_while(is_there)
        .last()
        .unwrap_or(folder)
}

/// The trash at the top of a disk: a folder of the person in `.Trash`, if the administrator
/// made one that is safe to use, and else `.Trash-` with the number of the person.
fn trash_at(top: &Path, user: u32) -> PathBuf {
    let shared = top.join(".Trash");
    let is_safe = fs::symlink_metadata(&shared)
        .is_ok_and(|shared| shared.is_dir() && shared.permissions().mode() & STICKY != 0);
    if is_safe {
        shared.join(user.to_string())
    } else {
        top.join(format!(".Trash-{user}"))
    }
}

/// Writes the record of a file under the first name that is free, and gives the paths of the
/// file and of the record in the trash. The record comes first and is never written over, so two
/// programs do not take one name.
fn reserve(
    files: &Path,
    records: &Path,
    name: &[u8],
    text: &str,
) -> io::Result<(PathBuf, PathBuf)> {
    for number in 1..=NAMES {
        let mut name = name.to_vec();
        if number > 1 {
            name.extend(format!(".{number}").bytes());
        }
        let is = files.join(std::ffi::OsStr::from_bytes(&name));
        name.extend(b".trashinfo");
        let record = records.join(std::ffi::OsStr::from_bytes(&name));
        let mut options = OpenOptions::new();
        let made = options
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&record);
        let mut made = match made {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            made => made?,
        };
        let is_free = is.symlink_metadata().is_err();
        let written = made.write_all(text.as_bytes());
        if is_free && written.is_ok() {
            return Ok((is, record));
        }
        let _ = fs::remove_file(&record);
        written?;
    }
    let reason = "The trash has too many files with this name";
    Err(io::Error::new(io::ErrorKind::AlreadyExists, reason))
}

/// The path as the specification writes it: every byte that has a meaning in a URL as `%` and
/// two digits, but for the `/`.
fn escaped(path: &Path) -> String {
    let mut text = String::new();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(byte) {
            text.push(char::from(*byte));
        } else {
            text.push_str(&format!("%{byte:02X}"));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::Trash;
    use super::*;

    const NOW: &str = "2026-12-26T21:30:00";

    /// The trash of a home folder in a test.
    struct InHome(PathBuf);

    impl Trash for InHome {
        fn put(&self, file: &Path) -> io::Result<Trashed> {
            super::put(file, Some(&self.0), NOW)
        }
    }

    #[test]
    fn req_editor_302_the_trash_of_linux_has_the_file_and_where_it_was() {
        let dir = tempfile::TempDir::new().expect("a folder");
        let real = fs::canonicalize(dir.path()).expect("the folder");
        let trash = InHome(dir.path().join("data/Trash"));
        let file = dir.path().join("rock ä%.png");
        let mut all = Vec::new();
        for text in ["one", "two"] {
            fs::write(&file, text).expect("a file");
            let trashed = trash.put(&file).expect("in the trash");
            assert!(!file.exists());
            assert_eq!(fs::read_to_string(&trashed.is).expect("the file"), text);
            all.push(trashed);
        }
        let names: Vec<_> = all.iter().map(|one| one.is.clone()).collect();
        let files = trash.0.join("files");
        assert_eq!(
            names,
            [files.join("rock ä%.png"), files.join("rock ä%.png.2")]
        );
        let record = trash.0.join("info/rock ä%.png.2.trashinfo");
        assert_eq!(all[1].record.as_ref(), Some(&record));
        let text = fs::read_to_string(&record).expect("the record");
        let path = format!("{}/rock%20%C3%A4%25.png", escaped(&real));
        assert_eq!(
            text,
            format!("[Trash Info]\nPath={path}\nDeletionDate={NOW}\n")
        );
        let mode = |path: &Path| fs::metadata(path).expect("it").permissions().mode() & 0o777;
        assert_eq!((mode(&trash.0), mode(&record)), (0o700, 0o600));

        // The first comes back, and the second finds the place taken.
        trash.take_back(&all[0]).expect("back");
        assert_eq!(fs::read_to_string(&file).expect("the file"), "one");
        assert!(!all[0].record.as_ref().expect("a record").exists());
        assert!(trash.take_back(&all[1]).is_err());
        assert!(all[1].is.exists() && record.exists());
    }

    /// A file that is gone leaves no record.
    #[test]
    fn req_editor_302_a_file_that_cannot_go_leaves_no_record() {
        let dir = tempfile::TempDir::new().expect("a folder");
        let trash = InHome(dir.path().join("Trash"));
        assert!(trash.put(&dir.path().join("gone.png")).is_err());
        let left = fs::read_dir(trash.0.join("info"));
        assert!(left.map_or(true, |mut left| left.next().is_none()));
    }

    /// On another disk the trash is at its top: that of the administrator when it is safe.
    #[test]
    fn req_editor_302_another_disk_has_a_trash_of_its_own() {
        let dir = tempfile::TempDir::new().expect("a folder");
        let top = dir.path();
        assert_eq!(trash_at(top, 501), top.join(".Trash-501"));
        let shared = top.join(".Trash");
        fs::create_dir(&shared).expect("a folder");
        assert_eq!(trash_at(top, 501), top.join(".Trash-501"), "not sticky");
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777)).expect("sticky");
        assert_eq!(trash_at(top, 501), shared.join("501"));
        let disk = fs::metadata("/").expect("the top").dev();
        assert_eq!(top_of(Path::new("/"), disk), Path::new("/"));
        assert_eq!(disk_of(&top.join("not/there")), disk_of(top));
    }
}
