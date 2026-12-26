//! Tests de la story S06.1 : état de la vue plan, caméra, grille, coordonnées.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::{
    format_coords, grid_step, style, PlanView, EMPTY_EXTENT, GRID_MIN_PX, PX_PER_MM,
};
use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_model::LengthUnit;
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
        if name.starts_with("view.") && input.get("view_id").is_none() {
            input["view_id"] = "plan".into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn get(&mut self) -> Value {
        self.ok("view.get", json!({}))
    }

    fn view(&self) -> PlanView {
        self.ws.docs[&self.doc].views["plan"].clone()
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn vue_plan_creee_avec_le_document() {
    let mut t = T::new();
    let v = t.get();
    assert_eq!(v["style_id"], "standard");
    assert_eq!(v["scale"], "1:50");
    assert_eq!(v["zoom"], 1.0);
    // Niveau affiché par défaut : le rez-de-chaussée du projet neuf.
    let rdc = t.ok("level.list", json!({}))["levels"][0]["level_id"].clone();
    assert_eq!(v["level_id"], rdc);
    let e = t.run("view.get", json!({"view_id": "coupe"})).unwrap_err();
    assert_eq!(e.code, "view_not_found");
}

#[test]
fn req01_niveau_actif_et_annulation() {
    let mut t = T::new();
    let etage = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.ok(
        "view.plan.set",
        json!({"level_id": etage, "style_id": "electricite", "scale": "1:100", "cut_height": 1200}),
    );
    let v = t.get();
    assert_eq!(v["level_id"], etage);
    assert_eq!(v["style_id"], "electricite");
    assert_eq!(v["scale"], "1:100");
    assert_eq!(v["cut_height"], 1200.0);
    // Annulation : valeurs précédentes.
    t.ok("history.undo", json!({}));
    let v = t.get();
    assert_eq!(v["style_id"], "standard");
    assert_eq!(v["scale"], "1:50");
    assert_ne!(v["level_id"], etage);
    // Erreurs.
    let e = t
        .run("view.plan.set", json!({"style_id": "fluo"}))
        .unwrap_err();
    assert_eq!(e.code, "style_not_found");
    let e = t.run("view.plan.set", json!({"scale": "1:0"})).unwrap_err();
    assert_eq!(e.code, "invalid_scale");
    let e = t
        .run(
            "view.plan.set",
            json!({"level_id": "01a24f84-4c00-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

/// #649 : montrer un autre niveau ne touche ni au projet ni à l'historique.
#[test]
fn niveau_montre_sans_historique() {
    let mut t = T::new();
    let level = |t: &mut T, name: &str| {
        t.ok(
            "level.create",
            json!({"name": name, "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .clone()
    };
    let r1 = level(&mut t, "R+1");
    level(&mut t, "R+2");
    t.ok("history.undo", json!({}));
    let before = t.ok("history.list", json!({}));
    t.ok("view.show_level", json!({"level_id": r1}));
    assert_eq!(t.get()["level_id"], r1);
    assert_eq!(t.ok("history.list", json!({})), before);
    // L'opération annulée se rétablit encore, et le niveau montré reste.
    t.ok("history.redo", json!({}));
    let names = t.ok("level.list", json!({}))["levels"].to_string();
    assert!(names.contains("R+2"), "{names}");
    assert_eq!(t.get()["level_id"], r1);
    // Sans niveau : le plan de toiture, que ce projet n'a pas.
    let e = t.run("view.show_level", json!({})).unwrap_err();
    assert_eq!(e.code, "roof_not_found");
    let e = t
        .run(
            "view.show_level",
            json!({"level_id": "01a24f84-4c00-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

#[test]
fn req02_req05_echelle_et_zoom_papier() {
    // Mur de 200 mm au 1:50, zoom 100 % : 4 mm à l'écran.
    let v = PlanView::default();
    let mm_ecran = 200.0 * v.px_per_mm() / PX_PER_MM;
    assert!(close(mm_ecran, 4.0), "{mm_ecran}");
    // Au 1:100, deux fois plus petit ; l'épaisseur des traits reste en mm papier (rendu).
    let v = PlanView {
        scale: 100,
        ..PlanView::default()
    };
    assert!(close(200.0 * v.px_per_mm() / PX_PER_MM, 2.0));
}

#[test]
fn req06_zoom_autour_du_point_sous_le_curseur() {
    let mut t = T::new();
    let before = t.view();
    let angle = [2500.0, 1000.0];
    let ecran = before.to_screen(angle);
    let r = t.ok("view.zoom", json!({"factor": 2.5, "center": angle}));
    assert!(close(r["zoom"].as_f64().unwrap(), 2.5));
    let after = t.view();
    let ecran2 = after.to_screen(angle);
    assert!(close(ecran[0], ecran2[0]) && close(ecran[1], ecran2[1]));
    // Bornes.
    let r = t.ok("view.zoom", json!({"factor": 10000}));
    assert_eq!(r["zoom"], 1000.0);
}

#[test]
fn req07_deplacement() {
    let mut t = T::new();
    let c = t.view().center;
    t.ok("view.pan", json!({"dx": 500, "dy": -250}));
    let c2 = t.view().center;
    assert!(close(c2[0], c[0] + 500.0) && close(c2[1], c[1] - 250.0));
    // Écran ↔ projet : aller-retour exact.
    let v = t.view();
    let p = v.to_world(v.to_screen([123.0, -456.0]));
    assert!(close(p[0], 123.0) && close(p[1], -456.0));
}

#[test]
fn req09_cadrer() {
    let mut t = T::new();
    t.ok("view.zoom", json!({"factor": 7}));
    let r = t.ok("view.fit", json!({}));
    assert_eq!(r["bbox"], json!(EMPTY_EXTENT));
    let v = t.view();
    let visible = v.visible();
    assert!(visible[0] <= EMPTY_EXTENT[0] && visible[1] <= EMPTY_EXTENT[1]);
    assert!(visible[2] >= EMPTY_EXTENT[2] && visible[3] >= EMPTY_EXTENT[3]);
    // Le rectangle occupe la fenêtre à la marge près (90 % de la plus petite dimension).
    let h = (visible[3] - visible[1]) * 0.9;
    assert!(close(h, EMPTY_EXTENT[3] - EMPTY_EXTENT[1]), "{visible:?}");
    let e = t
        .run(
            "view.fit",
            json!({"object_ids": ["01a24f84-4c00-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "object_not_found");
}

#[test]
fn req10_pas_de_grille_suit_le_zoom() {
    let v = PlanView::default();
    let pas = grid_step(v.px_per_mm(), GRID_MIN_PX);
    let mut v10 = v.clone();
    v10.zoom_at(10.0, v.center);
    let pas10 = grid_step(v10.px_per_mm(), GRID_MIN_PX);
    assert!(close(pas / pas10, 10.0), "{pas} {pas10}");
    // Suite 1, 2, 5 et écart minimal respecté.
    for k in [0.001, 0.0137, 0.2, 3.3, 47.0] {
        let s = grid_step(k, 12.0);
        assert!(s * k >= 12.0 - 1e-9, "{k} {s}");
        let m = s / 10f64.powf(s.log10().floor());
        assert!([1.0, 2.0, 5.0].iter().any(|x| close(*x, m)), "{s}");
    }
    let mut t = T::new();
    assert!(t.get()["grid_step"].as_f64().unwrap() > 0.0);
}

#[test]
fn req13_coordonnees_dans_l_unite_du_projet() {
    assert_eq!(
        format_coords([2500.0, 1000.0], LengthUnit::Meter, "fr"),
        "x 2,50 m y 1,00 m"
    );
    assert_eq!(
        format_coords([2500.0, -1000.0], LengthUnit::Centimeter, "en"),
        "x 250.0 cm y -100.0 cm"
    );
    assert_eq!(
        format_coords([-0.001, 12.0], LengthUnit::Millimeter, "fr"),
        "x 0 mm y 12 mm"
    );
    assert_eq!(
        format_coords([914.4, 0.0], LengthUnit::FootInch, "en"),
        "x 3′ 0.0″ y 0′ 0.0″"
    );
}

#[test]
fn req04_styles_par_categorie() {
    let elec = style("electricite").unwrap();
    let mur = elec.category("wall");
    let prise = elec.category("electrical");
    assert!(mur.color[0] > 150, "murs gris clair");
    assert_eq!(prise.color, [0, 0, 0, 255]);
    assert!(style("standard").unwrap().hatching);
    assert!(!elec.hatching);
}

/// S01.8 : niveau fantôme (REQ-01, REQ-02, REQ-06, REQ-07 et annulation).
#[test]
fn s01_8_niveau_fantome() {
    let mut t = T::new();
    let rdc = t.ok("level.list", json!({}))["levels"][0]["level_id"].clone();
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let r2 = t.ok(
        "level.create",
        json!({"name": "R+2", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.ok("view.plan.set", json!({"level_id": r1}));
    assert!(t.get().get("ghost_level_id").is_none());
    // REQ-02 : option active sans niveau choisi → niveau immédiatement inférieur.
    t.ok("view.set_ghost_level", json!({"ghost_level_id": "below"}));
    let v = t.get();
    assert_eq!(v["ghost"], "below");
    assert_eq!(v["ghost_level_id"], rdc);
    t.ok("view.set_ghost_level", json!({"ghost_level_id": "above"}));
    assert_eq!(t.get()["ghost_level_id"], r2);
    // REQ-01 : niveau choisi.
    t.ok("view.set_ghost_level", json!({"ghost_level_id": r2}));
    assert_eq!(t.get()["ghost_level_id"], r2);
    // Le fantôme suit le niveau actif : au RDC, rien en dessous.
    t.ok("view.set_ghost_level", json!({"ghost_level_id": "below"}));
    t.ok("view.plan.set", json!({"level_id": rdc}));
    assert!(t.get().get("ghost_level_id").is_none());
    t.ok("view.plan.set", json!({"level_id": r1}));
    // REQ-06 : null → plus de fantôme.
    t.ok("view.set_ghost_level", json!({"ghost_level_id": null}));
    let v = t.get();
    assert!(v.get("ghost").is_none() && v.get("ghost_level_id").is_none());
    // Annulation : valeur précédente.
    t.ok("history.undo", json!({}));
    assert_eq!(t.get()["ghost"], "below");
    // REQ-07 : niveau inconnu.
    let e = t
        .run(
            "view.set_ghost_level",
            json!({"ghost_level_id": "01a24f84-4c00-7000-8000-00000000ffff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    assert_eq!(e.path.as_str(), "/ghost_level_id");
    let e = t
        .run("view.set_ghost_level", json!({"ghost_level_id": "beside"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}
