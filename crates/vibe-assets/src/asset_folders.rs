//! The walk through the folders of the assets of a project, which the editor's registry and the
//! identities of an asset root share (ADR-0189).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// The file by which a program marks a folder as its cache (<https://bford.info/cachedir/>).
const CACHE: &str = "CACHEDIR.TAG";

/// What the walk meets.
pub(crate) enum Met<'a> {
    /// A file, or a link to one. The name is its path against the folder that was given, with
    /// `/` between the parts.
    File { path: &'a Path, name: &'a str },
    /// A folder whose assets are left out though nobody asked for that.
    Problem { folder: &'a Path, error: io::Error },
}

/// Gives `with` every file under `folders`, and with `recursive` those in the folders inside.
///
/// Left out are files and folders whose name begins with a dot, since the editor keeps caches in
/// them, and folders with the file [`CACHE`]: that of Cargo can have 100,000 files.
///
/// Links are followed. Each folder is read once, by its own path before that of a link to it.
/// A link to a folder that holds one of `folders` is not followed: it leads out of the project.
///
/// Files, folders and links come in the order of their names, so that every computer gives a
/// file the same name.
pub(crate) fn each_file(folders: &[PathBuf], recursive: bool, with: &mut dyn FnMut(Met<'_>)) {
    let mut walk = Walk {
        given: Vec::new(),
        seen: HashSet::new(),
        links: BTreeMap::new(),
        recursive,
    };
    let mut starts = Vec::new();
    for folder in folders {
        match fs::canonicalize(folder) {
            Ok(real) => {
                walk.given.push(real);
                starts.push(folder);
            }
            Err(error) => with(Met::Problem { folder, error }),
        }
    }
    for folder in starts {
        if walk.is_new(folder) {
            walk.read(folder.clone(), String::new(), with);
        }
    }
    while let Some((folder, name)) = walk.links.pop_first() {
        if walk.is_new(&folder) {
            walk.read(folder, name, with);
        }
    }
}

struct Walk {
    /// The folders that were given, without links in their paths.
    given: Vec<PathBuf>,
    /// The folders that are read, without links in their paths.
    seen: HashSet<PathBuf>,
    /// The links to folders, each with the beginning of the names in it.
    links: BTreeMap<PathBuf, String>,
    recursive: bool,
}

impl Walk {
    /// Whether a folder is to be read now. It is not a second time.
    fn is_new(&mut self, folder: &Path) -> bool {
        let Ok(real) = fs::canonicalize(folder) else {
            return false;
        };
        let holds = |given: &PathBuf| *given != real && given.starts_with(&real);
        !self.given.iter().any(holds) && self.seen.insert(real)
    }

    /// Reads a folder and those inside, and notes the links to folders for later. The names in
    /// it begin with `name`.
    fn read(&mut self, folder: PathBuf, name: String, with: &mut dyn FnMut(Met<'_>)) {
        let mut folders = vec![(folder, name)];
        while let Some((folder, name)) = folders.pop() {
            let folder = folder.as_path();
            if folder.join(CACHE).exists() {
                if name.is_empty() {
                    let reason = format!("it has a {CACHE}, so its files are no assets");
                    let error = io::Error::other(reason);
                    with(Met::Problem { folder, error });
                }
                continue;
            }
            let entries = entries_of(folder).unwrap_or_else(|error| {
                with(Met::Problem { folder, error });
                Vec::new()
            });
            for (file, kind) in entries {
                let (path, name) = (folder.join(&file), format!("{name}{file}"));
                if let Kind::File = kind {
                    let (path, name) = (&path, &name);
                    with(Met::File { path, name });
                } else if self.recursive {
                    folders.extend(self.inner(path, name + "/", kind));
                }
            }
        }
    }

    /// A folder inside, if it is to be read now. A link to one is noted for later.
    fn inner(&mut self, folder: PathBuf, name: String, kind: Kind) -> Option<(PathBuf, String)> {
        if let Kind::Link = kind {
            self.links.insert(folder, name);
            return None;
        }
        self.is_new(&folder).then_some((folder, name))
    }
}

#[derive(Clone, Copy)]
enum Kind {
    /// A file, or a link to one.
    File,
    Folder,
    /// A link to a folder.
    Link,
}

/// What is in a folder and not hidden, in the order of the names. A link to nothing is left out.
fn entries_of(folder: &Path) -> io::Result<Vec<(String, Kind)>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        // A name that is no text cannot be written into a scene.
        let Ok(name) = entry.file_name().into_string() else {
            log::warn!(
                "'{}' has a name that no asset can have",
                entry.path().display()
            );
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        let (kind, is_link) = if kind.is_symlink() {
            let Ok(to) = fs::metadata(entry.path()) else {
                continue;
            };
            (to.file_type(), true)
        } else {
            (kind, false)
        };
        match (kind.is_dir(), is_link) {
            (true, true) => entries.push((name, Kind::Link)),
            (true, false) => entries.push((name, Kind::Folder)),
            _ if kind.is_file() => entries.push((name, Kind::File)),
            _ => {}
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries)
}

#[cfg(test)]
mod tests;
