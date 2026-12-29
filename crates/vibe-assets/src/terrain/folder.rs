//! A whole terrain, read from its folder.

use std::path::{Path, PathBuf};

use super::{HeightTile, RoadTile, TerrainError, TerrainHeader, TileAt};

/// The name of the header in the folder of a terrain.
pub const HEADER_FILE: &str = "terrain.json";

/// One tile of a terrain with its maps.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainTile {
    /// Which tile it is.
    pub at: TileAt,
    /// The height of each post.
    pub heights: HeightTile,
    /// The colour of the ground at each post as seen from far, by rows: red, green, blue
    /// and a byte that is not used, 8 bits each in sRGB.
    pub colour: Vec<u8>,
    /// The distance of each post to the edge of the road, for a tile that the header lists
    /// under its road.
    pub road: Option<RoadTile>,
}

/// A terrain with every tile that its header names.
#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    /// The header.
    pub header: TerrainHeader,
    /// The tiles, by level and then by column and row.
    pub tiles: Vec<TerrainTile>,
}

impl Terrain {
    /// Reads the terrain in a folder on the disk.
    ///
    /// # Errors
    ///
    /// When the header is refused, when a file that it names cannot be read, and when a
    /// file does not hold the numbers of its posts.
    pub fn read(folder: &Path) -> Result<Self, TerrainError> {
        Self::read_with(|file| std::fs::read(folder.join(file)).map_err(|err| err.to_string()))
    }

    /// Reads a terrain from wherever `bytes_of` finds its files, by their paths in the
    /// folder of the terrain. Its error is the reason that a file cannot be had.
    ///
    /// # Errors
    ///
    /// As [`Terrain::read`].
    pub fn read_with(
        mut bytes_of: impl FnMut(&Path) -> Result<Vec<u8>, String>,
    ) -> Result<Self, TerrainError> {
        let mut file = |path: PathBuf| match bytes_of(&path) {
            Ok(bytes) => Ok((path, bytes)),
            Err(reason) => Err(TerrainError::File { path, reason }),
        };
        let (path, text) = file(PathBuf::from(HEADER_FILE))?;
        let text = String::from_utf8(text).map_err(|err| TerrainError::File {
            path,
            reason: err.to_string(),
        })?;
        let header = TerrainHeader::parse(&text)?;
        let posts = header.posts();
        let mut tiles = Vec::new();
        for (level, written) in header.levels.iter().enumerate() {
            for &tile in &written.tiles {
                let at = TileAt { level, tile };
                let (_, heights) = file(TerrainHeader::file("height", at, "r16"))?;
                let (path, picture) = file(TerrainHeader::file("colour", at, "png"))?;
                let has_road = level == 0 && header.road.contains(&tile);
                let road = has_road
                    .then(|| file(TerrainHeader::file("road", at, "r16")))
                    .transpose()?;
                tiles.push(TerrainTile {
                    at,
                    heights: HeightTile::from_bytes(posts, &heights)?,
                    colour: colour(posts, &path, &picture)?,
                    road: road
                        .map(|(_, bytes)| RoadTile::from_bytes(posts, &bytes))
                        .transpose()?,
                });
            }
        }
        Ok(Self { header, tiles })
    }
}

/// The colour of a tile from its picture: as many pixels a side as the tile has posts.
fn colour(posts: u32, path: &Path, picture: &[u8]) -> Result<Vec<u8>, TerrainError> {
    let refused = |reason: String| TerrainError::File {
        path: path.to_path_buf(),
        reason,
    };
    let picture = image::load_from_memory(picture).map_err(|err| refused(err.to_string()))?;
    let (width, height) = (picture.width(), picture.height());
    if (width, height) != (posts, posts) {
        return Err(refused(format!(
            "the picture is {width} by {height}, and a tile has {posts} posts a side"
        )));
    }
    Ok(picture.into_rgba8().into_raw())
}
