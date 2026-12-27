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
            (point, 50.0),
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
        [
            "gable",
            "hip",
            "shed",
            "reverse",
            "half_hip",
            "trapezoid",
            "pediment",
            "arched",
            "oculus",
            "vent"
        ]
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

/// REQ-07 : un objet plus grand que le pan est montré autour du point visé, avec le refus de la
/// commande, dit sans identifiant.
#[test]
fn req07_refus() {
    let t = T::new();
    let mut tall = dormer("roof");
    tall["height_mm"] = json!(6000);
    let a = t.aim([5000.0, 2500.0], "dormer.create", tall).unwrap();
    let e = a.error.unwrap();
    assert_eq!(e.code, "dormer_out_of_plane");
    assert_eq!(a.input["position"], json!([5000.0, 2500.0]));
    assert_eq!(a.outlines[0].len(), 4);
    for lang in ["fr", "en"] {
        let message = e.message(lang);
        assert!(
            !message.contains('«') && !message.contains('"'),
            "{message}"
        );
    }
    let w = json!({"width_mm": 780, "height_mm": 9000});
    let a = t.aim([5000.0, 2500.0], "roof_window.place", w).unwrap();
    assert_eq!(a.error.unwrap().code, "opening_out_of_plane");
}

/// Ticket 652 : sur le grand toit de la maison d'exemple, tout clic du pan libre pose la lucarne ;
/// son emprise couvre le point visé et ses dimensions ne changent pas.
#[test]
fn pose_sur_le_grand_toit_de_l_exemple() {
    let mut t = T::new();
    t.doc = t.run("sample.open", json!({"sample": "townhouse"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let p = &t.ws.docs[&t.doc].project;
    t.level = p.levels.iter().find(|l| l.name == "Étage").unwrap().id;
    let params = json!({"kind": "gable", "width_mm": 1200, "height_mm": 1000});
    for x in (100..11_000).step_by(700) {
        for y in (-250..2700).step_by(350) {
            let at = [f64::from(x), f64::from(y)];
            let a = t.aim(at, "dormer.create", params.clone()).unwrap();
            assert_eq!(a.error, None, "{at:?}");
            let covered = |k: usize| {
                let v = a.outlines[0].iter().map(|q| q[k]);
                v.clone().fold(f64::MAX, f64::min) <= at[k] + 1e-6
                    && v.fold(f64::MIN, f64::max) >= at[k] - 1e-6
            };
            assert!(covered(0) && covered(1), "{at:?} {:?}", a.outlines);
            assert_eq!(a.input["width_mm"], 1200);
        }
    }
    // Le long de l'autre pan, une lucarne visée sur une autre est refusée.
    let mut params = params;
    params["placement"] = json!("wall");
    let a = t.aim([700.0, 4800.0], "dormer.create", params).unwrap();
    assert_eq!(a.error.unwrap().code, "roof_opening_overlap");
}

/// Double clic : le second clic au même point ne pose rien, où que le premier ait glissé, bord de
/// l'emprise compris (la position d'une lucarne est sur le bord de la sienne).
#[test]
fn double_clic() {
    let window = json!({"width_mm": 780, "height_mm": 980});
    let mut group = window.clone();
    group["columns"] = json!(2);
    let cases = [
        ("dormer.create", dormer("roof")),
        ("dormer.create", dormer("wall")),
        ("dormer.create", dormer("hanging")),
        ("roof_window.place", window),
        ("roof_window.place", group),
    ];
    for (command, params) in cases {
        for x in [100.0, 700.0, 5000.0, 9950.0] {
            for y in [50.0, 900.0, 2500.0, 3700.0, 4400.0] {
                let mut t = T::new();
                let a = t.aim([x, y], command, params.clone()).unwrap();
                if a.error.is_some() {
                    continue;
                }
                t.run(command, a.input);
                // Le second clic tremble d'un ou de quelques pixels.
                for [dx, dy] in [
                    [0.0, 0.0],
                    [0.0, -1.0],
                    [1.0, 1.0],
                    [0.0, 30.0],
                    [-30.0, -30.0],
                ] {
                    let again = t.aim([x + dx, y + dy], command, params.clone()).unwrap();
                    let label = format!("{command} {params} {x} {y} {dx} {dy} : {:?}", again.input);
                    assert!(again.error.is_some(), "{label}");
                }
            }
        }
    }
}

/// Un grand groupe, dont le pas de recherche est élargi : refusé quand il est plus haut que le pan ou
/// que le toit est chargé, posé à côté du point visé quand il tient.
#[test]
fn grand_groupe_de_fenetres() {
    let mut t = T::new();
    let group = |n: u32, height: u32| json!({"width_mm": 550, "height_mm": height, "columns": n, "rows": n, "gap_mm": 100});
    let aim = |t: &T, at: [f64; 2], params: Value| t.aim(at, "roof_window.place", params).unwrap();
    let a = aim(&t, [5000.0, 2500.0], group(10, 700));
    assert_eq!(a.error.unwrap().code, "opening_out_of_plane");
    let a = aim(&t, [300.0, 300.0], group(6, 550));
    assert_eq!(a.error, None);
    assert_ne!(a.input["position"], json!([300.0, 300.0]));
    for x in 0..6 {
        for y in [300.0, 2600.0] {
            let at = [900.0 + 1600.0 * f64::from(x), y];
            let a = t.aim(at, "dormer.create", dormer("roof")).unwrap();
            t.run("dormer.create", a.input);
        }
    }
    let a = aim(&t, [5000.0, 2500.0], group(6, 550));
    assert_eq!(a.error.unwrap().code, "roof_opening_overlap");
}

/// Ticket 653 : deux ouvertures du toit ne se recouvrent pas, à la pose, au
/// déplacement et à l'agrandissement ; se toucher est permis.
#[test]
fn recouvrement_refuse() {
    let mut t = T::new();
    let mut d = t
        .aim([5000.0, 1200.0], "dormer.create", dormer("roof"))
        .unwrap()
        .input;
    let first = t.run("dormer.create", d.clone())["dormer_id"].clone();
    let doc = t.doc.clone();
    let fails = |t: &mut T, name: &str, input: Value| {
        let before = t.ws.docs[&t.doc].project.clone();
        let e = t.reg.execute(name, input, &mut t.ws).unwrap_err();
        assert_eq!(e.code, "roof_opening_overlap", "{name}");
        assert_eq!(t.ws.docs[&t.doc].project, before);
    };
    let mut w = d.clone();
    for k in ["kind", "placement"] {
        w.as_object_mut().unwrap().remove(k);
    }
    w["width_mm"] = json!(800);
    w["position"] = json!([5000.0, 1700.0]);
    fails(&mut t, "roof_window.place", w.clone());
    fails(&mut t, "dormer.create", d.clone());
    // Bord à bord : 600 mm de demi-lucarne et 400 mm de demi-fenêtre.
    w["position"] = json!([6000.0, 1700.0]);
    let window = t.run("roof_window.place", w.clone())["window_id"].clone();
    // Deux fenêtres non plus, seules ou en groupe.
    w["position"] = json!([6500.0, 1700.0]);
    fails(&mut t, "roof_window.place", w.clone());
    w["position"] = json!([7000.0, 1700.0]);
    w["columns"] = json!(2);
    fails(&mut t, "roof_window.place", w.clone());
    w["columns"] = json!(1);
    let up = |id: &str, v: &Value, k: &str, x: Value| json!({"doc": doc, id: v, k: x});
    fails(
        &mut t,
        "roof_window.update",
        up("window_id", &window, "width_mm", json!(900)),
    );
    fails(
        &mut t,
        "roof_window.update",
        up("window_id", &window, "position", json!([5500.0, 1700.0])),
    );
    fails(
        &mut t,
        "dormer.update",
        up("dormer_id", &first, "width_mm", json!(1300)),
    );
    fails(
        &mut t,
        "dormer.update",
        up("dormer_id", &first, "position", json!([5500.0, 1200.0])),
    );
    // Ailleurs sur le même pan, les deux se posent.
    w["position"] = json!([5000.0, 3500.0]);
    d["position"] = json!([2000.0, 1200.0]);
    t.run("roof_window.place", w);
    t.run("dormer.create", d);
}

/// Un projet d'avant le contrôle, où une fenêtre recouvre une lucarne, reste modifiable.
#[test]
fn recouvrement_ancien() {
    let mut t = T::new();
    let d = t
        .aim([5000.0, 1200.0], "dormer.create", dormer("roof"))
        .unwrap()
        .input;
    t.run("dormer.create", d);
    let w = json!({"operation": "pivot", "width_mm": 800, "height_mm": 900});
    let w = t.aim([8000.0, 1700.0], "roof_window.place", w).unwrap();
    let id = t.run("roof_window.place", w.input)["window_id"].clone();
    let doc = t.doc.clone();
    let p = &mut t.ws.docs.get_mut(&doc).unwrap().project;
    p.levels[0].roofs[0].windows[0].position = [5000.0, 1700.0];
    t.run(
        "roof_window.update",
        json!({"doc": doc, "window_id": id, "open_deg": 20}),
    );
}

/// REQ-09 : pour chaque type, tout réglage que l'inspecteur montre a une valeur que la commande de
/// modification accepte telle quelle.
#[test]
fn req09_reglages_montres_acceptes() {
    use plancraft_commands::roof_opening::applies;
    let types = T::new().run("roof_opening.types", json!({}));
    let list = |k: &str| types[k].as_array().unwrap().clone();
    let mut cases = Vec::new();
    for x in list("dormers") {
        cases.push((
            "dormer.create",
            json!({"kind": x["kind"], "width_mm": x["width_mm"], "height_mm": x["height_mm"]}),
        ));
    }
    for x in list("placements") {
        cases.push(("dormer.create", dormer(x["placement"].as_str().unwrap())));
    }
    for x in list("windows") {
        cases.push((
            "roof_window.place",
            json!({"operation": x["operation"], "width_mm": x["width_mm"], "height_mm": x["height_mm"]}),
        ));
    }
    for (command, params) in cases {
        let mut t = T::new();
        let a = t.aim([5000.0, 2000.0], command, params.clone()).unwrap();
        assert!(a.error.is_none(), "{params} : {:?}", a.error);
        let out = t.run(command, a.input);
        let (update, key) = match command {
            "dormer.create" => ("dormer.update", "dormer_id"),
            _ => ("roof_window.update", "window_id"),
        };
        let object = t.run("object.get", json!({"doc": t.doc, "object_id": out[key]}));
        let object = object["object"]["properties"].clone();
        let mut shown = 0;
        for (field, value) in object.as_object().unwrap() {
            if ["id", "roof_id"].contains(&field.as_str()) || !applies(update, field, &object) {
                continue;
            }
            assert!(!value.is_null(), "{params} : {field} sans valeur");
            let mut input = json!({"doc": t.doc});
            input[key] = out[key].clone();
            input[field] = value.clone();
            t.run(update, input);
            shown += 1;
        }
        assert!(shown >= 4, "{params} : {shown}");
        let after = t.run("object.get", json!({"doc": t.doc, "object_id": out[key]}));
        assert_eq!(after["object"]["properties"], object, "{params}");
    }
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
