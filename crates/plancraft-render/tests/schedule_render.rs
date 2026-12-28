//! Test de rendu de la story S17.3 : nomenclature posée sur une feuille A3 (REQ-08), mise à
//! jour après ajout d'une porte (REQ-07), repères des portes en plan (REQ-06).

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{Env, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::sheet::{render_sheet, sheet_scene, sheet_view};
use plancraft_render::{schedule, Adapter};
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

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn ok(&mut self, name: &str, mut i: Value) -> Value {
        i["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, i, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
}

/// Deux portes numérotées, nomenclature posée sur une feuille A3 paysage.
fn setup() -> (T, String) {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Portes"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut t = T { reg, ws, doc };
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let w = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 4000], [0, 4000]],
               "closed": true, "thickness": 200}),
    )["wall_ids"][0]
        .clone();
    for offset in [1000, 4000] {
        t.ok(
            "door.place",
            json!({"wall_id": w, "offset": offset, "width": 830, "height": 2040, "kind": "swing"}),
        );
    }
    let s = t.ok(
        "schedule.create",
        json!({"category": "doors", "numbering": {"pattern": "P{level}{n:02}"}}),
    )["schedule_id"]
        .clone();
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "Menuiseries", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .clone();
    t.ok(
        "schedule.place",
        json!({"schedule_id": s, "sheet_id": sheet, "position": [30, 270]}),
    );
    (t, w.as_str().unwrap().to_owned())
}

fn texts(t: &T) -> Vec<String> {
    let p = &t.ws.docs[&t.doc].project;
    sheet_scene(p, &p.sheets[0])
        .unwrap()
        .items
        .iter()
        .filter_map(|it| it.text.clone())
        .collect()
}

#[test]
fn req08_tableau_sur_la_feuille_mis_a_jour() {
    let (mut t, w) = setup();
    let got = texts(&t);
    for s in [
        "Portes",
        "Repère",
        "Largeur (cm)",
        "P001",
        "P002",
        "83",
        "Porte battante",
    ] {
        assert!(got.iter().any(|x| x == s), "{s} absent de {got:?}");
    }
    assert!(!got.iter().any(|x| x == "P003"));
    // REQ-07 : une porte de plus, une ligne de plus sur la feuille.
    t.ok(
        "door.place",
        json!({"wall_id": w, "offset": 6000, "width": 930, "height": 2040, "kind": "swing"}),
    );
    let got = texts(&t);
    assert!(got.iter().any(|x| x == "P003"), "{got:?}");
    assert!(got.iter().any(|x| x == "93"));
    // Traits du tableau dans la catégorie des nomenclatures.
    let p = &t.ws.docs[&t.doc].project;
    let scene = sheet_scene(p, &p.sheets[0]).unwrap();
    assert!(scene
        .items
        .iter()
        .any(|it| it.category == schedule::CATEGORY && it.text.is_none()));
}

#[test]
fn req06_reperes_en_plan() {
    let (t, _) = setup();
    let p = &t.ws.docs[&t.doc].project;
    let items = schedule::plan_items(p, 50, &[], &[]);
    let marks: Vec<&str> = items.iter().filter_map(|it| it.text.as_deref()).collect();
    assert_eq!(marks, ["P001", "P002"]);
    // Un trait déjà dessiné sur un repère : le repère s'écarte, de 70 cm au plus.
    let first = items.iter().find(|it| it.text.is_some()).unwrap();
    let b = first.bbox();
    let y = (b[1] + b[3]) / 2.0;
    let line = plancraft_render::scene::Item {
        text: None,
        category: "dimension".into(),
        shape: plancraft_render::scene::Shape::Polyline(vec![[b[0] - 300.0, y], [b[2] + 300.0, y]]),
        ..first.clone()
    };
    let moved = schedule::plan_items(p, 50, &[], &[line]);
    let c = moved.iter().find(|it| it.text.is_some()).unwrap().bbox();
    assert!(c[1] > y || c[3] < y, "{b:?} {c:?}");
    assert!((c[0] - b[0]).hypot(c[1] - b[1]) <= 701.0);
    // Masqués avec le calque Textes.
    let text = p
        .default_layer(plancraft_model::LayerCategory::Text)
        .unwrap()
        .id;
    assert!(schedule::plan_items(p, 50, &[text], &[]).is_empty());
}

/// S17.9/REQ-07 : une nomenclature de meubles numérotée affiche le repère de chaque meuble en
/// plan.
#[test]
fn s17_9_reperes_des_meubles_en_plan() {
    let (mut t, _) = setup();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let mut ids = Vec::new();
    for x in [1000, 2000, 3000] {
        ids.push(
            t.ok(
                "library.place",
                json!({"item_id": "chair", "level_id": level, "point": [x, 2000]}),
            )["object_id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    t.ok(
        "schedule.create",
        json!({"category": "furniture", "numbering": {"pattern": "M{n:03}"}}),
    );
    let p = &t.ws.docs[&t.doc].project;
    let items = schedule::plan_items(p, 50, &[], &[]);
    for (id, m) in ids.iter().zip(["M001", "M002", "M003"]) {
        assert!(
            items
                .iter()
                .any(|it| it.text.as_deref() == Some(m) && it.object_id.to_string() == *id),
            "{m} absent"
        );
    }
}

#[test]
fn req08_rendu_de_la_feuille() {
    let (t, _) = setup();
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let p = &t.ws.docs[&t.doc].project;
    let sheet = &p.sheets[0];
    let size = [1260, 891];
    let img = render_sheet(&mut *r, p, sheet, size).unwrap();
    let v = sheet_view(sheet, size);
    // Un trait sombre sur le bord gauche du tableau, sous le titre.
    let dark = (0..40)
        .map(|i| {
            let s = v.to_screen([30.0, 262.0 - f64::from(i) * 0.5]);
            img.pixel(s[0] as u32, s[1] as u32)
        })
        .any(|c| c[0] < 120 && c[1] < 120 && c[2] < 120);
    assert!(dark, "bord du tableau absent");
}

/// S17.9 : avec la fusion, la feuille montre une seule colonne Quantité.
#[test]
fn s17_9_une_seule_colonne_quantite() {
    let (mut t, _) = setup();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    for x in [1000, 2000] {
        t.ok(
            "library.place",
            json!({"item_id": "chair", "level_id": level, "point": [x, 2000]}),
        );
    }
    for (columns, texts) in [(json!(["name", "quantity"]), 5), (json!(["name"]), 5)] {
        let columns: Vec<Value> = (columns.as_array().unwrap().iter())
            .map(|c| json!({ "prop": c }))
            .collect();
        let id = t.ok(
            "schedule.create",
            json!({"category": "furniture", "group": true, "columns": columns}),
        )["schedule_id"]
            .clone();
        let p = &t.ws.docs[&t.doc].project;
        let mut table = p.sheets[0].tables[0].clone();
        table.schedule_id = serde_json::from_value(id).unwrap();
        let items = schedule::table_items(p, &p.sheets[0], &table);
        let shown: Vec<&str> = items.iter().filter_map(|i| i.text.as_deref()).collect();
        assert_eq!(shown.len(), texts, "{shown:?}");
        assert_eq!(shown.iter().filter(|t| **t == "Quantité").count(), 1);
    }
}
