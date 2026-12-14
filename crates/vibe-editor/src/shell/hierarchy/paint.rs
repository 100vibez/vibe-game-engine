//! How a row of the tree looks in each of its states (REQ-EDITOR-111).

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, FontId, Painter, Rect};

use super::super::icons;
use super::super::theme::{self, tokens};
use super::row::Layout;
use super::rows::{self, Flag, Row};

/// How much of its colour the icon of a disabled entity keeps.
const DIMMED_ICON: f32 = 0.45;

/// The state of a row that its background shows.
pub(super) struct Look {
    /// Its place in the rows: every second row has a stripe.
    pub index: usize,
    pub selected: bool,
    pub hovered: bool,
    /// Whether the pane has the focus.
    pub focused: bool,
}

/// The fill of the row over the full width, and the bar of the accent of a selected row.
pub(super) fn background(painter: &Painter, layout: &Layout, look: &Look) {
    let rect = layout.row;
    let fill = if look.selected && look.focused {
        tokens::SELECTION
    } else if look.selected {
        tokens::SELECTION_INACTIVE
    } else if look.hovered {
        tokens::BG_HOVER
    } else if look.index % 2 == 1 {
        tokens::BG_STRIPE
    } else {
        return;
    };
    painter.rect_filled(rect, 0.0, fill);
    if look.selected {
        let bar = if look.focused {
            tokens::ACCENT
        } else {
            tokens::LINE_STRONG
        };
        let width = egui::vec2(tokens::SPACE_2, rect.height());
        painter.rect_filled(Rect::from_min_size(rect.min, width), 0.0, bar);
    }
}

/// The caret of a row with children: down when they are shown, right when they are not.
pub(super) fn caret(painter: &Painter, rect: Rect, expanded: bool, hovered: bool) {
    let glyph = if expanded {
        icons::COLLAPSE
    } else {
        icons::EXPAND
    };
    let colour = if hovered {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    painter.text(rect.center(), Align2::CENTER_CENTER, glyph, font, colour);
}

/// The icon of the entity's kind and its name, both dimmed when the entity is disabled or
/// is shown only because something under it matches the search.
pub(super) fn icon_and_name(painter: &Painter, row: &Row, layout: &Layout, search: &str) {
    let dimmed = !row.enabled || !row.matches;
    let colour = row.kind.colour();
    let colour = if dimmed {
        colour.gamma_multiply(DIMMED_ICON)
    } else {
        colour
    };
    let font = theme::icon_font(tokens::ICON_SIZE, false);
    let centre = layout.icon.center();
    painter.text(centre, Align2::CENTER_CENTER, row.kind.icon(), font, colour);
    let text = if dimmed {
        tokens::TEXT_DISABLED
    } else {
        tokens::TEXT_PRIMARY
    };
    let job = name_job(&row.name, search, text, layout.name.width());
    let galley = painter.layout_job(job);
    let top = layout.name.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(layout.name.left(), top), galley, text);
}

/// The name on one line, cut with an ellipsis to `width`. The part that matches the search
/// is in the semibold weight.
fn name_job(name: &str, search: &str, colour: Color32, width: f32) -> LayoutJob {
    let regular = TextFormat::simple(FontId::proportional(theme::BODY_SIZE), colour);
    let bold = TextFormat::simple(FontId::new(theme::BODY_SIZE, theme::semibold()), colour);
    let mut job = LayoutJob::default();
    match matched_range(name, search) {
        Some((start, end)) => {
            job.append(&name[..start], 0.0, regular.clone());
            job.append(&name[start..end], 0.0, bold);
            job.append(&name[end..], 0.0, regular);
        }
        None => job.append(name, 0.0, regular),
    }
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// Where in `name` the search is, when it is there and the name has the same length in
/// lower case, so that the place can be shown.
fn matched_range(name: &str, search: &str) -> Option<(usize, usize)> {
    if search.is_empty() || !rows::name_matches(name, search) {
        return None;
    }
    let lower = name.to_lowercase();
    if lower.len() != name.len() {
        return None;
    }
    let start = lower.find(search)?;
    let end = start + search.len();
    (name.is_char_boundary(start) && name.is_char_boundary(end)).then_some((start, end))
}

/// The eye or the lock of a row.
pub(super) struct Toggle {
    /// The name of the toggle, for its id.
    pub name: &'static str,
    pub flag: Flag,
    /// The icon when the flag is off, and when it is set.
    icons: (char, char),
    /// The verbs of the toggle: to set the flag, and to clear it.
    verbs: (&'static str, &'static str),
    /// What the tooltip says when the flag is off, set on the entity, or set above it.
    tips: [&'static str; 3],
}

impl Toggle {
    pub(super) fn eye(row: &Row) -> Self {
        Self {
            name: "hierarchy_eye",
            flag: row.hidden,
            icons: (icons::VISIBLE, icons::HIDDEN),
            verbs: ("Hide", "Show"),
            tips: [
                "Hide in the viewport",
                "Hidden in the viewport. Click to show",
                "Hidden in the viewport with its parent",
            ],
        }
    }

    pub(super) fn lock(row: &Row) -> Self {
        Self {
            name: "hierarchy_lock",
            flag: row.locked,
            icons: (icons::UNLOCKED, icons::LOCKED),
            verbs: ("Lock", "Unlock"),
            tips: [
                "Lock: a click in the viewport does not select it",
                "Locked in the viewport. Click to unlock",
                "Locked in the viewport with its parent",
            ],
        }
    }

    /// What a click does, as a verb: the accessible name of the toggle starts with it.
    pub(super) fn verb(&self) -> &'static str {
        if self.flag == Flag::On {
            self.verbs.1
        } else {
            self.verbs.0
        }
    }

    pub(super) fn tooltip(&self) -> &'static str {
        match self.flag {
            Flag::Off => self.tips[0],
            Flag::On => self.tips[1],
            Flag::Above => self.tips[2],
        }
    }
}

/// Draws a toggle. A flag that is set is brighter than one that only shows under the
/// pointer; one set above the entity is fainter.
pub(super) fn toggle(
    painter: &Painter,
    rect: Rect,
    toggle: &Toggle,
    hovered: bool,
    row_shown: bool,
) {
    let glyph = if toggle.flag == Flag::Off {
        toggle.icons.0
    } else {
        toggle.icons.1
    };
    let colour = match toggle.flag {
        _ if hovered => tokens::TEXT_PRIMARY,
        Flag::On => tokens::TEXT_PRIMARY,
        Flag::Above if !row_shown => tokens::TEXT_DISABLED,
        Flag::Above | Flag::Off => tokens::TEXT_SECONDARY,
    };
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    painter.text(rect.center(), Align2::CENTER_CENTER, glyph, font, colour);
}
