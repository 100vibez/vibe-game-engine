//! The mark of a selected sprite: its rectangle, in the colour of the selection, drawn over
//! the picture with the egui painter (REQ-EDITOR-148). The rectangle is the one that a click
//! hits, so the mark shows where the sprite can be clicked.

use crate::session::{EditorSession, Look};

use super::{View, SELECTION_COLOUR};

/// The width of the line, in points, as the outline of a selected mesh has it in pixels.
const WIDTH: f32 = 2.0;

/// Draws the rectangle of each selected sprite of the active scene.
pub(super) fn paint(painter: &egui::Painter, view: &View, session: &mut EditorSession) {
    let selection = session.selection().to_vec();
    let sprites = session
        .visible_entities()
        .into_iter()
        .filter(|entity| matches!(entity.look, Look::Sprite(_)) && selection.contains(&entity.id));
    let sprites: Vec<_> = sprites.collect();
    for sprite in sprites {
        let Some(rect) = session.sprite_rect(&sprite) else {
            continue;
        };
        let corners: Option<Vec<egui::Pos2>> = rect
            .corners
            .iter()
            .map(|corner| view.project(*corner))
            .collect();
        if let Some(corners) = corners {
            let line = egui::Shape::closed_line(corners, (WIDTH, SELECTION_COLOUR));
            painter.add(line);
        }
    }
}
