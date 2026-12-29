//! Writes the folder of a small terrain (REQ-ASSET-045) for a test.

use std::path::{Path, PathBuf};

/// Cells along a side of a tile.
pub const CELLS: i32 = 16;
/// The distance between two posts of the fine level, in metres. The wide level has four
/// times as much.
pub const SPACING: f32 = 0.5;
/// The height of one step of a code, in metres.
const STEP: f32 = 0.001;

/// A terrain of two levels whose post (0, 0) is at the origin of the world.
pub struct Ground {
    /// The tiles of the fine level, each 8 m a side.
    pub fine: Vec<[i32; 2]>,
    /// The tiles of the wide level, each 32 m a side. Every fine tile lies in one.
    pub wide: Vec<[i32; 2]>,
    /// The height in metres at a place of the world, from 0 to 65.
    pub height: fn(f32, f32) -> f32,
    /// The colour of the ground, as bytes in sRGB.
    pub colour: [u8; 3],
    /// A road along z: the x of its middle and half its width, in metres.
    pub road: Option<(f32, f32)>,
}

impl Ground {
    /// The tiles `from..to` along x and z.
    pub fn tiles(x: std::ops::Range<i32>, z: std::ops::Range<i32>) -> Vec<[i32; 2]> {
        x.flat_map(|i| z.clone().map(move |j| [i, j])).collect()
    }

    /// The code of a post of the fine level, counted from the origin. Where the fine level
    /// ends, its posts lie on the line between the posts of the wide level, as the form
    /// of a terrain asks, so that the ground has no step there.
    fn fine_code(&self, [x, z]: [i32; 2]) -> u16 {
        let has = |i: i32, j: i32| self.fine.contains(&[i, j]);
        let at = |x: i32, z: i32| (self.height)(x as f32 * SPACING, z as f32 * SPACING);
        let (i, j) = (x.div_euclid(CELLS), z.div_euclid(CELLS));
        // A post on a line between two tiles, where only one of them is there. A post on
        // two such lines is a post of the wide level and is not moved.
        let ends_x = x.rem_euclid(CELLS) == 0 && has(i - 1, j) != has(i, j);
        let ends_z = z.rem_euclid(CELLS) == 0 && has(i, j - 1) != has(i, j);
        let metres = if ends_x && z.rem_euclid(4) != 0 {
            let (first, part) = (z - z.rem_euclid(4), z.rem_euclid(4) as f32 / 4.0);
            at(x, first) + (at(x, first + 4) - at(x, first)) * part
        } else if ends_z && x.rem_euclid(4) != 0 {
            let (first, part) = (x - x.rem_euclid(4), x.rem_euclid(4) as f32 / 4.0);
            at(first, z) + (at(first + 4, z) - at(first, z)) * part
        } else {
            at(x, z)
        };
        (metres / STEP).round() as u16
    }

    /// The code of a post of a level, counted in posts of that level from the origin.
    fn code(&self, level: usize, post: [i32; 2]) -> u16 {
        // A post of the wide level has the number of the fine post at its place.
        let stride = if level == 0 { 1 } else { 4 };
        self.fine_code(post.map(|at| at * stride))
    }

    /// Writes the terrain into a folder of its own and gives the folder.
    pub fn write(&self, name: &str) -> String {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("terrain-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        let levels = [&self.fine, &self.wide];
        for (level, tiles) in levels.iter().enumerate() {
            for map in ["height", "colour", "road"] {
                let made = std::fs::create_dir_all(folder.join(format!("{map}/L{level}")));
                made.expect("a folder for the maps");
            }
            for tile in tiles.iter().copied() {
                self.write_tile(&folder, level, tile);
            }
        }
        std::fs::write(folder.join("terrain.json"), self.header()).expect("the header");
        folder.to_string_lossy().into_owned()
    }

    /// Writes the maps of one tile of a level: its heights, its colour and, for a fine tile
    /// of a ground with a road, how far its posts are from the road.
    fn write_tile(&self, folder: &Path, level: usize, [i, j]: [i32; 2]) {
        let posts = CELLS + 1;
        let inside = (0..posts * posts).map(|n| [i * CELLS + n % posts, j * CELLS + n / posts]);
        let codes = inside
            .clone()
            .flat_map(|post| self.code(level, post).to_le_bytes());
        let file = folder.join(format!("height/L{level}/x{i}_z{j}.r16"));
        std::fs::write(file, codes.collect::<Vec<u8>>()).expect("the heights");
        let [r, g, b] = self.colour;
        let picture =
            image::RgbImage::from_pixel(posts as u32, posts as u32, image::Rgb([r, g, b]));
        let file = folder.join(format!("colour/L{level}/x{i}_z{j}.png"));
        picture.save(file).expect("the colour");
        if let (0, Some((middle, half))) = (level, self.road) {
            let apart = inside.flat_map(|[x, _]| {
                let metres = (x as f32 * SPACING - middle).abs() - half;
                ((metres * 1000.0).round() as i16).to_le_bytes()
            });
            let file = folder.join(format!("road/L0/x{i}_z{j}.r16"));
            std::fs::write(file, apart.collect::<Vec<u8>>()).expect("the road");
        }
    }

    /// The header of the terrain, the text of `terrain.json`.
    fn header(&self) -> String {
        let list = |tiles: &[[i32; 2]]| {
            let each: Vec<String> = tiles.iter().map(|[i, j]| format!("[{i}, {j}]")).collect();
            each.join(", ")
        };
        let road = self.road.map_or(String::new(), |_| {
            format!(
                r#", "road": {{ "unit": "mm", "tiles": [{}] }}"#,
                list(&self.fine)
            )
        });
        format!(
            r#"{{ "version": 1, "origin": [0, 0], "height_min": 0.0, "height_max": 65.535,
  "tile_cells": {CELLS},
  "levels": [ {{ "spacing": {SPACING}, "tiles": [{}] }}, {{ "spacing": {}, "tiles": [{}] }} ]{road} }}"#,
            list(&self.fine),
            SPACING * 4.0,
            list(&self.wide),
        )
    }
}
