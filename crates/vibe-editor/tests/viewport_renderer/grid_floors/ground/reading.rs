//! How exactly the graphics card reads a colour that is stored encoded (sRGB) in 8 bits, as
//! the renderer stores the colours of surfaces before it lights them (issue #1342).
use crate::support::viewport::gpu;

const SHADER: &str = "
@group(0) @binding(0) var stored: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(stored, vec2<i32>(at.xy), 0);
}";

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    use wgpu::TextureUsages as Usage;
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the 256 stored values"),
        size: wgpu::Extent3d {
            width: 256,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: Usage::TEXTURE_BINDING
            | Usage::COPY_DST
            | Usage::RENDER_ATTACHMENT
            | Usage::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("read stored colours"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("read stored colours"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            targets: &[Some(wgpu::TextureFormat::Rgba32Float.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn row(bytes: u32) -> wgpu::TexelCopyBufferLayout {
    wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(bytes),
        rows_per_image: Some(1),
    }
}

/// Draws what the shader reads from `stored` into `light`.
fn draw(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, textures: [&wgpu::Texture; 2]) {
    let [stored, light] = textures.map(|texture| texture.create_view(&Default::default()));
    let pipeline = pipeline(device);
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&stored),
        }],
    });
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &light,
            depth_slice: None,
            resolve_target: None,
            ops: Default::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &bind, &[]);
    pass.draw(0..3, 0..1);
}

/// What a shader gets for each of the 256 stored values, as linear light.
fn read() -> Vec<f32> {
    let handles = gpu();
    let (device, queue) = (&handles.2, &handles.3);
    let stored = texture(device, wgpu::TextureFormat::Rgba8UnormSrgb);
    let bytes: Vec<u8> = (0..=255)
        .flat_map(|value| [value, value, value, 255])
        .collect();
    queue.write_texture(stored.as_image_copy(), &bytes, row(1024), stored.size());
    let light = texture(device, wgpu::TextureFormat::Rgba32Float);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * 16,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    draw(device, &mut encoder, [&stored, &light]);
    let to = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout: row(256 * 16),
    };
    encoder.copy_texture_to_buffer(light.as_image_copy(), to, light.size());
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("readback");
    let data = buffer.slice(..).get_mapped_range().expect("mapped");
    let pixels = data.as_chunks::<16>().0.iter();
    pixels
        .map(|pixel| f32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]))
        .collect()
}

/// The largest step between two neighbouring stored values as the card reads them, as a
/// share of the exact step, among the values that a floor of the albedo 0.3 and its pattern
/// use (140 to 158 of 255). 1 on a card that reads exactly.
pub fn largest_step() -> f32 {
    let exact = |value: usize| ((value as f64 / 255.0 + 0.055) / 1.055).powf(2.4);
    let read = read();
    let steps = (140..158)
        .map(|value| f64::from(read[value + 1] - read[value]) / (exact(value + 1) - exact(value)));
    steps.fold(0.0, f64::max) as f32
}
