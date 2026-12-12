//! S05.3 : étiquettes de pièces (`room_label.style`, `room_label.move`, `room_label.list`).
//!
//! Murs de 200 mm tracés à l'axe : le nu intérieur est à 100 mm de l'axe.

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
    fn new(country: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": country}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            level,
        };
        let l = t.level.clone();
        t.ok(
            "level.update",
            json!({"level_id": l, "storey_height": 2500}),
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

    /// Murs fermés suivant `points` (axe) ; identifiants des murs.
    fn walls(&mut self, points: Value) -> Vec<String> {
        let l = self.level.clone();
        let out = self.ok(
            "wall.create",
            json!({"level_id": l, "points": points, "closed": true, "thickness": 200}),
        );
        out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    /// Pièce de `w` × `h` au nu intérieur, coin intérieur à l'origine ; identifiants des murs
    /// (bas, droite, haut, gauche).
    fn rect(&mut self, w: f64, h: f64) -> Vec<String> {
        self.walls(json!([
            [-100, -100],
            [w + 100.0, -100],
            [w + 100.0, h + 100.0],
            [-100, h + 100.0]
        ]))
    }

    fn labels(&mut self) -> Vec<Value> {
        let l = self.level.clone();
        self.ok("room_label.list", json!({"level_id": l}))["levels"][0]["labels"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn label(&mut self) -> Value {
        let all = self.labels();
        assert_eq!(all.len(), 1, "{all:?}");
        all[0].clone()
    }

    fn room_id(&mut self) -> String {
        self.label()["room_id"].as_str().unwrap().to_owned()
    }

    fn lines(&mut self) -> Vec<String> {
        self.label()["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
}

fn pt(v: &Value) -> [f64; 2] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]
}

#[test]
fn req01_piece_en_l_etiquette_loin_des_bords() {
    let mut t = T::new("FR");
    // L au nu intérieur : 6 × 2 m en bas, bras gauche de 2 × 6 m.
    t.walls(json!([
        [-100, -100],
        [6100, -100],
        [6100, 2100],
        [2100, 2100],
        [2100, 6100],
        [-100, 6100]
    ]));
    let l = t.label();
    let [x, y] = pt(&l["point"]);
    assert_eq!(l["moved"], false);
    // Dans la pièce, à au moins 1 m (demi-largeur d'un bras) de tous les bords.
    let inside_bottom = (0.0..6000.0).contains(&x) && (0.0..2000.0).contains(&y);
    let inside_left = (0.0..2000.0).contains(&x) && (0.0..6000.0).contains(&y);
    assert!(inside_bottom || inside_left, "({x}, {y})");
    let d = [x, y, 6000.0 - x, 6000.0 - y]
        .into_iter()
        .fold(f64::MAX, f64::min)
        .min(if x > 2000.0 { 2000.0 - y } else { f64::MAX })
        .min(if y > 2000.0 { 2000.0 - x } else { f64::MAX });
    assert!(d >= 999.0, "({x}, {y}) à {d} mm du bord");
}

#[test]
fn req02_req04_contenu_et_format() {
    let mut t = T::new("FR");
    t.rect(5000.0, 4000.0);
    // Style par défaut : nom et surface au sol, deux lignes.
    assert_eq!(t.lines(), ["Pièce 1", "20,00 m²"]);
    let r = t.room_id();
    t.ok("room.update", json!({"room_id": r, "name": "Séjour"}));
    t.ok(
        "room_label.style",
        json!({"fields": ["name", "floor_area", "habitable_area", "height"]}),
    );
    assert_eq!(
        t.lines(),
        ["Séjour", "20,00 m²", "Hab. 20,00 m²", "h 2,50 m"]
    );
    // Projet en anglais : point décimal.
    let mut en = T::new("GB");
    en.rect(5000.0, 4000.0);
    assert_eq!(en.lines()[1], "20.00 m²");
}

#[test]
fn req03_mise_a_jour_sans_action() {
    let mut t = T::new("FR");
    let w = t.rect(5000.0, 4000.0);
    let r = t.room_id();
    t.ok("room.update", json!({"room_id": r, "name": "Chambre"}));
    // Mur de droite déplacé de 1 m : 6 × 4 = 24 m².
    t.ok("wall.update", json!({"wall_id": w[0], "end": [6100, -100]}));
    t.ok(
        "wall.update",
        json!({"wall_id": w[1], "start": [6100, -100], "end": [6100, 4100]}),
    );
    t.ok(
        "wall.update",
        json!({"wall_id": w[2], "start": [6100, 4100]}),
    );
    assert_eq!(t.lines(), ["Chambre", "24,00 m²"]);
}

#[test]
fn req05_style_sur_toutes_les_etiquettes_annulable() {
    let mut t = T::new("FR");
    t.rect(4000.0, 4000.0);
    t.walls(json!([
        [4100, -100],
        [8100, -100],
        [8100, 4100],
        [4100, 4100]
    ]));
    let out = t.ok(
        "room_label.style",
        json!({"view_id": "plan", "fields": ["name"], "size_mm": 3, "frame": true, "font": "bold"}),
    );
    assert_eq!(out["count"], 2);
    let l = t.level.clone();
    let list = t.ok("room_label.list", json!({"level_id": l}));
    assert_eq!(
        list["levels"][0]["style"],
        json!({"fields": ["name"], "font": "bold", "size_mm": 3.0, "frame": true})
    );
    for lab in list["levels"][0]["labels"].as_array().unwrap() {
        assert_eq!(lab["lines"].as_array().unwrap().len(), 1);
    }
    // Annulation : style précédent (par défaut).
    t.ok("history.undo", json!({}));
    let list = t.ok("room_label.list", json!({"level_id": l}));
    assert_eq!(list["levels"][0]["style"]["size_mm"], 2.5);
    assert_eq!(
        list["levels"][0]["style"]["fields"],
        json!(["name", "floor_area"])
    );
    // Erreurs.
    let e = t
        .run("room_label.style", json!({"fields": ["name", "name"]}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .run("room_label.style", json!({"fields": []}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .run(
            "room_label.style",
            json!({"fields": ["name"], "size_mm": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .run(
            "room_label.style",
            json!({"fields": ["name"], "view_id": "absente"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
}

#[test]
fn req06_deplacement_conserve_apres_enregistrement() {
    let mut t = T::new("FR");
    t.rect(5000.0, 4000.0);
    let r = t.room_id();
    let auto = pt(&t.label()["point"]);
    let out = t.ok(
        "room_label.move",
        json!({"room_id": r, "point": [1000, 800]}),
    );
    assert_eq!(out["room_id"], r.as_str());
    let l = t.label();
    assert_eq!(pt(&l["point"]), [1000.0, 800.0]);
    assert_eq!(l["moved"], true);
    // Relu depuis le fichier : position gardée.
    let bytes = plancraft_model::write_project(&t.ws.docs[&t.doc].project);
    let back = plancraft_model::read_project(&bytes).unwrap();
    assert_eq!(back.levels[0].rooms[0].label_point, Some([1000.0, 800.0]));
    // Annulation : position automatique.
    t.ok("history.undo", json!({}));
    assert_eq!(pt(&t.label()["point"]), auto);
    t.ok("history.redo", json!({}));
    // `null` : de nouveau automatique.
    t.ok("room_label.move", json!({"room_id": r, "point": null}));
    assert_eq!(t.label()["moved"], false);
    // Erreurs.
    let e = t
        .run(
            "room_label.move",
            json!({"room_id": r, "point": [9000, 800]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "point_outside_room");
    assert_eq!(e.path, "/point");
    let e = t
        .run(
            "room_label.move",
            json!({"room_id": "00000000-0000-0000-0000-000000000009", "point": null}),
        )
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
}

#[test]
fn req07_etiquette_hors_piece_replacee() {
    let mut t = T::new("FR");
    let w = t.rect(6000.0, 4000.0);
    let r = t.room_id();
    t.ok(
        "room_label.move",
        json!({"room_id": r, "point": [5500, 2000]}),
    );
    // Mur de droite ramené à x = 3 000 : le point déplacé est dehors.
    t.ok("wall.update", json!({"wall_id": w[0], "end": [3100, -100]}));
    t.ok(
        "wall.update",
        json!({"wall_id": w[1], "start": [3100, -100], "end": [3100, 4100]}),
    );
    t.ok(
        "wall.update",
        json!({"wall_id": w[2], "start": [3100, 4100]}),
    );
    let l = t.label();
    let [x, y] = pt(&l["point"]);
    assert_eq!(l["moved"], false);
    assert!(x > 0.0 && x < 3000.0 && y > 0.0 && y < 4000.0, "({x}, {y})");
    assert_eq!(
        t.ws.docs[&t.doc].project.levels[0].rooms[0].label_point,
        None
    );
    // Annuler le dernier déplacement de mur remet la position déplacée avec la pièce d'avant.
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert_eq!(pt(&t.label()["point"]), [5500.0, 2000.0]);
}

#[test]
fn req08_hauteur_variable_sous_rampant() {
    let mut t = T::new("FR");
    t.rect(5000.0, 4000.0);
    let r = t.room_id();
    t.ok(
        "ceiling.set",
        json!({"room_id": r, "planes": [{"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "high_height": 2600, "high_line_offset": 4000}]}),
    );
    t.ok("room_label.style", json!({"fields": ["height"]}));
    assert_eq!(t.lines(), ["h 1,00–2,60 m"]);
}

#[test]
fn liste_erreurs() {
    let mut t = T::new("FR");
    let e = t
        .run(
            "room_label.list",
            json!({"level_id": "00000000-0000-0000-0000-000000000009"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}
