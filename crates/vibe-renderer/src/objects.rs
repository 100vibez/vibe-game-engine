//! All objects of a scene, as the passes draw them.
//!
//! The data of every object is in one GPU buffer, the table. It stays there from frame
//! to frame, and only rows that changed are written again. A pass asks for the list of
//! what one view sees: the camera, or a light for its shadow map. Objects with the same
//! mesh and material are drawn together, as instances.
//!
//! A shader finds the row of an instance through a second buffer with the numbers of
//! the visible rows: `objects[visible_rows[instance_index]]`.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use glam::{Mat4, Vec3};
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, Queue, RenderPass, RenderPipeline};

use crate::culling::Frustum;
use crate::gi::TraceObject;
use crate::pbr::ModelUniformPbr;
use crate::work::{CountedDevice, CountedPass, CountedQueue};

/// Lists that fit into the buffer at first. It grows when a frame needs more.
const FIRST_LISTS: usize = 8;
/// Frames without moving after which an object counts as still again.
const SETTLE_FRAMES: u32 = 30;

/// Which passes draw a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    Opaque,
    /// Solid with holes.
    Masked,
    /// Blended with what is behind it.
    Transparent,
}

/// A ball around an object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub center: Vec3,
    pub radius: f32,
}

impl Bounds {
    /// A ball around points.
    #[must_use]
    pub fn around(points: impl Iterator<Item = Vec3> + Clone) -> Self {
        let min = points.clone().reduce(Vec3::min).unwrap_or_default();
        let max = points.clone().reduce(Vec3::max).unwrap_or_default();
        let center = (min + max) / 2.0;
        let radius = points.map(|p| p.distance(center)).fold(0.0, f32::max);
        Self { center, radius }
    }

    /// The ball after a transform. Uneven scales make it larger than needed.
    #[must_use]
    pub fn transformed(&self, transform: &Mat4) -> Self {
        let scale = [transform.x_axis, transform.y_axis, transform.z_axis]
            .map(|axis| axis.truncate().length_squared())
            .into_iter()
            .fold(0.0, f32::max)
            .sqrt();
        Self {
            center: transform.transform_point3(self.center),
            radius: self.radius * scale,
        }
    }

    #[must_use]
    pub fn touches(&self, other: &Self) -> bool {
        let reach = self.radius + other.radius;
        self.center.distance_squared(other.center) <= reach * reach
    }
}

/// A part of a mesh that is drawn with one material.
#[derive(Clone)]
pub struct DrawObject {
    pub vertex_buffer: Arc<Buffer>,
    pub index_buffer: Arc<Buffer>,
    pub indices: Range<u32>,
    /// Textures of the material, or `None` for none.
    pub material: Option<Arc<BindGroup>>,
    pub kind: SurfaceKind,
    /// Whether the back of the triangles is visible.
    pub double_sided: bool,
    /// Row of the table with the transform and the values of the material.
    pub row: u32,
    /// Place in the mesh.
    pub local: Bounds,
    /// Place in the world.
    pub bounds: Bounds,
    /// Whether it moved in the last frames. Kept by the table, and carried over by whoever
    /// replaces its contents.
    pub moving: bool,
}

/// What has to be equal for objects to be drawn together.
type BatchKey = (
    *const Buffer,
    *const Buffer,
    Range<u32>,
    *const BindGroup,
    SurfaceKind,
    bool,
);

impl DrawObject {
    fn batch_key(&self) -> BatchKey {
        (
            Arc::as_ptr(&self.vertex_buffer),
            Arc::as_ptr(&self.index_buffer),
            self.indices.clone(),
            self.material.as_ref().map_or(std::ptr::null(), Arc::as_ptr),
            self.kind,
            self.double_sided,
        )
    }
}

/// Instances that are drawn with one call.
#[derive(Debug, Clone, PartialEq)]
struct Batch {
    /// An object of the batch. All have the same mesh and material.
    object: u32,
    /// Places in the buffer of visible rows.
    instances: Range<u32>,
}

/// What one view sees of one kind of surface.
#[derive(Debug, Default)]
pub struct DrawList {
    batches: Vec<Batch>,
}

impl DrawList {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }

    /// Number of draw calls.
    #[must_use]
    pub fn draw_calls(&self) -> usize {
        self.batches.len()
    }

    /// Number of drawn objects.
    #[must_use]
    pub fn instances(&self) -> u32 {
        self.batches.iter().map(|b| b.instances.len() as u32).sum()
    }
}

/// What the camera sees, by the kind of surface.
#[derive(Debug, Default)]
pub struct CameraLists {
    pub opaque: DrawList,
    pub masked: DrawList,
    /// From far to near.
    pub transparent: DrawList,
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
    traced: Vec<TraceObject>,
    rows: Vec<ModelUniformPbr>,
    rows_buffer: Buffer,
    visible: Mutex<Visible>,
    layout: BindGroupLayout,
    bind_group: Arc<BindGroup>,
    /// Places where something appeared, moved or disappeared in this frame.
    changes: Vec<Bounds>,
    /// Places where the still objects changed in this frame.
    still_changes: Vec<Bounds>,
    /// Whether a still object has another colour or glow in this frame.
    surfaces_changed: bool,
    /// Rows that moved in the last frame, whose former transform is not up to date.
    moved: Vec<u32>,
    /// Objects that moved lately, and the frame in which they did so last.
    moving: HashMap<usize, u32>,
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
            traced: Vec::new(),
            rows: Vec::new(),
            rows_buffer,
            visible: Mutex::new(visible),
            layout,
            bind_group,
            changes: Vec::new(),
            still_changes: Vec::new(),
            surfaces_changed: false,
            moved: Vec::new(),
            moving: HashMap::new(),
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
        self.surfaces_changed = surfaces_differ(&self.traced, &traced);
        self.traced = traced;
        self.frame = self.frame.wrapping_add(1);
        let places = changed_places((&self.objects, &self.rows), (&objects, &rows));
        self.changes = places.iter().map(|(place, _)| *place).collect();
        let still = places.iter().filter(|(_, moving)| !moving);
        self.still_changes = still.map(|(place, _)| *place).collect();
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
        self.still_changes.clear();
        self.surfaces_changed = false;
        let mut written: Vec<u32> = std::mem::take(&mut self.moved);
        for &row in &written {
            let row = &mut self.rows[row as usize];
            row.previous_model = row.model;
        }
        for (row, objects, transform) in moves {
            self.rows[row as usize].move_to(transform);
            for index in objects {
                let object = &mut self.objects[index];
                if !object.moving {
                    self.still_changes.push(object.bounds);
                }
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

    /// Turns objects that have not moved for a while into still ones.
    fn settle(&mut self) {
        let Self {
            moving,
            objects,
            still_changes,
            frame,
            ..
        } = self;
        moving.retain(|index, last| {
            let moves = frame.wrapping_sub(*last) < SETTLE_FRAMES;
            if !moves {
                objects[*index].moving = false;
                still_changes.push(objects[*index].bounds);
            }
            moves
        });
    }

    /// Prepares for the lists of a new frame. `lists` is how many it may need.
    pub fn begin_frame(&mut self, device: &Device, lists: usize) {
        let needed = (self.objects.len() * lists) as u32;
        let visible = self.visible.get_mut().expect("no list is being made");
        visible.used = 0;
        if needed > visible.capacity {
            *visible = create_visible(device, needed);
            self.bind_group =
                create_bind_group(device, &self.layout, &self.rows_buffer, &visible.buffer);
        }
    }

    /// Lists what a view sees.
    ///
    /// With `eye`, batches that are close to it come first, so that they hide what is
    /// behind them.
    pub fn list(
        &self,
        queue: &Queue,
        eye: Option<Vec3>,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let mut counts = vec![0_u32; self.batch_objects.len()];
        let mut near = vec![f32::MAX; if eye.is_some() { counts.len() } else { 0 }];
        let mut seen = Vec::new();
        for (index, object) in self.objects.iter().enumerate() {
            if !sees(object) {
                continue;
            }
            let batch = self.batches[index] as usize;
            counts[batch] += 1;
            seen.push(index as u32);
            if let Some(eye) = eye {
                let distance = object.bounds.center.distance(eye) - object.bounds.radius;
                near[batch] = near[batch].min(distance);
            }
        }
        let mut order: Vec<usize> = (0..counts.len()).filter(|b| counts[*b] > 0).collect();
        if eye.is_some() {
            order.sort_unstable_by(|a, b| near[*a].total_cmp(&near[*b]));
        }

        let mut starts = vec![0_u32; counts.len()];
        let mut total = 0;
        for &batch in &order {
            starts[batch] = total;
            total += counts[batch];
        }
        let mut rows = vec![0_u32; total as usize];
        let mut next = starts.clone();
        for index in seen {
            let batch = self.batches[index as usize] as usize;
            rows[next[batch] as usize] = self.objects[index as usize].row;
            next[batch] += 1;
        }
        let first = self.write_visible(queue, &rows);
        let batches = order.into_iter().map(|batch| {
            let start = first + starts[batch];
            Batch {
                object: self.batch_objects[batch],
                instances: start..start + counts[batch],
            }
        });
        DrawList {
            batches: batches.collect(),
        }
    }

    /// Lists transparent surfaces that a view sees, from far to near. Each is drawn on
    /// its own, because their order matters.
    pub fn list_back_to_front(
        &self,
        queue: &Queue,
        eye: Vec3,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let distance = |index: u32| {
            let center = self.objects[index as usize].bounds.center;
            center.distance_squared(eye)
        };
        let mut seen: Vec<u32> = (0..self.objects.len() as u32)
            .filter(|index| sees(&self.objects[*index as usize]))
            .collect();
        seen.sort_by(|a, b| distance(*b).total_cmp(&distance(*a)));
        let rows: Vec<u32> = seen
            .iter()
            .map(|index| self.objects[*index as usize].row)
            .collect();
        let first = self.write_visible(queue, &rows);
        let batches = (first..).zip(seen).map(|(place, object)| Batch {
            object,
            instances: place..place + 1,
        });
        DrawList {
            batches: batches.collect(),
        }
    }

    /// Lists everything that the camera sees.
    #[must_use]
    pub fn camera_lists(&self, queue: &Queue, view_proj: &Mat4, eye: Vec3) -> CameraLists {
        let frustum = Frustum::from_view_proj(view_proj);
        let sees = |kind| {
            move |object: &DrawObject| {
                object.kind == kind
                    && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
            }
        };
        CameraLists {
            opaque: self.list(queue, Some(eye), sees(SurfaceKind::Opaque)),
            masked: self.list(queue, Some(eye), sees(SurfaceKind::Masked)),
            transparent: self.list_back_to_front(queue, eye, sees(SurfaceKind::Transparent)),
        }
    }

    /// Writes row numbers for the GPU, and returns the place of the first.
    fn write_visible(&self, queue: &Queue, rows: &[u32]) -> u32 {
        if rows.is_empty() {
            return 0;
        }
        let mut visible = self.visible.lock().expect("a list was not finished");
        let first = visible.used;
        assert!(
            first + rows.len() as u32 <= visible.capacity,
            "a frame has more lists than begin_frame was told"
        );
        visible.used += rows.len() as u32;
        queue.upload_buffer(
            &visible.buffer,
            u64::from(first) * 4,
            bytemuck::cast_slice(rows),
        );
        first
    }

    /// Draws a list. The table is bound at the group `table`.
    ///
    /// `material` is the group of the textures, and the ones for objects without any.
    /// `pipeline` chooses how an object is drawn.
    pub fn draw<'a>(
        &self,
        pass: &mut RenderPass<'_>,
        list: &DrawList,
        table: u32,
        material: Option<(u32, &BindGroup)>,
        pipeline: impl Fn(&DrawObject) -> &'a RenderPipeline,
    ) {
        pass.set_bind_group(table, self.bind_group.as_ref(), &[]);
        let mut last: Option<&DrawObject> = None;
        for batch in &list.batches {
            let object = &self.objects[batch.object as usize];
            let chosen = pipeline(object);
            if last.is_none_or(|last| !std::ptr::eq(pipeline(last), chosen)) {
                pass.set_pipeline(chosen);
            }
            let same_mesh = last.is_some_and(|last| {
                Arc::ptr_eq(&last.vertex_buffer, &object.vertex_buffer)
                    && Arc::ptr_eq(&last.index_buffer, &object.index_buffer)
            });
            if !same_mesh {
                pass.set_vertex_buffer(0, object.vertex_buffer.slice(..));
                pass.set_index_buffer(object.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            }
            if let Some((group, none)) = material {
                let textures = |object: &DrawObject| object.material.as_ref().map(Arc::as_ptr);
                if last.map(textures) != Some(textures(object)) {
                    pass.set_bind_group(group, object.material.as_deref().unwrap_or(none), &[]);
                }
            }
            pass.draw_indexed_counted(object.indices.clone(), 0, batch.instances.clone());
            last = Some(object);
        }
    }

    /// Simplified copies of the objects that do not move, and their places.
    pub fn trace_objects(&self) -> impl Iterator<Item = (&TraceObject, Mat4)> {
        let moving: HashSet<u32> = self
            .moving
            .keys()
            .map(|index| self.objects[*index].row)
            .collect();
        let still = self.traced.iter().filter(move |t| !moving.contains(&t.row));
        still.map(|object| {
            let row = &self.rows[object.row as usize];
            (object, Mat4::from_cols_array_2d(&row.model))
        })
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

/// Whether a surface reflects or sends out other light than before. Objects that appear
/// or disappear are found by their place.
fn surfaces_differ(before: &[TraceObject], after: &[TraceObject]) -> bool {
    let mut pairs = before.iter().zip(after);
    pairs.any(|(a, b)| a.albedo != b.albedo || a.emissive != b.emissive)
}

/// Where two sets of objects differ, and whether what is there moves. Objects in the same
/// order are compared with each other, which finds all changes, and more than needed when
/// something is inserted.
fn changed_places(
    before: (&[DrawObject], &[ModelUniformPbr]),
    after: (&[DrawObject], &[ModelUniformPbr]),
) -> Vec<(Bounds, bool)> {
    // Where a masked object has holes depends on the values of its material.
    let holes = |object: &DrawObject, rows: &[ModelUniformPbr]| {
        let row = &rows[object.row as usize];
        let alpha = (row.base_color[3], row.texture_params);
        (object.kind == SurfaceKind::Masked).then_some(alpha)
    };
    let same = |a: &DrawObject, b: &DrawObject| {
        a.batch_key() == b.batch_key()
            && a.bounds == b.bounds
            && a.moving == b.moving
            && before.1[a.row as usize].model == after.1[b.row as usize].model
            && holes(a, before.1) == holes(b, after.1)
    };
    let place = |object: &DrawObject| (object.bounds, object.moving);
    let common = before.0.len().min(after.0.len());
    let pairs = before.0.iter().zip(after.0).filter(|(a, b)| !same(a, b));
    pairs
        .flat_map(|(a, b)| [place(a), place(b)])
        .chain(before.0[common..].iter().map(place))
        .chain(after.0[common..].iter().map(place))
        .collect()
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
