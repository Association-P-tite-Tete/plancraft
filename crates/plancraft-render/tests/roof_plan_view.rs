//! Tests de la story S24.23 : scène et image du plan de toiture.

use std::collections::BTreeSet;
use std::sync::Arc;

use plancraft_commands::{SystemEnv, Workspace};
use plancraft_render::command::registry;
use plancraft_render::interactive::{pick_scene, plan_scene};
use serde_json::json;

fn house() -> (Workspace, String) {
    let mut ws = Workspace::new(Arc::new(SystemEnv::default()));
    let out = registry()
        .execute("sample.open", json!({"sample": "townhouse"}), &mut ws)
        .unwrap()
        .output;
    let doc = out["doc"].as_str().unwrap().to_owned();
    registry()
        .execute(
            "view.plan.set",
            json!({"doc": doc, "view_id": "plan", "roof_plan": true}),
            &mut ws,
        )
        .unwrap();
    (ws, doc)
}

/// REQ-03, REQ-04 : trois toits avec lucarnes et pentes, murs couverts en repère, rien d'autre.
#[test]
fn req03_req04_toits_et_murs() {
    let (ws, doc) = house();
    let p = &ws.doc(&doc).unwrap().project;
    let shown = p.levels[0].id;
    let scene = plancraft_render::roof_plan::scene(p, Some(shown));
    let items: Vec<_> = scene.on_level(shown).map(|(_, it)| it).collect();
    assert_eq!(items.len(), scene.items.len());
    let kinds: BTreeSet<&str> = items.iter().map(|it| it.category.as_str()).collect();
    assert_eq!(
        kinds,
        BTreeSet::from(["roof", "roof_slope", "text_anchor", "wall"])
    );
    let roofs: BTreeSet<_> = items
        .iter()
        .filter(|it| it.category == "roof")
        .map(|it| it.object_id)
        .collect();
    assert_eq!(roofs.len(), 3);
    // Les murs servent de repère : un clic n'en choisit aucun.
    let walls: Vec<_> = items.iter().filter(|it| it.category == "wall").collect();
    assert!(!walls.is_empty() && walls.iter().all(|w| w.object_id.is_nil()));
}

/// REQ-05 : un clic sur un trait du petit toit le désigne.
#[test]
fn req05_trait_de_toit() {
    let (ws, doc) = house();
    let f = plan_scene(&ws, &doc, "plan", [1200, 900]).unwrap();
    let p = &ws.doc(&doc).unwrap().project;
    let level = p
        .levels
        .iter()
        .find(|l| l.name == "Toit buanderie")
        .unwrap();
    let g = plancraft_geom::roof::level_roofs(p, level).remove(0);
    let s = g.top_segments()[0];
    let m = [(s.a[0] + s.b[0]) / 2.0, (s.a[1] + s.b[1]) / 2.0];
    assert_eq!(pick_scene(&f, f.view.to_screen(m)), Some(g.roof_id));
}

/// Un niveau demandé à `view.render` reste rendu tel quel.
#[test]
fn niveau_demande_garde() {
    let (mut ws, doc) = house();
    let render = |ws: &mut Workspace, input: serde_json::Value| match registry().execute(
        "view.render",
        input,
        ws,
    ) {
        Ok(o) => Some(o.output),
        Err(e) => {
            assert!(
                e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
                "{e:?}"
            );
            None
        }
    };
    let level = ws.doc(&doc).unwrap().project.levels[0].id;
    let Some(roof) = render(&mut ws, json!({"doc": doc, "view": "plan"})) else {
        return;
    };
    let plan = render(
        &mut ws,
        json!({"doc": doc, "view": "plan", "level_id": level}),
    )
    .unwrap();
    assert_eq!(plan["level_id"], json!(level));
    assert_ne!(roof["png_base64"], plan["png_base64"]);
}
