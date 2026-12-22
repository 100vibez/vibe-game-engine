//! Explicit pass queries for the sized-lamp timing test. Metal requires the query resolve
//! to be submitted after the measured work completes; see the sized-lamp study.

use std::cell::{Cell, RefCell};

use wgpu::QuerySet;

thread_local! {
    static QUERIES: RefCell<Option<QuerySet>> = const { RefCell::new(None) };
    static OBJECT_DRAWN: Cell<bool> = const { Cell::new(false) };
}

/// Record one benchmark frame with twelve timestamp queries. Returns whether the optional
/// object motion pass ran. The caller resolves the queries after the frame completes.
/// Only the ignored sized-lamp timing test uses this scope.
#[doc(hidden)]
pub fn with_shadow_benchmark_queries(queries: &QuerySet, draw: impl FnOnce()) -> bool {
    QUERIES.with_borrow_mut(|current| {
        assert!(current.is_none(), "nested shadow benchmark");
        *current = Some(queries.clone());
    });
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            QUERIES.with_borrow_mut(|current| *current = None);
        }
    }
    let _reset = Reset;
    OBJECT_DRAWN.set(false);
    draw();
    OBJECT_DRAWN.get()
}

pub(crate) fn benchmark_query(object_draw: bool) -> Option<QuerySet> {
    let queries = QUERIES.with_borrow(Clone::clone);
    if queries.is_some() && object_draw {
        OBJECT_DRAWN.set(true);
    }
    queries
}

pub(crate) fn motion_render_writes(
    query: Option<&QuerySet>,
) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
    query.map(|query_set| wgpu::RenderPassTimestampWrites {
        query_set,
        beginning_of_pass_write_index: Some(2),
        end_of_pass_write_index: Some(3),
    })
}

pub(crate) fn motion_compute_writes(
    query: Option<&QuerySet>,
) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
    query.map(|query_set| wgpu::ComputePassTimestampWrites {
        query_set,
        beginning_of_pass_write_index: Some(0),
        end_of_pass_write_index: Some(1),
    })
}
