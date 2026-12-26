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
use crate::pass::KeptBindGroups;
use crate::shader;
use crate::timing::TimedEncoder;

/// The change that the shown light has room for after the measured light arrived, in a picture
/// whose values go from 0 to 1: twice the brightness of white, and more.
const LONGEST_WAY: f32 = 1.5;
/// The same after the last measurement: what the rounds after that still change.
const LAST_WAY: f32 = 0.05;

/// How the probes were laid out when they were shown last, and how long they still change.
#[derive(Default)]
pub(super) struct Shown {
    grid: Option<(f32, [i32; 3])>,
    volumes_changed: bool,
    left: f32,
}

impl Shown {
    /// The probes of the volumes are others from now on.
    pub fn volumes_changed(&mut self) {
        self.volumes_changed = true;
    }

    /// Goes on by a frame. `changes` is whether the light it goes to can still change much, as
    /// opposed to what each measurement adds. Returns whether the shown light still changes in it, and the first
    /// probe that stands for another place than before, whose light is not gone on from.
    pub fn next_frame(
        &mut self,
        frame: &ProbeGridUniform,
        changes: bool,
        steps: Option<Steps>,
    ) -> (bool, Option<u32>) {
        let grid = Some((frame.spacing, frame.count));
        let other_grid = std::mem::replace(&mut self.grid, grid) != grid;
        let other_volumes = std::mem::take(&mut self.volumes_changed);
        let forgotten = match (other_grid, other_volumes) {
            (true, _) => Some(0),
            (false, true) => Some(MAX_PROBES),
            (false, false) => None,
        };
        self.left = if changes || forgotten.is_some() {
            LONGEST_WAY
        } else {
            let left = self.left - steps.map_or(LONGEST_WAY, |steps| steps.light);
            let measures = frame.update_count > 0;
            left.max(if measures { LAST_WAY } else { 0.0 })
        };
        (self.left > 0.0, forgotten)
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

    /// Mixes the probes of the grid and of the volumes of `frame`.
    pub fn mix(
        &self,
        groups: &mut KeptBindGroups,
        encoder: &mut wgpu::CommandEncoder,
        resources: &ProbeResources,
        frame: &ProbeGridUniform,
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
            ]),
        });
        let probes = frame.count.iter().product::<i32>().unsigned_abs() + frame.volume_probes;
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

    use super::{ProbeGridUniform, Shown, Steps, MAX_PROBES};

    const STEPS: Option<Steps> = Some(Steps {
        light: 0.125,
        share: 0.1,
    });

    #[test]
    fn the_shown_light_goes_on_after_the_last_measurement_and_then_rests() {
        let frame: ProbeGridUniform = Zeroable::zeroed();
        let mut shown = Shown::default();
        assert_eq!(shown.next_frame(&frame, true, STEPS), (true, Some(0)));
        for _ in 1..12 {
            assert_eq!(shown.next_frame(&frame, false, STEPS), (true, None));
        }
        assert!(!shown.settled());
        assert_eq!(shown.next_frame(&frame, false, STEPS), (false, None));
        assert!(shown.settled());
        // While probes are measured, it follows them.
        let mut measuring = frame;
        measuring.update_count = 1;
        for _ in 0..20 {
            assert_eq!(shown.next_frame(&measuring, false, STEPS), (true, None));
        }
        assert_eq!(shown.next_frame(&frame, false, STEPS), (false, None));
        // Light that changes at once has arrived in the next frame.
        assert_eq!(shown.next_frame(&frame, true, None), (true, None));
        assert_eq!(shown.next_frame(&frame, false, None), (false, None));
    }

    #[test]
    fn light_is_not_gone_on_from_at_probes_that_stand_for_other_places() {
        let mut frame: ProbeGridUniform = Zeroable::zeroed();
        let mut shown = Shown::default();
        shown.next_frame(&frame, true, STEPS);
        shown.volumes_changed();
        assert_eq!(
            shown.next_frame(&frame, false, STEPS),
            (true, Some(MAX_PROBES))
        );
        frame.spacing = 2.0;
        assert_eq!(shown.next_frame(&frame, false, STEPS), (true, Some(0)));
        // Cells keep their places while the grid follows the view.
        frame.first_cell = [1, 0, 0];
        assert_eq!(shown.next_frame(&frame, false, STEPS), (true, None));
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
