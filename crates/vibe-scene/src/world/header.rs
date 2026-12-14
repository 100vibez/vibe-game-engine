//! The header of a built world (REQ-SCENE-036): where the content of the world is.

use serde::{Deserialize, Serialize};

use super::{Cell, GridSettings};
use crate::runtime::{after_head, body, head};
use crate::{AxisBox, SceneError};

/// The version of the form of the header of a world. It changes when [`WorldHeader`] or
/// [`CellOfWorld`] changes, and when the parts of a built world change in what a game
/// relies on; older bytes are then refused and the world is built again.
///
/// Version 3: the always loaded part says which of its entities are put into a world
/// together (REQ-SCENE-039). A game no longer reads a component again that names an
/// entity of a later unit.
pub const WORLD_HEADER_VERSION: u32 = 3;

/// The first bytes of the header of a world.
pub(crate) const WORLD_MARK: &[u8; 4] = b"VWLD";

/// What a game reads of a built world before it loads a cell: the grid, the names of the
/// layers, and the cells that have content.
///
/// The header has nothing for each entity. Its size follows from the number of its cells
/// and from the names of its layers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldHeader {
    /// The grid that the cells are of.
    pub grid: GridSettings,
    /// The names of the layers of the world (REQ-SCENE-035), in their order as texts. A
    /// layer is here when it has content.
    pub layers: Vec<String>,
    /// The cells that have content: first those of the content of no layer, and then
    /// those of each layer, in the order of `layers`. Among these they are in the order of
    /// their level, then x, then z. A cell of the grid is here once for the content of no
    /// layer and once for each layer that has content in it, and not at all without
    /// content.
    pub cells: Vec<CellOfWorld>,
}

/// A cell of a built world, as its header has it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellOfWorld {
    /// The level and the place of the cell in the grid.
    pub cell: Cell,
    /// The layer whose content in the cell this is: its place in [`WorldHeader::layers`].
    /// `None` for the content of no layer.
    pub layer: Option<u32>,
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
    /// The name of the layer of one of the cells of this header. `None` for a cell with
    /// the content of no layer.
    #[must_use]
    pub fn layer_of(&self, cell: &CellOfWorld) -> Option<&str> {
        let layer = self.layers.get(cell.layer? as usize);
        layer.map(String::as_str)
    }

    /// The place of a layer in [`WorldHeader::layers`]. `None` for a name that the world
    /// does not have.
    #[must_use]
    pub fn place_of_layer(&self, name: &str) -> Option<u32> {
        let place = self.layers.iter().position(|layer| layer == name);
        place.map(|place| place as u32)
    }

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
