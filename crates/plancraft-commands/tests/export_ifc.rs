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
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        Ok(self.files.0.lock().unwrap()[path].clone())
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
        json!({"roof_id": roof, "plane_id": 0, "position": [3000, 700], "width_mm": 780, "height_mm": 980, "columns": 2}),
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

/// S12.19 : garde-corps autonomes, dont un sur la volée de l'escalier.
fn railings(t: &mut T) {
    let (l0, l1) = (t.level(0), t.level(1));
    let stair = t.ws.docs[&t.doc].project.levels[0].stairs[0].id.to_string();
    for (level, points, kind, height, host) in [
        (
            &l1,
            json!([[500, 2000], [1500, 2000], [1500, 2600]]),
            "guard",
            1000,
            Value::Null,
        ),
        (
            &l1,
            json!([[2500, 2000], [3500, 2000]]),
            "fence",
            1200,
            Value::Null,
        ),
        (
            &l0,
            json!([[4500, 500], [4500, 3000]]),
            "handrail",
            900,
            json!(stair),
        ),
    ] {
        let mut input = json!({"level_id": level, "points": points, "kind": kind, "height_mm": height, "infill": {"type": "panel"}});
        if !host.is_null() {
            input["host_id"] = host;
        }
        t.ok("railing.create", input);
    }
}

/// S12.19 : un équipement de chauffage ou de ventilation de chaque type.
fn hvac(t: &mut T) {
    let l1 = t.level(1);
    for (kind, surface, at, props) in [
        ("radiator", "wall", [1000, 300], json!({"power_w": 1500})),
        (
            "heat_pump_indoor",
            "wall",
            [3000, 3700],
            json!({"power_w": 3500, "airflow_m3h": 720}),
        ),
        ("heat_pump_outdoor", "floor", [8000, 2000], json!({})),
        ("boiler", "floor", [3400, 3000], json!({"power_w": 24000})),
        (
            "water_tank",
            "floor",
            [3400, 1200],
            json!({"volume_l": 200}),
        ),
        ("ventilation_unit", "ceiling", [3000, 1600], json!({})),
        (
            "extract_vent",
            "ceiling",
            [2000, 1600],
            json!({"airflow_m3h": 90}),
        ),
        ("air_inlet", "wall", [300, 2000], json!({"airflow_m3h": 30})),
    ] {
        t.ok(
            "hvac.place",
            json!({"type": kind, "host": {"level_id": l1, "surface": surface}, "position": at, "props": props}),
        );
    }
    t.ok(
        "hvac.place",
        json!({"type": "underfloor_heating", "host": {"level_id": l1}, "zone": [[500, 500], [2500, 500], [2500, 2500], [500, 2500]]}),
    );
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
    // Projet entier, pour le lecteur libre de la CI (REQ-10, REQ-11).
    hvac(&mut t);
    railings(&mut t);
    let (_, full) = t.export(json!({}));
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
    assert_eq!(in_pans, 2, "chaque fenêtre du groupe perce le pan");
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
        &full,
    )
    .unwrap();
}

/// Arguments d'une entité, coupés aux virgules hors listes et textes.
fn args(a: &str) -> Vec<&str> {
    let (mut out, mut depth, mut text, mut start) = (Vec::new(), 0, false, 0);
    for (i, c) in a.char_indices() {
        match c {
            '\'' => text = !text,
            '(' if !text => depth += 1,
            ')' if !text => depth -= 1,
            ',' if !text && depth == 0 => {
                out.push(&a[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&a[start..]);
    out
}

fn numbers(list: &str) -> Vec<u32> {
    list.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

/// Numéro d'une référence `#n`.
fn reference(v: &str) -> u32 {
    numbers(v)[0]
}

/// Altitudes, dans le fichier entier, des sommets du produit `id`.
fn heights(e: &HashMap<u32, (String, String)>, id: u32) -> Vec<f64> {
    points(e, id).iter().map(|q| q[2]).collect()
}

/// Sommets du produit `id`, dans le repère du fichier ; d'une extrusion, seulement les deux bouts
/// de son axe.
fn points(e: &HashMap<u32, (String, String)>, id: u32) -> Vec<[f64; 3]> {
    let of = |n: u32| args(&e[&n].1);
    // Placement : altitudes cumulées des repères emboîtés.
    let product = of(id);
    let (mut z, mut at) = (0.0, product[5]);
    while at != "$" {
        let place = of(reference(at));
        let point = of(reference(of(reference(place[1]))[0]))[0];
        z += coordinates(point)[2];
        at = place[0];
    }
    let mut out = Vec::new();
    let mut todo = vec![reference(product[6])];
    while let Some(n) = todo.pop() {
        let (class, a) = &e[&n];
        match class.as_str() {
            "IFCCARTESIANPOINT" => {
                let c = coordinates(a);
                out.push([c[0], c[1], z + c[2]]);
            }
            "IFCEXTRUDEDAREASOLID" => {
                let a = args(a);
                let c = coordinates(of(reference(of(reference(a[1]))[0]))[0]);
                let depth: f64 = a[3].parse().unwrap();
                out.extend([0.0, depth].map(|d| [c[0], c[1], z + c[2] + d]));
            }
            "IFCSHAPEREPRESENTATION" => todo.extend(numbers(args(a)[3])),
            _ => todo.extend(numbers(a)),
        }
    }
    out
}

fn coordinates(list: &str) -> Vec<f64> {
    list.trim_matches(|c| c == '(' || c == ')')
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect()
}

fn span(v: &[f64]) -> [f64; 2] {
    [
        v.iter().copied().fold(f64::MAX, f64::min),
        v.iter().copied().fold(f64::MIN, f64::max),
    ]
}

/// S12.19 REQ-01 : les pans sont à l'altitude de la toiture, à un étage comme au rez-de-chaussée.
#[test]
fn s12_19_altitude_des_pans() {
    let mut t = T::new();
    t.reference();
    equip(&mut t);
    let (_, text) = t.export(json!({"include": ["roof"]}));
    let e = entities(&text);
    let p = &t.ws.docs[&t.doc].project;
    let g = &plancraft_geom::roof::level_roofs(p, &p.levels[1])[0];
    let pans: Vec<f64> = of_type(&e, "IFCSLAB")
        .iter()
        .flat_map(|(id, _)| heights(&e, *id))
        .collect();
    let tops: Vec<f64> = g
        .facets
        .iter()
        .flat_map(|f| f.pts.iter().map(|q| q[2]))
        .collect();
    assert!(p.levels[1].elevation > 0.0);
    assert!((span(&pans)[1] - span(&tops)[1]).abs() < 0.01);
    let low = span(&tops)[0] - g.pans[0].vt;
    assert!(
        (span(&pans)[0] - low).abs() < 0.01,
        "{:?} {low}",
        span(&pans)
    );
}

/// S12.19 REQ-01 : des fenêtres de toit groupées percent chacune leur pan, avec leur identifiant.
#[test]
fn s12_19_fenetres_de_toit_groupees() {
    let mut t = T::new();
    t.reference();
    equip(&mut t);
    let window = t.ws.docs[&t.doc].project.levels[1].roofs[0].windows[0].id;
    t.ok(
        "roof_window.update",
        json!({"doc": t.doc, "window_id": window, "columns": 2, "rows": 2, "width_mm": 400.0,
               "height_mm": 500.0}),
    );
    let (_, text) = t.export(json!({"include": ["roof"]}));
    let e = entities(&text);
    assert_eq!(count(&e, "IFCOPENINGELEMENT"), 4);
    unique_ids(&text, "fenêtres groupées");
}

/// Aucun identifiant global écrit deux fois (IFC4, règle d'unicité de `IfcRoot`) ; solides fermés, à
/// faces planes.
fn unique_ids(text: &str, of: &str) {
    let e = entities(text);
    let mut ids: Vec<&str> = e
        .values()
        .filter(|(_, a)| a.starts_with('\''))
        .map(|(_, a)| first_arg(a))
        .filter(|a| a.len() == 22)
        .collect();
    assert!(ids.len() > 3, "{of}");
    ids.sort_unstable();
    let twice: Vec<&str> = ids
        .windows(2)
        .filter(|w| w[0] == w[1])
        .map(|w| w[0])
        .collect();
    assert!(twice.is_empty(), "{of} : identifiants en double {twice:?}");
    for (n, _) in of_type(&e, "IFCFACETEDBREP") {
        sound(&brep(&e, n), of);
    }
}

/// Identifiants uniques sur chaque projet témoin du format et sur les projets livrés.
#[test]
fn identifiants_uniques_sur_les_projets_temoins() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Vec::new();
    for dir in ["tests/corpus/format", "assets/samples"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|x| x == "plancraft") {
                paths.push(path);
            }
        }
    }
    assert!(paths.len() > 50, "{} projets", paths.len());
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut t = T::new();
        t.files
            .0
            .lock()
            .unwrap()
            .insert(name.clone(), std::fs::read(&path).unwrap());
        t.doc = t
            .reg
            .execute("project.open", json!({"path": name}), &mut t.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let (_, text) = t.export(json!({}));
        unique_ids(&text, &name);
    }
}

/// Les doublages s'écrivent sans la catégorie des murs.
#[test]
fn doublages_sans_les_murs() {
    let mut t = T::new();
    t.reference();
    let (out, text) = t.export(json!({"include": ["lining"]}));
    let e = entities(&text);
    assert_eq!(count(&e, "IFCWALL"), 0);
    assert_eq!(count(&e, "IFCCOVERING"), 1);
    assert_eq!(out["counts"], json!({"lining": 1}));
}

/// S12.19 REQ-02 : garde-corps autonomes, rampe d'escalier et clôture, chacun dans son type ; la
/// rampe suit la volée.
#[test]
fn s12_19_garde_corps() {
    let mut t = T::new();
    t.reference();
    railings(&mut t);
    let (out, text) = t.export(json!({}));
    let e = entities(&text);
    let rails = of_type(&e, "IFCRAILING");
    assert_eq!(out["counts"]["railing"], 3);
    for (ty, name) in [
        (".GUARDRAIL.", "Garde-corps"),
        (".HANDRAIL.", "Rampe d''escalier"),
        (".USERDEFINED.", "Cl"),
    ] {
        let found = rails.iter().find(|(_, a)| a.ends_with(ty));
        let a = args(found.unwrap_or_else(|| panic!("{ty}")).1);
        assert!(a[2].starts_with(&format!("'{name}")), "{}", a[2]);
    }
    for h in [900.0, 1000.0, 1200.0] {
        assert!(text.contains(&format!("'Height',$,IFCPOSITIVELENGTHMEASURE({h:.0}.)")));
    }
    let ramp = rails
        .iter()
        .find(|(_, a)| a.ends_with(".HANDRAIL."))
        .unwrap()
        .0;
    let p = &t.ws.docs[&t.doc].project;
    let r = &p.levels[0].railings[0];
    let base = plancraft_commands::railing::layout(p, &p.levels[0], r).base;
    assert!(base[1][2] - base[0][2] > 1000.0, "{base:?}");
    let z = span(&heights(&e, ramp));
    assert!((z[0] - base[0][2]).abs() < 0.01 && (z[1] - base[1][2] - 900.0).abs() < 0.01);
}

/// S12.19 REQ-08, REQ-09 : chauffage et ventilation dans leur classe, avec leurs caractéristiques,
/// rangés dans leur pièce ; l'unité extérieure reste à l'étage.
#[test]
fn s12_19_chauffage_et_ventilation() {
    let mut t = T::new();
    t.reference();
    let kitchen = equip(&mut t);
    hvac(&mut t);
    let (out, text) = t.export(json!({}));
    let e = entities(&text);
    assert_eq!(out["counts"]["hvac"], 9);
    for (class, n) in [
        ("IFCSPACEHEATER", 2),
        ("IFCUNITARYEQUIPMENT", 2),
        ("IFCBOILER", 1),
        ("IFCTANK", 1),
        ("IFCFAN", 1),
        ("IFCAIRTERMINAL", 2),
    ] {
        assert_eq!(count(&e, class), n, "{class}");
    }
    let radiator = of_type(&e, "IFCSPACEHEATER")
        .into_iter()
        .find(|(_, a)| a.ends_with(".RADIATOR."))
        .unwrap();
    assert_eq!(args(radiator.1)[2], "'Radiateur'");
    assert!(text.contains("'heat_pump_outdoor'"));
    // Puissance en W, débit en m³/s, volume en m³.
    assert!(text.contains("'RatedPower',$,IFCPOWERMEASURE(1500.)"));
    assert!(text.contains("'AirFlowRate',$,IFCVOLUMETRICFLOWRATEMEASURE(0.2)"));
    assert!(text.contains("'StorageVolume',$,IFCVOLUMEMEASURE(0.2)"));
    let space = of_type(&e, "IFCSPACE")
        .into_iter()
        .find(|(_, a)| first_arg(a) == ifc_guid(&kitchen))
        .unwrap()
        .0;
    let rels = of_type(&e, "IFCRELCONTAINEDINSPATIALSTRUCTURE");
    let room = rels
        .iter()
        .find(|(_, a)| a.ends_with(&format!(",#{space}")))
        .unwrap();
    let inside = numbers(args(room.1)[4]);
    assert!(inside.contains(&radiator.0));
    let outside: Vec<u32> = of_type(&e, "IFCUNITARYEQUIPMENT")
        .iter()
        .filter(|(id, _)| !inside.contains(id))
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(outside.len(), 1);
    assert!(rels
        .iter()
        .any(|(_, a)| numbers(args(a)[4]).contains(&outside[0])));
    // Filtre (REQ-12).
    let (out, text) = t.export(json!({"include": ["wall", "space"]}));
    assert!(out["counts"].get("hvac").is_none());
    assert!(!text.contains("IFCSPACEHEATER"));
}

/// S12.19 REQ-09 : une prise posée sur chacun des quatre murs est dans la pièce qu'elle regarde.
#[test]
fn s12_19_prise_murale_dans_sa_piece() {
    let mut t = T::new();
    let ids = t.reference();
    let l0 = t.level(0);
    for at in [[1000, 150], [5850, 3000], [1000, 3850], [150, 2000]] {
        t.ok(
            "elec.place",
            json!({"level_id": l0, "kind": "socket", "point": at}),
        );
    }
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let space = of_type(&e, "IFCSPACE")
        .into_iter()
        .find(|(_, a)| first_arg(a) == ifc_guid(&ids.room))
        .unwrap()
        .0;
    let rel = of_type(&e, "IFCRELCONTAINEDINSPATIALSTRUCTURE")
        .into_iter()
        .find(|(_, a)| a.ends_with(&format!(",#{space}")))
        .unwrap();
    let inside = numbers(args(rel.1)[4]);
    let outlets = of_type(&e, "IFCOUTLET");
    assert_eq!(outlets.len(), 4);
    assert!(outlets.iter().all(|(id, _)| inside.contains(id)));
}

/// S12.19 REQ-13 : l'import relit le projet équipé avec les mêmes nombres ; la toiture, le mobilier
/// et les équipements reviennent en objets maillés, aucun n'est ignoré.
#[test]
fn s12_19_aller_retour() {
    let mut t = T::new();
    t.reference();
    equip(&mut t);
    hvac(&mut t);
    railings(&mut t);
    let (out, _) = t.export(json!({}));
    let back = t
        .reg
        .execute(
            "import.ifc",
            json!({"path": "maison.ifc", "mode": "new"}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    let (r, c) = (&back["report"], &out["counts"]);
    assert_eq!(r["walls"], c["wall"]);
    assert_eq!(r["slabs"], c["slab"]);
    assert_eq!(r["rooms"], c["space"]);
    let n = |v: &Value| v.as_u64().unwrap();
    // Les deux fenêtres de toit ne percent pas un mur : reprises en objets maillés.
    assert_eq!(n(&r["openings"]) + 2, n(&c["door"]) + n(&c["window"]));
    assert_eq!(r["by_class"]["IFCWINDOW"]["meshed"], 2);
    assert_eq!(r["by_class"]["IFCSTAIR"]["read"], c["stair"]);
    let classes = r["by_class"].as_object().unwrap();
    // Un escalier et une toiture n'ont pas de forme propre dans le fichier.
    for (class, x) in classes {
        let shapeless = ["IFCSTAIR", "IFCROOF"].contains(&class.as_str());
        assert!(shapeless || x["skipped"] == 0, "{class} : {x}");
    }
}

/// Un objet sous le sol de son niveau est reposé au sol à l'import, et le rapport le dit.
#[test]
fn objet_sous_le_sol_signale_a_l_import() {
    let mut t = T::new();
    t.reference();
    let level = t.level(1);
    for z in [100, -300] {
        t.ok(
            "plumb.pipe.create",
            json!({"level_id": level, "network": "cold", "points": [[1000, 1000, z], [2000, 1000, z]], "diameter_mm": 16}),
        );
    }
    t.export(json!({"include": ["wall", "pipe"]}));
    let back = t
        .reg
        .execute(
            "import.ifc",
            json!({"path": "maison.ifc", "mode": "new"}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    let raised = back["report"]["raised_objects"].as_array().unwrap();
    assert_eq!(raised.len(), 1);
    let p = &t.ws.docs[back["doc"].as_str().unwrap()].project;
    let at: Vec<f64> = p
        .levels
        .iter()
        .flat_map(|l| &l.objects)
        .filter(|o| json!(o.id) == raised[0])
        .map(|o| o.elevation)
        .collect();
    assert_eq!(at, [0.0]);
}

/// Un projet en anglais nomme tous ses objets en anglais.
#[test]
fn noms_dans_la_langue_du_projet() {
    let mut t = T::new();
    t.doc = t
        .reg
        .execute(
            "project.new",
            json!({"name": "House", "country": "FR", "language": "en"}),
            &mut t.ws,
        )
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    t.reference();
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    for (class, name) in [
        ("IFCWALL", "Wall"),
        ("IFCDOOR", "Door"),
        ("IFCWINDOW", "Window"),
        ("IFCSLAB", "Floor"),
        ("IFCSTAIR", "Stair"),
        ("IFCSITE", "Site"),
    ] {
        let of = of_type(&e, class);
        assert!(!of.is_empty(), "{class}");
        assert!(
            of.iter().all(|(_, a)| a.contains(&format!(",$,'{name}',"))),
            "{class} : {of:?}"
        );
    }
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
        "hvac",
    ]
    .to_vec();
    let (out, text) = t.export(json!({"include": all}));
    let e = entities(&text);
    assert_eq!(count(&e, "IFCFURNITURE"), 0);
    assert_eq!(count(&e, "IFCSANITARYTERMINAL"), 3);
    assert!(out["counts"].get("furniture").is_none());
}

/// S12.20 : maison de 8 × 6 m à un niveau, sous un toit à deux pans de faîtage est-ouest ; rend
/// l'identifiant du toit et ceux des murs (sud, est, nord, ouest).
fn gabled(t: &mut T) -> (String, Vec<String>) {
    gabled_of(t, 8000)
}

fn gabled_of(t: &mut T, length: i64) -> (String, Vec<String>) {
    let l0 = t.level(0);
    let walls = t.ok(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 0], [length, 0], [length, 6000], [0, 6000]], "closed": true, "thickness": 200}),
    )["wall_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let roof = t.ok(
        "roof.generate",
        json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "base_height": 2500}),
    )["roof_id"]
        .as_str()
        .unwrap()
        .to_owned();
    (roof, walls)
}

/// Entité de l'objet `uuid`.
fn entity_of(e: &HashMap<u32, (String, String)>, uuid: &str) -> u32 {
    let guid = ifc_guid(uuid);
    *e.iter()
        .find(|(_, (_, a))| a.starts_with('\'') && first_arg(a) == guid)
        .unwrap_or_else(|| panic!("{uuid} absent"))
        .0
}

/// Entités des parties agrégées par `whole`.
fn parts_of(e: &HashMap<u32, (String, String)>, whole: u32) -> Vec<u32> {
    of_type(e, "IFCRELAGGREGATES")
        .iter()
        .filter(|(_, a)| a.contains(&format!(",#{whole},(")))
        .flat_map(|(_, a)| numbers(args(a)[5]))
        .collect()
}

/// S12.20 REQ-01 : les murs pignons montent jusqu'à la sous-face du faîtage.
#[test]
fn s12_20_pignons() {
    let mut t = T::new();
    let (_, walls) = gabled(&mut t);
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let p = &t.ws.docs[&t.doc].project;
    let g = &plancraft_geom::roof::level_roofs(p, &p.levels[0])[0];
    let ridge = g.ridge[0][2] - g.vertical_thickness;
    let own = p.levels[0].walls[0].height;
    let top = |w: &str| span(&heights(&e, entity_of(&e, w)))[1];
    assert!(ridge > own + 2000.0);
    for w in [&walls[1], &walls[3]] {
        assert!((top(w) - ridge).abs() < 0.01, "{} {ridge}", top(w));
    }
    for w in [&walls[0], &walls[2]] {
        assert_eq!(top(w), own);
    }
    // L'import garde quatre murs à leur hauteur propre : le toit les prolonge à nouveau.
    let back = t
        .reg
        .execute(
            "import.ifc",
            json!({"path": "maison.ifc", "mode": "new"}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    assert_eq!(back["report"]["walls"], 4);
    let p = &t.ws.docs[back["doc"].as_str().unwrap()].project;
    assert!(p.levels[0]
        .walls
        .iter()
        .all(|w| (w.height - own).abs() < 0.01));
}

/// S12.20 REQ-02 : un refend attaché suit la sous-face, qu'il soit plus bas ou plus haut qu'elle.
#[test]
fn s12_20_mur_sous_le_toit() {
    for height in [1000, 4000, 9000] {
        let mut t = T::new();
        let (roof, _) = gabled(&mut t);
        let l0 = t.level(0);
        let wall = t.ok(
            "wall.create",
            json!({"level_id": l0, "points": [[4000, 100], [4000, 5900]], "thickness": 200, "height": height}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        t.ok(
            "wall.attach_to_roof",
            json!({"wall_ids": [wall], "roof_id": roof}),
        );
        let (_, text) = t.export(json!({"include": ["wall"]}));
        let e = entities(&text);
        let p = &t.ws.docs[&t.doc].project;
        let g = &plancraft_geom::roof::level_roofs(p, &p.levels[0])[0];
        let pts = points(&e, entity_of(&e, &wall));
        let high = pts.iter().filter(|q| q[2] > 1.0);
        for q in high {
            let under = g.underside_at([q[0], q[1]]).unwrap();
            assert!((q[2] - under).abs() < 0.01, "{height} : {q:?} {under}");
        }
        let ridge = g.ridge[0][2] - g.vertical_thickness;
        let top = pts.iter().map(|q| q[2]).fold(0.0, f64::max);
        assert!((top - ridge).abs() < 0.01, "{height} : {top} {ridge}");
        // Un seul solide, même coupé par le faîtage.
        assert_eq!(count(&e, "IFCFACETEDBREP"), 3, "{height}");
    }
}

/// S12.20 REQ-02 et import : murs attachés d'une maison en L ou en T, tournée ou non. Un seul
/// solide par morceau continu, et l'import rend tous les murs à leur hauteur propre.
#[test]
fn s12_20_murs_attaches_relus() {
    let l_shape = [
        [0, 0],
        [12000, 0],
        [12000, 6000],
        [6000, 6000],
        [6000, 12000],
        [0, 12000],
    ];
    let t_shape = [
        [0, 0],
        [16000, 0],
        [16000, 6000],
        [11000, 6000],
        [11000, 12000],
        [5000, 12000],
        [5000, 6000],
        [0, 6000],
    ];
    for (plan, deg) in [&l_shape[..], &t_shape[..]]
        .into_iter()
        .flat_map(|p| [0, 10, 30, 45, 77, 120].map(|a| (p, a)))
    {
        let case = format!("{} côtés, {deg}°", plan.len());
        let mut t = T::new();
        let l0 = t.level(0);
        let (s, c) = f64::from(deg).to_radians().sin_cos();
        let at = |q: [i32; 2]| {
            let (x, y) = (f64::from(q[0]), f64::from(q[1]));
            [x * c - y * s + 15000.0, x * s + y * c - 4000.0]
        };
        let around: Vec<_> = plan.iter().map(|q| at(*q)).collect();
        t.ok(
            "wall.create",
            json!({"level_id": l0, "points": around, "closed": true, "thickness": 300}),
        );
        let roof = t.ok(
            "roof.generate",
            json!({"level_id": l0, "shape": "hip", "pitch_deg": 40, "base_height": 2500}),
        )["roof_id"]
            .clone();
        let mut inner = Vec::new();
        for (ends, height) in [
            ([[3000, 150], [3000, 5000]], 3500),
            ([[150, 3000], [11000, 3000]], 3000),
        ] {
            let ends = ends.map(at);
            let out = t.ok(
                "wall.create",
                json!({"level_id": l0, "points": ends, "thickness": 100, "height": height}),
            );
            inner.push(out["wall_ids"][0].clone());
        }
        t.ok(
            "wall.attach_to_roof",
            json!({"wall_ids": inner, "roof_id": roof}),
        );
        t.export(json!({}));
        let mut own: Vec<f64> = t.ws.docs[&t.doc].project.levels[0]
            .walls
            .iter()
            .map(|w| w.height)
            .collect();
        let back = t
            .reg
            .execute(
                "import.ifc",
                json!({"path": "maison.ifc", "mode": "new"}),
                &mut t.ws,
            )
            .unwrap()
            .output;
        assert_eq!(back["report"]["walls"], plan.len() + 2, "{case}");
        let mut read: Vec<f64> = t.ws.docs[back["doc"].as_str().unwrap()].project.levels[0]
            .walls
            .iter()
            .map(|w| w.height)
            .collect();
        own.sort_by(f64::total_cmp);
        read.sort_by(f64::total_cmp);
        for (a, b) in own.iter().zip(&read) {
            assert!((a - b).abs() < 0.01, "{case} : {own:?} {read:?}");
        }
    }
}

/// S12.20 REQ-03 à REQ-06 : une lucarne de chaque forme, avec ses parties et son percement.
#[test]
fn s12_20_formes_de_lucarnes() {
    for kind in [
        "gable",
        "shed",
        "reverse",
        "hip",
        "half_hip",
        "trapezoid",
        "pediment",
        "arched",
        "oculus",
        "vent",
    ] {
        let mut t = T::new();
        let (roof, _) = gabled(&mut t);
        let dormer = t.ok(
            "dormer.create",
            json!({"roof_id": roof, "plane_id": 0, "kind": kind, "position": [4000, 800], "width_mm": 1000, "height_mm": 900}),
        )["dormer_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (out, text) = t.export(json!({}));
        let e = entities(&text);
        assert_eq!(out["counts"]["roof"], 2, "{kind}");
        assert_eq!(out["proxies"], json!([]), "{kind}");
        let whole = entity_of(&e, &dormer);
        assert_eq!(e[&whole].0, "IFCELEMENTASSEMBLY");
        assert!(e[&whole].1.contains(&format!(",'{kind}',")), "{kind}");
        let mut classes: Vec<&str> = parts_of(&e, whole)
            .iter()
            .map(|n| e[n].0.as_str())
            .collect();
        classes.sort_unstable();
        // L'outeau est une ouverture triangulaire : ni vitrage, ni façade.
        let glazed = kind != "vent";
        assert_eq!(classes.contains(&"IFCWINDOW"), glazed, "{kind}");
        assert_eq!(classes.contains(&"IFCWALL"), glazed, "{kind}");
        assert!(classes.contains(&"IFCSLAB"), "{kind}");
        // Percement : l'emprise de la lucarne dans le pan qui la porte.
        let voids = of_type(&e, "IFCRELVOIDSELEMENT");
        assert_eq!(voids.len(), 1, "{kind}");
        let pan = &e[&reference(args(voids[0].1)[4])];
        assert!(pan.0 == "IFCSLAB" && pan.1.ends_with(".ROOF."), "{pan:?}");
        unique_ids(&text, kind);
        // À l'import, une lucarne n'ajoute aucun mur à la maison.
        let back = t
            .reg
            .execute(
                "import.ifc",
                json!({"path": "maison.ifc", "mode": "new"}),
                &mut t.ws,
            )
            .unwrap()
            .output;
        assert_eq!(back["report"]["walls"], 4, "{kind}");
        // Sans les menuiseries, le percement reste (REQ-12).
        let (_, text) = t.export(json!({"include": ["roof"]}));
        let e = entities(&text);
        assert_eq!(count(&e, "IFCWINDOW"), 0);
        assert_eq!(count(&e, "IFCOPENINGELEMENT"), 1);
        let (_, text) = t.export(json!({"include": ["wall", "window"]}));
        let e = entities(&text);
        assert_eq!(count(&e, "IFCELEMENTASSEMBLY"), 0);
        assert_eq!(count(&e, "IFCWINDOW"), 0);
    }
}

/// S12.20 REQ-03, REQ-07 : la baie d'une lucarne pendante n'est écrite qu'avec son mur, qui monte
/// jusqu'à la lucarne ; le pan est percé jusqu'à l'égout.
#[test]
fn s12_20_lucarne_pendante() {
    let mut t = T::new();
    let (roof, walls) = gabled(&mut t);
    t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "placement": "hanging", "position": [4000, 0], "width_mm": 1600, "height_mm": 1500,
               "bay": {"kind": "window", "width_mm": 900, "height_mm": 1400, "sill_mm": 2300}}),
    );
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let p = &t.ws.docs[&t.doc].project;
    let g = &plancraft_geom::roof::level_roofs(p, &p.levels[0])[0];
    let glass = g.dormers[0]
        .faces
        .iter()
        .filter(|(k, _)| *k == plancraft_geom::roof::DormerPart::Glass)
        .count();
    assert_eq!(count(&e, "IFCWINDOW"), 1 + glass.min(1));
    let own = p.levels[0].walls[0].height;
    let top = span(&heights(&e, entity_of(&e, &walls[0])))[1];
    assert!(top > own + 500.0, "{top}");
    let voids = g.dormers[0].openings().count();
    assert!(voids > 1);
    assert_eq!(count(&e, "IFCOPENINGELEMENT"), voids + 1);
    unique_ids(&text, "pendante");
}

/// S12.20 REQ-08 : terrasse rentrante, avec son sol et son garde-corps.
#[test]
fn s12_20_terrasse_rentrante() {
    let mut t = T::new();
    let (roof, _) = gabled(&mut t);
    let dormer = t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "placement": "recessed", "position": [4000, 600], "width_mm": 2000, "height_mm": 2000, "depth_mm": 1500, "floor_mm": 2500, "guard_height_mm": 1000}),
    )["dormer_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let whole = entity_of(&e, &dormer);
    assert!(e[&whole].1.contains(",'recessed',"));
    let parts = parts_of(&e, whole);
    let one = |class: &str, end: &str| {
        let hit = |n: &&u32| e[n].0 == class && e[n].1.ends_with(end);
        assert_eq!(parts.iter().filter(hit).count(), 1, "{class} {end}");
    };
    one("IFCSLAB", ".FLOOR.");
    one("IFCRAILING", ".GUARDRAIL.");
    assert!(text.contains("'Height',$,IFCPOSITIVELENGTHMEASURE(1000.),$"));
    unique_ids(&text, "terrasse");
}

/// S12.20 REQ-09 à REQ-11 : fenêtres de toit fermées, à leurs dimensions, avec leur ouverture.
#[test]
fn s12_20_fenetres_de_toit() {
    let mut t = T::new();
    let (roof, _) = gabled(&mut t);
    let window = t.ok(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [2000, 1500], "width_mm": 780, "height_mm": 980, "operation": "pivot"}),
    )["window_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let export = |t: &mut T| {
        let (out, text) = t.export(json!({}));
        assert_eq!(out["proxies"], json!([]));
        unique_ids(&text, "fenêtre de toit");
        (out, entities(&text))
    };
    let (_, closed) = export(&mut t);
    let pts = points(&closed, entity_of(&closed, &window));
    t.ok(
        "roof_window.update",
        json!({"window_id": window, "open_deg": 20}),
    );
    let (_, e) = export(&mut t);
    let n = entity_of(&e, &window);
    let a = args(&e[&n].1);
    let size = [a[9], a[8]].map(|v| v.parse::<f64>().unwrap());
    assert!((size[0] - 780.0).abs() < 0.01 && (size[1] - 980.0).abs() < 0.01);
    assert_eq!(a[10], ".SKYLIGHT.");
    assert_eq!(points(&e, n), pts, "dessinée fermée");
    let fills = of_type(&e, "IFCRELFILLSELEMENT");
    assert_eq!(fills.len(), 1);
    assert_eq!(count(&e, "IFCWINDOWTYPE"), 1);
    assert!(of_type(&e, "IFCWINDOWPANELPROPERTIES")[0]
        .1
        .contains(".PIVOTHORIZONTAL."));
    // Groupe, puis verrière d'un seul tenant.
    for (more, windows) in [
        (
            json!({"open_deg": 0, "columns": 2, "rows": 2, "width_mm": 400, "height_mm": 500}),
            4,
        ),
        (
            json!({"operation": "glazed_roof", "columns": 3, "rows": 1, "width_mm": 2400, "height_mm": 980, "position": [4000, 1500]}),
            1,
        ),
    ] {
        let mut input = more;
        input["window_id"] = window.clone().into();
        t.ok("roof_window.update", input);
        let (out, e) = export(&mut t);
        assert_eq!(count(&e, "IFCWINDOW"), windows);
        assert_eq!(count(&e, "IFCOPENINGELEMENT"), windows);
        assert_eq!(out["counts"]["window"], windows);
    }
}

/// Murs fermés d'un bâtiment décalé de `dy`, et sa toiture à pans.
fn hipped(t: &mut T, dy: i64, plan: &[[i64; 2]]) -> (Value, Vec<String>) {
    let l0 = t.level(0);
    let around: Vec<_> = plan.iter().map(|q| [q[0], q[1] + dy]).collect();
    let walls = t.ok(
        "wall.create",
        json!({"level_id": l0, "points": around, "closed": true, "thickness": 200, "height": 2500}),
    )["wall_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    let roof = t.ok(
        "roof.generate",
        json!({"level_id": l0, "shape": "hip", "pitch_deg": 45, "verge_overhang": 200}),
    )["roof_id"]
        .clone();
    (roof, walls)
}

/// Corps haut entre deux ailes basses (#662) : ses pignons continuent au-dessus des ailes.
fn stepped(t: &mut T, dy: i64) -> (Value, Vec<String>) {
    let (roof, walls) = hipped(
        t,
        dy,
        &[
            [100, 100],
            [13_900, 100],
            [13_900, 3900],
            [9900, 3900],
            [9900, 7900],
            [4100, 7900],
            [4100, 3900],
            [100, 3900],
        ],
    );
    for k in 0..8 {
        let kind = if k % 2 == 1 { "gable" } else { "eave" };
        t.ok(
            "roof.edge.set",
            json!({"roof_id": roof, "edge_index": k, "kind": kind}),
        );
    }
    (roof, walls)
}

/// Façade brisée, pentes différentes (#661) : une marche entre pans, sans mur pour la fermer.
fn broken(t: &mut T, dy: i64) -> Value {
    let plan = [
        [0, 0],
        [5000, 200],
        [5000, 240],
        [9800, 40],
        [9800, 8000],
        [0, 8000],
    ];
    let (roof, _) = hipped(t, dy, &plan);
    for (k, slope) in [(0, 20), (2, 60)] {
        t.ok(
            "roof.plane.update",
            json!({"roof_id": roof, "plane_id": k, "slope_deg": slope}),
        );
    }
    roof
}

/// Le mur d'un corps haut monte au-dessus du toit de l'aile, dont le toit continue sous le débord ;
/// une marche sans mur est fermée par un panneau de la toiture.
#[test]
fn s12_20_marches_entre_pans() {
    let mut t = T::new();
    let (roof, _) = stepped(&mut t, 0);
    let g = {
        let p = &t.ws.docs[&t.doc].project;
        plancraft_geom::roof::level_roofs(p, &p.levels[0]).remove(0)
    };
    assert_eq!(g.flanks.len(), 2);
    assert!(!g.tucked.is_empty());
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    for x in &g.flanks {
        assert!(x.wall && !x.taken);
        // Chaque sommet du prolongement, sur les deux faces du mur, est dans son solide.
        let wall = points(&e, entity_of(&e, &x.piece.wall_id.to_string()));
        let f = &x.piece.frame;
        for o in [f.lo, f.hi] {
            for q in x.piece.outline_at(o) {
                let at = [
                    f.origin[0] + f.d[0] * q[0] + f.n[0] * o,
                    f.origin[1] + f.d[1] * q[0] + f.n[1] * o,
                    q[1],
                ];
                let near = |p: &[f64; 3]| (0..3).all(|k| (p[k] - at[k]).abs() < 0.01);
                assert!(wall.iter().any(near), "{at:?} {wall:?}");
            }
        }
    }
    let parts = parts_of(&e, entity_of(&e, roof.as_str().unwrap()));
    for f in &g.tucked {
        let found = parts.iter().any(|id| {
            let all = points(&e, *id);
            f.pts.iter().all(|q| {
                all.iter()
                    .any(|p| (0..3).all(|k| (p[k] - q[k]).abs() < 0.01))
            })
        });
        assert!(found, "{f:?}");
    }
    assert_eq!(count(&e, "IFCCOVERING"), 0);

    let mut t = T::new();
    let roof = broken(&mut t, 0);
    let (_, text) = t.export(json!({}));
    let e = entities(&text);
    let parts = parts_of(&e, entity_of(&e, roof.as_str().unwrap()));
    let panels = parts.iter().filter(|p| e[p].0 == "IFCCOVERING").count();
    assert!(panels > 0);
    unique_ids(&text, "marche");
}

/// Parois épaisses d'une lucarne (#761) en solides ; un mur attaché à la toiture, sous une lucarne
/// pendante à petit toit épais, garde un prolongement fermé au-dessus du pan.
#[test]
fn s12_20_parois_epaisses() {
    let mut t = T::new();
    let (roof, walls) = gabled(&mut t);
    t.ok(
        "wall.attach_to_roof",
        json!({"wall_ids": [walls[0]], "roof_id": roof}),
    );
    let before = {
        let (_, text) = t.export(json!({}));
        let e = entities(&text);
        span(&heights(&e, entity_of(&e, &walls[0])))[1]
    };
    for roof_mm in [20, 60, 140, 300] {
        for kind in ["gable", "shed", "reverse"] {
            let id = t.ok(
                "dormer.create",
                json!({"roof_id": roof, "plane_id": 0, "kind": kind, "placement": "hanging", "position": [4000, 0], "width_mm": 1600, "height_mm": 1500,
                       "cheek_thickness_mm": 100, "roof_thickness_mm": roof_mm,
                       "bay": {"kind": "window", "width_mm": 900, "height_mm": 1000, "sill_mm": 2300}}),
            )["dormer_id"]
                .clone();
            let (_, text) = t.export(json!({}));
            let e = entities(&text);
            let top = span(&heights(&e, entity_of(&e, &walls[0])))[1];
            assert!(top > before + 300.0, "{kind} {roof_mm} : {top}");
            let whole = entity_of(&e, id.as_str().unwrap());
            for part in parts_of(&e, whole) {
                let (class, a) = &e[&part];
                let shape = reference(args(a)[6]);
                let kinds: Vec<&str> = numbers(args(&e[&shape].1)[2])
                    .iter()
                    .map(|r| args(&e[r].1)[2])
                    .collect();
                if class == "IFCSLAB" {
                    assert_eq!(kinds, ["'Brep'"], "{kind} {roof_mm}");
                }
            }
            t.ok("dormer.delete", json!({"dormer_id": id}));
        }
    }
}

/// Solides `IfcFacetedBrep` du produit `id`.
fn breps(e: &HashMap<u32, (String, String)>, id: u32) -> Vec<Vec<Vec<[f64; 3]>>> {
    let of = |n: u32| args(&e[&n].1);
    let shape = args(&e[&reference(of(id)[6])].1)[2];
    let items = numbers(shape).into_iter().flat_map(|r| numbers(of(r)[3]));
    let items = items.filter(|n| e[n].0 == "IFCFACETEDBREP");
    items.map(|n| brep(e, n)).collect()
}

/// Faces du solide `n`, sommets dans le repère du niveau.
fn brep(e: &HashMap<u32, (String, String)>, n: u32) -> Vec<Vec<[f64; 3]>> {
    let of = |n: u32| args(&e[&n].1);
    let point = |n: u32| <[f64; 3]>::try_from(coordinates(of(n)[0])).unwrap();
    let face = |f: u32| {
        let ring = reference(of(reference(of(f)[0]))[0]);
        numbers(of(ring)[0]).into_iter().map(point).collect()
    };
    let shell = reference(of(n)[0]);
    numbers(of(shell)[0]).into_iter().map(face).collect()
}

/// Tranches `[bas, haut]` d'un solide à l'aplomb de `q`.
fn column(solid: &[Vec<[f64; 3]>], q: [f64; 2]) -> Vec<[f64; 2]> {
    let mut z = Vec::new();
    for f in solid {
        for k in 1..f.len() - 1 {
            let [a, b, c] = [f[0], f[k], f[k + 1]];
            let cross = |a: [f64; 3], b: [f64; 3]| {
                (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])
            };
            let (u, v, w) = (cross(b, c), cross(c, a), cross(a, b));
            let s = u + v + w;
            if s.abs() > 1e-6 && [u, v, w].iter().all(|x| x * s > 0.0) {
                z.push((u * a[2] + v * b[2] + w * c[2]) / s);
            }
        }
    }
    z.sort_by(f64::total_cmp);
    z.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
}

/// Chaque arête d'un solide est partagée par deux faces, prise dans les deux sens ; chaque face est
/// plane.
fn sound(solid: &[Vec<[f64; 3]>], of: &str) {
    let key = |q: &[f64; 3]| q.map(|v| (v * 1e3).round() as i64);
    let mut edges: HashMap<[[i64; 3]; 2], i32> = HashMap::new();
    for f in solid {
        for k in 0..f.len() {
            let (a, b) = (key(&f[k]), key(&f[(k + 1) % f.len()]));
            *edges.entry([a, b]).or_default() += 1;
            *edges.entry([b, a]).or_default() -= 1;
        }
        let mut n = [0.0; 3];
        for k in 0..f.len() {
            let (p, q) = (f[k], f[(k + 1) % f.len()]);
            for (i, v) in n.iter_mut().enumerate() {
                let (j, l) = ((i + 1) % 3, (i + 2) % 3);
                *v += (p[j] - q[j]) * (p[l] + q[l]);
            }
        }
        let l = n.iter().map(|x| x * x).sum::<f64>().sqrt();
        for q in f {
            let off: f64 = (0..3).map(|i| (q[i] - f[0][i]) * n[i] / l).sum();
            assert!(off.abs() < 0.03, "{of} : face non plane de {off} mm");
        }
    }
    assert!(edges.values().all(|n| *n == 0), "{of} : solide ouvert");
}

/// #805 : sous une lucarne pendante, un mur attaché à la toiture touche le pan sans le recouvrir, sans
/// vide ni double matière entre ses parties.
#[test]
fn s12_20_mur_attache_sous_une_lucarne_pendante() {
    for (wall_mm, height) in [(200, 2500), (450, 2500), (300, 1500), (200, 6000)] {
        under_hanging(wall_mm, height);
    }
}

fn under_hanging(wall_mm: i64, height: i64) {
    let mut t = T::new();
    let (roof, walls) = gabled(&mut t);
    t.ok(
        "wall.update",
        json!({"wall_id": walls[0], "thickness": wall_mm, "height": height}),
    );
    t.ok(
        "wall.attach_to_roof",
        json!({"wall_ids": [walls[0]], "roof_id": roof}),
    );
    for thickness in [None, Some(20), Some(140), Some(300)] {
        for kind in ["gable", "shed", "reverse", "hip", "trapezoid", "arched"] {
            let of = format!("{wall_mm} {height} {kind} {thickness:?}");
            let mut input = json!({"roof_id": roof, "plane_id": 0, "kind": kind, "placement": "hanging", "position": [4000, 0], "width_mm": 1600, "height_mm": 1500,
                   "bay": {"kind": "window", "width_mm": 900, "height_mm": 1000, "sill_mm": 2300}});
            if let Some(mm) = thickness {
                input["roof_thickness_mm"] = json!(mm);
            }
            let id = t.ok("dormer.create", input)["dormer_id"].clone();
            let (_, text) = t.export(json!({}));
            let e = entities(&text);
            let p = &t.ws.docs[&t.doc].project;
            let g = &plancraft_geom::roof::level_roofs(p, &p.levels[0])[0];
            let wall = breps(&e, entity_of(&e, &walls[0]));
            wall.iter().for_each(|s| sound(s, &of));
            let (guid, d) = (ifc_guid(&roof), &g.dormers[0]);
            let whole = *e
                .iter()
                .find(|(_, (c, a))| c == "IFCROOF" && first_arg(a) == guid)
                .unwrap()
                .0;
            let slabs = parts_of(&e, whole);
            let slabs = slabs.iter().filter(|n| e[n].0 == "IFCSLAB");
            let pans: Vec<_> = slabs.flat_map(|n| breps(&e, *n)).collect();
            assert!(!pans.is_empty());
            let within = |r: &Vec<[f64; 2]>, q: [f64; 2]| {
                let s = (0..r.len()).map(|k| {
                    let (a, b) = (r[k], r[(k + 1) % r.len()]);
                    (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])
                });
                let s: Vec<f64> = s.collect();
                s.iter().all(|x| *x > 0.0) || s.iter().all(|x| *x < 0.0)
            };
            let (mut shared, mut doubled, mut holes) = (0.0, 0.0, 0.0);
            let common = |a: &[f64; 2], b: &[f64; 2]| (a[1].min(b[1]) - a[0].max(b[0])).max(0.0);
            for i in 0..200 {
                for j in 0..20 {
                    let q = [
                        3000.0 + 10.0 * f64::from(i) + 3.7,
                        10.0 * f64::from(j) + 3.3 - 100.0,
                    ];
                    let mut own: Vec<[f64; 2]> = wall.iter().flat_map(|s| column(s, q)).collect();
                    own.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    for x in own.windows(2) {
                        doubled += common(&x[0], &x[1]) * 1e-4;
                        let gap = x[1][0] - x[0][1];
                        // La baie n'est pas un vide entre les parties du mur.
                        if gap > 0.0 && gap < 300.0 {
                            holes += gap * 1e-4;
                        }
                    }
                    if d.openings().any(|r| within(r, q)) {
                        continue;
                    }
                    for x in pans.iter().flat_map(|s| column(s, q)) {
                        shared += own.iter().map(|o| common(o, &x)).sum::<f64>() * 1e-4;
                    }
                }
            }
            assert!(
                shared < 1.0 && doubled < 0.1 && holes < 1.0,
                "{of} : {shared} {doubled} {holes} litres"
            );
            t.ok("dormer.delete", json!({"dormer_id": id}));
        }
    }
}

/// Deux annexes voisines : leur mur commun monte jusqu'au toit le plus haut, parfois avec une marche
/// verticale en plein mur ; ses solides restent fermés, qu'il suive un toit ou non.
#[test]
fn s12_20_mur_entre_deux_annexes() {
    let mut steps = 0;
    for (deep, fall, attached, category) in [
        (13_900, "outward", None, "wall"),
        (13_900, "outward", Some(1), "wall"),
        (13_900, "inward", None, "wall"),
        (13_900, "inward", Some(0), "wall"),
        (13_900, "inward", Some(1), "wall"),
        (12_000, "outward", None, "wall"),
        (12_000, "outward", Some(0), "wall"),
        (12_000, "outward", Some(1), "wall"),
        (12_000, "inward", None, "wall"),
        (12_000, "inward", Some(0), "wall"),
        (13_900, "inward", Some(0), "partition"),
        (13_900, "outward", Some(1), "partition"),
    ] {
        let of = format!("annexes {deep} {fall} {attached:?} {category}");
        let mut t = T::new();
        let l0 = t.level(0);
        let mut draw = |points: Value, closed: bool, category: &str| {
            let mut input =
                json!({"level_id": l0, "points": points, "closed": closed, "height": 2500});
            if category == "wall" {
                input["thickness"] = json!(200);
            }
            t.ok(&format!("{category}.create"), input)["wall_ids"].clone()
        };
        draw(
            json!([[100, 100], [9900, 100], [9900, 7900], [100, 7900]]),
            true,
            "wall",
        );
        draw(
            json!([[9900, 1100], [13_900, 1100], [13_900, 4000]]),
            false,
            "wall",
        );
        let shared = draw(json!([[9900, 4000], [13_900, 4000]]), false, category)[0].clone();
        draw(
            json!([[deep, 4000], [deep, 6900], [9900, 6900]]),
            false,
            "wall",
        );
        let rooms = [2500.0, 5500.0].map(|y| {
            let level = &t.ws.docs[&t.doc].project.levels[0];
            let mut rooms = level.rooms.iter();
            let r = rooms.find(|r| plancraft_geom::ceiling::contains(&r.polygon, [11_000.0, y]));
            r.expect("pièce").id
        });
        let mut roofs = Vec::new();
        for (room, pitch, fall) in [(rooms[0], 10, "outward"), (rooms[1], 20, fall)] {
            let input = json!({"level_id": l0, "shape": "shed", "pitch_deg": pitch, "fall": fall, "eave_overhang": 0, "verge_overhang": 0, "room_ids": [room]});
            roofs.push(t.ok("roof.generate", input)["roof_id"].clone());
        }
        let roof_ids = roofs.clone();
        if let Some(k) = attached {
            t.ok(
                "wall.attach_to_roof",
                json!({"wall_ids": [shared], "roof_id": roofs[k]}),
            );
        }
        let (_, text) = t.export(json!({}));
        unique_ids(&text, &of);
        let e = entities(&text);
        let solids = breps(&e, entity_of(&e, shared.as_str().unwrap()));
        assert!(!solids.is_empty(), "{of}");
        let lines = t.ok("takeoff.compute", json!({}))["lines"].clone();
        let mut lines = lines.as_array().unwrap().iter();
        let own = lines.find(|l| {
            ["wall_layer", "partition"].contains(&l["category"].as_str().unwrap())
                && l["object_ids"].as_array().unwrap().contains(&shared)
        });
        let face = own.expect("métré du mur")["quantity"].as_f64().unwrap();
        let p = &t.ws.docs[&t.doc].project;
        let roofs = plancraft_geom::roof::level_roofs(p, &p.levels[0]);
        let pieces = roofs.iter().flat_map(|g| {
            let flanks = g.flanks.iter().map(|x| &x.piece);
            g.gables.iter().chain(flanks)
        });
        // Hauteur du mur, face par face : le toit suivi au-dessus de sa moitié, sinon le plus haut.
        if let Some(k) = attached {
            let id = roof_ids[k].as_str().unwrap();
            let followed = roofs.iter().find(|g| g.roof_id.to_string() == id).unwrap();
            let w = p.levels[0]
                .walls
                .iter()
                .find(|w| w.id.to_string() == shared.as_str().unwrap());
            let own = p.levels[0].elevation + w.unwrap().height;
            let gables = || roofs.iter().flat_map(|g| &g.gables);
            let gables = || gables().filter(|x| x.wall_id == w.unwrap().id);
            let (x0, thick) = (w.unwrap().start[0], w.unwrap().thickness);
            let (mut volume, mut seen, mut most, mut wrong) = (0.0, 0.0, 0.0, 0);
            for i in 0..380 {
                let x = 10_005.0 + 10.0 * f64::from(i);
                let line =
                    plancraft_geom::wall_roof::top_at(&p.levels[0], w.unwrap(), followed, x - x0);
                let gable = gables().filter_map(|g| g.heights_at(x - x0));
                seen += line * 10.0;
                most += gable.map(|h| h[1]).fold(line, f64::max) * 0.01;
                for j in 0..20 {
                    let q = [
                        x + 0.3,
                        4000.0 + thick * ((f64::from(j) + 0.57) / 20.0 - 0.5),
                    ];
                    let top = solids.iter().flat_map(|s| column(s, q)).map(|c| c[1]);
                    let top = top.fold(0.0, f64::max) + p.levels[0].elevation;
                    let want = followed.underside_at(q).unwrap_or_else(|| {
                        let g = gables().filter_map(|g| g.heights_at(q[0] - x0));
                        g.map(|h| h[1]).fold(own.max(line), f64::max)
                    });
                    // Au pied d'une marche, l'échantillon peut tomber d'un côté ou de l'autre.
                    if (top - want).abs() > 30.0 {
                        wrong += 1;
                    }
                    volume += solids
                        .iter()
                        .flat_map(|s| column(s, q))
                        .map(|c| c[1] - c[0])
                        .sum::<f64>()
                        * thick
                        / 20.0
                        * 1e-8;
                }
            }
            assert!(wrong <= 40, "{of} : {wrong} points à la mauvaise hauteur");
            // Métré ramené à la longueur essayée ; le mur est entre lui et le plus haut des toits.
            let outline = plancraft_geom::wall_roof::outline(&p.levels[0], w.unwrap(), followed);
            let part = seen / plancraft_geom::wall_roof::area(&outline);
            let counted = face * thick * 1e-3 * part;
            assert!(volume > 0.99 * counted, "{of} : {volume} m³ pour {counted}");
            assert!(
                volume < 1.01 * most * thick * 1e-6,
                "{of} : {volume} m³ pour au plus {most}"
            );
        }
        for x in pieces {
            let ring = &x.outline;
            let mut ts: Vec<f64> = ring.iter().map(|q| q[0]).collect();
            ts.sort_by(f64::total_cmp);
            let (lo, hi) = (ts[0], ts[ts.len() - 1]);
            steps += (0..ring.len())
                .filter(|k| {
                    let (p, q) = (ring[*k], ring[(k + 1) % ring.len()]);
                    (p[0] - q[0]).abs() < 1e-6 && p[0] > lo + 1.0 && p[0] < hi - 1.0
                })
                .count();
        }
    }
    assert!(steps > 0, "aucune marche essayée");
}

/// Maison tournée : le mur commun attaché à un des deux toits d'annexe ne dépasse jamais le plus haut
/// des deux.
#[test]
fn s12_20_mur_commun_d_une_maison_tournee() {
    for (deg, deep, falls, attached) in [
        (12, 12_000.0, ["outward", "outward"], 1),
        (12, 12_000.0, ["inward", "outward"], 1),
        (30, 12_000.0, ["inward", "outward"], 1),
        (30, 13_900.0, ["inward", "outward"], 0),
        (42, 12_000.0, ["inward", "outward"], 1),
    ] {
        let of = format!("{deg}° {deep} {falls:?} {attached}");
        let mut t = T::new();
        let l0 = t.level(0);
        let (sin, cos) = f64::from(deg).to_radians().sin_cos();
        let turn = |x: f64, y: f64| [x * cos - y * sin, x * sin + y * cos];
        let mut draw = |points: &[[f64; 2]], closed: bool| {
            let points: Vec<_> = points.iter().map(|q| turn(q[0], q[1])).collect();
            let input = json!({"level_id": l0, "points": points, "closed": closed, "thickness": 200, "height": 2500});
            t.ok("wall.create", input)["wall_ids"].clone()
        };
        draw(
            &[
                [100.0, 100.0],
                [9900.0, 100.0],
                [9900.0, 7900.0],
                [100.0, 7900.0],
            ],
            true,
        );
        draw(
            &[[9900.0, 1100.0], [13_900.0, 1100.0], [13_900.0, 4000.0]],
            false,
        );
        let shared = draw(&[[9900.0, 4000.0], [13_900.0, 4000.0]], false)[0].clone();
        draw(&[[deep, 4000.0], [deep, 6900.0], [9900.0, 6900.0]], false);
        let mut roofs = Vec::new();
        for (y, pitch, fall) in [(2500.0, 10, falls[0]), (5500.0, 20, falls[1])] {
            let level = &t.ws.docs[&t.doc].project.levels[0];
            let mut rooms = level.rooms.iter();
            let at = turn(11_000.0, y);
            let r = rooms.find(|r| plancraft_geom::ceiling::contains(&r.polygon, at));
            let room = r.expect("pièce").id;
            let input = json!({"level_id": l0, "shape": "shed", "pitch_deg": pitch, "fall": fall, "eave_overhang": 0, "verge_overhang": 0, "room_ids": [room]});
            roofs.push(t.ok("roof.generate", input)["roof_id"].clone());
        }
        t.ok(
            "wall.attach_to_roof",
            json!({"wall_ids": [shared], "roof_id": roofs[attached]}),
        );
        let (_, text) = t.export(json!({}));
        unique_ids(&text, &of);
        let e = entities(&text);
        let level = &t.ws.docs[&t.doc].project.levels[0];
        let roofs = plancraft_geom::roof::level_roofs(&t.ws.docs[&t.doc].project, level);
        let mut over = 0.0f64;
        for q in points(&e, entity_of(&e, shared.as_str().unwrap())) {
            // Plus haut des deux toits en face du point, de part et d'autre du mur.
            let x = q[0] * cos + q[1] * sin;
            let beside = |y: f64| {
                let around = [-3.0, 3.0].map(|dx| turn((x + dx).clamp(10_001.0, 13_999.0), y));
                let z = around
                    .iter()
                    .flat_map(|q| roofs.iter().filter_map(|g| g.underside_at(*q)));
                z.fold(level.elevation + 2500.0, f64::max)
            };
            let top = beside(3990.0).max(beside(4010.0));
            over = over.max(q[2] - top);
        }
        assert!(over < 10.0, "{of} : dépasse de {over} mm");
    }
}

/// S12.20 REQ-14 : toutes les formes et poses de lucarnes, toutes les fenêtres de toit et un refend
/// sous le toit, pour le lecteur libre de la CI.
#[test]
fn s12_20_projet_de_toitures() {
    let mut t = T::new();
    let (roof, walls) = gabled_of(&mut t, 40_000);
    let l0 = t.level(0);
    t.ok(
        "door.place",
        json!({"wall_id": walls[1], "offset": 1000, "width": 900, "height": 2150, "kind": "swing"}),
    );
    t.ok(
        "window.place",
        json!({"wall_id": walls[2], "offset": 1000, "width": 1200, "height": 1250, "sill": 900, "kind": "double"}),
    );
    let wall = t.ok(
        "wall.create",
        json!({"level_id": l0, "points": [[20000, 100], [20000, 5900]], "thickness": 200, "height": 4000}),
    )["wall_ids"][0]
        .clone();
    t.ok(
        "wall.attach_to_roof",
        json!({"wall_ids": [wall], "roof_id": roof}),
    );
    let mut x = 1500;
    for kind in [
        "gable",
        "shed",
        "reverse",
        "hip",
        "half_hip",
        "trapezoid",
        "pediment",
        "arched",
        "oculus",
        "vent",
    ] {
        t.ok(
            "dormer.create",
            json!({"roof_id": roof, "plane_id": 0, "kind": kind, "position": [x, 800], "width_mm": 1000, "height_mm": 900}),
        );
        x += 2500;
    }
    for (x, more) in [
        (28_000, json!({"placement": "wall"})),
        (
            31_000,
            json!({"placement": "hanging", "bay": {"kind": "window", "width_mm": 900, "height_mm": 1400, "sill_mm": 2300}}),
        ),
        (
            35_000,
            json!({"placement": "recessed", "depth_mm": 1500, "floor_mm": 2500, "guard_height_mm": 1000, "bay": {"kind": "door", "width_mm": 900, "height_mm": 1500}}),
        ),
    ] {
        let mut input = json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [x, 600], "width_mm": 1600, "height_mm": 1500});
        input
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        t.ok("dormer.create", input);
    }
    let mut x = 3000;
    for more in [
        json!({"operation": "fixed"}),
        json!({"operation": "pivot", "open_deg": 20}),
        json!({"operation": "top_hung", "columns": 2, "rows": 2}),
        json!({"operation": "glazed_roof", "columns": 3, "width_mm": 2400}),
        json!({"operation": "balcony", "height_mm": 2400}),
    ] {
        let mut input = json!({"roof_id": roof, "plane_id": 2, "position": [x, 4500], "width_mm": 780, "height_mm": 980});
        input
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        t.ok("roof_window.place", input);
        x += 5000;
    }
    // Parois épaisses (#761), sur le pan et contre un mur attaché à la toiture.
    let thick =
        json!({"cheek_thickness_mm": 120, "front_thickness_mm": 150, "roof_thickness_mm": 140});
    for (plane, at, more) in [
        (0, [38_000, 800], json!({"width_mm": 1200})),
        (
            2,
            [33_000, 6000],
            json!({"width_mm": 1600, "placement": "hanging", "bay": {"kind": "window", "width_mm": 900, "height_mm": 1300, "sill_mm": 2300}}),
        ),
    ] {
        let mut input = json!({"roof_id": roof, "plane_id": plane, "kind": "gable", "position": at, "height_mm": 1500});
        for x in [&thick, &more] {
            input
                .as_object_mut()
                .unwrap()
                .extend(x.as_object().unwrap().clone());
        }
        t.ok("dormer.create", input);
    }
    t.ok(
        "wall.attach_to_roof",
        json!({"wall_ids": [walls[2]], "roof_id": roof}),
    );
    // À côté, un corps haut entre deux ailes et une façade brisée : marches entre pans.
    stepped(&mut t, -20_000);
    broken(&mut t, -40_000);
    let (out, text) = t.export(json!({}));
    assert_eq!(out["counts"]["roof"], 14 + 2 + 2);
    assert_eq!(out["counts"]["window"], 2 + 8 + 1);
    unique_ids(&text, "toitures");
    std::fs::write(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("plancraft-toitures.ifc"),
        &text,
    )
    .unwrap();
}
