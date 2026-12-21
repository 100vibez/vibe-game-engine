//! The markers of the entities that the picture does not show, drawn over it with the egui
//! painter: the icon of the entity's kind on a disc of the kind's colour (REQ-EDITOR-147), the
//! kind and its icon being those of the Hierarchy (REQ-EDITOR-110).
//!
//! Only an entity that draws nothing and holds nothing that draws has one ([`rule`],
//! REQ-EDITOR-149). A marker is smaller and fainter far away, and dimmed where the scene hides
//! it ([`look`], REQ-EDITOR-157). The Gizmos menu hides groups of them and sets the size of
//! their icons (REQ-EDITOR-158). A marker is not part of the scene.

mod chooser;
mod layout;
mod link;
pub(in crate::shell) use chooser::Chooser;
mod look;
mod rule;

pub use link::{DrawnMarker, MarkerLink};

use uuid::Uuid;

use crate::session::{EditorSession, Look, Visible};
use crate::shell::hierarchy::Kind;
use crate::shell::theme::icon_font;
use crate::shell::theme::tokens::{BG_BASE, TEXT_ON_KIND};

use super::{View, SELECTION_COLOUR};

/// The size of the icon on the disc at full size, in points.
const ICON_SIZE: f32 = 14.0;
/// The width of the dark ring around the disc, which keeps it apart from a bright picture.
const OUTLINE: f32 = 1.5;
/// The width of the ring of a selected marker.
const SELECTION_RING: f32 = 2.0;

/// A marker of this frame.
struct Marker {
    drawn: DrawnMarker,
    kind: Kind,
    selected: bool,
    depth: f32,
    ordinal: usize,
    opacity: f32,
}

/// Geometry shared by picking and painting within one frame.
pub(super) struct Frame {
    items: Vec<Marker>,
    layout: layout::Layout,
}

impl Frame {
    pub(super) fn new(
        view: &View,
        session: &EditorSession,
        link: &mut MarkerLink,
        controls: &[egui::Rect],
    ) -> Self {
        let mut items = markers(view, session, link);
        items.sort_by(|a, b| {
            a.depth
                .total_cmp(&b.depth)
                .then_with(|| b.ordinal.cmp(&a.ordinal))
                .then_with(|| a.drawn.entity.cmp(&b.drawn.entity))
        });
        let layout = layout::Layout::new(&items, view, session, controls);
        // Only painted discs participate in ADR-0101, still farthest first.
        link.drawn = layout
            .singles
            .iter()
            .rev()
            .map(|&i| items[i].drawn)
            .collect();
        Self { items, layout }
    }

    pub(super) fn paint(&self, ui: &mut egui::Ui, pane: &egui::Response, session: &EditorSession) {
        let painter = ui.painter_at(pane.rect);
        for &i in self.layout.singles.iter().rev() {
            paint_marker(&painter, &self.items[i]);
        }
        for badge in &self.layout.badges {
            badge.paint(ui, pane.id, &self.items, session);
        }
    }

    pub(super) fn interact(
        &self,
        pane: &egui::Response,
        session: &mut EditorSession,
        state: &mut super::ViewportState,
        allow_click: bool,
    ) -> bool {
        state.chooser.interact(
            pane,
            &self.items,
            &self.layout.badges,
            session,
            allow_click,
            &mut state.menu,
        )
    }
}

impl layout::Badge {
    fn id(&self, pane: egui::Id, items: &[Marker]) -> egui::Id {
        pane.with(("marker_stack", items[self.members[0]].drawn.entity))
    }

    fn paint(&self, ui: &mut egui::Ui, pane: egui::Id, items: &[Marker], session: &EditorSession) {
        use egui::{Color32, FontId, Role, StrokeKind, WidgetInfo};
        let count = self.members.len();
        let enabled = self
            .members
            .iter()
            .any(|&i| session.is_selectable_in_viewport(items[i].drawn.entity));
        let selected = self.members.iter().any(|&i| items[i].selected);
        let id = self.id(pane, items);
        let response = ui.interact(self.rect, id, egui::Sense::focusable_noninteractive());
        let name = format!("{count} viewport markers");
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &name));
        let painter = ui.painter();
        let edge = if selected {
            SELECTION_COLOUR
        } else {
            Color32::WHITE
        };
        painter.rect(self.rect, 5.0, BG_BASE, (2.0, edge), StrokeKind::Inside);
        if response.has_focus() {
            painter.rect_stroke(
                self.rect.shrink(3.0),
                2.0,
                (1.0, Color32::WHITE),
                StrokeKind::Inside,
            );
        }
        let text = if count > 99 {
            "99+".to_owned()
        } else {
            count.to_string()
        };
        painter.text(
            self.rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::proportional(13.0),
            Color32::WHITE,
        );
    }
}

/// Only the painted part of an isolated marker can be hit.
pub(super) fn under(point: egui::Pos2, session: &EditorSession, link: &MarkerLink) -> Vec<Uuid> {
    link.drawn
        .iter()
        .filter(|m| {
            let rings = (m.radius / look::RADIUS).max(0.75);
            let extra = if session.selection().contains(&m.entity) {
                SELECTION_RING
            } else {
                0.0
            };
            point.distance(m.centre) <= m.radius + (OUTLINE + extra) * rings
        })
        .map(|m| m.entity)
        .collect()
}

/// The markers of the entities that the viewport shows, whose group the Gizmos menu shows,
/// that are in the pane, in front of the camera, and not faded out.
fn markers(view: &View, session: &EditorSession, link: &MarkerLink) -> Vec<Marker> {
    let Some(document) = session.active_document() else {
        return Vec::new();
    };
    let shown = &session.preferences.markers;
    let types = session.component_types();
    let lineages = session.lineages();
    let selection = session.selection();
    let visible = session.visible_entities();
    let direction = view.ray(view.rect.center()).direction;
    let marker = |(ordinal, entity): (usize, &Visible)| {
        let Look::Marker = entity.look else {
            return None;
        };
        let data = document.get_entity(entity.id)?;
        let kind = Kind::of(data, types);
        let lineage = lineages.get(&entity.id).copied().unwrap_or_default();
        if !rule::has_marker(data, kind, lineage) || !shown.shows(rule::group_of(data, kind)) {
            return None;
        }
        let position = entity.place.w_axis.truncate();
        let centre = view.project(position)?;
        let orthographic = view.orthographic_distance.is_some();
        let sized = look::at_distance(view.size_distance(position), orthographic);
        let opacity = look::behind(sized.opacity, link.hidden(entity.id));
        let drawn = DrawnMarker {
            entity: entity.id,
            position,
            centre,
            radius: look::RADIUS * sized.scale * shown.size.factor(),
        };
        let on_screen = overlaps(view.rect, &drawn);
        (on_screen && sized.opacity >= look::INVISIBLE).then(|| Marker {
            drawn,
            kind,
            selected: selection.contains(&entity.id),
            ordinal,
            depth: (position - view.camera_position).dot(direction),
            opacity,
        })
    };
    visible.iter().enumerate().filter_map(marker).collect()
}

fn overlaps(rect: egui::Rect, disc: &DrawnMarker) -> bool {
    rect.is_positive() && rect.distance_to_pos(disc.centre) < disc.radius
}

fn paint_marker(painter: &egui::Painter, marker: &Marker) {
    let (centre, radius) = (marker.drawn.centre, marker.drawn.radius);
    let (icon, colour) = (marker.kind.icon(), marker.kind.colour());
    let faded = |colour: egui::Color32| colour.gamma_multiply(marker.opacity);
    // The icon follows the disc; the rings stay thick enough to be seen.
    let scale = radius / look::RADIUS;
    let rings = marker.rings();
    let (outline, ring) = (OUTLINE * rings, SELECTION_RING * rings);
    if marker.selected {
        let selection = faded(SELECTION_COLOUR);
        painter.circle_stroke(centre, radius + outline + ring / 2.0, (ring, selection));
    }
    painter.circle_filled(centre, radius + outline, faded(BG_BASE));
    painter.circle_filled(centre, radius, faded(colour));
    painter.text(
        centre,
        egui::Align2::CENTER_CENTER,
        icon,
        icon_font(ICON_SIZE * scale, true),
        faded(TEXT_ON_KIND),
    );
}

#[cfg(test)]
mod tests;
