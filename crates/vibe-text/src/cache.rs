//! Layouts that are kept between frames.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{Fonts, Text, TextLayout};

/// Keeps the layouts of the texts that are shown, so that a text is laid out again only
/// when it, its style or its width changes.
///
/// Call [`Self::get`] for each text that is shown in a frame, and [`Self::end_frame`] at the
/// end of the frame. Layouts that were not asked for in a frame are dropped then, so that
/// texts that are not shown cost nothing.
#[derive(Debug, Default)]
pub struct LayoutCache {
    entries: HashMap<Text, Entry>,
    frame: u64,
    layouts: u64,
}

#[derive(Debug)]
struct Entry {
    layout: Arc<TextLayout>,
    frame: u64,
}

impl LayoutCache {
    /// An empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The layout of a text: the kept one, or a new one if the text was not shown in the
    /// last frame.
    pub fn get(&mut self, fonts: &mut Fonts, text: &Text) -> Arc<TextLayout> {
        let frame = self.frame;
        if let Some(entry) = self.entries.get_mut(text) {
            entry.frame = frame;
            return Arc::clone(&entry.layout);
        }
        let layout = Arc::new(fonts.layout(text));
        self.layouts += 1;
        let entry = Entry {
            layout: Arc::clone(&layout),
            frame,
        };
        self.entries.insert(text.clone(), entry);
        layout
    }

    /// Ends a frame: drops the layouts that were not asked for in it.
    pub fn end_frame(&mut self) {
        let frame = self.frame;
        self.entries.retain(|_, entry| entry.frame == frame);
        self.frame += 1;
    }

    /// How many layouts this cache has made since it was created.
    #[must_use]
    pub fn layouts(&self) -> u64 {
        self.layouts
    }

    /// How many layouts it keeps.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it keeps no layout.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
