//! Tests de la story S06.11, moteur seul : lumière, matières, vitrage, vue de dessus, fond,
//! bruit, répétabilité.

use plancraft_light::{
    denoise, fresnel, render, v3, Buffers, Camera, Lamp, Material, Mesh, Pattern, Picture, Scene,
    Settings, Sky, DIELECTRIC, V3,
};

fn quad(material: usize, a: V3, b: V3, c: V3, d: V3) -> Mesh {
    Mesh {
        material,
        positions: vec![a, b, c, d],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        ..Mesh::default()
    }
}

fn cuboid(material: usize, lo: V3, hi: V3) -> Mesh {
    let mut m = Mesh {
        material,
        ..Mesh::default()
    };
    for k in 0..8 {
        m.positions.push(v3(
            if k & 1 == 0 { lo.x } else { hi.x },
            if k & 2 == 0 { lo.y } else { hi.y },
            if k & 4 == 0 { lo.z } else { hi.z },
        ));
    }
    for [a, b, c, d] in [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ] {
        m.triangles.extend([[a, b, c], [a, c, d]]);
    }
    m
}

/// Sphère de rayon `r`, facettes lissées.
fn ball(material: usize, at: V3, r: f32) -> Mesh {
    let (n, k) = (48u32, 24u32);
    let mut m = Mesh {
        material,
        ..Mesh::default()
    };
    for i in 0..=k {
        let t = std::f32::consts::PI * i as f32 / k as f32;
        for j in 0..=n {
            let p = std::f32::consts::TAU * j as f32 / n as f32;
            let d = v3(t.sin() * p.cos(), t.sin() * p.sin(), t.cos());
            m.normals.push(d);
            m.positions.push(at + d * r);
        }
    }
    for i in 0..k {
        for j in 0..n {
            let a = i * (n + 1) + j;
            m.triangles
                .extend([[a, a + n + 1, a + 1], [a + 1, a + n + 1, a + n + 2]]);
        }
    }
    m
}

/// Pièce de 4 × 4 × 2,5 m ; mur sud percé d'une fenêtre vitrée quand `window`.
fn room(window: bool) -> Vec<Mesh> {
    let (o, i) = (-0.2, 4.2);
    let mut out = vec![
        cuboid(0, v3(o, o, -0.2), v3(i, i, 0.0)),
        cuboid(0, v3(o, o, 2.5), v3(i, i, 2.7)),
        cuboid(0, v3(o, 4.0, 0.0), v3(i, i, 2.5)),
        cuboid(0, v3(o, o, 0.0), v3(0.0, i, 2.5)),
        cuboid(0, v3(4.0, o, 0.0), v3(i, i, 2.5)),
    ];
    if window {
        out.extend([
            cuboid(0, v3(0.0, o, 0.0), v3(4.0, 0.0, 0.9)),
            cuboid(0, v3(0.0, o, 2.2), v3(4.0, 0.0, 2.5)),
            cuboid(0, v3(0.0, o, 0.9), v3(1.0, 0.0, 2.2)),
            cuboid(0, v3(3.0, o, 0.9), v3(4.0, 0.0, 2.2)),
            quad(
                1,
                v3(1.0, -0.1, 0.9),
                v3(3.0, -0.1, 0.9),
                v3(3.0, -0.1, 2.2),
                v3(1.0, -0.1, 2.2),
            ),
        ]);
    } else {
        out.push(cuboid(0, v3(0.0, o, 0.0), v3(4.0, 0.0, 2.5)));
    }
    out
}

fn white() -> Material {
    Material {
        base: v3(0.8, 0.8, 0.8),
        ..Material::default()
    }
}

fn glass() -> Material {
    Material {
        glass: true,
        ..Material::default()
    }
}

fn settings(width: u32, height: u32, samples: u32) -> Settings {
    Settings {
        width,
        height,
        samples,
        bounces: 5,
        exposure_ev: 0.0,
        transparent: false,
        denoise: false,
    }
}

fn shot(s: &Scene, c: &Camera, k: &Settings) -> Picture {
    render::<()>(s, c, k, |_| Ok(())).unwrap()
}

/// Luminance moyenne d'un rectangle de l'image, en parts de sa largeur et de sa hauteur.
fn light(p: &Picture, x: [f32; 2], y: [f32; 2]) -> f32 {
    let (mut sum, mut n) = (0.0, 0.0);
    for j in (y[0] * p.height as f32) as u32..(y[1] * p.height as f32) as u32 {
        for i in (x[0] * p.width as f32) as u32..(x[1] * p.width as f32) as u32 {
            let k = ((j * p.width + i) * 4) as usize;
            sum += p.rgba[k..k + 3].iter().map(|c| f32::from(*c)).sum::<f32>() / 3.0;
            n += 1.0;
        }
    }
    sum / n
}

fn look(eye: V3, target: V3) -> Camera {
    Camera::Perspective {
        eye,
        target,
        fov_deg: 60.0,
        shift: 0.0,
    }
}

/// Poteau sur un sol clair, vu de dessus.
fn post(sky: Sky) -> Picture {
    let s = Scene::new(
        vec![
            quad(
                0,
                v3(-9.0, -9.0, 0.0),
                v3(9.0, -9.0, 0.0),
                v3(9.0, 9.0, 0.0),
                v3(-9.0, 9.0, 0.0),
            ),
            cuboid(0, v3(-0.4, -0.4, 0.0), v3(0.4, 0.4, 2.0)),
        ],
        vec![white()],
        vec![],
        vec![],
        sky,
    );
    let c = Camera::Top {
        center: [0.0, 0.0],
        width: 6.0,
        z: 5.0,
    };
    shot(&s, &c, &settings(60, 60, 16))
}

#[test]
fn req02_the_shadow_falls_away_from_the_sun() {
    let (left, right, mid) = ([0.15, 0.40], [0.60, 0.85], [0.46, 0.54]);
    let east = post(Sky::at(90.0, 40.0));
    let west = post(Sky::at(270.0, 40.0));
    assert!(light(&east, left, mid) < 0.8 * light(&east, right, mid));
    assert!(light(&west, right, mid) < 0.8 * light(&west, left, mid));
}

#[test]
fn req03_daylight_bounces_up_to_the_ceiling() {
    let c = look(v3(2.0, 3.6, 1.0), v3(2.0, 2.0, 2.5));
    let k = settings(32, 32, 64);
    let day = |window| {
        let s = Scene::new(
            room(window),
            vec![white(), glass()],
            vec![],
            vec![],
            Sky::at(180.0, 45.0),
        );
        assert_eq!(s.windows(), usize::from(window));
        light(&shot(&s, &c, &k), [0.3, 0.7], [0.3, 0.7])
    };
    assert!(day(true) > 60.0);
    assert!(day(false) < 1.0);
}

#[test]
fn req04_a_lamp_lights_a_room_without_windows() {
    let c = look(v3(0.5, 0.5, 1.5), v3(3.0, 3.0, 0.5));
    let k = settings(32, 32, 32);
    let room = |lamps: Vec<Lamp>| {
        let s = Scene::new(
            room(false),
            vec![white()],
            vec![],
            lamps,
            Sky::at(180.0, 45.0),
        );
        light(&shot(&s, &c, &k), [0.0, 1.0], [0.0, 1.0])
    };
    assert!(room(vec![]) < 1.0);
    let lamp = Lamp {
        at: v3(2.0, 2.0, 2.0),
        radius: 0.05,
        intensity: v3(1.0, 0.8, 0.6),
    };
    assert!(room(vec![lamp]) > 60.0);
}

#[test]
fn req04_a_shade_lets_its_own_lamp_shine() {
    let lamp = Lamp {
        at: v3(2.0, 2.0, 2.0),
        radius: 0.05,
        intensity: v3(1.0, 1.0, 1.0),
    };
    let c = look(v3(0.5, 0.5, 1.5), v3(3.0, 3.0, 0.0));
    let lit = |shade| {
        let mut m = room(false);
        m.push(Mesh {
            shade,
            ..cuboid(0, v3(1.8, 1.8, 1.8), v3(2.2, 2.2, 2.2))
        });
        let s = Scene::new(m, vec![white()], vec![], vec![lamp], Sky::at(0.0, -30.0));
        light(&shot(&s, &c, &settings(24, 24, 16)), [0.2, 0.8], [0.5, 1.0])
    };
    assert!(lit(false) < 1.0);
    assert!(lit(true) > 40.0);
}

/// Contraste entre pixels voisins au centre d'une boule posée devant un damier.
fn detail(material: Material) -> f32 {
    let mut m = vec![ball(0, v3(0.0, 0.0, 1.0), 1.0)];
    for i in 0..12 {
        let x = -6.0 + i as f32;
        m.push(quad(
            1 + i % 2,
            v3(x, -5.0, 0.0),
            v3(x + 1.0, -5.0, 0.0),
            v3(x + 1.0, -5.0, 6.0),
            v3(x, -5.0, 6.0),
        ));
    }
    let tint = |k: f32| Material {
        base: V3::ZERO,
        emission: v3(k, k, k),
        ..Material::default()
    };
    let s = Scene::new(
        m,
        vec![material, tint(0.02), tint(1.5)],
        vec![],
        vec![],
        Sky::at(0.0, -60.0),
    );
    let c = Camera::Perspective {
        eye: v3(0.0, -4.0, 1.0),
        target: v3(0.0, 0.0, 1.0),
        fov_deg: 20.0,
        shift: 0.0,
    };
    let p = shot(&s, &c, &settings(48, 48, 64));
    let col: Vec<f32> = (12..36)
        .map(|x| light(&p, [x as f32 / 48.0, (x + 1) as f32 / 48.0], [0.45, 0.55]))
        .collect();
    let (lo, hi) = col
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    hi - lo
}

#[test]
fn req05_polished_metal_mirrors_and_a_matt_ball_does_not() {
    let metal = detail(Material {
        base: v3(0.9, 0.9, 0.9),
        roughness: 0.05,
        metallic: 1.0,
        ..Material::default()
    });
    let matt = detail(Material {
        base: v3(0.9, 0.9, 0.9),
        roughness: 1.0,
        ..Material::default()
    });
    assert!(metal > 3.0 * matt, "{metal} {matt}");
}

#[test]
fn req06_glass_reflects_more_at_a_grazing_angle() {
    let face = fresnel(DIELECTRIC, 1.0);
    let grazing = fresnel(DIELECTRIC, 80f32.to_radians().cos());
    assert!((0.03..0.05).contains(&face));
    assert!(grazing > 5.0 * face && grazing <= 1.0);
}

#[test]
fn req08_a_top_view_is_to_scale() {
    // Mur de 4 m au milieu d'une image de 8 m de large.
    let s = Scene::new(
        vec![cuboid(0, v3(-2.0, -0.1, 0.0), v3(2.0, 0.1, 2.5))],
        vec![white()],
        vec![],
        vec![],
        Sky::at(180.0, 45.0),
    );
    let c = Camera::Top {
        center: [0.0, 0.0],
        width: 8.0,
        z: 5.0,
    };
    let p = shot(
        &s,
        &c,
        &Settings {
            transparent: true,
            ..settings(200, 100, 4)
        },
    );
    let row = 50 * 200;
    let covered = (0..200).filter(|x| p.rgba[(row + x) * 4 + 3] > 127).count();
    assert!((99..=101).contains(&covered), "{covered}");
}

#[test]
fn req09_a_transparent_background_has_no_alpha() {
    let s = Scene::new(
        vec![cuboid(0, v3(-1.0, -1.0, 0.0), v3(1.0, 1.0, 2.0))],
        vec![white()],
        vec![],
        vec![],
        Sky::at(180.0, 45.0),
    );
    let c = look(v3(0.0, -6.0, 1.0), v3(0.0, 0.0, 1.0));
    let k = Settings {
        transparent: true,
        denoise: true,
        ..settings(40, 40, 8)
    };
    let p = shot(&s, &c, &k);
    let alpha = |x: usize, y: usize| p.rgba[(y * 40 + x) * 4 + 3];
    for (x, y) in [(0, 0), (39, 0), (0, 39), (39, 39)] {
        assert_eq!(alpha(x, y), 0);
    }
    assert_eq!(alpha(20, 20), 255);
}

#[test]
fn req11_denoising_calms_a_wall_and_keeps_its_edge() {
    let (w, h) = (64usize, 64usize);
    let mut b = Buffers {
        width: w,
        height: h,
        ..Buffers::default()
    };
    let mut seed = 7u32;
    for _ in 0..h {
        for x in 0..w {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
            let wall = if x < w / 2 { 0.7 } else { 0.1 };
            b.color.push(V3::splat(wall * (1.0 + 0.5 * n)));
            b.variance.push((wall * 0.5) * (wall * 0.5) / 12.0);
            b.albedo.push(V3::splat(wall));
            b.normal.push(if x < w / 2 {
                v3(0.0, -1.0, 0.0)
            } else {
                v3(-1.0, 0.0, 0.0)
            });
            b.depth.push(3.0);
            b.alpha.push(1.0);
        }
    }
    let out = denoise(&b);
    let spread = |c: &[V3], x: [usize; 2]| {
        let v: Vec<f32> = (8..56)
            .flat_map(|y| (x[0]..x[1]).map(move |x| y * w + x))
            .map(|i| c[i].lum())
            .collect();
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (
            m,
            (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt(),
        )
    };
    let (_, before) = spread(&b.color, [4, 28]);
    let (_, after) = spread(&out, [4, 28]);
    assert!(after < before / 2.0, "{before} {after}");
    let (left, _) = spread(&out, [w / 2 - 1, w / 2]);
    let (right, _) = spread(&out, [w / 2, w / 2 + 1]);
    assert!(left > 0.6 && right < 0.17, "{left} {right}");
}

#[test]
fn req12_an_error_from_the_caller_stops_the_render() {
    let s = Scene::new(
        room(true),
        vec![white(), glass()],
        vec![],
        vec![],
        Sky::at(180.0, 45.0),
    );
    let c = look(v3(2.0, 3.5, 1.5), v3(2.0, 0.0, 1.5));
    let mut seen = Vec::new();
    let out = render(&s, &c, &settings(32, 64, 2), |p| {
        seen.push(p);
        if p > 0.2 {
            Err("stop")
        } else {
            Ok(())
        }
    });
    assert_eq!(out, Err("stop"));
    assert!(seen.windows(2).all(|p| p[0] < p[1]));
    assert!(*seen.last().unwrap() < 0.6);
}

#[test]
fn req13_two_renders_are_identical() {
    let scene = || {
        Scene::new(
            room(true),
            vec![white(), glass()],
            vec![],
            vec![],
            Sky::at(200.0, 35.0),
        )
    };
    let c = look(v3(3.5, 3.5, 1.5), v3(1.0, 0.0, 1.2));
    let k = Settings {
        denoise: true,
        ..settings(40, 30, 8)
    };
    assert_eq!(shot(&scene(), &c, &k), shot(&scene(), &c, &k));
}

#[test]
fn req16_the_garden_shows_grass_trees_and_sky() {
    let mut sky = Sky::at(200.0, 45.0);
    sky.trees = true;
    let lawn = Material {
        base: v3(0.115, 0.165, 0.040),
        roughness: 1.0,
        pattern: Pattern::Lawn,
        ..Material::default()
    };
    let s = Scene::new(
        vec![quad(
            0,
            v3(-300.0, -300.0, 0.0),
            v3(300.0, -300.0, 0.0),
            v3(300.0, 300.0, 0.0),
            v3(-300.0, 300.0, 0.0),
        )],
        vec![lawn],
        vec![],
        vec![],
        sky,
    );
    let c = look(v3(0.0, -10.0, 1.7), v3(0.0, 0.0, 1.7));
    let p = shot(&s, &c, &settings(60, 60, 16));
    let mean = |y: [usize; 2]| -> [f32; 3] {
        std::array::from_fn(|k| {
            let v: Vec<f32> = (y[0] * 60..y[1] * 60)
                .map(|i| f32::from(p.rgba[i * 4 + k]))
                .collect();
            v.iter().sum::<f32>() / v.len() as f32
        })
    };
    let (sky, trees, grass) = (mean([0, 15]), mean([27, 29]), mean([40, 60]));
    assert!(sky[2] > sky[0], "ciel bleu : {sky:?}");
    assert!(
        grass[1] > grass[0] && grass[1] > grass[2],
        "herbe verte : {grass:?}"
    );
    assert!(
        trees[1] < sky[1] && trees[1] > trees[2],
        "arbres : {trees:?}"
    );
}
