//! Objets de bibliothèque (S14.4/REQ-04) : symbole de plan dans l'emprise de l'objet, au calque
//! de l'objet ; modèle 3D à l'échelle, tourné et posé à son altitude.
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! library_objects`.

mod gpu;

use plancraft_commands::view::PlanView;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{library, object};
use plancraft_geom::view3d::Camera3;
use plancraft_model::{PlacedObject, Project, ProjectId, Timestamp, Wall, WallAlignment};
use plancraft_render::model3d::scene_3d;
use plancraft_render::{plan_scene, Adapter, Image, Shape};

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

fn wall(n: u128, a: [f64; 2], b: [f64; 2]) -> Wall {
    Wall {
        id: id(n),
        start: a,
        end: b,
        thickness: 200.0,
        height: 2700.0,
        alignment: WallAlignment::Center,
        walltype_id: None,
        reference: None,
        category: Default::default(),
        linings: Vec::new(),
        openings: Vec::new(),
        shape: None,
        niches: Vec::new(),
        contact: Default::default(),
        photos: Vec::new(),
    }
}

fn placed(n: u128, item_id: &str, point: [f64; 2], rotation_deg: f64) -> PlacedObject {
    let item = library::item(item_id).unwrap();
    PlacedObject {
        id: id(n),
        item_id: item_id.into(),
        point,
        elevation: item.elevation,
        rotation_deg,
        size: item.size,
        wall: None,
    }
}

/// Pièce 6000 × 4000 meublée : lit, chevets, canapé tourné, table et chaises, WC, lavabo,
/// applique.
fn project() -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Bibliothèque",
        "FR",
        None,
        Timestamp("2026-12-15T00:00:00Z".into()),
    );
    let pts = [
        [-100.0, -100.0],
        [6100.0, -100.0],
        [6100.0, 4100.0],
        [-100.0, 4100.0],
    ];
    let level = &mut p.levels[0];
    for i in 0..4 {
        level
            .walls
            .push(wall(10 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    level.objects = vec![
        placed(100, "bed-double", [1200.0, 3000.0], 180.0),
        placed(101, "nightstand", [200.0, 3750.0], 180.0),
        placed(102, "nightstand", [2200.0, 3750.0], 180.0),
        placed(103, "sofa-3", [4600.0, 2900.0], 90.0),
        placed(104, "dining-table-6", [3000.0, 1100.0], 0.0),
        placed(105, "wc", [5600.0, 500.0], 90.0),
        placed(106, "wall-lamp", [1200.0, 80.0], 0.0),
    ];
    p
}

fn bbox(points: impl Iterator<Item = [f64; 2]>) -> [f64; 4] {
    points.fold(
        [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        |[a, b, c, d], q| [a.min(q[0]), b.min(q[1]), c.max(q[0]), d.max(q[1])],
    )
}

/// REQ-04 : chaque objet a un symbole de plan, dans son emprise, au calque de l'objet.
#[test]
fn req04_symbole_dans_l_emprise() {
    let p = project();
    let scene = plan_scene(&p);
    for o in &p.levels[0].objects {
        let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == o.id).collect();
        assert!(!items.is_empty(), "{}", o.item_id);
        let kind = library::item(&o.item_id).unwrap().layer.kind();
        assert!(items.iter().all(|i| i.category == kind), "{}", o.item_id);
        let got = bbox(items.iter().flat_map(|i| match &i.shape {
            Shape::Polyline(q) | Shape::Polygon(q) => q.clone(),
        }));
        let fp = bbox(object::footprint(o).into_iter());
        for k in 0..2 {
            assert!(got[k] >= fp[k] - 1.0, "{} {got:?} {fp:?}", o.item_id);
            assert!(
                got[k + 2] <= fp[k + 2] + 1.0,
                "{} {got:?} {fp:?}",
                o.item_id
            );
        }
    }
    let wc = scene.items.iter().find(|i| i.object_id == id(105)).unwrap();
    assert_eq!(wc.category, "plumbing");
}

/// REQ-04 : le modèle 3D remplit la boîte de l'objet (taille, rotation, altitude).
#[test]
fn req04_modele_3d_a_l_echelle() {
    let mut p = project();
    // Canapé agrandi et applique en hauteur.
    p.levels[0].objects[3].size[0] *= 1.5;
    let s = scene_3d(&p, &View3d::default());
    for o in &p.levels[0].objects {
        let parts: Vec<_> = s.parts.iter().filter(|q| q.object_id == o.id).collect();
        assert!(!parts.is_empty(), "{}", o.item_id);
        assert!(parts
            .iter()
            .all(|q| q.category == "furniture" && q.rgba.is_some()));
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for b in parts.iter().map(|q| q.bbox()) {
            for k in 0..3 {
                lo[k] = lo[k].min(b[0][k]);
                hi[k] = hi[k].max(b[1][k]);
            }
        }
        // Dans la boîte de l'objet, et la remplissant presque (un modèle peut être un peu plus
        // petit que sa taille déclarée : WC, vasques arrondies).
        let fp = bbox(object::footprint(o).into_iter());
        let (want, z) = (
            [fp[0], fp[1], fp[2], fp[3]],
            [o.elevation, o.elevation + o.size[2]],
        );
        for (k, (a, b)) in [(want[0], want[2]), (want[1], want[3]), (z[0], z[1])]
            .into_iter()
            .enumerate()
        {
            assert!(
                lo[k] >= a - 1.0 && hi[k] <= b + 1.0,
                "{} {lo:?} {hi:?}",
                o.item_id
            );
            assert!(
                hi[k] - lo[k] >= 0.8 * (b - a),
                "{} {lo:?} {hi:?}",
                o.item_id
            );
        }
    }
}

macro_rules! renderer {
    () => {
        match gpu::open(Adapter::Auto) {
            Some(r) => r,
            None => return,
        }
    };
}

fn reference(img: &Image, name: &str) {
    let path = format!("{}/tests/references/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    if d > 0.01 {
        let out = std::env::temp_dir().join(format!("plancraft-{name}-obtenu.png"));
        std::fs::write(&out, img.to_png()).unwrap();
        panic!(
            "{name} : {:.2} % des pixels diffèrent (image obtenue : {})",
            d * 100.0,
            out.display()
        );
    }
}

/// REQ-04 : images de référence du plan et de la vue 3D d'une pièce meublée.
#[test]
fn s14_4_piece_meublee() {
    let p = project();
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [900, 640],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 6300.0, 4300.0]);
    let img = r.render(&plan_scene(&p), &v, Some(id(2)));
    reference(&img, "s14-4-plan");
    let cam = Camera3 {
        position: [3000.0, -2600.0, 8200.0],
        target: [3000.0, 2300.0, 0.0],
        fov_deg: 50.0,
    };
    let img = r.render_3d_with(&p, &View3d::default(), &cam, [640, 480], false);
    reference(&img, "s14-4-3d");
}
