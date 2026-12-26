//! The bodies that each pass of the small picture draws.

use super::band::Band;
use super::glowing::Glowing;
use crate::objects::{BlendOrder, DrawList, DrawObject, ObjectTable};
use crate::pass::NodeContext;

/// The bodies of a frame that each pass draws.
pub(super) struct Lists {
    pub hiding: DrawList,
    /// The solid ones that are drawn wider, if another pass asks where they are.
    pub small: Option<DrawList>,
    /// Those that a small one may hide, and the others.
    pub behind: Option<DrawList>,
    pub shining: DrawList,
    /// The transparent ones, from the back to the front.
    pub over: Option<DrawList>,
}

/// The table of the objects of a frame, and what to draw of it.
pub(super) type Scene<'a> = Option<(&'a ObjectTable, &'a Lists)>;

impl Lists {
    /// `has_over` is whether the frame has something that is seen through.
    pub fn of(
        ctx: &NodeContext<'_>,
        table: &ObjectTable,
        (glowing, has_over): (&Glowing, bool),
        band: &Band,
    ) -> Self {
        let queue = ctx.queue;
        let some_behind = glowing.some_behind();
        let asks_small = some_behind || (has_over && glowing.some_wider());
        let is_shining = |o: &DrawObject| glowing.is_solid(o) && !glowing.is_behind(o);
        let order = BlendOrder::of(&band.view);
        Self {
            hiding: table.list(queue, Some(band.eye), |o| glowing.may_be_hidden_by(o, band)),
            small: asks_small.then(|| table.list(queue, None, |o| glowing.widens(o))),
            behind: some_behind.then(|| table.list(queue, None, |o| glowing.is_behind(o))),
            shining: table.list(queue, None, is_shining),
            over: glowing
                .is_seen_through
                .then(|| table.list_back_to_front(queue, order, |o| glowing.is_over(o))),
        }
    }
}
