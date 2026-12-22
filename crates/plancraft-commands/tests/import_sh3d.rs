//! S12.6 : import des projets `.sh3d` (fichiers d'essai écrits par l'équipe,
//! `tests/corpus/tools/make_sh3d.py`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_model::{OpeningKind, Project, RoomState};
use serde_json::{json, Value};

const MAISON: &[u8] = include_bytes!("../../../tests/corpus/sh3d/maison-deux-niveaux.sh3d");
const STUDIO: &[u8] = include_bytes!("../../../tests/corpus/sh3d/studio-sans-niveau.sh3d");
const ATELIER: &[u8] = include_bytes!("../../../tests/corpus/sh3d/atelier-mur-courbe.sh3d");

struct TestEnv {
    counter: AtomicU64,
    files: Mutex<HashMap<String, Vec<u8>>>,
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
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: path.to_owned(),
                detail: String::new(),
            })
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
}

impl T {
    fn new() -> Self {
        let files = HashMap::from([
            ("/maison.sh3d".to_owned(), MAISON.to_vec()),
            ("/studio.sh3d".to_owned(), STUDIO.to_vec()),
            ("/atelier.sh3d".to_owned(), ATELIER.to_vec()),
            (
                "/casse.sh3d".to_owned(),
                MAISON[..MAISON.len() / 2].to_vec(),
            ),
            ("/texte.sh3d".to_owned(), b"pas une archive".to_vec()),
        ]);
        Self {
            reg: registry(),
            ws: Workspace::new(Arc::new(TestEnv {
                counter: AtomicU64::new(1),
                files: Mutex::new(files),
            })),
        }
    }

    fn run(&mut self, input: Value) -> Result<Value, CommandError> {
        self.reg
            .execute("import.sh3d", input, &mut self.ws)
            .map(|o| o.output)
    }

    fn import(&mut self, input: Value) -> (Value, Project) {
        let out = self.run(input).unwrap_or_else(|e| panic!("{e:?}"));
        let doc = out["doc"].as_str().unwrap();
        let p = self.ws.docs[doc].project.clone();
        (out, p)
    }
}

#[test]
fn req01_a_req08_maison_deux_niveaux() {
    let mut t = T::new();
    let (out, p) = t.import(json!({"path": "/maison.sh3d"}));
    let r = &out["report"];
    // REQ-02 : deux niveaux, altitude et hauteur (cm → mm).
    assert_eq!(p.levels.len(), 2);
    assert_eq!(p.levels[0].name, "Rez-de-chaussée");
    assert_eq!(p.levels[1].elevation, 2620.0);
    assert_eq!(p.levels[1].storey_height, 2400.0);
    assert_eq!(p.levels[0].floor_thickness, 120.0);
    // REQ-03, REQ-07 : 12 murs de 20 cm, hauteur par défaut du fichier.
    let walls: Vec<_> = p.levels.iter().flat_map(|l| &l.walls).collect();
    assert_eq!(walls.len(), 12);
    assert_eq!(r["walls"], 12);
    assert!(walls
        .iter()
        .all(|w| w.thickness == 200.0 && w.height == 2500.0));
    // Axe Y inversé : le mur du bas du dessin (y = 800 cm) est à y = −8000 mm.
    assert!(p.levels[0]
        .walls
        .iter()
        .any(|w| w.start == [10_000.0, -8_000.0] && w.end == [0.0, -8_000.0]));
    // REQ-04 : 5 pièces fermées, nommées comme dans le fichier.
    let rooms: Vec<_> = p.levels.iter().flat_map(|l| &l.rooms).collect();
    assert_eq!(r["rooms"], 5, "{out}");
    let mut names: Vec<&str> = rooms.iter().map(|r| r.name.as_str()).collect();
    names.sort();
    assert_eq!(
        names,
        ["Chambre", "Combles", "Cuisine", "Salle d'eau", "Salon"]
    );
    assert!(rooms.iter().all(|r| r.state == RoomState::Closed));
    // REQ-05 : 6 portes et 4 fenêtres dans leurs murs, allège et hauteur.
    let openings: Vec<_> = walls.iter().flat_map(|w| &w.openings).collect();
    assert_eq!(r["openings"], 10);
    let doors = openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Swing)
        .count();
    let windows: Vec<_> = openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Single)
        .collect();
    assert_eq!((doors, windows.len()), (6, 4));
    assert!(windows
        .iter()
        .any(|o| o.sill == 1000.0 && o.height == 1250.0 && o.width == 1200.0));
    // Porte d'entrée : centrée à 2,5 m du départ du mur (de x = 10 m vers x = 0).
    let front = p.levels[0]
        .walls
        .iter()
        .find(|w| w.start == [10_000.0, -8_000.0])
        .unwrap();
    assert_eq!(front.openings.len(), 1);
    assert!((front.openings[0].offset - (7_500.0 - 450.0)).abs() < 1e-6);
    // REQ-06 : lit 160 × 200 → lit de la bibliothèque ; objet inconnu → boîte.
    let bed = p.levels[1].objects.first().unwrap();
    assert!(bed.item_id.starts_with("bed-"), "{}", bed.item_id);
    assert_eq!(bed.point, [2_500.0, -5_000.0]);
    assert_eq!(
        r["furniture"],
        json!({"matched": 2, "boxed": 1, "skipped": 0})
    );
    let boxed = p.levels[0]
        .objects
        .iter()
        .find(|o| o.item_id.starts_with("imported-"))
        .unwrap();
    assert_eq!(boxed.size, [400.0, 400.0, 1_200.0]);
    assert_eq!(p.imported_items.len(), 1);
    // REQ-08 : éléments ignorés comptés.
    assert_eq!(r["ignored"], json!({"label": 1}));
}

#[test]
fn req06_meubles_boites_ou_ignores() {
    let mut t = T::new();
    let (out, p) = t.import(json!({"path": "/maison.sh3d", "furniture": "box"}));
    assert_eq!(
        out["report"]["furniture"],
        json!({"matched": 0, "boxed": 3, "skipped": 0})
    );
    assert_eq!(p.imported_items.len(), 1);
    let (out, p) = t.import(json!({"path": "/maison.sh3d", "furniture": "skip"}));
    assert_eq!(
        out["report"]["furniture"],
        json!({"matched": 0, "boxed": 0, "skipped": 3})
    );
    assert!(p.levels.iter().all(|l| l.objects.is_empty()));
    assert!(p.imported_items.is_empty());
}

#[test]
fn fichier_sans_niveau_et_groupes() {
    let mut t = T::new();
    let (out, p) = t.import(json!({"path": "/studio.sh3d", "name": "Studio"}));
    assert_eq!(p.name, "Studio");
    assert_eq!(p.levels.len(), 1);
    assert_eq!(p.levels[0].storey_height, 2600.0);
    assert!(p.levels[0]
        .walls
        .iter()
        .all(|w| w.height == 2600.0 && w.thickness == 250.0));
    assert_eq!(p.levels[0].rooms[0].name, "Studio");
    // Groupe : ses meubles posés un à un (table, chaise) et le lit.
    assert_eq!(
        out["report"]["furniture"],
        json!({"matched": 3, "boxed": 0, "skipped": 0})
    );
}

#[test]
fn murs_courbes_en_pente_et_elements_ignores() {
    let mut t = T::new();
    let (out, p) = t.import(json!({"path": "/atelier.sh3d"}));
    let r = &out["report"];
    assert_eq!(r["walls"], 4);
    assert!(p.levels[0].walls.iter().any(|w| w.height == 4000.0));
    assert_eq!(r["openings"], 1);
    assert_eq!(
        r["ignored"],
        json!({"dimensionLine": 1, "doorOrWindow": 1, "label": 1, "wall": 1})
    );
}

#[test]
fn req09_fichier_invalide() {
    let mut t = T::new();
    for path in ["/casse.sh3d", "/texte.sh3d"] {
        let e = t.run(json!({"path": path})).unwrap_err();
        assert_eq!(e.code, "invalid_sh3d", "{path}");
    }
    let e = t.run(json!({"path": "/absent.sh3d"})).unwrap_err();
    assert_eq!(e.code, "file_not_found");
    assert!(t.ws.docs.is_empty());
}
