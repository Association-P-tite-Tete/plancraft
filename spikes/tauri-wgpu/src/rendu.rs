//! Fil de rendu wgpu : maillage de 100 352 triangles, caméra en orbite, mesures de cadence.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Window};
use wgpu::util::DeviceExt;

use crate::{Etat, PANNEAU};

/// Côté de la grille : 2 × 224 × 224 = 100 352 triangles.
const N: usize = 225;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Sommet {
    p: [f32; 3],
    n: [f32; 3],
}

fn hauteur(x: f32, z: f32) -> f32 {
    0.15 * (x * 9.0).sin() * (z * 7.0).cos() + 0.08 * ((x + z) * 23.0).sin()
}

fn maillage() -> (Vec<Sommet>, Vec<u32>) {
    let mut v = Vec::with_capacity(N * N);
    for j in 0..N {
        for i in 0..N {
            let (x, z) = (
                i as f32 / (N - 1) as f32 - 0.5,
                j as f32 / (N - 1) as f32 - 0.5,
            );
            let e = 1e-3;
            let dx = (hauteur(x + e, z) - hauteur(x - e, z)) / (2.0 * e);
            let dz = (hauteur(x, z + e) - hauteur(x, z - e)) / (2.0 * e);
            let l = (dx * dx + 1.0 + dz * dz).sqrt();
            v.push(Sommet {
                p: [x * 2.0, hauteur(x, z), z * 2.0],
                n: [-dx / l, 1.0 / l, -dz / l],
            });
        }
    }
    let mut idx = Vec::with_capacity((N - 1) * (N - 1) * 6);
    for j in 0..N - 1 {
        for i in 0..N - 1 {
            let a = (j * N + i) as u32;
            let (b, c, d) = (a + 1, a + N as u32, a + N as u32 + 1);
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    (v, idx)
}

fn mvp(etat: &Etat, t: f32, aspect: f32) -> [[f32; 4]; 4] {
    // Caméra en orbite (azimut, élévation, distance) + rotation lente de la scène.
    let az = etat.azimut + t;
    let (ca, sa, ce, se) = (
        az.cos(),
        az.sin(),
        etat.elevation.cos(),
        etat.elevation.sin(),
    );
    let oeil = [
        etat.distance * ce * sa,
        etat.distance * se,
        etat.distance * ce * ca,
    ];
    let f = {
        let l = (oeil[0].powi(2) + oeil[1].powi(2) + oeil[2].powi(2)).sqrt();
        [-oeil[0] / l, -oeil[1] / l, -oeil[2] / l]
    };
    let haut = [0.0, 1.0, 0.0];
    let cr = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let nz = |a: [f32; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        [a[0] / l, a[1] / l, a[2] / l]
    };
    let s = nz(cr(f, haut));
    let u = cr(s, f);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let vue = [
        [s[0], u[0], -f[0], 0.0],
        [s[1], u[1], -f[1], 0.0],
        [s[2], u[2], -f[2], 0.0],
        [-dot(s, oeil), -dot(u, oeil), dot(f, oeil), 1.0],
    ];
    let (pres, loin) = (0.05f32, 100.0f32);
    let fy = 1.0 / (0.5f32).tan();
    let proj = [
        [fy / aspect, 0.0, 0.0, 0.0],
        [0.0, fy, 0.0, 0.0],
        [0.0, 0.0, loin / (pres - loin), -1.0],
        [0.0, 0.0, loin * pres / (pres - loin), 0.0],
    ];
    let mut m = [[0.0f32; 4]; 4];
    for (c, col) in m.iter_mut().enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = (0..4).map(|k| proj[k][r] * vue[c][k]).sum();
        }
    }
    m
}

#[derive(Serialize, Clone)]
pub struct Mesures {
    pub fps: f64,
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub triangles: usize,
    pub largeur: u32,
    pub hauteur: u32,
    pub echelle: f64,
    pub gpu: String,
    pub evenements: u64,
    pub dernier: String,
}

#[derive(Serialize)]
struct Bilan {
    systeme: &'static str,
    gpu: String,
    backend: String,
    type_gpu: String,
    triangles: usize,
    images: usize,
    duree_s: f64,
    fps_moyen: f64,
    p50_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    reconfigurations: usize,
    tailles_vues: Vec<(u32, u32)>,
    erreurs_surface: usize,
    echelle: f64,
    souris: u64,
    molette: u64,
    clavier: u64,
}

fn centile(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * p).round() as usize]
}

/// Où dessiner.
pub enum Cible {
    /// Directement dans la fenêtre Tauri (Windows, macOS) ; la vue exclut la zone du panneau.
    #[allow(dead_code)]
    Fenetre,
    /// Dans une fenêtre X11 enfant limitée à la vue (Linux).
    #[allow(dead_code)]
    X11 { xid: u64, affichage: usize },
}

pub fn lancer(
    app: AppHandle,
    fenetre: Window,
    cible: Cible,
    etat: Arc<Mutex<Etat>>,
    auto: Option<f64>,
) {
    std::thread::spawn(move || {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let enfant = matches!(cible, Cible::X11 { .. });
        let surface = match cible {
            Cible::Fenetre => instance
                .create_surface(fenetre.clone())
                .expect("surface wgpu"),
            Cible::X11 { xid, affichage } => {
                #[cfg(target_os = "linux")]
                let (d, w) = crate::linux::poignees(xid, affichage);
                #[cfg(not(target_os = "linux"))]
                let (d, w): (
                    raw_window_handle::RawDisplayHandle,
                    raw_window_handle::RawWindowHandle,
                ) = {
                    let _ = (xid, affichage);
                    unreachable!()
                };
                // SAFETY : la fenêtre X11 enfant vit aussi longtemps que l'application.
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
        let adaptateur =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower, // GPU intégré
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            }))
            .expect("adaptateur");
        let info = adaptateur.get_info();
        let gpu = format!("{} ({:?})", info.name, info.backend);
        let (device, queue) =
            pollster::block_on(adaptateur.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("périphérique");

        let (sommets, indices) = maillage();
        let triangles = indices.len() / 3;
        let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sommets"),
            contents: bytemuck::cast_slice(&sommets),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let ub = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniformes"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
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
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ub.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
        let caps = surface.get_capabilities(&adaptateur);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scène"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });

        let mut config: Option<wgpu::SurfaceConfiguration> = None;
        let mut profondeur: Option<wgpu::TextureView> = None;
        let debut = Instant::now();
        let mut derniere = Instant::now();
        let mut temps: Vec<f64> = Vec::new();
        let mut fenetre_temps: Vec<f64> = Vec::new();
        let mut dernier_envoi = Instant::now();
        let (mut reconf, mut erreurs) = (0usize, 0usize);
        let mut tailles = Vec::new();
        let mut t_scene = 0.0f32;

        loop {
            let (Ok(mut taille), Ok(echelle)) = (fenetre.inner_size(), fenetre.scale_factor())
            else {
                break;
            };
            if enfant {
                // La fenêtre enfant couvre la fenêtre moins le panneau.
                taille.width = (taille.width as f64 - PANNEAU * echelle).max(1.0) as u32;
            }
            if taille.width == 0 || taille.height == 0 {
                std::thread::sleep(Duration::from_millis(16));
                continue;
            }
            // Reconfiguration à chaque changement de taille physique : pas d'image étirée.
            if config
                .as_ref()
                .is_none_or(|c| (c.width, c.height) != (taille.width, taille.height))
            {
                let c = wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format,
                    width: taille.width,
                    height: taille.height,
                    present_mode: wgpu::PresentMode::Fifo,
                    desired_maximum_frame_latency: 2,
                    alpha_mode: caps.alpha_modes[0],
                    view_formats: vec![],
                    color_space: Default::default(),
                };
                surface.configure(&device, &c);
                profondeur = Some(
                    device
                        .create_texture(&wgpu::TextureDescriptor {
                            label: None,
                            size: wgpu::Extent3d {
                                width: c.width,
                                height: c.height,
                                depth_or_array_layers: 1,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: wgpu::TextureFormat::Depth32Float,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                            view_formats: &[],
                        })
                        .create_view(&Default::default()),
                );
                tailles.push((c.width, c.height));
                config = Some(c);
                reconf += 1;
            }
            let c = config.clone().unwrap();
            let image = match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(i) => i,
                wgpu::CurrentSurfaceTexture::Suboptimal(i) => {
                    config = None; // reconfigurer au tour suivant
                    i
                }
                _ => {
                    erreurs += 1;
                    config = None; // reconfigurer au tour suivant
                    continue;
                }
            };
            // La vue occupe la fenêtre moins le panneau (en pixels physiques).
            let vue_l = if enfant {
                c.width as f32
            } else {
                (c.width as f64 - PANNEAU * echelle).max(1.0) as f32
            };
            let dt = derniere.elapsed().as_secs_f32();
            let (m, evenements, dernier) = {
                let e = etat.lock().unwrap();
                t_scene += dt * 0.3 * e.vitesse;
                (
                    mvp(&e, t_scene, vue_l / c.height as f32),
                    e.evenements,
                    e.dernier.clone(),
                )
            };
            queue.write_buffer(&ub, 0, bytemuck::cast_slice(&m));
            let cible = image.texture.create_view(&Default::default());
            let mut enc = device.create_command_encoder(&Default::default());
            {
                let mut passe = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &cible,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.93,
                                g: 0.93,
                                b: 0.91,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: profondeur.as_ref().unwrap(),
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
                passe.set_viewport(0.0, 0.0, vue_l, c.height as f32, 0.0, 1.0);
                passe.set_pipeline(&pipeline);
                passe.set_bind_group(0, &bg, &[]);
                passe.set_vertex_buffer(0, vb.slice(..));
                passe.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                passe.draw_indexed(0..indices.len() as u32, 0, 0..1);
            }
            queue.submit([enc.finish()]);
            queue.present(image);

            let ms = derniere.elapsed().as_secs_f64() * 1000.0;
            derniere = Instant::now();
            temps.push(ms);
            fenetre_temps.push(ms);
            if dernier_envoi.elapsed() >= Duration::from_millis(500) {
                let total: f64 = fenetre_temps.iter().sum();
                let fps = fenetre_temps.len() as f64 * 1000.0 / total.max(1e-9);
                let p50 = centile(&mut fenetre_temps.clone(), 0.5);
                let p99 = centile(&mut fenetre_temps, 0.99);
                let _ = app.emit_to(
                    "panneau",
                    "mesures",
                    Mesures {
                        fps,
                        p50_ms: p50,
                        p99_ms: p99,
                        triangles,
                        largeur: c.width,
                        hauteur: c.height,
                        echelle,
                        gpu: gpu.clone(),
                        evenements,
                        dernier,
                    },
                );
                fenetre_temps.clear();
                dernier_envoi = Instant::now();
            }
            if let Some(duree) = auto {
                if debut.elapsed().as_secs_f64() >= duree {
                    // On écarte la première seconde (compilation des pipelines, premier affichage).
                    let n_ignore = temps
                        .iter()
                        .scan(0.0, |s, t| {
                            *s += t;
                            Some(*s)
                        })
                        .take_while(|s| *s < 1000.0)
                        .count();
                    let mut stables: Vec<f64> = temps[n_ignore.min(temps.len())..].to_vec();
                    let total: f64 = stables.iter().sum();
                    let e = etat.lock().unwrap();
                    let bilan = Bilan {
                        systeme: std::env::consts::OS,
                        gpu: info.name.clone(),
                        backend: format!("{:?}", info.backend),
                        type_gpu: format!("{:?}", info.device_type),
                        triangles,
                        images: stables.len(),
                        duree_s: total / 1000.0,
                        fps_moyen: stables.len() as f64 * 1000.0 / total.max(1e-9),
                        p50_ms: centile(&mut stables, 0.5),
                        p99_ms: centile(&mut stables, 0.99),
                        max_ms: stables.last().copied().unwrap_or(0.0),
                        reconfigurations: reconf,
                        tailles_vues: tailles.clone(),
                        erreurs_surface: erreurs,
                        echelle,
                        souris: e.souris,
                        molette: e.molette,
                        clavier: e.clavier,
                    };
                    let _ = std::fs::create_dir_all("sortie");
                    let _ = std::fs::write(
                        "sortie/mesures.json",
                        serde_json::to_string_pretty(&bilan).unwrap(),
                    );
                    println!("{}", serde_json::to_string(&bilan).unwrap());
                    app.exit(0);
                    break;
                }
            }
        }
    });
}
