//! Timestamps that the render and compute passes write themselves.
//!
//! Apple GPUs take the time only at the start and the end of a pass, and only of a pass that
//! has work: an empty one gives zeros or times of other frames (#1281). So the passes that draw
//! and compute take their own times. While a pass of the graph is measured, its queries are
//! entered on the thread that records it, and every pass that is started with [`TimedEncoder`]
//! gets two of them. The `clippy.toml` of this crate forbids the methods of `wgpu` that
//! [`TimedEncoder`] replaces, so that no pass is left out.

use std::cell::RefCell;
use std::ops::Range;

use wgpu::{CommandEncoder, ComputePass, ComputePassDescriptor, QuerySet};
use wgpu::{RenderPass, RenderPassDescriptor};

/// The queries that the next passes of this thread write to.
struct Entered {
    queries: QuerySet,
    next: u32,
    capacity: u32,
}

thread_local! {
    static ENTERED: RefCell<Option<Entered>> = const { RefCell::new(None) };
}

/// Lets the passes of this thread write to `queries`, from the query `next` on.
pub(super) fn enter(queries: &QuerySet, next: u32, capacity: u32) {
    let queries = queries.clone();
    ENTERED.set(Some(Entered {
        queries,
        next,
        capacity,
    }));
}

/// Ends what [`enter`] began, and returns the first query that is still free.
pub(super) fn leave() -> Option<u32> {
    ENTERED.take().map(|entered| entered.next)
}

/// Takes the two queries of a pass, if the passes of this thread are measured. A pass for which
/// there are no queries left is not measured.
fn take() -> Option<(QuerySet, u32)> {
    ENTERED.with_borrow_mut(|entered| {
        let entered = entered.as_mut()?;
        let first = entered.next;
        if first + 2 > entered.capacity {
            return None;
        }
        entered.next += 2;
        Some((entered.queries.clone(), first))
    })
}

/// Starts passes that take their own time while the graph is measured (REQ-RND-014).
pub trait TimedEncoder {
    /// [`CommandEncoder::begin_render_pass`], measured.
    fn start_render_pass<'encoder>(
        &'encoder mut self,
        desc: &RenderPassDescriptor<'_>,
    ) -> RenderPass<'encoder>;
    /// [`CommandEncoder::begin_compute_pass`], measured.
    fn start_compute_pass<'encoder>(
        &'encoder mut self,
        desc: &ComputePassDescriptor<'_>,
    ) -> ComputePass<'encoder>;
}

#[allow(clippy::disallowed_methods)]
impl TimedEncoder for CommandEncoder {
    fn start_render_pass<'encoder>(
        &'encoder mut self,
        desc: &RenderPassDescriptor<'_>,
    ) -> RenderPass<'encoder> {
        let Some((query_set, first)) = take() else {
            return self.begin_render_pass(desc);
        };
        let timestamp_writes = Some(wgpu::RenderPassTimestampWrites {
            query_set: &query_set,
            beginning_of_pass_write_index: Some(first),
            end_of_pass_write_index: Some(first + 1),
        });
        self.begin_render_pass(&RenderPassDescriptor {
            timestamp_writes,
            ..desc.clone()
        })
    }

    fn start_compute_pass<'encoder>(
        &'encoder mut self,
        desc: &ComputePassDescriptor<'_>,
    ) -> ComputePass<'encoder> {
        let Some((query_set, first)) = take() else {
            return self.begin_compute_pass(desc);
        };
        let timestamp_writes = Some(wgpu::ComputePassTimestampWrites {
            query_set: &query_set,
            beginning_of_pass_write_index: Some(first),
            end_of_pass_write_index: Some(first + 1),
        });
        self.begin_compute_pass(&ComputePassDescriptor {
            timestamp_writes,
            ..desc.clone()
        })
    }
}

/// Turns the timestamps that the passes of a frame wrote into the time of each pass.
pub(super) struct PassTicks<'a> {
    pub stamps: &'a [u64],
    /// No timestamp of this frame is as old as this one. A pass without work writes none, and
    /// its queries then still hold those of the frame that used them before.
    pub older: u64,
    /// The latest end of the passes so far, of this frame and of those before it.
    pub ended: u64,
}

impl PassTicks<'_> {
    /// The ticks that the passes with the timestamps in `range` added: the time in which they
    /// ran and all passes before them had ended.
    ///
    /// The GPU starts the vertices of a pass while the pixels of earlier passes are still being
    /// drawn, so the time from the start of a pass to its end has the others in it.
    ///
    /// `None` if none of them wrote a time, or one wrote a time that is not valid.
    pub(super) fn added(&mut self, range: Range<u32>) -> Option<u64> {
        let stamps = self.stamps.get(range.start as usize..range.end as usize)?;
        let (pairs, _) = stamps.as_chunks::<2>();
        let mut added = None;
        for &[start, end] in pairs {
            if start <= self.older && end <= self.older {
                continue;
            }
            if start <= self.older || end < start || end == u64::MAX {
                return None;
            }
            let own = end.saturating_sub(start.max(self.ended));
            added = Some(added.unwrap_or(0) + own);
            self.ended = self.ended.max(end);
        }
        added
    }
}
