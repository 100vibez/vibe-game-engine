//! The header of a built world (REQ-SCENE-036): where the content of the world is.

use serde::{Deserialize, Serialize};

use super::{Cell, GridSettings};
use crate::runtime::{after_head, body, head};
use crate::{AxisBox, SceneError};

/// The version of the form of the header of a world. It changes when [`WorldHeader`] or
/// [`CellOfWorld`] changes; older bytes are then refused and the world is built again.
pub const WORLD_HEADER_VERSION: u32 = 1;

/// The first bytes of the header of a world.
pub(crate) const WORLD_MARK: &[u8; 4] = b"VWLD";

/// What a game reads of a built world before it loads a cell: the grid, and the cells that
/// have content.
///
/// The header has nothing for each entity. Its size follows from the number of its cells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldHeader {
    /// The grid that the cells are of.
    pub grid: GridSettings,
    /// The cells that have content, in the order of their level, then x, then z. A cell
    /// without content is not here.
    pub cells: Vec<CellOfWorld>,
}

/// A cell of a built world, as its header has it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellOfWorld {
    /// The level and the place of the cell in the grid.
    pub cell: Cell,
    /// The box around the units of the cell. It can reach out of the square of the cell: a
    /// unit is in the cell that holds the centre of its box.
    pub bounds: AxisBox,
    /// The number of the entities of the cell.
    pub entities: u32,
}

fn unreadable(why: String) -> SceneError {
    SceneError::WorldHeader(why)
}

impl WorldHeader {
    /// Writes the header as bytes: first the version of its form, the encoding and the
    /// version of the encoding, and then the header.
    ///
    /// The same header gives the same bytes.
    ///
    /// # Errors
    ///
    /// [`SceneError::WorldHeader`] when the encoding refuses the header.
    pub fn to_bytes(&self) -> Result<Vec<u8>, SceneError> {
        postcard::to_extend(self, head(WORLD_MARK, WORLD_HEADER_VERSION))
            .map_err(|error| unreadable(format!("it cannot be written: {error}")))
    }

    /// Reads a header from the bytes of [`Self::to_bytes`].
    ///
    /// # Errors
    ///
    /// [`SceneError::WorldHeader`] for bytes that are not the header of a world, that have
    /// another version of the form or another encoding than this engine reads, or that are
    /// damaged. Nothing is migrated: a world with another version is built again.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SceneError> {
        let rest = after_head(
            bytes,
            WORLD_MARK,
            WORLD_HEADER_VERSION,
            "the header of a world",
        );
        rest.and_then(body).map_err(unreadable)
    }
}
