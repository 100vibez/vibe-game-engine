//! The parts of open worlds on their way into the running world: what the thread has read
//! is taken, cells are asked for and dropped, and units are put into the running world
//! within the budget of a frame (REQ-SCENE-039).

use std::sync::Arc;
use std::time::{Duration, Instant};

use vibe_core::ecs::World;

use super::cells::{self, load_points, OpenCell};
use super::layers::layer_of;
use super::parts::Part;
use super::reading::{Read, ReadId, ReadWorld, What};
use super::{settings_of, WorldRequest, WorldState, Worlds};
use crate::packed_scenes::PackedScenes;
use crate::scene::{Cell, RuntimeEntity, SceneError};
use crate::scene_settings::insert_settings_of;
use crate::scenes::SceneRequest;

/// Something whose units wait to be put into the running world.
#[derive(Clone, Copy)]
enum Waits {
    /// The always loaded part of a world, or the cell at a place among its cells.
    Part(WorldRequest, Option<usize>),
    /// A scene that is loaded in the background.
    Scene(SceneRequest),
}

impl Worlds {
    /// Takes what the thread has read. A read of a world that was closed since, or of a
    /// cell that was dropped, is passed over.
    pub(super) fn take_what_was_read(&mut self, world: &mut World) {
        for (id, read) in self.reader.finished() {
            let read = match read {
                Read::Scene(scene) => {
                    self.scene_was_read(world, id, scene);
                    continue;
                }
                read => read,
            };
            let Some((request, cell)) = self.reads.remove(&id) else {
                continue;
            };
            match (read, cell) {
                (Read::World(packed), None) => self.world_was_read(world, request, packed),
                (Read::Cell(units), Some(cell)) => self.cell_was_read(request, cell, id, units),
                _ => {}
            }
        }
    }

    /// Takes the header of a world and its always loaded part, whose units wait from now
    /// on to be put into the running world. The settings of the scene that the part
    /// carries become resources here.
    fn world_was_read(
        &mut self,
        world: &mut World,
        request: WorldRequest,
        packed: Result<ReadWorld, SceneError>,
    ) {
        // A request has one read of its world, so this is the part that waits for it.
        let Some(open) = self.open.get_mut(&request) else {
            return;
        };
        let packed = match packed {
            Ok(packed) => packed,
            Err(error) => {
                let name = open.name.clone();
                return self.fail(world, request, &name, error);
            }
        };
        open.name = packed.name;
        if let Err(error) = open.name_layers(packed.layers) {
            let name = open.name.clone();
            return self.fail(world, request, &name, error);
        }
        for warning in insert_settings_of(world, &packed.settings) {
            log::warn!("World '{}': {warning}", open.name);
        }
        open.cells = packed.cells.into_iter().map(OpenCell::new).collect();
        open.always_loaded = Part::read(packed.always_loaded);
    }

    fn cell_was_read(
        &mut self,
        request: WorldRequest,
        cell: usize,
        read: ReadId,
        units: Result<Vec<Vec<RuntimeEntity>>, SceneError>,
    ) {
        let Some(open) = self.open.get_mut(&request) else {
            return;
        };
        let cell = &mut open.cells[cell];
        if !matches!(cell.part, Part::Reading(known) if known == read) {
            return;
        }
        cell.part = match units {
            Ok(units) => Part::read(units),
            Err(error) => {
                log_failed_cell(
                    &open.name,
                    layer_of(&open.layers, &cell.of),
                    cell.of.cell,
                    &error,
                );
                Part::Failed(Arc::new(error))
            }
        };
    }

    /// For each open world: removes the cells that no load point is near and those of
    /// the layers that are off, and gives the cells that a load point is near to the
    /// thread, the nearest first.
    pub(super) fn keep_near(&mut self, world: &mut World, pack: &Arc<PackedScenes>) {
        let points = load_points(world);
        let settings = settings_of(world);
        for (request, open) in &mut self.open {
            if !matches!(open.always_loaded, Part::Loaded(_)) {
                continue;
            }
            let near = cells::keep_near(world, &mut open.cells, &open.layers, &points, settings);
            for index in near {
                let cell = &mut open.cells[index];
                let what = What::Cell(open.name.clone(), cell.of.layer, cell.of.cell);
                let read = self.reader.send(pack, what);
                self.reads.insert(read, (*request, Some(index)));
                cell.part = Part::Reading(read);
            }
            open.retry_pending = false;
            open.layers.iter_mut().for_each(|layer| layer.seen = true);
        }
    }

    /// What has units that wait to be put into the running world: the always loaded
    /// parts, in the order of the requests, then the cells, the nearest to a load point
    /// first, and then the scenes that are loaded in the background, in the order of
    /// their requests.
    fn putting(&self) -> Vec<Waits> {
        let is_putting = |part: &Part| matches!(part, Part::Putting(_));
        let mut always_loaded = Vec::new();
        let mut cells = Vec::new();
        for (request, open) in &self.open {
            if is_putting(&open.always_loaded) {
                always_loaded.push((*request, None));
            }
            let putting = open.cells.iter().enumerate();
            let putting = putting.filter(|(_, cell)| is_putting(&cell.part));
            cells.extend(putting.map(|(index, cell)| (cell.nearest, *request, Some(index))));
        }
        cells.sort_by(|one, other| one.0.total_cmp(&other.0));
        let cells = cells.into_iter().map(|(_, request, cell)| (request, cell));
        let parts = always_loaded.into_iter().chain(cells);
        let parts = parts.map(|(request, cell)| Waits::Part(request, cell));
        let scenes = self.scenes.iter().filter(|(_, scene)| scene.is_putting());
        let scenes = scenes.map(|(request, _)| Waits::Scene(*request));
        parts.chain(scenes).collect()
    }

    /// Puts units into the running world until the budget of the frame is used, and at
    /// least one.
    pub(super) fn put_units(&mut self, world: &mut World, budget: Duration) {
        let started = Instant::now();
        let mut parts = self.putting().into_iter();
        let mut next = parts.next();
        while let Some(waits) = next {
            let has_more = match waits {
                Waits::Part(request, cell) => self.put_unit(world, request, cell),
                Waits::Scene(request) => self.put_unit_of_scene(world, request),
            };
            if started.elapsed() >= budget {
                return;
            }
            if !has_more {
                next = parts.next();
            }
        }
    }

    /// Puts one unit of a part into the running world. Says whether the part has more.
    fn put_unit(&mut self, world: &mut World, request: WorldRequest, cell: Option<usize>) -> bool {
        let Some(open) = self.open.get_mut(&request) else {
            return false;
        };
        let part = match cell {
            Some(cell) => &mut open.cells[cell].part,
            None => &mut open.always_loaded,
        };
        part.put_next(world, "World", &open.name);
        match (&*part, cell) {
            (Part::Putting(_), _) => return true,
            (Part::Loaded(spawn), None) => {
                self.states.insert(request, WorldState::Open(*spawn));
            }
            (Part::Failed(error), Some(cell)) => {
                let error = Arc::clone(error);
                let of = &open.cells[cell].of;
                log_failed_cell(&open.name, layer_of(&open.layers, of), of.cell, &error);
            }
            (Part::Failed(error), None) => {
                let (name, error) = (open.name.clone(), Arc::clone(error));
                self.open.remove(&request);
                log::error!("The world '{name}' is not opened: {error}");
                self.states.insert(request, WorldState::Failed(error));
            }
            _ => {}
        }
        false
    }
}

fn log_failed_cell(name: &str, layer: Option<&str>, cell: Cell, error: &SceneError) {
    let Cell { level, x, z } = cell;
    let layer = layer.map(|layer| format!(" of the layer '{layer}'"));
    let layer = layer.unwrap_or_default();
    log::error!(
        "The cell at level {level}, x {x}, z {z}{layer} of the world '{name}' is not loaded: \
         {error}"
    );
}
