//! S07.1 : cotation automatique (chaînes extérieures, pièces, ouvertures, élévations, style).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_geom::dimension::Label;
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

    /// Murs de 20 cm d'axe `points` (fermés) ; identifiants des murs.
    fn walls(&mut self, points: Value) -> Vec<String> {
        let level = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": points, "closed": true, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    fn partition(&mut self, points: Value) -> String {
        let level = self.level.clone();
        self.ok(
            "partition.create",
            json!({"level_id": level, "points": points}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn window(&mut self, wall: &str, offset: f64) -> String {
        self.ok(
            "window.place",
            json!({"wall_id": wall, "offset": offset, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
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

    fn list(&mut self, view: &str) -> Value {
        self.ok("dimension.list", json!({"view_id": view}))
    }
}

fn dims<'a>(l: &'a Value, kind: &str) -> Vec<&'a Value> {
    l["dimensions"]["dimensions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["kind"] == kind)
        .collect()
}

fn texts(d: &[&Value]) -> Vec<String> {
    let mut t: Vec<String> = d
        .iter()
        .map(|d| d["label"]["text"].as_str().unwrap().to_owned())
        .collect();
    t.sort();
    t
}

fn y(d: &Value) -> f64 {
    d["line"][0][1].as_f64().unwrap()
}

fn x(d: &Value) -> f64 {
    d["line"][0][0].as_f64().unwrap()
}

fn only(exterior: bool, interior: bool, openings: bool, heights: bool) -> Value {
    json!({"view_id": "plan", "exterior": exterior, "interior": interior, "openings": openings, "opening_heights": heights})
}

#[test]
fn req01_quatre_cotes_hors_tout() {
    let mut t = T::new();
    t.walls(json!([[0, 0], [10000, 0], [10000, 8000], [0, 8000]]));
    let out = t.ok("dimension.auto", only(true, false, false, false));
    assert_eq!(out, json!({"created": 4, "removed": 0}));
    let l = t.list("plan");
    let overall = dims(&l, "exterior_overall");
    // Faces extérieures : 10,20 × 8,20 m.
    assert_eq!(texts(&overall), ["1020", "1020", "820", "820"]);
    // Un par côté : sous, au-dessus, à gauche, à droite du bâtiment.
    assert!(overall.iter().any(|d| y(d) < -100.0));
    assert!(overall.iter().any(|d| y(d) > 8100.0));
    assert!(overall.iter().any(|d| x(d) < -100.0));
    assert!(overall.iter().any(|d| x(d) > 10100.0));
}

#[test]
fn req02_trois_chaines_sur_une_facade() {
    let mut t = T::new();
    // Façade sud en deux plans : un décrochement d'un mètre à x = 6 m.
    let w = t.walls(json!([
        [0, 0],
        [6000, 0],
        [6000, 1000],
        [10000, 1000],
        [10000, 8000],
        [0, 8000]
    ]));
    t.window(&w[0], 1000.0);
    t.window(&w[0], 3800.0);
    t.ok("dimension.auto", only(true, false, true, false));
    let l = t.list("plan");
    let south = |kind: &str| -> Vec<f64> {
        let mut v: Vec<f64> = dims(&l, kind)
            .iter()
            .filter(|d| y(d) < -100.0 && (y(d) - d["line"][1][1].as_f64().unwrap()).abs() < 1e-6)
            .map(|d| y(d))
            .collect();
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        v
    };
    let (o, s, a) = (
        south("exterior_openings"),
        south("exterior_steps"),
        south("exterior_overall"),
    );
    assert_eq!((o.len(), s.len(), a.len()), (1, 1, 1), "{l}");
    // De l'intérieur vers l'extérieur : ouvertures, décrochements, hors tout.
    assert!(o[0] > s[0] && s[0] > a[0]);
    // Chaîne des ouvertures : trumeaux et baies de 120 sur le premier plan de façade.
    let openings: Vec<&Value> = dims(&l, "exterior_openings")
        .into_iter()
        .filter(|d| y(d) < -100.0)
        .collect();
    assert_eq!(
        openings
            .iter()
            .filter(|d| d["label"]["text"] == "120")
            .count(),
        2
    );
    // Décrochements (faces extérieures) : 6,20 m puis 4,00 m.
    assert_eq!(
        texts(
            &dims(&l, "exterior_steps")
                .into_iter()
                .filter(|d| y(d) < -100.0)
                .collect::<Vec<_>>()
        ),
        ["400", "620"]
    );
}

/// Maison 10 × 8 m coupée en trois pièces par deux cloisons.
fn three_rooms(t: &mut T) -> (Vec<String>, String, String) {
    let w = t.walls(json!([[0, 0], [10000, 0], [10000, 8000], [0, 8000]]));
    let p1 = t.partition(json!([[5000, 100], [5000, 7900]]));
    let p2 = t.partition(json!([[5036, 4000], [9900, 4000]]));
    (w, p1, p2)
}

#[test]
fn req03_deux_cotes_par_piece() {
    let mut t = T::new();
    three_rooms(&mut t);
    assert_eq!(t.ws.docs[&t.doc].project.levels[0].rooms.len(), 3);
    let out = t.ok("dimension.auto", only(false, true, false, false));
    assert_eq!(out["created"], 6);
    let l = t.list("plan");
    let inner = dims(&l, "interior");
    assert_eq!(inner.len(), 6);
    // Pièce ouest : de la face du mur extérieur à la cloison, 7,80 m de profondeur.
    assert!(inner.iter().any(|d| d["label"]["text"] == "780"), "{l}");
}

#[test]
fn req04_porte_dans_une_cloison() {
    let mut t = T::new();
    let (_, p1, _) = three_rooms(&mut t);
    let door = t.ok(
        "door.place",
        json!({"wall_id": p1, "offset": 1000, "width": 900, "height": 2040, "kind": "swing"}),
    )["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok("dimension.auto", only(false, false, true, false));
    let l = t.list("plan");
    let d = dims(&l, "opening");
    // Position depuis le mur extérieur, largeur, reste jusqu'à la cloison.
    assert_eq!(d.len(), 3, "{l}");
    assert_eq!(texts(&d), ["100", "590", "90"]);
    assert!(d
        .iter()
        .any(|d| d["objects"].as_array().unwrap().contains(&json!(door))));
}

#[test]
fn req05_largeur_hauteur_allege() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000]]));
    let win = t.window(&w[0], 2000.0);
    t.ok("dimension.auto", only(false, false, false, true));
    let l = t.list("plan");
    let notes = l["dimensions"]["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["label"]["text"], "120 × 125 / all. 95");
    assert_eq!(notes[0]["object_id"], win.as_str());
    // Côté intérieur du mur sud.
    assert!(notes[0]["label"]["at"][1].as_f64().unwrap() > 100.0);
}

#[test]
fn req06_cotes_associatives() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [10000, 0], [10000, 8000], [0, 8000]]));
    let win = t.window(&w[0], 2000.0);
    t.ok("dimension.auto", only(true, false, true, false));
    let before = t.list("plan");
    assert!(texts(&dims(&before, "exterior_openings")).contains(&"210".to_owned()));
    // Fenêtre déplacée de 50 cm : trumeau de 2,10 m → 2,60 m.
    t.ok("opening.update", json!({"opening_id": win, "offset": 2500}));
    let l = t.list("plan");
    let o = texts(&dims(&l, "exterior_openings"));
    assert!(o.contains(&"260".to_owned()), "{o:?}");
    assert!(!o.contains(&"210".to_owned()));
    // Mur est déplacé de 50 cm (et les extrémités des murs voisins) : 10,70 m hors tout.
    t.ok(
        "wall.update",
        json!({"wall_id": w[1], "start": [10500, 0], "end": [10500, 8000]}),
    );
    t.ok("wall.update", json!({"wall_id": w[0], "end": [10500, 0]}));
    t.ok(
        "wall.update",
        json!({"wall_id": w[2], "start": [10500, 8000]}),
    );
    let l = t.list("plan");
    assert!(
        texts(&dims(&l, "exterior_overall")).contains(&"1070".to_owned()),
        "{l}"
    );
}

/// Boîtes des textes qui se recouvrent.
fn overlaps(l: &Value) -> Vec<(String, String)> {
    let labels: Vec<Label> = l["dimensions"]["dimensions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| &d["label"])
        .chain(
            l["dimensions"]["notes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| &n["label"]),
        )
        .map(|v| Label {
            text: v["text"].as_str().unwrap().to_owned(),
            at: [v["at"][0].as_f64().unwrap(), v["at"][1].as_f64().unwrap()],
            angle: v["angle"].as_f64().unwrap(),
            height: v["height"].as_f64().unwrap(),
            width: v["width"].as_f64().unwrap(),
            leader: None,
            forced: false,
        })
        .collect();
    let mut out = Vec::new();
    for i in 0..labels.len() {
        for j in i + 1..labels.len() {
            if labels[i].overlaps(&labels[j]) {
                out.push((labels[i].text.clone(), labels[j].text.clone()));
            }
        }
    }
    out
}

/// Maison de référence des tests : trois pièces, décrochement, fenêtres serrées, portes.
fn reference(t: &mut T) {
    let w = t.walls(json!([
        [0, 0],
        [6000, 0],
        [6000, 1000],
        [11000, 1000],
        [11000, 9000],
        [0, 9000]
    ]));
    t.window(&w[0], 600.0);
    t.window(&w[0], 2100.0);
    t.window(&w[0], 3600.0);
    t.window(&w[2], 500.0);
    t.window(&w[2], 2600.0);
    t.window(&w[3], 1000.0);
    t.window(&w[4], 1500.0);
    t.window(&w[4], 6000.0);
    t.window(&w[5], 3000.0);
    let p1 = t.partition(json!([[6000, 1100], [6000, 8900]]));
    let p2 = t.partition(json!([[6036, 5000], [10900, 5000]]));
    for (p, off) in [(&p1, 2000.0), (&p1, 5000.0), (&p2, 1500.0)] {
        t.ok(
            "door.place",
            json!({"wall_id": p, "offset": off, "width": 830, "height": 2040, "kind": "swing"}),
        );
    }
}

#[test]
fn req07_aucun_texte_ne_se_superpose() {
    for scale in ["1:50", "1:100", "1:20"] {
        let mut t = T::new();
        reference(&mut t);
        t.ok("view.plan.set", json!({"view_id": "plan", "scale": scale}));
        t.ok("dimension.auto", json!({"view_id": "plan"}));
        let l = t.list("plan");
        assert!(l["dimensions"]["dimensions"].as_array().unwrap().len() > 30);
        assert_eq!(overlaps(&l), Vec::<(String, String)>::new(), "{scale}");
    }
}

#[test]
fn req08_unite_et_arrondi() {
    let mut t = T::new();
    // Axe 3,225 m, murs de 20 cm : 3425 mm hors tout.
    t.walls(json!([[0, 0], [3225, 0], [3225, 3000], [0, 3000]]));
    t.ok("dimension.auto", only(true, false, false, false));
    let l = t.list("plan");
    assert!(texts(&dims(&l, "exterior_overall")).contains(&"343".to_owned()));
    assert_eq!(l["style"]["unit"], "cm");
    assert_eq!(l["style"]["arrow"], "tick");
    // En mètres au centimètre : 3,43.
    t.ok(
        "dimension.auto_style",
        json!({"view_id": "plan", "unit": "m"}),
    );
    let l = t.list("plan");
    assert!(texts(&dims(&l, "exterior_overall")).contains(&"3,43".to_owned()));
    // En millimètres, au demi-centimètre : 3425.
    t.ok(
        "dimension.auto_style",
        json!({"view_id": "plan", "unit": "mm", "precision": 5}),
    );
    let l = t.list("plan");
    assert!(texts(&dims(&l, "exterior_overall")).contains(&"3425".to_owned()));
}

#[test]
fn req09_style_et_annulation() {
    let mut t = T::new();
    t.walls(json!([[0, 0], [10000, 0], [10000, 8000], [0, 8000]]));
    let out = t.ok(
        "dimension.auto_style",
        json!({"view_id": "plan", "arrow": "arrow", "text_mm": 3.5, "offset_mm": 10}),
    );
    assert_eq!(out["style"]["arrow"], "arrow");
    assert_eq!(out["style"]["text_mm"], 3.5);
    let e = t
        .run(
            "dimension.auto_style",
            json!({"view_id": "plan", "text_mm": -1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    t.ok("history.undo", json!({}));
    let l = t.list("plan");
    assert_eq!(l["style"]["arrow"], "tick");
    let e = t
        .run("dimension.auto", json!({"view_id": "coupe"}))
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
}

#[test]
fn req10_relance_remplace_les_cotes_automatiques() {
    let mut t = T::new();
    three_rooms(&mut t);
    t.ok(
        "dimension.auto_style",
        json!({"view_id": "plan", "arrow": "dot"}),
    );
    let first = t.ok("dimension.auto", json!({"view_id": "plan"}));
    let n = first["created"].as_u64().unwrap();
    assert!(n > 0);
    let again = t.ok("dimension.auto", json!({"view_id": "plan"}));
    assert_eq!(again, json!({"created": n, "removed": n}));
    let fewer = t.ok("dimension.auto", only(true, false, false, false));
    assert_eq!(fewer["removed"], n);
    assert!(fewer["created"].as_u64().unwrap() < n);
    // Le style de la vue (et tout ce qui n'est pas une cote automatique) reste.
    assert_eq!(t.list("plan")["style"]["arrow"], "dot");
    // Annuler remet les options précédentes.
    t.ok("history.undo", json!({}));
    assert_eq!(
        t.list("plan")["dimensions"]["dimensions"]
            .as_array()
            .unwrap()
            .len()
            + t.list("plan")["dimensions"]["notes"]
                .as_array()
                .unwrap()
                .len(),
        n as usize
    );
}

#[test]
fn req11_hauteurs_en_elevation() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000]]));
    let win = t.window(&w[0], 2000.0);
    let view = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    )["view_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.ok("dimension.auto", json!({"view_id": view}));
    assert!(out["created"].as_u64().unwrap() >= 3);
    let l = t.list(&view);
    // Hauteur d'étage du rez-de-chaussée (murs de 2,70 m).
    assert_eq!(texts(&dims(&l, "level_heights")), ["270"]);
    // Allège 95, hauteur de baie 125.
    let o = dims(&l, "opening_heights");
    assert_eq!(texts(&o), ["125", "95"]);
    assert!(o[0]["objects"].as_array().unwrap().contains(&json!(win)));
    // Lignes verticales, à droite du bâtiment.
    for d in dims(&l, "level_heights") {
        assert_eq!(d["line"][0][0], d["line"][1][0]);
    }
}

/// Cotes en mètres au centimètre, comme sur une feuille.
fn in_metres(t: &mut T) {
    t.ok("dimension.auto", only(true, true, true, false));
    t.ok(
        "dimension.auto_style",
        json!({"view_id": "plan", "unit": "m", "precision": 0.01}),
    );
}

/// Valeurs d'une chaîne, dans l'ordre de la façade, par rangée de cotes.
fn rows(l: &Value, kind: &str) -> Vec<Vec<f64>> {
    let mut rows: Vec<([f64; 2], Vec<f64>)> = Vec::new();
    for d in dims(l, kind) {
        let end = |k: usize| {
            let p = &d["line"][k];
            [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]
        };
        let value = d["value"].as_f64().unwrap();
        match rows.last_mut() {
            Some((last, row)) if (last[0] - end(0)[0]).hypot(last[1] - end(0)[1]) < 1e-3 => {
                *last = end(1);
                row.push(value);
            }
            _ => rows.push((end(1), vec![value])),
        }
    }
    rows.into_iter().map(|(_, r)| r).collect()
}

/// #545 : des murs tracés à la souris sont faux de quelques millimètres ; leurs angles ne
/// font qu'une borne de cote.
#[test]
fn murs_traces_a_la_souris_sans_cote_parasite() {
    let mut t = T::new();
    let walls = t.walls(json!([[0, 0], [10000, 4], [10007, 8003], [-5, 7996]]));
    t.window(&walls[0], 4000.0);
    t.window(&walls[2], 4000.0);
    in_metres(&mut t);
    let l = t.list("plan");
    let all = l["dimensions"]["dimensions"].as_array().unwrap();
    for d in all {
        assert!(d["value"].as_f64().unwrap() > 100.0, "{d}");
    }
    assert!(dims(&l, "exterior_steps").is_empty(), "aucun décrochement");
    // Quatre façades, dont deux à une fenêtre : trumeau, fenêtre, trumeau.
    let overall = rows(&l, "exterior_overall");
    let openings = rows(&l, "exterior_openings");
    assert_eq!(overall.len(), 4);
    assert_eq!(openings.len(), 2);
    for row in &openings {
        assert_eq!(row.len(), 3, "{row:?}");
        // La somme de la chaîne est exactement une des longueurs hors tout.
        let sum: f64 = row.iter().sum();
        assert!(
            overall.iter().any(|o| (o[0] - sum).abs() < 1e-6),
            "{sum} {overall:?}"
        );
    }
}

/// #545 : même chose pour un décrochement ; ses bornes ne se dédoublent pas.
#[test]
fn decrochement_trace_a_la_souris() {
    let mut t = T::new();
    t.walls(json!([
        [0, 0],
        [6000, 5],
        [6006, 3002],
        [10003, 2997],
        [9998, 8004],
        [-4, 7999]
    ]));
    in_metres(&mut t);
    let l = t.list("plan");
    for d in l["dimensions"]["dimensions"].as_array().unwrap() {
        assert!(d["value"].as_f64().unwrap() > 100.0, "{d}");
    }
    let steps = rows(&l, "exterior_steps");
    assert_eq!(steps.len(), 2, "{steps:?}");
    assert!(steps.iter().all(|r| r.len() == 2), "{steps:?}");
}

/// Un vrai décrochement de 5 cm reste coté.
#[test]
fn petit_decrochement_reel_cote() {
    let mut t = T::new();
    t.walls(json!([
        [0, 0],
        [6000, 0],
        [6000, 3000],
        [6050, 3000],
        [6050, 8000],
        [0, 8000]
    ]));
    in_metres(&mut t);
    let l = t.list("plan");
    let steps = rows(&l, "exterior_steps");
    assert!(
        steps
            .iter()
            .any(|r| r.iter().any(|v| (v - 50.0).abs() < 1e-6)),
        "{steps:?}"
    );
}
