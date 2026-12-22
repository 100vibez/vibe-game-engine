//! Remove each control hint on its first successful use.
use vibe_engine::prelude::*;
use vibe_engine::render::{DisplayScale, ScreenSize};
use vibe_engine::renderer::{ScreenPlace, TextLook, TextOnScreen};

pub(super) struct Hints {
    entity: Entity,
    lid: bool,
    take: bool,
}

impl Hints {
    pub(super) fn spawn(world: &mut World) -> Self {
        let look = TextLook {
            size: size(world),
            color: [0.7, 0.64, 0.52, 0.78],
            ..Default::default()
        };
        let margin = -0.8 * look.size;
        let text = TextOnScreen::new("F  open / close     E  take / set down")
            .with_look(look)
            .at(ScreenPlace::Bottom, [0.0, margin]);
        Self {
            entity: world.spawn(text),
            lid: true,
            take: true,
        }
    }
    pub(super) fn used(&mut self, world: &mut World, lid: bool, take: bool) {
        if self.lid || self.take {
            let size = size(world);
            let mut text = world
                .get_mut::<TextOnScreen>(self.entity)
                .expect("controls");
            if text.look.size != size {
                text.look.size = size;
                text.offset[1] = -0.8 * size;
            }
        }
        if !(self.lid && lid || self.take && take) {
            return;
        }
        self.lid &= !lid;
        self.take &= !take;
        let mut text = world
            .get_mut::<TextOnScreen>(self.entity)
            .expect("controls");
        text.text = match (self.lid, self.take) {
            (true, false) => "F  open / close",
            (false, true) => "E  take / set down",
            _ => "",
        }
        .into();
        text.visible = self.lid || self.take;
    }
}

fn size(world: &World) -> f32 {
    let height = world.get_resource::<ScreenSize>().map_or(720, |s| s.height);
    let scale = world
        .get_resource::<DisplayScale>()
        .copied()
        .unwrap_or_default()
        .0;
    height as f32 * 0.022 / scale.max(f32::EPSILON)
}
