//! The maps of one tile, as they lie in their files: numbers by rows, without a header.

use super::TerrainError;

/// The number of the index map that stands for no ground: a hole.
pub const HOLE: u8 = 255;

/// The heights of one tile: a code for each post, by rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeightTile {
    posts: u32,
    codes: Vec<u16>,
}

impl HeightTile {
    /// Reads the bytes of a height file: for each post two bytes, the lower first.
    ///
    /// # Errors
    ///
    /// When the file does not have the bytes of a tile of `posts` by `posts` posts.
    pub fn from_bytes(posts: u32, bytes: &[u8]) -> Result<Self, TerrainError> {
        let pairs = pairs(posts, bytes)?;
        let codes = pairs.map(u16::from_le_bytes).collect();
        Ok(Self { posts, codes })
    }

    /// A tile from its codes, by rows.
    ///
    /// # Panics
    ///
    /// When there are not `posts` times `posts` codes.
    #[must_use]
    pub fn from_codes(posts: u32, codes: Vec<u16>) -> Self {
        assert_eq!(
            codes.len(),
            (posts * posts) as usize,
            "one code for each post"
        );
        Self { posts, codes }
    }

    /// Posts along one side.
    #[must_use]
    pub fn posts(&self) -> u32 {
        self.posts
    }

    /// The codes, by rows: rows go to +z, columns to +x.
    #[must_use]
    pub fn codes(&self) -> &[u16] {
        &self.codes
    }

    /// The code of one post.
    ///
    /// # Panics
    ///
    /// When the tile has no such post.
    #[must_use]
    pub fn code(&self, column: u32, row: u32) -> u16 {
        assert!(
            column < self.posts && row < self.posts,
            "a post of the tile"
        );
        self.codes[(row * self.posts + column) as usize]
    }
}

/// The distance to the edge of the road for each post of one tile, in millimetres on the
/// plan: below zero inside the paved part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoadTile {
    posts: u32,
    millimetres: Vec<i16>,
}

impl RoadTile {
    /// Reads the bytes of a road file: for each post two bytes with a sign, the lower first.
    ///
    /// # Errors
    ///
    /// When the file does not have the bytes of a tile of `posts` by `posts` posts.
    pub fn from_bytes(posts: u32, bytes: &[u8]) -> Result<Self, TerrainError> {
        let pairs = pairs(posts, bytes)?;
        let millimetres = pairs.map(i16::from_le_bytes).collect();
        Ok(Self { posts, millimetres })
    }

    /// Posts along one side.
    #[must_use]
    pub fn posts(&self) -> u32 {
        self.posts
    }

    /// The distances, by rows.
    #[must_use]
    pub fn millimetres(&self) -> &[i16] {
        &self.millimetres
    }
}

/// The bytes of a file of two bytes a post, pair by pair.
fn pairs(posts: u32, bytes: &[u8]) -> Result<impl Iterator<Item = [u8; 2]> + '_, TerrainError> {
    let wanted = (posts as usize) * (posts as usize) * 2;
    if bytes.len() != wanted {
        return Err(TerrainError::Size {
            posts,
            wanted,
            found: bytes.len(),
        });
    }
    Ok(bytes.as_chunks::<2>().0.iter().copied())
}
