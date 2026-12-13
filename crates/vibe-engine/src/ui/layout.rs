//! Where the panel and the items of a menu are on the screen (REQ-UI-002).

use super::{Menu, MenuItem};

/// The height of a line, as a multiple of the size of the font. It is that of `vibe-text`.
const LINE_HEIGHT: f32 = 1.3;

/// A rectangle on the screen, in pixels from the top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl Rect {
    /// Whether a point is inside: on the left or top edge, or between the edges.
    #[must_use]
    pub fn contains(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    /// The rectangle as the renderer takes it: left, top, width and height.
    #[must_use]
    pub fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.width, self.height]
    }
}

/// The size of the screen and the scale of the display, which a layout depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenArea {
    /// The width and the height, in pixels.
    pub size: [u32; 2],
    /// How many pixels one unit of the window size is.
    pub scale: f32,
}

/// Where the panel and each item of a menu are, in pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuLayout {
    /// The panel, around all items.
    pub panel: Rect,
    /// Each item, in the order of the items.
    pub items: Vec<Rect>,
}

impl MenuLayout {
    /// The layout of a menu on a screen.
    ///
    /// The items are in one column, each as wide as a button. A button is as high as the
    /// look says, a label as high as its lines. The panel is around them with the padding,
    /// at the place of the menu. Every edge is on a whole pixel.
    #[must_use]
    pub fn of(menu: &Menu, screen: ScreenArea) -> Self {
        let look = &menu.look;
        let scale = if screen.scale.is_finite() && screen.scale > 0.0 {
            screen.scale
        } else {
            1.0
        };
        let units = |length: f32| (length.max(0.0) * scale).round();
        let heights: Vec<f32> = menu
            .items
            .iter()
            .map(|item| height_of(menu, item))
            .collect();
        let heights: Vec<f32> = heights.into_iter().map(units).collect();
        let (padding, gap, width) = (units(look.padding), units(look.gap), units(look.button[0]));
        let gaps = gap * menu.items.len().saturating_sub(1) as f32;
        let size = [
            width + 2.0 * padding,
            heights.iter().sum::<f32>() + gaps + 2.0 * padding,
        ];
        let at = menu.place.fractions();
        let along = |axis: usize| {
            let free = screen.size[axis] as f32 - size[axis];
            (at[axis] * free + menu.offset[axis] * scale).round()
        };
        let panel = Rect {
            x: along(0),
            y: along(1),
            width: size[0],
            height: size[1],
        };
        let mut top = panel.y + padding;
        let items = heights.iter().map(|height| {
            let item = Rect {
                x: panel.x + padding,
                y: top,
                width,
                height: *height,
            };
            top += height + gap;
            item
        });
        let items = items.collect();
        Self { panel, items }
    }

    /// The number of the button under a point, if there is one. Labels and the panel are no
    /// buttons.
    #[must_use]
    pub fn button_at(&self, menu: &Menu, point: [f32; 2]) -> Option<usize> {
        let mut items = self.items.iter().zip(&menu.items).enumerate();
        let hit =
            items.find(|(_, (rect, item))| item.button_name().is_some() && rect.contains(point));
        hit.map(|(index, _)| index)
    }
}

/// The height of an item, in the units of the window size.
fn height_of(menu: &Menu, item: &MenuItem) -> f32 {
    match item {
        MenuItem::Button { .. } => menu.look.button[1],
        MenuItem::Label { text } => {
            let lines = text.split('\n').count().max(1) as f32;
            lines * menu.look.label_size * LINE_HEIGHT
        }
    }
}
