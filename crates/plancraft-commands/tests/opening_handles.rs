//! Tests de la story S24.4 côté registre : outils du métier Ouvertures, `opening.handles`,
//! appel à blanc des commandes de pose (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::opening_handles::try_place;
use plancraft_commands::{registry, Env, Registry, Workspace};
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
    /// Mur (0, 0) → (4000, 0), 200 mm.
    wall: String,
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
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            wall: String::new(),
        };
        let out = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [4000, 0]], "thickness": 200,
                   "height": 2500}),
        );
        t.wall = out["wall_ids"][0].as_str().unwrap().to_owned();
        t
    }
    fn run(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    fn door(&mut self, offset: f64) -> String {
        let w = self.wall.clone();
        self.run(
            "door.place",
            json!({"wall_id": w, "offset": offset, "width": 830, "height": 2040,
                   "kind": "swing"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

/// REQ-01 : le métier Ouvertures déclare Porte, Fenêtre, Ouverture libre et Niche, chacun avec
/// le geste `host` sur un mur.
#[test]
fn req01_outils_du_metier_ouvertures() {
    let mut t = T::new();
    let out = t
        .reg
        .execute(
            "command.list",
            json!({"tools": true, "trade": "openings"}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    let tools = out["tools"].as_array().unwrap();
    for id in ["door", "window", "opening-free", "niche"] {
        let tool = tools
            .iter()
            .find(|x| x["id"] == id)
            .unwrap_or_else(|| panic!("outil {id} : {out}"));
        assert_eq!(tool["gesture"], "host", "{id}");
        assert_eq!(tool["host"], "wall", "{id}");
        assert_eq!(tool["fills"], json!(["wall_id", "offset"]), "{id}");
    }
    assert!(tools.iter().all(|x| x["gesture"] == "host"));
}

/// REQ-08 : une porte battante a 5 poignées, dont le sens et la main ; une ouverture libre n'a
/// que glissement et largeur.
#[test]
fn req08_poignees() {
    let mut t = T::new();
    let door = t.door(1000.0);
    let out = t.run("opening.handles", json!({"opening_id": door}));
    let h = out["handles"].as_array().unwrap();
    let roles: Vec<&str> = h.iter().map(|x| x["role"].as_str().unwrap()).collect();
    assert_eq!(
        roles,
        ["slide", "width_start", "width_end", "swing", "hinge"]
    );
    // Glissement au milieu de la baie, le long du mur, depuis l'offset en cours.
    assert_eq!(h[0]["kind"], "slide");
    assert_eq!(h[0]["point"], json!([1415.0, 0.0]));
    assert_eq!(h[0]["axis"], json!([1.0, 0.0]));
    assert_eq!(h[0]["command"], "opening.update");
    assert_eq!(h[0]["field"], "offset");
    assert_eq!(h[0]["base"], 1000.0);
    assert_eq!(h[0]["input"]["opening_id"], json!(door));
    // Largeur côté départ : l'offset suit en sens inverse.
    assert_eq!(h[1]["also"]["field"], "offset");
    assert_eq!(h[1]["also"]["factor"], -1.0);
    // Bascules : la valeur inverse celle en place.
    assert_eq!(h[3]["kind"], "toggle");
    assert_eq!(h[3]["value"], "right");
    assert_eq!(h[4]["value"], "end");

    let w = t.wall.clone();
    let free = t.run(
        "opening.free.place",
        json!({"wall_id": w, "offset": 2500, "width": 900, "height": 2100}),
    )["opening_id"]
        .clone();
    let out = t.run("opening.handles", json!({"opening_id": free}));
    assert_eq!(out["handles"].as_array().unwrap().len(), 3);
}

/// REQ-08 : ouverture absente.
#[test]
fn req08_ouverture_absente() {
    let mut t = T::new();
    let e = t
        .reg
        .execute(
            "opening.handles",
            json!({"doc": t.doc, "opening_id": "01900000-0000-7000-8000-000000000000"}),
            &mut t.ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_not_found");
}

/// REQ-05 : l'appel à blanc rend les refus de la pose sans rien écrire.
#[test]
fn req05_appel_a_blanc() {
    let mut t = T::new();
    t.door(1000.0);
    let before = t.ws.docs[&t.doc].project.clone();
    let hist = t.run("history.list", json!({}))["entries"].clone();
    let ok = json!({"doc": t.doc, "wall_id": t.wall, "offset": 3000, "width": 830,
                    "height": 2040, "kind": "swing"});
    assert!(try_place(&t.ws, "door.place", &ok).is_ok());
    let mut out = ok.clone();
    out["offset"] = json!(3500);
    assert_eq!(
        try_place(&t.ws, "door.place", &out).unwrap_err().code,
        "opening_out_of_wall"
    );
    let mut over = ok.clone();
    over["offset"] = json!(1200);
    assert_eq!(
        try_place(&t.ws, "door.place", &over).unwrap_err().code,
        "opening_overlap"
    );
    let niche = json!({"doc": t.doc, "wall_id": t.wall, "side": "left", "offset": 3000,
                       "width": 600, "height": 600, "sill": 1000, "depth": 300});
    assert_eq!(
        try_place(&t.ws, "niche.place", &niche).unwrap_err().code,
        "niche_too_deep"
    );
    assert_eq!(t.ws.docs[&t.doc].project, before, "rien d'écrit");
    assert_eq!(t.run("history.list", json!({}))["entries"], hist);
}
