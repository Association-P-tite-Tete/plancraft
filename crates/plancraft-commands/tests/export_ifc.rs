//! S12.2 : export IFC4 (`export.ifc`).
//!
//! Projet de référence : trois niveaux ; au rez-de-chaussée un séjour fermé par quatre murs
//! (dont un en parpaing doublé), une porte, une fenêtre, un doublage et un escalier ; à l'étage,
//! la même pièce avec une trémie.
//! Le fichier du projet de référence est aussi écrit dans `target/tmp/plancraft-reference.ifc`
//! pour la validation IDS et l'ouverture dans un visualiseur libre (REQ-09, REQ-10).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

#[derive(Default)]
struct Files(Mutex<HashMap<String, Vec<u8>>>);

struct TestEnv {
    counter: AtomicU64,
    files: Arc<Files>,
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .0
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

const PARPAING_DOUBLE: &str = "0193d2a0-0000-7000-8000-000000000002";

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    files: Arc<Files>,
    doc: String,
}

impl T {
    fn new() -> Self {
        let files = Arc::new(Files::default());
        let reg = plancraft_commands::registry();
        let mut ws = Workspace::new(Arc::new(TestEnv {
            counter: AtomicU64::new(1),
            files: files.clone(),
        }));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison de référence", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            reg,
            ws,
            files,
            doc,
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

    fn level(&self, i: usize) -> String {
        self.ws.docs[&self.doc].project.levels[i].id.to_string()
    }

    /// Projet de référence ; rend les identifiants utiles aux vérifications.
    fn reference(&mut self) -> Ids {
        let l0 = self.level(0);
        self.ok(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2500, "floor_thickness": 200}),
        );
        self.ok(
            "level.create",
            json!({"name": "Combles", "kind": "attic", "storey_height": 2200, "floor_thickness": 200}),
        );
        let walls = self.ok(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [6000, 0], [6000, 4000], [0, 4000]], "closed": true, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        self.ok(
            "wall.set_type",
            json!({"wall_ids": [walls[0]], "walltype_id": PARPAING_DOUBLE}),
        );
        let door = self.ok(
            "door.place",
            json!({"wall_id": walls[1], "offset": 1000, "width": 900, "height": 2150, "kind": "swing"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let window = self.ok(
            "window.place",
            json!({"wall_id": walls[2], "offset": 1500, "width": 1200, "height": 1250, "sill": 900, "kind": "double"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let lining = self.ok(
            "lining.create",
            json!({"wall_id": walls[3], "side": "left", "mode": "glued", "insulation": 80, "board": 12.5}),
        )["lining_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let room = self.ok("room.list", json!({}))["rooms"][0]["room_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.ok(
            "room.update",
            json!({"room_id": room, "name": "Séjour", "usage": "living"}),
        );
        let l1 = self.level(1);
        self.ok(
            "wall.create",
            json!({"level_id": l1, "points": [[0, 0], [6000, 0], [6000, 4000], [0, 4000]], "closed": true, "thickness": 200}),
        );
        self.ok(
            "slab_opening.create",
            json!({"level_id": l1, "polygon": [[4000, 500], [5000, 500], [5000, 3500], [4000, 3500]], "usage": "stairs"}),
        );
        self.ok(
            "stair.create",
            json!({"from_level_id": l0, "to_level_id": l1, "shape": "straight", "origin": [4500, 500], "direction_deg": 90, "width": 900}),
        );
        Ids {
            walls,
            door,
            window,
            lining,
            room,
        }
    }

    fn export(&mut self, input: Value) -> (Value, String) {
        let mut input = input;
        if input.get("path").is_none() {
            input["path"] = "maison.ifc".into();
        }
        let path = input["path"].as_str().unwrap().to_owned();
        let out = self.ok("export.ifc", input);
        let text = String::from_utf8(self.files.0.lock().unwrap()[&path].clone()).unwrap();
        (out, text)
    }
}

struct Ids {
    walls: Vec<String>,
    door: String,
    window: String,
    lining: String,
    room: String,
}

/// Entités du fichier : numéro → (type, arguments bruts).
fn entities(text: &str) -> HashMap<u32, (String, String)> {
    let data = &text[text.find("DATA;").unwrap()..text.find("ENDSEC;\nEND-ISO").unwrap()];
    data.lines()
        .filter(|l| l.starts_with('#'))
        .map(|l| {
            let eq = l.find('=').unwrap();
            let id: u32 = l[1..eq].parse().unwrap();
            let open = l.find('(').unwrap();
            let name = l[eq + 1..open].to_owned();
            let args = l[open + 1..l.len() - 2].to_owned();
            (id, (name, args))
        })
        .collect()
}

fn of_type<'a>(e: &'a HashMap<u32, (String, String)>, t: &str) -> Vec<(u32, &'a str)> {
    let mut v: Vec<(u32, &str)> = e
        .iter()
        .filter(|(_, (n, _))| n == t)
        .map(|(id, (_, a))| (*id, a.as_str()))
        .collect();
    v.sort();
    v
}

/// GlobalId IFC d'un UUID (22 caractères, alphabet IFC).
fn ifc_guid(uuid: &str) -> String {
    let u = uuid::Uuid::parse_str(uuid).unwrap();
    plancraft_io::ifc::step::global_id(*u.as_bytes())
}

fn first_arg(args: &str) -> &str {
    args.split(',').next().unwrap().trim_matches('\'')
}

/// REQ-01, REQ-08, REQ-13 : fichier STEP IFC4, millimètre, vue de référence ; rapport.
#[test]
fn req01_req08_req13_fichier_unites_vue() {
    let mut t = T::new();
    t.reference();
    let (out, text) = t.export(json!({}));
    assert!(text.starts_with("ISO-10303-21;\nHEADER;\n"));
    assert!(text.trim_end().ends_with("END-ISO-10303-21;"));
    assert!(text.contains("FILE_SCHEMA(('IFC4'));"));
    assert!(text.contains("FILE_DESCRIPTION(('ViewDefinition [ReferenceView_V1.2]'),'2;1');"));
    let e = entities(&text);
    assert_eq!(out["entities"], json!(e.len()));
    assert_eq!(out["bytes"], json!(text.len()));
    assert_eq!(out["path"], "maison.ifc");
    assert!(of_type(&e, "IFCSIUNIT")
        .iter()
        .any(|(_, a)| a.contains(".LENGTHUNIT.,.MILLI.,.METRE.")));
    // Toute référence pointe vers une entité existante.
    for (_, args) in e.values() {
        for r in args.split(|c: char| !(c == '#' || c.is_ascii_digit())) {
            if let Some(n) = r.strip_prefix('#') {
                assert!(e.contains_key(&n.parse().unwrap()), "#{n} manquante");
            }
        }
    }
    std::fs::write(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("plancraft-reference.ifc"),
        &text,
    )
    .unwrap();
}

/// REQ-02 : projet, site, bâtiment, un étage par niveau.
#[test]
fn req02_structure() {
    let mut t = T::new();
    t.reference();
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    assert_eq!(of_type(&e, "IFCPROJECT").len(), 1);
    assert_eq!(of_type(&e, "IFCSITE").len(), 1);
    assert_eq!(of_type(&e, "IFCBUILDING").len(), 1);
    let storeys = of_type(&e, "IFCBUILDINGSTOREY");
    assert_eq!(storeys.len(), 3);
    assert!(storeys.iter().any(|(_, a)| a.contains("'R+1'")));
    assert!(of_type(&e, "IFCRELAGGREGATES").len() >= 3);
}

/// REQ-03 : murs avec géométrie et couches ; parpaing doublé à 3 couches.
#[test]
fn req03_murs_et_couches() {
    let mut t = T::new();
    let ids = t.reference();
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let walls = of_type(&e, "IFCWALL");
    assert_eq!(walls.len(), 8);
    let w0 = walls
        .iter()
        .find(|(_, a)| first_arg(a) == ifc_guid(&ids.walls[0]))
        .expect("mur 0");
    assert!(!w0.1.contains(",$,$,.STANDARD."), "géométrie du mur");
    let sets = of_type(&e, "IFCMATERIALLAYERSET");
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].1.matches('#').count(), 3);
    assert!(of_type(&e, "IFCEXTRUDEDAREASOLID").len() >= 4);
    let rel = of_type(&e, "IFCRELASSOCIATESMATERIAL");
    assert!(rel[0].1.contains(&format!("(#{})", w0.0)));
}

/// REQ-04 : plancher et trémie en ouverture.
#[test]
fn req04_dalles_et_tremies() {
    let mut t = T::new();
    t.reference();
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let slabs = of_type(&e, "IFCSLAB");
    assert!(!slabs.is_empty());
    let openings = of_type(&e, "IFCOPENINGELEMENT");
    let voids = of_type(&e, "IFCRELVOIDSELEMENT");
    let slab_ids: Vec<u32> = slabs.iter().map(|(i, _)| *i).collect();
    assert!(
        voids
            .iter()
            .any(|(_, a)| slab_ids.iter().any(|s| a.contains(&format!(",#{s},")))),
        "trémie dans un plancher"
    );
    assert_eq!(openings.len(), voids.len());
}

/// REQ-05 : porte et fenêtre remplissent une ouverture du mur hôte.
#[test]
fn req05_portes_fenetres() {
    let mut t = T::new();
    let ids = t.reference();
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let door = of_type(&e, "IFCDOOR");
    let window = of_type(&e, "IFCWINDOW");
    assert_eq!(door.len(), 1);
    assert_eq!(window.len(), 1);
    assert_eq!(first_arg(door[0].1), ifc_guid(&ids.door));
    assert_eq!(first_arg(window[0].1), ifc_guid(&ids.window));
    assert!(door[0].1.contains("2150.,900.,.DOOR."));
    let fills = of_type(&e, "IFCRELFILLSELEMENT");
    assert_eq!(fills.len(), 2);
    let wall1 = of_type(&e, "IFCWALL")
        .into_iter()
        .find(|(_, a)| first_arg(a) == ifc_guid(&ids.walls[1]))
        .unwrap()
        .0;
    let fill = fills
        .iter()
        .find(|(_, a)| {
            a.ends_with(&format!("#{})", door[0].0)) || a.ends_with(&format!(",#{}", door[0].0))
        })
        .expect("porte remplie");
    let opening: u32 = fill.1.split(",#").nth(1).unwrap().parse().unwrap();
    assert_eq!(e[&opening].0, "IFCOPENINGELEMENT");
    assert!(of_type(&e, "IFCRELVOIDSELEMENT")
        .iter()
        .any(|(_, a)| a.ends_with(&format!(",#{wall1},#{opening}"))));
}

/// REQ-06 : espace nommé, usage, surface calculée en m².
#[test]
fn req06_espaces() {
    let mut t = T::new();
    let ids = t.reference();
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let spaces = of_type(&e, "IFCSPACE");
    assert_eq!(spaces.len(), 2);
    let sejour = spaces
        .iter()
        .find(|(_, a)| first_arg(a) == ifc_guid(&ids.room))
        .expect("séjour");
    assert!(sejour.1.contains("'S\\X2\\00E9\\X0\\jour'"));
    assert!(sejour.1.contains("'living'"));
    let area = of_type(&e, "IFCQUANTITYAREA")
        .into_iter()
        .find(|(_, a)| a.starts_with("'NetFloorArea'"))
        .unwrap();
    let value: f64 = area.1.split(',').nth(3).unwrap().parse().unwrap();
    // Aire du contour de la pièce (anneau extérieur moins les trous), en m².
    let rooms = t.ok("room.list", json!({}))["rooms"].clone();
    let room = rooms
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["room_id"] == json!(ids.room))
        .unwrap();
    let shoelace = |ring: &Value| -> f64 {
        let p: Vec<[f64; 2]> = ring
            .as_array()
            .unwrap()
            .iter()
            .map(|q| [q[0].as_f64().unwrap(), q[1].as_f64().unwrap()])
            .collect();
        let n = p.len();
        (0..n)
            .map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1])
            .sum::<f64>()
            .abs()
            / 2.0
    };
    let rings = room["polygon"].as_array().unwrap();
    let expected = (shoelace(&rings[0]) - rings[1..].iter().map(shoelace).sum::<f64>()) / 1e6;
    assert!(expected > 15.0);
    assert!((value - expected).abs() < 1e-4, "{value} ≠ {expected}");
    assert!(text.contains("'Qto_SpaceBaseQuantities'"));
}

/// REQ-07 : deux exports donnent les mêmes GlobalId.
#[test]
fn req07_identifiants_stables() {
    let mut t = T::new();
    t.reference();
    let guids = |text: &str| -> Vec<String> {
        let mut v: Vec<String> = entities(text)
            .values()
            .filter(|(_, a)| a.starts_with('\'') && a.len() > 24 && a.as_bytes()[23] == b'\'')
            .map(|(_, a)| a[1..23].to_owned())
            .collect();
        v.sort();
        v
    };
    let (_, a) = t.export(json!({"path": "a.ifc"}));
    let (_, b) = t.export(json!({"path": "b.ifc"}));
    let (ga, gb) = (guids(&a), guids(&b));
    assert!(ga.len() > 20);
    assert_eq!(ga, gb);
    let mut dedup = ga.clone();
    dedup.dedup();
    assert_eq!(dedup.len(), ga.len(), "GlobalId uniques");
}

/// REQ-11 : plus aucun proxy dans le projet de référence ; le doublage, longtemps exporté en
/// proxy, est un `IfcCovering` `CLADDING` depuis S12.19 (REQ-03).
#[test]
fn req11_proxys() {
    let mut t = T::new();
    let ids = t.reference();
    let (out, text) = t.export(json!({}));
    assert_eq!(out["proxies"], json!([]));
    let e = entities(&text);
    assert!(of_type(&e, "IFCBUILDINGELEMENTPROXY").is_empty());
    let cov = of_type(&e, "IFCCOVERING");
    assert_eq!(cov.len(), 1);
    assert_eq!(first_arg(cov[0].1), ifc_guid(&ids.lining));
    assert!(cov[0].1.ends_with(".CLADDING."));
}

/// Filtre `include`, schéma refusé, export d'une phase.
#[test]
fn filtres_et_erreurs() {
    let mut t = T::new();
    t.reference();
    let (out, text) = t.export(json!({"include": ["wall"]}));
    let e = entities(&text);
    assert_eq!(of_type(&e, "IFCWALL").len(), 8);
    assert!(of_type(&e, "IFCDOOR").is_empty());
    assert!(of_type(&e, "IFCSPACE").is_empty());
    assert_eq!(out["proxies"], json!([]));
    let err = t
        .run("export.ifc", json!({"path": "x.ifc", "schema": "IFC2X3"}))
        .unwrap_err();
    assert_eq!(err.code, "unsupported_schema");
    let (_, text) = t.export(json!({"phase": "existing"}));
    assert!(text.contains("IFCPROJECT"));
}

/// REQ-12 : commande longue (tâche MCP).
#[test]
fn req12_tache_longue() {
    let reg = registry();
    assert!(reg.is_long_running("export.ifc"));
}

/// Points 2D des contours (IFCPOLYLINE) atteints depuis l'entité `start`.
fn profile_points(e: &HashMap<u32, (String, String)>, start: u32) -> Vec<[f64; 2]> {
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![start];
    let mut out = Vec::new();
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        let (name, args) = &e[&id];
        if name == "IFCCARTESIANPOINT" {
            continue;
        }
        let refs = args
            .split(|c: char| !(c == '#' || c.is_ascii_digit()))
            .filter_map(|r| r.strip_prefix('#')?.parse::<u32>().ok());
        for r in refs {
            if name == "IFCPOLYLINE" {
                let a = e[&r].1.trim_matches(|c| c == '(' || c == ')');
                let v: Vec<f64> = a.split(',').map(|x| x.parse().unwrap()).collect();
                out.push([v[0], v[1]]);
            } else {
                todo.push(r);
            }
        }
    }
    out
}

/// Raccords d'angle : le volume du mur couvre l'angle extérieur (pas de carré manquant), comme
/// son contour en plan ; constat de l'aller-retour IFC de S12.9.
#[test]
fn req03_murs_raccordes_aux_angles() {
    let mut t = T::new();
    t.reference();
    // Étage : quatre murs de 200 sur l'axe 6000 × 4000.
    let wall = t.ws.docs[&t.doc].project.levels[1].walls[0].clone();
    assert_eq!((wall.start, wall.end), ([0.0, 0.0], [6000.0, 0.0]));
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let (_, args) = of_type(&e, "IFCWALL")
        .into_iter()
        .find(|(_, a)| first_arg(a) == ifc_guid(&wall.id.to_string()))
        .expect("mur sud de l'étage");
    let shape: u32 = args
        .split(',')
        .nth(6)
        .unwrap()
        .trim_start_matches('#')
        .parse()
        .unwrap();
    let pts = profile_points(&e, shape);
    let has = |p: [f64; 2]| {
        pts.iter()
            .any(|q| (q[0] - p[0]).abs() < 1e-6 && (q[1] - p[1]).abs() < 1e-6)
    };
    assert!(has([-100.0, -100.0]) && has([6100.0, -100.0]), "{pts:?}");
    assert!(has([100.0, 100.0]) && has([5900.0, 100.0]), "{pts:?}");
}

/// S12.19 : niveau R+1 équipé. Rend l'identifiant de la cuisine.
fn equip(t: &mut T) -> String {
    let l1 = t.level(1);
    let roof = t.ok(
        "roof.generate",
        json!({"level_id": l1, "shape": "hip", "pitch_deg": 35}),
    )["roof_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [3000, 700], "width_mm": 780, "height_mm": 980}),
    );
    let ops = t.ok("slab_opening.list", json!({"level_id": l1}));
    let op = ops["openings"][0]["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "slab_opening.update",
        json!({"opening_id": op, "guard": {"sides": [0, 1, 2]}}),
    );
    for (x, k) in [(1000, "washbasin"), (2000, "wc"), (3000, "shower")] {
        t.ok(
            "plumb.fixture.place",
            json!({"level_id": l1, "kind": k, "point": [x, 3000]}),
        );
    }
    for x in [500, 1100, 1700] {
        t.ok(
            "library.place",
            json!({"level_id": l1, "item_id": "sofa-3", "point": [x, 1500]}),
        );
    }
    for x in [600, 1200, 1800, 2400] {
        t.ok(
            "kitchen.cabinet.place",
            json!({"level_id": l1, "kind": "base", "width_mm": 600, "point": [x, 400]}),
        );
    }
    for (x, k) in [
        (500, "socket"),
        (900, "socket"),
        (1300, "switch"),
        (2000, "ceiling_light"),
    ] {
        t.ok(
            "elec.place",
            json!({"level_id": l1, "kind": k, "point": [x, 800]}),
        );
    }
    for (a, b) in [
        ([300, 300], [1500, 300]),
        ([1500, 300], [1500, 2000]),
        ([1500, 2000], [3000, 2000]),
    ] {
        t.ok(
            "plumb.pipe.create",
            json!({"level_id": l1, "network": "cold", "points": [[a[0], a[1], 100], [b[0], b[1], 100]], "diameter_mm": 16}),
        );
    }
    let rooms = t.ok("room.list", json!({"level_id": l1}));
    let kitchen = rooms["rooms"][0]["room_id"].as_str().unwrap().to_owned();
    t.ok(
        "room.update",
        json!({"room_id": kitchen, "name": "Cuisine", "usage": "kitchen"}),
    );
    t.ok(
        "dropceiling.create",
        json!({"room_id": kitchen, "height": 2100}),
    );
    kitchen
}

fn count(e: &HashMap<u32, (String, String)>, t: &str) -> usize {
    of_type(e, t).len()
}

/// S12.19 REQ-01 à REQ-07, REQ-09 : classes et types prédéfinis du projet équipé.
#[test]
fn s12_19_export_complet() {
    let mut t = T::new();
    t.reference();
    let kitchen = equip(&mut t);
    let (out, text) = t.export(json!({}));
    let e = entities(&text);
    // REQ-01 : une toiture, quatre pans, la fenêtre de toit perce son pan.
    assert_eq!(count(&e, "IFCROOF"), 1);
    let roof_slabs = of_type(&e, "IFCSLAB")
        .iter()
        .filter(|(_, a)| a.ends_with(".ROOF."))
        .count();
    assert_eq!(roof_slabs, 4);
    let pans: Vec<u32> = of_type(&e, "IFCSLAB")
        .iter()
        .filter(|(_, a)| a.ends_with(".ROOF."))
        .map(|(n, _)| *n)
        .collect();
    let voids = of_type(&e, "IFCRELVOIDSELEMENT");
    let in_pans = voids
        .iter()
        .filter(|(_, a)| pans.iter().any(|p| a.contains(&format!(",#{p},"))))
        .count();
    assert_eq!(in_pans, 1, "une fenêtre de toit perce un pan");
    // REQ-02 : garde-corps de trémie avec sa hauteur.
    let rails = of_type(&e, "IFCRAILING");
    assert_eq!(rails.len(), 1);
    assert!(rails[0].1.ends_with(".GUARDRAIL."));
    assert!(text.contains("Pset_RailingCommon"));
    // REQ-03 : doublage en revêtement.
    assert!(of_type(&e, "IFCCOVERING")
        .iter()
        .any(|(_, a)| a.ends_with(".CLADDING.")));
    // REQ-04 : 3 meubles et 4 caissons.
    assert_eq!(count(&e, "IFCFURNITURE"), 7);
    // REQ-05 : sanitaires aux bons types.
    let san: Vec<&str> = of_type(&e, "IFCSANITARYTERMINAL")
        .iter()
        .map(|(_, a)| *a)
        .collect();
    assert_eq!(san.len(), 3);
    for ty in [".WASHHANDBASIN.", ".TOILETPAN.", ".SHOWER."] {
        assert!(san.iter().any(|a| a.ends_with(ty)), "{ty} absent : {san:?}");
    }
    // REQ-06 : électricité.
    assert_eq!(count(&e, "IFCOUTLET"), 2);
    assert_eq!(count(&e, "IFCSWITCHINGDEVICE"), 1);
    assert_eq!(count(&e, "IFCLIGHTFIXTURE"), 1);
    // REQ-07 : tronçons avec diamètre.
    assert_eq!(count(&e, "IFCPIPESEGMENT"), 3);
    assert!(text.contains("NominalDiameter"));
    // Comptes par catégorie.
    let c = &out["counts"];
    assert_eq!(c["roof"], 1);
    assert_eq!(c["railing"], 1);
    assert_eq!(c["covering"], 1);
    assert_eq!(c["furniture"], 7);
    assert_eq!(c["sanitary"], 3);
    assert_eq!(c["electrical"], 4);
    assert_eq!(c["pipe"], 3);
    // REQ-09 : la prise est rangée dans l'espace Cuisine.
    let space = of_type(&e, "IFCSPACE")
        .into_iter()
        .find(|(_, a)| first_arg(a) == ifc_guid(&kitchen))
        .map(|(n, _)| n)
        .expect("espace Cuisine");
    let outlet = of_type(&e, "IFCOUTLET")[0].0;
    let rel = of_type(&e, "IFCRELCONTAINEDINSPATIALSTRUCTURE")
        .into_iter()
        .find(|(_, a)| a.ends_with(&format!(",#{space}")))
        .expect("rattachement à la cuisine");
    assert!(rel.1.contains(&format!("#{outlet}")), "{}", rel.1);
    std::fs::write(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("plancraft-reference-complet.ifc"),
        &text,
    )
    .unwrap();
}

/// S12.19 REQ-12 : `include` sans `furniture` n'écrit aucun meuble.
#[test]
fn s12_19_filtre_mobilier() {
    let mut t = T::new();
    t.reference();
    equip(&mut t);
    let all: Vec<&str> = [
        "wall",
        "slab",
        "door",
        "window",
        "space",
        "stair",
        "lining",
        "roof",
        "railing",
        "sanitary",
        "electrical",
        "pipe",
    ]
    .to_vec();
    let (out, text) = t.export(json!({"include": all}));
    let e = entities(&text);
    assert_eq!(count(&e, "IFCFURNITURE"), 0);
    assert_eq!(count(&e, "IFCSANITARYTERMINAL"), 3);
    assert!(out["counts"].get("furniture").is_none());
}
