//! Writes the folder of a terrain of any number of levels (REQ-ASSET-045) for a test, with a
//! height for each post of the finest level.

use std::path::{Path, PathBuf};

/// The height of one step of a code, in metres.
const STEP: f32 = 0.001;

/// A terrain of grey ground whose post (0, 0) is at the origin of the world.
pub struct Posts {
    /// Cells along a side of a tile.
    pub cells: i32,
    /// The distance between two posts of the finest level, in metres. Each level after it
    /// has four times as much.
    pub spacing: f32,
    /// The tiles of each level, the finest first.
    pub levels: Vec<Vec<[i32; 2]>>,
    /// The height in metres of a post, counted in posts of the finest level from the
    /// origin, from 0 to 65. A post of a wider level has the height of the finest post at
    /// its place, and no post is moved onto a line between others.
    pub height: fn([i32; 2]) -> f32,
}

impl Posts {
    /// Writes the terrain into a folder of its own and gives the folder.
    pub fn write(&self, name: &str) -> String {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("terrain-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        for (level, tiles) in self.levels.iter().enumerate() {
            for map in ["height", "colour"] {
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

    /// Writes the heights and the colour of one tile of a level.
    fn write_tile(&self, folder: &Path, level: usize, [i, j]: [i32; 2]) {
        let posts = self.cells + 1;
        let stride = 1 << (2 * level);
        let first = [i * self.cells, j * self.cells];
        let inside = (0..posts * posts).map(|n| [first[0] + n % posts, first[1] + n / posts]);
        let codes = inside.flat_map(|post| {
            let metres = (self.height)(post.map(|at| at * stride));
            ((metres / STEP).round() as u16).to_le_bytes()
        });
        let file = folder.join(format!("height/L{level}/x{i}_z{j}.r16"));
        std::fs::write(file, codes.collect::<Vec<u8>>()).expect("the heights");
        let grey = image::Rgb(super::GREY);
        let picture = image::RgbImage::from_pixel(posts as u32, posts as u32, grey);
        let file = folder.join(format!("colour/L{level}/x{i}_z{j}.png"));
        picture.save(file).expect("the colour");
    }

    /// The header of the terrain, the text of `terrain.json`.
    fn header(&self) -> String {
        let level = |(level, tiles): (usize, &Vec<[i32; 2]>)| {
            let each: Vec<String> = tiles.iter().map(|[i, j]| format!("[{i}, {j}]")).collect();
            let spacing = self.spacing * (1 << (2 * level)) as f32;
            format!(
                r#"{{ "spacing": {spacing}, "tiles": [{}] }}"#,
                each.join(", ")
            )
        };
        let levels: Vec<String> = self.levels.iter().enumerate().map(level).collect();
        format!(
            r#"{{ "version": 1, "origin": [0, 0], "height_min": 0.0, "height_max": 65.535,
  "tile_cells": {}, "levels": [ {} ] }}"#,
            self.cells,
            levels.join(", ")
        )
    }
}
