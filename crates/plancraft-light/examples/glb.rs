//! Banc : rend un fichier glTF binaire. `cargo run --release -p plancraft-light --example glb --
//! scene.glb image.png largeur hauteur rayons "ex,ey,ez" "tx,ty,tz" angle azimut hauteur`.

use plancraft_light::*;

fn point(s: &str) -> V3 {
    let v: Vec<f32> = s.split(',').map(|x| x.trim().parse().unwrap()).collect();
    v3(v[0], v[1], v[2])
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let g = gltf::Gltf::from_slice(&std::fs::read(&a[0]).unwrap()).unwrap();
    let blob = g.blob.clone().unwrap_or_default();
    let mut textures = Vec::new();
    for t in g.document.textures() {
        let gltf::image::Source::View { view, .. } = t.source().source() else {
            panic!("image externe")
        };
        let i = image::load_from_memory(&blob[view.offset()..view.offset() + view.length()])
            .unwrap()
            .to_rgba8();
        textures.push(Texture {
            width: i.width(),
            height: i.height(),
            rgba: i.into_raw(),
        });
    }
    let mut materials: Vec<Material> = g
        .document
        .materials()
        .map(|m| {
            let p = m.pbr_metallic_roughness();
            let c = p.base_color_factor();
            let name = m.name().unwrap_or("");
            Material {
                base: v3(c[0], c[1], c[2]),
                roughness: p.roughness_factor(),
                metallic: p.metallic_factor(),
                emission: m.emissive_factor().into(),
                glass: name.contains("vitre") || name.contains("glass") || name.contains("douche"),
                texture: p.base_color_texture().map(|t| t.texture().index()),
                pattern: if name.contains("herbe") {
                    Pattern::Lawn
                } else {
                    Pattern::None
                },
            }
        })
        .collect();
    materials.push(Material::default());
    let mut meshes = Vec::new();
    fn node(n: gltf::Node, m: [[f32; 4]; 4], blob: &[u8], last: usize, out: &mut Vec<Mesh>) {
        let l = n.transform().matrix();
        let mut w = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                w[c][r] = (0..4).map(|k| m[k][r] * l[c][k]).sum();
            }
        }
        if let Some(mesh) = n.mesh() {
            for p in mesh.primitives() {
                let r = p.reader(|_| Some(blob));
                let tf = |p: [f32; 3], k: f32| {
                    let q: [f32; 3] = std::array::from_fn(|i| {
                        w[0][i] * p[0] + w[1][i] * p[1] + w[2][i] * p[2] + k * w[3][i]
                    });
                    v3(q[0], -q[2], q[1])
                };
                let positions: Vec<V3> = r.read_positions().unwrap().map(|p| tf(p, 1.0)).collect();
                let idx: Vec<u32> = match r.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..positions.len() as u32).collect(),
                };
                out.push(Mesh {
                    shade: false,
                    material: p.material().index().unwrap_or(last),
                    normals: r
                        .read_normals()
                        .map(|n| n.map(|n| tf(n, 0.0).unit()).collect())
                        .unwrap_or_default(),
                    uvs: r
                        .read_tex_coords(0)
                        .map(|t| t.into_f32().collect())
                        .unwrap_or_default(),
                    positions,
                    triangles: idx.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                    one_sided: false,
                });
            }
        }
        for c in n.children() {
            node(c, w, blob, last, out);
        }
    }
    let id = gltf::scene::Transform::Decomposed {
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    }
    .matrix();
    for s in g.document.scenes() {
        for n in s.nodes() {
            node(n, id, &blob, materials.len() - 1, &mut meshes);
        }
    }
    // Texture sans coordonnées : plaquée sur la face, motif de 1,5 m.
    for m in &mut meshes {
        if m.uvs.is_empty() && materials[m.material].texture.is_some() {
            let mut out = Mesh {
                material: m.material,
                ..Mesh::default()
            };
            for t in &m.triangles {
                let q = t.map(|i| m.positions[i as usize]);
                let n = (q[1] - q[0]).cross(q[2] - q[0]);
                let n = [n.x.abs(), n.y.abs(), n.z.abs()];
                let k = out.positions.len() as u32;
                for (p, i) in q.into_iter().zip(t) {
                    out.positions.push(p);
                    if !m.normals.is_empty() {
                        out.normals.push(m.normals[*i as usize]);
                    }
                    let uv = if n[2] >= n[0] && n[2] >= n[1] {
                        [p.x, p.y]
                    } else if n[0] > n[1] {
                        [p.y, -p.z]
                    } else {
                        [p.x, -p.z]
                    };
                    out.uvs.push(uv.map(|x| x / 1.5));
                }
                out.triangles.push([k, k + 1, k + 2]);
            }
            *m = out;
        }
    }
    let num = |i: usize| a[i].parse::<f32>().unwrap();
    let t = std::time::Instant::now();
    let tris: usize = meshes.iter().map(|m| m.triangles.len()).sum();
    let scene = Scene::new(
        meshes,
        materials,
        textures,
        Vec::new(),
        Sky::at(num(8), num(9)),
    );
    println!("{tris} triangles, préparés en {:.1?}", t.elapsed());
    let cam = Camera::Perspective {
        eye: point(&a[5]),
        target: point(&a[6]),
        fov_deg: num(7),
        shift: 0.0,
    };
    let s = Settings {
        width: num(2) as u32,
        height: num(3) as u32,
        samples: num(4) as u32,
        bounces: 6,
        exposure_ev: a.get(10).map_or(0.0, |x| x.parse().unwrap()),
        transparent: false,
        denoise: std::env::var("BRUT").is_err(),
    };
    let t = std::time::Instant::now();
    let p = render::<()>(&scene, &cam, &s, |_| Ok(())).unwrap();
    println!("portes de lumière : {}", scene.windows());
    println!("rendu en {:.1?}", t.elapsed());
    image::save_buffer(
        &a[1],
        &p.rgba,
        p.width,
        p.height,
        image::ExtendedColorType::Rgba8,
    )
    .unwrap();
}
