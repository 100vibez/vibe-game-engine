//! What else sees one level give way to another, or keeps a picture of it.

use super::*;
use vibe_engine::renderer::{
    Bloom, BloomSettings, LampShadows, LevelWater, PointLight, Tonemapping,
};

/// Half a second for a change, in frames of a tenth.
fn slowly(nearer: f32) -> MeshLevels {
    MeshLevels::BySize(MeshLevelSettings {
        nearer,
        change_seconds: 0.5,
    })
}

/// The light in a strip of the next picture, just inside of the pixels that a ball at the right
/// edge covers, as a number that grows evenly with it.
fn light_in_strip(renderer: &mut HeadlessRenderer) -> f32 {
    let picture = picture(renderer);
    let strip = (0..SIZE).flat_map(|y| (SIZE - 16..SIZE - 6).map(move |x| (x, y)));
    let values = strip.map(|(x, y)| {
        let value = picture.get_pixel(x, y).0[0];
        assert!(value < 250, "dark enough to be measured");
        (f32::from(value) / 255.0).powf(2.2)
    });
    // The tone curve is turned back.
    values.map(|shown| shown / (1.0 - shown)).sum()
}

// REQ-RND-155, criterion 5
#[test]
fn req_rnd_155_the_glow_from_beside_the_picture_goes_with_the_level() {
    let config = |nearer: f32| {
        let mut config = config(slowly(nearer));
        config.bloom = Bloom::Glow(BloomSettings {
            strength: 100.0,
            ..BloomSettings::default()
        });
        config.tonemapping = Tonemapping::Reinhard;
        config.debug.uniform_sky = Some(0.0);
        config
    };
    // Its middle is outside of the picture, and it reaches in by a few pixels.
    let place = Vec3::new(5.4, 0.0, -8.0);
    let size = FOCAL / place.length();
    let mut bright = model(&[level(16, [40.0; 3]), level(16, RED)], &[size * 0.95]);
    bright.nodes[1].mesh = None;
    let Some(mut renderer) = scene(bright, &[place], &config(1.0)) else {
        return;
    };
    renderer.set_frame_seconds(0.1);
    frame(&mut renderer);
    let with = light_in_strip(&mut renderer);
    // Nothing moves: only the size of the change does.
    let mut after = |nearer| -> Vec<f32> {
        renderer.set_config(config(nearer));
        let mut next = || light_in_strip(&mut renderer);
        (0..7).map(|_| next()).collect()
    };
    let (goes, comes) = (after(1.1), after(0.8));
    let without = goes[6];
    assert!(with > without + 1.0, "it glows: {with} and {without}");
    let shares = |light: &[f32]| -> Vec<f32> {
        let share = |light: &f32| (light - without) / (with - without);
        light.iter().map(share).collect()
    };
    let (goes, comes) = (shares(&goes), shares(&comes));
    for (index, part) in [0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.0].into_iter().enumerate() {
        assert!((goes[index] - (1.0 - part)).abs() < 0.08, "{goes:?}");
        assert!((comes[index] - part).abs() < 0.08, "{comes:?}");
    }
}

// REQ-RND-155, criterion 5
#[test]
fn req_rnd_155_a_change_outlives_a_new_table_and_not_a_new_model() {
    let two = [level(16, RED), level(16, GREEN)];
    let config = config(slowly(1.0));
    let Some(mut renderer) = scene(model(&two, &[0.5]), &[Vec3::ZERO], &config) else {
        return;
    };
    renderer.set_frame_seconds(0.1);
    show_at(&mut renderer, 0.55);
    frame(&mut renderer);
    show_at(&mut renderer, 0.45);
    frame(&mut renderer);
    frame(&mut renderer);
    // Something behind the camera makes a new table.
    add_box(
        &mut renderer,
        Vec3::Z * 50.0,
        Vec3::ONE,
        Material::default(),
    );
    let [red, green] = colours(&picture(&mut renderer));
    let share = green as f32 / (red + green) as f32;
    assert!((share - 0.4).abs() < 0.05, "{share}");
    // Another model of the same name, with the same sizes: what the camera saw of the old one
    // says nothing of it.
    let other = model(&[level(12, RED), level(12, GREEN)], &[0.5]);
    let world = renderer.world_mut();
    let id = world
        .resource_mut::<AssetNames>()
        .handle::<Model>(MODEL)
        .id();
    world
        .resource_mut::<Assets<Model>>()
        .insert_with_id(id, other);
    let new = ViewCounts {
        draw_calls: 1,
        triangles: triangles(12),
    };
    let mut seen = Vec::new();
    while seen.last() != Some(&new) {
        assert!(seen.len() < 20, "{seen:?}");
        let camera = frame(&mut renderer).camera;
        let is_old = camera.triangles.is_multiple_of(triangles(16));
        assert!(is_old || camera == new, "{camera:?} after {seen:?}");
        seen.push(camera);
    }
    assert_eq!(colours(&picture(&mut renderer))[0], 0);
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_the_map_of_a_lamp_that_is_kept_follows_the_choice() {
    let config = |mesh_levels| RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 512 },
        ..config(mesh_levels)
    };
    // The coarse level is empty, so its shadow is gone.
    let mut only_near = model(&[level(16, [0.0; 3]), level(16, RED)], &[0.5]);
    only_near.nodes[1].mesh = None;
    let start = |levels| {
        let mut renderer = scene(only_near.clone(), &[Vec3::NEG_Z * 8.0], &config(levels))?;
        let (middle, size) = (Vec3::new(0.0, -2.0, -8.0), Vec3::new(9.0, 0.1, 9.0));
        add_box(&mut renderer, middle, size, Material::default());
        let lamp = PointLight::new(Vec3::ONE, 20.0).with_intensity(300.0);
        let place = Transform::from_xyz(0.0, 4.0, -8.0);
        renderer.world_mut().spawn((place, lamp.with_shadows(true)));
        renderer.run(3).expect("frames");
        Some(renderer)
    };
    let Some(mut renderer) = start(at_once(1.0)) else {
        return;
    };
    let without = picture(&mut renderer);
    renderer.set_config(config(MeshLevels::Finest));
    renderer.run(2).expect("frames");
    let mut fresh = start(MeshLevels::Finest).expect("a GPU");
    let expected = picture(&mut fresh);
    // Below the ball the picture has the floor alone, so what differs there is the shadow.
    let floor = |picture: &RgbaImage| -> Vec<u8> {
        let rows = (SIZE / 2 + 15..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)));
        rows.map(|(x, y)| picture.get_pixel(x, y).0[0]).collect()
    };
    let pairs = floor(&expected).into_iter().zip(floor(&without));
    let shaded = pairs
        .filter(|(with, without)| without.saturating_sub(*with) > 20)
        .count();
    assert!(shaded > 50, "the ball throws a shadow: {shaded} pixels");
    assert!(picture(&mut renderer) == expected);
    renderer.set_config(config(at_once(1.0)));
    renderer.run(2).expect("frames");
    assert!(picture(&mut renderer) == without);
}

// REQ-RND-155, criterion 5. The mirror is a level coarser than the camera (REQ-RND-093).
#[test]
fn req_rnd_155_water_mirrors_the_new_level_while_the_old_one_goes() {
    let three = [Vec3::X, Vec3::Y, Vec3::Z].map(|light| level(16, (light * 4.0).to_array()));
    let place = Vec3::new(0.0, 3.0, -10.0);
    let eye = Vec3::Y * 1.5;
    let size = FOCAL / place.distance(eye);
    let config = |nearer| config(slowly(nearer));
    let three = model(&three, &[size * 0.95, size * 0.1]);
    let Some(mut renderer) = scene(three, &[place], &config(1.0)) else {
        return;
    };
    let water = Material {
        base_color: Vec4::new(0.001, 0.002, 0.003, 1.0),
        roughness: 0.08,
        ..Default::default()
    };
    renderer.world_mut().spawn((
        Transform::from_scale(Vec3::new(40.0, 1.0, 40.0)),
        Mesh::plane(),
        water,
        LevelWater { ripples: 0.0 },
    ));
    renderer.move_camera(eye, Quat::IDENTITY);
    renderer.set_frame_seconds(0.1);
    // Red, green and blue pixels above the horizon, and below it in the water.
    let halves = |renderer: &mut HeadlessRenderer| {
        let picture = picture(renderer);
        let mut counts = [[0; 3]; 2];
        for (_, y, pixel) in picture.enumerate_pixels() {
            let count = &mut counts[usize::from(y > SIZE / 2)];
            for (colour, count) in count.iter_mut().enumerate() {
                let light = pixel[colour];
                let others = (0..3).filter(|other| *other != colour);
                let is_it = light > 25 && others.map(|o| pixel[o]).all(|o| light / 2 > o);
                *count += usize::from(is_it);
            }
        }
        counts
    };
    renderer.run(2).expect("frames");
    let [above, below] = halves(&mut renderer);
    assert!(above[0] > 30 && below[1] > 30, "{above:?} {below:?}");
    assert_eq!([above[1], above[2], below[0], below[2]], [0; 4]);
    renderer.set_config(config(1.1));
    frame(&mut renderer);
    frame(&mut renderer);
    let [above, below] = halves(&mut renderer);
    assert!(above[0] > 10 && above[1] > 10, "both are seen: {above:?}");
    assert!(below[2] > 30, "one is mirrored: {below:?}");
    assert_eq!([below[0], below[1]], [0, 0], "one is mirrored: {below:?}");
}
