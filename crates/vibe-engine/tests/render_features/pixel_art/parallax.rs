//! Layers of pixel art that follow the camera by a part stay sharp (REQ-RND-070, criterion 6).

use super::*;
use vibe_engine::Parallax;

/// The files of the view, and a sheet that cuts `art.png` into six cells of 16 × 16 pixels
/// and a map that puts them together again.
fn with_layer_files(view: &mut View) {
    let import = ImportSettings {
        generate_mips: Some(false),
        ..nearest()
    };
    let stored = every_value(ART[0], ART[1]);
    let art = crate::sprites::picture(ART[0], ART[1], |x, y| stored.get_pixel(x, y).0);
    let sheet = "picture = 'art.png'\n[grid]\ncell = [16, 16]\ncolumns = 3\nrows = 2\n";
    let map = "tiles = '''\n0 1 2\n3 4 5\n'''\n";
    let files = [
        ("art.png", art),
        ("art.png.vmeta", vmeta(import)),
        ("art.vsheet", sheet.as_bytes().to_vec()),
        ("art.vtiles", map.as_bytes().to_vec()),
    ];
    view.renderer.world_mut().insert_resource(reader(&files));
}

/// Where a layer that follows a camera at `place` pixels of the art by `factor` is moved, in
/// whole pixels: as the camera is put on them, halves go up.
fn moved(place: f32, factor: f32) -> i64 {
    ((1.0 - factor) * place + 0.5 + 1.0 / 128.0).floor() as i64
}

#[test]
fn req_rnd_070_a_layer_of_pixel_art_is_drawn_in_whole_pixels_at_any_factor() {
    let mut view = require_gpu!(View::new(RenderConfig::for_2d()));
    with_layer_files(&mut view);
    let corner = sprite("art.png").with_anchor([0.0, 0.0]);
    let tiles = TileLayer::new("art.vtiles", "art.vsheet");
    let factors = [[0.5, 0.5], [0.0, 0.0], [0.25, 0.75]];
    for factor in factors {
        // The sprite at a part of a pixel, the layer at a whole one; both show `art.png` with
        // its top left corner 20 pixels to the left and 12 up.
        let layer = Parallax::new(factor);
        for is_tiles in [false, true] {
            let world = view.renderer.world_mut();
            let thing = if is_tiles {
                world.spawn((tiles.clone(), at(-20.0, 12.0, 0.0), layer))
            } else {
                world.spawn((corner.clone(), at(-20.3, 12.2, 0.0), layer))
            };
            for ((size, scale), ([x, y], [drawn_x, drawn_y])) in sizes_and_looks() {
                view.renderer.resize(size.0, size.1);
                view.look_from(x, y);
                let shown = view.shoot(&format!("parallax_{}x{}", size.0, size.1));
                let [right, up] = [moved(x, factor[0]), moved(y, factor[1])];
                let corner = [-20 + right - drawn_x, -12 - up + drawn_y];
                let expected = squares(size, scale, corner);
                let what = format!("tiles {is_tiles}, {factor:?} in {size:?} from ({x}, {y})");
                assert_same_bytes(&shown, &expected, &what);
            }
            assert!(view.renderer.world_mut().despawn(thing));
        }
    }
}
