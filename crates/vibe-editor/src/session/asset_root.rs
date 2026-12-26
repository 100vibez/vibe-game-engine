//! Where the editor finds the files of the assets that a scene names, by path or by identity
//! (REQ-EDITOR-299, ADR-0189).
//!
//! The session has one [`AssetRoot`] for the open project. All views take it or a copy, which
//! share one table of identities, so drawing reads no `.vmeta` file. The table is read again on
//! a thread when the files can have changed: after an import, when the Assets pane is read
//! again, when the window gets the focus, and when a `.vmeta` changes while a game plays.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use vibe_assets::{
    vmeta_path_for, AssetGuid, AssetIdentities, AssetPath, AssetRoot, IdentityName, VMeta,
};

use super::{EditorSession, NoticeLevel};
use crate::asset_names::NewNames;

/// The root of the open project, and the reading of its identities.
pub(super) struct SessionRoot {
    root: AssetRoot,
    /// Changes with each table that is another than the one before.
    changes: u64,
    /// The table that a thread reads now.
    reading: Option<Receiver<io::Result<Option<AssetIdentities>>>>,
    /// Whether the files changed again while a thread read them.
    again: bool,
    /// The identities that several assets have, of which nothing says who keeps them.
    pub(super) undecided: BTreeSet<AssetGuid>,
}

/// Without a project: the working directory, where an identity gives nothing. It can be the
/// folder of a user or the root of the disk, and is not looked through.
impl Default for SessionRoot {
    fn default() -> Self {
        Self {
            root: AssetRoot::default().with_identities(AssetIdentities::default()),
            changes: 0,
            reading: None,
            again: false,
            undecided: BTreeSet::new(),
        }
    }
}

impl SessionRoot {
    /// The root at the folder of a project, whose identities a thread begins to read. What asks
    /// for one before it is done waits for it.
    pub(super) fn of(folder: &Path) -> Self {
        let root = AssetRoot::new(folder);
        root.read_identities();
        Self {
            root,
            ..Self::default()
        }
    }

    fn read(&mut self) {
        if self.reading.is_some() {
            self.again = true;
            return;
        }
        let (send, table) = mpsc::channel();
        let root = self.root.clone();
        let started = std::thread::Builder::new()
            .name("asset identities".to_owned())
            .spawn(move || {
                let _ = send.send(root.scan_identities());
            });
        match started {
            Ok(_) => self.reading = Some(table),
            Err(error) => log::warn!("The identities of the assets are not read: {error}"),
        }
    }

    /// Takes the table when the thread is done. Says whether it was.
    fn update(&mut self) -> bool {
        let Some(reading) = &self.reading else {
            return false;
        };
        let table = match reading.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Ok(None),
            Ok(table) => table,
        };
        self.reading = None;
        match table {
            Ok(Some(table)) => self.changes += u64::from(self.root.renew_identities(table)),
            Ok(None) => {}
            Err(error) => log::warn!("The identities of the assets stay as they were: {error}"),
        }
        if std::mem::take(&mut self.again) {
            self.read();
        }
        true
    }
}

impl EditorSession {
    /// Where the files of the assets of a scene are: the folder of the open project, or the
    /// working directory without one. A project has the identities of the assets under it. Its
    /// copies follow it.
    #[must_use]
    pub fn asset_root(&self) -> &AssetRoot {
        &self.asset_root.root
    }

    /// Changes when a name with an identity can find another file than before.
    pub(crate) fn identity_changes(&self) -> u64 {
        self.asset_root.changes
    }

    /// Has the identities of the assets read again on a thread, since files can have moved.
    pub fn read_identities_again(&mut self) {
        if self.project.is_some() {
            self.asset_root.read();
        }
    }

    /// Reads the identities before it returns, after a move by the editor. What a thread reads
    /// now is from before the move, and is not taken.
    pub(super) fn read_identities_now(&mut self) {
        self.asset_root.reading = None;
        self.asset_root.again = false;
        if crate::asset_names::read_again(self.asset_root()) {
            self.asset_root.changes += 1;
        }
        self.picture.collider_previews.invalidate();
    }

    /// Takes the identities that a thread has read.
    pub(super) fn update_identities(&mut self) {
        let before = self.asset_root.changes;
        let is_read = self.asset_root.update();
        if self.asset_root.changes != before {
            self.picture.collider_previews.invalidate();
        }
        // Also when nothing is new: the table of before can have the copy already, when it was
        // made while a thread read.
        if is_read {
            self.repair_shared_identities();
        }
    }

    /// Whether a thread reads the identities of the assets, as after a project was opened.
    #[must_use]
    pub fn reads_identities(&self) -> bool {
        self.asset_root.reading.is_some()
    }

    /// The name that a scene gets for the file `path` of the project, relative to its folder:
    /// the identity in its `.vmeta` with the path, or the path when it has none yet.
    #[must_use]
    pub fn name_of_asset(&self, path: &str) -> String {
        let path = AssetPath::new(path);
        let identity = guid_of(self.asset_root(), &path);
        let identity = identity.map(|guid| IdentityName::new(guid).with_hint(path.as_str()));
        let name = identity.map(|identity| identity.to_string());
        // One that the root does not know would give nothing until it is read again.
        name.filter(|name| self.asset_root().path_of(name).as_ref() == Ok(&path))
            .unwrap_or_else(|| path.as_str().to_owned())
    }

    /// What the editor shows for the name of an asset in a scene: the path that it has now.
    /// `Err` has the text for an identity that gives no asset.
    pub(crate) fn shown_asset(&self, name: &str) -> Result<String, String> {
        let Some(identity) = IdentityName::parse(name) else {
            return Ok(name.to_owned());
        };
        if let Ok(path) = self.asset_root().path_of(name) {
            return Ok(path.as_str().to_owned());
        }
        let hint = identity.ok().and_then(|identity| identity.hint);
        Err(format!("Missing {}", hint.as_deref().unwrap_or(name)))
    }

    /// The text for the file `path` of the open scene `tab_id`, with each name of an asset as its
    /// identity and the path that it has now (REQ-EDITOR-299, criterion 5). An asset without a
    /// `.vmeta` gets one. Gives the new names too, for the open scene once the file is written.
    /// Outside of a project the names stay.
    ///
    /// # Errors
    ///
    /// When the scene cannot be written as text.
    pub(super) fn scene_text(
        &mut self,
        tab_id: u64,
        path: &Path,
    ) -> Result<(String, NewNames), String> {
        let index = self.scenes.find_by_tab_id(tab_id);
        let scene = index.and_then(|index| self.scenes.get(index));
        let scene = scene.ok_or("the scene is not open")?;
        let mut document = scene.document().clone();
        // The scene gets the name of its file with the save, so the file has it too.
        document.name = crate::scene::display_name(path);
        let shown = document.name.clone();
        if self.project.is_none() {
            return Ok((crate::scene::text_of(&document)?, NewNames::default()));
        }
        let new = NewNames::of(&document, &self.component_types, self.asset_root());
        new.write_into(&mut document, &self.component_types);
        for kept in &new.kept {
            let message = format!(
                "Scene {shown}: '{}' of '{}' keeps its name: {}",
                kept.name, kept.entity, kept.reason
            );
            self.notify(NoticeLevel::Warn, message);
        }
        if new.has_read {
            self.asset_root.changes += 1;
            self.picture.collider_previews.invalidate();
        }
        Ok((crate::scene::text_of(&document)?, new))
    }
}

/// The identity in the `.vmeta` beside an asset.
pub(crate) fn guid_of(root: &AssetRoot, path: &AssetPath) -> Option<AssetGuid> {
    let beside = vmeta_path_for(path.to_path_buf(root.folder()));
    let metadata = beside.is_file().then(|| VMeta::load(&beside));
    metadata?.ok().map(|metadata| metadata.guid)
}

#[cfg(test)]
mod tests;
