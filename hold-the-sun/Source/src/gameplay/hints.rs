//! Offer the undiscovered action beside the part the player can operate.
use super::Play;
use vibe_engine::prelude::*;
use vibe_engine::render::{DisplayScale, ScreenSize};
use vibe_engine::renderer::{CameraView, TextLook, TextOnScreen};

pub(super) struct Hints {
    entity: Entity,
    lid: bool,
    take: bool,
}

impl Hints {
    pub(super) fn spawn(world: &mut World) -> Self {
        let look = TextLook {
            color: [0.7, 0.64, 0.52, 0.78],
            ..Default::default()
        };
        Self {
            entity: world.spawn(TextOnScreen::new("").with_look(look)),
            lid: true,
            take: true,
        }
    }

    pub(super) fn used(&mut self, lid: bool, take: bool) {
        self.lid &= !lid;
        self.take &= !take;
    }
}

impl Play {
    pub(super) fn draw_hint(&self, world: &mut World) {
        let eye = self.scene.names["Player view"];
        let camera = world.get::<Camera>(eye).expect("camera");
        let eye = world.get::<Transform>(eye).expect("view");
        let bowl = world
            .get::<Transform>(self.scene.names["Bowl"])
            .expect("bowl");
        let screen = world
            .get_resource::<ScreenSize>()
            .map_or(Vec2::new(1280.0, 720.0), |s| {
                Vec2::new(s.width as f32, s.height as f32)
            });
        let scale = world
            .get_resource::<DisplayScale>()
            .map_or(1.0, |s| s.0)
            .max(f32::EPSILON);
        let view = CameraView::new(camera, eye.to_matrix(), screen);
        let in_reach = (self.feet(world) + Vec3::Y * 1.5).distance(self.bowl.position()) < 1.6;
        let action = if self.hints.lid && in_reach {
            Some(("F", Vec3::new(0.0, -0.0175, 0.0792)))
        } else if self.hints.take && self.bowl.resting() && in_reach && !self.bowl.in_transfer() {
            Some(("E", Vec3::new(0.129, -0.013, 0.0)))
        } else {
            None
        };
        let pixel = action.and_then(|(key, local)| {
            let at = view.point_of(bowl.to_matrix().transform_point3(local))?;
            (at.cmpge(Vec2::ZERO).all() && at.cmplt(screen).all()).then_some((key, at))
        });
        let mut text = world
            .get_mut::<TextOnScreen>(self.hints.entity)
            .expect("action glyph");
        text.look.size = screen.y * 0.022 / scale;
        text.visible = pixel.is_some();
        if let Some((key, at)) = pixel {
            if text.text != key {
                text.text = key.into();
            }
            text.offset = (at / scale + Vec2::new(0.35, -1.05) * text.look.size).to_array();
        }
    }
}
