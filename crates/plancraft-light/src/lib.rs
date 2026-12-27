//! Rendu réaliste (S06.11) : moteur de lancer de rayons sur le processeur. Ne connaît ni le
//! projet, ni les fichiers, ni la carte graphique : il reçoit des maillages, des matières et des
//! lumières, et rend une image.
//!
//! Méthode : lancer de rayons par trajets (Pharr, Jakob et Humphreys, « Physically Based
//! Rendering », 4e édition, <https://pbr-book.org/>), approximation de Fresnel de Schlick (1994),
//! facettes GGX tirées parmi les visibles (Heitz, 2018), lissage à trous guidé par la variance
//! (Dammertz et al., 2010 ; Schied et al., 2017).

mod bvh;
mod denoise;
mod develop;
mod math;
mod par;
mod pattern;
mod scene;
mod sky;
mod trace;

pub use denoise::{denoise, Buffers};
pub use develop::{develop, exposure};
pub use math::{v3, V3};
pub use scene::{
    fresnel, linear, Camera, Lamp, Material, Mesh, Pattern, Scene, Texture, DIELECTRIC,
};
pub use sky::Sky;

use math::Rng;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    /// Rayons par pixel.
    pub samples: u32,
    /// Rebonds au plus.
    pub bounces: u32,
    /// Correction d'exposition, en valeurs photographiques.
    pub exposure_ev: f32,
    /// Fond transparent au lieu du ciel (REQ-09).
    pub transparent: bool,
    pub denoise: bool,
}

/// Image finie : RGBA, 4 octets par pixel, première ligne en haut.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Lignes calculées entre deux nouvelles de l'avancement.
const BAND: usize = 16;

/// Calcule l'image. `progress` reçoit la part faite (0 à 1) ; une erreur arrête le calcul.
pub fn render<E>(
    scene: &Scene,
    camera: &Camera,
    s: &Settings,
    mut progress: impl FnMut(f32) -> Result<(), E>,
) -> Result<Picture, E> {
    let (w, h) = (s.width as usize, s.height as usize);
    let mut b = Buffers {
        width: w,
        height: h,
        ..Buffers::default()
    };
    // Ce que l'on voit à travers les vitres, à part.
    let mut outside = Vec::with_capacity(w * h);
    let mut y = 0;
    while y < h {
        progress(y as f32 / h as f32 * 0.95)?;
        let rows = BAND.min(h - y);
        for p in par::map(w * rows, |i| pixel(scene, camera, s, i % w, y + i / w)) {
            b.color.push(p.0.color);
            outside.push(p.2);
            b.variance.push(p.1);
            b.albedo.push(p.0.albedo);
            b.normal.push(p.0.normal);
            b.depth.push(p.0.depth);
            b.alpha.push(p.0.alpha);
        }
        y += rows;
    }
    progress(0.95)?;
    if balance_windows(&mut b, &outside) {
        white_balance(&mut b, &outside);
    }
    let color = if s.denoise {
        denoise(&b)
    } else {
        b.color.clone()
    };
    let k = exposure(&color, &b.alpha) * s.exposure_ev.exp2();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for (c, a) in color.iter().zip(&b.alpha) {
        // Couleur moyenne des seuls rayons qui touchent la scène.
        let c = if s.transparent && *a > 0.0 {
            *c / *a
        } else {
            *c
        };
        rgba.extend(develop(c, k));
        rgba.push(if s.transparent {
            (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        } else {
            255
        });
    }
    Ok(Picture {
        width: s.width,
        height: s.height,
        rgba,
    })
}

/// Dedans, une vue par la fenêtre est bien plus claire que la pièce : elle est ramenée à une
/// exposition voisine, comme le fait un photographe d'intérieur qui assemble deux poses.
fn balance_windows(b: &mut Buffers, outside: &[(V3, f32)]) -> bool {
    let share = outside.iter().map(|o| o.1).sum::<f32>() / outside.len().max(1) as f32;
    if share <= 0.0 || share > 0.6 {
        return false;
    }
    let inside: Vec<f32> = outside
        .iter()
        .zip(&b.alpha)
        .map(|(o, a)| if o.1 > 0.0 { 0.0 } else { *a })
        .collect();
    let through: Vec<f32> = outside.iter().map(|o| o.1).collect();
    let k = exposure(&b.color, &through) / exposure(&b.color, &inside) * 1.7;
    if k >= 1.0 {
        return true;
    }
    for ((c, v), o) in b.color.iter_mut().zip(&mut b.variance).zip(outside) {
        *c += o.0 * (k - 1.0);
        let f = 1.0 - o.1 * (1.0 - k);
        *v *= f * f;
    }
    true
}

/// Dedans, la lumière prend la teinte des murs et des meubles ; l'œil s'y habitue, pas un capteur.
/// Une bonne moitié de la dominante est retirée, hors de la vue par les fenêtres.
fn white_balance(b: &mut Buffers, outside: &[(V3, f32)]) {
    let mut light = V3::ZERO;
    for ((c, a), o) in b.color.iter().zip(&b.albedo).zip(outside) {
        // Lumière reçue : couleur vue, matière retirée ; chaque point compte autant.
        let e = v3(
            c.x / a.x.max(0.05),
            c.y / a.y.max(0.05),
            c.z / a.z.max(0.05),
        );
        let l = e.lum();
        if o.1 == 0.0 && l > 1e-6 && l.is_finite() {
            light += e / l;
        }
    }
    let l = light.lum();
    if l <= 0.0 {
        return;
    }
    let gain = (light / l).map(|x| x.max(0.05).powf(-0.6));
    for (c, o) in b.color.iter_mut().zip(outside) {
        *c = c.lerp(*c * gain, 1.0 - o.1);
    }
}

/// Moyenne des rayons d'un pixel, variance de sa lumière, et part vue à travers une
/// vitre (couleur, proportion de rayons).
fn pixel(
    scene: &Scene,
    cam: &Camera,
    s: &Settings,
    x: usize,
    y: usize,
) -> (trace::Sample, f32, (V3, f32)) {
    let mut rng = Rng::new((y * s.width as usize + x) as u64);
    let aspect = s.width as f32 / s.height as f32;
    let n = s.samples.max(1);
    let grid = (n as f32).sqrt().ceil().max(1.0) as u32;
    let mut out = trace::Sample::default();
    let (mut m1, mut m2) = (0.0f64, 0.0f64);
    let mut pane = (V3::ZERO, 0.0);
    let mut weights = Vec::new();
    for k in 0..n {
        // Rayons répartis dans le pixel, filtre en tente sur deux pixels.
        let tent = |a: f32| {
            let a = 2.0 * a;
            if a < 1.0 {
                a.sqrt() - 1.0
            } else {
                1.0 - (2.0 - a).max(0.0).sqrt()
            }
        };
        let jx = tent(((k % grid) as f32 + rng.next()) / grid as f32) * 0.75;
        let jy = tent((((k / grid) as f32 + rng.next()) / grid as f32).min(1.0)) * 0.75;
        let (o, d) = cam.ray(
            (x as f32 + 0.5 + jx) / s.width as f32,
            (y as f32 + 0.5 + jy) / s.height as f32,
            aspect,
        );
        let p = scene.radiance(o, d, &mut rng, s.bounces, !s.transparent, &mut weights);
        out.color += p.color;
        if p.pane {
            pane.0 += p.color;
            pane.1 += 1.0;
        }
        out.albedo += p.albedo;
        out.normal += p.normal;
        out.depth += p.depth;
        out.alpha += p.alpha;
        let l = f64::from(p.color.lum() / p.albedo.lum().max(0.02));
        m1 += l;
        m2 += l * l;
    }
    let k = 1.0 / n as f32;
    out.color *= k;
    out.albedo *= k;
    out.normal = out.normal.unit();
    out.depth *= k;
    out.alpha *= k;
    let nf = f64::from(n);
    let var = (m2 / nf - (m1 / nf) * (m1 / nf)).max(0.0) / (nf - 1.0).max(1.0);
    (out, var as f32, (pane.0 * k, pane.1 * k))
}
