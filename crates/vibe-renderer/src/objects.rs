//! All objects of a scene, as the passes draw them.
//!
//! The data of every object is in one GPU buffer, the table. It stays there from frame
//! to frame, and only rows that changed are written again. A pass asks for the list of
//! what one view sees: the camera, or a light for its shadow map. Objects with the same
//! mesh and material are drawn together, as instances. A mesh that stands at many places has
//! a row for each place and an object for each tile of them (`placed`).
//!
//! A shader finds the row of an instance through a second buffer with the numbers of
//! the visible rows: `objects[visible_rows[instance_index]]`.

mod blended;
mod bounds;
mod changes;
mod corners;
mod draw;
mod in_rays;
mod levels;
mod lists;
mod object;
mod pipelines;
mod placed;
mod settling;
mod trace;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use glam::Mat4;
use vibe_core::ecs::Entity;
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, Queue};

use crate::gi::TraceObject;
use crate::pbr::ModelUniformPbr;
use crate::work::{CountedDevice, CountedQueue};
use changes::{changed_places, surfaces_differ};
use in_rays::{row_states, RayObjects};

pub use blended::BlendOrder;
pub use bounds::Bounds;
pub use levels::{InLevels, Leveled, Viewer};
use lists::Batch;
pub use lists::{CameraLists, DrawList};
use object::BatchKey;
pub use object::DrawObject;
pub use pipelines::Drawing;
pub(crate) use pipelines::{ObjectPipelines, ObjectShaders};
pub use placed::{PlacedObject, PlacedTile};

/// Lists that fit into the buffer at first. It grows when a frame needs more.
const FIRST_LISTS: usize = 8;

/// Which passes draw a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    Opaque,
    /// Solid with holes.
    Masked,
    /// Blended with what is behind it.
    Transparent,
}

/// The buffer of visible rows, as far as it is used in this frame.
struct Visible {
    buffer: Buffer,
    used: u32,
    capacity: u32,
}

/// Everything that can be drawn.
pub struct ObjectTable {
    objects: Vec<DrawObject>,
    /// Number of the batch of each object.
    batches: Vec<u32>,
    /// One object for each batch.
    batch_objects: Vec<u32>,
    /// Simplified copies, for rays.
    traced: RayObjects,
    rows: Vec<ModelUniformPbr>,
    rows_buffer: Buffer,
    visible: Mutex<Visible>,
    layout: BindGroupLayout,
    bind_group: Arc<BindGroup>,
    /// Places where something appeared, moved or disappeared in this frame.
    changes: Vec<Bounds>,
    /// Parallel to `changes`; what casts no shadow has no entry (REQ-RND-157).
    changed_entities: Vec<Option<Entity>>,
    /// Places where the still objects changed in this frame.
    still_changes: Vec<Bounds>,
    /// Places of the objects that count as still from this frame on.
    settled: Vec<Bounds>,
    /// The same two, of the objects that cast a shadow.
    still_casters: changes::StillCasters,
    /// Whether the views show what only casts a shadow, for an editor (REQ-RND-157).
    shows_shadow_only: bool,
    /// Whether a still object has another colour or glow in this frame.
    surfaces_changed: bool,
    /// Rows that moved in the last frame, whose former transform is not up to date.
    moved: Vec<u32>,
    /// Objects that moved lately, and the frame in which they did so last.
    moving: HashMap<usize, u32>,
    /// The things that have levels of detail.
    levels: levels::Levels,
    /// The meshes that stand at many places.
    placed: placed::Placed,
    frame: u32,
}

impl ObjectTable {
    /// Creates an empty table.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        let layout = create_objects_layout(device);
        let rows_buffer = create_rows_buffer(device, &[ModelUniformPbr::default()]);
        let visible = create_visible(device, 1);
        let bind_group = create_bind_group(device, &layout, &rows_buffer, &visible.buffer);
        Self {
            objects: Vec::new(),
            batches: Vec::new(),
            batch_objects: Vec::new(),
            traced: RayObjects::default(),
            rows: Vec::new(),
            rows_buffer,
            visible: Mutex::new(visible),
            layout,
            bind_group,
            changes: Vec::new(),
            changed_entities: Vec::new(),
            still_changes: Vec::new(),
            settled: Vec::new(),
            still_casters: Default::default(),
            shows_shadow_only: false,
            surfaces_changed: false,
            moved: Vec::new(),
            moving: HashMap::new(),
            levels: Default::default(),
            placed: Default::default(),
            frame: 0,
        }
    }

    /// Replaces all objects. Needed when objects appear or disappear, or when a mesh
    /// or material changes.
    ///
    /// Objects that were there before bring their `moving` with them, and their rows the
    /// former transform as `previous_model`. Otherwise they would jump from the moving
    /// objects to the still ones, where nobody has drawn them.
    pub fn replace(
        &mut self,
        device: &Device,
        rows: Vec<ModelUniformPbr>,
        objects: Vec<DrawObject>,
        traced: Vec<TraceObject>,
    ) {
        self.end_placed();
        self.surfaces_changed = surfaces_differ(self.traced.all(), traced.iter());
        let states = row_states(&objects, &rows);
        self.traced.replace(traced, |row| states[row as usize]);
        self.frame = self.frame.wrapping_add(1);
        let places = changed_places((&self.objects, &self.rows), (&objects, &rows));
        self.changes = places.iter().map(|p| p.0).collect();
        self.changed_entities = places.iter().map(|p| p.2).collect();
        let still = || places.iter().filter(|p| !p.1);
        self.still_changes = still().map(|p| p.0).collect();
        self.settled.clear();
        self.still_casters.clear();
        let casters = still().filter(|p| p.2.is_some());
        self.still_casters.changes.extend(casters.map(|p| p.0));
        self.moved = (0..)
            .zip(&rows)
            .filter(|(_, row)| row.previous_model != row.model)
            .map(|(index, _)| index)
            .collect();
        let moving = objects.iter().enumerate().filter(|(_, o)| o.moving);
        self.moving = moving.map(|(index, _)| (index, self.frame)).collect();
        let mut numbers = HashMap::new();
        self.batch_objects.clear();
        self.batches = (0..)
            .zip(&objects)
            .map(|(index, object)| {
                *numbers.entry(object.batch_key()).or_insert_with(|| {
                    self.batch_objects.push(index);
                    self.batch_objects.len() as u32 - 1
                })
            })
            .collect();
        self.objects = objects;

        self.rows = rows;
        if self.rows.is_empty() {
            return;
        }
        self.rows_buffer = create_rows_buffer(device, &self.rows);
        let visible = self.visible.get_mut().expect("no list is being made");
        *visible = create_visible(device, (self.objects.len() * FIRST_LISTS) as u32);
        self.bind_group =
            create_bind_group(device, &self.layout, &self.rows_buffer, &visible.buffer);
    }

    /// Moves objects. Each entry is a row, the objects that use it, and its transform.
    pub fn move_objects(
        &mut self,
        queue: &Queue,
        moves: impl Iterator<Item = (u32, Range<usize>, Mat4)>,
    ) {
        self.frame = self.frame.wrapping_add(1);
        self.changes.clear();
        self.changed_entities.clear();
        self.still_changes.clear();
        self.settled.clear();
        self.still_casters.clear();
        self.traced.begin_frame();
        self.surfaces_changed = false;
        let mut written: Vec<u32> = std::mem::take(&mut self.moved);
        for &row in &written {
            let row = &mut self.rows[row as usize];
            row.previous_model = row.model;
        }
        for (row, objects, transform) in moves {
            self.rows[row as usize].move_to(transform);
            self.traced.moved(row, &transform);
            for index in objects {
                let object = &mut self.objects[index];
                if !object.moving {
                    self.still_changes.push(object.bounds);
                }
                let still_caster = !object.moving && object.is_caster();
                let changed = still_caster.then_some(object.bounds);
                self.still_casters.changes.extend(changed);
                let caster = object.is_caster().then_some(object.entity);
                self.changed_entities.extend([caster; 2]);
                self.changes.push(object.bounds);
                object.bounds = object.local.transformed(&transform);
                object.moving = true;
                self.changes.push(object.bounds);
                self.moving.insert(index, self.frame);
            }
            self.moved.push(row);
            written.push(row);
        }
        self.settle();
        written.sort_unstable();
        written.dedup();
        for run in written.chunk_by(|a, b| b - a <= 4) {
            let (first, last) = (run[0] as usize, run[run.len() - 1] as usize);
            let offset = first * std::mem::size_of::<ModelUniformPbr>();
            let bytes = bytemuck::cast_slice(&self.rows[first..=last]);
            queue.upload_buffer(&self.rows_buffer, offset as u64, bytes);
        }
    }

    /// Prepares for the lists of a new frame. `lists` is how many it may need.
    ///
    /// Every list may name all rows that a view can, so a table has at most
    /// [`listed_room`] of them for each list. The engine leaves out what goes beyond that.
    pub fn begin_frame(&mut self, device: &Device, lists: usize) {
        let listed = self.objects.len() as u64 + self.placed.rows;
        let needed = listed.saturating_mul(lists as u64);
        let needed = u32::try_from(needed.min(listed_room(device))).unwrap_or(u32::MAX);
        let visible = self.visible.get_mut().expect("no list is being made");
        visible.used = 0;
        if needed > visible.capacity {
            *visible = create_visible(device, needed);
            self.bind_group =
                create_bind_group(device, &self.layout, &self.rows_buffer, &visible.buffer);
        }
    }

    /// All objects.
    #[must_use]
    pub fn objects(&self) -> &[DrawObject] {
        &self.objects
    }

    /// Places where an object that does not move appeared or disappeared in this frame.
    /// An object that begins to move disappears from the still ones.
    #[must_use]
    pub fn still_changes(&self) -> &[Bounds] {
        &self.still_changes
    }

    /// Places of the objects that count as still from this frame on, because they have not
    /// moved for a while. They look as in the frame before.
    #[must_use]
    pub(crate) fn settled(&self) -> &[Bounds] {
        &self.settled
    }

    /// Consecutive frame number. A gap means the reader missed changes.
    #[must_use]
    pub(crate) fn frame(&self) -> u32 {
        self.frame
    }

    /// Whether a reader that read the table last in the frame `read` missed changes since.
    /// Notes that it reads this one.
    #[must_use]
    pub(crate) fn missed_since(&self, read: &mut u32) -> bool {
        self.frame != std::mem::replace(read, self.frame).wrapping_add(1)
    }

    /// Whether an object has another colour or glow in this frame, so that it reflects or
    /// sends out other light.
    #[must_use]
    pub fn surfaces_changed(&self) -> bool {
        self.surfaces_changed
    }

    /// Places where something appeared, moved or disappeared in this frame.
    #[must_use]
    pub fn changes(&self) -> &[Bounds] {
        &self.changes
    }
}

/// How many rows all lists of a frame can name together. Their numbers are in one buffer
/// that is bound whole, 4 bytes each.
#[must_use]
pub fn listed_room(device: &Device) -> u64 {
    let limits = device.limits();
    u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size) / 4
}

/// Creates the layout of the table for pipelines. The shader needs
/// `var<storage, read> objects: array<ModelUniform>` at binding 0, and
/// `var<storage, read> visible_rows: array<u32>` at binding 1.
#[must_use]
pub fn create_objects_layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, visibility| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Object Table Layout"),
        entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
            entry(1, wgpu::ShaderStages::VERTEX),
        ],
    })
}

fn create_rows_buffer(device: &Device, rows: &[ModelUniformPbr]) -> Buffer {
    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Object Table"),
        contents: bytemuck::cast_slice(rows),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    })
}

fn create_visible(device: &Device, capacity: u32) -> Visible {
    let capacity = capacity.max(4);
    let buffer = device.make_buffer(&wgpu::BufferDescriptor {
        label: Some("Visible Rows"),
        size: u64::from(capacity) * 4,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    Visible {
        buffer,
        used: 0,
        capacity,
    }
}

fn create_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    rows: &Buffer,
    visible: &Buffer,
) -> Arc<BindGroup> {
    Arc::new(device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Object Table"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: rows.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: visible.as_entire_binding(),
            },
        ],
    }))
}

#[cfg(test)]
mod tests;
