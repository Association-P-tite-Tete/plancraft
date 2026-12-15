//! Vue plan native (spike S00.7) : une surface wgpu dans la fenêtre (Linux : fenêtre X11
//! enfant), sur un fil de rendu. L'image vient du cœur de l'application (`Desktop::frame`) ; elle
//! n'est refaite que si l'état a changé (`Shell::dirty`), puis copiée dans une texture et
//! dessinée dans la zone de la vue.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::Window;

use crate::Shell;

/// Cible de la surface.
pub enum Target {
    /// La fenêtre principale (Windows, macOS) : la vue est un rectangle de la surface.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Window,
    /// Fenêtre X11 enfant (Linux) : la surface est la vue.
    #[cfg(target_os = "linux")]
    X11 { xid: u64, display: usize },
}

const SHADER: &str = r#"
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
  var p = array<vec2<f32>, 3>(vec2(-1.0, -3.0), vec2(-1.0, 1.0), vec2(3.0, 1.0));
  let xy = p[i];
  var o: VOut;
  o.pos = vec4(xy, 0.0, 1.0);
  o.uv = vec2((xy.x + 1.0) * 0.5, (1.0 - xy.y) * 0.5);
  return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> { return textureSample(tex, smp, v.uv); }
"#;

/// Fond de la fenêtre autour de la vue et sans projet (gris clair des panneaux).
const PAPER: wgpu::Color = wgpu::Color {
    r: 0.92,
    g: 0.93,
    b: 0.94,
    a: 1.0,
};

/// Crée la surface (fil principal : obligatoire sous macOS) et lance le fil de rendu.
pub fn start(shell: Arc<Shell>, window: Window, target: Target) {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let child = !matches!(target, Target::Window);
    let surface = match target {
        Target::Window => instance
            .create_surface(window.clone())
            .expect("surface wgpu"),
        #[cfg(target_os = "linux")]
        Target::X11 { xid, display } => {
            let (d, w) = crate::linux::handles(xid, display);
            // SAFETY : la fenêtre X11 enfant vit autant que la fenêtre principale.
            unsafe {
                instance
                    .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                        raw_display_handle: Some(d),
                        raw_window_handle: w,
                    })
                    .expect("surface wgpu X11")
            }
        }
    };
    std::thread::spawn(move || run(shell, window, instance, surface, child));
}

fn run(
    shell: Arc<Shell>,
    window: Window,
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    child: bool,
) {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .expect("adaptateur");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("périphérique");
    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| f.is_srgb())
        .unwrap_or(caps.formats[0]);
    // Octets de l'image : sRGB ; la texture les relit en linéaire si la surface réencode.
    let tex_format = if format.is_srgb() {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("copie de la vue"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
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
        ],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&bgl)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("vue plan"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            targets: &[Some(format.into())],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    let mut config: Option<wgpu::SurfaceConfiguration> = None;
    let mut texture: Option<(wgpu::Texture, wgpu::BindGroup, [u32; 2])> = None;
    let mut presented = false;
    loop {
        let (Ok(size), Some(layout)) = (window.inner_size(), shell.layout(&window)) else {
            break;
        };
        let view = layout.view_px();
        let surface_size = if child {
            [view[2], view[3]]
        } else {
            [size.width, size.height]
        };
        let resized = config
            .as_ref()
            .is_none_or(|c| [c.width, c.height] != surface_size);
        if !resized && !shell.dirty.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(8));
            continue;
        }
        if surface_size[0] == 0 || surface_size[1] == 0 {
            std::thread::sleep(Duration::from_millis(16));
            continue;
        }
        if resized {
            let c = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: surface_size[0],
                height: surface_size[1],
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: caps.alpha_modes[0],
                view_formats: vec![],
                color_space: Default::default(),
            };
            surface.configure(&device, &c);
            config = Some(c);
        }
        shell.dirty.store(false, Ordering::SeqCst);
        // Image de la vue (cœur de l'application), à la taille de la zone.
        let image = {
            let mut d = shell.desktop();
            d.resize(view[2], view[3]);
            match d.frame() {
                Ok(Some(img)) => Some((img.rgba.clone(), [img.width, img.height])),
                Ok(None) => None,
                Err(e) => {
                    eprintln!("vue plan : {}", e.code);
                    None
                }
            }
        };
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) => f,
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => {
                config = None;
                f
            }
            _ => {
                config = None;
                shell.dirty.store(true, Ordering::SeqCst);
                continue;
            }
        };
        if let Some((rgba, [w, h])) = &image {
            if texture.as_ref().is_none_or(|t| t.2 != [*w, *h]) {
                let t = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("image de la vue"),
                    size: wgpu::Extent3d {
                        width: *w,
                        height: *h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: tex_format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(
                                &t.create_view(&Default::default()),
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                    ],
                });
                texture = Some((t, bg, [*w, *h]));
            }
            let (t, _, _) = texture.as_ref().expect("texture créée");
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: t,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * w),
                    rows_per_image: Some(*h),
                },
                wgpu::Extent3d {
                    width: *w,
                    height: *h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let target = frame.texture.create_view(&Default::default());
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(PAPER),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let (Some(_), Some((_, bg, [w, h]))) = (&image, &texture) {
                let (x, y) = if child {
                    (0.0, 0.0)
                } else {
                    (view[0] as f32, view[1] as f32)
                };
                pass.set_viewport(x, y, *w as f32, *h as f32, 0.0, 1.0);
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        queue.submit([enc.finish()]);
        queue.present(frame);
        if !presented {
            presented = true;
            shell.first_frame(image.map(|(_, s)| s), Instant::now());
        }
    }
}
