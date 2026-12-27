//! Rendu wgpu de la vue 3D (S06.2) : passe d'ombre (profondeur vue de la lumière), puis passe
//! principale avec tampon de profondeur et anticrénelage, relue en image RGBA.
//!
//! Même périphérique que la vue plan, aux limites WebGL2 (REQ-12) : carte d'ombre de 2 048 px,
//! uniformes en `vec4` et `mat4x4`.

use crate::textures::Layer;
use wgpu::util::DeviceExt;

use crate::gpu::{Gpu, SAMPLES};
use crate::Image;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Côté de la carte d'ombre, en pixels (maximum des limites WebGL2).
pub const SHADOW_SIZE: u32 = 2048;
/// Couleur du ciel derrière la scène.
pub const SKY: [f64; 3] = [0.86, 0.91, 0.96];

/// Sommet de la vue 3D.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex3 {
    /// Position en mm relative à l'origine de la scène.
    pub p: [f32; 3],
    /// Normale de la face.
    pub n: [f32; 3],
    pub color: [f32; 4],
    /// 1 : face visible du seul côté de sa normale ; 2 : morceau plein, dont l'intérieur se
    /// remplit là où la coupe l'ouvre.
    pub one_sided: f32,
    /// Coordonnées de texture, en nombre de motifs (S06.9).
    pub uv: [f32; 2],
    /// Couche du tableau de textures ; négative : couleur seule (REQ-11).
    pub layer: f32,
}

/// Uniformes d'une image 3D (voir `view3d.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Frame3d {
    pub view_proj: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
    /// Direction vers la lumière, part ambiante en `w`.
    pub light_dir: [f32; 4],
    /// Ombres actives, taille d'un texel d'ombre, part diffuse, décalage de profondeur.
    pub params: [f32; 4],
    /// Coupe horizontale (S24.24/REQ-04) : altitude relative à l'origine de la scène, puis 1
    /// quand elle est active. Puis l'éclairage d'intérieur, 0 dehors
    /// ([`crate::sunlight::INTERIOR`]).
    pub cut: [f32; 4],
}

/// Pipelines de la vue 3D.
pub(crate) struct Pipelines3d {
    main: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    shadow_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Échantillonneur des textures : répétition, filtrage linéaire et mipmaps (S06.9/REQ-07).
    tex_sampler: wgpu::Sampler,
    /// Tableau de textures neutre quand la scène n'en a pas.
    no_textures: GpuTextures3,
}

/// Tableau de textures d'une scène 3D (S06.9) : une couche par texture, mipmaps comprises.
pub struct GpuTextures3 {
    view: wgpu::TextureView,
    layers: u32,
}

impl GpuTextures3 {
    /// Nombre de couches utiles.
    pub fn layers(&self) -> u32 {
        self.layers
    }
}

fn texture_array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    side: u32,
    layers: &[Layer],
) -> GpuTextures3 {
    // Au moins deux couches : une seule serait vue comme une texture simple sous WebGL2.
    let count = layers.len().max(2) as u32;
    let mips = layers.first().map_or(1, |l| l.mips.len()) as u32;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("textures 3d"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: count,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (z, levels) in layers.iter().enumerate() {
        for (m, data) in levels.mips.iter().enumerate() {
            let s = (side >> m).max(1);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: m as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: z as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * s),
                    rows_per_image: Some(s),
                },
                wgpu::Extent3d {
                    width: s,
                    height: s,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    GpuTextures3 {
        view: texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        }),
        layers: layers.len() as u32,
    }
}

/// Maillage 3D envoyé au GPU (triangles non indexés).
pub struct GpuMesh3 {
    vertices: wgpu::Buffer,
    count: u32,
}

impl GpuMesh3 {
    /// Nombre de sommets dessinés (trois par triangle).
    pub fn vertices(&self) -> u32 {
        self.count
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl Pipelines3d {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vue 3d"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ombre"),
            entries: &[uniform_entry(
                0,
                wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            )],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("view3d.wgsl"));
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32, 4 => Float32x2,
            5 => Float32
        ];
        let stride = std::mem::size_of::<Vertex3>() as u64;
        let main_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let main = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vue 3d"),
            layout: Some(&main_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: stride,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&shadow_layout)],
                immediate_size: 0,
            });
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ombre"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: stride,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes[..1],
                })],
                compilation_options: Default::default(),
            },
            // Aucune couleur : la coupe retire ce qui ne porte plus d'ombre.
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_shadow"),
                targets: &[],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ombre"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let tex_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("textures 3d"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let no_textures = texture_array(
            device,
            queue,
            1,
            &[Layer {
                key: String::new(),
                aspect: 1.0,
                mips: vec![vec![255; 4]],
            }],
        );
        Self {
            main,
            shadow,
            layout,
            shadow_layout,
            sampler,
            tex_sampler,
            no_textures,
        }
    }
}

impl Gpu {
    /// Envoie un maillage 3D au GPU.
    pub fn upload_3d(&self, vertices: &[Vertex3]) -> GpuMesh3 {
        let zero = [Vertex3 {
            p: [0.0; 3],
            n: [0.0, 0.0, 1.0],
            color: [0.0; 4],
            one_sided: 0.0,
            uv: [0.0; 2],
            layer: -1.0,
        }; 3];
        let data: &[Vertex3] = if vertices.is_empty() { &zero } else { vertices };
        GpuMesh3 {
            vertices: self
                .device()
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("sommets 3d"),
                    contents: bytemuck::cast_slice(data),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            count: vertices.len() as u32,
        }
    }

    /// Envoie au GPU les couches de textures d'une scène (carrées, de côté `side`). Aucune couche, ou plus que le GPU n'en accepte : rien,
    /// la scène garde ses couleurs (REQ-11).
    pub fn upload_textures_3d(&self, side: u32, layers: &[Layer]) -> Option<GpuTextures3> {
        let limits = self.device().limits();
        if layers.is_empty()
            || layers.len() as u32 > limits.max_texture_array_layers
            || side > limits.max_texture_dimension_2d
        {
            return None;
        }
        Some(texture_array(self.device(), self.queue(), side, layers))
    }

    /// Dessine une image 3D (ombre puis scène) et la relit ; `textures` : tableau de textures de
    /// la scène, s'il y en a.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_3d(
        &self,
        meshes: &[&GpuMesh3],
        textures: Option<&GpuTextures3>,
        frame: &Frame3d,
        width: u32,
        height: u32,
    ) -> Image {
        let device = self.device();
        let p3 = self.pipelines_3d();
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = |size: wgpu::Extent3d,
                       samples: u32,
                       format: wgpu::TextureFormat,
                       usage: wgpu::TextureUsages| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let shadow_size = wgpu::Extent3d {
            width: SHADOW_SIZE,
            height: SHADOW_SIZE,
            depth_or_array_layers: 1,
        };
        let shadow_tex = texture(
            shadow_size,
            1,
            DEPTH,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let shadow_view = shadow_tex.create_view(&Default::default());
        let msaa = texture(
            size,
            SAMPLES,
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let depth = texture(size, SAMPLES, DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let resolved = texture(
            size,
            1,
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let msaa_view = msaa.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let resolved_view = resolved.create_view(&Default::default());

        let ub = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("uniformes 3d"),
            contents: bytemuck::bytes_of(frame),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &p3.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ub.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&p3.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &textures.unwrap_or(&p3.no_textures).view,
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&p3.tex_sampler),
                },
            ],
        });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &p3.shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ub.as_entire_binding(),
            }],
        });

        let row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("relecture 3d"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ombre"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if frame.params[0] > 0.5 {
                pass.set_pipeline(&p3.shadow);
                pass.set_bind_group(0, &shadow_bind, &[]);
                for m in meshes.iter().filter(|m| m.count > 0) {
                    pass.set_vertex_buffer(0, m.vertices.slice(..));
                    pass.draw(0..m.count, 0..1);
                }
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vue 3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &msaa_view,
                    depth_slice: None,
                    resolve_target: Some(&resolved_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color(wgpu::Color {
                            r: SKY[0],
                            g: SKY[1],
                            b: SKY[2],
                            a: 1.0,
                        })),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&p3.main);
            pass.set_bind_group(0, &bind, &[]);
            for m in meshes.iter().filter(|m| m.count > 0) {
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.draw(0..m.count, 0..1);
            }
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &resolved,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            size,
        );
        self.queue().submit([encoder.finish()]);
        self.read_back(&readback, row, width, height)
    }
}
