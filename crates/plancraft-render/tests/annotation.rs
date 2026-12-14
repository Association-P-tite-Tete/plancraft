//! S07.3 : textes, repères fléchés et légendes dans le rendu (REQ-01 à REQ-03, REQ-05, REQ-07),
//! et dans l'export SVG (texte en clair, groupe « annotations »).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::scene::{Item, Shape};
use plancraft_render::text::TEXT_ANCHOR;
use serde_json::{json, Value};

struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_242_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
    level: String,
}

impl T {
    /// Pièce de 5 × 4 m fermée par des murs de 20 cm.
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Default::default(),
        });
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison Martin"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            env,
            doc,
            level: level.clone(),
        };
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]],
                   "closed": true, "thickness": 200}),
        );
        t
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn items(&self, scale: u32) -> Vec<Item> {
        let p = &self.ws.docs[&self.doc].project;
        plancraft_render::annotation::plan_items(p, scale, &[])
    }
}

/// Repères de texte de la scène : (texte, repère).
fn anchors(items: &[Item]) -> Vec<(String, Vec<[f64; 2]>)> {
    items
        .iter()
        .filter(|it| it.category == TEXT_ANCHOR)
        .map(|it| (it.text.clone().unwrap(), it.shape.points().to_vec()))
        .collect()
}

fn height(a: &[[f64; 2]]) -> f64 {
    (a[2][0] - a[0][0]).hypot(a[2][1] - a[0][1])
}

#[test]
fn req01_texte_sur_deux_lignes() {
    let mut t = T::new();
    t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [1000, 2000], "text": "Ligne un\nLigne deux"}),
    );
    let items = t.items(50);
    let a = anchors(&items);
    assert_eq!(a.len(), 2, "{a:?}");
    assert_eq!(a[0].0, "Ligne un");
    assert_eq!(a[1].0, "Ligne deux");
    // Première ligne de base au point, la seconde dessous ; alignées à gauche sur le point.
    assert_eq!(a[0].1[0], [1000.0, 2000.0]);
    assert!(a[1].1[0][1] < 2000.0 - height(&a[0].1));
    assert_eq!(a[1].1[0][0], 1000.0);
    // Traits de police dessinés.
    let strokes = items
        .iter()
        .filter(|it| it.category == "annotation" && it.text.is_none())
        .count();
    assert!(strokes > 10, "{strokes}");
    assert!(items.iter().all(|it| it.level_id.to_string() == t.level));
}

#[test]
fn req02_taille_papier_constante() {
    let mut t = T::new();
    t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0], "text": "Cote", "size_mm": 3}),
    );
    for scale in [50u32, 100] {
        let a = anchors(&t.items(scale));
        let h = height(&a[0].1) / f64::from(scale);
        assert!((h - 3.0).abs() < 1e-9, "1:{scale} : {h} mm papier");
    }
}

#[test]
fn rotation_et_alignement() {
    let mut t = T::new();
    t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [1000, 1000], "text": "AB", "align": "right",
               "rotation_deg": 90}),
    );
    let a = anchors(&t.items(100));
    let [p0, p1, p2] = [a[0].1[0], a[0].1[1], a[0].1[2]];
    // Tourné de 90° : la ligne de base monte, aligné à droite sur le point.
    assert!(
        (p1[0] - 1000.0).abs() < 1e-9 && (p1[1] - 1000.0).abs() < 1e-9,
        "{p1:?}"
    );
    assert!((p0[0] - 1000.0).abs() < 1e-9 && p0[1] < 1000.0, "{p0:?}");
    assert!(p2[0] < p0[0], "{p2:?}");
}

#[test]
fn req03_fleche_et_texte() {
    let mut t = T::new();
    t.ok(
        "annotation.leader",
        json!({"view_id": "plan", "target": {"point": [500, 500]}, "text_point": [2500, 1500],
               "text": "Poutre"}),
    );
    let items = t.items(50);
    let head = items
        .iter()
        .find(|it| it.category == "annotation_mark")
        .expect("pointe");
    let Shape::Polygon(tri) = &head.shape else {
        panic!("pointe pleine attendue");
    };
    assert_eq!(tri[0], [500.0, 500.0]);
    let line = items
        .iter()
        .find(|it| it.category == "annotation" && matches!(&it.shape, Shape::Polyline(p) if p.len() == 2 && p[0] == [2500.0, 1500.0]))
        .expect("trait du repère");
    let end = line.shape.points()[1];
    assert!(end[0] > 500.0 && end[0] < 2500.0);
    let a = anchors(&items);
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].0, "Poutre");
    // Texte à droite du bout du trait, du côté opposé à la pointe.
    assert!(a[0].1[0][0] > 2500.0);
}

#[test]
fn req05_req07_legende_dessinee_avec_comptage() {
    let mut t = T::new();
    let level = t.level.clone();
    for i in 0..12 {
        t.ok(
            "elec.place",
            json!({"level_id": level, "kind": "socket", "point": [400 + 300 * i, 1000]}),
        );
    }
    t.ok(
        "elec.place",
        json!({"level_id": level, "kind": "switch", "point": [300, 2000]}),
    );
    t.ok(
        "legend.create",
        json!({"view_id": "plan", "point": [6000, 4000], "count": true}),
    );
    let items = t.items(50);
    let texts: Vec<String> = anchors(&items).into_iter().map(|(s, _)| s).collect();
    assert_eq!(
        texts,
        vec!["Légende", "Interrupteur simple", "1", "Prise 16 A", "12"]
    );
    // Symboles dessinés dans la légende, à droite des murs, et cadre.
    let in_legend = items
        .iter()
        .filter(|it| it.text.is_none() && it.shape.points().iter().all(|q| q[0] >= 6000.0))
        .count();
    assert!(in_legend > 20, "{in_legend}");
    // Sans symbole dans la vue : rien.
    let mut empty = T::new();
    empty.ok("legend.create", json!({"view_id": "plan", "point": [0, 0]}));
    assert!(empty.items(50).is_empty());
}

#[test]
fn calque_textes_masque() {
    let mut t = T::new();
    t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [0, 0], "text": "Note"}),
    );
    let p = &t.ws.docs[&t.doc].project;
    let text = p
        .default_layer(plancraft_model::LayerCategory::Text)
        .unwrap()
        .id;
    assert!(plancraft_render::annotation::plan_items(p, 50, &[text]).is_empty());
    assert!(!plancraft_render::annotation::plan_items(p, 50, &[]).is_empty());
}

#[test]
fn elevation_avec_texte() {
    let mut t = T::new();
    let view = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south", "scale": 100}),
    )["view_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "annotation.text",
        json!({"view_id": view, "point": [0, 4000], "text": "Facade sud"}),
    );
    let p = &t.ws.docs[&t.doc].project;
    let e = &p.elevations[0];
    let (scene, bbox) = plancraft_render::elevation::elevation_scene(p, e).unwrap();
    let a = anchors(&scene.items);
    assert!(a.iter().any(|(s, _)| s == "Facade sud"), "{a:?}");
    assert!(bbox[3] >= 4000.0);
}

#[test]
fn svg_texte_en_clair() {
    let mut t = T::new();
    t.ok(
        "annotation.text",
        json!({"view_id": "plan", "point": [1000, 2000], "text": "Séjour lumineux"}),
    );
    t.ok(
        "view.export",
        json!({"view": "plan", "format": "svg", "path": "/sortie/vue.svg"}),
    );
    let svg = String::from_utf8(t.env.files.lock().unwrap()["/sortie/vue.svg"].clone()).unwrap();
    let start = svg
        .find(r#"<g id="annotations">"#)
        .expect("groupe annotations");
    let group = &svg[start..start + svg[start..].find("</g>").unwrap()];
    assert!(group.contains(">Séjour lumineux</text>"), "{group}");
    // Traits de police remplacés par le texte.
    assert!(!group.contains("<path "), "{group}");
}
