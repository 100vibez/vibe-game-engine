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
///
/// The passes of a game start with it too. On an Apple GPU, one that is begun the plain way has no
/// GPU time, and the passes that run beside it get its time added to theirs. A pass whose
/// descriptor has `timestamp_writes` of its own keeps them, and counts as one begun the plain way.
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
        let queries = desc.timestamp_writes.is_none().then(take).flatten();
        let Some((query_set, first)) = queries else {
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
        let queries = desc.timestamp_writes.is_none().then(take).flatten();
        let Some((query_set, first)) = queries else {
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

/// The timestamps that the passes of a frame wrote.
pub(super) struct Written<'a> {
    pub stamps: &'a [u64],
    /// No timestamp of this frame is as old as this one. A pass without work writes none, and
    /// its queries then still hold those of the frame that used them before.
    pub older: u64,
    /// The latest end of a pass in the frames before.
    pub ended: u64,
}

impl Written<'_> {
    /// The ticks that each pass of the graph added to the frame, and the latest end of a pass.
    /// `ranges` has the timestamps of each.
    ///
    /// A pass adds the time in which it ran and no pass that ended before it did. The time from
    /// its start to its end would have others in it: the GPU starts the vertices of a pass while
    /// the pixels of earlier passes are still being drawn. The order of the ends counts, and not
    /// that of the graph, because the GPU may run passes that do not depend on each other in
    /// another order.
    ///
    /// A pass has `None` if it wrote no time, or one that is not valid.
    pub(super) fn added(&self, ranges: &[Range<u32>]) -> (Vec<Option<u64>>, u64) {
        let mut added = vec![None; ranges.len()];
        let mut ends = Vec::new();
        for (pass, range) in ranges.iter().enumerate() {
            if let Some(pairs) = self.valid(range) {
                added[pass] = (!pairs.is_empty()).then_some(0);
                ends.extend(pairs.into_iter().map(|[start, end]| (end, start, pass)));
            }
        }
        ends.sort_unstable();
        let latest = ends
            .last()
            .map_or(self.ended, |(end, ..)| self.ended.max(*end));
        let mut covered = Covered::default();
        for (end, start, pass) in ends {
            let own = covered.add(start.max(self.ended), end);
            added[pass] = added[pass].map(|ticks| ticks + own);
        }
        (added, latest)
    }

    /// The latest timestamp that the queries hold, also where the times are not valid.
    pub(super) fn newest(&self) -> u64 {
        let stamps = self.stamps.iter().filter(|stamp| **stamp != u64::MAX);
        stamps.copied().fold(self.older, u64::max)
    }

    /// The starts and ends in `range` that were written, or `None` if one is not valid.
    fn valid(&self, range: &Range<u32>) -> Option<Vec<[u64; 2]>> {
        let stamps = self.stamps.get(range.start as usize..range.end as usize)?;
        let (pairs, _) = stamps.as_chunks::<2>();
        let written = |pair: &&[u64; 2]| pair.iter().any(|stamp| *stamp > self.older);
        let pairs: Vec<_> = pairs.iter().filter(written).copied().collect();
        let valid = |&[start, end]: &[u64; 2]| start > self.older && end >= start;
        let failed = |pair: &[u64; 2]| pair[1] == u64::MAX;
        (pairs.iter().all(valid) && !pairs.iter().any(failed)).then_some(pairs)
    }
}

/// The time in which some pass ran, as spans that do not touch, from the earliest on.
#[derive(Default)]
struct Covered(Vec<[u64; 2]>);

impl Covered {
    /// Adds a span that ends after all others, and returns how much of it was not covered yet.
    fn add(&mut self, start: u64, end: u64) -> u64 {
        let mut first = start;
        let mut before = 0;
        while let Some([other, until]) = self.0.pop_if(|[_, until]| *until >= start) {
            before += until - other.max(start);
            first = first.min(other);
        }
        if end > first {
            self.0.push([first, end]);
        }
        end.saturating_sub(start).saturating_sub(before)
    }
}
