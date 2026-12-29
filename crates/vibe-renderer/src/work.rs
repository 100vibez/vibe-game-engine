//! Counts of the work that the renderer gives the GPU in a frame.
//!
//! A [`WorkCounter`] collects the counts of one renderer. While a frame is drawn, the counter
//! is entered on the thread that draws it ([`WorkCounter::frame`]). Every GPU object that is
//! created, every upload and every draw call on that thread then counts towards it, wherever
//! the code is: in the render state, in a pass or in a helper of a pass.
//!
//! The renderer creates, uploads and draws only through the methods of [`CountedDevice`],
//! [`CountedQueue`] and [`CountedPass`]. The `clippy.toml` of this crate forbids the
//! methods of `wgpu` that they replace, so that no place is left out.
//!
//! Work on a thread where no counter is entered is not counted. A thread that helps with a
//! frame enters the counter of the thread that started it ([`WorkCounter::current`]).

use std::cell::RefCell;
use std::marker::PhantomData;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use wgpu::util::{BufferInitDescriptor, DeviceExt, TextureDataOrder};

use crate::csm::MAX_CASCADES;

mod views;

pub use views::ViewCounts;
use views::ViewTotals;
pub(crate) use views::{count_camera, count_sun_map};

/// Why a physical point or spot shadow map layer was cleared and drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampMapRedraw {
    /// The layer has no previous depth contents.
    NewLayer,
    /// This recording is untracked or its predecessor has no confirmed submission.
    Unconfirmed,
    /// The world or object table changed.
    Scene,
    /// A frame of caster changes was missed.
    FrameGap,
    /// A different lamp or face now occupies the layer.
    Owner,
    /// The matrix used to draw the layer changed.
    Projection,
    /// The lamp excludes a different set of entities.
    Exclusions,
    /// A caster changed inside the old or new face bounds.
    Caster,
}

pub(crate) fn count_lamp_map(reason: LampMapRedraw) {
    count(|totals| add(&totals.lamp_maps[reason as usize], 1));
}

/// How much work the renderer gave the GPU in one frame.
///
/// The numbers do not depend on the speed of the machine: the same scene, settings and size
/// give the same numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FrameCounts {
    /// Number of layer redraws, indexed by [`LampMapRedraw`].
    pub lamp_maps: [u64; 8],
    /// Draw calls.
    pub draw_calls: u64,
    /// Triangles that the draw calls draw, all instances together.
    pub triangles: u64,
    /// The objects that the camera sees.
    pub camera: ViewCounts,
    /// The objects in each shadow map of the sun, as far as it was drawn in this frame.
    pub sun_maps: [ViewCounts; MAX_CASCADES],
    /// Buffers that were created.
    pub buffers: u64,
    /// Textures that were created.
    pub textures: u64,
    /// Bind groups that were created.
    pub bind_groups: u64,
    /// Render and compute pipelines that were created.
    pub pipelines: u64,
    /// Bytes sent to the GPU: contents of new buffers and textures, and writes to them.
    pub uploaded_bytes: u64,
}

/// The counts that are still being collected.
#[derive(Debug, Default)]
struct Totals {
    lamp_maps: [AtomicU64; 8],
    draw_calls: AtomicU64,
    triangles: AtomicU64,
    camera: ViewTotals,
    sun_maps: [ViewTotals; MAX_CASCADES],
    buffers: AtomicU64,
    textures: AtomicU64,
    bind_groups: AtomicU64,
    pipelines: AtomicU64,
    uploaded_bytes: AtomicU64,
}

impl Totals {
    /// Returns the counts so far and starts again from zero.
    fn take(&self) -> FrameCounts {
        let take = |count: &AtomicU64| count.swap(0, Ordering::Relaxed);
        FrameCounts {
            lamp_maps: std::array::from_fn(|i| take(&self.lamp_maps[i])),
            draw_calls: take(&self.draw_calls),
            triangles: take(&self.triangles),
            camera: self.camera.take(),
            sun_maps: std::array::from_fn(|i| self.sun_maps[i].take()),
            buffers: take(&self.buffers),
            textures: take(&self.textures),
            bind_groups: take(&self.bind_groups),
            pipelines: take(&self.pipelines),
            uploaded_bytes: take(&self.uploaded_bytes),
        }
    }
}

#[derive(Debug, Default)]
struct Shared {
    totals: Totals,
    last_frame: Mutex<FrameCounts>,
}

/// Collects the counts of one renderer.
///
/// Clones share their counts.
#[derive(Clone, Debug, Default)]
pub struct WorkCounter {
    shared: Arc<Shared>,
}

thread_local! {
    /// The counter that the work of this thread counts towards.
    static CURRENT: RefCell<Option<WorkCounter>> = const { RefCell::new(None) };
}

impl WorkCounter {
    /// Creates a counter with nothing counted.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the counter that is entered on this thread, if any.
    #[must_use]
    pub fn current() -> Option<Self> {
        CURRENT.with(|current| current.borrow().clone())
    }

    /// Counts the work of this thread until the returned guard is dropped.
    ///
    /// The work counts towards the next frame that [`Self::frame`] finishes.
    #[must_use = "work is counted only while the guard lives"]
    pub fn enter(&self) -> WorkScope {
        let previous = CURRENT.with(|current| current.replace(Some(self.clone())));
        WorkScope {
            previous,
            finishes: None,
            _thread: PhantomData,
        }
    }

    /// Counts the work of this thread for a frame. When the returned guard is dropped, what
    /// was counted since the last frame becomes the counts of [`Self::last_frame`].
    #[must_use = "the frame ends when the guard is dropped"]
    pub fn frame(&self) -> WorkScope {
        let mut scope = self.enter();
        scope.finishes = Some(self.clone());
        scope
    }

    /// Returns the counts of the last frame that was finished.
    #[must_use]
    pub fn last_frame(&self) -> FrameCounts {
        *self
            .shared
            .last_frame
            .lock()
            .expect("frame counts lock poisoned")
    }

    fn finish_frame(&self) {
        let counts = self.shared.totals.take();
        *self
            .shared
            .last_frame
            .lock()
            .expect("frame counts lock poisoned") = counts;
    }
}

/// Keeps a [`WorkCounter`] entered on this thread. Dropping it enters the one before again.
#[derive(Debug)]
pub struct WorkScope {
    previous: Option<WorkCounter>,
    finishes: Option<WorkCounter>,
    /// The guard belongs to the thread whose counter it changed.
    _thread: PhantomData<*const ()>,
}

impl Drop for WorkScope {
    fn drop(&mut self) {
        let previous = self.previous.take();
        CURRENT.with(|current| *current.borrow_mut() = previous);
        if let Some(counter) = self.finishes.take() {
            counter.finish_frame();
        }
    }
}

/// Adds to the counter that is entered on this thread.
fn count(add: impl FnOnce(&Totals)) {
    CURRENT.with(|current| {
        if let Some(counter) = current.borrow().as_ref() {
            add(&counter.shared.totals);
        }
    });
}

fn add(count: &AtomicU64, value: u64) {
    count.fetch_add(value, Ordering::Relaxed);
}

fn len(data: &[u8]) -> u64 {
    data.len() as u64
}

/// Triangles of a draw call with a triangle list, the only topology that the renderer uses.
fn triangles(vertices: &Range<u32>, instances: &Range<u32>) -> u64 {
    let count = |range: &Range<u32>| u64::from(range.end.saturating_sub(range.start));
    count(vertices) / 3 * count(instances)
}

/// The traits of the counted methods, and the one that starts measured passes.
pub mod prelude {
    pub use crate::timing::TimedEncoder;

    pub use super::{CountedDevice, CountedPass, CountedQueue};
}

/// Creates GPU objects and counts them.
pub trait CountedDevice {
    /// [`wgpu::Device::create_buffer`], counted.
    fn make_buffer(&self, desc: &wgpu::BufferDescriptor<'_>) -> wgpu::Buffer;
    /// [`DeviceExt::create_buffer_init`], counted with its contents.
    fn make_buffer_init(&self, desc: &BufferInitDescriptor<'_>) -> wgpu::Buffer;
    /// A buffer of `size` bytes that is mapped, to fill with data for a copy to a texture or
    /// another buffer. Counted as a buffer, and its bytes as sent.
    ///
    /// When the memory is not enough for it, the device stays, and an error scope for
    /// [`wgpu::ErrorFilter::OutOfMemory`] gets the error. All other ways to send data take a
    /// buffer that `wgpu` makes itself, and without memory for that one the device is lost
    /// (ADR-0032).
    fn make_upload_buffer(&self, label: &str, size: wgpu::BufferAddress) -> wgpu::Buffer;
    /// [`wgpu::Device::create_texture`], counted.
    fn make_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture;
    /// [`DeviceExt::create_texture_with_data`], counted with its contents.
    fn make_texture_with_data(
        &self,
        queue: &wgpu::Queue,
        desc: &wgpu::TextureDescriptor<'_>,
        order: TextureDataOrder,
        data: &[u8],
    ) -> wgpu::Texture;
    /// [`wgpu::Device::create_bind_group`], counted.
    fn make_bind_group(&self, desc: &wgpu::BindGroupDescriptor<'_>) -> wgpu::BindGroup;
    /// [`wgpu::Device::create_render_pipeline`], counted.
    fn make_render_pipeline(
        &self,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline;
    /// [`wgpu::Device::create_compute_pipeline`], counted.
    fn make_compute_pipeline(
        &self,
        desc: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> wgpu::ComputePipeline;
}

#[allow(clippy::disallowed_methods)]
impl CountedDevice for wgpu::Device {
    fn make_buffer(&self, desc: &wgpu::BufferDescriptor<'_>) -> wgpu::Buffer {
        count(|totals| add(&totals.buffers, 1));
        self.create_buffer(desc)
    }

    fn make_buffer_init(&self, desc: &BufferInitDescriptor<'_>) -> wgpu::Buffer {
        count(|totals| {
            add(&totals.buffers, 1);
            add(&totals.uploaded_bytes, len(desc.contents));
        });
        self.create_buffer_init(desc)
    }

    fn make_upload_buffer(&self, label: &str, size: wgpu::BufferAddress) -> wgpu::Buffer {
        count(|totals| {
            add(&totals.buffers, 1);
            add(&totals.uploaded_bytes, size);
        });
        self.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            // Without `MAP_WRITE`, `wgpu` would map another buffer that it makes itself.
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        })
    }

    fn make_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture {
        count(|totals| add(&totals.textures, 1));
        self.create_texture(desc)
    }

    fn make_texture_with_data(
        &self,
        queue: &wgpu::Queue,
        desc: &wgpu::TextureDescriptor<'_>,
        order: TextureDataOrder,
        data: &[u8],
    ) -> wgpu::Texture {
        count(|totals| {
            add(&totals.textures, 1);
            add(&totals.uploaded_bytes, len(data));
        });
        self.create_texture_with_data(queue, desc, order, data)
    }

    fn make_bind_group(&self, desc: &wgpu::BindGroupDescriptor<'_>) -> wgpu::BindGroup {
        count(|totals| add(&totals.bind_groups, 1));
        self.create_bind_group(desc)
    }

    fn make_render_pipeline(
        &self,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline {
        count(|totals| add(&totals.pipelines, 1));
        self.create_render_pipeline(desc)
    }

    fn make_compute_pipeline(
        &self,
        desc: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> wgpu::ComputePipeline {
        count(|totals| add(&totals.pipelines, 1));
        self.create_compute_pipeline(desc)
    }
}

/// Sends data to the GPU and counts its bytes.
pub trait CountedQueue {
    /// [`wgpu::Queue::write_buffer`], counted.
    fn upload_buffer(&self, buffer: &wgpu::Buffer, offset: wgpu::BufferAddress, data: &[u8]);
    /// [`wgpu::Queue::write_texture`], counted.
    fn upload_texture(
        &self,
        texture: wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        data_layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    );
}

#[allow(clippy::disallowed_methods)]
impl CountedQueue for wgpu::Queue {
    fn upload_buffer(&self, buffer: &wgpu::Buffer, offset: wgpu::BufferAddress, data: &[u8]) {
        count(|totals| add(&totals.uploaded_bytes, len(data)));
        self.write_buffer(buffer, offset, data);
    }

    fn upload_texture(
        &self,
        texture: wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        data_layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    ) {
        count(|totals| add(&totals.uploaded_bytes, len(data)));
        self.write_texture(texture, data, data_layout, size);
    }
}

/// Draws and counts the draw call and its triangles.
pub trait CountedPass {
    /// [`wgpu::RenderPass::draw`], counted.
    fn draw_counted(&mut self, vertices: Range<u32>, instances: Range<u32>);
    /// [`wgpu::RenderPass::draw_indexed`], counted.
    fn draw_indexed_counted(
        &mut self,
        indices: Range<u32>,
        base_vertex: i32,
        instances: Range<u32>,
    );
}

#[allow(clippy::disallowed_methods)]
impl CountedPass for wgpu::RenderPass<'_> {
    fn draw_counted(&mut self, vertices: Range<u32>, instances: Range<u32>) {
        count(|totals| {
            add(&totals.draw_calls, 1);
            add(&totals.triangles, triangles(&vertices, &instances));
        });
        self.draw(vertices, instances);
    }

    fn draw_indexed_counted(
        &mut self,
        indices: Range<u32>,
        base_vertex: i32,
        instances: Range<u32>,
    ) {
        count(|totals| {
            add(&totals.draw_calls, 1);
            add(&totals.triangles, triangles(&indices, &instances));
        });
        self.draw_indexed(indices, base_vertex, instances);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(vertices: u32, instances: u32) {
        count(|totals| {
            add(&totals.draw_calls, 1);
            add(
                &totals.triangles,
                triangles(&(0..vertices), &(0..instances)),
            );
        });
    }

    #[test]
    fn a_frame_takes_what_was_counted_since_the_last_one() {
        let counter = WorkCounter::new();
        {
            let _setup = counter.enter();
            draw(3, 1);
        }
        {
            let _frame = counter.frame();
            draw(36, 2);
        }
        let counts = counter.last_frame();
        assert_eq!(counts.draw_calls, 2);
        assert_eq!(counts.triangles, 1 + 24);

        drop(counter.frame());
        assert_eq!(counter.last_frame(), FrameCounts::default());
    }

    #[test]
    fn nothing_is_counted_outside_a_scope() {
        let counter = WorkCounter::new();
        draw(3, 1);
        drop(counter.frame());
        assert_eq!(counter.last_frame().draw_calls, 0);
        assert!(WorkCounter::current().is_none());
    }

    #[test]
    fn a_scope_inside_another_gives_the_outer_counter_back() {
        let (outer, inner) = (WorkCounter::new(), WorkCounter::new());
        let outer_frame = outer.frame();
        {
            let _inner = inner.frame();
            draw(3, 1);
        }
        draw(6, 1);
        drop(outer_frame);
        assert_eq!(inner.last_frame().triangles, 1);
        assert_eq!(outer.last_frame().triangles, 2);
    }

    #[test]
    fn a_helper_thread_counts_towards_the_counter_it_enters() {
        let counter = WorkCounter::new();
        let frame = counter.frame();
        let current = WorkCounter::current().expect("a counter is entered");
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let _helper = current.enter();
                draw(3, 4);
            });
        });
        drop(frame);
        assert_eq!(counter.last_frame().triangles, 4);
    }
}
