//! Tests de la story S06.2 : état de la vue 3D, caméra orbite et visite, collisions (sans GPU).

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
    rdc: String,
}

impl T {
    /// Pièce de 8 × 6 m en murs de 200, porte de 900 au sud (x de 1000 à 1900).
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
        let rdc = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self { reg, ws, doc, rdc };
        let walls = t.ok(
            "wall.create",
            json!({"level_id": t.rdc, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
        );
        let south = walls["wall_ids"][0].clone();
        t.ok(
            "door.place",
            json!({"wall_id": south, "offset": 1000, "width": 900, "height": 2100, "kind": "swing"}),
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

    fn get(&mut self) -> Value {
        self.ok("view.3d.get", json!({}))
    }
}

fn v3(v: &Value) -> [f64; 3] {
    [
        v[0].as_f64().unwrap(),
        v[1].as_f64().unwrap(),
        v[2].as_f64().unwrap(),
    ]
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() < tol
}

#[test]
fn vue_3d_creee_avec_le_document() {
    let mut t = T::new();
    let g = t.get();
    assert_eq!(g["view_id"], "3d");
    assert_eq!(g["mode"], "orbit");
    assert_eq!(g["auto"], true);
    assert_eq!(g["eye_height"], 1600.0);
    // Cadrage automatique : vise le milieu de la maison, depuis le sud-ouest, en surplomb.
    let (p, c) = (v3(&g["position"]), v3(&g["target"]));
    assert!(
        close(c[0], 4000.0, 1.0) && close(c[1], 3000.0, 1.0),
        "{c:?}"
    );
    assert!(p[0] < 0.0 && p[1] < 0.0 && p[2] > c[2], "{p:?}");
    assert_eq!(
        t.run("view.3d.get", json!({"view_id": "autre"}))
            .unwrap_err()
            .code,
        "view_not_found"
    );
}

#[test]
fn req11_set_camera() {
    let mut t = T::new();
    let before = t.ws.docs[&t.doc].project.clone();
    let out = t.ok(
        "view.3d.set_camera",
        json!({"view_id": "3d", "position": [-5000, -4000, 3000], "target": [4000, 3000, 1000], "fov_deg": 60}),
    );
    assert_eq!(out["view_id"], "3d");
    let g = t.get();
    assert_eq!(g["position"], json!([-5000.0, -4000.0, 3000.0]));
    assert_eq!(g["target"], json!([4000.0, 3000.0, 1000.0]));
    assert_eq!(g["fov_deg"], 60.0);
    assert_eq!(g["auto"], false);
    // État d'affichage : hors historique, le modèle ne change pas.
    assert_eq!(t.ws.docs[&t.doc].project, before);
    let e = t
        .run(
            "view.3d.set_camera",
            json!({"view_id": "x", "position": [0, 0, 0], "target": [1, 1, 1]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
    let e = t
        .run(
            "view.3d.set_camera",
            json!({"position": [5, 5, 5], "target": [5, 5, 5]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req03_orbite_par_commande() {
    let mut t = T::new();
    t.ok(
        "view.3d.set_camera",
        json!({"position": [4000, -7000, 1000], "target": [4000, 3000, 1000]}),
    );
    // Glisser de 100 px = 90° (réglage de l'interface) : la caméra passe à l'est de la cible.
    let out = t.ok("view.3d.orbit", json!({"yaw_deg": 90}));
    let p = v3(&out["position"]);
    assert!(
        close(p[0], 14000.0, 1e-6) && close(p[1], 3000.0, 1e-6),
        "{p:?}"
    );
    assert_eq!(out["target"], json!([4000.0, 3000.0, 1000.0]));
    let out = t.ok("view.3d.orbit", json!({"zoom": 0.5}));
    let p = v3(&out["position"]);
    assert!(close(p[0], 9000.0, 1e-6), "{p:?}");
}

#[test]
fn req04_visite_hauteur_constante() {
    let mut t = T::new();
    t.ok(
        "view.3d.set_camera",
        json!({"position": [4000, -7000, 9000], "target": [4000, 2000, 1000]}),
    );
    t.ok("view.3d.mode", json!({"mode": "walk"}));
    let g = t.get();
    assert_eq!(g["mode"], "walk");
    // Entrée en visite : au point visé, à hauteur d'œil, regard vers le nord.
    let p = v3(&g["position"]);
    assert_eq!(p, [4000.0, 2000.0, 1600.0]);
    let c = v3(&g["target"]);
    assert!(c[1] > p[1] && close(c[0], 4000.0, 1e-6));
    // Touche avant pendant 1 s à 1 m/s : un mètre plus loin, même hauteur.
    let out = t.ok("view.3d.walk", json!({"forward": 1000}));
    assert_eq!(v3(&out["position"]), [4000.0, 3000.0, 1600.0]);
    assert_eq!(out["blocked"], false);
    // Pivot à gauche de 90° puis pas de côté à droite : vers le nord.
    let out = t.ok("view.3d.walk", json!({"turn_deg": 90, "right": 500}));
    let p = v3(&out["position"]);
    assert!(
        close(p[0], 4000.0, 1e-6) && close(p[1], 3500.0, 1e-6),
        "{p:?}"
    );
    // Hauteur d'œil réglable.
    t.ok("view.3d.mode", json!({"eye_height": 1200}));
    assert!(close(v3(&t.get()["position"])[2], 1200.0, 1e-6));
}

/// S24.24/REQ-05 : cadrage automatique visé hors de la grande pièce ; la visite part du milieu de
/// celle-ci, le regard dégagé.
#[test]
fn s24_24_visite_depuis_la_plus_grande_piece() {
    let mut t = T::new();
    // Séjour de 6 m à l'est d'une cloison, deux petites pièces à l'ouest.
    t.ok(
        "wall.create",
        json!({"level_id": t.rdc, "points": [[2000, 0], [2000, 6000]], "thickness": 100}),
    );
    t.ok(
        "wall.create",
        json!({"level_id": t.rdc, "points": [[0, 3000], [2000, 3000]], "thickness": 100}),
    );
    t.ok(
        "view.3d.set_camera",
        json!({"position": [1000, -9000, 6000], "target": [-3000, -2000, 1000]}),
    );
    t.ok("view.3d.mode", json!({"mode": "walk"}));
    let g = t.get();
    let (p, c) = (v3(&g["position"]), v3(&g["target"]));
    assert!(p[0] > 2300.0 && p[0] < 7650.0, "{p:?}");
    assert!(p[1] > 350.0 && p[1] < 5650.0, "{p:?}");
    assert_eq!([p[2], c[2]], [1600.0, 1600.0]);
    // Deux mètres devant soi, sans mur.
    let out = t.ok("view.3d.walk", json!({"forward": 2000}));
    assert_eq!(out["blocked"], false);
}

#[test]
fn req05_arret_devant_le_mur() {
    let mut t = T::new();
    t.ok(
        "view.3d.set_camera",
        json!({"position": [4000, 2000, 1600], "target": [4000, 3000, 1600]}),
    );
    t.ok("view.3d.mode", json!({"mode": "walk"}));
    let out = t.ok("view.3d.walk", json!({"forward": 10000}));
    assert_eq!(out["blocked"], true);
    let y = v3(&out["position"])[1];
    // Face intérieure du mur nord à 5 900 ; rayon du visiteur 250.
    assert!(y <= 5650.0 + 1e-6 && y > 5500.0, "{y}");
    // Sortie par la porte du sud : rien n'arrête.
    t.ok(
        "view.3d.set_camera",
        json!({"position": [1450, 1500, 1600], "target": [1450, 0, 1600]}),
    );
    let out = t.ok("view.3d.walk", json!({"forward": 3000}));
    assert_eq!(out["blocked"], false);
    assert!(close(v3(&out["position"])[1], -1500.0, 1e-6));
}

#[test]
fn orbite_sans_collision() {
    let mut t = T::new();
    t.ok(
        "view.3d.set_camera",
        json!({"position": [4000, 2000, 1600], "target": [4000, 3000, 1600]}),
    );
    // En orbite, `walk` déplace la vue sans collision.
    let out = t.ok("view.3d.walk", json!({"forward": 10000}));
    assert_eq!(out["blocked"], false);
    assert!(close(v3(&out["position"])[1], 12000.0, 1e-6));
}

#[test]
fn req08_niveaux_visibles() {
    let mut t = T::new();
    let r1 = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.ok(
        "wall.create",
        json!({"level_id": r1, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
    );
    let all = v3(&t.get()["target"]);
    t.ok("view.3d.mode", json!({"visible_levels": [t.rdc.clone()]}));
    let g = t.get();
    assert_eq!(g["visible_levels"], json!([t.rdc.clone()]));
    // La caméra reste où elle est, même automatique (S24.24).
    assert_eq!(v3(&g["target"]), all);
    t.ok("view.3d.mode", json!({"visible_levels": null}));
    assert!(t.get().get("visible_levels").is_none());
    let e = t
        .run(
            "view.3d.mode",
            json!({"visible_levels": ["0193d2a1-0000-7000-8000-00000000ffff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}
