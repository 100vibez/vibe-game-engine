//! What a game and a scene say about bloom, and what the levels of the glow weigh for it
//! (REQ-RND-097, ADR-0177).

use serde::{Deserialize, Serialize};

/// The number of levels that the default width has at [`REFERENCE_HEIGHT`].
const REFERENCE_LEVELS: f32 = 5.0;
/// The height of the picture, in pixels, at which five equal levels have the default width.
const REFERENCE_HEIGHT: f32 = 1080.0;
/// The default width of the glow, in percent of the height of the picture.
const DEFAULT_WIDTH: f32 = 4.5;
/// The default part of the light that is spread, in percent.
const DEFAULT_STRENGTH: f32 = 20.0;
/// The default width of the border around the picture that glows into it, in percent of the
/// height of the picture.
const DEFAULT_EDGE: f32 = 6.0;
/// The border is a multiple of this many pixels, so that the pixels of the five levels of 1080
/// lines lie where they do without it.
const EDGE_STEP: u32 = 32;
/// Between two levels a mix of both reaches a little farther than the width asked for. This
/// part of a level takes it back: found by computing the glow of a point, where it leaves
/// less than 3 % between 720 and 2160 lines.
const BETWEEN_LEVELS: f32 = 0.33;

/// The settings of bloom, in [`Bloom::Glow`](crate::Bloom::Glow).
///
/// A scene that has a [`SceneBloom`] takes the place of the strength, the width and the edge.
///
/// ```
/// use vibe_renderer::BloomSettings;
///
/// // A lens with less glare than the default.
/// let clean = BloomSettings {
///     strength: 5.0,
///     ..BloomSettings::default()
/// };
/// assert_eq!(clean.width, 4.5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomSettings {
    /// The part of the light of every pixel that is spread around it, in percent from 0 to
    /// 100. The light is taken from the pixel, so the picture gets no brighter. At 0 there is
    /// no pass for bloom.
    ///
    /// Default: 20
    pub strength: f32,

    /// How far the glow reaches, in percent of the height of the picture: nine tenths of the
    /// glow of a small lamp are nearer to it than this. The same at every resolution.
    ///
    /// Default: 4.5
    pub width: f32,

    /// How far beside the picture a glowing body still glows into it, in percent of the height
    /// of the picture. The glow of a lamp then goes over this distance when the lamp leaves the
    /// picture, and comes over it when the lamp comes in. At 0 it goes at once, as the lamp does,
    /// and nothing is drawn for it.
    ///
    /// Default: 6
    pub edge: f32,

    /// Brightness, after the exposure, below which light does not glow. 0 lets all light
    /// glow, as a lens does.
    ///
    /// Default: 0
    pub threshold: f32,

    /// Width of a soft start below the threshold, at most as wide as it.
    ///
    /// Default: 0
    pub knee: f32,
}

impl Default for BloomSettings {
    fn default() -> Self {
        Self {
            strength: DEFAULT_STRENGTH,
            width: DEFAULT_WIDTH,
            edge: DEFAULT_EDGE,
            threshold: 0.0,
            knee: 0.0,
        }
    }
}

impl BloomSettings {
    /// These settings with the strength, the width and the edge that a scene asks for.
    #[must_use]
    pub fn in_scene(self, scene: Option<SceneBloom>) -> Self {
        scene.map_or(self, |scene| Self {
            strength: scene.strength,
            width: scene.width,
            edge: scene.edge,
            ..self
        })
    }

    /// The part of the light that is spread, from 0 to 1.
    #[must_use]
    pub fn part(&self) -> f32 {
        (self.strength / 100.0).clamp(0.0, 1.0)
    }
}

/// How strong and how wide the bloom of a scene is: a setting that an entity of the scene
/// carries, as it carries the fog. It has an effect where the project has bloom on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneBloom {
    /// [`BloomSettings::strength`].
    pub strength: f32,
    /// [`BloomSettings::width`].
    pub width: f32,
    /// [`BloomSettings::edge`].
    pub edge: f32,
}
vibe_core::resource!(SceneBloom);

impl Default for SceneBloom {
    fn default() -> Self {
        Self {
            strength: DEFAULT_STRENGTH,
            width: DEFAULT_WIDTH,
            edge: DEFAULT_EDGE,
        }
    }
}

/// The pixels on each side of a picture of `height` pixels that count for its glow, when they are
/// `edge` percent of it.
pub(super) fn border(height: u32, edge: f32) -> u32 {
    // More than half of the height beside the picture has no use.
    let percent = f64::from(edge).clamp(0.0, 50.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wanted = (f64::from(height) * percent / 100.0).round() as u32;
    if wanted < 2 {
        return 0;
    }
    // A smaller picture has fewer levels, and a smaller step keeps them where they are.
    let step = EDGE_STEP.min(1 << wanted.ilog2());
    (wanted + step / 2) / step * step
}

/// The most light, after the exposure, that four pixels beside each other have on average in
/// the glow when nothing smooths the picture over time. White is about 1. A glint on a thin
/// edge has thousands in one frame and nothing in the next; a lamp in the picture has less
/// than this (ADR-0177).
const LIGHT_LIMIT: f32 = 128.0;

/// The most light that bloom reads. 0 is no limit, when the picture is smoothed over time.
pub(super) fn light_limit(is_smoothed: bool) -> f32 {
    if is_smoothed {
        0.0
    } else {
        LIGHT_LIMIT
    }
}

/// The weight of each level of the glow, from the one of half the size on, for a picture of
/// `height` pixels and a glow of `width` percent of it. They add up to 1, so that no light is
/// added.
///
/// Each level reaches twice as far as the one before. The default is five equal levels at
/// 1080 lines; twice the height or twice the width is the same five, one level further on.
/// What lies between has a part of a level at both ends.
pub(super) fn level_weights(height: u32, width: f32) -> Vec<f32> {
    #[allow(clippy::cast_precision_loss)]
    let height = height.max(2) as f32;
    let most = height.log2().floor();
    let doublings = (height / REFERENCE_HEIGHT * width.max(0.01) / DEFAULT_WIDTH).log2();
    let between = doublings - doublings.floor();
    let first = doublings - BETWEEN_LEVELS * between * (1.0 - between);
    let last = (first + REFERENCE_LEVELS).clamp(1.0, most);
    let first = last - REFERENCE_LEVELS;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let levels = last.ceil() as u16;
    let part = |level: u16| {
        let place = f32::from(level);
        // What would be finer than the first level belongs to it.
        let from = if level == 0 { first } else { first.max(place) };
        (last.min(place + 1.0) - from).max(0.0) / REFERENCE_LEVELS
    };
    (0..levels).map(part).collect()
}
