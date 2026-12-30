//! What a view sees, as lists of draw calls.

use std::ops::Range;

use glam::{Mat4, Vec3};
use wgpu::Queue;

use super::{BlendOrder, Bounds, DrawObject, ObjectTable, PlacedObject, SurfaceKind, Viewer};
use crate::culling::Frustum;
use crate::work::{count_camera, CountedQueue, ViewCounts};

/// Instances that are drawn with one call.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Batch {
    /// An object of the batch. All have the same mesh and material.
    pub object: u32,
    /// Places in the buffer of visible rows.
    pub instances: Range<u32>,
}

/// What a view has seen while its list is made.
struct Seen {
    /// How many rows each batch draws.
    rows: Vec<u32>,
    /// How near each batch comes to the eye, if the list is ordered by that.
    near: Vec<f32>,
    eye: Option<Vec3>,
}

impl Seen {
    fn new(batches: usize, eye: Option<Vec3>) -> Self {
        Self {
            rows: vec![0; batches],
            near: vec![f32::MAX; if eye.is_some() { batches } else { 0 }],
            eye,
        }
    }

    /// Adds `rows` of a batch that are somewhere in `bounds`.
    fn add(&mut self, batch: usize, rows: u32, bounds: &Bounds) {
        self.rows[batch] += rows;
        if let Some(eye) = self.eye {
            let distance = bounds.center.distance(eye) - bounds.radius;
            self.near[batch] = self.near[batch].min(distance);
        }
    }

    /// The batches that draw something, the nearest first if there is an eye, and where the
    /// rows of each batch start.
    fn order(&self) -> (Vec<usize>, Vec<u32>) {
        let mut order: Vec<usize> = (0..self.rows.len()).filter(|b| self.rows[*b] > 0).collect();
        if self.eye.is_some() {
            order.sort_unstable_by(|a, b| self.near[*a].total_cmp(&self.near[*b]));
        }
        let mut starts = vec![0_u32; self.rows.len()];
        let mut total = 0;
        for &batch in &order {
            starts[batch] = total;
            total += self.rows[batch];
        }
        (order, starts)
    }
}

/// What one view sees of one kind of surface.
#[derive(Debug, Default)]
pub struct DrawList {
    pub(super) batches: Vec<Batch>,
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

impl ObjectTable {
    /// Lists what a view sees.
    ///
    /// With `eye`, batches that are close to it come first, so that they hide what is
    /// behind them. Of a thing with levels of detail it has the one that the camera sees.
    pub fn list(
        &self,
        queue: &Queue,
        eye: Option<Vec3>,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        self.list_for(queue, eye, Viewer::Shown, sees)
    }

    /// The same with the levels of detail that `viewer` chooses. What only casts a shadow is
    /// not in it (REQ-RND-157).
    pub fn list_for(
        &self,
        queue: &Queue,
        eye: Option<Vec3>,
        viewer: Viewer,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let levels = self.levels_for(viewer);
        self.list_all(queue, eye, viewer, |object| {
            self.is_seen(object) && self.is_listed(object, viewer, &levels) && sees(object)
        })
    }

    /// The same for a view that treats each glowing thing by itself: `sees` is asked for every
    /// place of a glowing mesh that stands at many, and for the other tiles as wholes.
    pub(crate) fn list_glowing_by_place(
        &self,
        queue: &Queue,
        eye: Option<Vec3>,
        viewer: Viewer,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let levels = self.levels_for(viewer);
        let sees = |object: &DrawObject| {
            self.is_seen(object) && self.is_listed(object, viewer, &levels) && sees(object)
        };
        self.list_tiles(queue, eye, viewer, (&sees, true))
    }

    /// Lists what casts a shadow into the map of `viewer`, seen or not (REQ-RND-157).
    pub fn list_casters(
        &self,
        queue: &Queue,
        viewer: Viewer,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let levels = self.levels_for(viewer);
        self.list_all(queue, None, viewer, |object| {
            object.is_caster() && self.is_listed(object, viewer, &levels) && sees(object)
        })
    }

    /// Whether the views that show the scene have the object: the camera, a reflection, the
    /// mirror of water. They do not have what only casts a shadow, unless an editor asks for
    /// it (REQ-RND-157). A map of shadows asks [`DrawObject::is_caster`].
    #[must_use]
    pub fn is_seen(&self, object: &DrawObject) -> bool {
        object.seen || self.shows_shadow_only
    }

    /// Lets the views show what only casts a shadow, so that an author finds it in an editor.
    pub fn show_shadow_only(&mut self, shown: bool) {
        // A picture that is kept has what the views showed when it was made.
        self.surfaces_changed |= shown != self.shows_shadow_only;
        self.shows_shadow_only = shown;
    }

    /// The same with every level of detail that `sees` lets through. Of a mesh that stands at
    /// many places it has what `viewer` draws of each tile.
    fn list_all(
        &self,
        queue: &Queue,
        eye: Option<Vec3>,
        viewer: Viewer,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        self.list_tiles(queue, eye, viewer, (&sees, false))
    }

    /// The same. `by_place` is whether each place of what glows is asked for.
    fn list_tiles(
        &self,
        queue: &Queue,
        eye: Option<Vec3>,
        viewer: Viewer,
        (sees, by_place): (&dyn Fn(&DrawObject) -> bool, bool),
    ) -> DrawList {
        let mut seen = Seen::new(self.batch_objects.len(), eye);
        let mut single = Vec::new();
        for (index, object) in self.objects.iter().enumerate() {
            if !sees(object) {
                continue;
            }
            seen.add(self.batches[index] as usize, 1, &object.bounds);
            single.push(index as u32);
        }
        let tiles = self.seen_tiles(viewer, (sees, by_place), &mut seen);
        let (order, starts) = seen.order();
        let mut rows = vec![0_u32; seen.rows.iter().sum::<u32>() as usize];
        let mut next = starts.clone();
        for index in single {
            let batch = self.batches[index as usize] as usize;
            rows[next[batch] as usize] = self.objects[index as usize].row;
            next[batch] += 1;
        }
        for (index, of_tile) in tiles {
            let batch = self.placed.batches[index] as usize;
            let (at, places) = (next[batch] as usize, of_tile.len());
            let listed = &mut rows[at..at + places];
            of_tile.zip(listed).for_each(|(row, place)| *place = row);
            next[batch] += places as u32;
        }
        let first = self.write_visible(queue, &rows);
        let batches = order.into_iter().map(|batch| {
            let start = first + starts[batch];
            Batch {
                object: self.batch_objects[batch],
                instances: start..start + seen.rows[batch],
            }
        });
        DrawList {
            batches: batches.collect(),
        }
    }

    /// The objects of the tiles that a view draws, and the rows of each. Counts them among what
    /// the view has seen.
    fn seen_tiles(
        &self,
        viewer: Viewer,
        (sees, by_place): (&dyn Fn(&DrawObject) -> bool, bool),
        seen: &mut Seen,
    ) -> Vec<(usize, Range<u32>)> {
        let mut tiles = Vec::new();
        for (tile, of) in self.placed.tiles.iter().enumerate() {
            let drawn = self.drawn_of(tile, viewer);
            if drawn.places == 0 {
                continue;
            }
            for index in of.objects.clone() {
                let placed = &self.placed.objects[index];
                if !self.is_at_level(placed, drawn.level) {
                    continue;
                }
                let batch = self.placed.batches[index] as usize;
                let object = &placed.object;
                if by_place && self.glows(object) {
                    for place in self.at_places(placed, drawn.places).filter(|o| sees(o)) {
                        seen.add(batch, 1, &place.bounds);
                        tiles.push((index, place.row..place.row + 1));
                    }
                } else if sees(object) {
                    seen.add(batch, drawn.places, &object.bounds);
                    tiles.push((index, object.row..object.row + drawn.places));
                }
            }
        }
        tiles
    }

    /// The first `places` of a tile as things by themselves, each with its row and its bounds.
    fn at_places<'a>(
        &'a self,
        placed: &'a PlacedObject,
        places: u32,
    ) -> impl Iterator<Item = DrawObject> + 'a {
        let first = placed.object.row;
        (first..first + places).map(|row| {
            let transform = Mat4::from_cols_array_2d(&self.rows[row as usize].model);
            DrawObject {
                row,
                bounds: placed.object.local.transformed(&transform),
                ..placed.object.clone()
            }
        })
    }

    /// What glows at places and is drawn for the camera, each as a thing by itself.
    pub(crate) fn glowing_places(&self) -> impl Iterator<Item = DrawObject> + '_ {
        let tiles = self.placed.tiles.iter().enumerate();
        tiles.flat_map(move |(tile, of)| {
            let drawn = self.drawn_of(tile, Viewer::Camera);
            let objects = self.placed.objects[of.objects.clone()].iter();
            let glows = move |placed: &&PlacedObject| {
                self.is_at_level(placed, drawn.level)
                    && self.is_seen(&placed.object)
                    && self.glows(&placed.object)
            };
            let glowing = objects.filter(glows);
            glowing.flat_map(move |placed| self.at_places(placed, drawn.places))
        })
    }

    /// Lists everything that the camera sees. While one level of detail gives way to another,
    /// both are there.
    #[must_use]
    pub fn camera_lists(
        &self,
        queue: &Queue,
        (view, projection): (&Mat4, &Mat4),
        eye: Vec3,
    ) -> CameraLists {
        let frustum = Frustum::from_view_proj(&(*projection * *view));
        let order = BlendOrder::of(view);
        let sees = |kind| {
            move |object: &DrawObject| {
                self.is_seen(object)
                    && self.is_listed(object, Viewer::Camera, &[])
                    && self.kind_now(object) == kind
                    && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
            }
        };
        CameraLists {
            opaque: self.list_all(queue, Some(eye), Viewer::Camera, sees(SurfaceKind::Opaque)),
            masked: self.list_all(queue, Some(eye), Viewer::Camera, sees(SurfaceKind::Masked)),
            transparent: self.list_back_to_front(queue, order, sees(SurfaceKind::Transparent)),
        }
    }

    /// Writes row numbers for the GPU, and returns the place of the first.
    pub(super) fn write_visible(&self, queue: &Queue, rows: &[u32]) -> u32 {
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

    /// Counts what the camera sees of its lists: the solid things and those that are seen
    /// through, as far as the frame draws them.
    pub fn count_camera(&self, lists: &CameraLists, solid: bool, transparent: bool) {
        let solid = [&lists.opaque, &lists.masked].map(|list| (list, solid));
        for (list, _) in solid
            .into_iter()
            .chain([(&lists.transparent, transparent)])
            .filter(|l| l.1)
        {
            count_camera(self.counts_of(list));
        }
    }

    /// The draw calls of a list and their triangles.
    pub(crate) fn counts_of(&self, list: &DrawList) -> ViewCounts {
        let triangles = |batch: &Batch| {
            let indices = self.drawn(batch.object).indices.len() as u64;
            indices / 3 * batch.instances.len() as u64
        };
        ViewCounts {
            draw_calls: list.batches.len() as u64,
            triangles: list.batches.iter().map(triangles).sum(),
        }
    }
}
