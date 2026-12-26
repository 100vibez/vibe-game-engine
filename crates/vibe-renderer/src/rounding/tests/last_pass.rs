//! The pictures of a frame in which a pass after tone mapping takes the picture to the
//! display (REQ-RND-108, criterion 8; REQ-RND-101): fast smoothing, or the copy after a
//! feature of the game.

use super::pictures::{dark_wall, stripes, LEFT_AT_MOST, NOISES};
use super::*;
use crate::film::{FilmOfPass, Grain};
use crate::fxaa::FxaaSettings;
use crate::pass::AAPass;
use crate::pipeline_config::AntiAliasingMode;
use crate::SceneFilm;

/// How a picture comes to the display.
#[derive(Clone, Copy)]
struct Way {
    /// The format of the picture between tone mapping and the last pass, and whether that pass
    /// smooths edges. Without it tone mapping is the last pass.
    after: Option<(TextureFormat, AntiAliasingMode)>,
    /// The noise of the pass that writes the display.
    noise: Dithering,
    /// The noise of tone mapping where the picture between the passes is rounded too.
    before: Dithering,
    /// The strength of the film grain.
    grain: f32,
    curve: Tonemapping,
}

/// Tone mapping as the last pass.
fn alone(noise: Dithering, grain: f32) -> Way {
    Way {
        after: None,
        noise,
        before: Dithering::Off,
        grain,
        curve: Tonemapping::None,
    }
}

/// Tone mapping, then a pass that reads the picture as floats: the frame of the engine.
fn then(smoothing: AntiAliasingMode, noise: Dithering, grain: f32) -> Way {
    Way {
        after: Some((HDR, smoothing)),
        ..alone(noise, grain)
    }
}

struct Stage {
    device: wgpu::Device,
    queue: wgpu::Queue,
    size: [u32; 2],
    resources: PassResources,
    frame: u64,
}

impl Stage {
    fn run(&self, pass: &dyn Node, format: TextureFormat) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut bind_groups = KeptBindGroups::new(&self.device);
        let mut context = NodeContext {
            device: &self.device,
            queue: &self.queue,
            encoder: &mut encoder,
            bind_groups: &mut bind_groups,
            frame_index: self.frame,
            delta_time: 0.0,
            surface_format: format,
        };
        pass.run(&mut context, &self.resources)
            .expect("the pass runs");
        self.queue.submit([encoder.finish()]);
    }

    fn texture(&self, format: TextureFormat) -> Arc<wgpu::TextureView> {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING;
        texture(&self.device, self.size, format, usage)
    }
}

impl Stage {
    /// A stage whose picture before tone mapping is `light`, with the film of `way`, in the
    /// frame with the number `frame`. Nothing without a GPU.
    fn of(light: &Light, way: Way, frame: u64) -> Option<Self> {
        let context = test_context()?;
        let (device, queue) = (context.device, context.queue);
        let size = [light.width, light.height()];
        let read_and_filled = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let hdr = texture(&device, size, HDR, read_and_filled);
        queue.upload_texture(
            hdr.texture().as_image_copy(),
            bytemuck::cast_slice(&light.pixels),
            rows(light.width, 8),
            hdr.texture().size(),
        );
        let film = SceneFilm {
            grain: way.grain,
            ..SceneFilm::default()
        };
        let targets = TargetViews {
            hdr: Some(hdr),
            ..Default::default()
        };
        let resources = PassResources {
            targets,
            frame_index: frame,
            film: Some(film.frame(0.0)),
            ..Default::default()
        };
        Some(Self {
            device,
            queue,
            size,
            resources,
            frame,
        })
    }

    /// The tone mapping pass of `way`, which draws into `format` with `film`.
    fn tone(&self, way: Way, format: TextureFormat, film: FilmOfPass) -> TonemapPass {
        let [width, height] = self.size;
        let mut tone =
            TonemapPass::with_film(&self.device, &self.queue, format, film).sized(width, height);
        let last = way.after.is_none();
        if format == HDR && !last {
            tone = tone.before_a_last_pass();
        }
        tone.set_mode(way.curve);
        tone.set_dithering(if last { way.noise } else { way.before });
        tone
    }
}

/// What a target of `format` holds for `light` in the frame with the number `frame`, when the
/// picture comes to it this `way`: its bytes, or nothing without a GPU.
fn shown(light: &Light, format: TextureFormat, way: Way, frame: u64) -> Option<Vec<u8>> {
    let mut stage = Stage::of(light, way, frame)?;
    let grain = FilmOfPass {
        grain: (way.grain > 0.0).then(Grain::default),
        vignette: false,
    };
    let target = stage.texture(format);
    let Some((between, smoothing)) = way.after else {
        let tone = stage.tone(way, format, grain);
        stage.resources.targets.surface = Some(target.clone());
        stage.run(&tone, format);
        return Some(read(&stage.device, &stage.queue, &target));
    };
    let tone = stage.tone(way, between, FilmOfPass::default());
    let picture = stage.texture(between);
    stage.resources.targets.surface = Some(picture.clone());
    stage.run(&tone, between);
    let fast = (smoothing, FxaaSettings::default());
    let [width, height] = stage.size;
    let mut last = AAPass::with_film(&stage.device, (width, height), format, fast, grain);
    last.set_dithering(way.noise);
    stage.resources.targets.ldr_output = Some(picture);
    stage.resources.targets.surface = Some(target.clone());
    stage.run(&last, format);
    Some(read(&stage.device, &stage.queue, &target))
}

/// What the picture with `grain` holds before any rounding, in steps of 8 bits: tone mapping
/// writes it into floats, which are not rounded.
fn wanted_with_grain(light: &Light, grain: f32) -> Vec<[f32; 3]> {
    let bytes = shown(light, HDR, alone(Dithering::Off, grain), 0).expect("there is a GPU");
    let halves: &[[u16; 4]] = bytemuck::cast_slice(&bytes);
    let steps = |pixel: &[u16; 4]| [0, 1, 2].map(|colour| from_half(pixel[colour]) * 255.0);
    halves.iter().map(steps).collect()
}

/// How many pixels differ, and the most that a colour differs by, in steps.
fn difference(one: &[u8], other: &[u8]) -> (usize, u8) {
    let (one, other) = (one.as_chunks::<4>().0, other.as_chunks::<4>().0);
    let pairs = one.iter().zip(other).filter(|(one, other)| one != other);
    let most = |(one, other): (&[u8; 4], &[u8; 4])| {
        let apart = (0..3).map(|colour| one[colour].abs_diff(other[colour]));
        apart.max().expect("three colours")
    };
    (pairs.clone().count(), pairs.map(most).max().unwrap_or(0))
}

const SMOOTHINGS: [AntiAliasingMode; 2] = [AntiAliasingMode::FXAA, AntiAliasingMode::Off];

// REQ-RND-108, criterion 8: the picture is rounded once, by the pass that writes the display,
// with the noise before. Floats of 16 bits hold the light between the two passes to a few
// hundredths of a step, so a picture without edges is the one that tone mapping alone writes
// but for a pixel here and there.
#[test]
fn req_rnd_108_a_pass_after_tone_mapping_rounds_the_picture_once_with_the_noise() {
    let wall = dark_wall(255.0);
    let wanted = wall.wanted(255.0);
    let left = |bytes: &[u8]| left_of_rounding(&steps_of_bytes(bytes), &wanted, 512);
    for noise in NOISES {
        let Some(plain) = shown(&wall, SRGB, alone(noise, 0.0), 7) else {
            return;
        };
        for smoothing in SMOOTHINGS {
            let after = shown(&wall, SRGB, then(smoothing, noise, 0.0), 7).expect("a GPU");
            let with = left(&after);
            assert!(with < LEFT_AT_MOST, "{noise:?} {smoothing:?}: {with}");
            let (pixels, most) = difference(&plain, &after);
            println!("{noise:?} {smoothing:?}: left {with}, {pixels} pixels differ by {most}");
            assert!(pixels * 100 <= 512 * 64 && most <= 1, "{pixels} by {most}");
        }
    }
    // Over the whole range, from black to white: floats of 16 bits are coarsest near white.
    let greys = stripes();
    let plain = shown(&greys, SRGB, alone(Dithering::Still, 0.0), 0).expect("a GPU");
    let after = then(AntiAliasingMode::Off, Dithering::Still, 0.0);
    let after = shown(&greys, SRGB, after, 0).expect("a GPU");
    let (pixels, most) = difference(&plain, &after);
    println!(
        "black to white: {pixels} of {} pixels differ by {most}",
        plain.len() / 4
    );
    assert!(
        pixels * 100 <= plain.len() / 4 && most <= 1,
        "{pixels} by {most}"
    );

    // Without the noise the pass rounds to the nearest step, as tone mapping does.
    let plain = shown(&wall, SRGB, alone(Dithering::Off, 0.0), 0).expect("a GPU");
    let after = then(AntiAliasingMode::FXAA, Dithering::Off, 0.0);
    let after = shown(&wall, SRGB, after, 0).expect("a GPU");
    let (pixels, most) = difference(&plain, &after);
    assert!(pixels * 100 <= 512 * 64 && most <= 1, "{pixels} by {most}");
    assert!(left(&after) > 0.15, "bands: {}", left(&after));
}

// REQ-RND-108, criterion 8: a tone curve writes values that floats of 16 bits do not hold
// exactly. Two of their values are 0.08 of a step apart just above half of white, 0.055 at
// white and less than 0.01 in the dark, and a driver may take either. Where the noise brings
// a colour that close to the middle between two steps, the pixel takes the other step.
#[test]
fn req_rnd_108_floats_between_the_passes_move_few_pixels_and_by_one_step() {
    // Light from black to four times white, slow in the dark.
    let ramp = Light::of(1024, 64, |x, _| [4.0 * (x as f32 / 1024.0).powi(3); 3]);
    for noise in [Dithering::Still, Dithering::Off] {
        let alone = Way {
            curve: Tonemapping::ACES,
            ..alone(noise, 0.0)
        };
        let Some(plain) = shown(&ramp, SRGB, alone, 0) else {
            return;
        };
        let after = Way {
            after: Some((HDR, AntiAliasingMode::Off)),
            ..alone
        };
        let after = shown(&ramp, SRGB, after, 0).expect("a GPU");
        let (pixels, most) = difference(&plain, &after);
        // The part of the picture with the most of them: 64 columns.
        let column = |at: usize| at / 4 % 1024 / 64;
        let mut parts = [0_usize; 16];
        for at in (0..plain.len()).step_by(4) {
            parts[column(at)] += usize::from(plain[at..at + 3] != after[at..at + 3]);
        }
        let worst = parts.iter().max().expect("16 parts");
        println!("{noise:?}: {pixels} of 65536 pixels differ by {most}, {worst} of 4096 at most");
        assert!(most <= 1, "{noise:?}: by {most}");
        // Without the noise whole columns of this picture are at the edge of a band.
        let allowed = if noise == Dithering::Off {
            4096
        } else {
            4096 / 10
        };
        assert!(*worst <= allowed, "{noise:?}: {worst} of 4096");
    }
    // A colour that fills a part of the picture moves as a whole, by what the floats are off.
    let greys = Light::of(1024, 64, |x, _| [0.02 + 0.2 * (x / 64) as f32; 3]);
    let alone = Way {
        curve: Tonemapping::ACES,
        ..alone(Dithering::Still, 0.0)
    };
    let after = Way {
        after: Some((HDR, AntiAliasingMode::Off)),
        ..alone
    };
    let [plain, after] = [alone, after].map(|way| shown(&greys, SRGB, way, 0).expect("a GPU"));
    let mean = |bytes: &[u8], part: usize| {
        let pixels = bytes.as_chunks::<4>().0.iter().enumerate();
        let of_part = pixels.filter(|(at, _)| at % 1024 / 64 == part);
        of_part.map(|(_, pixel)| f32::from(pixel[1])).sum::<f32>() / 4096.0
    };
    let moved = (0..16).map(|part| (mean(&after, part) - mean(&plain, part)).abs());
    let most = moved.fold(0.0, f32::max);
    println!("the mean of a colour moves by {most} of a step at most");
    assert!(most <= 0.1, "{most}");
}

// REQ-RND-108, criterion 4, for a frame with a pass after tone mapping.
#[test]
fn req_rnd_108_both_kinds_of_target_hold_the_same_after_a_last_pass() {
    let wall = dark_wall(255.0);
    for (smoothing, grain) in [(AntiAliasingMode::FXAA, 0.0), (AntiAliasingMode::Off, 0.25)] {
        let way = then(smoothing, Dithering::Still, grain);
        let Some(encoding) = shown(&wall, SRGB, way, 3) else {
            return;
        };
        let plain = shown(&wall, PLAIN, way, 3).expect("a GPU");
        let (pixels, most) = difference(&encoding, &plain);
        assert!(pixels * 1000 <= 512 * 64 && most <= 1, "{pixels} by {most}");
    }
}

// REQ-RND-101, criterion 10: the grain is added before the one rounding, with fast smoothing
// too.
#[test]
fn req_rnd_101_the_grain_is_added_before_the_rounding_with_fast_smoothing_too() {
    let (wall, grain) = (dark_wall(255.0), 0.25);
    let Some(plain) = shown(&wall, SRGB, alone(Dithering::Still, grain), 0) else {
        return;
    };
    let wanted = wanted_with_grain(&wall, grain);
    let left = |bytes: &[u8]| left_of_rounding(&steps_of_bytes(bytes), &wanted, 512);
    for smoothing in SMOOTHINGS {
        let once = then(smoothing, Dithering::Still, grain);
        let once = shown(&wall, SRGB, once, 0).expect("a GPU");
        let (pixels, most) = difference(&plain, &once);
        assert!(left(&once) <= left(&plain) + 0.002, "{}", left(&once));
        assert!(pixels * 100 <= 512 * 64 && most <= 1, "{pixels} by {most}");
    }
    // Without the grain the wall leaves less: the pass did add it.
    let bare = shown(&wall, SRGB, alone(Dithering::Still, 0.0), 0).expect("a GPU");
    assert_ne!(bare, plain);
}

/// The numbers of the decision record: what is left of the rounding of a wall with grain, for
/// the frame as it is and for the two forms that were not taken.
#[test]
#[ignore = "prints the measures of ADR-0188; they differ from driver to driver"]
fn left_of_the_rounding_with_grain_in_three_ways() {
    let (wall, grain) = (dark_wall(255.0), 0.25);
    let fast = AntiAliasingMode::FXAA;
    let Some(once) = shown(&wall, SRGB, then(fast, Dithering::Still, grain), 0) else {
        return;
    };
    let wanted = wanted_with_grain(&wall, grain);
    let left = |bytes: &[u8]| left_of_rounding(&steps_of_bytes(bytes), &wanted, 512);
    // The picture between the passes as 8 bits, rounded there with the noise: what the frame
    // did before, with no noise in the last pass, and the same with noise there too.
    let rounded_before = |noise: Dithering| Way {
        after: Some((SRGB, fast)),
        before: Dithering::Still,
        ..alone(noise, grain)
    };
    let [before, twice] = [Dithering::Off, Dithering::Still]
        .map(|noise| left(&shown(&wall, SRGB, rounded_before(noise), 0).expect("a GPU")));
    println!(
        "one rounding, after the grain: {}; rounded before the grain: {before}; the same with a second noise: {twice}",
        left(&once)
    );
}
