//! S11.1 : feuilles de mise en page (`sheet.*`) et fenêtres de vue à l'échelle (`viewport.*`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::sheet::{Placement, SCALES};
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
        Self { reg, ws, doc }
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

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.run(name, input).expect_err("erreur attendue")
    }

    fn level(&self) -> String {
        self.ws.docs[&self.doc].project.levels[0].id.to_string()
    }

    /// Murs d'une maison `w` × `h` mm.
    fn house(&mut self, w: f64, h: f64) {
        let l = self.level();
        self.ok(
            "wall.create",
            json!({"level_id": l, "points": [[0, 0], [w, 0], [w, h], [0, h]], "closed": true, "thickness": 200}),
        );
    }

    /// Vue enregistrée « Plan RDC » cadrée sur `bbox`.
    fn plan_view(&mut self, bbox: Option<[f64; 4]>) -> String {
        let mut input = json!({"name": "Plan RDC", "level_id": self.level(), "scale": "1:50"});
        if let Some(b) = bbox {
            input["bbox"] = json!(b);
        }
        self.ok("view.save", input)["view_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn sheet(&mut self, format: &str, orientation: &str) -> String {
        self.ok(
            "sheet.create",
            json!({"name": format!("Feuille {format}"), "format": format, "orientation": orientation}),
        )["sheet_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn sheets(&mut self) -> Vec<Value> {
        self.ok("sheet.list", json!({}))["sheets"]
            .as_array()
            .unwrap()
            .clone()
    }
}

#[test]
fn req01_a3_paysage() {
    let mut t = T::new();
    let out = t.ok(
        "sheet.create",
        json!({"name": "Plans", "format": "A3", "orientation": "landscape"}),
    );
    assert_eq!(out["number"], 1);
    let s = &t.sheets()[0];
    assert_eq!(s["sheet_id"], out["sheet_id"]);
    assert_eq!(s["size_mm"], json!([420.0, 297.0]));
    assert_eq!(s["format"], "A3");
    assert_eq!(s["orientation"], "landscape");
    assert!(s["viewports"].as_array().unwrap().is_empty());
    // Annulation : la feuille disparaît.
    t.ok("history.undo", json!({}));
    assert!(t.sheets().is_empty());
}

#[test]
fn req02_formats_iso_216_et_personnalise() {
    let mut t = T::new();
    let expected = [
        ("A4", [210.0, 297.0]),
        ("A3", [297.0, 420.0]),
        ("A2", [420.0, 594.0]),
        ("A1", [594.0, 841.0]),
        ("A0", [841.0, 1189.0]),
    ];
    for (f, _) in expected {
        t.sheet(f, "portrait");
        t.sheet(f, "landscape");
    }
    let sheets = t.sheets();
    for (i, (f, size)) in expected.iter().enumerate() {
        assert_eq!(sheets[2 * i]["size_mm"], json!(size), "{f} portrait");
        assert_eq!(
            sheets[2 * i + 1]["size_mm"],
            json!([size[1], size[0]]),
            "{f} paysage"
        );
    }
    // Personnalisé en mm, rangé selon l'orientation.
    let id = t.ok(
        "sheet.create",
        json!({"name": "Bandeau", "format": "custom", "width_mm": 300, "height_mm": 1000, "orientation": "landscape"}),
    )["sheet_id"]
        .clone();
    let s = t
        .sheets()
        .into_iter()
        .find(|s| s["sheet_id"] == id)
        .unwrap();
    assert_eq!(s["size_mm"], json!([1000.0, 300.0]));
    // Personnalisé sans dimensions, ou ISO avec : refusé.
    let e = t.err(
        "sheet.create",
        json!({"name": "X", "format": "custom", "orientation": "portrait"}),
    );
    assert_eq!(e.code, "invalid_input");
    let e = t.err(
        "sheet.create",
        json!({"name": "X", "format": "A4", "width_mm": 100, "orientation": "portrait"}),
    );
    assert_eq!(e.code, "invalid_input");
    let e = t.err(
        "sheet.create",
        json!({"name": "X", "format": "custom", "width_mm": 0, "height_mm": 100, "orientation": "portrait"}),
    );
    assert_eq!(e.code, "invalid_input");
    let e = t.err(
        "sheet.create",
        json!({"name": "X", "format": "B5", "orientation": "portrait"}),
    );
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req03_marges_et_cadre() {
    let mut t = T::new();
    let a4 = t.sheet("A4", "portrait");
    let s = &t.sheets()[0];
    assert_eq!(s["margins_mm"], json!([10.0, 10.0, 10.0, 10.0]));
    assert_eq!(s["frame_mm"], json!([10.0, 10.0, 200.0, 287.0]));
    // Marges réglables, par côté.
    t.ok(
        "sheet.update",
        json!({"sheet_id": a4, "margins_mm": [5, 10, 15, 20]}),
    );
    assert_eq!(t.sheets()[0]["frame_mm"], json!([20.0, 15.0, 200.0, 292.0]));
    // Marges qui ne laissent aucun cadre : refusé ; annulation : valeurs précédentes.
    let e = t.err("sheet.update", json!({"sheet_id": a4, "margins_mm": 150}));
    assert_eq!(e.code, "invalid_input");
    let e = t.err("sheet.update", json!({"sheet_id": a4, "margins_mm": -1}));
    assert_eq!(e.code, "invalid_input");
    t.ok("history.undo", json!({}));
    assert_eq!(t.sheets()[0]["frame_mm"], json!([10.0, 10.0, 200.0, 287.0]));
    let e = t.err(
        "sheet.update",
        json!({"sheet_id": "01900000-0000-7000-8000-0000000000ff", "name": "Y"}),
    );
    assert_eq!(e.code, "sheet_not_found");
}

#[test]
fn req04_req06_fenetre_de_vue_a_l_echelle() {
    let mut t = T::new();
    t.house(5000.0, 4000.0);
    let view = t.plan_view(None);
    let a3 = t.sheet("A3", "landscape");
    let out = t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 200, 150], "scale": "1:50"}),
    );
    assert!(out["warnings"].as_array().unwrap().is_empty());
    let vp = &t.sheets()[0]["viewports"][0];
    assert_eq!(vp["viewport_id"], out["viewport_id"]);
    assert_eq!(vp["kind"], "plan");
    assert_eq!(vp["view_name"], "Plan RDC");
    assert_eq!(vp["scale"], "1:50");
    assert_eq!(vp["clipped"], false);
    // Centre : milieu des murs (emprise, épaisseur comprise).
    assert_eq!(vp["center"], json!([2500.0, 2000.0]));
    // REQ-06 : partie visible = cadre × échelle ; un mur de 5000 mm fait 100 mm sur la feuille.
    assert_eq!(
        vp["window"],
        json!([-2500.0, -1750.0, 7500.0, 5750.0]),
        "200 × 150 mm au 1:50"
    );
    let pl = Placement {
        scale: 50,
        center: [2500.0, 2000.0],
        rect: [20.0, 20.0, 200.0, 150.0],
    };
    let a = pl.to_paper([0.0, 0.0]);
    let b = pl.to_paper([5000.0, 0.0]);
    assert!((b[0] - a[0] - 100.0).abs() < 1e-9);
    assert_eq!(pl.to_paper([2500.0, 2000.0]), [120.0, 95.0]);
    // Vue inconnue, feuille inconnue, cadre hors de la feuille.
    let e = t.err(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": "01900000-0000-7000-8000-0000000000ff", "rect_mm": [20, 20, 100, 100]}),
    );
    assert_eq!(e.code, "view_not_found");
    let e = t.err(
        "viewport.add",
        json!({"sheet_id": view, "view_id": view, "rect_mm": [20, 20, 100, 100]}),
    );
    assert_eq!(e.code, "sheet_not_found");
    let e = t.err(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [400, 20, 100, 100]}),
    );
    assert_eq!(e.code, "invalid_input");
    let e = t.err(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 0, 100]}),
    );
    assert_eq!(e.code, "invalid_input");
    // Annulation : la fenêtre est retirée.
    t.ok("history.undo", json!({}));
    assert!(t.sheets()[0]["viewports"].as_array().unwrap().is_empty());
}

#[test]
fn req05_echelles() {
    let mut t = T::new();
    t.house(5000.0, 4000.0);
    let view = t.plan_view(None);
    let a0 = t.sheet("A0", "landscape");
    for s in SCALES {
        let out = t.ok(
            "viewport.add",
            json!({"sheet_id": a0, "view_id": view, "rect_mm": [20, 20, 400, 300], "scale": format!("1:{s}")}),
        );
        let id = out["viewport_id"].clone();
        let vp = t.sheets()[0]["viewports"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["viewport_id"] == id)
            .unwrap()
            .clone();
        assert_eq!(vp["scale"], format!("1:{s}"));
    }
    // Échelle libre, en nombre ou en texte.
    let out = t.ok(
        "viewport.add",
        json!({"sheet_id": a0, "view_id": view, "rect_mm": [20, 20, 400, 300], "scale": 75}),
    );
    let id = out["viewport_id"].clone();
    t.ok(
        "viewport.update",
        json!({"viewport_id": id, "scale": "1:33"}),
    );
    let vp = t.sheets()[0]["viewports"][7].clone();
    assert_eq!(vp["scale"], "1:33");
    assert_eq!(vp["scale_override"], "1:33");
    // Retour à l'échelle de la vue.
    t.ok("viewport.update", json!({"viewport_id": id, "scale": null}));
    let vp = t.sheets()[0]["viewports"][7].clone();
    assert_eq!(vp["scale"], "1:50");
    assert!(vp.get("scale_override").is_none());
    // Échelle invalide.
    let e = t.err(
        "viewport.add",
        json!({"sheet_id": a0, "view_id": view, "rect_mm": [20, 20, 400, 300], "scale": "1:0"}),
    );
    assert_eq!(e.code, "invalid_scale");
    let e = t.err(
        "viewport.update",
        json!({"viewport_id": id, "scale": "deux"}),
    );
    assert_eq!(e.code, "invalid_scale");
}

#[test]
fn req07_plan_et_deux_facades() {
    let mut t = T::new();
    t.house(8000.0, 6000.0);
    let plan = t.plan_view(None);
    let south = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south", "scale": 100}),
    )["view_ids"][0]
        .clone();
    let north = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "north", "scale": 100}),
    )["view_ids"][0]
        .clone();
    let a1 = t.sheet("A1", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": plan, "rect_mm": [20, 200, 400, 300]}),
    );
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": south, "rect_mm": [440, 300, 200, 100]}),
    );
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": north, "rect_mm": [440, 150, 200, 100]}),
    );
    let vps = t.sheets()[0]["viewports"].as_array().unwrap().clone();
    assert_eq!(vps.len(), 3);
    let kinds: Vec<&str> = vps.iter().map(|v| v["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["plan", "elevation", "elevation"]);
    // Échelle de chaque vue par défaut.
    let scales: Vec<&str> = vps.iter().map(|v| v["scale"].as_str().unwrap()).collect();
    assert_eq!(scales, ["1:50", "1:100", "1:100"]);
    assert!(vps.iter().all(|v| v["clipped"] == false));
    // Une coupe se pose aussi.
    let l = t.level();
    let cut = t.ok(
        "section.create",
        json!({"level_id": l, "line": [[-1000, 3000], [9000, 3000]], "look": "left"}),
    )["view_id"]
        .clone();
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": cut, "rect_mm": [20, 20, 300, 150], "scale": "1:100"}),
    );
    assert_eq!(t.sheets()[0]["viewports"][3]["kind"], "section");
    // Coupe supprimée ensuite : cadre vide, signalé.
    t.ok("section.delete", json!({"view_id": cut}));
    let vp = t.sheets()[0]["viewports"][3].clone();
    assert_eq!(vp["kind"], "missing");
    assert!(vp.get("scale").is_none());
}

#[test]
fn req09_vue_qui_deborde_rognee_et_signalee() {
    let mut t = T::new();
    t.house(15000.0, 8000.0);
    let view = t.plan_view(None);
    let a4 = t.sheet("A4", "portrait");
    let out = t.ok(
        "viewport.add",
        json!({"sheet_id": a4, "view_id": view, "rect_mm": [10, 10, 190, 277], "scale": "1:50"}),
    );
    let w = out["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["code"], "viewport_clipped");
    assert_eq!(w[0]["message_key"], "warning-viewport-clipped");
    assert_eq!(w[0]["params"]["viewport_id"], out["viewport_id"]);
    assert_eq!(t.sheets()[0]["viewports"][0]["clipped"], true);
    // Au 1:100 la vue tient dans le cadre : plus d'avertissement.
    let out = t.ok(
        "viewport.update",
        json!({"viewport_id": out["viewport_id"], "scale": "1:100"}),
    );
    assert!(out["warnings"].as_array().unwrap().is_empty());
    assert_eq!(t.sheets()[0]["viewports"][0]["clipped"], false);
    // Centre décalé : le dessin sort à nouveau du cadre.
    let id = out["viewport_id"].clone();
    let out = t.ok(
        "viewport.update",
        json!({"viewport_id": id, "center": [0, 0]}),
    );
    assert_eq!(out["warnings"][0]["code"], "viewport_clipped");
    assert_eq!(t.sheets()[0]["viewports"][0]["center_fixed"], true);
    t.ok(
        "viewport.update",
        json!({"viewport_id": id, "center": null}),
    );
    assert_eq!(t.sheets()[0]["viewports"][0]["clipped"], false);
}

#[test]
fn req10_la_feuille_suit_le_modele() {
    let mut t = T::new();
    t.house(5000.0, 4000.0);
    // Cadrage large : il ne limite pas le dessin.
    let view = t.plan_view(Some([-5000.0, -5000.0, 30000.0, 30000.0]));
    let a3 = t.sheet("A3", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 200, 150], "scale": "1:50"}),
    );
    assert_eq!(t.sheets()[0]["viewports"][0]["clipped"], false);
    // Mur ajouté loin : le dessin s'étend, le centre suit, la fenêtre rogne.
    let l = t.level();
    t.ok(
        "wall.create",
        json!({"level_id": l, "points": [[5000, 0], [14000, 0]]}),
    );
    let vp = t.sheets()[0]["viewports"][0].clone();
    assert_eq!(vp["clipped"], true);
    assert_eq!(vp["center"][0], 7000.0);
}

#[test]
fn req11_numeros_et_ordre() {
    let mut t = T::new();
    let a = t.sheet("A4", "portrait");
    let b = t.sheet("A3", "portrait");
    let c = t.ok(
        "sheet.create",
        json!({"name": "Façades", "format": "A2", "orientation": "landscape"}),
    );
    assert_eq!(c["number"], 3);
    let c = c["sheet_id"].as_str().unwrap().to_owned();
    // C passe en premier : A et B suivent.
    t.ok("sheet.update", json!({"sheet_id": c, "order": 1}));
    let order: Vec<(String, u64)> = t
        .sheets()
        .iter()
        .map(|s| {
            (
                s["sheet_id"].as_str().unwrap().to_owned(),
                s["number"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(order, [(c.clone(), 1), (a.clone(), 2), (b.clone(), 3)]);
    let e = t.err("sheet.update", json!({"sheet_id": a, "order": 4}));
    assert_eq!(e.code, "invalid_input");
    // Suppression : les numéros se resserrent ; annulation : la feuille revient à sa place.
    t.ok("sheet.delete", json!({"sheet_id": a}));
    let numbers: Vec<Value> = t.sheets().iter().map(|s| s["sheet_id"].clone()).collect();
    assert_eq!(numbers, [json!(c), json!(b)]);
    t.ok("history.undo", json!({}));
    assert_eq!(t.sheets()[1]["sheet_id"], json!(a));
    let e = t.err(
        "sheet.delete",
        json!({"sheet_id": "01900000-0000-7000-8000-0000000000ff"}),
    );
    assert_eq!(e.code, "sheet_not_found");
}

/// S06.6/REQ-09 : une vue posée sur une feuille ne se supprime pas.
#[test]
fn s06_6_req09_vue_utilisee() {
    let mut t = T::new();
    let view = t.plan_view(None);
    let a3 = t.sheet("A3", "landscape");
    let vp = t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 200, 150]}),
    )["viewport_id"]
        .clone();
    let e = t.err("view.delete", json!({"view_id": view}));
    assert_eq!(e.code, "view_in_use");
    assert_eq!(e.path, "/view_id");
    t.ok("viewport.delete", json!({"viewport_id": vp}));
    t.ok("view.delete", json!({"view_id": view}));
    let e = t.err("viewport.delete", json!({"viewport_id": vp}));
    assert_eq!(e.code, "viewport_not_found");
    let e = t.err(
        "viewport.update",
        json!({"viewport_id": vp, "rect_mm": [0, 0, 10, 10]}),
    );
    assert_eq!(e.code, "viewport_not_found");
}

/// Les feuilles sont enregistrées dans le projet, relues à l'identique et rejouées avec les
/// mêmes identifiants.
#[test]
fn feuilles_enregistrees_et_rejouees() {
    let mut t = T::new();
    t.house(5000.0, 4000.0);
    let view = t.plan_view(Some([0.0, 0.0, 5000.0, 4000.0]));
    let a3 = t.sheet("A3", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 200, 150], "scale": "1:100", "center": [2500, 2000]}),
    );
    let p = &t.ws.docs[&t.doc].project;
    let bytes = plancraft_model::write_project(p);
    assert_eq!(&plancraft_model::read_project(&bytes).unwrap(), p);
    let before = p.sheets.clone();
    // Annuler les deux commandes puis rétablir : mêmes feuilles, mêmes identifiants.
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.sheets.is_empty());
    t.ok("history.redo", json!({}));
    t.ok("history.redo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.sheets, before);
}
