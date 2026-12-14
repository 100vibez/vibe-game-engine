//! What each pane draws.

use egui_tiles::{Behavior, SimplificationOptions, TileId, UiResponse};

use crate::session::EditorSession;

use super::assets::{self, AssetsState};
use super::hierarchy::{self, HierarchyState};
use super::inspector::{self, InspectorState};
use super::viewport::{self, ViewportState};
use super::{console, ConsoleLog, Pane, ViewportLink};

pub(super) struct PaneBehavior<'a> {
    pub session: &'a mut EditorSession,
    pub viewport: &'a mut ViewportLink,
    pub viewport_state: &'a mut ViewportState,
    pub hierarchy: &'a mut HierarchyState,
    pub assets: &'a mut AssetsState,
    pub inspector: &'a mut InspectorState,
    pub console: &'a mut ConsoleLog,
}

impl Behavior<Pane> for PaneBehavior<'_> {
    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        use super::theme::ic;
        let glyph = match pane {
            Pane::Hierarchy => ic::HIERARCHY,
            Pane::Viewport => ic::VIEWPORT,
            Pane::Inspector => ic::INSPECTOR,
            Pane::Assets => ic::ASSETS,
            Pane::Console => ic::CONSOLE,
        };
        let colour = super::theme::TEXT_2;
        super::theme::icon_text(glyph, pane.title(), 12.5, colour, colour).into()
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        30.0
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        4.0
    }

    fn tab_title_spacing(&self, _visuals: &egui::Visuals) -> f32 {
        12.0
    }

    fn tab_bar_color(&self, _visuals: &egui::Visuals) -> egui::Color32 {
        super::theme::BG_BASE
    }

    fn tab_bg_color(
        &self,
        _visuals: &egui::Visuals,
        _tiles: &egui_tiles::Tiles<Pane>,
        _tile_id: TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            super::theme::BG_PANEL
        } else {
            egui::Color32::TRANSPARENT
        }
    }

    fn tab_outline_stroke(
        &self,
        _visuals: &egui::Visuals,
        _tiles: &egui_tiles::Tiles<Pane>,
        _tile_id: TileId,
        _state: &egui_tiles::TabState,
    ) -> egui::Stroke {
        egui::Stroke::NONE
    }

    fn tab_bar_hline_stroke(&self, _visuals: &egui::Visuals) -> egui::Stroke {
        egui::Stroke::NONE
    }

    fn tab_text_color(
        &self,
        _visuals: &egui::Visuals,
        _tiles: &egui_tiles::Tiles<Pane>,
        _tile_id: TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            super::theme::TEXT
        } else {
            super::theme::TEXT_3
        }
    }

    fn resize_stroke(
        &self,
        ui: &egui::Ui,
        resize_id: egui::Id,
        state: egui::HighlightState,
    ) -> egui::Stroke {
        let idle = egui::Stroke::new(4.0, super::theme::BG_BASE);
        ui.resize_line_stroke(resize_id, state, idle)
    }

    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, super::theme::BG_PANEL);
        match pane {
            Pane::Viewport => viewport::show(ui, self.session, self.viewport, self.viewport_state),
            Pane::Console => console::show(ui, self.console),
            Pane::Hierarchy => hierarchy::show(ui, self.session, self.hierarchy),
            Pane::Inspector => inspector::show(ui, self.session, self.inspector),
            Pane::Assets => assets::show(ui, self.session, self.assets),
        }
        UiResponse::None
    }

    /// Every pane keeps its tab, so that it has a title and a handle to drag it by.
    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..SimplificationOptions::default()
        }
    }
}
