//! The bodies that each pass of the small picture draws.

use super::band::Band;
use super::glowing::Glowing;
use crate::objects::{BlendOrder, DrawList, DrawObject, ObjectTable, Viewer};
use crate::pass::NodeContext;

/// The bodies of a frame that each pass draws.
pub(super) struct Lists {
    pub hiding: DrawList,
    /// The solid ones that are drawn wider, if they hide others.
    pub small: Option<DrawList>,
    /// All solid ones, if something that is seen through may be behind one.
    pub fronts: Option<DrawList>,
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
        let is_shining = |o: &DrawObject| glowing.is_solid(o) && !glowing.is_behind(o);
        let order = BlendOrder::of(&band.view);
        // While one level of detail gives way to another both are there, cut as in the picture.
        let list = |eye, sees: &dyn Fn(&DrawObject) -> bool| {
            table.list_glowing_by_place(queue, eye, Viewer::Camera, sees)
        };
        Self {
            hiding: list(Some(band.eye), &|o| glowing.may_be_hidden_by(o, band)),
            small: some_behind.then(|| list(None, &|o| glowing.widens(o))),
            behind: some_behind.then(|| list(None, &|o| glowing.is_behind(o))),
            fronts: has_over.then(|| list(None, &|o| glowing.is_solid(o))),
            shining: list(None, &is_shining),
            over: glowing
                .is_seen_through
                .then(|| table.list_back_to_front(queue, order, |o| glowing.is_over(o))),
        }
    }
}
