//! One search at a time for the two panes. A late answer belongs only to its file revision.
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

use vibe_assets::{AssetReader, AssetRoot, HdrLoader};
use vibe_renderer::PictureSun;

use crate::session::EditorSession;

const ERROR: &str = "Sky picture could not be loaded";
const WAIT: &str = "Reading sky picture…";
type Answer = Result<PictureSun, &'static str>;

#[derive(Clone, PartialEq)]
struct Revision {
    path: String,
    modified: SystemTime,
    length: u64,
}

impl Revision {
    fn of(path: String) -> Result<Self, &'static str> {
        let metadata = std::fs::metadata(&path).map_err(|_| ERROR)?;
        if !metadata.is_file() {
            return Err(ERROR);
        }
        let modified = metadata.modified().map_err(|_| ERROR)?;
        Ok(Self {
            path,
            modified,
            length: metadata.len(),
        })
    }
}

#[derive(Clone)]
struct Search {
    file: Revision,
    result: Arc<OnceLock<Answer>>,
}

fn read(path: &str) -> Answer {
    let bytes = AssetReader::default().read(path).map_err(|_| ERROR)?;
    match image::guess_format(&bytes).map_err(|_| ERROR)? {
        image::ImageFormat::Hdr | image::ImageFormat::OpenExr => {}
        _ => return Ok(PictureSun::Missing),
    }
    let hdr = HdrLoader::load_from_bytes(&bytes).map_err(|_| ERROR)?;
    drop(bytes);
    Ok(PictureSun::find(hdr.width, &hdr.data))
}

pub(super) fn find(ctx: &egui::Context, session: &EditorSession, name: &str) -> Answer {
    let id = egui::Id::unique("sun of sky picture");
    let path = AssetRoot::new(session.asset_folder()).file_of(name);
    let file = Revision::of(path)?;
    if let Some(search) = ctx.data(|data| data.get_temp::<Search>(id)) {
        let result = search.result.get().ok_or(WAIT)?;
        if search.file == file {
            return *result;
        }
    }
    let result = Arc::new(OnceLock::new());
    let search = Search {
        file: file.clone(),
        result: Arc::clone(&result),
    };
    let repaint = ctx.clone();
    std::thread::Builder::new()
        .name("sky picture sun".into())
        .spawn(move || {
            // A panicking decoder must not leave this and every later search pending.
            let found = std::panic::catch_unwind(|| read(&file.path)).unwrap_or(Err(ERROR));
            let _ = result.set(found);
            repaint.request_repaint();
        })
        .map_err(|_| ERROR)?;
    ctx.data_mut(|data| data.insert_temp(id, search));
    Err(WAIT)
}
