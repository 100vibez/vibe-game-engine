//! REQ-EDITOR-283. Store straight linear channels. Only the swatch and the visual
//! picker use display colours. Each submission specifies exactly which channels to set.

mod plane;

use super::fields::{Fields, MIXED};
use crate::shell::theme::tokens;
use egui::{Color32, Popup, PopupCloseBehavior, Sense, Ui};
use uuid::Uuid;

pub(super) struct Edit {
    pub(super) parts: Vec<f64>,
    pub(super) changed: [bool; 4],
    pub(super) drag: Option<Uuid>,
}

impl Edit {
    pub(super) fn one(items: &[f64], i: usize, value: f64, drag: Option<Uuid>) -> Self {
        let mut parts = items.to_vec();
        parts[i] = value;
        Self {
            parts,
            changed: std::array::from_fn(|j| j == i),
            drag,
        }
    }

    fn rgb(items: &[f64], rgb: &[f64], drag: Option<Uuid>) -> Self {
        let mut parts = items.to_vec();
        parts[..rgb.len()].copy_from_slice(rgb);
        Self {
            parts,
            changed: [true, true, true, rgb.len() == 4],
            drag,
        }
    }
}

fn encode(v: f64, alpha: bool) -> u8 {
    let v = if alpha {
        v
    } else if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = (v * 255.).round() as u8;
    byte
}

fn decode(byte: u8, alpha: bool) -> f64 {
    let v = f64::from(byte) / 255.;
    if alpha {
        v
    } else if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn hex(items: &[f64]) -> String {
    use std::fmt::Write;
    let mut text = String::from("#");
    for (i, &part) in items.iter().enumerate() {
        write!(text, "{:02X}", encode(part, i == 3)).expect("write to string");
    }
    text
}

#[derive(Clone, Copy, PartialEq)]
enum Input {
    Hex,
    Byte(usize),
    Linear(usize),
}

struct Picker<'a> {
    items: &'a [f64],
    mixed: &'a [bool],
    drag: Option<Uuid>,
}

impl Picker<'_> {
    fn text(&self, key: Input) -> String {
        match key {
            Input::Hex if self.mixed.contains(&true) => MIXED.to_owned(),
            Input::Hex => hex(self.items),
            Input::Linear(i) | Input::Byte(i) if self.mixed.get(i) == Some(&true) => {
                MIXED.to_owned()
            }
            Input::Byte(i) => encode(self.items[i], i == 3).to_string(),
            Input::Linear(i) => self.items[i].to_string(),
        }
    }

    fn parse_hex(&self, text: &str) -> Result<Option<Edit>, &'static str> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        if !(digits.len() == 6 || (digits.len() == 8 && self.items.len() == 4))
            || !digits.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(if self.items.len() == 3 {
                "Use six hex digits."
            } else {
                "Use six or eight hex digits."
            });
        }
        let count = digits.len() / 2;
        if !self.mixed.iter().take(count).any(|&v| v)
            && digits.eq_ignore_ascii_case(&hex(&self.items[..count])[1..])
        {
            return Ok(None);
        }
        let rgb: Vec<_> = (0..count)
            .map(|i| {
                let value = u8::from_str_radix(&digits[2 * i..2 * i + 2], 16).expect("checked hex");
                decode(value, i == 3)
            })
            .collect();
        Ok(Some(Edit::rgb(self.items, &rgb, self.drag)))
    }

    fn parse(&self, key: Input, text: &str) -> Result<Option<Edit>, &'static str> {
        let text = text.trim();
        let value = match key {
            Input::Hex => {
                return self.parse_hex(text);
            }
            Input::Byte(i) => {
                if !text.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("Use a whole number from 0 to 255.");
                }
                let byte = text
                    .parse::<u8>()
                    .map_err(|_| "Use a whole number from 0 to 255.")?;
                if self.text(key) == byte.to_string() {
                    return Ok(None);
                }
                Edit::one(self.items, i, decode(byte, i == 3), self.drag)
            }
            Input::Linear(i) => {
                let v = text
                    .parse::<f64>()
                    .ok()
                    .filter(|v| (0.0..=1.0).contains(v))
                    .ok_or("Use a number from 0 to 1.")?;
                if self.items[i] == v && self.mixed.get(i) != Some(&true) {
                    return Ok(None);
                }
                Edit::one(self.items, i, v, self.drag)
            }
        };
        Ok(Some(value))
    }

    fn field(&self, ui: &mut Ui, name: &str, key: Input, width: f32) -> Option<Edit> {
        let id = ui.make_persistent_id((self.drag, name));
        let mut text = ui
            .data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| self.text(key));
        let r = ui
            .add(
                egui::TextEdit::singleline(&mut text)
                    .id(id)
                    .desired_width(width),
            )
            .accessible_name(name);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.data_mut(|d| d.remove::<String>(id));
            return None;
        }
        if r.changed() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        }
        let pending = ui.data(|d| d.get_temp::<String>(id))?;
        let parsed = self.parse(key, &pending);
        match parsed {
            Err(reason) => {
                ui.colored_label(ui.visuals().error_fg_color, reason);
                None
            }
            Ok(edit) if r.lost_focus() => {
                ui.data_mut(|d| d.remove::<String>(id));
                edit
            }
            _ => None,
        }
    }

    fn channel(&self, ui: &mut Ui, linear: bool, i: usize, part: &str) -> Option<Edit> {
        ui.vertical(|ui| {
            ui.set_width(65.);
            ui.label(part);
            let (format, key) = if linear {
                ("Linear", Input::Linear(i))
            } else {
                ("sRGB", Input::Byte(i))
            };
            self.field(ui, &format!("{format} {part}"), key, 64.)
        })
        .inner
    }

    fn row(&self, ui: &mut Ui, linear: bool) -> Option<Edit> {
        ui.label(if linear {
            "Linear (0–1)"
        } else {
            "sRGB (0–255)"
        });
        let mut edit = None;
        ui.horizontal(|ui| {
            for (i, part) in ["R", "G", "B", "A"]
                .iter()
                .take(self.items.len())
                .enumerate()
            {
                let edit_part = self.channel(ui, linear, i, part);
                edit = edit_part.or(edit.take());
            }
        });
        edit
    }

    fn show(&self, ui: &mut Ui, outside: bool) -> Option<Edit> {
        ui.set_width(300.);
        ui.spacing_mut().item_spacing = egui::vec2(6., 4.);
        let mut change = None;
        if !outside {
            if let Some(rgb) = plane::show(ui, self.items, self.drag) {
                change = Some(Edit::rgb(self.items, &rgb, self.drag));
            }
            ui.label("Hex colour");
            change = self.field(ui, "Hex", Input::Hex, 150.).or(change);
            change = self.row(ui, false).or(change);
        } else {
            ui.label("Outside the byte range. Edit the linear parts first.");
        }
        self.row(ui, true).or(change)
    }
}

fn paint(ui: &Ui, response: &egui::Response, items: &[f64], mixed: bool) {
    let rect = response.rect;
    if mixed {
        ui.painter()
            .rect_filled(rect.shrink(1.), 3., tokens::BG_INPUT);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            MIXED,
            egui::FontId::proportional(crate::shell::theme::BODY_SIZE),
            tokens::TEXT_SECONDARY,
        );
    } else {
        let byte = |i| encode(items[i], false);
        let colour = Color32::from_rgba_unmultiplied(
            byte(0),
            byte(1),
            byte(2),
            encode(items.get(3).copied().unwrap_or(1.), true),
        );
        let visuals = ui.style().interact(response);
        let rect = rect.expand(visuals.expansion);
        let inside = rect.shrink(1.);
        if colour.is_opaque() {
            ui.painter()
                .rect_filled(inside, visuals.corner_radius - 1, colour);
        } else {
            egui::color_picker::show_color_at(ui.painter(), colour, inside);
            // Premultiplication loses the hidden RGB at zero opacity.
            ui.painter().rect_filled(
                inside.with_min_x(inside.center().x),
                0.,
                Color32::from_rgb(byte(0), byte(1), byte(2)),
            );
        }
        ui.painter().rect_stroke(
            rect,
            visuals.corner_radius,
            (1., visuals.bg_fill),
            egui::StrokeKind::Inside,
        );
    }
}

/// Show the swatch even when the colour lies outside the range of the picker.
pub(super) fn swatch(
    fields: &mut Fields<'_>,
    ui: &mut Ui,
    name: &str,
    items: &[f64],
    width: f32,
    mixed: &[bool],
    outside: bool,
) -> Option<Edit> {
    if !matches!(items.len(), 3 | 4) {
        return None;
    }
    let (_, response) =
        ui.allocate_exact_size(egui::vec2(width, tokens::FIELD_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ColorWell,
            ui.is_enabled(),
            format!("{name} picker"),
        )
    });
    let response = response.accessible_name(format!("{name} picker"));
    paint(ui, &response, items, mixed.contains(&true));
    if response.clicked() {
        fields.state.picker = Some(Uuid::new_v4());
    }
    let picker = Picker {
        items,
        mixed,
        drag: fields.state.picker,
    };
    Popup::menu(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| picker.show(ui, outside))?
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn req_editor_283_straight_srgb_round_trips_every_byte() {
        for n in 0..=255 {
            for alpha in [false, true] {
                assert_eq!(encode(decode(n, alpha), alpha), n);
            }
        }
        assert_eq!(hex(&[0.5; 4]), "#BCBCBC80");
        assert_eq!(hex(&[1., 0., 0., 0.]), "#FF000000");
        assert!((decode(10, false) - 10. / 255. / 12.92).abs() < 1e-12);
        assert!((decode(11, false) - 0.003_346_536).abs() < 1e-9);
    }

    #[test]
    fn req_editor_283_preserve_untouched_channels_and_reject_invalid_submissions() {
        let rgb = [0.123_456_789, 0.5, 0.25];
        let picker = Picker {
            items: &rgb,
            mixed: &[],
            drag: None,
        };
        for invalid in ["", "123", "#ffff", "##000000", "#000000ff", "00000g"] {
            assert!(picker.parse(Input::Hex, invalid).is_err());
        }
        assert!(picker.parse(Input::Byte(0), "+12").is_err());
        for invalid in ["-1", "1.5", "256", "NaN", ""] {
            assert!(picker.parse(Input::Byte(0), invalid).is_err());
            assert!(picker.parse(Input::Linear(0), invalid).is_err());
        }
        assert!(picker
            .parse(Input::Hex, &hex(&rgb).to_lowercase())
            .expect("hex")
            .is_none());
        assert!(picker
            .parse(Input::Byte(0), &encode(rgb[0], false).to_string())
            .expect("byte")
            .is_none());
        let edit = picker
            .parse(Input::Byte(1), "0")
            .expect("valid")
            .expect("edit");
        assert_eq!(edit.parts, [rgb[0], 0., rgb[2]]);
    }
}
