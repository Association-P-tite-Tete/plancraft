//! Tests de la story S24.23 : plan de toiture (`view.plan.set`, `roof.pick` sans niveau).

use std::sync::Arc;

use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{json, Value};

struct T {
    ws: Workspace,
    doc: String,
}

impl T {
    fn open(command: &str, input: Value) -> Self {
        let mut t = Self {
            ws: Workspace::new(Arc::new(SystemEnv::default())),
            doc: String::new(),
        };
        let out = t.ok(command, input);
        t.doc = out["doc"].as_str().unwrap().to_owned();
        t
    }

    /// Maison d'exemple : trois toits sur trois niveaux.
    fn house() -> Self {
        Self::open("sample.open", json!({"sample": "townhouse"}))
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, (String, String)> {
        if !self.doc.is_empty() {
            input["doc"] = self.doc.clone().into();
        }
        registry()
            .execute(name, input, &mut self.ws)
            .map(|r| r.output)
            .map_err(|e| (e.code, e.path))
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input.clone())
            .unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
    }

    fn view(&mut self) -> Value {
        self.ok("view.get", json!({"view_id": "plan"}))
    }

    fn set(&mut self, mut input: Value) -> Value {
        input["view_id"] = "plan".into();
        self.ok("view.plan.set", input)
    }

    fn level(&mut self, name: &str) -> Value {
        let levels = self.ok("level.list", json!({}));
        levels["levels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == name)
            .unwrap()["level_id"]
            .clone()
    }
}

#[test]
fn req02_sans_toit_refuse() {
    let mut t = T::open("project.new", json!({"name": "Sans toit"}));
    assert_eq!(
        t.run(
            "view.plan.set",
            json!({"view_id": "plan", "roof_plan": true})
        ),
        Err(("roof_not_found".into(), "/roof_plan".into()))
    );
    assert_eq!(t.view()["roof_plan"], false);
}

#[test]
fn req03_tous_les_toits_cadres() {
    let mut t = T::house();
    assert_eq!(t.set(json!({"roof_plan": true}))["roof_plan"], true);
    let v = t.view();
    assert_eq!(v["roof_plan"], true);
    // Le niveau qui porte le toit le plus haut.
    assert_eq!(v["level_id"], t.level("Étage"));
    // Les trois toits tiennent dans la fenêtre.
    let visible: Vec<f64> = serde_json::from_value(v["visible"].clone()).unwrap();
    let doc = t.doc.clone();
    let p = t.ws.doc(&doc).unwrap().project.clone();
    let mut roofs = 0;
    for g in p
        .levels
        .iter()
        .flat_map(|l| plancraft_geom::roof::level_roofs(&p, l))
    {
        roofs += 1;
        for [x, y] in g.eave_outline() {
            assert!(visible[0] < x && x < visible[2] && visible[1] < y && y < visible[3]);
        }
    }
    assert_eq!(roofs, 3);
}

#[test]
fn req05_roof_pick_dans_tout_le_projet() {
    let mut t = T::house();
    let doc = t.doc.clone();
    let p = t.ws.doc(&doc).unwrap().project.clone();
    for g in p
        .levels
        .iter()
        .flat_map(|l| plancraft_geom::roof::level_roofs(&p, l))
    {
        let at = g.pan_label_point(&g.pans[0]).unwrap();
        let hit = t.ok("roof.pick", json!({"point": at}));
        // Là où deux toits se recouvrent, le plus haut.
        let top = p
            .levels
            .iter()
            .flat_map(|l| plancraft_geom::roof::level_roofs(&p, l))
            .filter(|o| o.top_at(at).is_some())
            .max_by(|a, b| a.top_at(at).unwrap().total_cmp(&b.top_at(at).unwrap()))
            .unwrap();
        assert_eq!(hit["roof_id"], json!(top.roof_id));
    }
    assert_eq!(t.ok("roof.pick", json!({"point": [1e6, 1e6]})), json!({}));
}

#[test]
fn req07_cadrage_du_niveau_retrouve() {
    let mut t = T::house();
    let rdc = t.level("Rez-de-chaussée");
    t.set(json!({"level_id": rdc}));
    t.ok("view.zoom", json!({"view_id": "plan", "factor": 1.7}));
    t.ok(
        "view.pan",
        json!({"view_id": "plan", "dx": 730.0, "dy": -410.0}),
    );
    let frame = |v: &Value| (v["center"].clone(), v["zoom"].clone());
    let before = t.view();
    t.set(json!({"roof_plan": true}));
    assert_ne!(frame(&t.view()), frame(&before));
    // Choisir un niveau sort du plan de toiture.
    t.set(json!({"level_id": rdc}));
    assert_eq!(t.view(), before);
    // Annuler et rétablir passent de l'un à l'autre.
    t.ok("history.undo", json!({}));
    assert_eq!(t.view()["roof_plan"], true);
    t.ok("history.undo", json!({}));
    assert_eq!(t.view(), before);
    t.ok("history.redo", json!({}));
    assert_eq!(t.view()["roof_plan"], true);
}

#[test]
fn req08_niveaux_inchanges() {
    let mut t = T::house();
    let before = t.ok("level.list", json!({}));
    t.set(json!({"roof_plan": true}));
    assert_eq!(t.ok("level.list", json!({})), before);
}

#[test]
fn toit_supprime_retour_au_niveau() {
    let mut t = T::house();
    t.set(json!({"roof_plan": true}));
    let roofs = t.ok("roof.list", json!({}));
    for r in roofs["roofs"].as_array().unwrap() {
        t.ok("roof.delete", json!({"roof_id": r["roof_id"]}));
    }
    assert_eq!(t.view()["roof_plan"], false);
}

/// Appliquer une vue enregistrée d'un niveau quitte le plan de toiture.
#[test]
fn req07_vue_enregistree_quitte_la_toiture() {
    let mut t = T::house();
    let rdc = t.level("Rez-de-chaussée");
    t.set(json!({"level_id": rdc}));
    let saved = t.ok("view.save", json!({"name": "Rez-de-chaussée meublé"}));
    t.ok("view.apply", json!({"view_id": saved["view_id"]}));
    let applied = t.view();
    assert_eq!(applied["level_id"], rdc);
    t.set(json!({"roof_plan": true}));
    t.ok("view.apply", json!({"view_id": saved["view_id"]}));
    assert_eq!(t.view(), applied);
}

/// #655 : le plan de toiture ne s'enregistre pas en silence comme le plan d'un étage ; un niveau
/// donné, si.
#[test]
fn t655_plan_de_toiture_pas_enregistre_comme_un_etage() {
    let mut t = T::house();
    let rdc = t.level("Rez-de-chaussée");
    t.set(json!({"roof_plan": true}));
    assert_eq!(
        t.run("view.save", json!({"name": "Toits"})),
        Err(("roof_view_not_saved".into(), "/from_view_id".into()))
    );
    t.ok("view.save", json!({"name": "Bas", "level_id": rdc}));
    // Rejeu d'un historique d'avant : l'identifiant enregistré y est donné.
    let id = "018f8e60-0000-7000-8000-000000000655";
    t.ok("view.save", json!({"name": "Avant", "view_id": id}));
}
