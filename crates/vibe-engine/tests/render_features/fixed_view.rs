//! A view of a fixed size in pixels, shown by a whole factor (REQ-RND-064).
//!
//! The picture at the size of the view is the reference: in a larger window each of its pixels
//! has to be a square of whole pixels with the same bytes.

use image::{Rgba, RgbaImage};
use vibe_engine::assets::ImportSettings;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec2, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::{CameraViewPlugin, HeadlessRenderer, ScreenSize, TextureCompression};
use vibe_engine::renderer::{FixedView, PixelArtView, RenderConfig, Smoothing};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};
use vibe_engine::ui::{BoxLook, Menu, MenuLook};

use crate::common::*;
use crate::texture_settings::{nearest, reader, vmeta};
use crate::without_surface::{assert_same_bytes, every_value};

/// Pixels of the art in a unit of the world.
const UNIT: f32 = 16.0;
/// The size of the view: one pixel of the art is one pixel of it.
pub(crate) const VIEW: (u32, u32) = (160, 90);
pub(crate) const BACKGROUND: [u8; 3] = [30, 60, 90];
pub(crate) const BORDER: [u8; 3] = [200, 120, 10];
/// The size of the picture in `art.png`.
const ART: [u32; 2] = [48, 32];
/// Windows at least as large as the view: even and odd sides, one with the size of the view,
/// a tall one, a wide one, and the factor and the corner of the view in each.
const WINDOWS: [((u32, u32), u32, [u32; 2]); 7] = [
    ((160, 90), 1, [0, 0]),
    ((320, 180), 2, [0, 0]),
    ((481, 271), 3, [0, 0]),
    ((640, 359), 3, [80, 44]),
    ((333, 455), 2, [6, 137]),
    ((1000, 91), 1, [420, 0]),
    ((1921, 1081), 12, [0, 0]),
];

/// A place in pixels of the art.
fn at(x: f32, y: f32) -> Transform {
    Transform::from_position(Vec3::new(x / UNIT, y / UNIT, 0.0))
}

fn sprite(name: &str) -> Sprite {
    Sprite::new(name).with_pixels_per_unit(UNIT)
}

/// The camera, which asks for the height of the view in pixels of the art.
fn flat() -> Camera {
    Camera::orthographic(VIEW.1 as f32 / UNIT, 0.1, 100.0)
}

pub(crate) fn fixed(border: [u8; 3]) -> RenderConfig {
    let view = FixedView::new(VIEW.0, VIEW.1).with_border(border);
    RenderConfig {
        background: BACKGROUND,
        smoothing: Smoothing::FixedView(view),
        ..RenderConfig::for_2d()
    }
}

/// A 2D game with its camera at the origin.
pub(crate) struct Game2d {
    pub(crate) renderer: HeadlessRenderer,
    scene: TestScene,
    camera: Entity,
}

impl Game2d {
    pub(crate) fn new(config: &RenderConfig) -> Option<Self> {
        let mut scene = TestScene {
            doc: SceneDocument::new("fixed view"),
            eye: Vec3::ZERO,
            target: Vec3::NEG_Z,
        };
        scene
            .doc
            .spawn("Camera")
            .position(0.0, 0.0, 10.0)
            .camera(flat())
            .build();
        let mut renderer = scene.renderer_with(config, TextureCompression::Off)?;
        let import = ImportSettings {
            generate_mips: Some(false),
            ..nearest()
        };
        let solid = |color: [u8; 3]| {
            let [r, g, b] = color;
            crate::sprites::picture(8, 8, move |_, _| [r, g, b, 255])
        };
        let stored = every_value(ART[0], ART[1]);
        let art = crate::sprites::picture(ART[0], ART[1], |x, y| stored.get_pixel(x, y).0);
        let files = [
            ("art.png", "art.png.vmeta", art),
            ("red.png", "red.png.vmeta", solid([255, 0, 0])),
            ("green.png", "green.png.vmeta", solid([0, 255, 0])),
            ("blue.png", "blue.png.vmeta", solid([0, 0, 255])),
            ("white.png", "white.png.vmeta", solid([255; 3])),
        ];
        let mut all = Vec::new();
        for (name, beside, bytes) in files {
            all.push((name, bytes));
            all.push((beside, vmeta(import.clone())));
        }
        let world = renderer.world_mut();
        world.insert_resource(reader(&all));
        let camera = world
            .query_filtered::<Entity, With<Camera>>()
            .iter(world)
            .next();
        let camera = camera.expect("a camera");
        Some(Self {
            renderer,
            scene,
            camera,
        })
    }

    fn spawn(&mut self, sprite: Sprite, place: Transform) -> Entity {
        self.renderer.world_mut().spawn((sprite, place))
    }

    /// The art, a sprite that is turned, and a square of 8 pixels in each corner of the view.
    pub(crate) fn fill(&mut self) {
        self.spawn(sprite("art.png").with_anchor([0.0, 0.0]), at(-20.0, 12.0));
        let turned = at(40.0, -20.0).with_rotation(Quat::from_rotation_z(0.4));
        self.spawn(sprite("art.png"), turned);
        let (right, top) = (VIEW.0 as f32 / 2.0, VIEW.1 as f32 / 2.0);
        for (name, [x, y], anchor) in [
            ("red.png", [-right, top], [0.0, 0.0]),
            ("green.png", [right, top], [1.0, 0.0]),
            ("blue.png", [-right, -top], [0.0, 1.0]),
            ("white.png", [right, -top], [1.0, 1.0]),
        ] {
            self.spawn(sprite(name).with_anchor(anchor), at(x, y));
        }
    }

    pub(crate) fn shoot(&mut self, window: (u32, u32)) -> RgbaImage {
        self.shoot_as("req_rnd_064", window)
    }

    /// The picture in a window of this size, written to a file whose name starts with `name`.
    pub(crate) fn shoot_as(&mut self, name: &str, (width, height): (u32, u32)) -> RgbaImage {
        self.renderer.resize(width, height);
        let name = format!("{name}_{width}x{height}");
        self.scene.shoot_with(&mut self.renderer, &name, 1).image
    }
}

/// The picture of a window in which each pixel of `view` is a square of `factor` pixels, with
/// its top left corner at `corner`, and the border around it.
pub(crate) fn squares(
    view: &RgbaImage,
    window: (u32, u32),
    factor: u32,
    corner: [u32; 2],
) -> RgbaImage {
    framed(view, window, factor, corner, BORDER)
}

/// The same with another border.
fn framed(
    view: &RgbaImage,
    window: (u32, u32),
    factor: u32,
    [x, y]: [u32; 2],
    border: [u8; 3],
) -> RgbaImage {
    let [r, g, b] = border;
    RgbaImage::from_fn(window.0, window.1, |column, row| {
        let inside = |place: u32, corner: u32, side: u32| {
            let from = place.checked_sub(corner)? / factor;
            (from < side).then_some(from)
        };
        match (
            inside(column, x, view.width()),
            inside(row, y, view.height()),
        ) {
            (Some(column), Some(row)) => *view.get_pixel(column, row),
            _ => Rgba([r, g, b, 255]),
        }
    })
}

// REQ-RND-064, criteria 1 to 3
#[test]
fn req_rnd_064_each_pixel_of_the_view_is_a_square_of_whole_pixels_with_a_border() {
    let mut game = require_gpu!(Game2d::new(&fixed(BORDER)));
    game.fill();
    let view = game.shoot(VIEW);
    let seen = view.pixels().filter(|pixel| pixel.0[..3] != BACKGROUND);
    assert!(seen.count() > 2000, "the art is seen");
    for (window, factor, corner) in WINDOWS {
        let expected = squares(&view, window, factor, corner);
        assert_same_bytes(&game.shoot(window), &expected, &format!("{window:?}"));
    }
}

// REQ-RND-064, criterion 3
#[test]
fn req_rnd_064_a_border_that_is_not_set_is_black() {
    let view = FixedView::new(VIEW.0, VIEW.1);
    let config = RenderConfig {
        background: BACKGROUND,
        smoothing: Smoothing::FixedView(view),
        ..RenderConfig::for_2d()
    };
    let mut game = require_gpu!(Game2d::new(&config));
    game.fill();
    let small = game.shoot(VIEW);
    let expected = framed(&small, (400, 100), 1, [120, 5], [0; 3]);
    assert_same_bytes(&game.shoot((400, 100)), &expected, "a black border");
}

// REQ-RND-064, criterion 4
#[test]
fn req_rnd_064_a_pixel_art_camera_fits_the_view_and_not_the_window() {
    let mut game = require_gpu!(Game2d::new(&fixed(BORDER)));
    game.fill();
    let view = game.shoot(VIEW);
    let world = game.renderer.world_mut();
    world.insert(game.camera, PixelArtView::new(UNIT));
    // Drawn at the nearest whole pixel of the art, which is the origin.
    let place = Vec3::new(0.3 / UNIT, -0.3 / UNIT, 10.0);
    *world.get_mut::<Transform>(game.camera).expect("a place") = Transform::from_position(place);
    for (window, factor, corner) in [WINDOWS[2], WINDOWS[3]] {
        let expected = squares(&view, window, factor, corner);
        assert_same_bytes(&game.shoot(window), &expected, &format!("{window:?}"));
    }
}

// REQ-RND-064, criterion 5
#[test]
fn req_rnd_064_a_smaller_window_shows_the_whole_view_made_smaller() {
    let mut game = require_gpu!(Game2d::new(&fixed(BORDER)));
    game.fill();
    // The window, and the corner and the size of the view in it.
    let cases = [
        ((100, 90), [0.0, 16.0], [100.0, 56.25]),
        ((160, 45), [40.0, 0.0], [80.0, 45.0]),
    ];
    for (window, [x, y], [width, height]) in cases {
        let shown = game.shoot(window);
        let is = |column: f32, row: f32, color: [u8; 3]| {
            let pixel = shown.get_pixel(column as u32, row as u32).0;
            let near = pixel.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 1);
            assert!(
                near,
                "{window:?}: ({column}, {row}) is {pixel:?}, not {color:?}"
            );
        };
        // Each corner of the view is seen.
        is(x + 1.0, y + 1.0, [255, 0, 0]);
        is(x + width - 2.0, y + 1.0, [0, 255, 0]);
        is(x + 1.0, y + height - 2.0, [0, 0, 255]);
        is(x + width - 2.0, y + height - 2.0, [255; 3]);
        for (column, row, pixel) in shown.enumerate_pixels() {
            let (column, row) = (column as f32, row as f32);
            let outside = column + 1.0 <= x
                || row + 1.0 <= y
                || column >= (x + width).ceil()
                || row >= (y + height).ceil();
            if outside {
                assert_eq!(pixel.0[..3], BORDER, "{window:?}: ({column}, {row})");
            }
        }
    }
}

/// What `CameraView` tells a game with this configuration, whose window has this size.
fn told(config: &RenderConfig, (width, height): (u32, u32)) -> CameraView {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(CameraViewPlugin);
    app.insert_resource(ScreenSize { width, height });
    app.insert_resource(RenderConfigResource(config.clone()));
    let place = Transform::from_position(Vec3::new(0.0, 0.0, 10.0));
    app.world_mut().spawn((place, flat()));
    app.update();
    app.update();
    *app.world().resource::<CameraView>()
}

// REQ-RND-064, criterion 6
#[test]
fn req_rnd_064_a_click_finds_the_pixel_of_the_art_under_it() {
    let config = fixed(BORDER);
    let mut game = require_gpu!(Game2d::new(&config));
    game.spawn(sprite("art.png").with_anchor([0.0, 0.0]), at(-20.0, 12.0));
    let stored = every_value(ART[0], ART[1]);
    for (window, factor, corner) in WINDOWS {
        let shown = game.shoot(window);
        let told = told(&config, window);
        let corner = Vec2::new(corner[0] as f32, corner[1] as f32);
        assert_eq!(told.corner(), corner, "{window:?}");
        let size = Vec2::new(VIEW.0 as f32, VIEW.1 as f32) * factor as f32;
        assert_eq!(told.size(), size, "{window:?}");
        let mut hits = 0;
        for (column, row, seen) in shown.enumerate_pixels() {
            let middle = Vec2::new(column as f32 + 0.5, row as f32 + 0.5);
            let in_view = middle.cmpge(corner).all() && middle.cmplt(corner + size).all();
            let met = told.ray(middle).meets_plane(Vec3::ZERO, Vec3::Z);
            let met = met.expect("the camera looks at the plane") * UNIT;
            let (x, y) = ((met.x + 20.0).floor(), (12.0 - met.y).floor());
            let on_art = x >= 0.0 && y >= 0.0 && x < ART[0] as f32 && y < ART[1] as f32;
            let expected = match (in_view, on_art) {
                (false, _) => BORDER,
                (true, false) => BACKGROUND,
                (true, true) => {
                    hits += 1;
                    let [r, g, b, _] = stored.get_pixel(x as u32, y as u32).0;
                    [r, g, b]
                }
            };
            let what = format!("{window:?}: ({column}, {row}) is ({x}, {y})");
            assert_eq!(seen.0[..3], expected, "{what}");
        }
        assert!(hits >= ART[0] * ART[1], "{window:?}: the art is seen");
    }
}

// REQ-RND-064, criterion 7
#[test]
fn req_rnd_064_texts_and_menus_are_drawn_at_the_size_of_the_window() {
    let window = (481, 271);
    let picture = |config: &RenderConfig| {
        let mut game = Game2d::new(config)?;
        let look = TextLook::new(30.0).with_color([1.0; 4]);
        let text = TextOnScreen::new("Fixed").with_look(look);
        let text = text.at(ScreenPlace::Top, [0.0, 20.0]);
        let mut menu_look = MenuLook::default();
        menu_look.panel = BoxLook::new([1.0, 0.0, 0.0, 1.0]);
        let menu = Menu::new().with_look(menu_look).button("go", "Go");
        let world = game.renderer.world_mut();
        world.spawn(text);
        world.spawn(menu);
        Some(game.shoot(window))
    };
    let alone = RenderConfig {
        background: BACKGROUND,
        ..RenderConfig::for_2d()
    };
    let without = require_gpu!(picture(&alone));
    let with = picture(&fixed(BACKGROUND)).expect("there is a GPU");
    let drawn = with.pixels().filter(|pixel| pixel.0[..3] != BACKGROUND);
    assert!(drawn.count() > 500, "the text and the menu are seen");
    assert_same_bytes(&with, &without, "a text and a menu");
}
