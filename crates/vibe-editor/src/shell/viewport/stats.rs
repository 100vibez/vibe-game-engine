//! The statistics of the viewport, measured from the running editor (REQ-EDITOR-146), and the
//! pill of messages about the picture (REQ-EDITOR-140, criterion 7).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use egui::{Pos2, Rect, Ui};

use crate::session::EditorSession;
use crate::shell::theme::tokens::{BG_RAISED, LINE_SUBTLE, RADIUS_MENU, SCRIM, TEXT_PRIMARY};
use crate::shell::theme::{BODY_SIZE, MONO_SIZE};

use super::controls::MARGIN;

/// How long the frames that the frame rate counts go back.
const WINDOW: Duration = Duration::from_secs(1);
/// The padding inside the box of the statistics and the pill of messages.
const PADDING: egui::Vec2 = egui::vec2(10.0, 6.0);

/// What the window measures for the statistics of the viewport.
#[derive(Debug, Default, Clone)]
pub struct ViewportStats {
    /// The draw calls of the last picture of the scene, as the renderer counted them.
    pub draw_calls: u64,
    /// The triangles of the last picture of the scene, as the renderer counted them.
    pub triangles: u64,
    /// The GPU and the backend the editor draws with, as "Apple M5 · Metal".
    pub adapter: String,
    /// When the frames of the last second were presented.
    presented: VecDeque<Instant>,
}

impl ViewportStats {
    /// Notes that a frame was presented at `at`.
    pub fn frame_presented(&mut self, at: Instant) {
        self.presented.push_back(at);
        while let Some(&first) = self.presented.front() {
            if at.duration_since(first) <= WINDOW {
                break;
            }
            self.presented.pop_front();
        }
    }

    /// The frames per second and the mean time between them over the last second, in
    /// milliseconds. `None` before two frames were presented.
    #[must_use]
    pub fn frame_rate(&self) -> Option<(f32, f32)> {
        let (first, last) = (self.presented.front()?, self.presented.back()?);
        let intervals = self.presented.len().checked_sub(1).filter(|&n| n > 0)?;
        let span = last.duration_since(*first).as_secs_f32();
        if span <= 0.0 {
            return None;
        }
        let interval = span / intervals as f32;
        Some((1.0 / interval, interval * 1000.0))
    }
}

/// A count as it is written: 1234 as "1,234".
fn count(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// The lines of the statistics.
#[must_use]
pub(super) fn lines(stats: &ViewportStats, session: &EditorSession, size: [u32; 2]) -> [String; 3] {
    let rate = stats.frame_rate().map_or_else(
        || "-- fps".to_string(),
        |(fps, ms)| format!("{fps:.0} fps  {ms:.1} ms"),
    );
    let entities = session
        .active_document()
        .map_or(0, |scene| scene.entities.len());
    let work = format!(
        "{} entities  {} draw calls  {} triangles",
        count(entities as u64),
        count(stats.draw_calls),
        count(stats.triangles)
    );
    let adapter = if stats.adapter.is_empty() {
        "no GPU"
    } else {
        &stats.adapter
    };
    let picture = format!("{} × {}  {adapter}", size[0], size[1]);
    [rate, work, picture]
}

/// The lines of the statistics while the game plays in the Viewport: the frames of the game
/// that were shown, and those of the editor, the size and the GPU (REQ-EDITOR-253).
#[must_use]
pub(super) fn game_lines(
    game: &ViewportStats,
    editor: &ViewportStats,
    size: [u32; 2],
) -> [String; 3] {
    let rate = |stats: &ViewportStats| {
        stats.frame_rate().map_or_else(
            || "--".to_string(),
            |(fps, ms)| format!("{fps:.0} fps  {ms:.1} ms"),
        )
    };
    let adapter = if editor.adapter.is_empty() {
        "no GPU"
    } else {
        &editor.adapter
    };
    [
        format!("Game {}", rate(game)),
        format!("Editor {}", rate(editor)),
        format!("{} × {}  {adapter}", size[0], size[1]),
    ]
}

/// Draws the statistics at the bottom left of the pane `rect`, each line a label that
/// assistive technology can read. Returns the rectangle they cover.
pub(super) fn show(ui: &mut Ui, rect: Rect, lines: &[String; 3]) -> Rect {
    let font = egui::FontId::monospace(MONO_SIZE);
    let galleys: Vec<_> = lines
        .iter()
        .map(|line| {
            ui.painter()
                .layout_no_wrap(line.clone(), font.clone(), TEXT_PRIMARY)
        })
        .collect();
    // Reserve room for rate changes without moving a neighbouring badge.
    let rate_width = ui
        .painter()
        .layout_no_wrap(
            "99999 fps  9999.9 ms".to_owned(),
            font.clone(),
            TEXT_PRIMARY,
        )
        .size()
        .x;
    let width = galleys
        .iter()
        .map(|galley| galley.size().x)
        .fold(rate_width, f32::max);
    let height: f32 = galleys.iter().map(|galley| galley.size().y).sum();
    let size = egui::vec2(width, height) + 2.0 * PADDING;
    let corner = Pos2::new(rect.left() + MARGIN, rect.bottom() - MARGIN - size.y);
    let area = Rect::from_min_size(corner, size);
    ui.painter_at(rect).rect_filled(area, RADIUS_MENU, SCRIM);
    let mut at = area.min + PADDING;
    for (line, galley) in lines.iter().zip(galleys) {
        let place = Rect::from_min_size(at, galley.size());
        let text = egui::RichText::new(line)
            .font(font.clone())
            .color(TEXT_PRIMARY);
        ui.put(place, egui::Label::new(text).selectable(false).extend());
        at.y += galley.size().y;
    }
    area
}

/// Draws `text` in a pill at the bottom centre of the pane `rect`, above `below` when it
/// would cover it.
pub(super) fn message(ui: &mut Ui, rect: Rect, text: &str, below: Option<Rect>) -> Rect {
    let font = egui::FontId::proportional(BODY_SIZE);
    let wrap = (rect.width() - 4.0 * MARGIN).max(80.0);
    let galley = ui
        .painter()
        .layout(text.to_owned(), font, TEXT_PRIMARY, wrap);
    let size = galley.size() + 2.0 * PADDING;
    let mut bottom = rect.bottom() - MARGIN;
    let place = |bottom: f32| {
        Rect::from_min_size(
            Pos2::new(rect.center().x - size.x / 2.0, bottom - size.y),
            size,
        )
    };
    if let Some(below) = below.filter(|below| below.intersects(place(bottom))) {
        bottom = below.top() - MARGIN;
    }
    let area = place(bottom);
    let painter = ui.painter_at(rect);
    painter.rect(
        area,
        RADIUS_MENU,
        BG_RAISED,
        (1.0, LINE_SUBTLE),
        egui::StrokeKind::Inside,
    );
    // A label, so that the text can be found by assistive technology.
    let inner = area.shrink2(PADDING);
    let label = egui::Label::new(egui::RichText::new(text).color(TEXT_PRIMARY)).selectable(false);
    ui.put(inner, label);
    area
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_146_the_frame_rate_is_measured_over_the_last_second() {
        let mut stats = ViewportStats::default();
        let start = Instant::now();
        assert_eq!(stats.frame_rate(), None);
        stats.frame_presented(start);
        assert_eq!(stats.frame_rate(), None);
        for frame in 1..=120 {
            stats.frame_presented(start + Duration::from_millis(frame * 10));
        }
        let (fps, ms) = stats.frame_rate().expect("measured");
        assert!((fps - 100.0).abs() < 0.5, "{fps}");
        assert!((ms - 10.0).abs() < 0.05, "{ms}");
        assert!(stats.presented.len() <= 101);
    }

    #[test]
    fn req_editor_146_counts_have_separators() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1234), "1,234");
        assert_eq!(count(1_234_567), "1,234,567");
    }
}
