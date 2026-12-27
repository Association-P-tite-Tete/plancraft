//! Tests de la story S14.22 : exports et rendus dans le navigateur.
//!
//! Le navigateur passe par le même registre que le bureau ; ses images viennent du rendu
//! logiciel ([`plancraft_render::soft`]), comparé ici à celui du GPU.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::PlanView;
use plancraft_commands::{Env, Workspace};
use plancraft_render::command::{registry, DESKTOP_ONLY};
use plancraft_render::soft::SoftRenderer;
use plancraft_render::{plan_scene, Adapter, Image};
use serde_json::json;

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

/// Maison de référence : deux pièces, une porte, une fenêtre, une cloison.
fn maison() -> (Workspace, String) {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute(
            "project.new",
            json!({"name": "Maison", "country": "FR"}),
            &mut ws,
        )
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id.to_string();
    let mut run = |name: &str, input: serde_json::Value| {
        reg.execute(name, input, &mut ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let walls = run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[0, 0], [9000, 0], [9000, 7000], [0, 7000]],
               "closed": true, "thickness": 200}),
    );
    run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[4000, 0], [4000, 7000]], "thickness": 100}),
    );
    run(
        "door.place",
        json!({"doc": doc, "wall_id": walls["wall_ids"][0], "kind": "swing", "offset": 1000,
               "width": 900, "height": 2100}),
    );
    run(
        "window.place",
        json!({"doc": doc, "wall_id": walls["wall_ids"][1], "offset": 2000, "width": 1200,
               "height": 1250, "sill": 950, "kind": "double"}),
    );
    (ws, doc)
}

/// Part des pixels dont un canal diffère de plus de `tol`.
fn diff_ratio(a: &Image, b: &Image, tol: u8) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let bad = a
        .rgba
        .chunks_exact(4)
        .zip(b.rgba.chunks_exact(4))
        .filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > tol))
        .count();
    bad as f64 / (a.width * a.height) as f64
}

fn plan_view(ws: &Workspace, doc: &str, size: [u32; 2]) -> (plancraft_render::Scene, PlanView) {
    let p = &ws.docs[doc].project;
    let scene = plan_scene(p);
    let mut v = PlanView {
        level_id: Some(p.levels[0].id),
        scale: 50,
        grid: false,
        viewport: size,
        ..PlanView::default()
    };
    v.fit([-500.0, -500.0, 9500.0, 7500.0]);
    (scene, v)
}

#[test]
fn req04_req05_image_logicielle_proche_du_gpu() {
    let (ws, doc) = maison();
    let (scene, v) = plan_view(&ws, &doc, [1600, 1200]);
    let level = v.level_id;
    let soft = SoftRenderer::new().render_full(&scene, &v, level, None, &[]);
    assert_eq!((soft.width, soft.height), (1600, 1200));
    // Image non vide : des pixels sombres (murs) sur fond blanc.
    assert!(soft.rgba.chunks_exact(4).any(|p| p[0] < 80));
    let png = soft.to_png();
    assert!(Image::from_png(&png).is_ok());
    let Some(mut gpu) = gpu::open(Adapter::Software) else {
        return;
    };
    let reference = gpu.render_full(&scene, &v, level, None, &[]);
    // Mêmes maillages, même motif d'échantillons : en pratique, images identiques.
    let ratio = diff_ratio(&soft, &reference, 40);
    assert!(
        ratio < 0.02,
        "écart au rendu du GPU : {:.2} % des pixels",
        ratio * 100.0
    );
}

#[test]
fn req04_grille_et_fond_transparent() {
    let (ws, doc) = maison();
    let (scene, mut v) = plan_view(&ws, &doc, [400, 300]);
    v.grid = true;
    let mut r = SoftRenderer::new();
    r.set_background(Some([0.0, 0.0, 0.0, 0.0]));
    let img = r.render_full(&scene, &v, v.level_id, None, &[]);
    assert!(
        img.rgba.chunks_exact(4).any(|p| p[3] == 0),
        "fond transparent"
    );
    assert!(
        img.rgba.chunks_exact(4).any(|p| p[3] == 255),
        "traits opaques"
    );
}

#[test]
fn req08_liste_du_bureau_complete_dans_le_navigateur() {
    assert_eq!(
        DESKTOP_ONLY,
        [
            "export.print3d",
            "render.image",
            "render.panorama",
            "render.realistic",
            "sun.study"
        ]
    );
    let names = registry().names();
    for n in [
        "export.pdf",
        "export.dxf",
        "view.export",
        "view.render",
        "proposal.preview",
        "variant.compare",
        "visit.report",
        "dossier.generate",
        "view.app",
        "view.plan.pick",
    ] {
        assert!(names.contains(&n), "{n}");
    }
}

#[test]
fn req10_image_trop_grande_pour_le_navigateur() {
    use plancraft_render::export::check_side;
    assert!(
        check_side([10_000, 10_000], false).is_ok(),
        "bureau : 16 384 px permis"
    );
    let e = check_side([10_000, 10_000], true).unwrap_err();
    assert_eq!(e.code, "render_too_large");
    assert!(check_side([8192, 8192], true).is_ok());
}
