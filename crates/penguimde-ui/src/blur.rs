use iced::advanced::mouse;
use iced::widget::shader::{self, Pipeline, Primitive, Shader, Viewport};
use iced::{Color, Element, Length, Rectangle};
use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropPixelFormat {
    Bgra8,
    Rgba8,
}

/// Immutable CPU-side backdrop frame captured from the desktop before mapping an overlay.
///
/// Cloning is O(1) because pixel storage is reference-counted.
#[derive(Clone)]
pub struct BackdropFrame {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: BackdropPixelFormat,
    pub y_invert: bool,
    pub pixels: Arc<Vec<u8>>,
}

impl fmt::Debug for BackdropFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BackdropFrame")
            .field("id", &self.id)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("stride", &self.stride)
            .field("format", &self.format)
            .field("y_invert", &self.y_invert)
            .field("bytes", &self.pixels.len())
            .finish()
    }
}

/// Visual parameters for [`backdrop_blur`].
#[derive(Debug, Clone, Copy)]
pub struct BackdropBlurConfig {
    /// Interpolation between crisp 1/2-res backdrop (`0.0`) and full Dual-Kawase blur (`1.0`).
    pub blur_progress: f32,
    /// Overall surface opacity (`0.0..=1.0`).
    pub opacity: f32,
    /// Gentle centered zoom factor (`>= 1.0`, e.g., `1.045 -> 1.0`).
    pub scale: f32,
    /// Frosted tint / scrim color.
    pub scrim_color: Color,
    /// Frosted tint / scrim strength (`0.0..=1.0`).
    pub scrim_alpha: f32,
    /// Vibrancy saturation multiplier (`1.0` = neutral, `~1.14` = subtle Apple vibrancy).
    pub saturation: f32,
    /// Optional sub-rectangle of the backdrop to sample, as `[u, v, width, height]`
    /// in normalized `0.0..=1.0` coordinates. `None` uses the whole backdrop.
    ///
    /// This lets a small surface (e.g. the floating dock pill) show the exact
    /// desktop region behind it instead of a squeezed fullscreen image.
    pub crop: Option<[f32; 4]>,
    /// Rounded-rectangle mask radii (in logical pixels) applied to the shader
    /// output, in `[top_left, top_right, bottom_right, bottom_left]` order, so
    /// the blurred glass pill never leaks past its continuous corners.
    pub border_radius: [f32; 4],
    /// Enables macOS 26 "Liquid Glass" material shading: a lifted vertical body
    /// gradient, edge refraction, specular rim and frosted grain. Works even on
    /// a completely flat desktop, where there is little detail to blur.
    pub glass: bool,
}

impl Default for BackdropBlurConfig {
    fn default() -> Self {
        Self {
            blur_progress: 1.0,
            opacity: 1.0,
            scale: 1.0,
            scrim_color: Color::from_rgb8(10, 10, 12),
            scrim_alpha: 0.48,
            saturation: 1.14,
            crop: None,
            border_radius: [0.0; 4],
            glass: false,
        }
    }
}

/// Native `iced_wgpu` backdrop-blur effect.
///
/// Iced 0.14 does **not** ship an `iced_wgpu::blur::BackdropBlur` type; its
/// supported native extension point for this is a custom
/// [`shader::Program`]/[`shader::Primitive`] running on the wgpu renderer.
/// This builder is the ergonomic front-end for that path:
///
/// ```ignore
/// let blur = BackdropBlur::new(frame)
///     .blur_strength(0.82)
///     .border_radius(26.0)
///     .saturation(1.25)
///     .tint(Color::from_rgb8(12, 12, 16), 0.20)
///     .crop([0.40, 0.92, 0.20, 0.07])
///     .glass(true)
///     .view();
/// ```
#[derive(Debug, Clone)]
pub struct BackdropBlur {
    frame: BackdropFrame,
    blur_strength: f32,
    opacity: f32,
    scale: f32,
    tint: Color,
    tint_alpha: f32,
    saturation: f32,
    crop: Option<[f32; 4]>,
    border_radius: [f32; 4],
    glass: bool,
}

impl BackdropBlur {
    /// Starts a blur over `frame` at full strength with no tint.
    pub fn new(frame: BackdropFrame) -> Self {
        Self {
            frame,
            blur_strength: 1.0,
            opacity: 1.0,
            scale: 1.0,
            tint: Color::BLACK,
            tint_alpha: 0.0,
            saturation: 1.14,
            crop: None,
            border_radius: [0.0; 4],
            glass: false,
        }
    }

    /// Blur strength, `0.0` (crisp half-res backdrop) to `1.0` (full
    /// Dual-Kawase frost).
    #[must_use]
    pub fn blur_strength(mut self, strength: f32) -> Self {
        self.blur_strength = strength.clamp(0.0, 1.0);
        self
    }

    /// Surface opacity, `0.0..=1.0`.
    #[must_use]
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.0, 1.0);
        self
    }

    /// Gentle centered zoom factor (`>= 1.0`).
    #[must_use]
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.clamp(1.0, 2.0);
        self
    }

    /// Frosted tint / scrim color and strength.
    #[must_use]
    pub fn tint(mut self, color: Color, alpha: f32) -> Self {
        self.tint = color;
        self.tint_alpha = alpha.clamp(0.0, 1.0);
        self
    }

    /// Vibrancy saturation multiplier (`1.0` = neutral, `~1.2` = Apple vibrancy).
    #[must_use]
    pub fn saturation(mut self, saturation: f32) -> Self {
        self.saturation = saturation.clamp(0.0, 2.0);
        self
    }

    /// Samples only `[u, v, width, height]` of the backdrop (normalized), so a
    /// small surface can show the exact desktop region behind it.
    #[must_use]
    pub fn crop(mut self, crop: [f32; 4]) -> Self {
        self.crop = Some([
            crop[0].clamp(0.0, 1.0),
            crop[1].clamp(0.0, 1.0),
            crop[2].clamp(0.0, 1.0),
            crop[3].clamp(0.0, 1.0),
        ]);
        self
    }

    /// Uniform rounded-corner radius, in logical pixels.
    #[must_use]
    pub fn border_radius(mut self, radius: f32) -> Self {
        let radius = radius.max(0.0);
        self.border_radius = [radius; 4];
        self
    }

    /// Per-corner rounded radii, in logical pixels
    /// (`[top_left, top_right, bottom_right, bottom_left]`).
    #[must_use]
    pub fn border_radii(mut self, radii: [f32; 4]) -> Self {
        self.border_radius = radii.map(|r| r.max(0.0));
        self
    }

    /// Enables the macOS 26 "Liquid Glass" material shading (body gradient,
    /// edge refraction, specular rim and frosted grain).
    #[must_use]
    pub fn glass(mut self, glass: bool) -> Self {
        self.glass = glass;
        self
    }

    /// Builds the native `iced_wgpu` shader element.
    pub fn view<Message: 'static>(&self) -> Element<'static, Message> {
        Shader::new(BackdropBlurProgram {
            frame: self.frame.clone(),
            config: BackdropBlurConfig {
                blur_progress: self.blur_strength,
                opacity: self.opacity,
                scale: self.scale,
                scrim_color: self.tint,
                scrim_alpha: self.tint_alpha,
                saturation: self.saturation,
                crop: self.crop,
                border_radius: self.border_radius,
                glass: self.glass,
            },
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

/// Renders a GPU-accelerated Dual-Kawase blurred backdrop from a [`BackdropFrame`].
///
/// The expensive Dual-Kawase mip pyramid runs **once** on the GPU whenever `frame.id`
/// changes; subsequent animation frames draw in a single textured fullscreen-triangle pass.
pub fn backdrop_blur<Message: 'static>(
    frame: &BackdropFrame,
    config: BackdropBlurConfig,
) -> Element<'static, Message> {
    Shader::new(BackdropBlurProgram {
        frame: frame.clone(),
        config,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

struct BackdropBlurProgram {
    frame: BackdropFrame,
    config: BackdropBlurConfig,
}

impl<Message> shader::Program<Message> for BackdropBlurProgram {
    type State = ();
    type Primitive = BackdropBlurPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        BackdropBlurPrimitive {
            frame: self.frame.clone(),
            config: self.config,
        }
    }
}

#[derive(Debug)]
struct BackdropBlurPrimitive {
    frame: BackdropFrame,
    config: BackdropBlurConfig,
}

const KAWASE_SHADER: &str = r#"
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

struct KawaseUniform {
    texel_size: vec2<f32>,
    offset: f32,
    flags: u32,
};

@group(0) @binding(0) var u_tex: texture_2d<f32>;
@group(0) @binding(1) var u_sampler: sampler;
@group(0) @binding(2) var<uniform> u_pass: KawaseUniform;

fn sample_src(uv: vec2<f32>) -> vec3<f32> {
    let suv = select(uv, vec2<f32>(uv.x, 1.0 - uv.y), (u_pass.flags & 1u) != 0u);
    return textureSample(u_tex, u_sampler, suv).rgb;
}

@fragment
fn fs_downsample(in: VsOut) -> @location(0) vec4<f32> {
    let hp = u_pass.texel_size * u_pass.offset;
    var sum = sample_src(in.uv) * 4.0;
    sum += sample_src(in.uv - hp);
    sum += sample_src(in.uv + hp);
    sum += sample_src(in.uv + vec2<f32>(hp.x, -hp.y));
    sum += sample_src(in.uv + vec2<f32>(-hp.x, hp.y));
    return vec4<f32>(sum * 0.125, 1.0);
}

@fragment
fn fs_upsample(in: VsOut) -> @location(0) vec4<f32> {
    let hp = u_pass.texel_size * u_pass.offset;
    var sum = vec3<f32>(0.0);
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(-hp.x * 2.0, 0.0)).rgb;
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(hp.x * 2.0, 0.0)).rgb;
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(0.0, -hp.y * 2.0)).rgb;
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(0.0, hp.y * 2.0)).rgb;
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(-hp.x, hp.y)).rgb * 2.0;
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(hp.x, hp.y)).rgb * 2.0;
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(-hp.x, -hp.y)).rgb * 2.0;
    sum += textureSample(u_tex, u_sampler, in.uv + vec2<f32>(hp.x, -hp.y)).rgb * 2.0;
    return vec4<f32>(sum / 12.0, 1.0);
}
"#;

const COMPOSITE_SHADER: &str = r#"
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

struct CompositeUniform {
    scrim_rgb: vec3<f32>,
    scrim_alpha: f32,
    blur_t: f32,
    opacity: f32,
    inv_scale: f32,
    saturation: f32,
    is_srgb: u32,
    use_crop: u32,
    crop_min: vec2<f32>,
    crop_size: vec2<f32>,
    rect_size: vec2<f32>,
    radii: vec4<f32>,
    glass: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var u_sharp: texture_2d<f32>;
@group(0) @binding(1) var u_blurred: texture_2d<f32>;
@group(0) @binding(2) var u_sampler: sampler;
@group(0) @binding(3) var<uniform> u_comp: CompositeUniform;

fn ign(p: vec2<f32>) -> f32 {
    let magic = vec3<f32>(0.06711056, 0.00583715, 52.9829189);
    return fract(magic.z * fract(dot(p, magic.xy)));
}

fn corner_radius(p: vec2<f32>, radii: vec4<f32>) -> f32 {
    // radii = [top-left, top-right, bottom-right, bottom-left]
    let left = p.x < 0.0;
    let top = p.y < 0.0;
    let top_r = select(radii.y, radii.x, left);
    let bottom_r = select(radii.z, radii.w, left);
    return select(bottom_r, top_r, top);
}

@fragment
fn fs_composite(in: VsOut) -> @location(0) vec4<f32> {
    // Rounded-rectangle SDF: the mask and the liquid-glass edge refraction.
    let half_size = max(u_comp.rect_size * 0.5, vec2<f32>(1.0));
    let p = (in.uv - vec2<f32>(0.5)) * u_comp.rect_size;
    let r = min(corner_radius(p, u_comp.radii), min(half_size.x, half_size.y));
    let q = abs(p) - half_size + vec2<f32>(r);
    let sdf = min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
    let max_radius = max(
        max(u_comp.radii.x, u_comp.radii.y),
        max(u_comp.radii.z, u_comp.radii.w),
    );

    // Zoom around the center, then remap into the optional dock/detail crop.
    let zoomed = (in.uv - vec2<f32>(0.5)) * u_comp.inv_scale + vec2<f32>(0.5);
    var suv = zoomed;
    if (u_comp.use_crop != 0u) {
        suv = u_comp.crop_min + zoomed * u_comp.crop_size;
    }

    // Liquid-glass edge refraction: bend the backdrop toward the rim.
    if (u_comp.glass != 0u) {
        let edge = smoothstep(7.0, 0.0, abs(sdf));
        let dir = normalize(p + vec2<f32>(0.0001, 0.0001));
        suv = suv + dir * edge * 0.0035;
    }

    let suv_c = clamp(suv, vec2<f32>(0.0), vec2<f32>(1.0));
    let sharp = textureSample(u_sharp, u_sampler, suv_c).rgb;
    let blurred = textureSample(u_blurred, u_sampler, suv_c).rgb;
    var col = mix(sharp, blurred, u_comp.blur_t);

    let luma = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = max(vec3<f32>(0.0), mix(vec3<f32>(luma), col, u_comp.saturation));
    col = mix(col, u_comp.scrim_rgb, u_comp.scrim_alpha);

    if (u_comp.glass != 0u) {
        // Lifted vertical body: reads as glass even over a flat desktop while
        // still letting the blurred backdrop show through.
        let v = clamp(in.uv.y, 0.0, 1.0);
        let body = mix(
            vec3<f32>(0.18, 0.19, 0.22),
            vec3<f32>(0.045, 0.047, 0.058),
            smoothstep(0.0, 1.0, v),
        );
        col = mix(col, body, 0.45);
        // Specular top band, faint bottom bounce and a bright inner rim.
        col = col + vec3<f32>(smoothstep(0.22, 0.0, v) * 0.22);
        col = col + vec3<f32>(smoothstep(0.90, 1.0, v) * 0.04);
        col = col + vec3<f32>(smoothstep(2.0, 0.0, abs(sdf)) * 0.06);
        // Frosted grain.
        let grain = ign(in.pos.xy * 1.6180339) - 0.5;
        col = col + vec3<f32>(grain * 0.012);
    }

    let n = ign(in.pos.xy) - 0.5;
    let dither_amp = select(
        vec3<f32>(1.0 / 255.0),
        max(col * 0.025, vec3<f32>(1.0 / (255.0 * 12.92))),
        u_comp.is_srgb != 0u,
    );
    col = clamp(col + n * dither_amp, vec3<f32>(0.0), vec3<f32>(1.0));

    // Rounded-rectangle mask keeps the glass inside the pill's continuous corners.
    var alpha = u_comp.opacity;
    if (max_radius > 0.0) {
        let mask = 1.0 - smoothstep(-0.85, 0.85, sdf);
        alpha = alpha * mask;
    }

    return vec4<f32>(col, alpha);
}
"#;

struct CachedBackdropGpu {
    frame_id: u64,
    composite_bind_group: wgpu::BindGroup,
    _sharp_tex: wgpu::Texture,
    _blurred_tex: wgpu::Texture,
}

struct DualKawasePipeline {
    target_format: wgpu::TextureFormat,
    pyr_format: wgpu::TextureFormat,
    sampler: wgpu::Sampler,
    kawase_bgl: wgpu::BindGroupLayout,
    downsample_pipeline: wgpu::RenderPipeline,
    upsample_pipeline: wgpu::RenderPipeline,
    composite_bgl: wgpu::BindGroupLayout,
    composite_pipeline: wgpu::RenderPipeline,
    composite_uniform_buf: wgpu::Buffer,
    cached: Option<CachedBackdropGpu>,
    used_this_frame: bool,
    idle_frames: u32,
}

impl Pipeline for DualKawasePipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let pyr_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("penguimde.blur.sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let kawase_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("penguimde.blur.kawase_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                },
            ],
        });

        let kawase_pl_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("penguimde.blur.kawase_layout"),
            bind_group_layouts: &[&kawase_bgl],
            push_constant_ranges: &[],
        });

        let kawase_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("penguimde.blur.kawase_shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(KAWASE_SHADER)),
        });

        let make_kawase_pipeline = |label: &str, entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&kawase_pl_layout),
                vertex: wgpu::VertexState {
                    module: &kawase_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &kawase_shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: pyr_format,
                        blend: None,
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
            })
        };

        let downsample_pipeline =
            make_kawase_pipeline("penguimde.blur.downsample_pl", "fs_downsample");
        let upsample_pipeline = make_kawase_pipeline("penguimde.blur.upsample_pl", "fs_upsample");

        let composite_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("penguimde.blur.composite_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(96),
                    },
                    count: None,
                },
            ],
        });

        let composite_pl_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("penguimde.blur.composite_layout"),
            bind_group_layouts: &[&composite_bgl],
            push_constant_ranges: &[],
        });

        let composite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("penguimde.blur.composite_shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(COMPOSITE_SHADER)),
        });

        let composite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("penguimde.blur.composite_pl"),
            layout: Some(&composite_pl_layout),
            vertex: wgpu::VertexState {
                module: &composite_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &composite_shader,
                entry_point: Some("fs_composite"),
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

        let composite_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("penguimde.blur.composite_uniform"),
            size: 96,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            target_format: format,
            pyr_format,
            sampler,
            kawase_bgl,
            downsample_pipeline,
            upsample_pipeline,
            composite_bgl,
            composite_pipeline,
            composite_uniform_buf,
            cached: None,
            used_this_frame: false,
            idle_frames: 0,
        }
    }

    fn trim(&mut self) {
        if self.used_this_frame {
            self.used_this_frame = false;
            self.idle_frames = 0;
        } else if self.cached.is_some() {
            self.idle_frames = self.idle_frames.saturating_add(1);
            if self.idle_frames >= 8 {
                self.cached = None;
            }
        }
    }
}

impl DualKawasePipeline {
    fn build_pyramid(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &BackdropFrame) {
        let w = frame.width.max(1);
        let h = frame.height.max(1);
        let expected_min = (frame.stride as usize).saturating_mul(h as usize);
        if frame.pixels.len() < expected_min || frame.stride < w * 4 {
            return;
        }

        let is_srgb = self.target_format.is_srgb();
        let src_format = match (frame.format, is_srgb) {
            (BackdropPixelFormat::Bgra8, true) => wgpu::TextureFormat::Bgra8UnormSrgb,
            (BackdropPixelFormat::Bgra8, false) => wgpu::TextureFormat::Bgra8Unorm,
            (BackdropPixelFormat::Rgba8, true) => wgpu::TextureFormat::Rgba8UnormSrgb,
            (BackdropPixelFormat::Rgba8, false) => wgpu::TextureFormat::Rgba8Unorm,
        };

        let src_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("penguimde.blur.src"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: src_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &src_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &frame.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(frame.stride),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );

        let make_rt = |label: &str, rw: u32, rh: u32| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: rw.max(1),
                    height: rh.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.pyr_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };

        let w1 = (w / 2).max(1);
        let h1 = (h / 2).max(1);
        let w2 = (w / 4).max(1);
        let h2 = (h / 4).max(1);
        let w3 = (w / 8).max(1);
        let h3 = (h / 8).max(1);
        let w4 = (w / 16).max(1);
        let h4 = (h / 16).max(1);

        let mip1 = make_rt("penguimde.blur.mip1", w1, h1);
        let mip2 = make_rt("penguimde.blur.mip2", w2, h2);
        let mip3 = make_rt("penguimde.blur.mip3", w3, h3);
        let mip4 = make_rt("penguimde.blur.mip4", w4, h4);
        let up3 = make_rt("penguimde.blur.up3", w3, h3);
        let up2 = make_rt("penguimde.blur.up2", w2, h2);

        let src_view = src_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let mip1_view = mip1.create_view(&wgpu::TextureViewDescriptor::default());
        let mip2_view = mip2.create_view(&wgpu::TextureViewDescriptor::default());
        let mip3_view = mip3.create_view(&wgpu::TextureViewDescriptor::default());
        let mip4_view = mip4.create_view(&wgpu::TextureViewDescriptor::default());
        let up3_view = up3.create_view(&wgpu::TextureViewDescriptor::default());
        let up2_view = up2.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("penguimde.blur.pyramid_encoder"),
        });

        let run_pass = |encoder: &mut wgpu::CommandEncoder,
                        pipeline: &wgpu::RenderPipeline,
                        src_v: &wgpu::TextureView,
                        dst_v: &wgpu::TextureView,
                        src_w: u32,
                        src_h: u32,
                        offset: f32,
                        flags: u32| {
            let uniform_bytes = pack_kawase_uniform(
                1.0 / src_w.max(1) as f32,
                1.0 / src_h.max(1) as f32,
                offset,
                flags,
            );
            let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("penguimde.blur.pass_u"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: true,
            });
            ubuf.slice(..)
                .get_mapped_range_mut()
                .copy_from_slice(&uniform_bytes);
            ubuf.unmap();

            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("penguimde.blur.pass_bg"),
                layout: &self.kawase_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(src_v),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: ubuf.as_entire_binding(),
                    },
                ],
            });

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("penguimde.blur.kawase_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst_v,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..3, 0..1);
        };

        let y_flag = u32::from(frame.y_invert);
        // 4 downsamples (full -> 1/2 -> 1/4 -> 1/8 -> 1/16)
        run_pass(
            &mut encoder,
            &self.downsample_pipeline,
            &src_view,
            &mip1_view,
            w,
            h,
            0.75,
            y_flag,
        );
        run_pass(
            &mut encoder,
            &self.downsample_pipeline,
            &mip1_view,
            &mip2_view,
            w1,
            h1,
            1.25,
            0,
        );
        run_pass(
            &mut encoder,
            &self.downsample_pipeline,
            &mip2_view,
            &mip3_view,
            w2,
            h2,
            1.25,
            0,
        );
        run_pass(
            &mut encoder,
            &self.downsample_pipeline,
            &mip3_view,
            &mip4_view,
            w3,
            h3,
            1.25,
            0,
        );

        // 2 upsamples (1/16 -> 1/8 -> 1/4) for silky macOS Launchpad frost
        run_pass(
            &mut encoder,
            &self.upsample_pipeline,
            &mip4_view,
            &up3_view,
            w4,
            h4,
            1.25,
            0,
        );
        run_pass(
            &mut encoder,
            &self.upsample_pipeline,
            &up3_view,
            &up2_view,
            w3,
            h3,
            1.25,
            0,
        );

        queue.submit([encoder.finish()]);

        // Keep ONLY mip1 (1/2 res) and up2 (1/4 res) alive; intermediate & full-res textures drop immediately.
        let composite_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("penguimde.blur.composite_bg"),
            layout: &self.composite_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&mip1_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&up2_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.composite_uniform_buf.as_entire_binding(),
                },
            ],
        });

        self.cached = Some(CachedBackdropGpu {
            frame_id: frame.id,
            composite_bind_group,
            _sharp_tex: mip1,
            _blurred_tex: up2,
        });
    }
}

impl Primitive for BackdropBlurPrimitive {
    type Pipeline = DualKawasePipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        _viewport: &Viewport,
    ) {
        pipeline.used_this_frame = true;
        pipeline.idle_frames = 0;

        let needs_rebuild = pipeline
            .cached
            .as_ref()
            .is_none_or(|c| c.frame_id != self.frame.id);
        if needs_rebuild {
            pipeline.build_pyramid(device, queue, &self.frame);
        }

        let is_srgb = pipeline.target_format.is_srgb();
        let scrim_rgb = if is_srgb {
            let lin = self.config.scrim_color.into_linear();
            [lin[0], lin[1], lin[2]]
        } else {
            [
                self.config.scrim_color.r,
                self.config.scrim_color.g,
                self.config.scrim_color.b,
            ]
        };

        let inv_scale = 1.0 / self.config.scale.clamp(1.0, 2.0);
        let crop = self.config.crop.map(|c| {
            [
                c[0].clamp(0.0, 1.0),
                c[1].clamp(0.0, 1.0),
                c[2].clamp(0.0, 1.0),
                c[3].clamp(0.0, 1.0),
            ]
        });
        let bytes = pack_composite_uniform(
            scrim_rgb,
            self.config.scrim_alpha.clamp(0.0, 1.0),
            self.config.blur_progress.clamp(0.0, 1.0),
            self.config.opacity.clamp(0.0, 1.0),
            inv_scale,
            self.config.saturation.clamp(0.0, 2.0),
            u32::from(is_srgb),
            crop,
            [bounds.width.max(1.0), bounds.height.max(1.0)],
            self.config.border_radius,
            self.config.glass,
        );
        queue.write_buffer(&pipeline.composite_uniform_buf, 0, &bytes);
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(ref cached) = pipeline.cached else {
            return true;
        };
        render_pass.set_pipeline(&pipeline.composite_pipeline);
        render_pass.set_bind_group(0, &cached.composite_bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

#[inline]
fn pack_kawase_uniform(tx: f32, ty: f32, offset: f32, flags: u32) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&tx.to_ne_bytes());
    out[4..8].copy_from_slice(&ty.to_ne_bytes());
    out[8..12].copy_from_slice(&offset.to_ne_bytes());
    out[12..16].copy_from_slice(&flags.to_ne_bytes());
    out
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn pack_composite_uniform(
    scrim_rgb: [f32; 3],
    scrim_alpha: f32,
    blur_t: f32,
    opacity: f32,
    inv_scale: f32,
    saturation: f32,
    is_srgb: u32,
    crop: Option<[f32; 4]>,
    rect_size: [f32; 2],
    radii: [f32; 4],
    glass: bool,
) -> [u8; 96] {
    let mut out = [0u8; 96];
    out[0..4].copy_from_slice(&scrim_rgb[0].to_ne_bytes());
    out[4..8].copy_from_slice(&scrim_rgb[1].to_ne_bytes());
    out[8..12].copy_from_slice(&scrim_rgb[2].to_ne_bytes());
    out[12..16].copy_from_slice(&scrim_alpha.to_ne_bytes());
    out[16..20].copy_from_slice(&blur_t.to_ne_bytes());
    out[20..24].copy_from_slice(&opacity.to_ne_bytes());
    out[24..28].copy_from_slice(&inv_scale.to_ne_bytes());
    out[28..32].copy_from_slice(&saturation.to_ne_bytes());
    out[32..36].copy_from_slice(&is_srgb.to_ne_bytes());
    out[36..40].copy_from_slice(&u32::from(crop.is_some()).to_ne_bytes());
    if let Some(c) = crop {
        out[40..44].copy_from_slice(&c[0].to_ne_bytes());
        out[44..48].copy_from_slice(&c[1].to_ne_bytes());
        out[48..52].copy_from_slice(&c[2].to_ne_bytes());
        out[52..56].copy_from_slice(&c[3].to_ne_bytes());
    }
    out[56..60].copy_from_slice(&rect_size[0].to_ne_bytes());
    out[60..64].copy_from_slice(&rect_size[1].to_ne_bytes());
    out[64..68].copy_from_slice(&radii[0].to_ne_bytes());
    out[68..72].copy_from_slice(&radii[1].to_ne_bytes());
    out[72..76].copy_from_slice(&radii[2].to_ne_bytes());
    out[76..80].copy_from_slice(&radii[3].to_ne_bytes());
    out[80..84].copy_from_slice(&u32::from(glass).to_ne_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_pack_sizes_and_offsets_match_wgsl_layout() {
        let k = pack_kawase_uniform(0.5, 0.25, 1.25, 3);
        assert_eq!(f32::from_ne_bytes(k[0..4].try_into().unwrap()), 0.5);
        assert_eq!(f32::from_ne_bytes(k[4..8].try_into().unwrap()), 0.25);
        assert_eq!(f32::from_ne_bytes(k[8..12].try_into().unwrap()), 1.25);
        assert_eq!(u32::from_ne_bytes(k[12..16].try_into().unwrap()), 3);

        let c = pack_composite_uniform(
            [0.1, 0.2, 0.3],
            0.48,
            0.75,
            0.96,
            0.95,
            1.14,
            1,
            Some([0.25, 0.5, 0.5, 0.25]),
            [640.0, 120.0],
            [26.0, 24.0, 22.0, 20.0],
            true,
        );
        assert_eq!(f32::from_ne_bytes(c[0..4].try_into().unwrap()), 0.1);
        assert_eq!(f32::from_ne_bytes(c[12..16].try_into().unwrap()), 0.48);
        assert_eq!(f32::from_ne_bytes(c[16..20].try_into().unwrap()), 0.75);
        assert_eq!(f32::from_ne_bytes(c[24..28].try_into().unwrap()), 0.95);
        assert_eq!(u32::from_ne_bytes(c[32..36].try_into().unwrap()), 1);
        assert_eq!(u32::from_ne_bytes(c[36..40].try_into().unwrap()), 1);
        assert_eq!(f32::from_ne_bytes(c[40..44].try_into().unwrap()), 0.25);
        assert_eq!(f32::from_ne_bytes(c[48..52].try_into().unwrap()), 0.5);
        assert_eq!(f32::from_ne_bytes(c[56..60].try_into().unwrap()), 640.0);
        assert_eq!(f32::from_ne_bytes(c[64..68].try_into().unwrap()), 26.0);
        assert_eq!(f32::from_ne_bytes(c[68..72].try_into().unwrap()), 24.0);
        assert_eq!(f32::from_ne_bytes(c[76..80].try_into().unwrap()), 20.0);
        assert_eq!(u32::from_ne_bytes(c[80..84].try_into().unwrap()), 1);
        assert_eq!(std::mem::size_of_val(&c), 96);
    }
}
