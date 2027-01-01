//! What a view sees, as lists of draw calls.

use std::ops::Range;

use glam::{Mat4, Vec3};
use wgpu::Queue;

use super::{BlendOrder, DrawObject, ObjectTable, SurfaceKind, Viewer};
use crate::culling::Frustum;
use crate::water::{water_pieces, MirroredPart, WaterBody};
use crate::work::{count_camera, CountedQueue, ViewCounts};

/// Instances that are drawn with one call.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Batch {
    /// An object of the batch. All have the same mesh and material.
    pub object: u32,
    /// Places in the buffer of visible rows.
    pub instances: Range<u32>,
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
    /// Level water that is one of the solid surfaces in the depth. Its own pass draws and lights
    /// it. It is empty for water whose bed is seen (REQ-RND-163).
    pub water: DrawList,
    /// The numbers of the objects that the pass of level water draws. They are in no list but
    /// [`Self::water`].
    pub(crate) water_objects: Vec<usize>,
    /// The part of the mirrored view that this water can show, if the camera sees any and the
    /// frame draws such a view.
    pub mirrored: Option<MirroredPart>,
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
        let seen = self.walk(viewer, &levels);
        self.list_all(queue, eye, seen, |object| {
            self.is_seen(object) && sees(object)
        })
    }

    /// Lists what casts a shadow into the map of `viewer`, seen or not (REQ-RND-157).
    pub fn list_casters(
        &self,
        queue: &Queue,
        viewer: Viewer,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let levels = self.levels_for(viewer);
        let cast = self.walk(viewer, &levels);
        self.list_all(queue, None, cast, |object| {
            object.is_caster() && sees(object)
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

    /// The same of the objects that `walk` gives with their numbers, in the order of the table.
    fn list_all<'a>(
        &self,
        queue: &Queue,
        eye: Option<Vec3>,
        walk: impl Iterator<Item = (usize, &'a DrawObject)>,
        sees: impl Fn(&DrawObject) -> bool,
    ) -> DrawList {
        let mut counts = vec![0_u32; self.batch_objects.len()];
        let mut near = vec![f32::MAX; if eye.is_some() { counts.len() } else { 0 }];
        let mut seen = Vec::new();
        for (index, object) in walk {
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

    /// Lists everything that the camera sees. While one level of detail gives way to another,
    /// both are there.
    ///
    /// `water` is the level water of the scene, or `None` without one. Its level meshes that the
    /// camera sees from above are in [`CameraLists::water`] alone, or in no list if it has a
    /// depth, for a pass that lights them. A caller without such a pass gives `None`. Everything
    /// else of the entity is in the list of its kind.
    ///
    /// `mirror` is the size of the frame in pixels, if its water draws a view of the scene to mirror.
    /// Without one [`CameraLists::mirrored`] is `None`.
    #[must_use]
    pub fn camera_lists(
        &self,
        queue: &Queue,
        (view, projection): (&Mat4, &Mat4),
        eye: Vec3,
        water: Option<&WaterBody>,
        mirror: Option<(u32, u32)>,
    ) -> CameraLists {
        let frustum = Frustum::from_view_proj(&(*projection * *view));
        let order = BlendOrder::of(view);
        let sees = |kind| {
            move |object: &DrawObject| {
                self.is_seen(object)
                    && self.kind_now(object) == kind
                    && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
            }
        };
        // Water over a bed is in no depth and in no shadow, like everything that is seen through.
        let has_depth = water.is_some_and(|water| water.depth.is_some());
        let walk = || self.walk(Viewer::Camera, &[]);
        let water_objects = water.map_or_else(Vec::new, |water| {
            let is_seen = sees(if has_depth {
                SurfaceKind::Transparent
            } else {
                SurfaceKind::Opaque
            });
            water_pieces(walk(), water.entity, (&frustum, eye.y), is_seen)
        });
        let mirrored = water.zip(mirror).and_then(|(water, size)| {
            self.mirrored_part((view, projection), water, (&water_objects, size))
        });
        // Each piece by itself: the pieces of a large mesh share a row, and one at another height
        // is no water.
        let is_water = |object: &DrawObject| {
            let same = |index: &usize| std::ptr::eq(&raw const self.objects[*index], object);
            water_objects.iter().any(same)
        };
        let water = if has_depth || water_objects.is_empty() {
            DrawList::default()
        } else {
            self.list_all(queue, None, walk(), is_water)
        };
        let is_opaque = sees(SurfaceKind::Opaque);
        let is_transparent = sees(SurfaceKind::Transparent);
        CameraLists {
            opaque: self.list_all(queue, Some(eye), walk(), |object| {
                is_opaque(object) && !is_water(object)
            }),
            water,
            masked: self.list_all(queue, Some(eye), walk(), sees(SurfaceKind::Masked)),
            transparent: self.list_back_to_front(queue, order, |object| {
                is_transparent(object) && !is_water(object)
            }),
            water_objects,
            mirrored,
        }
    }

    /// What the water of these objects can mirror.
    fn mirrored_part(
        &self,
        camera: (&Mat4, &Mat4),
        water: &WaterBody,
        (objects, size): (&[usize], (u32, u32)),
    ) -> Option<MirroredPart> {
        let pieces = objects.iter().map(|index| &self.objects[*index]);
        let roughness = |object: &DrawObject| self.rows[object.row as usize].metallic_roughness[1];
        let roughest = pieces.clone().map(roughness).fold(0., f32::max);
        let bounds: Vec<_> = pieces.map(|object| object.bounds).collect();
        MirroredPart::of(camera, (water.steepest(), roughest), &bounds, size)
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
        let solid = [&lists.opaque, &lists.masked, &lists.water].map(|list| (list, solid));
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
            let indices = self.objects[batch.object as usize].indices.len() as u64;
            indices / 3 * batch.instances.len() as u64
        };
        ViewCounts {
            draw_calls: list.batches.len() as u64,
            triangles: list.batches.iter().map(triangles).sum(),
        }
    }
}
