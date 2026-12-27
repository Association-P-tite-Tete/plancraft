//! Tests de la story S15.10 : types posables et visée d'un pan (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::roof_opening::{aim, Aim, PLACE_COMMANDS};
use plancraft_commands::{i18n, registry, Env, Registry, Workspace};
use plancraft_model::ProjectId;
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
    level: ProjectId,
}

impl T {
    /// Maison 10 × 10 m (faces extérieures), deux pans à 45°, débord de 400 mm.
    fn new() -> Self {
        let reg = registry();
        let ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let mut t = Self {
            reg,
            ws,
            doc: String::new(),
            level: ProjectId::from_u128(0),
        };
        t.doc = t.run("project.new", json!({"name": "Maison"}))["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        t.level = t.ws.docs[&t.doc].project.levels[0].id;
        let level = t.level;
        t.run(
            "wall.create",
            json!({"doc": t.doc, "level_id": level, "points": [[100, 100], [9900, 100], [9900, 9900], [100, 9900]], "closed": true, "thickness": 200, "height": 2500}),
        );
        t.run(
            "roof.generate",
            json!({"doc": t.doc, "level_id": level, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 400, "thickness": 250}),
        );
        t
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    fn aim(&self, point: [f64; 2], command: &str, params: Value) -> Option<Aim> {
        let p = &self.ws.docs[&self.doc].project;
        let level = p.levels.iter().find(|l| l.id == self.level)?;
        let (roof, plane) =
            plancraft_geom::roof::pick(&plancraft_geom::roof::level_roofs(p, level), point)?;
        aim(
            &self.ws,
            &self.doc,
            (roof, plane as u32),
            point,
            command,
            params.as_object().unwrap(),
        )
    }
}

fn dormer(placement: &str) -> Value {
    json!({"kind": "hip", "width_mm": 1200, "height_mm": 900, "placement": placement})
}

/// REQ-03 : types, positions et dimensions ; chaque nom est traduit et chaque type se pose.
#[test]
fn req03_types() {
    let mut t = T::new();
    let out = t.run("roof_opening.types", json!({}));
    let list = |k: &str| out[k].as_array().unwrap().clone();
    assert_eq!(
        list("dormers")
            .iter()
            .map(|d| &d["kind"])
            .collect::<Vec<_>>(),
        ["gable", "hip", "shed", "reverse"]
    );
    assert_eq!(
        list("windows")
            .iter()
            .map(|d| &d["operation"])
            .collect::<Vec<_>>(),
        ["pivot", "top_hung", "fixed"]
    );
    let manifest: Value =
        serde_json::from_str(include_str!("../../../assets/icons/manifest.json")).unwrap();
    for x in [list("dormers"), list("placements"), list("windows")].concat() {
        for lang in ["fr", "en"] {
            assert!(i18n::has_key(lang, x["name_key"].as_str().unwrap()), "{x}");
        }
        assert!(
            manifest["icons"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["id"] == x["icon"]),
            "{x}"
        );
    }
    for d in list("dormers") {
        for p in list("placements") {
            let v = json!({"kind": d["kind"], "width_mm": d["width_mm"], "height_mm": d["height_mm"], "placement": p["placement"]});
            let a = t.aim([5000.0, 1200.0], "dormer.create", v).unwrap();
            assert_eq!(a.error, None, "{d} {p}");
        }
    }
    for w in list("windows") {
        let v = json!({"operation": w["operation"], "width_mm": w["width_mm"], "height_mm": w["height_mm"]});
        let a = t.aim([5000.0, 2500.0], "roof_window.place", v).unwrap();
        assert_eq!(a.error, None, "{w}");
    }
}

/// REQ-04 : la même visée donne trois positions ; la visée ne modifie rien et son entrée passe
/// telle quelle.
#[test]
fn req04_positions() {
    for (placement, y, stored) in [
        ("roof", 1200.0, "roof"),
        ("wall", 0.0, "roof"),
        ("hanging", 0.0, "hanging"),
    ] {
        let mut t = T::new();
        let before = t.ws.docs[&t.doc].project.clone();
        let a = t
            .aim([5000.0, 1200.0], "dormer.create", dormer(placement))
            .unwrap();
        assert_eq!(a.error, None);
        assert_eq!(t.ws.docs[&t.doc].project, before);
        t.run("dormer.create", a.input);
        let d = &t.ws.docs[&t.doc].project.levels[0].roofs[0].dormers[0];
        assert!(
            (d.position[1] - y).abs() < 0.01,
            "{placement} {:?}",
            d.position
        );
        assert_eq!(serde_json::to_value(d.placement).unwrap(), stored);
        // Déplacée puis remise à l'aplomb par `dormer.update`.
        if placement == "roof" {
            let id = d.id;
            t.run(
                "dormer.update",
                json!({"doc": t.doc, "dormer_id": id, "placement": "wall"}),
            );
            let d = &t.ws.docs[&t.doc].project.levels[0].roofs[0].dormers[0];
            assert!(d.position[1].abs() < 0.01);
        }
    }
}

/// REQ-06 : emprise de l'objet, une par fenêtre d'un groupe ; rien hors du toit.
#[test]
fn req06_emprise() {
    let t = T::new();
    let params = json!({"operation": "pivot", "width_mm": 780, "height_mm": 980, "columns": 2});
    let a = t
        .aim([5000.0, 7000.0], "roof_window.place", params.clone())
        .unwrap();
    assert_eq!(a.outlines.len(), 2);
    assert_eq!(a.input["plane_id"], 2);
    assert!(t.aim([20_000.0, 0.0], PLACE_COMMANDS[1], params).is_none());
}

/// REQ-07 : au bord du toit, l'emprise est montrée avec le refus de la commande.
#[test]
fn req07_refus() {
    let t = T::new();
    let a = t
        .aim([200.0, 2500.0], "dormer.create", dormer("roof"))
        .unwrap();
    assert_eq!(a.error.unwrap().code, "dormer_out_of_plane");
    assert_eq!(a.outlines[0].len(), 4);
    let w = json!({"width_mm": 780, "height_mm": 980});
    let a = t.aim([5000.0, 4900.0], "roof_window.place", w).unwrap();
    assert_eq!(a.error.unwrap().code, "opening_out_of_plane");
}

/// REQ-08 : la pente réglée à la main vaut pour le type choisi ; un autre type repart de la sienne,
/// `null` la rend sans changer le type, et l'annulation comme le rejeu retrouvent les mêmes.
#[test]
fn req08_pente_office_au_changement_de_type() {
    let mut t = T::new();
    let roof = t.ws.docs[&t.doc].project.levels[0].roofs[0].id;
    let plane =
        t.run("roof.pick", json!({"doc": t.doc, "point": [5000, 1200]}))["plane_index"].clone();
    let id = t.run(
        "dormer.create",
        json!({"doc": t.doc, "roof_id": roof, "plane_id": plane, "kind": "hip", "position": [5000, 1200], "width_mm": 1200, "height_mm": 1000, "slope_deg": 50}),
    )["dormer_id"]
        .clone();
    let slopes = |t: &mut T| {
        let set = t.ws.docs[&t.doc].project.levels[0].roofs[0].dormers[0].slope_deg;
        let shown = t.run("object.get", json!({"doc": t.doc, "object_id": id}));
        (
            set,
            shown["object"]["properties"]["slope_deg"].as_f64().unwrap(),
        )
    };
    let set = |t: &mut T, mut input: Value| {
        input["doc"] = json!(t.doc);
        input["dormer_id"] = id.clone();
        t.run("dormer.update", input)["slope_reset"].clone()
    };
    assert_eq!(slopes(&mut t), (Some(50.0), 50.0));
    assert_eq!(set(&mut t, json!({"kind": "hip"})), Value::Null);
    assert_eq!(slopes(&mut t), (Some(50.0), 50.0), "même type");
    assert_eq!(set(&mut t, json!({"kind": "shed"})), true);
    assert_eq!(slopes(&mut t), (None, 15.0), "un tiers du pan");
    set(&mut t, json!({"slope_deg": 20}));
    assert_eq!(set(&mut t, json!({"kind": "reverse"})), true);
    assert_eq!(slopes(&mut t), (None, 15.0));
    let doc = json!({"doc": t.doc});
    t.run("history.undo", doc.clone());
    assert_eq!(slopes(&mut t), (Some(20.0), 20.0));
    t.run("history.redo", doc.clone());
    assert_eq!(slopes(&mut t), (None, 15.0));
    set(&mut t, json!({"kind": "gable", "slope_deg": 30}));
    assert_eq!(
        slopes(&mut t),
        (Some(30.0), 30.0),
        "pente donnée avec le type"
    );
    set(&mut t, json!({"slope_deg": null}));
    assert_eq!(slopes(&mut t), (None, 45.0));
    let copy = t.run("history.replay", doc)["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        t.ws.docs[&copy].project.levels[0].roofs,
        t.ws.docs[&t.doc].project.levels[0].roofs
    );
}
