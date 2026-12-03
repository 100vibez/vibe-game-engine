//! Text rendering via glyphon.

use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer as GlyphonRenderer, Viewport,
};
use wgpu::{Device, MultisampleState, Queue, RenderPass, TextureFormat};

use crate::draw::{DrawCommand, DrawList};
use crate::widget::Rect;

/// Text renderer using glyphon.
pub struct TextRenderer {
    /// Font system for text shaping.
    font_system: FontSystem,

    /// Glyph cache.
    swash_cache: SwashCache,

    /// Glyph cache for GPU rendering.
    #[allow(dead_code)] // Kept alive for glyphon glyph cache lifetime
    cache: Cache,

    /// Text atlas for GPU glyph storage.
    atlas: TextAtlas,

    /// Viewport for rendering.
    viewport: Viewport,

    /// The glyphon text renderer.
    renderer: GlyphonRenderer,

    /// Laid out texts of the current draw list.
    buffers: Vec<Buffer>,

    /// Where the texts are drawn, one for each text command.
    entries: Vec<TextEntry>,

    /// Current screen size.
    screen_size: (u32, u32),

    /// DPI scale factor for `HiDPI` displays.
    scale_factor: f32,
}

/// A place where a text buffer is drawn.
struct TextEntry {
    /// Index of the text buffer.
    buffer: usize,
    left: f32,
    top: f32,
    scale: f32,
    color: Color,
    /// Clip rectangle for this text (None = no clipping).
    clip_rect: Option<Rect>,
}

impl TextRenderer {
    /// Creates a new text renderer.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Self {
        // Create font system with system fonts
        let font_system = FontSystem::new();

        // Create swash cache for rasterization
        let swash_cache = SwashCache::new();

        // Create glyph cache
        let cache = Cache::new(device);

        // Create text atlas
        let mut atlas = TextAtlas::new(device, queue, &cache, format);

        // Create viewport
        let viewport = Viewport::new(device, &cache);

        // Create glyphon renderer
        let renderer = GlyphonRenderer::new(&mut atlas, device, MultisampleState::default(), None);

        Self {
            font_system,
            swash_cache,
            cache,
            atlas,
            viewport,
            renderer,
            buffers: Vec::new(),
            entries: Vec::new(),
            screen_size: (800, 600),
            scale_factor: 1.0,
        }
    }

    /// Sets the screen size for text rendering.
    pub fn set_screen_size(&mut self, width: u32, height: u32) {
        self.screen_size = (width, height);
    }

    /// Sets the DPI scale factor for `HiDPI` displays.
    pub fn set_scale_factor(&mut self, scale: f32) {
        self.scale_factor = scale;
    }

    /// Lays out a text with the system UI font.
    fn lay_out(&mut self, text: &str, font_size: f32) -> Buffer {
        // Scale font size for HiDPI displays
        let scaled_font_size = font_size * self.scale_factor;

        // Create metrics for this text
        // Use line height equal to font size for tight UI text alignment
        let metrics = Metrics::new(scaled_font_size, scaled_font_size);

        // Create buffer
        let mut buffer = Buffer::new(&mut self.font_system, metrics);

        // Set buffer size (width for wrapping, height doesn't matter much for single line)
        buffer.set_size(
            Some(2000.0 * self.scale_factor),
            Some(scaled_font_size * 2.0),
        );

        // Set text with system UI font
        // Use platform-specific system font for native look
        #[cfg(target_os = "macos")]
        let font_family = Family::Name(".AppleSystemUIFont");

        #[cfg(target_os = "windows")]
        let font_family = Family::Name("Segoe UI");

        #[cfg(target_os = "linux")]
        let font_family = Family::SansSerif; // Linux varies, use default sans-serif

        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        let font_family = Family::SansSerif;

        let attrs = Attrs::new().family(font_family);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);

        // Shape the text
        buffer.shape_until_scroll(&mut self.font_system, false);
        buffer
    }

    /// Prepares text from the draw list for rendering.
    pub fn prepare(&mut self, device: &Device, queue: &Queue, draw_list: &DrawList) {
        self.buffers.clear();
        self.entries.clear();
        // Copies of a text, as for an outline, are laid out only once.
        let mut previous: Option<(&str, f32)> = None;

        // Update viewport resolution
        self.viewport.update(
            queue,
            Resolution {
                width: self.screen_size.0,
                height: self.screen_size.1,
            },
        );

        // Track current clip rect
        let mut clip_stack: Vec<Rect> = Vec::new();

        // Process text commands from draw list
        for command in &draw_list.commands {
            match command {
                DrawCommand::PushClip(rect) => {
                    // Intersect with current clip if any
                    let clipped = if let Some(current) = clip_stack.last() {
                        current.intersection(rect).unwrap_or(*rect)
                    } else {
                        *rect
                    };
                    clip_stack.push(clipped);
                }
                DrawCommand::PopClip => {
                    clip_stack.pop();
                }
                DrawCommand::Text {
                    text,
                    position,
                    font_size,
                    color,
                } => {
                    if previous != Some((text.as_str(), *font_size)) {
                        previous = Some((text.as_str(), *font_size));
                        let buffer = self.lay_out(text, *font_size);
                        self.buffers.push(buffer);
                    }

                    // Convert color
                    let glyphon_color = Color::rgba(
                        (color.r * 255.0) as u8,
                        (color.g * 255.0) as u8,
                        (color.b * 255.0) as u8,
                        (color.a * 255.0) as u8,
                    );

                    // Scale position for HiDPI displays
                    // Text positioning is handled by the calling code - no additional offset needed
                    self.entries.push(TextEntry {
                        buffer: self.buffers.len() - 1,
                        left: position.x * self.scale_factor,
                        top: position.y * self.scale_factor,
                        scale: 1.0,
                        color: glyphon_color,
                        clip_rect: clip_stack.last().copied(),
                    });
                }
                // Ignore other draw commands
                _ => {}
            }
        }

        // Build text areas from buffers
        let scale = self.scale_factor;
        let screen_size = self.screen_size;
        let text_areas: Vec<TextArea> = self
            .entries
            .iter()
            .map(|entry| {
                // Calculate bounds from clip rect or use full screen
                let bounds = if let Some(clip) = &entry.clip_rect {
                    TextBounds {
                        left: (clip.x * scale) as i32,
                        top: (clip.y * scale) as i32,
                        right: ((clip.x + clip.width) * scale) as i32,
                        bottom: ((clip.y + clip.height) * scale) as i32,
                    }
                } else {
                    TextBounds {
                        left: 0,
                        top: 0,
                        right: screen_size.0 as i32,
                        bottom: screen_size.1 as i32,
                    }
                };
                TextArea {
                    buffer: &self.buffers[entry.buffer],
                    left: entry.left,
                    top: entry.top,
                    scale: entry.scale,
                    bounds,
                    default_color: entry.color,
                    custom_glyphs: &[],
                }
            })
            .collect();

        // Prepare the renderer
        self.renderer
            .prepare(
                device,
                queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                text_areas,
                &mut self.swash_cache,
            )
            .expect("Failed to prepare text renderer");
    }

    /// Renders prepared text.
    pub fn render<'a>(&'a self, pass: &mut RenderPass<'a>) -> Result<(), glyphon::RenderError> {
        self.renderer.render(&self.atlas, &self.viewport, pass)
    }

    /// Trims the atlas cache.
    pub fn trim(&mut self) {
        self.atlas.trim();
    }
}
