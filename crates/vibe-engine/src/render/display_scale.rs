//! The scale of the display.

use vibe_core::ecs::World;

/// How many pixels of the display are one unit of the window size: 1 on a common display, and
/// often 2 on one with small pixels.
///
/// The engine writes it in every frame, before it draws, from the display that the window is
/// on. [`TextOnScreen`](vibe_renderer::TextOnScreen) is drawn at this scale. A program without
/// a window, such as one that draws with [`HeadlessRenderer`](super::HeadlessRenderer), puts
/// its own scale into the world; a world without one has a scale of 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayScale(pub f32);
vibe_core::resource!(DisplayScale);

impl Default for DisplayScale {
    fn default() -> Self {
        Self(1.0)
    }
}

impl DisplayScale {
    /// The scale of a world.
    pub(super) fn of(world: &World) -> Self {
        world.get_resource().copied().unwrap_or_default()
    }

    /// Writes the scale into the world, if it is another than before.
    pub(super) fn put_into(self, world: &mut World) {
        if world.get_resource() != Some(&self) {
            world.insert_resource(self);
        }
    }
}

/// The size of the last picture that the engine drew, in pixels: the size of the window's
/// inside on the display.
///
/// The engine writes it after it draws, when it changed. Menus find the cursor against it
/// (`vibe_engine::ui`), so a click lands on what the player saw. A program without a window
/// puts its own size into the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSize {
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
}
vibe_core::resource!(ScreenSize);

impl ScreenSize {
    /// Writes the size into the world, if it is another than before.
    pub(super) fn put_into(self, world: &mut World) {
        if world.get_resource() != Some(&self) {
            world.insert_resource(self);
        }
    }
}
