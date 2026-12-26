//! The probes as surfaces read them: one set, whose light changes evenly (ADR-0184).
//!
//! While the picture passes from older probes (ADR-0140), the copy and the probes being
//! measured are mixed once for each probe, by the weight of the frame. The shown light goes
//! towards that by a small step in each frame, and surfaces read it alone. Each place then reads
//! eight probes, as at rest, and not sixteen (issue #1324). The depths are not mixed: `probe_mix.wgsl` says why.

use wgpu::{BindGroupLayout, ComputePipeline, Device};

use super::super::grid::{ProbeGridUniform, MAX_PROBES};
use super::super::Steps;
use super::bindings::{compute_with, entries};
use super::resources::ProbeResources;
use super::{Picture, LARGEST_LIGHT};
use crate::pass::KeptBindGroups;
use crate::shader;
use crate::timing::TimedEncoder;

/// The least change that the shown light has room for after the measured light arrived, in a
/// picture whose values go from 0 to 1.
const SHORTEST_WAY: f32 = 1.5;
/// The light around which contrast changes nothing, as in the shader.
const MIDDLE_GREY: f32 = 0.18;
/// The same after the last measurement: what the rounds after that still change.
const LAST_WAY: f32 = 0.05;

/// The way of the brightest light that a probe can hold, to dark or back, in steps of size 1:
/// above half of white the steps grow with the light (`room_for_step`), so that each takes the
/// same part of it.
fn longest_way(picture: &Picture) -> f32 {
    let brightest = LARGEST_LIGHT * picture.exposure * picture.after * picture.brightest;
    let from_grey = (brightest / MIDDLE_GREY).max(f32::MIN_POSITIVE).ln() * picture.contrast;
    let seen = (MIDDLE_GREY.ln() + from_grey) / 2.2;
    let way = 0.5 + 0.5 * (seen + 2.0_f32.ln()).max(0.0);
    // A little more, for what the numbers round.
    (1.02 * way).max(SHORTEST_WAY)
}

/// How the probes were laid out when they were shown last, and how long they still change.
#[derive(Default)]
pub(super) struct Shown {
    grid: Option<(f32, [i32; 3])>,
    volumes_changed: bool,
    left: f32,
    /// Whether the last pass moved the light by steps, and may not have brought it all the way.
    stepped: bool,
}

impl Shown {
    /// The probes of the volumes are others from now on.
    pub fn volumes_changed(&mut self) {
        self.volumes_changed = true;
    }

    /// Goes on by a frame. `changes` is whether the light it goes to can still change much, as
    /// opposed to what each measurement adds, `picture` how the picture shows it, and `arrived`
    /// whether nothing was on its way any more. Returns whether the shown light still changes in
    /// the frame, and the first probe that stands for another place than before, whose light is
    /// not gone on from.
    pub fn next_frame(
        &mut self,
        frame: &ProbeGridUniform,
        (changes, arrived): (bool, bool),
        (steps, picture): (Option<Steps>, &Picture),
    ) -> (bool, Option<u32>) {
        let grid = Some((frame.spacing, frame.count));
        let other_grid = std::mem::replace(&mut self.grid, grid) != grid;
        let other_volumes = std::mem::take(&mut self.volumes_changed);
        let forgotten = match (other_grid, other_volumes) {
            (true, _) => Some(0),
            (false, true) => Some(MAX_PROBES),
            (false, false) => None,
        };
        // Steps end on the way when the light may change at once from now on.
        let rest = self.stepped && self.left > 0.0 && steps.is_none();
        self.left = if changes || forgotten.is_some() {
            longest_way(picture)
        } else {
            let left = steps.map_or(0.0, |steps| self.left - steps.light);
            let least = match (frame.update_count > 0, arrived) {
                (true, _) => LAST_WAY,
                (false, true) => return self.arrive(),
                (false, false) => 0.0,
            };
            left.max(least)
        };
        let goes_on = self.left > 0.0 || rest;
        self.stepped = goes_on && steps.is_some();
        (goes_on, forgotten)
    }

    /// Nothing is on its way: no pass is needed any more.
    fn arrive(&mut self) -> (bool, Option<u32>) {
        (self.left, self.stepped) = (0.0, false);
        (false, None)
    }

    /// Whether the shown light is what was measured.
    pub fn settled(&self) -> bool {
        self.left <= 0.0
    }
}

/// The passes that mix the light and the states of the two sets.
pub(super) struct MixedProbes {
    layout: BindGroupLayout,
    start: ComputePipeline,
    light: ComputePipeline,
    states: ComputePipeline,
}

impl MixedProbes {
    pub fn new(device: &Device) -> Self {
        let layout = layout(device);
        let module = shader::create_shader_module(device, &source(), "Mixed Probes");
        let pipeline = |entry| compute_with(device, &module, entry, Some(&layout));
        let (light, states) = (pipeline("mix_light"), pipeline("mix_states"));
        let start = pipeline("start_light");
        Self {
            layout,
            start,
            light,
            states,
        }
    }

    /// Mixes all `probes`: those of the grid, of the volumes and at surfaces.
    pub fn mix(
        &self,
        groups: &mut KeptBindGroups,
        encoder: &mut wgpu::CommandEncoder,
        resources: &ProbeResources,
        (probes, automatic, on_its_way): (u32, &wgpu::Buffer, &wgpu::Buffer),
    ) {
        let picture = |view| wgpu::BindingResource::TextureView(view);
        let group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Mixed Probes"),
            layout: &self.layout,
            entries: &entries([
                resources.grid.as_entire_binding(),
                resources.states.as_entire_binding(),
                picture(&resources.both_light),
                picture(&resources.mixed_light),
                resources.volumes.as_entire_binding(),
                resources.shown.as_entire_binding(),
                picture(&resources.depth),
                automatic.as_entire_binding(),
                on_its_way.as_entire_binding(),
            ]),
        });
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Mixed Probes"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&self.start);
        pass.dispatch_workgroups(probes, 1, 1);
        pass.set_pipeline(&self.light);
        pass.dispatch_workgroups(probes, 1, 1);
        pass.set_pipeline(&self.states);
        pass.dispatch_workgroups(probes.div_ceil(64), 1, 1);
    }
}

fn source() -> String {
    [
        shader_file!("probe_mix.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("probe_volume_list.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

fn layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let sets = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let picture = wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: wgpu::TextureFormat::Rgba16Float,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    let types = [
        buffer(wgpu::BufferBindingType::Uniform),
        buffer(wgpu::BufferBindingType::Storage { read_only: false }),
        sets,
        picture,
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
        buffer(wgpu::BufferBindingType::Storage { read_only: false }),
        sets,
        buffer(wgpu::BufferBindingType::Uniform),
        buffer(wgpu::BufferBindingType::Storage { read_only: false }),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Mixed Probes"),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use bytemuck::Zeroable;
    use wgpu::naga;

    use super::{longest_way, Picture, ProbeGridUniform, Shown, Steps, MAX_PROBES};

    /// A picture so dark that nothing is brighter than white in it.
    const DARK: Picture = Picture {
        exposure: 1e-9,
        ..Picture::PLAIN
    };
    const STEPS: (Option<Steps>, &Picture) = (
        Some(Steps {
            light: 0.125,
            share: 0.1,
        }),
        &DARK,
    );

    /// The frames that the shader needs from a light to another, seen as `from` and `to`.
    fn frames(mut from: f32, to: f32, step: f32) -> u32 {
        let mut frames = 1;
        while (to - from).abs() / (2.0 * from).max(1.0) > step {
            from += (to - from).signum() * step * (2.0 * from).max(1.0);
            frames += 1;
        }
        frames
    }

    /// Whether the longest way has room for the way from `seen` to black and back.
    fn is_enough(picture: &Picture, seen: f32, step: f32) -> bool {
        let ways = [frames(seen, 0.0, step), frames(0.0, seen, step)];
        ways[0].max(ways[1]) <= (longest_way(picture) / step) as u32
    }

    // The pass must not stop while light is on its way: it would stay in the picture for good.
    #[test]
    fn the_longest_way_is_enough_for_the_brightest_light() {
        let after = [(1.0, 1.0, 1.0), (2.0, 16.0, 1.0), (1.0, 1.0, 4.0)];
        for (after, brightest, contrast) in after {
            for exposure in [1e-9, 2e-5, 0.1, 1.0] {
                let picture = Picture {
                    exposure,
                    after,
                    brightest,
                    contrast,
                };
                let light = 65504.0 * 16.0 * exposure * after * brightest;
                let seen = (0.18 * (light / 0.18_f32).powf(contrast)).powf(1.0 / 2.2);
                let enough = [0.004, 0.001].map(|step| is_enough(&picture, seen, step));
                assert_eq!(enough, [true; 2], "{picture:?}");
            }
        }
    }

    #[test]
    fn the_shown_light_goes_on_after_the_last_measurement_and_then_rests() {
        let frame: ProbeGridUniform = Zeroable::zeroed();
        let mut shown = Shown::default();
        assert_eq!(
            shown.next_frame(&frame, (true, false), STEPS),
            (true, Some(0))
        );
        for _ in 1..12 {
            assert_eq!(
                shown.next_frame(&frame, (false, false), STEPS),
                (true, None)
            );
        }
        assert!(!shown.settled());
        assert_eq!(
            shown.next_frame(&frame, (false, false), STEPS),
            (false, None)
        );
        assert!(shown.settled());
        // While probes are measured, it follows them.
        let mut measuring = frame;
        measuring.update_count = 1;
        for _ in 0..20 {
            assert_eq!(
                shown.next_frame(&measuring, (false, false), STEPS),
                (true, None)
            );
        }
        assert_eq!(
            shown.next_frame(&frame, (false, false), STEPS),
            (false, None)
        );
        // Light that changes at once has arrived in the next frame.
        assert_eq!(
            shown.next_frame(&frame, (true, false), (None, &DARK)),
            (true, None)
        );
        assert_eq!(
            shown.next_frame(&frame, (false, false), (None, &DARK)),
            (false, None)
        );
    }

    #[test]
    fn the_shown_light_rests_as_soon_as_the_pass_says_that_it_arrived() {
        let frame: ProbeGridUniform = Zeroable::zeroed();
        let mut measuring = frame;
        measuring.update_count = 1;
        let mut shown = Shown::default();
        shown.next_frame(&measuring, (true, false), STEPS);
        assert_eq!(
            shown.next_frame(&frame, (false, false), STEPS),
            (true, None)
        );
        // What was said before the light or the probes changed does not count.
        assert_eq!(
            shown.next_frame(&measuring, (true, true), STEPS),
            (true, None)
        );
        assert_eq!(
            shown.next_frame(&measuring, (false, true), STEPS),
            (true, None)
        );
        assert_eq!(
            shown.next_frame(&frame, (false, true), STEPS),
            (false, None)
        );
        assert!(shown.settled());
    }

    // As when the largest step is set to 0 while a lamp goes dark.
    #[test]
    fn light_that_is_on_its_way_arrives_when_steps_end() {
        let frame: ProbeGridUniform = Zeroable::zeroed();
        let mut shown = Shown::default();
        shown.next_frame(&frame, (true, false), STEPS);
        let at_once = (None, &DARK);
        assert_eq!(
            shown.next_frame(&frame, (false, false), at_once),
            (true, None)
        );
        assert_eq!(
            shown.next_frame(&frame, (false, false), at_once),
            (false, None)
        );
    }

    #[test]
    fn light_is_not_gone_on_from_at_probes_that_stand_for_other_places() {
        let mut frame: ProbeGridUniform = Zeroable::zeroed();
        let mut shown = Shown::default();
        shown.next_frame(&frame, (true, false), STEPS);
        shown.volumes_changed();
        assert_eq!(
            shown.next_frame(&frame, (false, false), STEPS),
            (true, Some(MAX_PROBES))
        );
        frame.spacing = 2.0;
        assert_eq!(
            shown.next_frame(&frame, (false, false), STEPS),
            (true, Some(0))
        );
        // Cells keep their places while the grid follows the view.
        frame.first_cell = [1, 0, 0];
        assert_eq!(
            shown.next_frame(&frame, (false, false), STEPS),
            (true, None)
        );
    }

    #[test]
    fn the_shader_is_valid() {
        let module = naga::front::wgsl::parse_str(&super::source()).expect("parses");
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .expect("valid");
    }
}
