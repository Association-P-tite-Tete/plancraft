//! S17.3 : nomenclatures paramétrables.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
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
    level: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        // Longueurs en mm (le projet français est en cm par défaut, voir REQ-10).
        ws.docs.get_mut(&doc).unwrap().project.display_units.length =
            plancraft_model::LengthUnit::Millimeter;
        Self {
            reg,
            ws,
            doc,
            level,
        }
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

    /// Rectangle de murs de 10 × 4 m sur `level` ; identifiant du mur bas (y = 0).
    fn walls_on(&mut self, level: &str) -> String {
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [10000, 0], [10000, 4000], [0, 4000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn door(&mut self, wall: &str, offset: f64, width: f64) -> String {
        self.ok(
            "door.place",
            json!({"wall_id": wall, "offset": offset, "width": width, "height": 2040,
                   "kind": "swing"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn schedule(&mut self, input: Value) -> String {
        self.ok("schedule.create", input)["schedule_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn table(&mut self, id: &str) -> Value {
        self.ok("schedule.compute", json!({"schedule_id": id}))
    }
}

fn rows(t: &Value) -> Vec<Value> {
    t["rows"].as_array().unwrap().clone()
}

fn col(t: &Value, row: usize, c: usize) -> String {
    t["rows"][row]["values"][c].as_str().unwrap().to_owned()
}

/// Projet à 5 portes sur le mur bas : 3 de 830, une de 930, une de 730.
fn five_doors() -> (T, String, Vec<String>) {
    let mut t = T::new();
    let level = t.level.clone();
    let w = t.walls_on(&level);
    let ids = [
        (500.0, 830.0),
        (2000.0, 930.0),
        (3500.0, 830.0),
        (5000.0, 730.0),
        (6500.0, 830.0),
    ]
    .iter()
    .map(|(o, wd)| t.door(&w, *o, *wd))
    .collect();
    (t, w, ids)
}

#[test]
fn req01_req07_une_ligne_par_porte_et_mise_a_jour() {
    let (mut t, w, ids) = five_doors();
    let s = t.schedule(json!({"category": "doors"}));
    let tab = t.table(&s);
    assert_eq!(rows(&tab).len(), 5);
    assert_eq!(tab["title"], "Portes");
    let all: Vec<String> = rows(&tab)
        .iter()
        .flat_map(|r| r["object_ids"].as_array().unwrap().clone())
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    for id in &ids {
        assert!(all.contains(id));
    }
    // REQ-07 : une porte ajoutée apparaît au prochain calcul.
    t.door(&w, 8000.0, 830.0);
    assert_eq!(rows(&t.table(&s)).len(), 6);
    // Fenêtres à part.
    t.ok(
        "window.place",
        json!({"wall_id": w, "offset": 9000, "width": 600, "height": 1000, "sill": 1000,
               "kind": "double"}),
    );
    assert_eq!(rows(&t.table(&s)).len(), 6);
    let f = t.schedule(json!({"category": "windows"}));
    assert_eq!(rows(&t.table(&f)).len(), 1);
}

#[test]
fn req02_categories() {
    let mut t = T::new();
    let out = t.ok("schedule.categories", json!({}));
    let cats: Vec<&str> = out["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["category"].as_str().unwrap())
        .collect();
    assert_eq!(
        cats,
        [
            "rooms",
            "doors",
            "windows",
            "electrical",
            "plumbing",
            "furniture",
            "appliances",
            "hvac"
        ]
    );
    let doors = &out["categories"][1];
    assert_eq!(doors["label"], "Portes");
    assert!(doors["properties"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["prop"] == "width" && p["kind"] == "length" && p["label"] == "Largeur (mm)"));
    // Sans meuble posé, la nomenclature des meubles est vide.
    let s = t.schedule(json!({"category": "furniture"}));
    assert!(rows(&t.table(&s)).is_empty());
    let e = t
        .run("schedule.create", json!({"category": "voitures"}))
        .unwrap_err();
    assert_eq!(e.code, "unknown_category");
}

#[test]
fn req03_colonnes_choisies_ordonnees_renommees() {
    let (mut t, _, _) = five_doors();
    let s = t.schedule(json!({"category": "doors", "columns": [
        {"prop": "hinge_side", "label": "Côté"},
        {"prop": "width", "label": "L"},
        {"prop": "height"}]}));
    let tab = t.table(&s);
    let labels: Vec<&str> = tab["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["Côté", "L", "Hauteur (mm)"]);
    assert_eq!(col(&tab, 0, 2), "2040");
    assert_eq!(col(&tab, 0, 0), "Côté départ du mur");
    // Modification : ordre changé, annulable.
    t.ok(
        "schedule.update",
        json!({"schedule_id": s, "columns": [{"prop": "height"}, {"prop": "width"}]}),
    );
    assert_eq!(t.table(&s)["columns"][0]["prop"], "height");
    t.ok("history.undo", json!({}));
    assert_eq!(t.table(&s)["columns"][0]["prop"], "hinge_side");
}

#[test]
fn req04_tri_et_filtre_par_niveau() {
    let (mut t, _, _) = five_doors();
    let s = t.schedule(json!({"category": "doors", "columns": [{"prop": "width"}],
                                "sort": [{"prop": "width"}]}));
    let widths: Vec<String> = (0..5).map(|i| col(&t.table(&s), i, 0)).collect();
    assert_eq!(widths, ["730", "830", "830", "830", "930"]);
    t.ok(
        "schedule.update",
        json!({"schedule_id": s, "sort": [{"prop": "width", "descending": true}]}),
    );
    assert_eq!(col(&t.table(&s), 0, 0), "930");
    // Filtre R+1 : seules ses portes.
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let w1 = t.walls_on(&r1);
    let d1 = t.door(&w1, 1000.0, 630.0);
    assert_eq!(rows(&t.table(&s)).len(), 6);
    t.ok(
        "schedule.update",
        json!({"schedule_id": s, "level_ids": [r1]}),
    );
    let tab = t.table(&s);
    assert_eq!(rows(&tab).len(), 1);
    assert_eq!(tab["rows"][0]["object_ids"], json!([d1]));
    t.ok(
        "schedule.update",
        json!({"schedule_id": s, "level_ids": null}),
    );
    assert_eq!(rows(&t.table(&s)).len(), 6);
    let e = t
        .run(
            "schedule.update",
            json!({"schedule_id": s, "level_ids": ["01900000-0000-7000-8000-000000000000"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

#[test]
fn req05_regroupement() {
    let (mut t, _, ids) = five_doors();
    let s = t.schedule(json!({"category": "doors", "group": true,
        "columns": [{"prop": "width"}, {"prop": "height"}], "sort": [{"prop": "width"}]}));
    let tab = t.table(&s);
    assert_eq!(rows(&tab).len(), 3);
    let r = rows(&tab)
        .into_iter()
        .find(|r| r["values"][0] == "830")
        .unwrap();
    assert_eq!(r["quantity"], 3);
    let objs = r["object_ids"].as_array().unwrap();
    for i in [0, 2, 4] {
        assert!(objs.contains(&json!(ids[i])));
    }
}

#[test]
fn req06_numerotation_stable() {
    let (mut t, w, ids) = five_doors();
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let w1 = t.walls_on(&r1);
    let up = t.door(&w1, 1000.0, 830.0);
    let s = t.schedule(
        json!({"category": "doors", "numbering": {"pattern": "P{level}{n:02}"},
        "columns": [{"prop": "mark"}, {"prop": "level"}]}),
    );
    let marks = &t.ws.docs[&t.doc].project.marks;
    let got: Vec<&str> = ids
        .iter()
        .map(|id| marks[&id.parse().unwrap()].as_str())
        .collect();
    assert_eq!(got, ["P001", "P002", "P003", "P004", "P005"]);
    assert_eq!(marks[&up.parse().unwrap()], "P101");
    let tab = t.table(&s);
    assert_eq!(tab["rows"][0]["mark"], "P001");
    assert_eq!(col(&tab, 5, 0), "P101");
    // Suppression de P002 : le trou reste ; une porte ajoutée prend P006.
    t.ok("opening.delete", json!({"opening_id": ids[1]}));
    let added = t.door(&w, 8000.0, 830.0);
    let tab = t.table(&s);
    let shown: Vec<String> = (0..rows(&tab).len()).map(|i| col(&tab, i, 0)).collect();
    assert_eq!(shown, ["P001", "P003", "P004", "P005", "P006", "P101"]);
    // Le repère provisoire est posé par la commande suivante de la nomenclature.
    assert!(!t.ws.docs[&t.doc]
        .project
        .marks
        .contains_key(&added.parse().unwrap()));
    t.ok(
        "schedule.update",
        json!({"schedule_id": s, "name": "Portes RDC et R+1"}),
    );
    assert_eq!(
        t.ws.docs[&t.doc].project.marks[&added.parse().unwrap()],
        "P006"
    );
    // Renumérotation explicite : plus de trou.
    let out = t.ok("schedule.renumber", json!({"schedule_id": s}));
    assert_eq!(out["count"], 6);
    let tab = t.table(&s);
    let shown: Vec<String> = (0..rows(&tab).len()).map(|i| col(&tab, i, 0)).collect();
    assert_eq!(shown, ["P001", "P002", "P003", "P004", "P005", "P101"]);
    t.ok("history.undo", json!({}));
    assert_eq!(
        t.ws.docs[&t.doc].project.marks[&added.parse().unwrap()],
        "P006"
    );
    // Repères en plan, du côté où la porte s'ouvre.
    let p = &t.ws.docs[&t.doc].project;
    let plan = plancraft_commands::schedule::plan_marks(p);
    assert_eq!(plan.len(), 6);
    assert!(plan
        .iter()
        .any(|(_, id, _, m)| m == "P001" && id.to_string() == ids[0]));
    // Modèle invalide refusé.
    let e = t
        .run(
            "schedule.create",
            json!({"category": "doors", "numbering": {"pattern": "P"}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let unnumbered = t.schedule(json!({"category": "windows"}));
    let e = t
        .run("schedule.renumber", json!({"schedule_id": unnumbered}))
        .unwrap_err();
    assert_eq!(e.code, "schedule_not_numbered");
}

#[test]
fn req10_unites_du_projet() {
    let (mut t, _, ids) = five_doors();
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .project
        .display_units
        .length = plancraft_model::LengthUnit::Centimeter;
    let s = t.schedule(json!({"category": "doors",
        "columns": [{"prop": "width"}, {"prop": "height"}]}));
    let tab = t.table(&s);
    assert_eq!(tab["columns"][0]["label"], "Largeur (cm)");
    assert_eq!(col(&tab, 0, 0), "83");
    assert_eq!(col(&tab, 0, 1), "204");
    // Valeur stockée inchangée.
    let p = &t.ws.docs[&t.doc].project;
    let o = p.levels[0].walls[0]
        .openings
        .iter()
        .find(|o| o.id.to_string() == ids[0])
        .unwrap();
    assert_eq!(o.width, 830.0);
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .project
        .display_units
        .length = plancraft_model::LengthUnit::Meter;
    assert_eq!(col(&t.table(&s), 0, 0), "0,83");
}

#[test]
fn req11_colonne_inconnue() {
    let (mut t, _, _) = five_doors();
    let e = t
        .run(
            "schedule.create",
            json!({"category": "doors", "columns": [{"prop": "width"}, {"prop": "couleur_toit"}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unknown_column");
    assert_eq!(e.path, "/columns/1/prop");
    let e = t
        .run(
            "schedule.create",
            json!({"category": "doors", "sort": [{"prop": "couleur_toit"}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unknown_column");
    assert!(t.ws.docs[&t.doc].project.schedules.is_empty());
}

#[test]
fn pieces_et_appareils() {
    let mut t = T::new();
    let level = t.level.clone();
    t.walls_on(&level);
    t.ok(
        "elec.place",
        json!({"level_id": level, "kind": "socket", "point": [2000, 110], "quantity": 2}),
    );
    let rooms = t.schedule(json!({"category": "rooms",
        "columns": [{"prop": "name"}, {"prop": "area"}, {"prop": "perimeter"}]}));
    let tab = t.table(&rooms);
    assert_eq!(rows(&tab).len(), 1);
    assert_eq!(col(&tab, 0, 1), "37,24");
    assert_eq!(tab["columns"][1]["label"], "Surface (m²)");
    let e = t.schedule(json!({"category": "electrical"}));
    let tab = t.table(&e);
    assert_eq!(rows(&tab).len(), 1);
    let kinds: Vec<&str> = tab["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["prop"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["mark", "level", "kind", "room", "quantity"]);
    assert_eq!(col(&tab, 0, 2), "Prise 16 A");
    assert_eq!(col(&tab, 0, 4), "2");
    assert!(!col(&tab, 0, 3).is_empty());
}

#[test]
fn req08_pose_sur_feuille_et_annulation() {
    let (mut t, _, _) = five_doors();
    let s = t.schedule(json!({"category": "doors"}));
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "Menuiseries", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let table = t.ok(
        "schedule.place",
        json!({"schedule_id": s, "sheet_id": sheet, "position": [20, 280]}),
    )["table_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!(p.sheets[0].tables.len(), 1);
    assert_eq!(p.sheets[0].tables[0].id.to_string(), table);
    let e = t
        .run(
            "schedule.place",
            json!({"schedule_id": s, "sheet_id": "01900000-0000-7000-8000-000000000000",
                   "position": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "sheet_not_found");
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.sheets[0].tables.is_empty());
    t.ok("history.redo", json!({}));
    t.ok("schedule.unplace", json!({"table_id": table}));
    assert!(t.ws.docs[&t.doc].project.sheets[0].tables.is_empty());
    t.ok("history.undo", json!({}));
    // Supprimer la nomenclature retire ses tableaux ; annuler les remet.
    let before = t.ws.docs[&t.doc].project.clone();
    t.ok("schedule.delete", json!({"schedule_id": s}));
    let p = &t.ws.docs[&t.doc].project;
    assert!(p.schedules.is_empty() && p.sheets[0].tables.is_empty());
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
    let e = t
        .run("schedule.compute", json!({"schedule_id": table}))
        .unwrap_err();
    assert_eq!(e.code, "schedule_not_found");
}

#[test]
fn creation_annulee() {
    let (mut t, _, _) = five_doors();
    let before = t.ws.docs[&t.doc].project.clone();
    t.schedule(json!({"category": "doors", "numbering": {"pattern": "P{n:03}"}}));
    assert_eq!(t.ws.docs[&t.doc].project.marks.len(), 5);
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
}
