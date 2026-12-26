//! Rendu wgpu hors écran : maillages de la vue plan → image RGBA.
//!
//! Même code sur Vulkan, Metal, DX12, WebGPU et WebGL2 (REQ-11). Sans GPU, l'adaptateur
//! logiciel du système est utilisé (lavapipe, WARP, llvmpipe ; REQ-12).

use wgpu::util::DeviceExt;

use crate::mesh::{Mesh, Vertex};
use crate::Image;

/// Échantillons d'anticrénelage (traits fins nets à toutes les échelles).
pub const SAMPLES: u32 = 4;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Erreur de rendu.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderError {
    /// Aucun adaptateur, même logiciel.
    NoAdapter(String),
    /// Le périphérique n'a pas pu être créé.
    Device(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderError::NoAdapter(e) => write!(f, "aucun adaptateur graphique : {e}"),
            RenderError::Device(e) => write!(f, "périphérique graphique : {e}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Choix de l'adaptateur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Adapter {
    /// GPU s'il y en a un, sinon adaptateur logiciel.
    #[default]
    Auto,
    /// Adaptateur logiciel imposé (tests, REQ-12).
    Software,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform {
    offset: [f32; 2],
    scale: [f32; 2],
}

/// Caméra du rendu : centre de la vue relatif à l'origine des sommets, pixels par mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Centre de la vue moins l'origine des sommets, en mm.
    pub offset: [f64; 2],
    /// Pixels par mm du projet.
    pub px_per_mm: f64,
}

/// Périphérique, file et pipeline de la vue plan.
pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// Calques de fond (S12.1) : quadrilatères texturés, sous les maillages.
    underlay_pipeline: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    info: wgpu::AdapterInfo,
    /// Pipelines de la vue 3D (S06.2).
    p3d: crate::gpu3d::Pipelines3d,
    /// Fond imposé `[r, g, b, a]` (S12.10/REQ-05) ; `None` : fond habituel de la vue.
    background: std::sync::Mutex<Option<[f64; 4]>>,
}

/// Sommet d'un quadrilatère texturé : position (mm relatifs à l'origine), coordonnées de
/// texture et opacité.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct TexVertex {
    p: [f32; 2],
    /// `[u, v, opacité, inutilisé]`.
    uva: [f32; 4],
}

/// Image envoyée au GPU (texture d'un calque de fond).
pub struct GpuTexture {
    bind: wgpu::BindGroup,
    /// Largeur et hauteur en pixels.
    pub size: [u32; 2],
}

/// Quadrilatère texturé prêt à dessiner (calque de fond posé dans le plan).
pub struct GpuQuad<'a> {
    texture: &'a GpuTexture,
    vertices: wgpu::Buffer,
}

/// Maillage envoyé au GPU.
pub struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl GpuMesh {
    /// Nombre d'indices dessinés (trois par triangle).
    pub fn indices(&self) -> u32 {
        self.count
    }
}

impl Gpu {
    /// Ouvre l'adaptateur demandé ; en `Auto`, se replie sur l'adaptateur logiciel. Bloquant :
    /// hors navigateur seulement (dans le navigateur, attendre [`Gpu::create`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(adapter: Adapter) -> Result<Self, RenderError> {
        pollster::block_on(Self::create(adapter))
    }

    /// Comme [`Gpu::new`], asynchrone.
    pub async fn create(adapter: Adapter) -> Result<Self, RenderError> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        Self::create_on(&instance, adapter, None).await
    }

    /// Ouvre l'adaptateur sur `instance`, compatible avec `surface` s'il y en a une (WebGL2
    /// n'offre d'adaptateur que pour la surface d'un canevas).
    async fn create_on(
        instance: &wgpu::Instance,
        adapter: Adapter,
        surface: Option<&wgpu::Surface<'static>>,
    ) -> Result<Self, RenderError> {
        let options = |fallback: bool| wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: surface,
            force_fallback_adapter: fallback,
            apply_limit_buckets: false,
        };
        let found = match adapter {
            Adapter::Software => instance.request_adapter(&options(true)).await,
            Adapter::Auto => match instance.request_adapter(&options(false)).await {
                Ok(a) => Ok(a),
                Err(_) => instance.request_adapter(&options(true)).await,
            },
        };
        let adapter = found.map_err(|e| RenderError::NoAdapter(e.to_string()))?;
        let info = adapter.get_info();
        // Limites de WebGL2 : le même rendu doit tourner dans tous les navigateurs (REQ-11).
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("plancraft-render"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| RenderError::Device(e.to_string()))?;

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("caméra"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("plan.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("plan"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("calque de fond"),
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
        let underlay_shader = device.create_shader_module(wgpu::include_wgsl!("underlay.wgsl"));
        let underlay_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let underlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("calques de fond"),
            layout: Some(&underlay_layout),
            vertex: wgpu::VertexState {
                module: &underlay_shader,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<TexVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &underlay_shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("calque de fond"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let p3d = crate::gpu3d::Pipelines3d::new(&device, &queue);
        Ok(Self {
            device,
            queue,
            pipeline,
            layout,
            underlay_pipeline,
            texture_layout,
            sampler,
            info,
            p3d,
            background: std::sync::Mutex::new(None),
        })
    }

    /// Fond des rendus suivants (S12.10/REQ-05) : `[r, g, b, a]` de 0 à 1, ou `None` pour le
    /// fond habituel (blanc en plan, ciel en 3D). Un fond transparent donne des couleurs
    /// prémultipliées : voir [`Image::unpremultiply`].
    pub fn set_background(&self, rgba: Option<[f64; 4]>) {
        *self.background.lock().unwrap_or_else(|e| e.into_inner()) = rgba;
    }

    /// Couleur d'effacement : le fond imposé, sinon `default`.
    pub(crate) fn clear_color(&self, default: wgpu::Color) -> wgpu::Color {
        match *self.background.lock().unwrap_or_else(|e| e.into_inner()) {
            Some([r, g, b, a]) => wgpu::Color { r, g, b, a },
            None => default,
        }
    }

    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub(crate) fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub(crate) fn pipelines_3d(&self) -> &crate::gpu3d::Pipelines3d {
        &self.p3d
    }

    /// Attend le GPU et relit l'image copiée dans `readback` (lignes de `row` octets).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn read_back(
        &self,
        readback: &wgpu::Buffer,
        row: u32,
        width: u32,
        height: u32,
    ) -> Image {
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("relecture de l'image"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("attente du GPU");
        let data = slice.get_mapped_range().expect("image relue");
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height as usize {
            let start = y * row as usize;
            rgba.extend_from_slice(&data[start..start + width as usize * 4]);
        }
        drop(data);
        readback.unmap();
        Image {
            width,
            height,
            rgba,
        }
    }

    /// Nom et type de l'adaptateur (`llvmpipe (Vulkan, Cpu)`).
    pub fn describe(&self) -> String {
        format!(
            "{} ({:?}, {:?})",
            self.info.name, self.info.backend, self.info.device_type
        )
    }

    /// Vrai pour un adaptateur logiciel.
    pub fn is_software(&self) -> bool {
        self.info.device_type == wgpu::DeviceType::Cpu
    }

    /// Envoie un maillage au GPU (une fois par pavage).
    pub fn upload(&self, mesh: &Mesh) -> GpuMesh {
        // Un tampon vide est refusé : un sommet nul suffit.
        let vertices: &[Vertex] = if mesh.vertices.is_empty() {
            &[Vertex {
                p: [0.0; 2],
                color: [0.0; 4],
            }]
        } else {
            &mesh.vertices
        };
        let indices: &[u32] = if mesh.indices.is_empty() {
            &[0, 0, 0, 0]
        } else {
            &mesh.indices
        };
        GpuMesh {
            vertices: self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("sommets"),
                    contents: bytemuck::cast_slice(vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            indices: self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("indices"),
                    contents: bytemuck::cast_slice(indices),
                    usage: wgpu::BufferUsages::INDEX,
                }),
            count: mesh.indices.len() as u32,
        }
    }

    /// Côté maximal d'une texture sur ce périphérique.
    pub fn max_texture_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    /// Envoie une image RGBA 8 bits (non prémultipliée) au GPU.
    pub fn upload_texture(&self, width: u32, height: u32, rgba: &[u8]) -> GpuTexture {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("calque de fond"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        GpuTexture {
            bind,
            size: [width, height],
        }
    }

    /// Quadrilatère texturé : coins haut gauche, haut droit, bas droit, bas gauche de l'image,
    /// en mm relatifs à l'origine des sommets, et opacité de 0 à 1.
    pub fn quad<'a>(
        &self,
        texture: &'a GpuTexture,
        corners: [[f64; 2]; 4],
        opacity: f64,
    ) -> GpuQuad<'a> {
        let a = opacity.clamp(0.0, 1.0) as f32;
        let v = |i: usize, uv: [f32; 2]| TexVertex {
            p: [corners[i][0] as f32, corners[i][1] as f32],
            uva: [uv[0], uv[1], a, 0.0],
        };
        let (tl, tr, br, bl) = (
            v(0, [0.0, 0.0]),
            v(1, [1.0, 0.0]),
            v(2, [1.0, 1.0]),
            v(3, [0.0, 1.0]),
        );
        let vertices = [tl, tr, br, tl, br, bl];
        GpuQuad {
            texture,
            vertices: self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("calque de fond"),
                    contents: bytemuck::cast_slice(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
        }
    }

    /// Dessine les maillages dans l'ordre sur fond blanc et relit l'image (hors navigateur : la
    /// relecture attend le GPU).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(&self, meshes: &[&GpuMesh], camera: Camera, width: u32, height: u32) -> Image {
        self.render_layers(&[], meshes, camera, width, height)
    }

    /// Comme [`Gpu::render`], avec d'abord les calques de fond `quads` (S12.1/REQ-06), dans
    /// l'ordre, sous les maillages.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_layers(
        &self,
        quads: &[GpuQuad<'_>],
        meshes: &[&GpuMesh],
        camera: Camera,
        width: u32,
        height: u32,
    ) -> Image {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let resolved = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let resolved_view = resolved.create_view(&Default::default());
        let row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("relecture"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode(
            &mut encoder,
            quads,
            meshes,
            camera,
            [width, height],
            &resolved_view,
        );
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
        self.queue.submit([encoder.finish()]);
        self.read_back(&readback, row, width, height)
    }

    /// Dessine calques de fond puis maillages dans `target` (texture d'un canevas ou image hors
    /// écran), sans relecture : c'est le chemin du navigateur (S14.2/REQ-05).
    pub fn present_layers(
        &self,
        quads: &[GpuQuad<'_>],
        meshes: &[&GpuMesh],
        camera: Camera,
        size: [u32; 2],
        target: &wgpu::TextureView,
    ) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode(&mut encoder, quads, meshes, camera, size, target);
        self.queue.submit([encoder.finish()]);
    }

    /// Passe de rendu anticrénelée résolue dans `target` (format [`FORMAT`]).
    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        quads: &[GpuQuad<'_>],
        meshes: &[&GpuMesh],
        camera: Camera,
        [width, height]: [u32; 2],
        target: &wgpu::TextureView,
    ) {
        let msaa = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: SAMPLES,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let msaa_view = msaa.create_view(&Default::default());

        let k = camera.px_per_mm;
        let uniform = CameraUniform {
            offset: [camera.offset[0] as f32, camera.offset[1] as f32],
            scale: [
                (2.0 * k / f64::from(width)) as f32,
                (2.0 * k / f64::from(height)) as f32,
            ],
        };
        let ub = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("caméra"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ub.as_entire_binding(),
            }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("plan"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &msaa_view,
                depth_slice: None,
                resolve_target: Some(target),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(self.clear_color(wgpu::Color::WHITE)),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if !quads.is_empty() {
            pass.set_pipeline(&self.underlay_pipeline);
            pass.set_bind_group(0, &bind, &[]);
            for q in quads {
                pass.set_bind_group(1, &q.texture.bind, &[]);
                pass.set_vertex_buffer(0, q.vertices.slice(..));
                pass.draw(0..6, 0..1);
            }
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind, &[]);
        for m in meshes.iter().filter(|m| m.count > 0) {
            pass.set_vertex_buffer(0, m.vertices.slice(..));
            pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..m.count, 0, 0..1);
        }
    }
}

/// Canevas du navigateur où la vue est dessinée (S14.2) : surface WebGPU, ou WebGL2 quand le
/// navigateur n'a pas WebGPU (REQ-05).
#[cfg(target_arch = "wasm32")]
pub struct Canvas {
    surface: wgpu::Surface<'static>,
    size: [u32; 2],
}

#[cfg(target_arch = "wasm32")]
impl Gpu {
    /// Ouvre le GPU pour `canvas` : WebGPU si le navigateur l'offre, sinon WebGL2.
    pub async fn for_canvas(
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<(Self, Canvas), RenderError> {
        let size = [canvas.width().max(1), canvas.height().max(1)];
        let instance = wgpu::util::new_instance_with_webgpu_detection(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        )
        .await;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| RenderError::NoAdapter(e.to_string()))?;
        let gpu = Self::create_on(&instance, Adapter::Auto, Some(&surface)).await?;
        let canvas = Canvas { surface, size };
        gpu.configure(&canvas);
        Ok((gpu, canvas))
    }

    /// `webgpu` ou `webgl2` : interface graphique du navigateur retenue.
    pub fn backend(&self) -> &'static str {
        match self.info.backend {
            wgpu::Backend::BrowserWebGpu => "webgpu",
            wgpu::Backend::Gl => "webgl2",
            _ => "other",
        }
    }

    fn configure(&self, canvas: &Canvas) {
        canvas.surface.configure(
            &self.device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: FORMAT,
                width: canvas.size[0],
                height: canvas.size[1],
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
                color_space: Default::default(),
            },
        );
    }

    /// Nouvelle taille du canevas, en pixels.
    pub fn resize(&self, canvas: &mut Canvas, size: [u32; 2]) {
        let size = [size[0].max(1), size[1].max(1)];
        if size != canvas.size {
            canvas.size = size;
            self.configure(canvas);
        }
    }

    /// Dessine dans le canevas et l'affiche.
    pub fn present(
        &self,
        canvas: &Canvas,
        quads: &[GpuQuad<'_>],
        meshes: &[&GpuMesh],
        camera: Camera,
    ) -> Result<(), RenderError> {
        let frame = match canvas.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            other => return Err(RenderError::Device(format!("{other:?}"))),
        };
        let view = frame.texture.create_view(&Default::default());
        self.present_layers(quads, meshes, camera, canvas.size, &view);
        self.queue.present(frame);
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
impl Canvas {
    /// Taille de la surface, en pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }
}
