//! Tests de rendu de la story S06.1 : images de référence et mesures sur l'image.
//!
//! Le rendu passe par l'adaptateur disponible (GPU, ou logiciel : lavapipe en CI Linux, WARP sous
//! Windows). Les images de référence de `tests/references/` se régénèrent avec
//! `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test plan`.

mod common;
mod gpu;

use std::time::Instant;

use common::{house, id, wall};
use plancraft_commands::view::{style, PlanView, PX_PER_MM};
use plancraft_render::hatch;
use plancraft_render::{Adapter, Image, PlanRenderer, Scene, SpatialIndex, UnderlayLayer};

/// Seuil d'écart par canal et part maximale de pixels différents entre deux GPU (REQ-11).
const THRESHOLD: u8 = 64;
const MAX_DIFFERENT: f64 = 0.01;

macro_rules! renderer {
    () => {
        renderer!(Adapter::Auto)
    };
    ($adapter:expr) => {
        match gpu::open($adapter) {
            Some(r) => r,
            None => return,
        }
    };
}

fn view(w: u32, h: u32) -> PlanView {
    PlanView {
        viewport: [w, h],
        grid: false,
        ..PlanView::default()
    }
}

/// Compare à l'image de référence `name` (ou l'écrit avec PLANCRAFT_UPDATE_REFERENCES=1).
fn reference(name: &str, img: &Image) {
    let path = format!("{}/tests/references/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence"))
        .expect("PNG de référence");
    let d = img.difference(&expected, THRESHOLD);
    if d > MAX_DIFFERENT {
        let out = std::env::temp_dir().join(format!("plancraft-{name}-obtenu.png"));
        std::fs::write(&out, img.to_png()).unwrap();
        panic!(
            "{name} : {:.2} % des pixels diffèrent de la référence (image obtenue : {})",
            d * 100.0,
            out.display()
        );
    }
}

fn dark(p: [u8; 4]) -> bool {
    p[0] < 128 && p[1] < 128 && p[2] < 128
}

fn white(p: [u8; 4]) -> bool {
    p[0] > 245 && p[1] > 245 && p[2] > 245
}

/// Nombre de pixels non blancs sur la colonne `x`, entre les lignes `y0` et `y1`.
fn inked(img: &Image, x: u32, y0: u32, y1: u32) -> u32 {
    (y0..y1).filter(|&y| !white(img.pixel(x, y))).count() as u32
}

/// Hauteur encrée sur la colonne `x` : du premier au dernier pixel non blanc.
fn span(img: &Image, x: u32) -> u32 {
    let ys: Vec<u32> = (0..img.height)
        .filter(|&y| !white(img.pixel(x, y)))
        .collect();
    ys.last().map_or(0, |l| l - ys[0] + 1)
}

/// Un pixel non blanc à moins de 6 px du point d'écran `s`.
fn ink_near(img: &Image, s: [f64; 2]) -> bool {
    let (x, y) = (s[0] as i64, s[1] as i64);
    (-6..=6).any(|d| {
        let yy = (y + d).clamp(0, i64::from(img.height) - 1) as u32;
        !white(img.pixel(x as u32, yy))
    })
}

/// Vue cadrée sur la maison d'essai.
fn house_view() -> PlanView {
    let mut v = view(480, 360);
    v.fit([-300.0, -300.0, 4300.0, 3300.0]);
    v
}

#[test]
fn req01_seul_le_niveau_actif() {
    let (rdc, etage) = (id(100), id(200));
    let scene = house(rdc, etage);
    let mut r = renderer!();
    let v = house_view();
    let img = r.render(&scene, &v, Some(rdc));
    reference("req01-rdc", &img);
    // Le mur de l'étage (y = 1 500, de x = -500 à 4 500) n'est pas dessiné au rez-de-chaussée.
    let s = v.to_screen([1000.0, 1500.0]);
    assert!(!ink_near(&img, s));
    let img = r.render(&scene, &v, Some(etage));
    assert!(ink_near(&img, s));
    // Le mur du rez-de-chaussée n'est pas dessiné à l'étage.
    assert!(!ink_near(&img, v.to_screen([2000.0, 0.0])));
}

#[test]
fn req02_epaisseur_reelle() {
    // Mur de 200 au 1:50, zoom 100 % : 4 mm à l'écran, plus le contour (0,5 mm papier).
    let lvl = id(1);
    let scene = Scene {
        items: vec![wall(
            1,
            lvl,
            [-2000.0, 0.0],
            [2000.0, 0.0],
            &[("plaster", 200.0)],
        )],
        ..Default::default()
    };
    let mut v = view(200, 200);
    v.center = [0.0, 0.0];
    let img = renderer!().render(&scene, &v, Some(lvl));
    let px = f64::from(span(&img, 100));
    let expected = (4.0 + 0.5) * PX_PER_MM;
    assert!(
        (px - expected).abs() <= 2.0,
        "{px} px, attendu {expected:.1}"
    );
}

#[test]
fn req03_hachure_par_materiau() {
    let lvl = id(1);
    let scene = Scene {
        items: vec![wall(
            1,
            lvl,
            [-1000.0, 0.0],
            [1000.0, 0.0],
            &[("masonry", 200.0), ("insulation", 100.0)],
        )],
        ..Default::default()
    };
    let mut v = view(320, 160);
    v.center = [0.0, 0.0];
    v.zoom = 4.0;
    let img = renderer!().render(&scene, &v, Some(lvl));
    reference("req03-hachures", &img);
    // Deux motifs distincts : angles opposés.
    let a = hatch::pattern("masonry").unwrap();
    let b = hatch::pattern("insulation").unwrap();
    assert_ne!(a.angle_deg, b.angle_deg);
    // Hachures présentes dans chaque couche (pixels encrés au milieu de chaque couche).
    for y_mm in [100.0, -100.0] {
        let row = v.to_screen([0.0, y_mm])[1] as u32;
        let marks = (60..260).filter(|&x| !white(img.pixel(x, row))).count();
        assert!(
            marks > 10,
            "couche à y = {y_mm} : {marks} pixels de hachure"
        );
    }
    // Sans hachures dans le style : la couche est vide au milieu.
    let mut v2 = v.clone();
    v2.style_id = "electricite".into();
    let img = renderer!().render(&scene, &v2, Some(lvl));
    let row = v.to_screen([0.0, 100.0])[1] as u32;
    assert_eq!((60..260).filter(|&x| !white(img.pixel(x, row))).count(), 0);
}

#[test]
fn req04_style_electricite() {
    let (rdc, etage) = (id(100), id(200));
    let scene = house(rdc, etage);
    let mut v = house_view();
    v.style_id = "electricite".into();
    let img = renderer!().render(&scene, &v, Some(rdc));
    reference("req04-electricite", &img);
    // Murs en gris clair : aucun pixel sombre sur le contour du mur du bas.
    let s = v.to_screen([2000.0, 100.0]);
    let column: Vec<[u8; 4]> = (s[1] as u32 - 6..s[1] as u32 + 6)
        .map(|y| img.pixel(s[0] as u32 + 60, y))
        .collect();
    assert!(column.iter().all(|p| !dark(*p)), "{column:?}");
    assert!(column.iter().any(|p| !white(*p)));
    // Symbole électrique en noir : le haut du cercle de la prise (r = 120 autour de 2000, 600).
    let s = v.to_screen([2000.0, 720.0]);
    let around = (s[1] as u32 - 2..=s[1] as u32 + 2).any(|y| dark(img.pixel(s[0] as u32, y)));
    assert!(around);
    assert_eq!(
        style("electricite").unwrap().category("electrical").color,
        [0, 0, 0, 255]
    );
}

#[test]
fn req05_epaisseur_de_trait_papier() {
    // Une prise (trait 0,25 mm papier dans le style standard) au 1:50 puis au 1:100, zoom
    // ajusté pour le même grossissement papier : même épaisseur à l'écran.
    let lvl = id(1);
    let scene = Scene {
        items: vec![plancraft_render::Item {
            category: "furniture".into(),
            ..wall(1, lvl, [0.0, 0.0], [1.0, 0.0], &[])
        }],
        ..Default::default()
    };
    let mut r = renderer!();
    let mut line = |scale: u32| {
        let mut v = view(200, 200);
        v.scale = scale;
        v.zoom = 8.0;
        let mut s = scene.clone();
        let len = f64::from(scale) * 30.0;
        s.items[0].shape = plancraft_render::Shape::Polyline(vec![[-len, 0.0], [len, 0.0]]);
        v.center = [0.0, 0.0];
        let img = r.render(&s, &v, Some(lvl));
        inked(&img, 100, 0, 200)
    };
    let (a, b) = (line(50), line(100));
    assert!(a.abs_diff(b) <= 1, "1:50 : {a} px, 1:100 : {b} px");
    // 0,18 mm papier × 8 = 1,44 mm à l'écran ≈ 5,4 px.
    assert!((4..=7).contains(&a), "{a}");
}

#[test]
fn req10_grille_adaptee_au_zoom() {
    let mut v = view(300, 300);
    v.grid = true;
    v.center = [0.0, 0.0];
    let scene = Scene::default();
    let mut r = renderer!();
    let spacing = |v: &PlanView, r: &mut PlanRenderer| {
        let img = r.render(&scene, v, None);
        // Colonnes de grille sur la ligne du milieu (une ligne marquée par pas).
        let marks: Vec<u32> = (0..300)
            .filter(|&x| !white(img.pixel(x, 7)) && white(img.pixel(x.saturating_sub(1), 7)))
            .collect();
        let gaps: Vec<u32> = marks.windows(2).map(|w| w[1] - w[0]).collect();
        *gaps.iter().min().expect("au moins deux lignes de grille")
    };
    let a = spacing(&v, &mut r);
    assert!(a >= 11, "écart {a} px");
    v.zoom_at(10.0, [0.0, 0.0]);
    let b = spacing(&v, &mut r);
    // Zoom × 10, pas / 10 : même écart à l'écran.
    assert!(a.abs_diff(b) <= 1, "{a} px puis {b} px");
}

#[test]
fn req12_rendu_logiciel() {
    let mut r = renderer!(Adapter::Software);
    assert!(r.gpu().is_software(), "{}", r.gpu().describe());
    let (rdc, etage) = (id(100), id(200));
    let img = r.render(&house(rdc, etage), &house_view(), Some(rdc));
    reference("req01-rdc", &img);
}

#[test]
fn cache_du_pavage_garde_au_zoom() {
    let (rdc, etage) = (id(100), id(200));
    let mut scene = house(rdc, etage);
    let mut r = renderer!();
    let mut v = house_view();
    r.render(&scene, &v, Some(rdc));
    v.zoom_at(2.0, [100.0, 100.0]);
    v.center[0] += 300.0;
    r.render(&scene, &v, Some(rdc));
    assert_eq!(
        r.tessellations, 1,
        "zoom et déplacement ne refont pas le pavage"
    );
    // Objet modifié (version) ou échelle changée : nouveau pavage.
    scene.items[0].version += 1;
    r.render(&scene, &v, Some(rdc));
    v.scale = 100;
    r.render(&scene, &v, Some(rdc));
    assert_eq!(r.tessellations, 3);
}

/// #674 : à l'écran, la même vue du même plan reprend l'image déjà dessinée, identique ; tout
/// changement visible la refait.
#[test]
fn image_a_l_ecran_reprise() {
    let (rdc, etage) = (id(100), id(200));
    let mut scene = house(rdc, etage);
    let mut r = renderer!();
    let mut v = house_view();
    let first = r.render_still(&scene, &v, Some(rdc), None, &[]);
    assert_eq!(first, r.render_full(&scene, &v, Some(rdc), None, &[]));
    assert_eq!(first, r.render_still(&scene, &v, Some(rdc), None, &[]));
    assert_eq!(r.stills, 1);
    // Un objet d'un autre niveau ne se voit pas.
    let other = scene
        .items
        .iter()
        .position(|i| i.level_id == etage)
        .unwrap();
    scene.items[other].version += 1;
    r.render_still(&scene, &v, Some(rdc), None, &[]);
    assert_eq!(r.stills, 1);
    // Niveau fantôme, objet, vue, niveau affiché, langue.
    r.render_still(&scene, &v, Some(rdc), Some(etage), &[]);
    assert_eq!(r.stills, 2);
    scene.items[other].version += 1;
    r.render_still(&scene, &v, Some(rdc), Some(etage), &[]);
    assert_eq!(r.stills, 3);
    v.center[0] += 300.0;
    let moved = r.render_still(&scene, &v, Some(rdc), None, &[]);
    assert_ne!(first, moved);
    let shown = scene.items.iter().position(|i| i.level_id == rdc).unwrap();
    scene.items[shown].version += 1;
    r.render_still(&scene, &v, Some(rdc), None, &[]);
    r.render_still(&scene, &v, Some(etage), None, &[]);
    assert_eq!(r.stills, 6);
    r.invalidate();
    r.render_still(&scene, &v, Some(etage), None, &[]);
    assert_eq!(r.stills, 7);
    // Taille, style, catégorie, phase et calque de fond : l'image est celle d'un dessin neuf.
    let mut check = |scene: &Scene, v: &PlanView, layers: &[UnderlayLayer<'_>], what: &str| {
        let before = r.stills;
        let still = r.render_still(scene, v, Some(etage), None, layers);
        assert_eq!(r.stills, before + 1, "{what}");
        let full = r.render_full(scene, v, Some(etage), None, layers);
        assert_eq!(still, full, "{what}");
        r.render_still(scene, v, Some(etage), None, layers);
        assert_eq!(r.stills, before + 1, "{what}, reprise");
    };
    v.viewport = [500, 360];
    check(&scene, &v, &[], "taille");
    v.style_id = "electricite".into();
    check(&scene, &v, &[], "style");
    scene.items[other].category = "cabinet_wall".into();
    check(&scene, &v, &[], "catégorie");
    scene.items[other].stroke = !scene.items[other].stroke;
    check(&scene, &v, &[], "contour");
    let look = plancraft_render::scene::PhaseLook {
        color: [200, 0, 0, 255],
        dash: plancraft_commands::view::Dash::Solid,
        hatch: plancraft_model::PhaseHatch::Solid,
    };
    scene.phase_looks.insert("demolished".into(), look);
    check(&scene, &v, &[], "phase");
    let raster = plancraft_io::underlay::Raster {
        width: 10,
        height: 10,
        rgba: [255, 0, 0, 255].repeat(100),
    };
    let bytes = plancraft_io::underlay::encode_image(&raster, plancraft_io::underlay::Kind::Png);
    let mut underlay: plancraft_model::Underlay = serde_json::from_value(serde_json::json!({
        "id": id(900), "asset_id": "fond", "width_px": 10, "height_px": 10,
        "mm_per_px": 100.0, "offset": [500.0, 2000.0], "opacity": 1.0,
    }))
    .unwrap();
    for opacity in [1.0, 0.5] {
        underlay.opacity = opacity;
        let layer = UnderlayLayer {
            underlay: &underlay,
            bytes: &bytes,
        };
        check(&scene, &v, &[layer], "calque de fond");
    }
    check(&scene, &v, &[], "calque de fond retiré");
}

#[test]
fn req14_index_spatial() {
    // 100 000 murs courts en grille : survol en moins d'une milliseconde.
    let lvl = id(1);
    let mut items = Vec::with_capacity(100_000);
    for i in 0..100_000u128 {
        let (x, y) = ((i % 316) as f64 * 1000.0, (i / 316) as f64 * 1000.0);
        items.push(wall(
            i + 1,
            lvl,
            [x, y],
            [x + 600.0, y],
            &[("masonry", 200.0)],
        ));
    }
    let scene = Scene {
        items,
        ..Default::default()
    };
    let index = SpatialIndex::new(&scene, 0..scene.items.len());
    let start = Instant::now();
    let mut found = 0;
    for i in 0..1000u32 {
        let (x, y) = (
            f64::from(i % 300) * 1000.0 + 300.0,
            f64::from(i / 300) * 1000.0,
        );
        if let Some(k) = index.pick(&scene, [x, y], 10.0) {
            assert_eq!(scene.items[k].bbox()[0], x - 300.0);
            found += 1;
        }
    }
    let per_pick = start.elapsed().as_secs_f64() / 1000.0;
    assert_eq!(found, 1000);
    assert!(per_pick < 1e-3, "{:.3} ms par survol", per_pick * 1e3);
    // Partie visible : seulement les murs de la fenêtre.
    let visible = index.visible([0.0, 0.0, 2500.0, 2500.0]);
    assert_eq!(visible.len(), 9);
    // Rien sous un point vide.
    assert_eq!(index.pick(&scene, [800.0, 500.0], 10.0), None);
}

#[test]
fn req14_image_independante_de_la_taille_du_projet() {
    // Même fenêtre sur 2 500 puis 40 000 murs : seules les tuiles visibles sont dessinées.
    let lvl = id(1);
    let grid = |n: u128| Scene {
        items: (0..n)
            .map(|i| {
                let (x, y) = ((i % 200) as f64 * 1000.0, (i / 200) as f64 * 1000.0);
                wall(i, lvl, [x, y], [x + 600.0, y], &[("masonry", 200.0)])
            })
            .collect(),
        ..Default::default()
    };
    let mut v = view(400, 300);
    v.center = [5000.0, 5000.0];
    let mut r = renderer!();
    let small = r.render(&grid(2_500), &v, Some(lvl));
    let drawn_small = r.drawn_indices;
    let big = r.render(&grid(40_000), &v, Some(lvl));
    assert_eq!(r.drawn_indices, drawn_small);
    assert!(small.difference(&big, 0) == 0.0);
    // Tout le projet : bien plus d'indices.
    v.fit([0.0, 0.0, 200_000.0, 200_000.0]);
    r.render(&grid(40_000), &v, Some(lvl));
    assert!(
        r.drawn_indices > 10 * drawn_small,
        "{} / {drawn_small}",
        r.drawn_indices
    );
}

/// Une ligne ou un polygone démesuré se dessine sans détailler ses tirets ni ses hachures, qui
/// épuiseraient la mémoire.
#[test]
fn trace_demesure_borne() {
    use plancraft_render::mesh::dashes;
    assert_eq!(dashes(&[[0.0, 0.0], [1000.0, 0.0]], 75.0, 25.0).len(), 10);
    for far in [1.6e11, f64::INFINITY, f64::NAN] {
        assert_eq!(dashes(&[[0.0, 0.0], [far, 4e10]], 300.0, 75.0).len(), 1);
    }
    let square = [[0.0, 0.0], [1.6e11, 0.0], [1.6e11, 1.6e11], [0.0, 1.6e11]];
    assert!(hatch::lines(&square, 45.0, 60.0).is_empty());
}
