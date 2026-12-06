use iced::advanced::mouse;
use iced::widget::shader::{self, Pipeline, Primitive, Shader, Viewport};
use iced::{Color, Element, Length, Rectangle};
use std::borrow::Cow;

/// A dark "Liquid Glass" material film drawn on top of a real, compositor-side
/// backdrop blur (`ext-background-effect-v1`).
///
/// The compositor owns the blurred desktop behind the layer surface; this
/// shader owns the glass itself: a dark vertical body, a specular top band,
/// an inner rim with a subtle chromatic fringe, a soft inner shade and frosted
/// grain. It is deliberately translucent so the blurred backdrop stays visible.
#[derive(Debug, Clone, Copy)]
pub struct LiquidGlassStyle {
    /// Per-corner radii, `[top_left, top_right, bottom_right, bottom_left]`.
    pub border_radius: [f32; 4],
    /// Dark glass body color.
    pub tint: Color,
    /// Base film opacity (`0.0..=1.0`): how much the glass darkens the blur.
    pub tint_alpha: f32,
    /// Bright inner-rim strength.
    pub rim_alpha: f32,
    /// Specular band at the top strength.
    pub specular_alpha: f32,
    /// Frosted grain strength.
    pub grain: f32,
}

impl Default for LiquidGlassStyle {
    fn default() -> Self {
        Self {
            border_radius: [26.0; 4],
            tint: Color::from_rgb8(42, 42, 50),
            tint_alpha: 0.55,
            rim_alpha: 0.10,
            specular_alpha: 0.06,
            grain: 0.008,
        }
    }
}

/// Builds a full-size [`LiquidGlassStyle`] overlay element.
pub fn liquid_glass<Message: 'static>(style: LiquidGlassStyle) -> Element<'static, Message> {
    Shader::new(GlassProgram { style })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

struct GlassProgram {
    style: LiquidGlassStyle,
}

impl<Message> shader::Program<Message> for GlassProgram {
    type State = ();
    type Primitive = GlassPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        GlassPrimitive { style: self.style }
    }
}

#[derive(Debug)]
struct GlassPrimitive {
    style: LiquidGlassStyle,
}

const GLASS_SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    let x = f32((vid & 1u) << 2u) - 1.0;
    let y = f32((vid & 2u) << 1u) - 1.0;
    var out: VsOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

struct GlassUniform {
    rect_size: vec2<f32>,
    _pad0: vec2<f32>,
    radii: vec4<f32>,
    tint: vec3<f32>,
    tint_alpha: f32,
    rim_alpha: f32,
    specular_alpha: f32,
    grain: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> u_glass: GlassUniform;

fn corner_radius(p: vec2<f32>, radii: vec4<f32>) -> f32 {
    let left = p.x < 0.0;
    let top = p.y < 0.0;
    let top_r = select(radii.y, radii.x, left);
    let bottom_r = select(radii.z, radii.w, left);
    return select(bottom_r, top_r, top);
}

fn ign(p: vec2<f32>) -> f32 {
    let magic = vec3<f32>(0.06711056, 0.00583715, 52.9829189);
    return fract(magic.z * fract(dot(p, magic.xy)));
}

@fragment
fn fs_glass(in: VsOut) -> @location(0) vec4<f32> {
    let half_size = max(u_glass.rect_size * 0.5, vec2<f32>(1.0));
    let p = (in.uv - vec2<f32>(0.5)) * u_glass.rect_size;
    let r = min(corner_radius(p, u_glass.radii), min(half_size.x, half_size.y));
    let q = abs(p) - half_size + vec2<f32>(r);
    let sdf = min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
    let mask = 1.0 - smoothstep(-0.75, 0.75, sdf);

    let v = clamp(in.uv.y, 0.0, 1.0);
    // Dark body: a little lighter at the top, deeper at the bottom.
    var col = mix(u_glass.tint * 1.15, u_glass.tint * 0.65, smoothstep(0.0, 1.0, v));

    // Specular band across the upper rim, and a faint bounce at the bottom.
    let spec = smoothstep(0.22, 0.0, v) * u_glass.specular_alpha;
    col = col + vec3<f32>(spec);
    col = col + vec3<f32>(smoothstep(0.92, 1.0, v) * spec * 0.20);

    // Bright inner rim, with a cool/warm chromatic fringe on the sides.
    let rim_d = abs(sdf);
    let rim = smoothstep(1.6, 0.0, rim_d);
    col = col + vec3<f32>(rim * u_glass.rim_alpha);
    let side = clamp(p.x / half_size.x, -1.0, 1.0);
    let fringe = rim * 0.018;
    col = col + vec3<f32>(
        fringe * (0.5 - 0.5 * side),
        fringe * 0.10,
        fringe * (0.5 + 0.5 * side),
    );

    // Soft inner shade just inside the rim gives the glass thickness.
    let inner = smoothstep(8.0, 1.0, rim_d) * rim;
    col = col * (1.0 - inner * 0.18);

    // Frosted grain (visible even over a flat backdrop).
    let grain = ign(in.pos.xy * 1.6180339) - 0.5;
    col = col + vec3<f32>(grain * u_glass.grain);

    // The center stays fairly clear so the compositor blur reads through it;
    // the rim and specular band are denser.
    var alpha = u_glass.tint_alpha + spec * 0.12 + rim * u_glass.rim_alpha * 0.35;
    alpha = clamp(alpha, 0.0, 1.0) * mask;

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}
"#;

struct GlassPipeline {
    target_format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl Pipeline for GlassPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("penguimde.glass.bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(64),
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("penguimde.glass.layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("penguimde.glass.shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(GLASS_SHADER)),
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("penguimde.glass.pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_glass"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("penguimde.glass.uniform"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("penguimde.glass.bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        Self {
            target_format: format,
            pipeline,
            uniform_buf,
            bind_group,
        }
    }
}

impl Primitive for GlassPrimitive {
    type Pipeline = GlassPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        _viewport: &Viewport,
    ) {
        let is_srgb = pipeline.target_format.is_srgb();
        let tint = if is_srgb {
            let lin = self.style.tint.into_linear();
            [lin[0], lin[1], lin[2]]
        } else {
            [self.style.tint.r, self.style.tint.g, self.style.tint.b]
        };
        let bytes = pack(
            [bounds.width.max(1.0), bounds.height.max(1.0)],
            self.style.border_radius,
            tint,
            self.style.tint_alpha.clamp(0.0, 1.0),
            self.style.rim_alpha.clamp(0.0, 1.0),
            self.style.specular_alpha.clamp(0.0, 1.0),
            self.style.grain.clamp(0.0, 0.1),
        );
        queue.write_buffer(&pipeline.uniform_buf, 0, &bytes);
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

#[allow(clippy::too_many_arguments)]
fn pack(
    rect_size: [f32; 2],
    radii: [f32; 4],
    tint: [f32; 3],
    tint_alpha: f32,
    rim_alpha: f32,
    specular_alpha: f32,
    grain: f32,
) -> [u8; 64] {
    let mut out = [0u8; 64];
    out[0..4].copy_from_slice(&rect_size[0].to_ne_bytes());
    out[4..8].copy_from_slice(&rect_size[1].to_ne_bytes());
    out[16..20].copy_from_slice(&radii[0].to_ne_bytes());
    out[20..24].copy_from_slice(&radii[1].to_ne_bytes());
    out[24..28].copy_from_slice(&radii[2].to_ne_bytes());
    out[28..32].copy_from_slice(&radii[3].to_ne_bytes());
    out[32..36].copy_from_slice(&tint[0].to_ne_bytes());
    out[36..40].copy_from_slice(&tint[1].to_ne_bytes());
    out[40..44].copy_from_slice(&tint[2].to_ne_bytes());
    out[44..48].copy_from_slice(&tint_alpha.to_ne_bytes());
    out[48..52].copy_from_slice(&rim_alpha.to_ne_bytes());
    out[52..56].copy_from_slice(&specular_alpha.to_ne_bytes());
    out[56..60].copy_from_slice(&grain.to_ne_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_pack_matches_wgsl_layout() {
        let bytes = pack(
            [600.0, 80.0],
            [26.0, 25.0, 24.0, 23.0],
            [0.1, 0.2, 0.3],
            0.42,
            0.30,
            0.16,
            0.012,
        );
        assert_eq!(std::mem::size_of_val(&bytes), 64);
        assert_eq!(f32::from_ne_bytes(bytes[0..4].try_into().unwrap()), 600.0);
        assert_eq!(f32::from_ne_bytes(bytes[16..20].try_into().unwrap()), 26.0);
        assert_eq!(f32::from_ne_bytes(bytes[28..32].try_into().unwrap()), 23.0);
        assert_eq!(f32::from_ne_bytes(bytes[32..36].try_into().unwrap()), 0.1);
        assert_eq!(f32::from_ne_bytes(bytes[44..48].try_into().unwrap()), 0.42);
        assert_eq!(f32::from_ne_bytes(bytes[52..56].try_into().unwrap()), 0.16);
        assert_eq!(f32::from_ne_bytes(bytes[56..60].try_into().unwrap()), 0.012);
    }
}
