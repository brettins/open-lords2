//! [D] ours, #237: the frame's indices sent to the graphics card as they are, one byte a
//! pixel, and resolved through the palette there. `Machine::present` and
//! `Canvas::to_rgba_at` stay as the picture's definition; `card_check.rs` holds this to them.

use l2_view::Canvas;
use pixels::wgpu;

const UNIFORM_BYTES: u64 = 48;

/// [D] #298: runs of blocks with at most this many unused rows between them go up as one
/// copy, since each copy costs a call; 8 is a guess, not measured.
const GAP: usize = 8;

/// One frame to show: `k` screen pixels a logical one, `origin` its top-left on the
/// target, `shown` the logical columns not blacked (`Machine::shown`).
pub(crate) struct Shot<'a> {
    pub canvas: &'a Canvas,
    pub palette: &'a l2_formats::Palette,
    pub k: u32,
    pub origin: (i32, i32),
    pub shown: (u32, u32),
}

struct Planes {
    size: (usize, usize),
    sharp: bool,
    fine: Option<(usize, usize)>,
    frame: wgpu::Texture,
    mask: wgpu::Texture,
    hi: wgpu::Texture,
    far: wgpu::Texture,
    field_size: Option<(usize, usize)>,
    field: wgpu::Texture,
    small_size: Option<(usize, usize)>,
    small: wgpu::Texture,
    small_shown: wgpu::Texture,
    bind: wgpu::BindGroup,
}

pub(crate) struct Card {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    palette: wgpu::Texture,
    planes: Option<Planes>,
    mask: Vec<u8>,
    srgb: bool,
}

fn texture(device: &wgpu::Device, w: usize, h: usize, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("l2_card_plane"),
        size: wgpu::Extent3d { width: w.max(1) as u32, height: h.max(1) as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write(queue: &wgpu::Queue, t: &wgpu::Texture, bytes: &[u8], texel: u32) {
    write_rect(queue, t, bytes, texel, (0, 0, t.width(), t.height()));
}

/// #298: `bytes` is the whole texture; `x1`, `y1` exclusive.
fn write_rect(queue: &wgpu::Queue, t: &wgpu::Texture, bytes: &[u8], texel: u32, (x0, y0, x1, y1): (u32, u32, u32, u32)) {
    let stride = t.width() * texel;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: t,
            mip_level: 0,
            origin: wgpu::Origin3d { x: x0, y: y0, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout { offset: (y0 * stride + x0 * texel) as u64, bytes_per_row: Some(stride), rows_per_image: None },
        wgpu::Extent3d { width: x1 - x0, height: y1 - y0, depth_or_array_layers: 1 },
    );
}

/// #298: rectangles `(x0, y0, x1, y1)` covering the `true` blocks of `on`, `w` a row, top to bottom.
fn used(on: &[bool], w: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut out: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (y, row) in on.chunks_exact(w).enumerate().filter(|(_, row)| row.contains(&true)) {
        let x0 = row.iter().position(|&b| b).unwrap();
        let x1 = row.iter().rposition(|&b| b).unwrap() + 1;
        match out.last_mut().filter(|r| y <= r.3 + GAP) {
            Some(r) => *r = (r.0.min(x0), r.1, r.2.max(x1), y + 1),
            None => out.push((x0, y, x1, y + 1)),
        }
    }
    out
}

/// #298: uploads `used(on)`, `s` x `s` texels a block. card.wgsl reads a plane only where
/// the mask names it; the rest may be stale.
fn write_used(queue: &wgpu::Queue, t: &wgpu::Texture, bytes: &[u8], on: &[bool], s: usize) {
    for (x0, y0, x1, y1) in used(on, t.width() as usize / s) {
        let texels = |blocks: usize| (blocks * s) as u32;
        write_rect(queue, t, bytes, 1, (texels(x0), texels(y0), texels(x1), texels(y1)));
    }
}

impl Card {
    /// `None` for a target this does not know how to write bytes to.
    pub(crate) fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> Option<Card> {
        use wgpu::TextureFormat as F;
        let srgb = match target {
            F::Rgba8UnormSrgb | F::Bgra8UnormSrgb => true,
            F::Rgba8Unorm | F::Bgra8Unorm => false,
            _ => return None,
        };
        let source = format!(
            "const SCALE: u32 = {}u;\nconst FINE: u32 = {}u;\n{}",
            l2_view::sharp::SCALE,
            l2_view::fine::FINE,
            include_str!("card.wgsl")
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("l2_card_shader"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let plane = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("l2_card_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                    },
                    count: None,
                },
                plane(1),
                plane(2),
                plane(3),
                plane(4),
                plane(5),
                plane(6),
                plane(7),
                plane(8),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("l2_card_pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("l2_card_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState { format: target, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("l2_card_uniform"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let palette = texture(device, 256, 1, F::Rgba8Uint);
        Some(Card { pipeline, layout, uniform, palette, planes: None, mask: Vec::new(), srgb })
    }

    fn planes(&mut self, device: &wgpu::Device, canvas: &Canvas) -> &Planes {
        let (size, sharp) = ((canvas.width, canvas.height), canvas.is_sharp());
        let dims = |f: &Option<Box<l2_view::fine::Fine>>| f.as_ref().map(|f| (f.plane.width, f.plane.height));
        let (fine, field) = (dims(&canvas.fine), dims(&canvas.field));
        let small = canvas.small.as_ref().map(|s| (s.width, s.height));
        if self.planes.as_ref().is_some_and(|p| (p.size, p.sharp, p.fine, p.field_size, p.small_size) == (size, sharp, fine, field, small)) {
            return self.planes.as_ref().unwrap();
        }
        self.planes = None;
        let (w, h) = size;
        let r8 = wgpu::TextureFormat::R8Uint;
        let s = l2_view::sharp::SCALE;
        let frame = texture(device, w, h, r8);
        let mask = texture(device, w, h, r8);
        let hi = if sharp { texture(device, w * s, h * s, r8) } else { texture(device, 1, 1, r8) };
        let sized = |d: Option<(usize, usize)>| d.map_or_else(|| texture(device, 1, 1, r8), |(w, h)| texture(device, w, h, r8));
        let (far, field_plane) = (sized(fine), sized(field));
        let (small_plane, small_shown) = (sized(small), sized(small));
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let views = [view(&frame), view(&mask), view(&hi), view(&far), view(&self.palette), view(&field_plane), view(&small_plane), view(&small_shown)];
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() }];
        for (i, v) in views.iter().enumerate() {
            entries.push(wgpu::BindGroupEntry { binding: i as u32 + 1, resource: wgpu::BindingResource::TextureView(v) });
        }
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("l2_card_bind_group"),
            layout: &self.layout,
            entries: &entries,
        });
        self.planes.insert(Planes { size, sharp, fine, field_size: field, frame, mask, hi, far, field: field_plane, small_size: small, small: small_plane, small_shown, bind })
    }

    /// The frame's planes and palette, as they stand, to the card.
    pub(crate) fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shot: &Shot) {
        let c = shot.canvas;
        let sharp = c.sharp.as_ref();
        let (fine, field) = (c.fine.as_ref(), c.field.as_ref().filter(|f| f.on.contains(&true)));
        let mut mask = std::mem::take(&mut self.mask);
        mask.clear();
        mask.resize(c.width * c.height, 0);
        if let Some(s) = sharp {
            for (m, &on) in mask.iter_mut().zip(&s.on) {
                *m = on as u8;
            }
        }
        // `rows_to_rgba`: a sharp block covers a fine one.
        if let Some(f) = fine {
            for (m, &on) in mask.iter_mut().zip(&f.on) {
                *m |= (on as u8) << 1;
            }
        }
        if let Some(f) = field {
            for (m, &on) in mask.iter_mut().zip(&f.on) {
                *m |= (on as u8) << 2;
            }
        }
        let small = c.small.as_ref().filter(|s| s.on.contains(&true));
        if let Some(s) = small {
            for (m, &on) in mask.iter_mut().zip(&s.on) {
                *m |= (on as u8) << 3;
            }
        }
        let p = self.planes(device, c);
        write(queue, &p.frame, &c.pixels, 1);
        write(queue, &p.mask, &mask, 1);
        if let Some(s) = sharp {
            write_used(queue, &p.hi, &s.hi, &s.on, l2_view::sharp::SCALE);
        }
        if let Some(f) = fine {
            write_used(queue, &p.far, &f.plane.pixels, &f.on, l2_view::fine::FINE);
        }
        if let Some(f) = field {
            write(queue, &p.field, &f.plane.pixels, 1);
        }
        if let Some(s) = small {
            write(queue, &p.small, &s.pixels, 1);
            write(queue, &p.small_shown, &s.shown, 1);
        }
        self.mask = mask;
        let mut rgba = [0u8; 256 * 4];
        for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
            px[..3].copy_from_slice(&shot.palette.rgb(i as u8));
            px[3] = 0xff;
        }
        write(queue, &self.palette, &rgba, 4);
        // #639: the battlefield's plane's ratio and phase, two 16-bit halves each.
        let halves = |(hi, lo): (i32, i32)| (hi as u32) << 16 | lo as u32;
        let part = field.map_or([0, 0], |f| [(f.ratio.num, f.ratio.den), f.phase].map(halves));
        // C469: the small plane's, its rows with no phase.
        let tiny = small.map_or([0, 0], |s| [(s.ratio.num, s.ratio.den), (s.phase, 0)].map(halves));
        let words = [shot.origin.0 as u32, shot.origin.1 as u32, shot.shown.0, shot.shown.1, shot.k.max(1), self.srgb as u32, part[0], part[1], tiny[0], tiny[1], 0, 0];
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        queue.write_buffer(&self.uniform, 0, &bytes);
    }

    /// The uploaded frame onto `target`, black round it.
    pub(crate) fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let Some(p) = self.planes.as_ref() else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("l2_card_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &p.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[path = "card_check.rs"]
pub(crate) mod check;
