//! Meubles de cuisine (S10.1) : contours en plan (meubles hauts en tireté), caissons et façades
//! générés en 3D ; un mur de 3,47 m garni de meubles bas puis hauts.
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! kitchen_render`.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::PlanView;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{kitchen, Env, Workspace};
use plancraft_geom::view3d::Camera3;
use plancraft_model::{CabinetKind, Project};
use plancraft_render::model3d::scene_3d;
use plancraft_render::{plan_scene, Adapter, Image};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
}

/// Cuisine 3470 × 2500 : le mur du bas garni de meubles bas puis de meubles hauts (modules et
/// fileur), une colonne sur le mur de gauche.
fn cuisine() -> Project {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, input: Value, ws: &mut Workspace| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Cuisine"}), &mut ws)["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id;
    let walls = run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[-100, -100], [3570, -100], [3570, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
        &mut ws,
    )["wall_ids"]
        .clone();
    for kind in ["base", "wall"] {
        let out = run(
            "kitchen.run.create",
            json!({"doc": doc, "wall_id": walls[0], "side": "left", "from": 100, "to": 3570, "kind": kind}),
            &mut ws,
        );
        assert_eq!(out["warnings"], json!([]));
        assert_eq!(out["fillers"].as_array().unwrap().len(), 1, "{out}");
    }
    run(
        "kitchen.cabinet.place",
        json!({"doc": doc, "level_id": l0, "kind": "tall", "width_mm": 600, "point": [300, 1600]}),
        &mut ws,
    );
    ws.docs[&doc].project.clone()
}

/// Plan : un contour par meuble, `cabinet_wall` pour les meubles hauts ; 3D : caisson dans
/// l'emprise et à la hauteur du meuble.
#[test]
fn s10_1_plan_et_3d() {
    let p = cuisine();
    let scene = plan_scene(&p);
    let s3 = scene_3d(&p, &View3d::default());
    for c in &p.levels[0].cabinets {
        let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == c.id).collect();
        assert!(!items.is_empty());
        let want = if c.kind == CabinetKind::Wall || c.elevation > 0.0 {
            "cabinet_wall"
        } else {
            "cabinet"
        };
        assert!(items.iter().all(|i| i.category == want), "{:?}", c.kind);
        let parts: Vec<_> = s3.parts.iter().filter(|q| q.object_id == c.id).collect();
        assert!(!parts.is_empty());
        let fp = kitchen::footprint(c);
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for b in parts.iter().map(|q| q.bbox()) {
            for k in 0..3 {
                lo[k] = lo[k].min(b[0][k]);
                hi[k] = hi[k].max(b[1][k]);
            }
        }
        let xs = fp.iter().map(|q| q[0]);
        let ys = fp.iter().map(|q| q[1]);
        let (x0, x1) = (
            xs.clone().fold(f64::MAX, f64::min),
            xs.fold(f64::MIN, f64::max),
        );
        let (y0, y1) = (
            ys.clone().fold(f64::MAX, f64::min),
            ys.fold(f64::MIN, f64::max),
        );
        assert!(lo[0] >= x0 - 1.0 && hi[0] <= x1 + 1.0);
        assert!(lo[1] >= y0 - 1.0 && hi[1] <= y1 + 1.0);
        assert!((lo[2] - c.elevation).abs() < 1.0, "{:?}", c.kind);
        assert!((hi[2] - c.elevation - c.height).abs() < 1.0);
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

/// Un meuble bas rehaussé passe en tireté sans bouger en plan : l'écran suit, au lieu de garder
/// le trait déjà pavé.
#[test]
fn meuble_rehausse_redessine() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, input: Value, ws: &mut Workspace| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Cuisine"}), &mut ws)["doc"].clone();
    let id = doc.as_str().unwrap().to_owned();
    let level = ws.docs[&id].project.levels[0].id;
    let cabinet = run(
        "kitchen.cabinet.place",
        json!({"doc": doc, "level_id": level, "kind": "base", "width_mm": 600, "point": [4000, 4000]}),
        &mut ws,
    )["cabinet_id"]
        .clone();
    let frame = |r: &mut plancraft_render::PlanRenderer, ws: &Workspace| {
        plancraft_render::interactive::plan_frame(r, ws, &id, "plan", [400, 400])
            .unwrap()
            .image
    };
    let mut r = renderer!();
    let low = frame(&mut r, &ws);
    run(
        "kitchen.cabinet.update",
        json!({"doc": doc, "cabinet_id": cabinet, "elevation": 1400}),
        &mut ws,
    );
    let high = frame(&mut r, &ws);
    assert!(low != high, "le trait n'a pas changé");
    r.invalidate();
    assert!(high == frame(&mut r, &ws));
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

/// Vérification de la story : images de référence du plan et de la vue 3D.
#[test]
fn s10_1_cuisine() {
    let p = cuisine();
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [760, 600],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 3800.0, 2800.0]);
    let img = r.render(&plan_scene(&p), &v, Some(p.levels[0].id));
    reference(&img, "s10-1-plan");
    let cam = Camera3 {
        position: [2600.0, 2300.0, 2000.0],
        target: [1500.0, 0.0, 1000.0],
        fov_deg: 70.0,
    };
    let img = r.render_3d_with(&p, &View3d::default(), &cam, [640, 480], false);
    reference(&img, "s10-1-3d");
}

/// Cuisine en L (S10.2) : meubles bas sur les murs du bas et de gauche, plan de travail continu,
/// évier et plaque percés, crédence jusqu'aux meubles hauts.
fn cuisine_l() -> Project {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, input: Value, ws: &mut Workspace| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Cuisine en L"}), &mut ws)["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id;
    let walls = run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[-100, -100], [3570, -100], [3570, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
        &mut ws,
    )["wall_ids"]
        .clone();
    let mut ids = Vec::new();
    for (wall, kind, from, to) in [
        (0, "base", 100.0, 2500.0),
        (0, "wall", 100.0, 2500.0),
        (3, "base", 200.0, 2000.0),
    ] {
        let out = run(
            "kitchen.run.create",
            json!({"doc": doc, "wall_id": walls[wall], "side": "left", "from": from, "to": to, "kind": kind}),
            &mut ws,
        );
        if kind == "base" {
            ids.extend(out["cabinet_ids"].as_array().unwrap().iter().cloned());
        }
    }
    let wt = run(
        "kitchen.worktop.create",
        json!({"doc": doc, "cabinet_ids": ids, "side_overhangs": [0, 20]}),
        &mut ws,
    )["worktop_id"]
        .clone();
    run(
        "kitchen.cutout.add",
        json!({"doc": doc, "worktop_id": wt, "kind": "sink", "center": [1500, 320], "width": 800, "depth": 450}),
        &mut ws,
    );
    run(
        "kitchen.cutout.add",
        json!({"doc": doc, "worktop_id": wt, "kind": "hob", "center": [320, 1500], "width": 560, "depth": 490}),
        &mut ws,
    );
    run(
        "kitchen.backsplash.create",
        json!({"doc": doc, "worktop_id": wt}),
        &mut ws,
    );
    ws.docs[&doc].project.clone()
}

/// S10.2 : contour, découpes et joint en plan ; dalle entre le dessus des meubles et le dessus
/// du plan, crédence au-dessus, en 3D.
#[test]
fn s10_2_plan_de_travail() {
    let p = cuisine_l();
    let w = &p.levels[0].worktops[0];
    let scene = plan_scene(&p);
    let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == w.id).collect();
    assert!(items.iter().any(|i| i.category == "worktop"));
    assert_eq!(
        items
            .iter()
            .filter(|i| i.category == "worktop_joint")
            .count(),
        1
    );
    let s3 = scene_3d(&p, &View3d::default());
    let parts: Vec<_> = s3.parts.iter().filter(|q| q.object_id == w.id).collect();
    assert_eq!(parts.len(), 2, "dalle et crédence");
    let slab = parts[0].bbox();
    assert!((slab[0][2] - 870.0).abs() < 0.5 && (slab[1][2] - 908.0).abs() < 0.5);
    let panel = parts[1].bbox();
    assert!((panel[0][2] - 908.0).abs() < 0.5 && (panel[1][2] - 1450.0).abs() < 0.5);
}

/// Vérification de la story S10.2 : images de référence du plan et de la vue 3D.
#[test]
fn s10_2_cuisine_en_l() {
    let p = cuisine_l();
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [760, 600],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 3800.0, 2800.0]);
    let img = r.render(&plan_scene(&p), &v, Some(p.levels[0].id));
    reference(&img, "s10-2-plan");
    let cam = Camera3 {
        position: [2900.0, 2300.0, 2200.0],
        target: [700.0, 500.0, 800.0],
        fov_deg: 70.0,
    };
    let img = r.render_3d_with(&p, &View3d::default(), &cam, [640, 480], false);
    reference(&img, "s10-2-3d");
}

/// Cuisine équipée (S10.3) : linéaire bas et hauts sur le mur du bas, plan de travail, évier et
/// plaque posés sur le plan, lave-vaisselle encastré, réfrigérateur debout contre le mur de
/// droite, hotte au-dessus de la plaque.
fn cuisine_equipee() -> Project {
    equipee(false)
}

/// Cuisine équipée ; `services` : points électriques et d'eau créés, prises de plan de travail
/// et élévations de cuisine (S10.4).
fn equipee(services: bool) -> Project {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, input: Value, ws: &mut Workspace| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Cuisine équipée"}), &mut ws)["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id;
    let walls = run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[-100, -100], [3570, -100], [3570, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
        &mut ws,
    )["wall_ids"]
        .clone();
    let base = run(
        "kitchen.run.create",
        json!({"doc": doc, "wall_id": walls[0], "side": "left", "from": 100, "to": 2500, "kind": "base", "preferred_widths": [600]}),
        &mut ws,
    )["cabinet_ids"]
        .clone();
    run(
        "kitchen.run.create",
        json!({"doc": doc, "wall_id": walls[0], "side": "left", "from": 100, "to": 1300, "kind": "wall", "preferred_widths": [600]}),
        &mut ws,
    );
    let wt = run(
        "kitchen.worktop.create",
        json!({"doc": doc, "cabinet_ids": base}),
        &mut ws,
    )["worktop_id"]
        .clone();
    for (kind, x) in [("sink", 900), ("hob", 2100)] {
        run(
            "kitchen.appliance.place",
            json!({"doc": doc, "kind": kind, "worktop_id": wt, "point": [x, 310]}),
            &mut ws,
        );
    }
    run(
        "kitchen.appliance.place",
        json!({"doc": doc, "kind": "dishwasher", "host_cabinet_id": base[0]}),
        &mut ws,
    );
    run(
        "kitchen.appliance.place",
        json!({"doc": doc, "kind": "hood", "level_id": l0, "point": [2100, 250]}),
        &mut ws,
    );
    run(
        "kitchen.appliance.place",
        json!({"doc": doc, "kind": "fridge", "level_id": l0, "point": [3145, 1500], "rotation_deg": 90}),
        &mut ws,
    );
    if services {
        run(
            "kitchen.services.sync",
            json!({"doc": doc, "level_id": l0, "create": true, "worktop_outlets": 2}),
            &mut ws,
        );
        run(
            "kitchen.elevations",
            json!({"doc": doc, "level_id": l0}),
            &mut ws,
        );
    }
    ws.docs[&doc].project.clone()
}

/// S10.3 : appareils hors plan dessinés en plan, plaque et évier par leur découpe ; pavés à la
/// bonne hauteur en 3D.
#[test]
fn s10_3_electromenager() {
    use plancraft_model::ApplianceKind;
    let p = cuisine_equipee();
    let level = &p.levels[0];
    let scene = plan_scene(&p);
    let s3 = scene_3d(&p, &View3d::default());
    for a in &level.appliances {
        let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == a.id).collect();
        assert_eq!(items.is_empty(), a.worktop_id.is_some(), "{:?}", a.kind);
        let part = s3.parts.iter().find(|q| q.object_id == a.id).unwrap();
        let b = part.bbox();
        match a.kind {
            ApplianceKind::Fridge => {
                assert!(b[0][2].abs() < 0.5 && (b[1][2] - 1850.0).abs() < 0.5);
            }
            ApplianceKind::Hood => {
                assert!(items.iter().all(|i| i.category == "appliance_wall"));
                assert!((b[0][2] - 1650.0).abs() < 0.5);
            }
            ApplianceKind::Hob => assert!((b[0][2] - 908.0).abs() < 0.5),
            _ => {}
        }
    }
}

/// Vérification de la story S10.3 : images de référence du plan et de la vue 3D.
#[test]
fn s10_3_cuisine_equipee() {
    let p = cuisine_equipee();
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [760, 600],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 3800.0, 2800.0]);
    let img = r.render(&plan_scene(&p), &v, Some(p.levels[0].id));
    reference(&img, "s10-3-plan");
    let cam = Camera3 {
        position: [1700.0, 2400.0, 2100.0],
        target: [1700.0, 300.0, 900.0],
        fov_deg: 70.0,
    };
    let img = r.render_3d_with(&p, &View3d::default(), &cam, [640, 480], false);
    reference(&img, "s10-3-3d");
}

/// Vérification de la story S10.4 : élévation cotée du mur de l'évier, avec les prises, les
/// sorties et les arrivées d'eau reportées et cotées.
#[test]
fn s10_4_elevation_cuisine() {
    let p = equipee(true);
    let e = p
        .elevations
        .iter()
        .find(|e| e.wall_id == Some(p.levels[0].walls[0].id))
        .expect("élévation du mur de l'évier");
    let (scene, bbox) = plancraft_render::elevation::elevation_scene(&p, e).unwrap();
    // Chaque point de service du mur a sa cote de hauteur.
    let dims = plancraft_commands::dimension::compute(
        &p,
        plancraft_commands::dimension::Target::Elevation(e.id),
    )
    .unwrap();
    let service = dims
        .dimensions
        .iter()
        .filter(|d| d.kind == plancraft_geom::dimension::DimensionKind::ServiceHeight)
        .count();
    assert!(service >= 4, "{service}");
    assert!(dims.dimensions.iter().any(|d| d.kind
        == plancraft_geom::dimension::DimensionKind::ServiceHeight
        && (d.value - 1100.0).abs() < 0.5));
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [1200, 700],
        grid: false,
        scale: e.scale,
        level_id: Some(e.id),
        ..PlanView::default()
    };
    let m = 400.0;
    v.fit([bbox[0] - m, bbox[1] - m, bbox[2] + m, bbox[3] + m]);
    let img = r.render(&scene, &v, Some(e.id));
    reference(&img, "s10-4-elevation");
}
