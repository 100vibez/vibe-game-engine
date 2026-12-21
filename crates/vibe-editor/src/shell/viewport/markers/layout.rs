//! Layout in points. Indices always refer to the current frame's ordered candidates.
use egui::{vec2, Pos2, Rect};

use super::super::{gizmo, gizmo_2d, View};
use super::{Marker, OUTLINE, SELECTION_RING};
use crate::session::EditorSession;

const GAP: f32 = 2.0;

impl Marker {
    pub(super) fn rings(&self) -> f32 {
        (self.drawn.radius / super::look::RADIUS).max(0.75)
    }

    fn disc(&self) -> f32 {
        self.drawn.radius + OUTLINE * self.rings()
    }

    fn reach(&self) -> f32 {
        self.disc() + SELECTION_RING * self.rings()
    }

    fn joins(&self, other: &Self) -> bool {
        self.drawn.centre.distance(other.drawn.centre) < self.reach() + other.reach() + GAP
    }
}

#[derive(PartialEq, Clone)]
pub(super) struct Badge {
    pub(super) rect: Rect,
    pub(super) members: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Layout {
    pub(super) singles: Vec<usize>,
    pub(super) badges: Vec<Badge>,
}

/// Flood each connected component, then restore the near-first order within it.
fn groups(items: &[Marker]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; items.len()];
    let mut result = Vec::new();
    for start in 0..items.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        result.push(component(start, items, &mut seen));
    }
    result
}

fn component(start: usize, items: &[Marker], seen: &mut [bool]) -> Vec<usize> {
    let mut group = vec![start];
    let mut cursor = 0;
    while cursor < group.len() {
        let from = &items[group[cursor]];
        for i in start + 1..items.len() {
            if !seen[i] && from.joins(&items[i]) {
                seen[i] = true;
                group.push(i);
            }
        }
        cursor += 1;
    }
    group.sort_unstable();
    group
}

struct Space<'a> {
    pane: Rect,
    controls: &'a [Rect],
    pivot: Option<Pos2>,
    square: Option<Rect>,
}

impl Space<'_> {
    fn covers_pivot(&self, items: &[Marker], group: &[usize]) -> bool {
        let Some(p) = self.pivot else {
            return false;
        };
        group
            .iter()
            .any(|&i| items[i].drawn.centre.distance(p) <= items[i].disc())
    }

    fn fits(&self, marker: &Marker) -> bool {
        let p = marker.drawn.centre;
        let reach = marker.reach();
        self.pane.shrink(reach).contains(p)
            && self
                .controls
                .iter()
                .all(|rect| rect.distance_to_pos(p) >= reach + GAP)
            && self
                .square
                .is_none_or(|square| square.distance_to_pos(p) > reach)
    }

    fn clear(&self, rect: Rect) -> bool {
        self.pane.contains_rect(rect)
            && self.pivot.is_none_or(|p| !rect.contains(p))
            && self.square.is_none_or(|r| !r.intersects(rect))
            && self.controls.iter().all(|r| apart(rect, *r))
    }
}

fn apart(a: Rect, b: Rect) -> bool {
    let distance = (a.min - b.max).max(b.min - a.max).max(egui::Vec2::ZERO);
    distance.length() >= GAP
}

impl Layout {
    pub(super) fn new(
        items: &[Marker],
        view: &View,
        session: &EditorSession,
        controls: &[Rect],
    ) -> Self {
        let pivot = gizmo::centre(view, session);
        let square = gizmo_2d::has_centre(session.gizmo_mode, session.camera.two_d);
        let space = Space {
            pane: view.rect.shrink(GAP),
            controls,
            pivot,
            square: pivot.filter(|_| square).map(gizmo_2d::square),
        };
        let bounds = std::cell::LazyCell::new(|| gizmo::handle_bounds(view, session));
        Self::place(items, &space, |rect| {
            bounds.iter().any(|r| r.intersects(rect))
        })
    }

    fn place(items: &[Marker], space: &Space<'_>, handle: impl Fn(Rect) -> bool) -> Self {
        let mut layout = Layout::default();
        let mut stacks = Vec::new();
        for group in groups(items) {
            if space.covers_pivot(items, &group) {
                continue;
            }
            if group.len() > 1 {
                stacks.push(group);
            } else if space.fits(&items[group[0]]) {
                layout.singles.push(group[0]);
            }
        }
        for members in stacks {
            let anchor =
                |&i: &usize| Rect::from_center_size(items[i].drawn.centre, vec2(36.0, 24.0));
            let fits = |r: &Rect| space.clear(*r) && layout.free(items, *r) && !handle(*r);
            if let Some(rect) = members.iter().map(anchor).find(fits) {
                layout.badges.push(Badge { rect, members });
            }
        }
        layout
    }

    fn free(&self, items: &[Marker], rect: Rect) -> bool {
        self.singles.iter().all(|&i| {
            let m = &items[i];
            rect.distance_to_pos(m.drawn.centre) >= m.reach() + GAP
        }) && self.badges.iter().all(|b| apart(b.rect, rect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::hierarchy::Kind;
    use crate::shell::DrawnMarker;
    use egui::pos2;

    fn item(x: f32) -> Marker {
        Marker {
            drawn: DrawnMarker {
                entity: uuid::Uuid::nil(),
                position: glam::Vec3::ZERO,
                centre: pos2(x, 50.0),
                radius: 11.0,
            },
            kind: Kind::Lamp,
            selected: false,
            depth: 0.0,
            opacity: 1.0,
            ordinal: 0,
        }
    }

    fn space() -> Space<'static> {
        Space {
            pane: Rect::from_min_max(pos2(2.0, 2.0), pos2(298.0, 98.0)),
            controls: &[],
            pivot: None,
            square: None,
        }
    }

    #[test]
    fn req_editor_286_chain_stops_at_exactly_two_points() {
        let items = [item(35.0), item(95.0), item(65.0), item(126.0)];
        assert_eq!(groups(&items), [vec![0, 1, 2], vec![3]]);
        let layout = Layout::place(&items, &space(), |_| false);
        assert_eq!(layout.singles, [3]);
        assert_eq!(layout.badges[0].rect.center(), pos2(35.0, 50.0));
    }

    #[test]
    fn req_editor_286_member_centres_only_and_pivot_suppresses_every_member() {
        let items = [item(10.0), item(36.0), item(66.0)];
        let mut s = space();
        let layout = Layout::place(&items, &s, |r| r.center().x == 36.0);
        assert_eq!(layout.badges[0].rect.center(), pos2(66.0, 50.0));
        s.pivot = Some(pos2(10.0, 50.0));
        assert!(Layout::place(&items, &s, |_| false).badges.is_empty());
    }

    #[test]
    fn req_editor_286_isolated_disc_has_priority_over_a_nearby_badge() {
        let items = [item(50.0), item(50.0), item(81.0)];
        let layout = Layout::place(&items, &space(), |_| false);
        assert_eq!(layout.singles, [2]);
        assert!(layout.badges.is_empty());
    }
}
