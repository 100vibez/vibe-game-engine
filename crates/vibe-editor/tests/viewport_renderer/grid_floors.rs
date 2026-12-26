//! The grid over a floor that lies at its height keeps to the floor's brightness, and over
//! empty space it is as it was (REQ-EDITOR-180, criterion 8).
//!
//! The scenes are that of File > New Scene (REQ-EDITOR-097): a sun, a sky and the plain
//! floor, with the floor's albedo changed to that of the demo's floors, or without the floor.
//! What a line does to a pixel is measured against the same picture without the grid.

use glam::Vec3;
use image::RgbaImage;
use tempfile::TempDir;
use vibe_editor::scene::starter::{add_daylight, FLOOR_ALBEDO, FLOOR_THICKNESS};
use vibe_editor::shell::EditorShell;
use vibe_editor::viewport::AxisView;
use vibe_engine::renderer::Material;
use vibe_scene::{ComponentData, SceneDocument};

use super::grid::{pixel, start_pitch};
use super::{shell, without_dithering};
mod ground;
use crate::support::viewport::{save, Viewport};

/// The albedo of a floor that is about as dark in the picture as the floorboards of the
/// demo's Room (a level of 40 of 255), and of one about as bright as the Courtyard's cobbles
/// in the sun (a level of 100).
const DARK: f32 = 0.02;
const MID: f32 = 0.12;

/// The views of the tests: the start view of the editor in perspective, and the Top view in
/// orthographic projection from 10 metres.
#[derive(Clone, Copy, Debug)]
enum View {
    Start,
    Top,
}

const VIEWS: [View; 2] = [View::Start, View::Top];

/// A new scene seen from `view`, with its floor of `albedo`, or without a floor.
fn daylight(dir: &TempDir, floor: Option<f32>, view: View) -> EditorShell {
    daylight_coloured(dir, floor.map(|albedo| [albedo; 3]), view)
}

/// A new scene seen from `view`, with its floor of the albedo `albedo` in red, green and
/// blue, or without a floor.
fn daylight_coloured(dir: &TempDir, floor: Option<[f32; 3]>, view: View) -> EditorShell {
    let mut scene = SceneDocument::new("Scene");
    add_daylight(&mut scene);
    match floor {
        None => scene.entities.retain(|entity| entity.name != "Floor"),
        Some(albedo) => set_albedo(&mut scene, albedo),
    }
    let mut shell = shell(dir, scene);
    let camera = &mut shell.session.camera;
    camera.target = Vec3::ZERO;
    match view {
        View::Start => {
            camera.pitch = start_pitch(camera.fov);
            camera.distance = 10.0;
        }
        View::Top => {
            camera.orthographic = true;
            camera.look_along(AxisView::Top);
            camera.distance = 10.0;
        }
    }
    shell
}

fn floor(scene: &mut SceneDocument) -> &mut vibe_scene::EntityData {
    scene
        .entities
        .iter_mut()
        .find(|entity| entity.name == "Floor")
        .expect("a new scene has a floor")
}

fn set_albedo(scene: &mut SceneDocument, [r, g, b]: [f32; 3]) {
    let floor = floor(scene);
    let data = floor.components.get_mut("Material").expect("a material");
    let mut material: Material = data.to_value().expect("a material");
    material.base_color = glam::Vec4::new(r, g, b, 1.0);
    material.texture_mapping = vibe_renderer::TextureMapping::Mesh;
    *data = ComponentData::from_value(&material).expect("a material");
}

/// Points on lines of every metre, away from where two lines cross and from the axes.
fn on_lines() -> Vec<Vec3> {
    let along = [-1.6, -1.3, 1.3, 1.6, 2.4, 2.7];
    let mut points = Vec::new();
    for line in [-2.0, 1.0, 2.0] {
        for at in along {
            points.push(Vec3::new(line, 0.0, at));
            points.push(Vec3::new(at, 0.0, line));
        }
    }
    points
}

/// What the lines do to the pixels they cover: the largest change of a pixel, in levels of
/// 255 summed over red, green and blue, the largest change as a share of the pixel's own sum
/// without the grid, and the change at the faintest of the points measured.
#[derive(Debug, Clone, Copy)]
struct Effect {
    levels: f32,
    share: f32,
    faintest: f32,
}

/// Draws `shell` without and with the grid until each picture has settled, and measures
/// what the lines do near each point of [`on_lines`]: the pixel within 2 pixels that the
/// grid changes most.
fn measure(viewport: &mut Viewport, shell: &mut EditorShell, name: &str) -> Effect {
    shell.session.show_grid = false;
    let plain = viewport.settle(shell).0;
    shell.session.show_grid = true;
    let with_grid = viewport.settle(shell).0;
    save(name, &with_grid);
    let mut effect = Effect {
        levels: 0.0,
        share: 0.0,
        faintest: f32::MAX,
    };
    for point in on_lines() {
        let (levels, share) = strongest_near(&plain, &with_grid, pixel(shell, point));
        effect.faintest = effect.faintest.min(levels);
        effect.levels = effect.levels.max(levels);
        effect.share = effect.share.max(share);
    }
    eprintln!("{name}: {effect:?}");
    effect
}

/// The change of the pixel within 2 pixels of `at` that the grid changes most, summed over
/// the channels, and as a share of that pixel's sum without the grid.
fn strongest_near(plain: &RgbaImage, with_grid: &RgbaImage, (x, y): (u32, u32)) -> (f32, f32) {
    let sum = |p: &image::Rgba<u8>| (0..3).map(|c| f32::from(p[c])).sum::<f32>();
    let around = (y - 2..=y + 2).flat_map(|y| (x - 2..=x + 2).map(move |x| (x, y)));
    around
        .map(|(x, y)| {
            let (before, after) = (plain.get_pixel(x, y), with_grid.get_pixel(x, y));
            let change: f32 = (0..3)
                .map(|c| f32::from(before[c].abs_diff(after[c])))
                .sum();
            (change, change / sum(before).max(1.0))
        })
        .fold(
            (0.0, 0.0),
            |best, next| {
                if next.0 > best.0 {
                    next
                } else {
                    best
                }
            },
        )
}

/// What the lines did before they kept to the floor's brightness (issue #853), measured by
/// [`measure`] in the start view and the Top view: over empty space and over the plain floor
/// of a new scene; on the dark floor they changed a pixel by 2.28 and 3.02 times its
/// brightness, by 260 and 275 levels, and on the mid one by 0.49 and 0.51, by 142 and 144.
const BEFORE_EMPTY: [Effect; 2] = [
    Effect {
        levels: 107.0,
        share: 0.29,
        faintest: 42.0,
    },
    Effect {
        levels: 104.0,
        share: 0.29,
        faintest: 68.0,
    },
];
const BEFORE_DARK: [f32; 2] = [260.0, 275.0];
const BEFORE_MID: [f32; 2] = [142.0, 144.0];
const BEFORE_PLAIN: [Effect; 2] = [
    Effect {
        levels: 66.0,
        share: 0.14,
        faintest: 24.0,
    },
    Effect {
        levels: 65.0,
        share: 0.14,
        faintest: 42.0,
    },
];

/// Fails unless `now` is at least 90 % as strong as `before`, at its strongest and at its
/// faintest point.
fn assert_as_strong(now: Effect, before: Effect, what: &str) {
    assert!(
        now.levels >= 0.9 * before.levels && now.faintest >= 0.9 * before.faintest,
        "{what}: {now:?}, before {before:?}"
    );
}

/// The change of a line at its faintest point on a floor at the grid's height, at the
/// least: 6 levels in each channel, a thin guide that can be read at 1x.
const READABLE: f32 = 18.0;

/// REQ-EDITOR-180, criterion 8: over floors as dark as the demo's, a line of the grid changes
/// a pixel by at most half as many levels as before, and still by at least [`READABLE`];
/// over the plain floor of a new scene and over empty space it is as strong as before. In the
/// start view and in the Top view.
#[test]
fn req_editor_180_lines_on_a_floor_keep_to_its_brightness() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    for (index, view) in VIEWS.into_iter().enumerate() {
        let name = |what: &str| format!("grid_on_{what}_{view:?}");
        let mut empty = daylight(&dir, None, view);
        let empty = measure(&mut viewport, &mut empty, &name("nothing"));
        assert_as_strong(empty, BEFORE_EMPTY[index], &name("nothing"));
        let mut plain = daylight(&dir, Some(FLOOR_ALBEDO), view);
        let plain = measure(&mut viewport, &mut plain, &name("plain_floor"));
        assert_as_strong(plain, BEFORE_PLAIN[index], &name("plain_floor"));
        let floors = [
            ("dark_floor", DARK, BEFORE_DARK),
            ("mid_floor", MID, BEFORE_MID),
        ];
        for (what, albedo, before) in floors {
            let mut shell = daylight(&dir, Some(albedo), view);
            let effect = measure(&mut viewport, &mut shell, &name(what));
            let most = 0.5 * before[index];
            assert!(effect.levels <= most, "{}: {effect:?}", name(what));
            assert!(effect.faintest >= READABLE, "{}: {effect:?}", name(what));
        }
    }
}

/// REQ-EDITOR-180, criterion 8: a floor a little below the plane of the grid counts as lying
/// in it, and one half a metre below is seen through the grid as through empty space.
#[test]
fn req_editor_180_a_floor_well_below_the_plane_is_empty_space() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    for (index, view) in VIEWS.into_iter().enumerate() {
        let mut at = |top: f32| {
            let mut shell = daylight(&dir, Some(DARK), view);
            let document = shell.session.active_document_mut().expect("a scene");
            floor(document).transform.position.y = top - FLOOR_THICKNESS / 2.0;
            let name = format!("grid_on_dark_floor_at_{top}_{view:?}");
            measure(&mut viewport, &mut shell, &name)
        };
        let (on_it, below) = (at(-0.03), at(-0.5));
        assert!(
            on_it.levels <= 0.5 * BEFORE_DARK[index],
            "{view:?}: {on_it:?}"
        );
        assert!(
            below.levels >= 0.9 * BEFORE_DARK[index],
            "{view:?}: {below:?}"
        );
    }
}

/// The pixel within 2 pixels of `point` that the grid changes most, without and with the
/// grid.
fn most_changed(
    plain: &RgbaImage,
    with_grid: &RgbaImage,
    shell: &EditorShell,
    point: Vec3,
) -> ([i32; 3], [i32; 3]) {
    let (x, y) = pixel(shell, point);
    let around = (y - 2..=y + 2).flat_map(|y| (x - 2..=x + 2).map(move |x| (x, y)));
    let rgb = |p: &image::Rgba<u8>| [0, 1, 2].map(|c| i32::from(p[c]));
    let change = |&(x, y): &(u32, u32)| {
        let (a, b) = (rgb(plain.get_pixel(x, y)), rgb(with_grid.get_pixel(x, y)));
        (0..3).map(|c| (a[c] - b[c]).abs()).sum::<i32>()
    };
    let (x, y) = around.max_by_key(change).expect("a pixel");
    (rgb(plain.get_pixel(x, y)), rgb(with_grid.get_pixel(x, y)))
}

/// How much more of `channel` than of the others a pixel has.
fn hue(pixel: [i32; 3], channel: usize) -> i32 {
    let others = (0..3).filter(|c| *c != channel).map(|c| pixel[c]).max();
    pixel[channel] - others.expect("two other channels")
}

/// REQ-EDITOR-180, criterion 8: on a floor of red-brown boards at the grid's height, the X
/// axis is redder than the floor and the Z axis bluer and brighter in blue, in the start view
/// and the Top view: they read as the axes in their colours, not as dark lines.
#[test]
fn req_editor_180_the_axes_keep_their_colours_on_a_floor() {
    let dir = TempDir::new().expect("temp dir");
    let mut viewport = Viewport::new();
    for view in VIEWS {
        let mut shell = daylight_coloured(&dir, Some([0.05, 0.02, 0.01]), view);
        shell.session.show_grid = false;
        let plain = viewport.settle(&mut shell).0;
        shell.session.show_grid = true;
        let with_grid = viewport.settle(&mut shell).0;
        save(&format!("grid_axes_on_boards_{view:?}"), &with_grid);
        for at in [1.5, -2.5] {
            let (floor, x_axis) = most_changed(&plain, &with_grid, &shell, Vec3::X * at);
            assert!(
                hue(x_axis, 0) > hue(floor, 0) + 20,
                "{view:?}, X: {floor:?} to {x_axis:?}"
            );
            let (floor, z_axis) = most_changed(&plain, &with_grid, &shell, Vec3::Z * at);
            assert!(
                hue(z_axis, 2) > hue(floor, 2) + 20,
                "{view:?}, Z: {floor:?} to {z_axis:?}"
            );
            assert!(
                z_axis[2] > floor[2] + 20,
                "{view:?}, Z: {floor:?} to {z_axis:?}"
            );
        }
    }
}
