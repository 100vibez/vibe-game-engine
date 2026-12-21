//! Check the final bytes of the two views, including the pixels behind edges.
use super::*;
use vibe_engine::render::TextureCompression;
use vibe_engine::renderer::{Material, Surface, Transparent};
use DebugVisualization::{Unlit, Wireframe};

fn config(mode: DebugVisualization) -> RenderConfig {
    let mut config = RenderConfig::default();
    config.debug.mode = Some(mode);
    config
}

fn scene() -> TestScene {
    TestScene::new(Vec3::Z * 5.0, Vec3::ZERO)
}

fn srgb(c: f32) -> u8 {
    let encoded = if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

fn pixel(shot: &Shot, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, _] = shot.image.get_pixel(x, y).0;
    [r, g, b]
}

fn expect(shot: &Shot, x: u32, y: u32, linear: Vec3) {
    let bytes = pixel(shot, x, y);
    let wanted = linear.to_array().map(srgb);
    assert!(
        bytes.iter().zip(wanted).all(|(&a, b)| a.abs_diff(b) <= 1),
        "({x},{y}) {bytes:?} expected {wanted:?}"
    );
}

#[test]
fn req_rnd_082_base_colour_ignores_the_sky_lights_and_tone_curve() {
    let mut scene = scene();
    let mut material = matte(0.25, 0.5, 0.75);
    material.emissive = Vec3::Y;
    material.emissive_intensity = 40.0;
    let path = split_texture("debug_color", [128, 255, 255, 255], [0, 255, 0, 255]);
    scene.cube(
        Vec3::ZERO,
        Vec3::splat(2.0),
        material.with_base_color_texture(path),
    );
    use vibe_engine::renderer::{
        fog::{FogMode, FogSettings},
        Bloom, BloomSettings, DirectionalLight,
    };
    let light = DirectionalLight::new(Vec3::NEG_Z, Vec3::X).with_intensity(80_000.);
    scene.sun(light.with_shadows(true)).exposed(14.0);
    let fog = FogSettings::new(FogMode::Exponential, [1., 0., 1.], 0.5);
    scene
        .doc
        .spawn("Fog")
        .component("FogSettings", &fog)
        .build();
    let mut cfg = config(Unlit);
    cast_shadows(&mut cfg);
    cfg.output.exposure = 4.0;
    cfg.bloom = Bloom::Glow(BloomSettings::default());
    for surface in [Surface::Forward, Surface::Deferred] {
        cfg.surface = surface;
        let mut renderer = require_gpu!(scene.renderer_with(&cfg, TextureCompression::Off));
        let shot = scene.shoot_with(&mut renderer, &format!("debug_base_{surface:?}"), 2);
        expect(&shot, 0, 0, Vec3::splat(0.125));
        check_texture(&shot);
    }
    scene.sky();
    let compressed = require_gpu!(scene.shoot("debug_sky", &cfg, 2));
    expect(&compressed, 0, 0, Vec3::splat(0.125));
    expect(&compressed, 260, 120, Vec3::new(0.0, 0.5, 0.0));
}

fn pane(color: Vec3) -> Material {
    let mut material = matte(color.x, color.y, color.z);
    material.base_color.w = 0.5;
    material
}

#[test]
fn req_rnd_082_holes_and_sorted_transparency() {
    let mut scene = scene();
    let path = split_texture("debug_holes", [255, 255, 255, 255], [255, 255, 255, 0]);
    let mask = matte(1., 0., 0.)
        .with_base_color_texture(path)
        .with_alpha_cutoff(0.5);
    let slab = Vec3::new(3., 3., 0.1);
    scene.cube(-Vec3::Z, slab, matte(0., 0., 1.));
    scene.cube(Vec3::ZERO, slab, mask);
    scene.cube(Vec3::Z * 2., slab, pane(Vec3::Y));
    scene.cube(Vec3::Z, slab, pane(Vec3::X));
    let mut cfg = config(Unlit);
    let shot = require_gpu!(scene.shoot("debug_blended", &cfg, 2));
    expect(&shot, 209, 120, Vec3::new(0.5, 0.5, 0.0));
    expect(&shot, 271, 120, Vec3::new(0.25, 0.5, 0.25));
    cfg.transparent = Transparent::None;
    let solid = require_gpu!(scene.shoot("debug_holes", &cfg, 2));
    expect(&solid, 209, 120, Vec3::X);
    expect(&solid, 271, 120, Vec3::Z);
}

use vibe_engine::renderer::{
    Camera, FixedView, PictureRect, Smoothing, Sprite, TextInWorld, TextLook,
};
use vibe_engine::scene::SceneBuilderExt;

fn flat() -> TestScene {
    let mut scene = scene();
    scene.doc.entities.clear();
    scene
        .doc
        .spawn("View")
        .position_vec(scene.eye)
        .looking_at(Vec3::ZERO)
        .camera(Camera::orthographic(5.4, 0.1, 100.))
        .build();
    scene
}

fn panel(scene: &mut TestScene, x: f32, z: f32, angle: f32, material: Material) {
    scene
        .doc
        .spawn_plane()
        .position(x, 0., z)
        .rotation_degrees(angle, 0., 0.)
        .scale(2., 1., 2.)
        .material(material)
        .build();
}

#[test]
fn req_rnd_083_cube_lines_contrast_and_width() {
    let mut scene = flat();
    let colors = [
        Vec3::ZERO,
        Vec3::ONE,
        Vec3::splat(0.5),
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
    ];
    let centres = [
        (100, 70),
        (240, 70),
        (380, 70),
        (100, 200),
        (240, 200),
        (380, 200),
    ];
    for ((x, y), c) in centres.into_iter().zip(colors) {
        let at = Vec3::new((x as f32 - 240.) / 50., (135. - y as f32) / 50., 0.);
        scene.cube(at, Vec3::splat(2.), matte(c.x, c.y, c.z));
    }
    let plain = require_gpu!(scene.shoot("cube_fill", &config(Unlit), 2));
    let wire = require_gpu!(scene.shoot("cube_lines", &config(Wireframe), 2));
    for ((x, y), c) in centres.into_iter().zip(colors) {
        let bright = c.dot(Vec3::new(0.2126, 0.7152, 0.0722)) >= 0.18;
        let edge = if bright { Vec3::ZERO } else { Vec3::ONE };
        check_width(&wire, x, y, edge, c);
        let line = (x - 2..=x + 2)
            .find(|a| pixel(&wire, *a, y) != pixel(&plain, *a, y))
            .expect("diagonal");
        expect(&wire, line, y, edge);
        expect(&wire, line + 3, y, c);
        expect(&plain, line, y, c);
        for a in x - 28..x - 10 {
            assert_eq!(pixel(&wire, a, y), pixel(&plain, a, y));
        }
    }
}

#[test]
fn req_rnd_083_edges_at_holes_and_behind_a_wall() {
    let mut scene = flat();
    panel(&mut scene, 0., 0., 90., matte(0., 1., 0.));
    let behind = require_gpu!(scene.shoot("plane_lines", &config(Wireframe), 2));
    // The left edge at x=190 passes under the right half of the front panel.
    expect(&behind, 190, 115, Vec3::ZERO);
    let mut front = flat();
    panel(&mut front, 0., 0., -90., matte(0., 1., 0.));
    let back = require_gpu!(front.shoot("plane_back", &config(Wireframe), 2));
    expect(&back, 190, 115, Vec3::splat(0.125));
    let mut glass = flat();
    panel(&mut glass, 0., 0., 90., matte(0., 1., 0.));
    panel(&mut glass, -1.5, 1., 90., pane(Vec3::X));
    let through = require_gpu!(glass.shoot("edge_glass", &config(Wireframe), 2));
    expect(&through, 190, 115, Vec3::ZERO);
    let path = split_texture("edge_hole", [255, 255, 255, 255], [255, 255, 255, 0]);
    let mask = matte(1., 0., 0.)
        .with_base_color_texture(path)
        .with_alpha_cutoff(0.5);
    panel(&mut scene, -1.5, 1., 90., mask);
    let cut = require_gpu!(scene.shoot("plane_cut", &config(Wireframe), 2));
    expect(&cut, 190, 115, Vec3::ZERO);
    expect(&cut, 214, 115, Vec3::ZERO);
    panel(&mut scene, -1.5, 2., 90., matte(1., 0., 0.));
    let wall = require_gpu!(scene.shoot("plane_wall", &config(Wireframe), 2));
    expect(&wall, 190, 115, Vec3::X);
}

#[test]
fn req_rnd_082_083_transparent_edges_and_sprites_without_solids() {
    let mut scene = flat();
    scene.cube(Vec3::Z, Vec3::splat(2.), matte(1., 0., 0.));
    panel(&mut scene, 0., 0., 90., pane(Vec3::Y));
    let sprite = Sprite {
        rect: Some(PictureRect::new(0, 0, 1, 1)),
        pixels_per_unit: 1.,
        ..Default::default()
    };
    scene
        .doc
        .spawn("Card")
        .position(0., 0., 0.5)
        .component("Sprite", &sprite)
        .build();
    for mode in [Unlit, Wireframe] {
        let mut cfg = RenderConfig::for_2d();
        cfg.debug.mode = Some(mode);
        let empty = require_gpu!(scene.shoot("debug_2d", &cfg, 2));
        expect(&empty, 240, 135, Vec3::ONE);
        expect(&empty, 190, 115, Vec3::splat(0.125));
        cfg.transparent = Transparent::SortedBlended;
        let glass = require_gpu!(scene.shoot("debug_pane", &cfg, 2));
        let color = Vec3::splat(0.0625) + 0.5 * Vec3::Y;
        expect(&glass, 195, 115, color);
        expect(
            &glass,
            190,
            115,
            if mode == Wireframe { Vec3::ZERO } else { color },
        );
        expect(&glass, 240, 135, Vec3::ONE);
        let hidden = require_gpu!(scene.shoot("debug_sprite_behind", &config(mode), 2));
        expect(&hidden, 225, 135, Vec3::X);
    }
}

#[test]
fn req_rnd_082_083_place_and_text_in_both_projections() {
    for scene in [flat(), scene()] {
        check_place(scene);
    }
}
fn check_place(mut scene: TestScene) {
    scene.cube(Vec3::X, Vec3::splat(1.0), matte(0., 1., 0.));
    for mode in [Unlit, Wireframe] {
        for (scale, smoothing) in [
            (1., Smoothing::None),
            (0.5, Smoothing::None),
            (1., Smoothing::FixedView(FixedView::new(240, 135))),
        ] {
            let mut cfg = config(mode);
            cfg.output.scale = scale;
            cfg.smoothing = smoothing;
            let mut renderer = require_gpu!(scene.renderer(&cfg));
            let base = renderer.render(2).expect("mesh");
            assert!(base.get_pixel(290, 126).0[1] > 200);
            let text = TextInWorld::new("Sign").with_look(TextLook::new(1.0));
            renderer
                .world_mut()
                .spawn((text, vibe_engine::core::Transform::from_xyz(-1., 0., 1.)));
            let with = renderer.render(2).expect("text");
            assert!(
                with.pixels()
                    .zip(base.pixels())
                    .filter(|(a, b)| a != b)
                    .count()
                    > 100
            );
        }
    }
}

fn check_texture(shot: &Shot) {
    for y in 90..180 {
        for x in 195..230 {
            expect(shot, x, y, Vec3::new(0.25 * 0.21586, 0.5, 0.75));
            expect(shot, x + 55, y, Vec3::new(0.0, 0.5, 0.0));
        }
    }
}

fn check_width(wire: &Shot, x: u32, y: u32, edge: Vec3, c: Vec3) {
    for i in 0..4 {
        let positions = [
            (x - 50 + i, y + 15),
            (x + 49 - i, y + 15),
            (x + 15, y - 50 + i),
            (x + 15, y + 49 - i),
        ];
        for (a, b) in positions {
            expect(wire, a, b, [edge, c, c, c][i as usize]);
        }
    }
}
