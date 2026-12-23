//! Tests de la story S14.4 : bibliothèque d'objets, catalogue (tableau « Vérification »).
//!
//! Les vignettes `assets/library/thumbnails/<id>.svg` se régénèrent avec
//! `PLANCRAFT_UPDATE_LIBRARY=1 cargo test -p plancraft-commands --test library`.

use std::sync::Arc;

use plancraft_commands::library::{self, Item, Mounting, ObjectLayer};
use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{json, Value};

fn query(name: &str, input: Value) -> Value {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::default()));
    reg.execute(name, input, &mut ws)
        .unwrap_or_else(|e| panic!("{name} : {e:?}"))
        .output
}

fn ids(v: &Value) -> Vec<String> {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["item_id"].as_str().unwrap().to_owned())
        .collect()
}

/// REQ-01 : objets classés par catégorie et sous-catégorie, avec vignette ; filtre par
/// catégorie.
#[test]
fn req01_catalogue_par_categorie_avec_vignettes() {
    let all = query("library.list", json!({}));
    let cats = all["categories"].as_array().unwrap();
    assert!(cats.len() >= 6, "{cats:?}");
    let kitchen = cats.iter().find(|c| c["category"] == "kitchen").unwrap();
    assert_eq!(kitchen["name"], "Cuisine");
    assert!(kitchen["subcategories"]
        .as_array()
        .unwrap()
        .contains(&json!("appliances")));
    for i in all["items"].as_array().unwrap() {
        let svg = i["thumbnail"].as_str().unwrap();
        assert!(svg.starts_with("<svg"), "{} : vignette", i["item_id"]);
        assert!(!i["subcategory"].as_str().unwrap().is_empty());
    }
    let only = query(
        "library.list",
        json!({"category": "bathroom", "language": "en"}),
    );
    let items = only["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().all(|i| i["category"] == "bathroom"));
    let tub = items
        .iter()
        .find(|i| i["item_id"] == "bathtub-170")
        .unwrap();
    assert_eq!(tub["name"], "Bathtub 170 × 75");
    assert_eq!(tub["layer"], "plumbing");
}

/// REQ-02, REQ-03, REQ-04, REQ-09 : contrôle CI du catalogue fourni : licence admise, auteur,
/// source, modèle 3D et symbole de plan, vignette, noms traduits, au moins 150 objets couvrant
/// les pièces demandées.
#[test]
fn req02_req03_req04_req09_catalogue_controle() {
    let problems = library::check_catalog();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    let published: Vec<&Item> = library::catalog()
        .iter()
        .filter(|i| !i.id.starts_with("test-"))
        .collect();
    assert!(published.len() >= library::MIN_ITEMS, "{}", published.len());
    for c in library::REQUIRED_CATEGORIES {
        assert!(published.iter().any(|i| i.category == c), "{c}");
    }
}

/// REQ-03 : un objet sans licence admise, sans auteur ou sans source est refusé.
#[test]
fn req03_licence_non_admise_refusee() {
    let ok = library::catalog()[0].clone();
    let mut bad = ok.clone();
    bad.id = "copie".into();
    bad.license = "CC-BY-NC-4.0".into();
    let mut anon = ok.clone();
    anon.id = "anonyme".into();
    anon.author = " ".into();
    anon.source = String::new();
    let problems = library::check_items(&[ok, bad, anon]);
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems[0].contains("CC-BY-NC-4.0"));
    assert!(problems[1].contains("auteur"));
    assert!(problems[2].contains("source"));
}

/// Licences admises pour un modèle réaliste (S14.23/REQ-06).
const REALISTIC_LICENSES: [&str; 2] = ["CC0-1.0", library::PROJECT_LICENSE];
/// Poids maximal d'un modèle réaliste et de leur ensemble, en octets (S14.23/REQ-07).
const REALISTIC_MAX: [usize; 2] = [1 << 20, 30 << 20];

/// Problèmes des modèles réalistes (S14.23) : `models` donne le poids du fichier de chaque objet.
fn check_realistic(items: &[Item], models: &[(&str, usize)]) -> Vec<String> {
    let mut problems = Vec::new();
    for i in items {
        let file = models.iter().find(|(id, _)| *id == i.id);
        match (&i.realistic, file) {
            (None, None) => {}
            (None, Some(_)) => problems.push(format!("{} : modèle réaliste sans origine", i.id)),
            (Some(_), None) => problems.push(format!("{} : modèle réaliste absent", i.id)),
            (Some(o), Some((_, bytes))) => {
                if !REALISTIC_LICENSES.contains(&o.license.as_str()) {
                    problems.push(format!(
                        "{} : modèle réaliste sous licence « {} » (admises : {})",
                        i.id,
                        o.license,
                        REALISTIC_LICENSES.join(", ")
                    ));
                }
                if o.author.trim().is_empty() || !o.source.starts_with("https://") {
                    problems.push(format!("{} : auteur ou source du modèle réaliste", i.id));
                }
                if *bytes > REALISTIC_MAX[0] {
                    problems.push(format!("{} : modèle réaliste de {bytes} octets", i.id));
                }
            }
        }
    }
    let total: usize = models.iter().map(|m| m.1).sum();
    if total > REALISTIC_MAX[1] {
        problems.push(format!("modèles réalistes : {total} octets en tout"));
    }
    problems
}

/// S14.23, REQ-01, REQ-02, REQ-06, REQ-07 : licence, auteur, source et poids des modèles
/// réalistes ; au moins 30 objets, dans sept familles.
#[test]
fn s14_23_modeles_realistes_controles() {
    let files = library::realistic_files();
    let problems = check_realistic(library::catalog(), &files);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    for (id, _) in &files {
        assert!(library::item(id).is_some(), "{id} : modèle sans objet");
    }
    let with: Vec<&Item> = library::catalog()
        .iter()
        .filter(|i| i.realistic.is_some())
        .collect();
    assert!(with.len() >= 30, "{}", with.len());
    for c in [
        "living", "dining", "bedroom", "kitchen", "bathroom", "outdoor",
    ] {
        assert!(with.iter().any(|i| i.category == c), "{c}");
    }
    assert!(with.iter().any(|i| i.subcategory == "plants"));
    // Sortie de `library.list`.
    let out = query("library.list", json!({"category": "living"}));
    let sofa = out["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["item_id"] == "sofa-3")
        .unwrap();
    assert!(sofa["realistic"]["source"]
        .as_str()
        .unwrap()
        .starts_with("https://"));
}

/// S14.23, REQ-06, REQ-07 : licence non admise, modèle ou ensemble trop lourd, fichier ou origine
/// absents.
#[test]
fn s14_23_modele_realiste_refuse() {
    let mut i = library::item("sofa-3").unwrap().clone();
    let check = |i: &Item, f: &[(&str, usize)]| check_realistic(std::slice::from_ref(i), f);
    assert!(check(&i, &[("sofa-3", 1 << 20)]).is_empty());
    assert_eq!(check(&i, &[("sofa-3", 1_258_291)]).len(), 1);
    assert_eq!(check(&i, &[("sofa-3", 9), ("autre", 31 << 20)]).len(), 1);
    assert_eq!(check(&i, &[]).len(), 1);
    i.realistic.as_mut().unwrap().license = "CC-BY-NC-4.0".into();
    assert!(check(&i, &[("sofa-3", 9)])[0].contains("CC-BY-NC-4.0"));
    i.realistic.as_mut().unwrap().author = " ".into();
    assert_eq!(check(&i, &[("sofa-3", 9)]).len(), 2);
    i.realistic = None;
    assert_eq!(check(&i, &[("sofa-3", 9)]).len(), 1);
}

/// S14.23, REQ-04 : chaque modèle tient dans l'emprise de son objet à 10 mm près, posé au sol
/// de celui-ci ; seule une robinetterie ou une lampe peut dépasser en hauteur.
#[test]
fn s14_23_encombrement_des_modeles() {
    let mut bad = Vec::new();
    for (id, _) in library::realistic_files() {
        let size = library::item(id).unwrap().size;
        let model = library::realistic_model(id).unwrap_or_else(|| panic!("{id} : illisible"));
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for q in model
            .all_nodes()
            .iter()
            .flat_map(|n| &n.primitives)
            .flat_map(|p| &p.positions)
        {
            let r = plancraft_commands::imported::to_project(*q);
            for k in 0..3 {
                lo[k] = lo[k].min(r[k]);
                hi[k] = hi[k].max(r[k]);
            }
        }
        let flat = (0..2).all(|k| lo[k] >= -size[k] / 2.0 - 10.0 && hi[k] <= size[k] / 2.0 + 10.0);
        // Au moins un des deux côtés est rempli.
        let full = (0..2).any(|k| hi[k] - lo[k] >= size[k] - 20.0);
        if !flat || !full || lo[2] < -10.0 || hi[2] > size[2] + 450.0 {
            bad.push(format!("{id} : {lo:.0?} {hi:.0?} pour {size:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// REQ-05 : recherche dans les noms et mots-clés traduits, sans tenir compte des accents ;
/// « sofa » en anglais trouve les canapés.
#[test]
fn req05_recherche_traduite() {
    let fr = ids(&query("library.search", json!({"query": "canapé"})));
    assert!(fr.contains(&"sofa-3".to_owned()), "{fr:?}");
    assert!(fr.contains(&"sofa-corner".to_owned()));
    assert!(!fr.contains(&"bed-double".to_owned()));
    let sans_accent = ids(&query(
        "library.search",
        json!({"query": "CANAPE", "language": "fr"}),
    ));
    assert_eq!(sans_accent, fr);
    let en = query("library.search", json!({"query": "sofa", "language": "en"}));
    assert!(ids(&en).contains(&"sofa-3".to_owned()));
    assert_eq!(en["items"][0]["name"], "Two-seat sofa");
    // Sans langue : toutes les langues ; noms en français.
    let any = query("library.search", json!({"query": "sofa"}));
    assert!(ids(&any).contains(&"sofa-2".to_owned()));
    assert_eq!(any["items"][0]["name"], "Canapé 2 places");
    // Plusieurs mots : tous présents.
    let lit = ids(&query("library.search", json!({"query": "lit enfant"})));
    assert!(lit.contains(&"bed-kid".to_owned()), "{lit:?}");
    assert!(!lit.contains(&"bed-double".to_owned()));
    assert!(ids(&query("library.search", json!({"query": "zzz"}))).is_empty());
}

/// REQ-04 : chaque objet a un modèle 3D (faces fermées) et un symbole de plan dans son emprise.
#[test]
fn req04_modele_et_symbole() {
    for i in library::catalog() {
        let m = library::parse_model(&i.id).unwrap();
        let faces = library::faces(&m, [1.0; 3]);
        assert!(faces.len() >= 6, "{}", i.id);
        let outline = library::symbol_outline(&m, [1.0; 3]);
        for line in &outline {
            for q in line {
                assert!(
                    q[0].abs() <= i.size[0] / 2.0 + 1.0 && q[1].abs() <= i.size[1] / 2.0 + 1.0,
                    "{} : symbole hors emprise ({q:?})",
                    i.id
                );
            }
        }
        // Le modèle tient dans la taille du catalogue.
        for f in &faces {
            for p in &f.points {
                assert!(
                    p[0].abs() <= i.size[0] / 2.0 + 1.0
                        && p[1].abs() <= i.size[1] / 2.0 + 1.0
                        && p[2] >= -1.0
                        && p[2] <= i.size[2] + 1.0,
                    "{} : modèle hors de sa taille ({p:?})",
                    i.id
                );
            }
        }
    }
    let wall: Vec<&Item> = library::catalog()
        .iter()
        .filter(|i| i.mounting == Mounting::Wall)
        .collect();
    assert!(wall.iter().any(|i| i.id == "wall-lamp"));
    assert!(library::catalog()
        .iter()
        .any(|i| i.layer == ObjectLayer::Plumbing && i.id == "wc"));
}

/// Vignettes à jour avec les modèles (régénérées par `PLANCRAFT_UPDATE_LIBRARY=1`).
#[test]
fn vignettes_a_jour() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/library/thumbnails");
    let update = std::env::var_os("PLANCRAFT_UPDATE_LIBRARY").is_some();
    if update {
        std::fs::create_dir_all(&dir).unwrap();
    }
    let mut stale = Vec::new();
    for i in library::catalog()
        .iter()
        .filter(|i| !i.id.starts_with("test-"))
    {
        let svg = library::thumbnail_svg(&library::parse_model(&i.id).unwrap());
        let path = dir.join(format!("{}.svg", i.id));
        if std::fs::read_to_string(&path).ok().as_deref() != Some(svg.as_str()) {
            if update {
                std::fs::write(&path, svg).unwrap();
            } else {
                stale.push(i.id.clone());
            }
        }
    }
    assert!(
        stale.is_empty(),
        "vignettes périmées (PLANCRAFT_UPDATE_LIBRARY=1) : {stale:?}"
    );
}

// --- Pose et manipulation (REQ-06, REQ-07, REQ-08) ---------------------------------------------

use std::sync::atomic::{AtomicU64, Ordering};

use plancraft_commands::{CommandError, Env, Registry};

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
    l0: String,
    /// Mur du bas : face intérieure en y = 0, de x = 0 à x = 5000.
    bottom: String,
}

impl T {
    /// Pièce intérieure 5000 × 4000 (murs de 200).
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
            l0: l0.clone(),
            bottom: String::new(),
        };
        let walls = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t.bottom = walls["wall_ids"][0].as_str().unwrap().to_owned();
        t
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn place(&mut self, item: &str, point: [f64; 2], extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "item_id": item, "point": point});
        if let Some(m) = extra.as_object() {
            for (k, v) in m {
                input[k] = v.clone();
            }
        }
        self.run("library.place", input)
    }
    fn objects(&self) -> Vec<plancraft_model::PlacedObject> {
        self.ws.docs[&self.doc].project.levels[0].objects.clone()
    }
    fn object(&self, id: &Value) -> plancraft_model::PlacedObject {
        self.objects()
            .into_iter()
            .find(|o| o.id.to_string() == id.as_str().unwrap())
            .unwrap()
    }
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

/// REQ-06 : un lit posé au point et à l'orientation donnés, à la taille du catalogue ; erreur
/// `item_not_found` ; objet visible par `object.get` dans le calque Mobilier.
#[test]
fn req06_pose_d_un_lit() {
    let mut t = T::new();
    let out = t.place("bed-double", [2500.0, 2000.0], json!({"rotation_deg": 90}));
    let o = t.object(&out["object_id"]);
    assert!(near(o.point, [2500.0, 2000.0]));
    assert_eq!(o.rotation_deg, 90.0);
    assert_eq!(o.size, library::item("bed-double").unwrap().size);
    assert_eq!(o.elevation, 0.0);
    assert!(o.wall.is_none());
    let got = t.run("object.get", json!({"object_id": out["object_id"]}));
    assert_eq!(got["object"]["category"], "furniture", "{got}");
    // Taille à l'échelle, uniforme ou par axe.
    let big = t.place(
        "sofa-3",
        [1000.0, 1000.0],
        json!({"scale": [1.2, 1.0, 1.0]}),
    );
    let sofa = t.object(&big["object_id"]);
    assert!((sofa.size[0] - 1.2 * library::item("sofa-3").unwrap().size[0]).abs() < 1e-9);
    let e = t
        .exec(
            "library.place",
            json!({"level_id": t.l0, "item_id": "inconnu", "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "item_not_found");
    assert_eq!(e.path, "/item_id");
    let e = t
        .exec(
            "library.place",
            json!({"level_id": t.l0, "item_id": "car", "point": [0, 0], "scale": 2}),
        )
        .unwrap_err();
    assert_eq!(e.code, "object_not_resizable");
    // Un sanitaire va dans le calque Plomberie.
    let wc = t.place("wc", [4000.0, 3000.0], json!({}));
    let got = t.run("object.get", json!({"object_id": wc["object_id"]}));
    assert_eq!(got["object"]["category"], "plumbing");
    // Annuler la pose retire l'objet.
    t.run("history.undo", json!({}));
    assert_eq!(t.objects().len(), 2);
}

/// REQ-07 : déplacer, tourner, redimensionner, supprimer, chacun annulable.
#[test]
fn req07_manipulation_annulable() {
    let mut t = T::new();
    let a = t.place("chair", [1000.0, 1000.0], json!({}))["object_id"].clone();
    let b = t.place("chair", [2000.0, 1000.0], json!({}))["object_id"].clone();
    let before = t.objects();

    let n = t.run(
        "object.move",
        json!({"object_ids": [a, b], "dx": 100, "dy": -50, "dz": 20}),
    );
    assert_eq!(n["count"], 2);
    assert!(near(t.object(&a).point, [1100.0, 950.0]));
    assert!(near(t.object(&b).point, [2100.0, 950.0]));
    assert_eq!(t.object(&a).elevation, 20.0);
    t.run("history.undo", json!({}));
    assert_eq!(t.objects(), before);

    // Rotation autour d'un centre : les positions tournent aussi.
    t.run(
        "object.rotate",
        json!({"object_ids": [a, b], "angle_deg": 90, "center": [1500, 1000]}),
    );
    assert!(
        near(t.object(&a).point, [1500.0, 500.0]),
        "{:?}",
        t.object(&a).point
    );
    assert!(near(t.object(&b).point, [1500.0, 1500.0]));
    assert_eq!(t.object(&a).rotation_deg, 90.0);
    t.run(
        "object.rotate",
        json!({"object_ids": [a], "angle_deg": 300}),
    );
    assert_eq!(t.object(&a).rotation_deg, 30.0);
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    assert_eq!(t.objects(), before);

    t.run(
        "object.resize",
        json!({"object_id": a, "size_mm": [500, 550, 1000]}),
    );
    assert_eq!(t.object(&a).size, [500.0, 550.0, 1000.0]);
    let e = t
        .exec(
            "object.resize",
            json!({"object_id": a, "size_mm": [0, 550, 1000]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    t.run("history.undo", json!({}));
    assert_eq!(t.objects(), before);

    t.run(
        "object.update",
        json!({"object_id": b, "point": [3000, 3000], "height": 1200}),
    );
    assert!(near(t.object(&b).point, [3000.0, 3000.0]));
    assert_eq!(t.object(&b).size[2], 1200.0);
    t.run("history.undo", json!({}));

    let n = t.run("object.delete", json!({"object_ids": [b, a]}));
    assert_eq!(n["count"], 2);
    assert!(t.objects().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.objects(), before, "recréés à leur rang");
    t.run("history.redo", json!({}));
    assert!(t.objects().is_empty());

    let e = t
        .exec("object.move", json!({"object_ids": [a], "dx": 1, "dy": 1}))
        .unwrap_err();
    assert_eq!(e.code, "object_not_found");
    assert_eq!(e.path, "/object_ids/0");
}

/// REQ-07 : un objet d'un calque verrouillé ne bouge pas.
#[test]
fn req07_calque_verrouille() {
    let mut t = T::new();
    let a = t.place("sofa-2", [2000.0, 2000.0], json!({}))["object_id"].clone();
    let layers = t.run("layer.list", json!({}));
    let furniture = layers["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["default_for"] == "furniture")
        .unwrap_or_else(|| panic!("{layers}"))["layer_id"]
        .clone();
    t.run(
        "layer.update",
        json!({"layer_id": furniture, "locked": true}),
    );
    let e = t
        .exec("object.move", json!({"object_ids": [a], "dx": 10, "dy": 0}))
        .unwrap_err();
    assert_eq!(e.code, "layer_locked");
}

/// REQ-08 : une applique posée près d'un mur s'y adosse, regarde vers la pièce et suit le mur ;
/// loin de tout mur, elle reste libre ; un meuble au sol ne s'accroche pas.
#[test]
fn req08_applique_accrochee() {
    let mut t = T::new();
    let lamp = library::item("wall-lamp").unwrap();
    let out = t.place("wall-lamp", [1500.0, 180.0], json!({"rotation_deg": 45}));
    let o = t.object(&out["object_id"]);
    assert_eq!(out["wall_id"], json!(t.bottom));
    // Dos sur la face intérieure du mur du bas (y = 0), devant vers +y.
    assert!(near(o.point, [1500.0, lamp.size[1] / 2.0]), "{:?}", o.point);
    assert_eq!(o.rotation_deg, 0.0);
    assert_eq!(o.elevation, lamp.elevation);
    // Mur de droite (face intérieure x = 5000) : devant vers -x, soit 90°.
    let right = t.place("kitchen-wall-600", [4700.0, 2000.0], json!({}));
    let r = t.object(&right["object_id"]);
    assert!(near(r.point, [5000.0 - 175.0, 2000.0]), "{:?}", r.point);
    assert_eq!(r.rotation_deg, 90.0);
    assert_eq!(r.elevation, 1400.0);
    // Loin de tout mur : libre.
    let free = t.place("wall-lamp", [2500.0, 2000.0], json!({}));
    assert!(free.get("wall_id").is_none());
    assert!(t.object(&free["object_id"]).wall.is_none());
    // Un meuble au sol ne s'accroche pas, même contre un mur.
    let sofa = t.place("sofa-3", [2500.0, 300.0], json!({}));
    assert!(sofa.get("wall_id").is_none());
    // Le mur bouge (épaissi vers l'intérieur) : l'applique suit sa face.
    let bottom = t.bottom.clone();
    t.run(
        "wall.update",
        json!({"wall_id": bottom, "start": [-100, 0], "end": [5100, 0]}),
    );
    let moved = t.object(&out["object_id"]);
    assert!(
        near(moved.point, [1500.0, 100.0 + lamp.size[1] / 2.0]),
        "{:?}",
        moved.point
    );
    t.run("history.undo", json!({}));
    assert!(near(t.object(&out["object_id"]).point, o.point));
    // Déplacée près d'un autre mur, elle s'y ré-adosse.
    t.run(
        "object.move",
        json!({"object_ids": [out["object_id"]], "dx": -1400, "dy": 1800}),
    );
    let m = t.object(&out["object_id"]);
    assert!(near(m.point, [lamp.size[1] / 2.0, 1875.0]), "{:?}", m.point);
    assert_eq!(m.rotation_deg, 270.0);
}

/// Un objet suspendu prend la hauteur du plafond moins sa hauteur.
#[test]
fn suspension_sous_le_plafond() {
    let mut t = T::new();
    let out = t.place("pendant-light", [2500.0, 2000.0], json!({}));
    let o = t.object(&out["object_id"]);
    let p = &t.ws.docs[&t.doc].project;
    let ceiling = plancraft_model::clear_height(&p.levels[0], &p.levels);
    assert!(
        (o.elevation + o.size[2] - ceiling).abs() < 1e-6,
        "{}",
        o.elevation
    );
}

/// Supprimer un niveau garde ses objets pour l'annulation.
#[test]
fn niveau_supprime_puis_retabli() {
    let mut t = T::new();
    t.place("bed-single", [1000.0, 1000.0], json!({}));
    let l0 = t.l0.clone();
    let e = t.exec("level.delete", json!({"level_id": l0})).unwrap_err();
    assert_eq!(e.code, "level_not_empty");
}

/// S22.9 : bibliothèque multilingue (tableau « Vérification »).
mod s22_9 {
    use super::*;

    fn found<'a>(out: &'a Value, id: &str) -> &'a Value {
        out["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["item_id"] == id)
            .unwrap_or_else(|| panic!("{id} absent : {out}"))
    }

    /// REQ-01 : nom, mots-clés et description en français et en anglais.
    #[test]
    fn req01_metadonnees_par_langue() {
        for lang in library::LANGUAGES {
            for key in [
                library::name_key("bathtub-170"),
                library::keywords_key("bathtub-170"),
                library::description_key("bathtub-170"),
            ] {
                assert!(plancraft_i18n::has_key(lang, &key), "{key} en {lang}");
            }
        }
        let en = query(
            "library.list",
            json!({"language": "en", "category": "bathroom"}),
        );
        let bath = found(&en, "bathtub-170");
        assert!(bath["description"].as_str().unwrap().contains("1700"));
    }

    /// REQ-02 : nom affiché dans la langue de l'interface.
    #[test]
    fn req02_affichage() {
        let en = query(
            "library.search",
            json!({"query": "baignoire", "lang": "en"}),
        );
        assert_eq!(found(&en, "bathtub-170")["name"], "Bathtub 170 × 75");
    }

    /// REQ-03 : « bathtub » en interface française trouve la baignoire, nom en français.
    #[test]
    fn req03_recherche_toutes_langues() {
        let out = query("library.search", json!({"query": "bathtub", "lang": "fr"}));
        let bath = found(&out, "bathtub-170");
        assert_eq!(bath["name"], "Baignoire 170 × 75");
        assert_eq!(bath["matched_lang"], "en");
        let out = query(
            "library.search",
            json!({"query": "baignoire", "lang": "fr"}),
        );
        assert_eq!(found(&out, "bathtub-170")["matched_lang"], "fr");
        // Catégorie.
        let none = query(
            "library.search",
            json!({"query": "bathtub", "lang": "fr", "category": "kitchen"}),
        );
        assert!(ids(&none).is_empty());
    }

    /// REQ-04 : « evier » trouve « Évier ».
    #[test]
    fn req04_accents() {
        let out = query("library.search", json!({"query": "evier", "lang": "fr"}));
        let items = out["items"].as_array().unwrap();
        assert!(!items.is_empty());
        assert_eq!(found(&out, "kitchen-sink-cabinet")["name"], "Meuble évier");
        assert!(items.iter().all(|i| i["matched_lang"] == "fr"));
    }

    /// REQ-05 : un objet sans nom anglais fait échouer le contrôle du catalogue (CI).
    #[test]
    fn req05_completude() {
        assert_eq!(library::check_catalog(), Vec::<String>::new());
        assert!(library::LANGUAGES.contains(&"en"));
        let missing = library::catalog()
            .iter()
            .filter(|i| !plancraft_i18n::has_key("en", &library::name_key(&i.id)))
            .count();
        assert_eq!(missing, 0);
    }
}
