//! What the picture of the viewport shows: the entities with a mesh or a sprite, those
//! without, and what the renderer could not draw.
//!
//! The session knows no renderer. The code that draws the picture tells it what is missing
//! ([`EditorSession::report_picture`]), and the rest comes from the scene.

use std::collections::HashSet;
use std::path::PathBuf;

use glam::{Mat4, Vec3};
use serde::Deserialize;
use uuid::Uuid;
use vibe_assets::{AssetPath, AssetRoot};
use vibe_engine::render::GlowingEntity;
use vibe_renderer::{Material, Mesh, MeshSource, Ray, Sprite};
use vibe_scene::{EntityData, SceneDocument};

use crate::shapes::SpriteRect;
use crate::world_transform::{places, world_matrix};

use super::{EditorSession, NoticeLevel};

mod lineage;

pub(crate) use lineage::Lineage;

/// What the last picture of the active scene does not show, as its renderer says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PictureReport {
    /// The files that the scene names and that could not be read.
    pub unreadable: Vec<UnreadableFile>,
    /// The entities that the renderer had no room for.
    pub left_out: Vec<Uuid>,
    /// The entities that glow, and the lamp that each belongs to.
    pub glowing: Vec<GlowingEntity>,
    /// Why the scene cannot be drawn as it is, when it has a mistake that a game refuses.
    pub problem: Option<String>,
}

/// A file that a scene names and that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableFile {
    /// The name that the scene has for it.
    pub name: String,
    /// What went wrong.
    pub reason: String,
}

/// What the session remembers of the pictures.
#[derive(Default)]
pub(super) struct PictureState {
    pub(super) collider_previews: super::collider_preview::ColliderPreviews,
    report: PictureReport,
    /// The tab of the scene that the report is about.
    tab: Option<u64>,
    /// The messages that the user got already, with the tab of their scene.
    told: HashSet<(u64, String)>,
}

/// An entity that the picture shows, or should.
pub(crate) struct Visible {
    pub id: Uuid,
    /// Its world matrix.
    pub place: Mat4,
    pub look: Look,
}

/// How an entity appears in the viewport.
pub(crate) enum Look {
    /// The engine draws its mesh. Whether the material of the entity shows both sides of it,
    /// when it has one.
    Mesh(MeshSource, Option<bool>),
    /// The engine draws its sprite (REQ-EDITOR-148).
    Sprite(Box<Sprite>),
    /// The engine draws nothing for it.
    Marker,
}

impl EditorSession {
    /// The folder that the files of a scene are read from: that of the open project, or the
    /// working directory.
    #[must_use]
    pub fn asset_folder(&self) -> PathBuf {
        let project = self.project.as_ref();
        project.map_or_else(PathBuf::new, |project| project.root.clone())
    }

    /// Takes what the renderer says about the last picture of the active scene. What is new
    /// in it becomes a message for the user, once for each scene.
    ///
    /// Returns whether the interface has to be drawn again, because it shows something else
    /// than before.
    pub fn report_picture(&mut self, report: PictureReport) -> bool {
        let tab = self.scenes.active_scene().map(|scene| scene.tab_id());
        if self.picture.tab == tab && self.picture.report == report {
            return false;
        }
        let had_room = self.picture.tab != tab || self.picture.report.left_out.is_empty();
        let left_out = report.left_out.len();
        if let Some(tab) = tab {
            for file in &report.unreadable {
                let UnreadableFile { name, reason } = file;
                self.tell(tab, format!("Cannot read {name}: {reason}"));
            }
            if let Some(problem) = &report.problem {
                self.tell(tab, format!("The scene has a mistake: {problem}"));
            }
            if had_room && left_out > 0 {
                let message = format!(
                    "{}. The GPU has no room for them, or their model has no mesh",
                    left_out_text(left_out)
                );
                self.notify(NoticeLevel::Warn, message);
            }
        }
        self.picture.report = report;
        self.picture.tab = tab;
        true
    }

    /// Gives the user a message about a scene, unless the same one was given before.
    fn tell(&mut self, tab: u64, message: String) {
        if self.picture.told.insert((tab, message.clone())) {
            self.notify(NoticeLevel::Error, message);
        }
    }

    /// The text for the viewport when entities are left out of its picture.
    pub(crate) fn left_out_text(&self) -> Option<String> {
        let count = self.report()?.left_out.len();
        (count > 0).then(|| left_out_text(count))
    }

    /// The entities that the last picture of the active scene showed glowing.
    pub(crate) fn glowing(&self) -> &[GlowingEntity] {
        self.report().map_or(&[], |report| &report.glowing)
    }

    /// The last report, if it is about the active scene.
    fn report(&self) -> Option<&PictureReport> {
        let tab = self.scenes.active_scene().map(|scene| scene.tab_id());
        (self.picture.tab == tab).then_some(&self.picture.report)
    }

    /// The entities of the active scene that the viewport shows: those that a game draws, and
    /// those that get a marker because a game draws nothing for them. What is not enabled, or
    /// under an entity that is not, what the user hid in the viewport (REQ-EDITOR-113) and
    /// what the renderer left out is not in the list. In play a mesh that only casts a shadow
    /// (REQ-RND-157) does not count: its entity is in the list if it has a sprite.
    ///
    /// The drawing of the markers takes its entities from here.
    pub(crate) fn visible_entities(&self) -> Vec<Visible> {
        let Some(document) = self.viewport_document() else {
            return Vec::new();
        };
        let document = document.as_ref();
        let nothing = PictureReport::default();
        let report = self.report().unwrap_or(&nothing);
        let left_out: HashSet<Uuid> = report.left_out.iter().copied().collect();
        let unreadable: HashSet<&str> = report
            .unreadable
            .iter()
            .map(|file| file.name.as_str())
            .collect();
        let places = places(document).by_id;
        // In play nothing is drawn of a mesh that only casts a shadow (REQ-RND-157).
        let meshes = self.shows_shadow_only();
        let entities = document.entities.iter();
        let shown = entities.filter_map(|entity| {
            let place = places.get(&entity.id)?;
            (place.enabled && !left_out.contains(&entity.id)).then(|| Visible {
                id: entity.id,
                place: place.matrix,
                look: look_of(entity, self.asset_root(), &unreadable, meshes),
            })
        });
        let markers = self.play_state.is_editing();
        shown
            .filter(|entity| markers || !matches!(entity.look, Look::Marker))
            .collect()
    }

    /// The entities that a click in the viewport can select: those it shows, less those that
    /// the user locked (REQ-EDITOR-114). The hit test takes its entities from here.
    pub(crate) fn pickable_entities(&self) -> Vec<Visible> {
        let mut entities = self.visible_entities();
        entities.retain(|entity| self.is_selectable_in_viewport(entity.id));
        entities
    }

    /// How far along `ray` it meets what the engine draws of an entity. A node of a model that
    /// only casts a shadow is met where the viewport shows it (REQ-RND-157).
    pub(crate) fn hit_mesh(&mut self, ray: &Ray, entity: &Visible) -> Option<f32> {
        let Look::Mesh(source, both_sides) = &entity.look else {
            return None;
        };
        let folder = self.asset_root().clone();
        let shape = self.shapes.of(source, &folder)?;
        shape.hit(ray, entity.place, *both_sides, self.shows_shadow_only())
    }

    /// The rectangle in which the engine draws the sprite of an entity, if it draws one
    /// (REQ-EDITOR-148), seen by the camera of the viewport: a sprite that faces the camera
    /// is turned to it (REQ-RND-068).
    pub(crate) fn sprite_rect(&mut self, entity: &Visible) -> Option<SpriteRect> {
        let Look::Sprite(sprite) = &entity.look else {
            return None;
        };
        let folder = self.asset_root().clone();
        let picture = match (&sprite.rect, &sprite.picture) {
            (None, Some(name)) => self.shapes.picture_size(name, &folder),
            _ => None,
        };
        let view = match self.game_camera() {
            Some((lens, _)) => {
                Mat4::from_rotation_translation(lens.rotation(), lens.position()).inverse()
            }
            None => self.camera.view_matrix(),
        };
        SpriteRect::new(sprite, (&entity.place, &view), picture)
    }

    /// The ball around each selected entity, as its centre and its radius in the world:
    /// around the bounds of its mesh or the rectangle of its sprite, or around a cube of one
    /// unit when it has neither.
    pub(super) fn selected_spheres(&mut self) -> Vec<(Vec3, f32)> {
        let Some(document) = self.active_document() else {
            return Vec::new();
        };
        let selected: Vec<_> = self
            .selection()
            .iter()
            .filter_map(|&id| {
                let (mesh, mut visible) = mesh_and_place(document, id)?;
                if self.game_in_viewport() {
                    visible.place = self.game_place(id)?.place;
                }
                Some((mesh, visible))
            })
            .collect();
        let folder = self.asset_root().clone();
        let sphere = |(source, visible): (Option<MeshSource>, Visible)| {
            if let Some(rect) = self.sprite_rect(&visible) {
                return rect.sphere();
            }
            let shape = source.and_then(|source| self.shapes.of(&source, &folder));
            let bounds = shape.map(|shape| shape.bounds()).unwrap_or_default();
            bounds.sphere(visible.place)
        };
        selected.into_iter().map(sphere).collect()
    }
}

/// The mesh of an entity, and the entity at its place, with its sprite when it has one and
/// no mesh.
fn mesh_and_place(document: &SceneDocument, id: Uuid) -> Option<(Option<MeshSource>, Visible)> {
    let place = world_matrix(document, id)?;
    let entity = document.get_entity(id)?;
    let mesh = mesh_of(entity);
    let sprite = mesh.is_none().then(|| sprite_of(entity)).flatten();
    let look = sprite.map_or(Look::Marker, Look::Sprite);
    Some((mesh, Visible { id, place, look }))
}

fn left_out_text(count: usize) -> String {
    match count {
        1 => "1 entity is not drawn".to_string(),
        _ => format!("{count} entities are not drawn"),
    }
}

/// How the engine draws an entity. `unreadable` has the files that could not be read. A
/// mesh that only casts a shadow counts as drawn if `shadow_only` says that the viewport
/// shows it; otherwise the entity is what it would be without the mesh, as its sprite.
fn look_of(
    entity: &EntityData,
    root: &AssetRoot,
    unreadable: &HashSet<&str>,
    shadow_only: bool,
) -> Look {
    let material = entity.components.get("Material");
    let material = material.and_then(|data| Material::deserialize(data.as_json()).ok());
    let mesh = mesh_of(entity).filter(|_| shadow_only || !only_casts(entity));
    let drawn = mesh.filter(|source| match source {
        MeshSource::Primitive(_) => material.is_some(),
        MeshSource::Asset(name) => {
            // A name that gives no asset is reported as it is, without its hint.
            let path = root.path_of(name);
            let path = path.unwrap_or_else(|_| AssetPath::new(name.as_str()));
            !unreadable.contains(path.as_str())
        }
    });
    let Some(source) = drawn else {
        return sprite_of(entity).map_or(Look::Marker, Look::Sprite);
    };
    // The engine shows both sides of what one can see through.
    let both_sides = material.map(|material| {
        let Material {
            base_color,
            alpha_cutoff,
            ..
        } = material;
        alpha_cutoff.is_none() && base_color.w < 1.0
    });
    Look::Mesh(source, both_sides)
}

/// The sprite of an entity, if it has one that is visible.
fn sprite_of(entity: &EntityData) -> Option<Box<Sprite>> {
    let data = entity.components.get("Sprite")?;
    let sprite = Sprite::deserialize(data.as_json()).ok()?;
    sprite.visible.then(|| Box::new(sprite))
}

fn mesh_of(entity: &EntityData) -> Option<MeshSource> {
    let data = entity.components.get("Mesh")?;
    Mesh::deserialize(data.as_json())
        .ok()
        .map(|mesh| mesh.source)
}

/// Whether the mesh of an entity only casts a shadow, so that a game draws nothing of it.
fn only_casts(entity: &EntityData) -> bool {
    let mesh = entity.components.get("Mesh");
    let mesh = mesh.and_then(|data| Mesh::deserialize(data.as_json()).ok());
    mesh.is_some_and(|mesh| !mesh.shadow.is_seen())
}
