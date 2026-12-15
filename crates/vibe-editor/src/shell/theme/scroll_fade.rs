//! Fades at the edges of a scroll area where its content goes on (REQ-EDITOR-217): the
//! content runs out into the colour of the page, so that a row cut by the edge, or one that
//! ends exactly at it, does not look like the last.

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Pos2, Rect, Ui};

/// The height of a fade, in points.
pub const FADE_HEIGHT: f32 = super::tokens::SPACE_24;

/// Which edges of a view of `view_height` points, scrolled down by `offset` over content of
/// `content_height`, have more content beyond them: (top, bottom).
#[must_use]
pub fn fades(offset: f32, view_height: f32, content_height: f32) -> (bool, bool) {
    // Half a point of slack, as the offset of a view scrolled to the end is rounded.
    let slack = 0.5;
    let top = offset > slack;
    let bottom = offset + view_height < content_height - slack;
    (top, bottom)
}

/// Paints the fades of the scroll area that `output` reports, into `fill`, the colour behind
/// its content.
pub fn paint_scroll_fades<R>(
    ui: &Ui,
    output: &egui::scroll_area::ScrollAreaOutput<R>,
    fill: Color32,
) {
    let view = output.inner_rect;
    let (top, bottom) = fades(
        output.state.clamped_offset().y,
        view.height(),
        output.content_size.y,
    );
    let height = FADE_HEIGHT.min(view.height() / 2.0);
    let painter = ui.painter_at(view);
    if top {
        let band = Rect::from_min_size(view.min, egui::vec2(view.width(), height));
        painter.add(gradient(band, fill, Color32::TRANSPARENT));
    }
    if bottom {
        let min = Pos2::new(view.left(), view.bottom() - height);
        let band = Rect::from_min_size(min, egui::vec2(view.width(), height));
        painter.add(gradient(band, Color32::TRANSPARENT, fill));
    }
}

/// A rectangle that goes from `top` to `bottom` in colour.
fn gradient(rect: Rect, top: Color32, bottom: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let corners = [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ];
    for (pos, color) in corners {
        mesh.vertices.push(Vertex {
            pos,
            uv: WHITE_UV,
            color,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}

#[cfg(test)]
mod tests {
    use super::fades;

    #[test]
    fn req_editor_217_a_fade_shows_where_the_page_goes_on() {
        assert_eq!(fades(0.0, 400.0, 400.0), (false, false), "all shown");
        assert_eq!(fades(0.0, 400.0, 900.0), (false, true), "more below");
        assert_eq!(
            fades(250.0, 400.0, 900.0),
            (true, true),
            "more on both sides"
        );
        assert_eq!(fades(500.0, 400.0, 900.0), (true, false), "at the end");
        assert_eq!(
            fades(499.8, 400.0, 900.0),
            (true, false),
            "rounded at the end"
        );
    }
}
