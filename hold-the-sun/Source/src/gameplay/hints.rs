//! Remove each control hint on its first successful use.
use vibe_engine::prelude::*;
use vibe_engine::renderer::{ScreenPlace, TextLook, TextOnScreen};

pub(super) struct Hints {
    entity: Entity,
    lid: bool,
    take: bool,
}

impl Hints {
    pub(super) fn spawn(world: &mut World) -> Self {
        let look = TextLook {
            size: 15.0,
            color: [0.7, 0.64, 0.52, 0.78],
            ..Default::default()
        };
        let text = TextOnScreen::new("F  open / close     E  take / set down")
            .with_look(look)
            .at(ScreenPlace::Bottom, [0.0, -18.0]);
        Self {
            entity: world.spawn(text),
            lid: true,
            take: true,
        }
    }
    pub(super) fn used(&mut self, world: &mut World, lid: bool, take: bool) {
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
