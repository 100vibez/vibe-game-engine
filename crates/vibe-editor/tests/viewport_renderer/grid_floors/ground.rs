//! Detail on the new floor against the same floor with the original plain material.
use super::*;
use vibe_renderer::TextureMapping;

fn detailed(dir: &TempDir, view: View) -> EditorShell {
    let mut shell = daylight(dir, Some(FLOOR_ALBEDO), view);
    let mut scene = SceneDocument::new("Scene");
    add_daylight(&mut scene);
    *shell.session.active_document_mut().expect("scene") = scene;
    shell.session.show_grid = false;
    shell
}

fn differences(a: &RgbaImage, b: &RgbaImage, x: u32, y: u32) -> [i32; 3] {
    [0, 1, 2].map(|c| i32::from(a[(x, y)][c]) - i32::from(b[(x, y)][c]))
}

#[test]
fn req_editor_289_ground_is_subtle_neutral_and_fades_at_the_horizon() {
    let dir = TempDir::new().expect("dir");
    let mut viewport = Viewport::new();
    let mut plain = daylight(&dir, Some(FLOOR_ALBEDO), View::Start);
    plain.session.show_grid = false;
    let mut with_detail = detailed(&dir, View::Start);
    // The detail is 3 to 6 steps high and is measured to the step: dithering adds one more.
    without_dithering(&mut plain);
    without_dithering(&mut with_detail);
    let a = viewport.settle(&mut plain).0;
    let b = viewport.settle(&mut with_detail).0;
    save("ground_plain", &a);
    save("ground_detail", &b);
    let mut valid = true;
    for (x, y) in [(160, 240), (320, 240), (160, 300), (320, 300)] {
        let samples: Vec<_> = (y..y + 60)
            .flat_map(|j| (x..x + 160).map(move |i| (i, j)))
            .map(|(i, j)| differences(&b, &a, i, j))
            .collect();
        let mut green: Vec<_> = samples.iter().map(|d| d[1]).collect();
        green.sort_unstable();
        let spread = green[green.len() * 95 / 100 - 1] - green[green.len() * 5 / 100 - 1];
        let largest = samples
            .iter()
            .flatten()
            .map(|v| v.abs())
            .max()
            .expect("samples");
        let sums = [0, 1, 2].map(|c| samples.iter().map(|d| d[c]).sum::<i32>());
        eprintln!("{x},{y} spread {spread}, max {largest}, sums {sums:?} over 9600");
        valid &= (3..=6).contains(&spread) && largest <= 4 && sums.iter().all(|v| v.abs() <= 9600);
    }
    // The three colours of a pixel are stored a step apart at most, and a step is one level
    // of the picture: two levels after both pictures were rounded. A graphics card that
    // reads a stored colour less exactly makes some steps half as large again, which can be
    // three levels: an RTX 2080 SUPER reads it as a float of 8 bits, up to 0.4 % off, the
    // software driver within 0.1 % (ADR-0198).
    let error = reading::largest_error();
    let apart = if error > 0.002 { 3 } else { 2 };
    eprintln!(
        "the card reads a stored colour within {:.2} %: {apart} levels apart",
        error * 100.0
    );
    for y in 92..360 {
        for x in 0..640 {
            let d = differences(&b, &a, x, y);
            assert!(
                d.iter().max().expect("rgb") - d.iter().min().expect("rgb") <= apart,
                "{x},{y} {d:?}"
            );
            assert!(y >= 102 || d.iter().all(|v| v.abs() <= 2), "{x},{y} {d:?}");
        }
    }
    assert!(valid);
}

fn margin(off: &RgbaImage, on: &RgbaImage, (x, y): (u32, u32)) -> i32 {
    let patch = (y - 2..=y + 2).flat_map(|j| (x - 2..=x + 2).map(move |i| (i, j)));
    let distance = |a: image::Rgba<u8>, b: image::Rgba<u8>| {
        (0..3).map(|c| i32::from(a[c].abs_diff(b[c]))).sum::<i32>()
    };
    let strongest = patch
        .clone()
        .rev()
        .max_by_key(|&p| distance(on[p], off[p]))
        .expect("patch");
    patch
        .map(|p| distance(on[strongest], off[p]))
        .min()
        .expect("patch")
}

#[test]
fn req_editor_289_grid_is_distinct_from_every_nearby_fleck() {
    let dir = TempDir::new().expect("dir");
    let mut viewport = Viewport::new();
    for (i, view) in VIEWS.into_iter().enumerate() {
        let mut shell = detailed(&dir, view);
        let off = viewport.settle(&mut shell).0;
        save(&format!("ground_off_{view:?}"), &off);
        let effect = measure(&mut viewport, &mut shell, &format!("ground_on_{view:?}"));
        let on = viewport.settle(&mut shell).0;
        let least = on_lines()
            .into_iter()
            .map(|p| margin(&off, &on, pixel(&shell, p)))
            .min()
            .expect("lines");
        eprintln!("{view:?} minimum separation {least}");
        assert!(least >= 6);
        assert_as_strong(effect, BEFORE_PLAIN[i], "detailed floor");
        for (point, channel) in [(Vec3::X * 1.5, 0), (Vec3::Z * 1.5, 2)] {
            let (before, after) = most_changed(&off, &on, &shell, point);
            assert!(hue(after, channel) > hue(before, channel) + 20);
        }
    }
}

#[test]
fn req_editor_289_saved_ground_appears_in_game_and_old_floors_stay_plain() {
    use vibe_engine::render::HeadlessRenderer;
    crate::support::gpu_driver::keep_driver_loaded();
    let dir = TempDir::new().expect("dir");
    let game = |shell: EditorShell, expected| {
        let path = dir.path().join("Day.vscene");
        shell
            .session
            .active_document()
            .expect("scene")
            .save(&path)
            .expect("save");
        let mut scene = SceneDocument::load(path).expect("reopen");
        let material: Material = floor(&mut scene).components["Material"]
            .to_value()
            .expect("material");
        assert_eq!(material.texture_mapping, expected);
        let config = vibe_editor::window::viewport_config();
        HeadlessRenderer::new(scene, config, 640, 360)
            .expect("renderer")
            .render(2)
            .expect("game")
    };
    let a = game(
        daylight(&dir, Some(FLOOR_ALBEDO), View::Start),
        TextureMapping::Mesh,
    );
    let b = game(detailed(&dir, View::Start), TextureMapping::Ground);
    save("ground_game", &b);
    let changed = (240..360)
        .flat_map(|y| (160..480).map(move |x| (x, y)))
        .filter(|&p| a[p] != b[p])
        .count();
    assert!(changed > 9600, "{changed}");
}
mod motion;
mod reading;

#[test]
fn req_editor_289_ground_follows_world_points_when_the_eye_moves() {
    let dir = TempDir::new().expect("dir");
    let mut shell = detailed(&dir, View::Top);
    // The still pattern of dithering stays with the screen, and is as high as the detail.
    without_dithering(&mut shell);
    let mut viewport = Viewport::new();
    let first = viewport.settle(&mut shell).0;
    let camera = &mut shell.session.camera;
    let step = camera.orthographic_height() * 32. / 360.;
    camera.target += camera.rotation() * Vec3::X * step;
    let second = viewport.settle(&mut shell).0;
    let mut aligned = 0;
    let mut stationary = 0;
    for y in 120..240 {
        for x in 200..440 {
            aligned += u32::from(first[(x, y)][1].abs_diff(second[(x - 32, y)][1]));
            stationary += u32::from(first[(x, y)][1].abs_diff(second[(x, y)][1]));
        }
    }
    assert!(aligned * 5 < stationary, "{aligned} vs {stationary}");
}

#[test]
fn req_editor_288_the_disc_is_visible_by_looking_towards_the_sun() {
    let dir = TempDir::new().expect("dir");
    let mut shell = detailed(&dir, View::Start);
    let camera = &mut shell.session.camera;
    camera.look_from(camera.eye(), -vibe_editor::scene::starter::SUN_DIRECTION);
    let picture = Viewport::new().settle(&mut shell).0;
    save("physical_sky_sun", &picture);
    let green = |x| picture[(x, 180)][1];
    // Radius 0.004653 radians at 45 degrees vertically spans about two pixels
    // either side of the centre. The glow alone changes gradually over these six.
    let inside = green(319).min(green(320));
    let outside = green(316).max(green(323));
    assert!(inside > outside.saturating_add(12), "{inside} vs {outside}");
}
