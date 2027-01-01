//! What hides a text and what lights it, its outline and its shadow (REQ-TEXT-006, criteria 4
//! to 6).

use image::Rgba;

use super::stage::*;
use crate::common::*;
use crate::text_on_screen::screen::{have_color, linear, near, pixels_of, Ink};
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{
    DebugVisualization, OutputSettings, RenderConfig, ScreenPlace, Tonemapping,
};

const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
const GREEN: Rgba<u8> = Rgba([0, 255, 0, 255]);
const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

/// A world in which a black cube hides the left half of what is at the middle.
fn half_hidden() -> Option<Stage> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    let place = Vec3::new(-1.0, 0.0, 1.0);
    scene.cube(place, Vec3::new(2.0, 2.0, 0.2), matte(0.0, 0.0, 0.0));
    Stage::of(scene, &RenderConfig::default())
}

#[test]
fn req_text_006_4_objects_in_front_hide_a_text() {
    let mut stage = require_gpu!(half_hidden());
    let middle = WIDTH as i32 / 2;
    let text = white("HHHHHHHH", 0.5);
    let behind = stage.alone(text.clone(), Transform::default()).ink();
    assert!(near(behind.left, middle, 3), "{behind:?}");

    let place = Transform::from_position(Vec3::new(0.0, 0.0, 1.5));
    let in_front = stage.alone(text.clone(), place).ink();
    assert!(
        near(in_front.left + in_front.right, 2 * middle, 2),
        "{in_front:?}"
    );

    let over = text.over_objects();
    stage.add(over, Transform::default());
    let over = stage.light().ink();
    stage.save("over_objects");
    assert!(near(over.left + over.right, 2 * middle, 2), "{over:?}");
    assert!(near(over.right, behind.right, 1), "{over:?} {behind:?}");
}

#[test]
fn req_text_006_4_a_text_hides_the_texts_behind_it() {
    let mut stage = require_gpu!(stage_without_tone_mapping());
    let text = |color, size| {
        let look = TextLook::new(size).with_color(linear(color));
        TextInWorld::new("HHH").with_look(look).shining(1.0)
    };
    let at = |z| Transform::from_position(Vec3::new(0.0, 0.0, z));
    // The order in which they are made does not matter.
    let near_by = stage.add(text(RED, 1.0), at(0.5));
    stage.add(text(GREEN, 1.2), at(0.0));
    let mut count = |color| pixels_of(&stage.picture(), color).len() as i32;
    let red = count(RED);
    assert!(red > 500 && count(GREEN) > 100, "{red}");
    stage.renderer.world_mut().despawn(near_by);
    stage.add(text(RED, 1.0), at(0.5));
    assert_eq!(pixels_of(&stage.picture(), RED).len() as i32, red);

    // Farther away, but objects do not hide it.
    stage.add(text(BLUE, 1.0).over_objects(), at(-1.0));
    let blue = pixels_of(&stage.picture(), BLUE).len() as i32;
    let mut other = stage_without_tone_mapping().expect("there is a GPU");
    other.add(text(BLUE, 1.0), at(-1.0));
    let only_blue = pixels_of(&other.picture(), BLUE).len() as i32;
    assert!(near(blue, only_blue, 5), "{blue} {only_blue}");
}

/// A world with a sun that shines on what looks at the camera.
fn in_the_sun(strength: f32) -> Option<Stage> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    let direction = Vec3::new(0.0, -0.5, -1.0).normalize();
    scene.sun(DirectionalLight::new(direction, Vec3::ONE).with_intensity(strength));
    Stage::of(scene, &RenderConfig::default())
}

fn brightest(light: &Light) -> f32 {
    light.green().fold(0.0, f32::max)
}

#[test]
fn req_text_006_5_the_scene_lights_a_text_or_it_shines_on_its_own() {
    let lit = TextInWorld::new("HHH").with_look(TextLook::new(1.0));
    let shining = lit.clone().shining(1.0);
    let light = |sun: f32, text: &TextInWorld| {
        let mut stage = in_the_sun(sun)?;
        Some(brightest(&stage.alone(text.clone(), Transform::default())))
    };
    let (dark, sun, strong) = (
        require_gpu!(light(0.0, &lit)),
        require_gpu!(light(2.0, &lit)),
        require_gpu!(light(4.0, &lit)),
    );
    println!("lit: {dark} {sun} {strong}");
    assert!(dark < 0.2 && sun > dark + 0.3, "{dark} {sun}");
    let (once, twice) = (sun - dark, strong - dark);
    assert!((twice / once - 2.0).abs() < 0.05, "{once} {twice}");

    for sun in [0.0, 4.0] {
        let own = require_gpu!(light(sun, &shining));
        assert!((own - 1.0).abs() < 0.01, "with a sun of {sun}: {own}");
    }
    // Brighter than white.
    let bright = require_gpu!(light(0.0, &shining.shining(5.0)));
    assert!((bright - 5.0).abs() < 0.05, "{bright}");
}

/// A text has the light of a wall of the same colour at its place.
#[test]
fn req_text_006_5_a_lit_text_is_as_bright_as_a_wall() {
    let mut stage = require_gpu!(in_the_sun(2.0));
    let mut look = TextLook::new(2.0);
    look.color = [0.5, 0.5, 0.5, 1.0];
    let text = TextInWorld::new("H").with_look(look);
    let of_text = brightest(&stage.alone(text, Transform::default()));

    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    let direction = Vec3::new(0.0, -0.5, -1.0).normalize();
    scene.sun(DirectionalLight::new(direction, Vec3::ONE).with_intensity(2.0));
    let mut wall = matte(0.5, 0.5, 0.5);
    wall.roughness = 1.0;
    let (place, size) = (Vec3::new(0.0, 0.0, -0.5), Vec3::new(1.0, 1.0, 1.0));
    scene.cube(place, size, wall);
    let mut stage = Stage::of(scene, &RenderConfig::default()).expect("there is a GPU");
    let of_wall = stage.light().at(WIDTH / 2, HEIGHT / 2);
    assert!(
        (of_text / of_wall - 1.0).abs() < 0.03,
        "{of_text} {of_wall}"
    );
}

// REQ-RND-172, criterion 6: a colour above white ends at white, as that of a wall does
#[test]
fn req_rnd_172_the_colour_of_a_lit_text_ends_at_white() {
    let mut stage = require_gpu!(in_the_sun(2.0));
    let mut light = |green: f32| {
        let mut look = TextLook::new(2.0);
        look.color = [0.3, green, 0.2, 1.0];
        let text = TextInWorld::new("H").with_look(look);
        brightest(&stage.alone(text, Transform::default()))
    };
    let [half, white, above] = [0.5, 1.0, 2.0].map(&mut light);
    assert!(white > 1.9 * half, "{half}, {white}");
    assert!((above / white - 1.0).abs() < 0.01, "{above}, {white}");
}

// REQ-RND-172, criterion 6: also in the views that show the colours without the light
#[test]
fn req_rnd_172_the_colour_of_a_lit_text_ends_at_white_without_light() {
    for view in [DebugVisualization::Unlit, DebugVisualization::Wireframe] {
        let mut config = RenderConfig::default();
        config.debug.mode = Some(view);
        let mut stage = require_gpu!(Stage::new(&config));
        for alpha in [0.5, 1.0] {
            let mut light = |green: f32, shines: bool| {
                let mut look = TextLook::new(2.0);
                look.color = [0.3, green, 0.2, alpha];
                let text = TextInWorld::new("H").with_look(look);
                let text = if shines { text.shining(1.0) } else { text };
                stage.alone(text, Transform::default())
            };
            let [half, white, above] = [0.5, 1.0, 2.0].map(|green| light(green, false));
            // Also at the edges, which are as bright as white only in part.
            let brighter = above.green().zip(white.green());
            let brighter = brighter.filter(|(above, white)| (above - white).abs() > 0.001);
            assert_eq!(brighter.count(), 0, "{view:?}, alpha {alpha}");

            let (half, white) = (brightest(&half), brightest(&white));
            let what = format!("{view:?}, alpha {alpha}: {half}, {white}");
            assert!(white - half > 0.45 * alpha, "{what}");
            // What shines has no end: its colour is its light.
            let shining = brightest(&light(2.0, true));
            assert!(shining - white > 0.9 * alpha, "{what}, {shining}");
        }
    }
}

#[test]
fn req_text_006_5_objects_cast_shadows_on_a_lit_text() {
    let picture = |shadows: bool| {
        let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
        // The sun comes from above and in front, and a board above the camera takes its light.
        let direction = Vec3::new(0.0, -1.0, -1.0).normalize();
        scene.sun(DirectionalLight::new(direction, Vec3::ONE).with_shadows(true));
        let (place, size) = (Vec3::new(0.0, 4.0, 4.0), Vec3::new(6.0, 0.2, 3.0));
        scene.cube(place, size, matte(0.5, 0.5, 0.5));
        let mut config = RenderConfig::default();
        if shadows {
            cast_shadows(&mut config);
        }
        let mut stage = Stage::of(scene, &config)?;
        let text = TextInWorld::new("HHH").with_look(TextLook::new(1.0));
        Some(stage.alone(text, Transform::default()))
    };
    let (lit, dark) = (require_gpu!(picture(false)), require_gpu!(picture(true)));
    let middle = |light: &Light| {
        let rows = HEIGHT / 2 - 10..HEIGHT / 2 + 10;
        let pixels = rows.flat_map(|y| (WIDTH / 2 - 20..WIDTH / 2 + 20).map(move |x| (x, y)));
        pixels.map(|(x, y)| light.at(x, y)).fold(0.0, f32::max)
    };
    let (lit, dark) = (middle(&lit), middle(&dark));
    assert!(dark < 0.4 * lit, "{dark} in the shadow, {lit} in the sun");
}

/// Exposure changes a text as it changes everything in the world.
#[test]
fn req_text_006_exposure_changes_a_text_in_the_world() {
    let shown = |stops: f32| {
        let config = RenderConfig {
            output: OutputSettings {
                exposure: stops,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut stage = Stage::new(&config)?;
        let text = white("HHH", 1.0).shining(0.2);
        stage.add(text, Transform::default());
        stage.picture().pixels().map(|pixel| pixel.0[1]).max()
    };
    let (normal, brighter) = (require_gpu!(shown(0.0)), require_gpu!(shown(1.0)));
    assert!(brighter > normal + 20, "{normal} {brighter}");
}

/// A world whose light is shown as it is, so that 0 and 1 are black and full light.
fn stage_without_tone_mapping() -> Option<Stage> {
    Stage::new(&RenderConfig {
        tonemapping: Tonemapping::None,
        ..Default::default()
    })
}

/// The same look on the screen and in the world, at the same place.
fn both(look: &TextLook) -> Option<[image::RgbaImage; 2]> {
    let mut stage = stage_without_tone_mapping()?;
    let on_screen = TextOnScreen::new("Wave")
        .with_look(look.clone())
        .at(ScreenPlace::Center, [0.0; 2]);
    let entity = stage.renderer.world_mut().spawn(on_screen);
    let on_screen = stage.picture();
    assert!(stage.renderer.world_mut().despawn(entity));
    let in_world = TextInWorld::new("Wave")
        .with_look(look.clone())
        .sized_on_screen()
        .facing_camera()
        .shining(1.0);
    stage.add(in_world, Transform::default());
    Some([on_screen, stage.picture()])
}

#[test]
fn req_text_006_6_outline_and_shadow_are_those_of_a_text_on_the_screen() {
    let plain = TextLook::new(60.0);
    let outline = plain.clone().with_outline(4.0, linear(RED));
    let shadow = plain.clone().with_shadow(6.0, linear(BLUE));
    let all = outline.clone().with_shadow(8.0, linear(BLUE));
    let looks = [
        ("outline", outline, vec![WHITE, RED]),
        ("shadow", shadow, vec![WHITE, BLUE]),
        ("outline_and_shadow", all, vec![WHITE, RED, BLUE]),
    ];
    for (name, look, colors) in looks {
        let [on_screen, in_world] = require_gpu!(both(&look));
        let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
        let file = folder.join(format!("world_text_{name}.png"));
        in_world.save(file).expect("save image");
        for color in colors {
            let (a, b) = (pixels_of(&on_screen, color), pixels_of(&in_world, color));
            let (count_a, count_b) = (a.len() as f32, b.len() as f32);
            assert!(count_a > 300.0, "{name}, {color:?}: {count_a} pixels");
            // A text on the screen rounds its outline up to whole pixels.
            let off = (count_b / count_a - 1.0).abs();
            assert!(off < 0.2, "{name}, {color:?}: {count_a} {count_b}");
            let ink = |pixels: Vec<(u32, u32)>| Ink::around(pixels.into_iter()).expect("seen");
            let (a, b) = (ink(a), ink(b));
            println!("{name}, {color:?}: {count_a} {count_b} {a:?} {b:?}");
            for (a_edge, b_edge) in a.edges().into_iter().zip(b.edges()) {
                assert!(near(a_edge, b_edge, 2), "{name}, {color:?}: {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn req_text_006_6_outline_and_shadow_are_behind_the_glyphs() {
    let mut stage = require_gpu!(stage_without_tone_mapping());
    let look = TextLook::new(1.0);
    let mut picture = |look: TextLook| {
        let text = TextInWorld::new("WWW").with_look(look).shining(1.0);
        let entity = stage.add(text, Transform::default());
        let picture = stage.picture();
        assert!(stage.renderer.world_mut().despawn(entity));
        picture
    };
    let glyphs = pixels_of(&picture(look.clone()), WHITE);
    let outlined = picture(look.clone().with_outline(0.06, linear(RED)));
    assert!(
        have_color(&outlined, &glyphs, WHITE),
        "the outline is behind"
    );
    assert!(pixels_of(&outlined, RED).len() > 300);
    let shadowed = picture(look.with_shadow(0.1, linear(BLUE)));
    assert!(
        have_color(&shadowed, &glyphs, WHITE),
        "the shadow is behind"
    );
    assert!(pixels_of(&shadowed, BLUE).len() > 300);
}
