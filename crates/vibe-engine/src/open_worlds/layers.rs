//! The layers of an open world (REQ-SCENE-038): a game turns a layer on and off, and the
//! content of a layer is in the running world only while the layer is on.

use std::sync::Arc;

use vibe_core::ecs::World;

use super::cells::{CellState, OpenCell};
use super::parts::Part;
use super::{OpenWorld, WorldRequest, WorldState, Worlds};
use crate::game::{read_scene, spawn_world_document, SceneSource};
use crate::scene::{Cell, CellOfWorld, SceneDocument, SceneError, SceneHandle, SceneSpawner};

/// What a layer of an open world is ([`Worlds::layer`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerState {
    /// The layer is off. None of its content is in the running world once the engine has
    /// come to it, which is before the systems of the next frame run.
    Off,
    /// The layer is on and awaits a check after being enabled or having a cell
    /// failure cleared, or one of its cells is loading.
    Loading,
    /// The layer is on, and none of its cells is loading: its content in every cell that
    /// a load point was near when the engine last looked is in the running world, or
    /// failed.
    Loaded,
}

impl LayerState {
    /// Whether the layer is on.
    #[must_use]
    pub fn is_on(self) -> bool {
        self != Self::Off
    }

    /// Whether the layer is on and none of its content is on its way.
    #[must_use]
    pub fn is_loaded(self) -> bool {
        self == Self::Loaded
    }
}

/// A layer of an open world.
pub(super) struct Layer {
    pub name: String,
    pub on: bool,
    /// Whether the engine has checked the layer since its last toggle or retry.
    pub seen: bool,
}

impl Layer {
    /// A layer that the request for a world named: it is on.
    pub fn on(name: String) -> Self {
        let (on, seen) = (true, false);
        Self { name, on, seen }
    }
}

/// The name of the layer whose content a cell of the header has.
pub(super) fn layer_of<'a>(layers: &'a [Layer], of: &CellOfWorld) -> Option<&'a str> {
    let layer = layers.get(of.layer? as usize)?;
    Some(&layer.name)
}

/// The layers of a world that was opened from its text scene: the scene, and what the
/// running world has of each layer, in the order of the layers.
pub(super) struct LayersOfText {
    scene: SceneDocument,
    parts: Vec<Part>,
}

impl OpenWorld {
    /// Gives the world its layers, by the names that its header or its text scene has.
    /// The layers that the request named are on.
    ///
    /// # Errors
    ///
    /// [`SceneError::NoSuchLayer`] for a name of the request that the world does not
    /// have.
    pub(super) fn name_layers(&mut self, names: Vec<String>) -> Result<(), SceneError> {
        let asked = std::mem::take(&mut self.layers);
        if let Some(unknown) = asked.iter().find(|asked| !names.contains(&asked.name)) {
            return Err(SceneError::NoSuchLayer {
                world: self.name.clone(),
                layer: unknown.name.clone(),
            });
        }
        let is_asked = |name: &String| asked.iter().any(|asked| asked.name == *name);
        let layers = names.into_iter().map(|name| Layer {
            on: is_asked(&name),
            seen: false,
            name,
        });
        self.layers = layers.collect();
        Ok(())
    }

    /// Opens the world from its text scene: the scene is read and spawned here, without
    /// the content of its layers. A scene with layers is kept, for their content.
    pub(super) fn open_from_text(
        &mut self,
        world: &mut World,
        request: WorldRequest,
        scene: &std::path::Path,
    ) -> Result<SceneHandle, SceneError> {
        let scene = read_scene(SceneSource::File(scene.to_owned()))?;
        self.name_layers(SceneSpawner::layers_of(world, &scene)?)?;
        let kept = (!self.layers.is_empty()).then(|| scene.clone());
        let spawn = spawn_world_document(world, scene, request)?;
        self.always_loaded = Part::Loaded(spawn);
        let parts = || self.layers.iter().map(|_| Part::NotLoaded).collect();
        self.text = kept.map(|scene| LayersOfText {
            scene,
            parts: parts(),
        });
        Ok(spawn)
    }

    /// For a world from its text scene: spawns the content of each layer that is on and
    /// not in the running world, and removes that of each layer that is off.
    pub(super) fn keep_layers_of_text(&mut self, world: &mut World) {
        let Some(text) = &mut self.text else {
            return;
        };
        for (layer, part) in self.layers.iter_mut().zip(&mut text.parts) {
            match (layer.on, &*part) {
                (true, Part::NotLoaded) => {
                    *part = layer_of_text(world, &text.scene, &layer.name, &self.name);
                }
                (false, _) => part.remove(world),
                _ => {}
            }
            layer.seen = true;
        }
    }

    /// Removes the content of the layers of a world from its text scene.
    pub(super) fn remove_layers_of_text(&mut self, world: &mut World) {
        let parts = self.text.iter_mut().flat_map(|text| &mut text.parts);
        parts.for_each(|part| part.remove(world));
    }

    /// The place of a layer among the layers of the world.
    fn place_of(&self, layer: &str) -> Result<usize, SceneError> {
        let place = self.layers.iter().position(|known| known.name == layer);
        place.ok_or_else(|| SceneError::NoSuchLayer {
            world: self.name.clone(),
            layer: layer.to_owned(),
        })
    }

    /// The cells with content of the layer at a place.
    fn cells_of(&self, place: usize) -> impl Iterator<Item = &OpenCell> {
        let of_layer = move |cell: &&OpenCell| cell.of.layer.is_some_and(|of| of as usize == place);
        self.cells.iter().filter(of_layer)
    }

    /// Whether an enabled layer is waiting for its next check.
    pub(super) fn has_unseen_layer(&self) -> bool {
        self.layers.iter().any(|layer| layer.on && !layer.seen)
    }
}

/// Spawns the content of a layer of a world from its text scene.
fn layer_of_text(world: &mut World, scene: &SceneDocument, layer: &str, name: &str) -> Part {
    match SceneSpawner::spawn_layer_reporting(world, scene, layer) {
        Ok((spawn, warnings)) => {
            for warning in &warnings {
                log::warn!("World '{name}': {warning}");
            }
            Part::Loaded(spawn)
        }
        Err(error) => {
            log::error!("The layer '{layer}' of the world '{name}' is not loaded: {error}");
            Part::Failed(Arc::new(error))
        }
    }
}

impl Worlds {
    /// Turns a layer of an open world on. From the next frame on, the content of the
    /// layer is loaded and removed as other content of a cell is: what it has in a cell
    /// is in the running world while a load point is near
    /// ([`WorldLoadSettings`](super::WorldLoadSettings)). A layer that is on stays as it
    /// is.
    ///
    /// # Errors
    ///
    /// [`SceneError::WorldNotOpen`] when the state of the request is not
    /// [`WorldState::Open`], and [`SceneError::NoSuchLayer`] for a name that the world
    /// does not have. Nothing changes then.
    pub fn turn_layer_on(&mut self, world: WorldRequest, layer: &str) -> Result<(), SceneError> {
        self.turn_layer(world, layer, true)
    }

    /// Turns a layer of an open world off. Its content is removed from the running world
    /// before the systems of the next frame run, and no entry of it is read from the
    /// pack while it is off. Other content of the same cells stays. A layer that is off
    /// stays as it is.
    ///
    /// # Errors
    ///
    /// As [`Worlds::turn_layer_on`].
    pub fn turn_layer_off(&mut self, world: WorldRequest, layer: &str) -> Result<(), SceneError> {
        self.turn_layer(world, layer, false)
    }

    fn turn_layer(&mut self, world: WorldRequest, layer: &str, on: bool) -> Result<(), SceneError> {
        self.open_world(world)?;
        let open = self.open.get_mut(&world).ok_or(SceneError::WorldNotOpen)?;
        let place = open.place_of(layer)?;
        let layer = &mut open.layers[place];
        if layer.on != on {
            (layer.on, layer.seen) = (on, false);
        }
        Ok(())
    }

    /// Whether a layer of an open world is on, and whether its content is loaded.
    ///
    /// A layer that a system turned on is [`LayerState::Loading`] at once, and
    /// [`LayerState::Loaded`] when its content in the cells that a load point is near is
    /// in the running world. A game waits for that before it shows the layer.
    ///
    /// # Errors
    ///
    /// As [`Worlds::turn_layer_on`].
    pub fn layer(&self, world: WorldRequest, layer: &str) -> Result<LayerState, SceneError> {
        let open = self.open_world(world)?;
        let place = open.place_of(layer)?;
        let layer = &open.layers[place];
        if !layer.on {
            return Ok(LayerState::Off);
        }
        let is_loading = open.cells_of(place).any(|cell| cell.loading());
        let is_loaded = layer.seen && !is_loading;
        Ok(if is_loaded {
            LayerState::Loaded
        } else {
            LayerState::Loading
        })
    }

    /// Clears one failure of a packed cell (REQ-SCENE-052). Use `None` for the
    /// content outside layers, or the name of a layer, even one that is off.
    ///
    /// Returns `Ok(true)` if the cell changed from [`CellState::Failed`] to
    /// [`CellState::NotLoaded`]. The next check of load points decides whether to
    /// read it. Until then the world is not ready and an affected layer that is
    /// on reports [`LayerState::Loading`]. Nothing is read or spawned by this call.
    ///
    /// Returns `Ok(false)` for missing content (including worlds opened from text)
    /// or any other cell state. Only another failure permits another retry.
    ///
    /// # Errors
    ///
    /// [`SceneError::WorldNotOpen`] unless the request is open, then
    /// [`SceneError::NoSuchLayer`] for an unknown layer. Neither changes the world.
    pub fn retry_cell(
        &mut self,
        world: WorldRequest,
        cell: Cell,
        layer: Option<&str>,
    ) -> Result<bool, SceneError> {
        self.open_world(world)?;
        let open = self.open.get_mut(&world).ok_or(SceneError::WorldNotOpen)?;
        let place = layer.map(|name| open.place_of(name)).transpose()?;
        let target = open.cells.iter_mut().find(|known| {
            known.of.cell == cell && known.of.layer.map(|index| index as usize) == place
        });
        let Some(target) = target.filter(|known| matches!(known.part, Part::Failed(_))) else {
            return Ok(false);
        };
        target.part = Part::NotLoaded;
        open.retry_pending = true;
        if let Some(index) = place {
            let layer = &mut open.layers[index];
            if layer.on {
                layer.seen = false;
            }
        }
        Ok(true)
    }

    /// The cells of an open world that have content of a layer, each with the state of
    /// that content, in the order of their level, then x, then z. Empty for a world that
    /// is not open or does not have the layer, and for one that was opened from its text
    /// scene.
    #[must_use]
    pub fn layer_cells(&self, world: WorldRequest, layer: &str) -> Vec<(Cell, CellState)> {
        let Some(open) = self.open.get(&world) else {
            return Vec::new();
        };
        let cells = open.place_of(layer).ok().map(|place| open.cells_of(place));
        let cells = cells.into_iter().flatten();
        cells.map(|cell| (cell.of.cell, cell.state())).collect()
    }

    /// The world of a request whose state is [`WorldState::Open`].
    fn open_world(&self, world: WorldRequest) -> Result<&OpenWorld, SceneError> {
        let is_open = matches!(self.states.get(&world), Some(WorldState::Open(_)));
        let open = self.open.get(&world).filter(|_| is_open);
        open.ok_or(SceneError::WorldNotOpen)
    }
}
