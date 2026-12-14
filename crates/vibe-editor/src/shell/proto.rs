//! PROTOTYPE (issue #661): shared widgets of the design document's mock-ups. Throwaway.

use egui::{Align, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, Vec2};

use super::theme::{self, ic};

/// The width of the label column of a property grid, for a pane `width` wide.
pub fn label_width(_width: f32) -> f32 {
    114.0
}

/// A row of a property grid: the label in a column of fixed width, the field in the rest.
pub fn property_row<R>(ui: &mut Ui, label: &str, field: impl FnOnce(&mut Ui) -> R) -> R {
    let width = label_width(ui.available_width());
    ui.horizontal(|ui| {
        ui.set_min_height(theme::ROW);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, theme::ROW), Sense::hover());
        let galley = ui.painter().layout(
            label.to_owned(),
            FontId::proportional(12.5),
            theme::TEXT_2,
            width - 4.0,
        );
        let pos = egui::pos2(rect.left() + 2.0, rect.center().y - galley.size().y / 2.0);
        ui.painter()
            .with_clip_rect(rect)
            .galley(pos, galley, theme::TEXT_2);
        field(ui)
    })
    .inner
}

/// Three number fields with a coloured axis mark at their left edge.
pub fn vector(ui: &mut Ui, values: &mut [f32; 3], speed: f64) -> bool {
    let spacing = 4.0;
    let width = ((ui.available_width() - 2.0 * spacing) / 3.0).max(36.0);
    let mut changed = false;
    ui.spacing_mut().item_spacing.x = spacing;
    for (value, (axis, colour)) in values.iter_mut().zip([
        ("X", theme::AXIS_X),
        ("Y", theme::AXIS_Y),
        ("Z", theme::AXIS_Z),
    ]) {
        changed |= axis_number(ui, value, speed, axis, colour, width);
    }
    changed
}

/// One number field with its axis letter inside, on a coloured left edge.
pub fn axis_number(
    ui: &mut Ui,
    value: &mut f32,
    speed: f64,
    axis: &str,
    colour: Color32,
    width: f32,
) -> bool {
    let field = egui::DragValue::new(value).speed(speed).max_decimals(3);
    let response = ui.add_sized([width, 22.0], field);
    let rect = response.rect;
    let mark = Rect::from_min_size(rect.min, egui::vec2(16.0, rect.height()));
    let radius = CornerRadius {
        nw: theme::RADIUS,
        sw: theme::RADIUS,
        ne: 0,
        se: 0,
    };
    let painter = ui.painter();
    painter.rect_filled(mark, radius, colour.gamma_multiply(0.22));
    painter.rect_filled(
        Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
        radius,
        colour,
    );
    painter.text(
        mark.center() + egui::vec2(1.0, 0.0),
        egui::Align2::CENTER_CENTER,
        axis,
        FontId::new(11.0, theme::semibold()),
        colour,
    );
    response.changed()
}

/// A section header of the Inspector: caret, icon, title and a menu button. Returns whether
/// the section is open.
pub fn section(
    ui: &mut Ui,
    id: egui::Id,
    icon: char,
    icon_colour: Color32,
    title: &str,
    body: impl FnOnce(&mut Ui),
) {
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 28.0), Sense::click());
    let fill = if response.hovered() {
        theme::BG_HOVER
    } else {
        theme::BG_RAISED
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    painter.hline(
        rect.x_range(),
        rect.top(),
        Stroke::new(1.0, theme::LINE_SUBTLE),
    );
    let caret = if state.is_open() {
        ic::COLLAPSE
    } else {
        ic::EXPAND
    };
    let mid = rect.center().y;
    let glyph = |x: f32, c: char, size: f32, colour: Color32| {
        painter.text(
            egui::pos2(x, mid),
            egui::Align2::LEFT_CENTER,
            c.to_string(),
            FontId::new(size, theme::icons()),
            colour,
        );
    };
    glyph(rect.left() + 8.0, caret, 12.0, theme::TEXT_2);
    glyph(rect.left() + 26.0, icon, 15.0, icon_colour);
    painter.text(
        egui::pos2(rect.left() + 48.0, mid),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(12.5, theme::semibold()),
        theme::TEXT,
    );
    glyph(rect.right() - 24.0, ic::MORE, 15.0, theme::TEXT_2);
    if response.clicked() {
        state.toggle(ui);
    }
    state.store(ui.ctx());
    if state.is_open() {
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 10,
                right: 10,
                top: 6,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                body(ui);
            });
    }
}

/// A centred message with an icon, a title and a hint: the empty state of a pane.
pub fn empty_state(ui: &mut Ui, icon: char, title: &str, hint: &str) {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let centre = rect.center() - egui::vec2(0.0, 30.0);
    let painter = ui.painter();
    painter.circle_filled(centre, 30.0, theme::BG_RAISED);
    painter.text(
        centre,
        egui::Align2::CENTER_CENTER,
        icon.to_string(),
        FontId::new(28.0, theme::icons()),
        theme::TEXT_2,
    );
    painter.text(
        centre + egui::vec2(0.0, 50.0),
        egui::Align2::CENTER_CENTER,
        title,
        FontId::new(14.0, theme::semibold()),
        theme::TEXT,
    );
    let wrap = (rect.width() - 48.0).clamp(80.0, 260.0);
    let galley = painter.layout(
        hint.to_owned(),
        FontId::proportional(12.0),
        theme::TEXT_2,
        wrap,
    );
    let galley_size = galley.size();
    let pos = centre + egui::vec2(-galley_size.x / 2.0, 66.0);
    painter.galley(pos, galley, theme::TEXT_2);
}

/// A search field with an icon at its left.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(width)
            .margin(egui::Margin {
                left: 24,
                right: 6,
                top: 4,
                bottom: 4,
            }),
    );
    ui.painter().text(
        egui::pos2(response.rect.left() + 8.0, response.rect.center().y),
        egui::Align2::LEFT_CENTER,
        ic::SEARCH.to_string(),
        FontId::new(13.0, theme::icons()),
        theme::TEXT_3,
    );
    response
}

/// A square icon button, `selected` drawn with the accent.
pub fn icon_button(ui: &mut Ui, glyph: char, selected: bool, tip: &str) -> egui::Response {
    let size = Vec2::splat(26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected {
        theme::ACCENT_FILL
    } else if response.hovered() {
        theme::BG_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, theme::RADIUS, fill);
    let colour = if selected {
        Color32::WHITE
    } else {
        theme::TEXT
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph.to_string(),
        FontId::new(16.0, theme::icons()),
        colour,
    );
    response.on_hover_text(tip)
}

/// A rounded group behind icon buttons: a segmented control.
pub fn segmented<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::BG_RAISED.gamma_multiply(0.92))
        .corner_radius(6)
        .stroke(Stroke::new(1.0, theme::LINE_SUBTLE))
        .inner_margin(2)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(add).inner
        })
        .inner
}

/// A pill with an icon and a label, as on the viewport's overlay.
pub fn pill(ui: &mut Ui, glyph: char, label: &str, caret: bool) -> egui::Response {
    let mut job = theme::icon_text(glyph, label, 12.0, theme::TEXT_2, theme::TEXT);
    if caret {
        job.append(
            &ic::COLLAPSE.to_string(),
            6.0,
            egui::TextFormat {
                font_id: FontId::new(10.0, theme::icons()),
                color: theme::TEXT_2,
                valign: Align::Center,
                ..Default::default()
            },
        );
    }
    let galley = ui.painter().layout_job(job);
    let size = egui::vec2(galley.size().x + 18.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if response.hovered() {
        theme::BG_HOVER
    } else {
        theme::BG_RAISED.gamma_multiply(0.92)
    };
    ui.painter().rect(
        rect,
        6,
        fill,
        Stroke::new(1.0, theme::LINE_SUBTLE),
        egui::StrokeKind::Inside,
    );
    let pos = egui::pos2(rect.left() + 9.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, theme::TEXT);
    response
}

/// Every icon of the editor with its official name: regular at 16 and 24 points, fill at 16.
pub fn contact_sheet(ui: &mut Ui) {
    egui::Frame::new()
        .fill(theme::BG_PANEL)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Editor icons: {} glyphs of Phosphor 2.1.2 (regular 16 / 24 pt, fill 16 pt)",
                    super::icons::ALL.len()
                ))
                .font(FontId::new(15.0, theme::semibold())),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for (name, glyph) in super::icons::ALL {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(132.0, 64.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, 4, theme::BG_RAISED);
                    let row = rect.top() + 22.0;
                    for (dx, size, family) in [
                        (-36.0, 16.0, theme::icons()),
                        (0.0, 24.0, theme::icons()),
                        (36.0, 16.0, theme::icons_fill()),
                    ] {
                        p.text(
                            egui::pos2(rect.center().x + dx, row),
                            egui::Align2::CENTER_CENTER,
                            glyph.to_string(),
                            FontId::new(size, family),
                            theme::TEXT,
                        );
                    }
                    p.text(
                        egui::pos2(rect.center().x, rect.bottom() - 12.0),
                        egui::Align2::CENTER_CENTER,
                        name,
                        FontId::proportional(11.0),
                        theme::TEXT_2,
                    );
                }
            });
        });
}
