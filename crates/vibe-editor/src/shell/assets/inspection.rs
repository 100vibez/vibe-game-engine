//! An Inspector read belongs to one selection in one generation of the folder.
//! Replacing the selection drops the receiver and any pending or playing sound.
use super::{
    content_root,
    kind::{describe, extension, AssetKind},
    AssetsState, Content, Thumbnails, THUMBNAIL_CACHE_DIR,
};
use crate::session::EditorSession;
use crate::shell::recording::Recording;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

#[derive(Default)]
pub(super) struct Inspection {
    path: Option<PathBuf>,
    pending: Option<mpsc::Receiver<Result<Detail, String>>>,
    detail: Option<Result<Detail, String>>,
}

enum Detail {
    Image(egui::TextureHandle, String, String),
    Model(u64, Vec<String>),
    Sound(Box<Recording>),
}

impl AssetsState {
    /// Also called when the panes are closed, so a hidden preview cannot outlive its owner.
    pub(in crate::shell) fn sync(&mut self, session: &EditorSession, ctx: &egui::Context) {
        let Some(project) = &session.project else {
            self.content = None;
            return;
        };
        let root = content_root(project);
        if self.generation != session.project_generation
            || self.content.as_ref().map(|c| &c.tree.entry.path) != Some(&root)
        {
            self.content = Some(Content::load(
                &root,
                project.paths.cache_dir.join(THUMBNAIL_CACHE_DIR),
                session.asset_root(),
            ));
            self.generation = session.project_generation;
            self.saves = session.scene_saves;
            self.identities = session.identity_changes();
        }
        let Some(c) = &mut self.content else { return };
        // A scene can show another file for the same name when an asset has moved.
        let identities = session.identity_changes();
        if self.saves != session.scene_saves || self.identities != identities {
            c.thumbnails.saved();
            self.saves = session.scene_saves;
            self.identities = identities;
        }
        c.thumbnails.begin_frame(ctx);
        c.inspection.sync(session);
    }

    pub(in crate::shell) fn inspect(&mut self, ui: &mut egui::Ui, session: &EditorSession) {
        let Some(path) = session.selected_asset_path.as_deref() else {
            return;
        };
        let kind = AssetKind::of_file(path);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Kind").color(crate::shell::theme::tokens::TEXT_SECONDARY),
            );
            ui.label(describe(path, kind));
        });
        ui.add_space(crate::shell::theme::tokens::SPACE_4);
        let Some(c) = &mut self.content else { return };
        c.inspection.sync(session);
        c.inspection.show(
            ui,
            path,
            kind,
            session.play_state().is_play_mode(),
            &mut c.thumbnails,
        );
    }

    /// The window offers one draw opportunity before each UI frame.
    pub(in crate::shell) fn render_asset_thumbnails(
        &mut self,
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let Some(c) = &mut self.content else { return };
        if !c
            .thumbnails
            .scenes
            .render_one(instance, adapter, device, queue)
        {
            c.thumbnails.render_models(device, queue);
        }
    }
}

impl Inspection {
    fn sync(&mut self, session: &EditorSession) {
        if self.path != session.selected_asset_path {
            *self = Self {
                path: session.selected_asset_path.clone(),
                ..Self::default()
            };
        }
        if session.play_state().is_play_mode() {
            if let Some(Ok(Detail::Sound(sound))) = &mut self.detail {
                sound.stop();
            }
        }
    }

    fn start(&mut self, ctx: egui::Context, path: PathBuf, kind: AssetKind) {
        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        let job = std::thread::Builder::new().spawn(move || {
            let result = match kind {
                AssetKind::Model => model(&path),
                AssetKind::Texture => picture(&ctx, &path),
                _ => Recording::read(&path).map(|s| Detail::Sound(Box::new(s))),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        match job {
            Ok(_) => self.pending = Some(rx),
            Err(error) => self.detail = Some(Err(error.to_string())),
        }
        wake.request_repaint();
    }

    fn poll(&mut self, path: &Path, thumbnails: &mut Thumbnails) {
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Disconnected) => Err("Preview reader stopped".into()),
            Err(mpsc::TryRecvError::Empty) => return,
        };
        if let Ok(Detail::Model(revision, _)) = &result {
            thumbnails.check_model(path, *revision);
        }
        self.detail = Some(result);
        self.pending = None;
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        kind: AssetKind,
        playing: bool,
        thumbnails: &mut Thumbnails,
    ) {
        if !matches!(
            kind,
            AssetKind::Model | AssetKind::Texture | AssetKind::Sound
        ) || extension(path).as_deref() == Some("vsound")
        {
            return;
        }
        if self.pending.is_none() && self.detail.is_none() {
            self.start(ui.ctx().clone(), path.to_owned(), kind);
        }
        self.poll(path, thumbnails);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        match &mut self.detail {
            None => {
                ui.label("Loading details…");
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(50));
            }
            Some(Err(error)) => {
                ui.label(format!("Could not inspect {name}"));
                ui.label(error.as_str());
            }
            Some(Ok(Detail::Sound(recording))) => recording.show(ui, playing),
            Some(Ok(Detail::Image(texture, size, metadata))) => {
                preview(ui, texture, &name);
                ui.label(size.as_str());
                ui.label(metadata.as_str());
            }
            Some(Ok(Detail::Model(_, lines))) => {
                if let Some(texture) = thumbnails.model_texture(ui.ctx(), path) {
                    preview(ui, texture, &name);
                } else {
                    ui.label(thumbnails.model_status(path));
                }
                for line in lines {
                    ui.label(line.as_str());
                }
            }
        }
    }
}

fn preview(ui: &mut egui::Ui, texture: &egui::TextureHandle, name: &str) {
    let size = texture.resolution_vec2();
    let scale = (ui.available_width() / size.x).min(320.0 / size.y);
    ui.add(
        egui::Image::from_texture(texture)
            .fit_to_exact_size(size * scale)
            .alt_text(format!("Preview of {name}")),
    );
}

fn picture(ctx: &egui::Context, path: &Path) -> Result<Detail, String> {
    let source = image::open(path).map_err(|error| error.to_string())?;
    let size = format!("{} × {} pixels", source.width(), source.height());
    let pixels = source.thumbnail(512, 512).to_rgba8();
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [pixels.width() as usize, pixels.height() as usize],
        pixels.as_raw(),
    );
    let texture = ctx.load_texture(
        path.display().to_string(),
        image,
        egui::TextureOptions::LINEAR,
    );
    Ok(Detail::Image(texture, size, metadata(path)))
}

fn metadata(path: &Path) -> String {
    let side = vibe_assets::vmeta_path_for(path);
    let setting = match side.try_exists() {
        Ok(false) => None,
        Err(error) => return format!("Cannot read {}: {error}", side.display()),
        Ok(true) => match vibe_assets::VMeta::load(&side) {
            Ok(meta) => meta.import.srgb,
            Err(error) => return format!("Cannot read {}: {error}", side.display()),
        },
    };
    let value = match setting {
        Some(true) => "sRGB",
        Some(false) => "linear",
        None => "unspecified",
    };
    format!("Colour space metadata: {value}")
}

fn model(path: &Path) -> Result<Detail, String> {
    let inspected = vibe_assets::GltfLoader::inspect_file(path).map_err(|e| e.to_string())?;
    let scene = &inspected.scene;
    let mut slots = BTreeSet::new();
    let mut collect =
        |i: usize| slots.extend(scene.meshes[i].parts.iter().map(|p| p.material_index));
    let placed = scene.meshes_in_levels();
    if placed.is_empty() {
        (0..scene.meshes.len()).for_each(collect);
    } else {
        for (node, _) in placed {
            collect(node.mesh_index);
        }
    }
    let count = match inspected.triangles {
        Some(1) => "1 triangle".to_owned(),
        Some(n) => format!("{n} triangles"),
        None => "Triangle count unavailable".to_owned(),
    };
    let count = match scene.level_count() {
        1 => count,
        levels => format!("{count} in the finest of {levels} levels of detail"),
    };
    let mut lines = vec![count, "Import scale: 1×".to_owned()];
    for slot in slots {
        let Some(i) = slot else {
            lines.push("Default material".to_owned());
            continue;
        };
        lines.push(match &scene.materials[i].name {
            Some(name) => format!("Material {i}: {name}"),
            None => format!("Material {i}"),
        });
    }
    Ok(Detail::Model(inspected.revision, lines))
}
