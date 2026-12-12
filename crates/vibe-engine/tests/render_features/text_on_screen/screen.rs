//! A picture with and without a text, and what is measured in it.

use image::{Rgba, RgbaImage};

use crate::common::*;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::{DisplayScale, HeadlessRenderer};
use vibe_engine::renderer::{RenderConfig, TextOnScreen};

/// The colour of a pixel as a text asks for it. The colours used are 0 or 1, which are the
/// same in linear light and on the screen.
pub fn linear(color: Rgba<u8>) -> Vec4 {
    Vec4::from_array(color.0.map(|channel| f32::from(channel) / 255.0))
}

/// The box around the pixels of a text. `right` and `bottom` are the first ones after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Ink {
    pub fn around(pixels: impl Iterator<Item = (u32, u32)>) -> Option<Self> {
        pixels.fold(None, |ink: Option<Self>, (x, y)| {
            let (x, y) = (x as i32, y as i32);
            let ink = ink.unwrap_or(Self {
                left: x,
                top: y,
                right: x,
                bottom: y,
            });
            Some(Self {
                left: ink.left.min(x),
                top: ink.top.min(y),
                right: ink.right.max(x + 1),
                bottom: ink.bottom.max(y + 1),
            })
        })
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    /// Both corners, for comparing every edge at once.
    pub fn edges(&self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

pub fn near(a: i32, b: i32, by: i32) -> bool {
    (a - b).abs() <= by
}

/// The same for every edge of a box. A pixel that a glyph hardly covers is seen on one
/// background and not on another, so an edge can differ by one.
pub fn same_edges(a: [i32; 4], b: [i32; 4]) -> bool {
    a.into_iter().zip(b).all(|(a, b)| near(a, b, 1))
}

/// Whether no channel of a pixel is further from the colour than `by`.
fn is_about(pixel: &Rgba<u8>, color: Rgba<u8>, by: u8) -> bool {
    pixel
        .0
        .iter()
        .zip(color.0)
        .all(|(a, b)| a.abs_diff(b) <= by)
}

/// The pixels with this colour. GPUs round differently, so a channel can be off by one.
pub fn pixels_of(picture: &RgbaImage, color: Rgba<u8>) -> Vec<(u32, u32)> {
    let pixels = picture.enumerate_pixels();
    let pixels = pixels.filter(|(.., pixel)| is_about(pixel, color, 1));
    pixels.map(|(x, y, _)| (x, y)).collect()
}

/// Whether all these pixels have the colour, or nearly: at the edge of a glyph a little of
/// what is behind it is seen.
pub fn have_color(picture: &RgbaImage, pixels: &[(u32, u32)], color: Rgba<u8>) -> bool {
    let about = |(x, y): &(u32, u32)| is_about(picture.get_pixel(*x, *y), color, 25);
    !pixels.is_empty() && pixels.iter().all(about)
}

/// A renderer, and what it draws without a text.
pub struct Screen {
    pub renderer: HeadlessRenderer,
    pub empty: RgbaImage,
}

impl Screen {
    /// A grey floor in the sun.
    pub fn new(config: &RenderConfig) -> Option<Self> {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
        scene.sun(sun_light());
        let mut renderer = scene.renderer(config)?;
        let empty = renderer.render(1).expect("frame should render");
        Some(Self { renderer, empty })
    }

    pub fn add(&mut self, text: TextOnScreen) -> Entity {
        self.renderer.world_mut().spawn(text)
    }

    pub fn change(&mut self, entity: Entity, change: impl FnOnce(&mut TextOnScreen)) {
        let world = self.renderer.world_mut();
        let mut text = world.get_mut::<TextOnScreen>(entity).expect("the text");
        change(&mut text);
    }

    pub fn scale(&mut self, scale: f32) {
        self.renderer
            .world_mut()
            .insert_resource(DisplayScale(scale));
    }

    /// Changes the size, and draws the picture without texts again. No text may be there.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
        self.empty = self.picture();
    }

    pub fn picture(&mut self) -> RgbaImage {
        self.renderer.render(1).expect("frame should render")
    }

    /// The picture, which is also written to a file for review.
    pub fn saved(&mut self, name: &str) -> RgbaImage {
        let picture = self.picture();
        let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
        std::fs::create_dir_all(&folder).expect("create image directory");
        let file = folder.join(format!("screen_text_{name}.png"));
        picture.save(file).expect("save image");
        picture
    }

    /// Where the picture differs from the one without texts. `None` when no text is seen.
    pub fn ink_of(&self, picture: &RgbaImage) -> Option<Ink> {
        let differ = |x: &u32, y: &u32| picture.get_pixel(*x, *y) != self.empty.get_pixel(*x, *y);
        let pixels = picture.enumerate_pixels().map(|(x, y, _)| (x, y));
        Ink::around(pixels.filter(|(x, y)| differ(x, y)))
    }

    pub fn seen(&mut self) -> Option<Ink> {
        let picture = self.picture();
        self.ink_of(&picture)
    }

    /// Where a text is drawn when it is the only one.
    pub fn ink(&mut self, text: TextOnScreen) -> Ink {
        let entity = self.add(text);
        let ink = self.seen().expect("the text is seen");
        self.remove(entity);
        ink
    }

    /// The pixels with the colour, when a text is the only one.
    pub fn solid(&mut self, text: TextOnScreen, color: Rgba<u8>) -> Vec<(u32, u32)> {
        let entity = self.add(text);
        let picture = self.picture();
        self.remove(entity);
        pixels_of(&picture, color)
    }

    pub fn remove(&mut self, entity: Entity) {
        assert!(self.renderer.world_mut().despawn(entity));
    }
}
