//! The test game and the camera and transforms of its frames.

use super::*;

/// What the games know of their world: where they draw the entities of the scene of Play, by
/// their ids, and which of them the editor watches.
#[derive(Default)]
pub(super) struct World {
    request: vibe_engine::editor_channel::CameraRequest,
    places: Vec<(uuid::Uuid, glam::Mat4)>,
    watched: Vec<uuid::Uuid>,
}

impl World {
    /// The entities of the scene of Play, each drawn [`GAME_SHIFT`] from its place.
    pub(super) fn of_scene() -> Self {
        let scene = std::env::var_os(START_SCENE).map(vibe_scene::SceneDocument::load);
        let Some(Ok(scene)) = scene else {
            return Self::default();
        };
        let shift = glam::Mat4::from_translation(GAME_SHIFT);
        let places = scene.entities.iter();
        let places = places.map(|entity| (entity.id, shift * entity.transform.to_matrix()));
        Self {
            places: places.collect(),
            watched: Vec::new(),
            ..Default::default()
        }
    }

    /// Watches the entities of `ToGame::Watch`, and answers `ToGame::AskPlaces`.
    pub(super) fn follow(&mut self, link: &mut Link<ToEditor, ToGame>, message: ToGame) {
        match message {
            ToGame::Camera(request) => self.request = request,
            ToGame::Watch(ids) => self.watched = ids,
            ToGame::AskPlaces => {
                super::super::game_tools::surface::hold_places();
                let places = ToEditor::Places(self.places.clone());
                link.send(&places).expect("sent");
            }
            _ => {}
        }
    }

    /// What the games say of a frame of `width` by `height` pixels.
    pub(super) fn view(&self, width: u32, height: u32) -> FrameView {
        let camera = vibe_renderer::Camera::perspective(60.0, 0.1, 100.0);
        let look =
            glam::camera::rh::view::look_at_mat4(GAME_CAMERA, glam::Vec3::ZERO, glam::Vec3::Y);
        let place = look.inverse();
        let size = glam::Vec2::new(width as f32, height as f32);
        let places = self
            .places
            .iter()
            .filter(|(id, _)| self.watched.contains(id));
        let places = places.map(|&(id, place)| Placed {
            id,
            place,
            parent: glam::Mat4::IDENTITY,
        });
        let (place, camera) = match self.request.editor {
            Some((place, projection)) => (
                place,
                vibe_renderer::Camera {
                    projection,
                    is_active: true,
                },
            ),
            None => (place, camera),
        };
        FrameView {
            camera_serial: self.request.serial,
            editor_camera: self.request.editor.is_some(),
            camera: (!std::path::Path::new("no-camera").exists())
                .then(|| vibe_renderer::CameraView::new(&camera, place, size)),
            places: places.collect(),
        }
    }
}
