//! The posts of the finest level of a terrain as one grid.

use vibe_engine::assets::terrain::Terrain as TerrainFiles;

/// A grid of heights around the tiles of a level.
pub struct Posts {
    /// Posts along x and z.
    pub count: [usize; 2],
    /// The distance between two posts, in metres.
    pub spacing: f32,
    /// Where the post of lowest x and z is in the world.
    pub low: [f32; 2],
    /// The heights by rows, in metres.
    pub heights: Vec<f32>,
    /// For each cell by rows whether it has no ground.
    pub holes: Vec<bool>,
    /// For each post by rows how far it is from the edge of the road, in metres; far where
    /// the terrain has no map of the road.
    pub to_road: Vec<f32>,
}

impl Posts {
    /// The finest level of a terrain.
    pub fn finest(files: &TerrainFiles) -> Option<Self> {
        let header = &files.header;
        let level = header.levels.first()?;
        let cells = header.tile_cells as usize;
        let low = [0, 1].map(|axis| level.tiles.iter().map(|at| at[axis]).min());
        let high = [0, 1].map(|axis| level.tiles.iter().map(|at| at[axis]).max());
        let (low, high) = ([low[0]?, low[1]?], [high[0]?, high[1]?]);
        let across = [0, 1].map(|axis| (high[axis] - low[axis] + 1) as usize * cells);
        let count = [across[0] + 1, across[1] + 1];
        let mut posts = Self {
            count,
            spacing: level.spacing as f32,
            low: [0, 1].map(|axis| {
                (header.origin[axis] + f64::from(low[axis]) * header.tile_size(0)) as f32
            }),
            heights: vec![header.height_min; count[0] * count[1]],
            holes: vec![true; across[0] * across[1]],
            to_road: vec![f32::MAX; count[0] * count[1]],
        };
        for tile in files.tiles.iter().filter(|tile| tile.at.level == 0) {
            let first = [0, 1].map(|axis| (tile.at.tile[axis] - low[axis]) as usize * cells);
            let road = tile.road.as_ref().map(|road| road.millimetres());
            for (index, code) in tile.heights.codes().iter().enumerate() {
                let (x, z) = (
                    first[0] + index % (cells + 1),
                    first[1] + index / (cells + 1),
                );
                posts.heights[z * count[0] + x] = header.metres(*code);
                let metres = road.map_or(f32::MAX, |road| f32::from(road[index]) / 1000.0);
                posts.to_road[z * count[0] + x] = metres;
            }
            for cell in 0..cells * cells {
                let (x, z) = (first[0] + cell % cells, first[1] + cell / cells);
                posts.holes[z * across[0] + x] = false;
            }
        }
        Some(posts)
    }

    fn height(&self, x: usize, z: usize) -> f32 {
        self.heights[z * self.count[0] + x]
    }

    /// The middle of the grid: x and z in the world.
    pub fn middle(&self) -> [f32; 2] {
        [0, 1].map(|axis| self.low[axis] + (self.count[axis] - 1) as f32 * self.spacing / 2.0)
    }

    /// The height of the post nearest to a place of the world.
    pub fn near(&self, x: f32, z: f32) -> f32 {
        let post = |at: f32, axis: usize| {
            let post = ((at - self.low[axis]) / self.spacing).round().max(0.0) as usize;
            post.min(self.count[axis] - 1)
        };
        self.height(post(x, 0), post(z, 1))
    }

    /// The grid with every second post left out. A cell has ground where its four cells
    /// had.
    pub fn every_second(&self) -> Self {
        let count = self.count.map(|posts| (posts - 1) / 2 + 1);
        let across = [self.count[0] - 1, count[0] - 1, count[1] - 1];
        let kept = (0..count[0] * count[1]).map(|n| (n % count[0] * 2, n / count[0] * 2));
        let hole = |n: usize| {
            let (x, z) = (n % across[1] * 2, n / across[1] * 2);
            (0..4).any(|part| self.holes[(z + part / 2) * across[0] + x + part % 2])
        };
        Self {
            count,
            spacing: self.spacing * 2.0,
            low: self.low,
            heights: kept.clone().map(|(x, z)| self.height(x, z)).collect(),
            holes: (0..across[1] * across[2]).map(hole).collect(),
            to_road: kept
                .map(|(x, z)| self.to_road[z * self.count[0] + x])
                .collect(),
        }
    }

    /// How far a post that [`Posts::every_second`] leaves out lies from the triangles of what
    /// it keeps, in metres; nothing for a post that is kept. A cell is cut from its post at
    /// +z to its post at +x.
    fn off(&self, x: usize, z: usize) -> Option<f32> {
        let between = match (x % 2, z % 2) {
            (0, 0) => return None,
            (1, 0) => (self.height(x - 1, z), self.height(x + 1, z)),
            (0, _) => (self.height(x, z - 1), self.height(x, z + 1)),
            _ => (self.height(x - 1, z + 1), self.height(x + 1, z - 1)),
        };
        Some((f32::midpoint(between.0, between.1) - self.height(x, z)).abs())
    }

    /// How far the posts that [`Posts::every_second`] leaves out lie from the triangles of
    /// what it keeps, as a line of text: for all of them, and for those within 6 m of the
    /// edge of the road.
    pub fn left_out(&self) -> String {
        let (mut all, mut by_road) = (Vec::new(), Vec::new());
        let wide = self.count[0];
        let inside = (1..self.count[1] - 1).flat_map(|z| (1..wide - 1).map(move |x| (x, z)));
        for (x, z) in inside {
            let Some(off) = self.off(x, z) else {
                continue;
            };
            all.push(off);
            if self.to_road[z * wide + x].abs() < 6.0 {
                by_road.push(off);
            }
        }
        format!(
            "posts left out, off the triangles of the rest: {}; within 6 m of the edge of the road: {}",
            spread(&mut all),
            spread(&mut by_road)
        )
    }
}

/// The count, the median, the value that 99 of 100 are under and the largest, in mm.
fn spread(values: &mut [f32]) -> String {
    if values.is_empty() {
        return "none".into();
    }
    values.sort_by(f32::total_cmp);
    let at = |part: f64| values[((values.len() - 1) as f64 * part) as usize] * 1000.0;
    format!(
        "{} posts, median {:.1} mm, 99 of 100 under {:.1} mm, 999 of 1000 under {:.1} mm, most {:.0} mm",
        values.len(),
        at(0.5),
        at(0.99),
        at(0.999),
        at(1.0)
    )
}
