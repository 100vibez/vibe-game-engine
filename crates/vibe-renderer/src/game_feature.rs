//! A feature of the game, handed to the frame through the configuration.
//!
//! How a game adds its own part of the picture is on the page "Features and slots"
//! (`docs/rendering/features.md`, "Step 6: a game's own features").

use std::sync::{Arc, Mutex};

use crate::feature::{Reads, RenderFeature};
use crate::{FrameBuilder, FrameTargets};

/// A feature of the game. The game keeps a copy and puts others in the configuration.
///
/// The feature keeps its passes inside itself, with [`crate::KeptPass`], as the engine's
/// features do. They last as long as a copy of the handle does. Two handles are equal when
/// they hold the same feature, so a configuration with the same features is the same
/// configuration.
///
/// A feature belongs to one renderer, as what it keeps was made on that renderer's device.
/// Two renderers each get a feature of their own.
#[derive(Clone)]
pub struct GameFeature(Arc<Mutex<dyn RenderFeature>>);

impl GameFeature {
    /// Hands `feature` to the frame.
    pub fn new(feature: impl RenderFeature) -> Self {
        Self(Arc::new(Mutex::new(feature)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, dyn RenderFeature + 'static> {
        self.0.lock().expect("game feature lock poisoned")
    }
}

impl PartialEq for GameFeature {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.0), Arc::as_ptr(&other.0))
    }
}

impl std::fmt::Debug for GameFeature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("GameFeature").field(&self.name()).finish()
    }
}

impl RenderFeature for GameFeature {
    fn name(&self) -> &'static str {
        self.lock().name()
    }

    fn reads(&self) -> Reads {
        self.lock().reads()
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        self.lock().build(frame, targets);
    }
}

/// Where in the frame a feature of the game adds its passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Point {
    /// After the light of solid objects and the sky, before reflections and transparent
    /// objects. The picture is `targets.hdr`, at the render size.
    AfterSolid,
    /// After transparent objects, before smoothing, exposure, bloom and tone mapping. The
    /// picture is `targets.hdr`, at the render size.
    BeforeToneMapping,
    /// After tone mapping, before fast smoothing (FXAA). The picture is `targets.ldr_output`,
    /// at the size of the display; the feature asks for it with [`Reads::tone_mapped`].
    AfterToneMapping,
}

/// A feature of the game at its point. Features at one point add their passes in the order of
/// [`crate::RenderConfig::added`].
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    /// Where the feature adds its passes.
    pub point: Point,
    /// The feature.
    pub feature: GameFeature,
}
