//! Where the panel and the items of a menu are on the screen (REQ-UI-002), and where the
//! pixels that it is laid out in are in the window (REQ-UI-008).

use vibe_renderer::FixedView;

use super::{Menu, MenuTexts, MenuUnits};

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

/// What a menu is laid out in, and where that is in the window.
///
/// A menu in [`MenuUnits::Window`] is laid out in the window, at the scale of the display. One
/// in [`MenuUnits::ViewPixels`] is laid out in the fixed view of the game, at a scale of 1, and
/// shown with the view: each of its pixels a square of `factor` pixels of the window, from
/// `corner` (REQ-UI-008).
///
/// ```
/// use vibe_engine::renderer::FixedView;
/// use vibe_engine::ui::{MenuArea, MenuLayout, MenuUnits, Rect, ScreenArea};
///
/// let window = ScreenArea { size: [1920, 1080], scale: 1.0 };
/// let area = MenuArea::of(MenuUnits::ViewPixels, window, Some(FixedView::new(480, 270)));
/// assert_eq!((area.screen.size, area.factor), ([480, 270], 4.0));
/// let pixel = Rect { x: 10.0, y: 20.0, width: 1.0, height: 1.0 };
/// assert_eq!(area.to_window(pixel), Rect { x: 40.0, y: 80.0, width: 4.0, height: 4.0 });
/// assert_eq!(area.from_window([42.0, 81.0]), [10.5, 20.25]);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuArea {
    /// The size that the menu is laid out in, in its own pixels, and the scale of the lengths
    /// of its look: the window, or the view at a scale of 1.
    pub screen: ScreenArea,
    /// Where the top left corner of that area is in the window, in pixels.
    pub corner: [f32; 2],
    /// How many pixels of the window one pixel of the area is, in each direction.
    pub factor: f32,
}

impl MenuArea {
    /// The area of a menu in `units`, in a window of this size and scale of the display, with
    /// the fixed view of the game if it has one. Without a fixed view, a menu in the pixels of
    /// the view is laid out in the window.
    #[must_use]
    pub fn of(units: MenuUnits, window: ScreenArea, view: Option<FixedView>) -> Self {
        let Some(view) = view.filter(|_| units == MenuUnits::ViewPixels) else {
            return Self::window(window);
        };
        let size = (window.size[0], window.size[1]);
        let corner = view.corner(size);
        Self {
            screen: ScreenArea {
                size: [view.width.max(1), view.height.max(1)],
                scale: 1.0,
            },
            corner: [corner.x, corner.y],
            factor: view.factor(size),
        }
    }

    /// The window itself.
    #[must_use]
    pub fn window(screen: ScreenArea) -> Self {
        Self {
            screen,
            corner: [0.0; 2],
            factor: 1.0,
        }
    }

    /// A point of the window, in pixels of the area.
    #[must_use]
    pub fn from_window(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [left, top] = self.corner;
        [(x - left) / self.factor, (y - top) / self.factor]
    }

    /// A rectangle of the area, in pixels of the window.
    #[must_use]
    pub fn to_window(&self, rect: Rect) -> Rect {
        Rect {
            x: self.corner[0] + rect.x * self.factor,
            y: self.corner[1] + rect.y * self.factor,
            width: rect.width * self.factor,
            height: rect.height * self.factor,
        }
    }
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
    /// The layout of a menu on a screen, with its texts measured by `texts`.
    ///
    /// The items are in one column of rows. A row is as wide as a button of the look, or as
    /// the widest text of the menu if that is wider, and at most the share of the width of
    /// the screen that the look gives ([`MenuLook::widest_row`](super::MenuLook)): a text
    /// that is wider is broken into lines. A button is as high as the look says, or as the
    /// lines of its text if the text was broken and they are higher; a label is as high as
    /// its lines. For a menu in the pixels of a fixed view, `screen` is that view, and the
    /// share is of its width. The panel is around the rows with the padding, at the place of the
    /// menu. Every edge is on a whole pixel.
    ///
    /// ```
    /// use vibe_engine::ui::{Menu, MenuLayout, MenuTexts, ScreenArea};
    ///
    /// let screen = ScreenArea { size: [1280, 720], scale: 1.0 };
    /// let mut texts = MenuTexts::new();
    /// let short = MenuLayout::of(&Menu::new().label("Paused"), screen, &mut texts);
    /// assert_eq!(short.items[0].width, 280.0);
    /// let hint = Menu::new().label("Esc, middle button or scroll down: pause");
    /// let long = MenuLayout::of(&hint, screen, &mut texts);
    /// assert!(long.items[0].width > 280.0 && long.panel.width == long.items[0].width + 48.0);
    /// ```
    #[must_use]
    pub fn of(menu: &Menu, screen: ScreenArea, texts: &mut MenuTexts) -> Self {
        texts.lay_out(menu, screen).layout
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

/// The pixels of a length of the look on a screen, and the scale that gives them. A scale
/// that is not a positive number is taken as 1.
pub(super) fn units_of(screen: ScreenArea) -> (impl Fn(f32) -> f32, f32) {
    let scale = if screen.scale.is_finite() && screen.scale > 0.0 {
        screen.scale
    } else {
        1.0
    };
    (move |length: f32| (length.max(0.0) * scale).round(), scale)
}

/// The panel and the rows of a menu on a screen, for rows of `width` pixels that are as high
/// as `heights` says.
pub(super) fn place(menu: &Menu, screen: ScreenArea, width: f32, heights: &[f32]) -> MenuLayout {
    let (units, scale) = units_of(screen);
    let (padding, gap) = (units(menu.look.padding), units(menu.look.gap));
    let gaps = gap * heights.len().saturating_sub(1) as f32;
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
    MenuLayout { panel, items }
}
