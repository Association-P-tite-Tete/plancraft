//! S16.1 : vues de phase (`phase.view`, `phase.style`), code graphique et pièces par phase.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::phase::{resolve, GraphicsPack};
use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_model::PhaseState;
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

    fn undo(&mut self) {
        self.ok("history.undo", json!({}));
    }

    fn walls(&mut self, points: Value, closed: bool) -> Vec<String> {
        let level = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": points, "closed": closed, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    fn styles(&mut self) -> Value {
        self.ok("phase.list", json!({}))["styles"].clone()
    }

    fn rooms(&mut self, phase: Option<&str>) -> usize {
        let mut input = json!({});
        if let Some(p) = phase {
            input["phase"] = p.into();
        }
        self.ok("room.list", input)["rooms"]
            .as_array()
            .unwrap()
            .len()
    }

    /// Maison existante 6 × 4 m coupée en deux pièces par un mur de refend existant.
    fn existing_house(&mut self) -> (Vec<String>, String) {
        let outer = self.walls(json!([[0, 0], [6000, 0], [6000, 4000], [0, 4000]]), true);
        let inner = self.walls(json!([[3000, 0], [3000, 4000]]), false)[0].clone();
        let mut all = outer.clone();
        all.push(inner.clone());
        self.ok(
            "phase.set",
            json!({"object_ids": all, "created": "existing"}),
        );
        (outer, inner)
    }
}

#[test]
fn req01_mur_existant_demoli() {
    let mut t = T::new();
    let (_, inner) = t.existing_house();
    t.ok("phase.demolish", json!({"object_ids": [inner]}));
    let o = t.ok("phase.list", json!({}))["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["object_id"] == inner.as_str())
        .cloned()
        .unwrap();
    assert_eq!(o["created"], "existing");
    assert_eq!(o["demolished"], true);
}

#[test]
fn req06_code_graphique_francais_par_defaut() {
    let mut t = T::new();
    let s = t.styles();
    assert_eq!(s["demolished"]["color"], "#E8C800");
    assert_eq!(s["new"]["color"], "#D62828");
    assert_eq!(s["kept"]["color"], "#000000");
    assert_eq!(s["demolished"]["line"], "dashed");
    for state in ["kept", "demolished", "new"] {
        assert_eq!(s[state]["source"], "pack");
    }
}

#[test]
fn req07_style_parametrable_et_annulable() {
    let mut t = T::new();
    t.ok(
        "phase.style",
        json!({"state": "demolished", "color": "#ff8000", "line": "dotted", "hatch": "cross"}),
    );
    let s = t.styles();
    assert_eq!(s["demolished"]["color"], "#FF8000");
    assert_eq!(s["demolished"]["line"], "dotted");
    assert_eq!(s["demolished"]["hatch"], "cross");
    assert_eq!(s["demolished"]["source"], "project");
    // Un seul champ changé : les autres gardent leur valeur.
    t.ok(
        "phase.style",
        json!({"state": "demolished", "line": "solid"}),
    );
    let s = t.styles();
    assert_eq!(s["demolished"]["color"], "#FF8000");
    assert_eq!(s["demolished"]["line"], "solid");
    t.undo();
    assert_eq!(t.styles()["demolished"]["line"], "dotted");
    t.undo();
    let s = t.styles();
    assert_eq!(s["demolished"]["color"], "#E8C800");
    assert_eq!(s["demolished"]["source"], "pack");
    assert!(t.ws.docs[&t.doc].project.phase_styles.is_empty());
    // `null` rend la valeur du pays.
    t.ok("phase.style", json!({"state": "new", "color": "#00AA00"}));
    t.ok("phase.style", json!({"state": "new", "color": null}));
    assert_eq!(t.styles()["new"]["color"], "#D62828");
    assert!(t.ws.docs[&t.doc].project.phase_styles.is_empty());
}

#[test]
fn req07_couleur_invalide() {
    let mut t = T::new();
    for bad in ["orange", "#FF80", "#GG0000"] {
        let e = t
            .run("phase.style", json!({"state": "new", "color": bad}))
            .unwrap_err();
        assert_eq!(e.code, "invalid_input");
        assert_eq!(e.path, "/color");
    }
    let e = t
        .run("phase.style", json!({"state": "gone", "color": "#000000"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn phase_view_vue_plan_et_vue_enregistree() {
    let mut t = T::new();
    let out = t.ok(
        "phase.view",
        json!({"view_id": "plan", "phase": "demolition"}),
    );
    assert_eq!(out["view_id"], "plan");
    assert_eq!(
        t.ok("view.get", json!({"view_id": "plan"}))["phase"],
        "demolition"
    );
    t.undo();
    assert!(t
        .ok("view.get", json!({"view_id": "plan"}))
        .get("phase")
        .is_none());
    // Vue enregistrée (S06.6) : sa phase est rangée dans le projet.
    let views = t.ok("view.list", json!({}))["views"].clone();
    let general = views
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["builtin"] == "general")
        .unwrap()["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "phase.view",
        json!({"view_id": general, "phase": "overlay"}),
    );
    let saved = &t.ws.docs[&t.doc].project.views;
    assert!(saved.iter().any(
        |v| v.id.to_string() == general && v.phase == Some(plancraft_model::ViewPhase::Overlay)
    ));
    t.undo();
    let saved = &t.ws.docs[&t.doc].project.views;
    assert!(saved
        .iter()
        .any(|v| v.id.to_string() == general && v.phase.is_none()));
    let e = t
        .run(
            "phase.view",
            json!({"view_id": "nulle-part", "phase": "project"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
}

#[test]
fn req09_pieces_selon_la_phase() {
    let mut t = T::new();
    let (_, inner) = t.existing_house();
    assert_eq!(t.rooms(None), 2);
    t.ok("phase.demolish", json!({"object_ids": [inner]}));
    // Le modèle garde ses pièces ; la vue projet les fusionne (mur démoli absent).
    assert_eq!(t.rooms(None), 2);
    assert_eq!(t.rooms(Some("existing")), 2);
    assert_eq!(t.rooms(Some("demolition")), 2);
    assert_eq!(t.rooms(Some("project")), 1);
    // Surface de la pièce fusionnée : 5,8 × 3,8 m.
    let r = t.ok("room.list", json!({"phase": "project"}))["rooms"][0].clone();
    let ring = r["polygon"][0].as_array().unwrap();
    let pts: Vec<[f64; 2]> = ring
        .iter()
        .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
        .collect();
    let area: f64 = (0..pts.len())
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0;
    assert!((area - 5800.0 * 3800.0).abs() < 1.0, "{area}");
    // Une cloison neuve n'existe pas à l'état des lieux.
    t.walls(json!([[0, 2000], [6000, 2000]]), false);
    assert_eq!(t.rooms(Some("existing")), 2);
    assert_eq!(t.rooms(Some("project")), 2);
}

#[test]
fn req10_code_graphique_du_pack_pays() {
    let fr = GraphicsPack::from_json(include_str!("../../../data/graphics/fr.json")).unwrap();
    let be = GraphicsPack::from_json(
        r##"{"country": "BE", "phases": {"demolished": {"color": "#00A0E0", "line": "dotted"}}}"##,
    )
    .unwrap();
    let packs = [fr, be];
    let none = BTreeMap::new();
    let code = resolve(&packs, "BE", &none);
    assert_eq!(code[&PhaseState::Demolished].color, "#00A0E0");
    assert_eq!(
        code[&PhaseState::Demolished].line,
        plancraft_model::PhaseLine::Dotted
    );
    // Ce que le pack ne dit pas vient du code français.
    assert_eq!(
        code[&PhaseState::Demolished].hatch,
        plancraft_model::PhaseHatch::Diagonal
    );
    assert_eq!(code[&PhaseState::New].color, "#D62828");
    // Pays sans pack : code français.
    let lu = resolve(&packs, "LU", &none);
    assert_eq!(lu[&PhaseState::Demolished].color, "#E8C800");
    // Le style du projet l'emporte sur le pack.
    let mine = BTreeMap::from([(
        PhaseState::Demolished,
        plancraft_model::PhaseStyle {
            color: Some("#123456".into()),
            ..Default::default()
        },
    )]);
    assert_eq!(
        resolve(&packs, "BE", &mine)[&PhaseState::Demolished].color,
        "#123456"
    );
}
