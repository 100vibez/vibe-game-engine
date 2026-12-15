//! A camera that keeps pixel art sharp (REQ-RND-051).
//!
//! The expected pictures are put together here with whole numbers only, and compared byte by
//! byte.

use image::{Rgba, RgbaImage};
use vibe_engine::assets::ImportSettings;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::{CameraViewPlugin, HeadlessRenderer, ScreenSize, TextureCompression};
use vibe_engine::renderer::{PixelArtView, RenderConfig, Smoothing};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;
use crate::scene_renderer::Caller;
use crate::texture_settings::{nearest, reader, vmeta};
use crate::without_surface::{assert_same_bytes, every_value};

mod parallax;

/// Pixels of the art in a unit of the world.
const UNIT: f32 = 16.0;
/// How many pixels of the art the camera asks for in the height of the view.
const ASKED: f32 = 90.0;
const BACKGROUND: [u8; 3] = [30, 60, 90];
/// The size of the picture in `art.png`.
const ART: [u32; 2] = [48, 32];
/// The size of the picture in `odd.png`.
const ODD: [u32; 2] = [15, 15];
/// Sizes of the window, and the pixels of the screen that one of the art covers there: even and
/// odd sides, a tall window, and one that is smaller than the art.
const SIZES: [Size; 8] = [
    ((480, 270), 3),
    ((481, 271), 3),
    ((640, 359), 3),
    ((641, 360), 4),
    ((333, 455), 5),
    ((160, 90), 1),
    ((121, 77), 1),
    ((1921, 1081), 12),
];

/// A place in pixels of the art.
fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_position(Vec3::new(x / UNIT, y / UNIT, z))
}

/// The place of a camera.
fn eye(x: f32, y: f32) -> Transform {
    at(x, y, 10.0)
}

fn sprite(name: &str) -> Sprite {
    Sprite::new(name).with_pixels_per_unit(UNIT)
}

fn flat() -> Camera {
    Camera::orthographic(ASKED / UNIT, 0.1, 100.0)
}

/// The view of a 2D game.
struct View {
    renderer: HeadlessRenderer,
    scene: TestScene,
    camera: Entity,
}

impl View {
    fn new(config: RenderConfig) -> Option<Self> {
        let mut scene = TestScene {
            doc: SceneDocument::new("pixel art"),
            eye: Vec3::ZERO,
            target: Vec3::NEG_Z,
        };
        // The setting comes from the scene, as in a game.
        let camera = scene.doc.spawn("Camera").position(0.0, 0.0, 10.0);
        let camera = camera.camera(flat());
        let art = PixelArtView::new(UNIT);
        camera.component("PixelArtView", &art).build();
        let config = RenderConfig {
            background: BACKGROUND,
            ..config
        };
        let mut renderer = scene.renderer_with(&config, TextureCompression::Off)?;
        let import = ImportSettings {
            generate_mips: Some(false),
            ..nearest()
        };
        let settings = vmeta(import);
        let mut files = Vec::new();
        for (name, beside, [width, height]) in [
            ("art.png", "art.png.vmeta", ART),
            ("odd.png", "odd.png.vmeta", ODD),
        ] {
            let stored = every_value(width, height);
            let pixel = |x, y| stored.get_pixel(x, y).0;
            files.push((name, crate::sprites::picture(width, height, pixel)));
            files.push((beside, settings.clone()));
        }
        let world = renderer.world_mut();
        world.insert_resource(reader(&files));
        let mut cameras = world.query::<(Entity, &PixelArtView)>();
        let (camera, _) = cameras.iter(world).next().expect("a camera");
        Some(Self {
            renderer,
            scene,
            camera,
        })
    }

    fn put(&mut self, entity: Entity, place: Transform) {
        let world = self.renderer.world_mut();
        *world.get_mut(entity).expect("a transform") = place;
    }

    fn look_from(&mut self, x: f32, y: f32) {
        self.put(self.camera, eye(x, y));
    }

    fn shoot(&mut self, name: &str) -> RgbaImage {
        let name = format!("req_rnd_051_{name}");
        self.scene.shoot_with(&mut self.renderer, &name, 1).image
    }
}

/// Checks that nothing moved between two pictures. Where a turned edge meets the middle of a
/// pixel, rounding decides its colour.
#[track_caller]
fn assert_stands_still(shown: &RgbaImage, before: &RgbaImage, what: &str) {
    let pairs = shown.pixels().zip(before.pixels());
    let other =
        pairs.filter(|(a, b)| (0..3).any(|channel| a.0[channel].abs_diff(b.0[channel]) > 2));
    let other = other.count();
    assert!(other <= 20, "{what}: {other} pixels differ");
}

/// The picture that has the pixels of `every_value` as squares of `scale` pixels, with the top
/// left corner of the art at `[x, y]` as seen from the middle: pixels of the art to the right
/// and down.
fn squares(size: (u32, u32), scale: i64, corner: [i64; 2]) -> RgbaImage {
    squares_of(ART, size, scale, corner)
}

/// The same for a picture of another size.
fn squares_of(
    art: [u32; 2],
    (width, height): (u32, u32),
    scale: i64,
    [x, y]: [i64; 2],
) -> RgbaImage {
    let stored = every_value(art[0], art[1]);
    let [r, g, b] = BACKGROUND;
    RgbaImage::from_fn(width, height, |column, row| {
        let pixel = |place: u32, side: u32, first: i64| {
            let from_middle = i64::from(place) - i64::from(side / 2);
            u32::try_from(from_middle.div_euclid(scale) - first).ok()
        };
        let found = pixel(column, width, x).zip(pixel(row, height, y));
        let inside = found.filter(|(x, y)| *x < art[0] && *y < art[1]);
        inside.map_or(Rgba([r, g, b, 255]), |(x, y)| *stored.get_pixel(x, y))
    })
}

type Size = ((u32, u32), i64);
type Look = ([f32; 2], [i64; 2]);

/// Each size of the window with each place of the camera.
fn sizes_and_looks() -> impl Iterator<Item = (Size, Look)> {
    let sizes = SIZES.into_iter();
    sizes.flat_map(|size| LOOKS.map(|look| (size, look)))
}

/// Places of the camera in pixels of the art, and the whole pixels where it is drawn.
const LOOKS: [Look; 5] = [
    ([0.0, 0.0], [0, 0]),
    ([0.3, -0.3], [0, 0]),
    ([7.6, 4.45], [8, 4]),
    ([-3.2, 10.9], [-3, 11]),
    ([0.5, -0.5], [1, 0]),
];

// REQ-RND-051, criteria 1 to 4
#[test]
fn req_rnd_051_each_pixel_of_the_art_is_a_square_with_the_bytes_of_its_file() {
    let mut view = require_gpu!(View::new(RenderConfig::for_2d()));
    let corner = sprite("art.png").with_anchor([0.0, 0.0]);
    // Each with its place, and the pixel of its top left corner from the middle of the world,
    // to the right and down.
    let things = [
        (corner, at(-20.3, 12.2, 0.0), ART, [-20, -12]),
        // The anchor is drawn at (3, -2), and the edges are 7.5 pixels from it.
        (sprite("odd.png"), at(3.3, -2.2, 0.0), ODD, [-4, -6]),
    ];
    for (thing, place, art, [left, top]) in things {
        let entity = view.renderer.world_mut().spawn((thing, place));
        for ((size, scale), ([x, y], [drawn_x, drawn_y])) in sizes_and_looks() {
            view.renderer.resize(size.0, size.1);
            view.look_from(x, y);
            let shown = view.shoot(&format!("{}x{}", size.0, size.1));
            let expected = squares_of(art, size, scale, [left - drawn_x, top + drawn_y]);
            let what = format!("{art:?} in {size:?} from ({x}, {y})");
            assert_same_bytes(&shown, &expected, &what);
            let camera = view.renderer.world_mut().get::<Transform>(view.camera);
            let camera = camera.map(|camera| camera.position);
            assert_eq!(camera, Some(eye(x, y).position), "the game's own place");
        }
        assert!(view.renderer.world_mut().despawn(entity));
    }
}

/// Pictures from a camera that goes along with things, by a part of a pixel in each frame.
fn followed(view: &mut View, things: &[(Entity, Transform)], name: &str) -> Vec<RgbaImage> {
    let step = Vec3::new(0.13, 0.07, 0.0) / UNIT;
    let picture = |frame: usize| {
        let moved = step * frame as f32 - Vec3::new(2.0, 1.0, 0.0) / UNIT;
        let camera = eye(0.0, 0.0);
        view.put(view.camera, camera.with_position(camera.position + moved));
        for (thing, from) in things {
            view.put(*thing, from.with_position(from.position + moved));
        }
        view.shoot(name)
    };
    (0..32).map(picture).collect()
}

// REQ-RND-051, criterion 5
#[test]
fn req_rnd_051_what_moves_with_the_camera_stays_on_the_same_pixels_of_the_screen() {
    let mut view = require_gpu!(View::new(RenderConfig::for_2d()));
    let turned = Quat::from_rotation_z(0.4);
    let name = TextInWorld::new("Ada").with_look(TextLook::new(12.0 / UNIT));
    let things = [
        ("an even one", at(-40.0, 10.0, 0.0), sprite("art.png")),
        ("an odd one", at(0.0, 0.0, 0.0), sprite("odd.png")),
        (
            "a turned one",
            at(30.0, 0.0, 0.0).with_rotation(turned),
            sprite("odd.png"),
        ),
        (
            "a larger one",
            at(0.0, -30.0, 0.0).with_scale(Vec3::splat(1.3)),
            sprite("odd.png"),
        ),
    ];
    let world = view.renderer.world_mut();
    let mut moving: Vec<(Entity, Transform)> = things
        .iter()
        .map(|(_, place, sprite)| (world.spawn((sprite.clone(), *place)), *place))
        .collect();
    let above = at(0.0, 20.0, 0.1);
    moving.push((world.spawn((name, above)), above));

    for size in [(480, 270), (481, 271)] {
        view.renderer.resize(size.0, size.1);
        let pictures = followed(&mut view, &moving, "followed");
        let seen = pictures[0]
            .pixels()
            .filter(|pixel| pixel.0[..3] != BACKGROUND);
        assert!(seen.count() > 10_000, "the things are seen");
        for (frame, picture) in pictures.iter().enumerate() {
            assert_stands_still(picture, &pictures[0], &format!("{size:?}, frame {frame}"));
        }
    }

    // What stands still goes over the screen in steps of whole pixels of the art.
    for (entity, _) in &moving {
        assert!(view.renderer.world_mut().despawn(*entity));
    }
    let still = sprite("art.png").with_anchor([0.0, 0.0]);
    view.renderer.world_mut().spawn((still, at(0.0, 0.0, 0.0)));
    for (frame, picture) in followed(&mut view, &[], "passed").iter().enumerate() {
        let is_step = |x: i64| (0..=2).any(|y| *picture == squares((481, 271), 3, [x, y - 1]));
        assert!((-3..=3).any(is_step), "frame {frame}");
    }
}

/// What `CameraView` tells a game whose last picture had this size.
fn told(from: Transform, (width, height): (u32, u32)) -> CameraView {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(CameraViewPlugin);
    app.insert_resource(ScreenSize { width, height });
    let camera = (from, flat(), PixelArtView::new(UNIT));
    app.world_mut().spawn(camera);
    app.update();
    app.update();
    *app.world().resource::<CameraView>()
}

// REQ-RND-051, criterion 9
#[test]
fn req_rnd_051_a_click_finds_the_pixel_of_the_art_under_it() {
    let mut view = require_gpu!(View::new(RenderConfig::for_2d()));
    let art = sprite("art.png").with_anchor([0.0, 0.0]);
    view.renderer.world_mut().spawn((art, at(-20.0, 12.0, 0.0)));
    let stored = every_value(ART[0], ART[1]);
    for ((size, _), ([x, y], _)) in sizes_and_looks() {
        view.renderer.resize(size.0, size.1);
        view.look_from(x, y);
        let shown = view.shoot("clicked");
        let told = told(eye(x, y), size);
        let mut hits = 0;
        for (column, row, seen) in shown.enumerate_pixels() {
            let middle = (column as f32 + 0.5, row as f32 + 0.5);
            let met = told.ray(middle).meets_plane(Vec3::ZERO, Vec3::Z);
            let met = met.expect("the camera looks at the plane") * UNIT;
            let (x, y) = ((met.x + 20.0).floor(), (12.0 - met.y).floor());
            let inside = x >= 0.0 && y >= 0.0 && x < ART[0] as f32 && y < ART[1] as f32;
            let [r, g, b] = BACKGROUND;
            let expected = if inside {
                *stored.get_pixel(x as u32, y as u32)
            } else {
                Rgba([r, g, b, 255])
            };
            assert_eq!(*seen, expected, "{size:?}: ({column}, {row}) is ({x}, {y})");
            hits += u32::from(inside);
        }
        assert!(hits > 1000, "{size:?}: the art is seen");
    }
}

// REQ-RND-051, criterion 10
#[test]
fn req_rnd_051_frames_are_mixed_over_the_view_that_is_drawn() {
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..RenderConfig::for_2d()
    };
    let last = |moves: f32| {
        let mut view = View::new(config.clone())?;
        let turned = at(0.0, 0.0, 0.0).with_rotation(Quat::from_rotation_z(0.3));
        view.renderer.world_mut().spawn((sprite("art.png"), turned));
        for frame in 0..24 {
            view.look_from(moves * (frame % 5) as f32, -moves * (frame % 3) as f32);
            view.renderer.run(1).expect("frame should render");
        }
        view.look_from(0.0, 0.0);
        Some(view.shoot("mixed"))
    };
    // The camera moves by less than half a pixel of the art, so the drawn view stands still.
    let (still, moving) = (require_gpu!(last(0.0)), last(0.1).expect("GPU"));
    assert_stands_still(&moving, &still, "a camera that moves inside a pixel");
}

// REQ-RND-051, criterion 11
#[test]
fn req_rnd_051_the_view_is_the_same_at_every_scale_of_the_output() {
    let mut view = require_gpu!(View::new(RenderConfig::for_2d()));
    let art = sprite("art.png").with_anchor([0.0, 0.0]);
    view.renderer.world_mut().spawn((art, at(-20.0, 12.0, 0.0)));
    let mut shoot = |size: (u32, u32), scale| {
        view.renderer.resize(size.0, size.1);
        let mut config = RenderConfig {
            background: BACKGROUND,
            ..RenderConfig::for_2d()
        };
        config.output.scale = scale;
        view.renderer.set_config(config);
        view.shoot("scaled")
    };
    for size in [(640, 360), (641, 361)] {
        let expected = squares(size, 4, [-20, -12]);
        for scale in [1.0, 2.0] {
            let what = format!("{size:?}, scale {scale}");
            assert_same_bytes(&shoot(size, scale), &expected, &what);
        }
    }
    // At half the size the edges are soft. Each pixel of the art is where it was: the two in
    // the middle of its four pixels of the screen have its colour.
    let (shown, expected) = (shoot((640, 360), 0.5), squares((640, 360), 4, [-20, -12]));
    let is_middle = |place: u32| matches!(place % 4, 1 | 2);
    let pairs = shown.enumerate_pixels().zip(expected.pixels());
    for ((x, y, shown), expected) in pairs.filter(|((x, y, _), _)| is_middle(*x) && is_middle(*y)) {
        let off = (0..3).map(|channel| shown.0[channel].abs_diff(expected.0[channel]));
        assert!(
            off.max() <= Some(1),
            "({x}, {y}): {shown:?}, not {expected:?}"
        );
    }
    assert!(shown != expected, "the edges are soft");
}

// REQ-RND-051, criterion 7
#[test]
fn req_rnd_051_with_perspective_the_picture_is_that_of_the_camera_alone() {
    let mut view = require_gpu!(View::new(RenderConfig::for_2d()));
    let world = view.renderer.world_mut();
    world.spawn((sprite("art.png"), at(0.3, 0.4, 0.0)));
    let deep = Camera::perspective(40.0, 0.1, 100.0);
    world.insert(view.camera, deep);
    view.look_from(0.3, 0.2);
    let with = view.shoot("deep");
    let world = view.renderer.world_mut();
    world.remove::<PixelArtView>(view.camera);
    let without = view.shoot("deep");
    assert_same_bytes(&with, &without, "a camera with perspective");
    let seen = with.pixels().filter(|pixel| pixel.0[..3] != BACKGROUND);
    assert!(seen.count() > 1000, "the art is seen");
}

// REQ-RND-051, criterion 12: the viewport of the editor has a camera of its own.
#[test]
fn req_rnd_051_a_camera_of_the_caller_is_drawn_exactly_where_it_is() {
    let mut caller = require_gpu!(Caller::new(RenderConfig::for_2d()));
    let mut seen = Vec::new();
    for with in [true, false] {
        let mut scene = SceneDocument::new("editor");
        let camera = scene.spawn("Camera").camera(flat());
        if with {
            let art = PixelArtView::new(UNIT);
            camera.component("PixelArtView", &art).build();
        } else {
            camera.build();
        }
        let part = Sprite::default().with_rect(PictureRect::new(0, 0, 15, 15));
        let part = part.with_pixels_per_unit(UNIT);
        let place = scene.spawn("Part").position(0.02, 0.03, 0.0);
        place.component("Sprite", &part).build();
        caller.show(&scene);
        let position = Vec3::new(0.29, 0.17, 10.0);
        let renderer = &mut caller.renderer;
        renderer.look_from(position, Quat::IDENTITY, flat());
        seen.push(caller.draw(1));
    }
    assert_same_bytes(&seen[0], &seen[1], "the view of the editor");
}

// REQ-RND-068, criterion 7
#[test]
fn req_rnd_068_a_sprite_that_faces_the_camera_is_on_the_grid_of_the_art() {
    let mut view = require_gpu!(View::new(RenderConfig::for_2d()));
    // The camera looks along -X, so its right is -Z. The sprite is 3.3 pixels of the art to
    // the right of it and 2.2 down, as `odd.png` in the first test, and is turned away.
    let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let camera = Transform::from_position(Vec3::new(10.0, 0.0, 0.0)).with_rotation(turned);
    view.put(view.camera, camera);
    let odd = sprite("odd.png").with_facing(SpriteFacing::Camera);
    let place = Transform::from_position(Vec3::new(0.0, -2.2, -3.3) / UNIT);
    let place = place.with_rotation(Quat::from_rotation_y(0.4));
    view.renderer.world_mut().spawn((odd, place));
    let ((size, scale), _) = sizes_and_looks().next().expect("a size");
    view.renderer.resize(size.0, size.1);
    let shown = view.shoot("facing");
    let expected = squares_of(ODD, size, scale, [-4, -6]);
    assert_same_bytes(&shown, &expected, "a sprite that faces a turned camera");
}
