//! Tests de la story S05.8 : surface pondérée et tantièmes (tableau « Vérification », REQ-01 à
//! REQ-07).
//!
//! Projet en France, murs de 200 mm ; les cotes des pièces sont au nu intérieur, chaque pièce est
//! entourée de ses propres murs.

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

#[derive(Default)]
struct TestEnv {
    counter: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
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
        if path.starts_with("/missing/") {
            return Err(IoError {
                code: "io_error",
                path: path.to_owned(),
                detail: "dossier introuvable".into(),
            });
        }
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

const M2: f64 = 1_000_000.0;

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
    l0: String,
    /// Abscisse libre pour la pièce suivante.
    next_x: f64,
}

impl T {
    fn new() -> Self {
        let env = Arc::new(TestEnv::default());
        let reg = registry();
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Immeuble", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            env,
            doc,
            l0,
            next_x: 0.0,
        }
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

    /// Pièce de `w` × `h` au nu intérieur, avec l'usage `usage`, posée à droite des précédentes.
    fn room(&mut self, w: f64, h: f64, usage: &str) -> String {
        let x = self.next_x;
        self.next_x += w + 1000.0;
        let (a, b, c, d) = (x - 100.0, -100.0, x + w + 100.0, h + 100.0);
        let level = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": level, "points": [[a, b], [c, b], [c, d], [a, d]], "closed": true, "thickness": 200}),
        );
        let rooms = self.run("room.list", json!({"level_id": level}))["rooms"].clone();
        let id = rooms
            .as_array()
            .unwrap()
            .iter()
            .find(|r| {
                let ring = r["polygon"][0].as_array().unwrap();
                let xs: Vec<f64> = ring.iter().map(|p| p[0].as_f64().unwrap()).collect();
                let cx = x + w / 2.0;
                xs.iter().cloned().fold(f64::MAX, f64::min) < cx
                    && cx < xs.iter().cloned().fold(f64::MIN, f64::max)
            })
            .expect("pièce")["room_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.run("room.update", json!({"room_id": id, "usage": usage}));
        id
    }

    fn lot(&mut self, number: &str, rooms: &[&str]) -> String {
        let id = self.run(
            "lot.create",
            json!({"number": number, "name": format!("Lot {number}"), "kind": "dwelling"}),
        )["lot_id"]
            .as_str()
            .unwrap()
            .to_owned();
        if !rooms.is_empty() {
            self.run("lot.assign_rooms", json!({"lot_id": id, "room_ids": rooms}));
        }
        id
    }

    fn shares(&mut self, base: u64) -> Value {
        self.run("shares.compute", json!({"base": base}))
    }

    fn file(&self, path: &str) -> Vec<u8> {
        self.env.files.lock().unwrap()[path].clone()
    }
}

fn lot<'a>(out: &'a Value, id: &str) -> &'a Value {
    out["lots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["lot_id"] == id)
        .expect("lot")
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0
}

fn entry(zip_bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn req01_coefficient_par_type_modifiable() {
    let mut t = T::new();
    // Valeur indicative fournie, avant toute saisie.
    let w = t.run("weighting.set", json!({}))["weighting"].clone();
    assert_eq!(w["room_types"]["cellar"], 0.5);
    let w = t.run("weighting.set", json!({"room_types": {"cellar": 0.4}}))["weighting"].clone();
    assert_eq!(w["room_types"]["cellar"], 0.4);
    let stored = &t.ws.docs[&t.doc].project.weighting;
    assert_eq!(stored.room_types[&plancraft_model::RoomUsage::Cellar], 0.4);
    // Annulation : retour à la valeur fournie ; rétablissement : 0,4.
    t.run("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.weighting.room_types.is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(
        t.ws.docs[&t.doc].project.weighting.room_types[&plancraft_model::RoomUsage::Cellar],
        0.4
    );
    // null : revient à la valeur fournie.
    let w = t.run("weighting.set", json!({"room_types": {"cellar": null}}))["weighting"].clone();
    assert_eq!(w["room_types"]["cellar"], 0.5);
    // Coefficients invalides.
    for bad in [json!(-0.1), json!(101.0)] {
        let e = t
            .exec("weighting.set", json!({"room_types": {"garage": bad}}))
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_coefficient", "/room_types/garage")
        );
    }
    let e = t
        .exec(
            "weighting.set",
            json!({"lots": {"01900000-0000-7000-8000-0000000000ff": 1.1}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lot_not_found");
}

#[test]
fn req02_surface_ponderee_du_lot() {
    let mut t = T::new();
    let sejour = t.room(5000.0, 8000.0, "living");
    let cave = t.room(2500.0, 4000.0, "cellar");
    let l = t.lot("1", &[&sejour, &cave]);
    let out = t.shares(1000);
    let lt = lot(&out, &l);
    assert!(close(lt["floor_mm2"].as_f64().unwrap(), 50.0 * M2));
    assert!(close(lt["weighted_mm2"].as_f64().unwrap(), 45.0 * M2));
    assert_eq!(lt["coefficient"], 1.0);
    let rooms = lt["rooms"].as_array().unwrap();
    let c = rooms.iter().find(|r| r["room_id"] == cave).unwrap();
    assert_eq!(c["coefficient"], 0.5);
    assert!(close(c["weighted_mm2"].as_f64().unwrap(), 5.0 * M2));
    assert_eq!(lt["shares"], 1000);
}

#[test]
fn req03_coefficient_de_situation() {
    let mut t = T::new();
    let sejour = t.room(5000.0, 8000.0, "living");
    let cave = t.room(2500.0, 4000.0, "cellar");
    let l = t.lot("1", &[&sejour, &cave]);
    t.run("weighting.set", json!({"lots": {l.clone(): 1.05}}));
    let out = t.shares(1000);
    let lt = lot(&out, &l);
    assert_eq!(lt["coefficient"], 1.05);
    assert!(close(lt["rooms_weighted_mm2"].as_f64().unwrap(), 45.0 * M2));
    assert!(close(lt["weighted_mm2"].as_f64().unwrap(), 47.25 * M2));
}

/// Trois lots de 45, 30 et 25 m² pondérés.
fn trois_lots(t: &mut T) -> [String; 3] {
    let a = t.room(5000.0, 9000.0, "living");
    let b = t.room(5000.0, 6000.0, "bedroom");
    let c = t.room(5000.0, 5000.0, "office");
    [t.lot("1", &[&a]), t.lot("2", &[&b]), t.lot("3", &[&c])]
}

#[test]
fn req04_repartition_au_prorata() {
    let mut t = T::new();
    let ids = trois_lots(&mut t);
    let out = t.shares(1000);
    assert_eq!(out["base"], 1000);
    let got: Vec<u64> = ids
        .iter()
        .map(|id| lot(&out, id)["shares"].as_u64().unwrap())
        .collect();
    assert_eq!(got, [450, 300, 250]);
    let out = t.shares(10000);
    let got: Vec<u64> = ids
        .iter()
        .map(|id| lot(&out, id)["shares"].as_u64().unwrap())
        .collect();
    assert_eq!(got, [4500, 3000, 2500]);
}

#[test]
fn req05_somme_exacte_plus_forts_restes() {
    let mut t = T::new();
    let a = t.room(4000.0, 5000.0, "living");
    let b = t.room(4000.0, 5000.0, "living");
    let c = t.room(4000.0, 5000.0, "living");
    let ids = [t.lot("1", &[&a]), t.lot("2", &[&b]), t.lot("3", &[&c])];
    let out = t.shares(1000);
    let mut got: Vec<(String, u64)> = ids
        .iter()
        .map(|id| (id.clone(), lot(&out, id)["shares"].as_u64().unwrap()))
        .collect();
    assert_eq!(got.iter().map(|g| g.1).sum::<u64>(), 1000);
    // Départage stable : la part en plus va au plus petit identifiant.
    got.sort();
    assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), [334, 333, 333]);
    // Somme exacte sur d'autres bases.
    for base in [100, 997, 10000] {
        let out = t.shares(base);
        let sum: u64 = out["lots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["shares"].as_u64().unwrap())
            .sum();
        assert_eq!(sum, base);
    }
    let e = t.exec("shares.compute", json!({"base": 0})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req06_export_tableau_par_lot() {
    let mut t = T::new();
    trois_lots(&mut t);
    let out = t.run(
        "shares.export",
        json!({"path": "/tantiemes.xlsx", "format": "xlsx", "base": 1000}),
    );
    assert_eq!(out["path"], "/tantiemes.xlsx");
    assert_eq!(out["rows"], 3);
    let sheet = entry(&t.file("/tantiemes.xlsx"), "xl/worksheets/sheet1.xml");
    for v in ["450", "300", "250", "1000", "SUM(", "ROUND("] {
        assert!(sheet.contains(v), "{v} absent de la feuille");
    }
    let wb = entry(&t.file("/tantiemes.xlsx"), "xl/workbook.xml");
    assert!(wb.contains("Tantièmes"), "{wb}");
    // CSV : en-tête, une ligne par lot.
    t.run(
        "shares.export",
        json!({"path": "/t.csv", "format": "csv", "base": 1000}),
    );
    let bytes = t.file("/t.csv");
    let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(
        lines[1].starts_with("1;Lot 1;45,00;45,00;1,000;45,00;450"),
        "{text}"
    );
    // ODS et chemin invalide.
    t.run(
        "shares.export",
        json!({"path": "/t.ods", "format": "ods", "base": 1000}),
    );
    assert!(entry(&t.file("/t.ods"), "content.xml").contains("table:table"));
    let e = t
        .exec(
            "shares.export",
            json!({"path": "/missing/t.xlsx", "format": "xlsx", "base": 1000}),
        )
        .unwrap_err();
    assert_eq!(e.code, "write_failed");
}

#[test]
fn req07_lot_vide_refuse() {
    let mut t = T::new();
    let a = t.room(4000.0, 5000.0, "living");
    t.lot("1", &[&a]);
    let vide = t.lot("2", &[]);
    for (cmd, input) in [
        ("shares.compute", json!({"base": 1000})),
        (
            "shares.export",
            json!({"path": "/t.xlsx", "format": "xlsx", "base": 1000}),
        ),
    ] {
        let e = t.exec(cmd, input).unwrap_err();
        assert_eq!(e.code, "empty_lot", "{cmd}");
        assert_eq!(e.params["lot_id"], vide.as_str());
        assert_eq!(e.params["number"], "2");
    }
    assert!(!t.env.files.lock().unwrap().contains_key("/t.xlsx"));
}

#[test]
fn parties_communes_sans_tantiemes() {
    let mut t = T::new();
    let a = t.room(4000.0, 5000.0, "living");
    let hall = t.room(2000.0, 5000.0, "hallway");
    let l = t.lot("1", &[&a]);
    let pc = t.run("lot.create", json!({"number": "PC", "kind": "common_part"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.run(
        "lot.assign_rooms",
        json!({"lot_id": pc, "room_ids": [hall]}),
    );
    let out = t.shares(1000);
    assert_eq!(out["lots"].as_array().unwrap().len(), 1);
    assert_eq!(lot(&out, &l)["shares"], 1000);
}

/// Lot 1 : deux pièces de 20 m² ; lot 2 : une. Un mur d'une pièce du lot 1 supprimé.
#[test]
fn piece_non_fermee_signalee() {
    let mut t = T::new();
    let a = t.room(4000.0, 5000.0, "living");
    let b = t.room(4000.0, 5000.0, "bedroom");
    let c = t.room(4000.0, 5000.0, "living");
    let l1 = t.lot("1", &[&a, &b]);
    let l2 = t.lot("2", &[&c]);
    let out = t.shares(1000);
    assert_eq!(
        (&lot(&out, &l1)["shares"], &lot(&out, &l2)["shares"]),
        (&json!(667), &json!(333))
    );
    assert_eq!(out["total"], 1000);
    assert_eq!(out["warnings"], json!([]));

    // Les murs de `b` commencent à x = 4 900.
    let open = |t: &mut T, from: f64| {
        let wall = t.ws.docs[&t.doc].project.levels[0]
            .walls
            .iter()
            .find(|w| (w.start[0] - from).abs() < 1.0 && (w.end[0] - from).abs() < 1.0)
            .expect("mur")
            .id;
        t.run("wall.delete", json!({"wall_ids": [wall]}));
    };
    open(&mut t, 4900.0);
    let name = t.ws.docs[&t.doc].project.levels[0]
        .rooms
        .iter()
        .find(|r| r.id.to_string() == b)
        .unwrap()
        .name
        .clone();
    let warning = json!([{"code": "room_not_closed", "lot_id": l1, "number": "1", "room_id": b, "name": name}]);
    let out = t.shares(1000);
    assert_eq!(out["warnings"], warning);
    assert_eq!(lot(&out, &l1)["rooms"].as_array().unwrap().len(), 1);

    // Exports : avertissement rendu, et note écrite sous le tableau.
    let note = format!("Lot 1, {name} : pièce non fermée");
    for (format, part) in [
        ("csv", None),
        ("xlsx", Some("xl/worksheets/sheet1.xml")),
        ("ods", Some("content.xml")),
    ] {
        let path = format!("/t.{format}");
        let e = t.run(
            "shares.export",
            json!({"path": path, "format": format, "base": 1000}),
        );
        assert_eq!(e["warnings"], warning, "{format}");
        assert_eq!(e["rows"], 2);
        let text = match part {
            Some(p) => entry(&t.file(&path), p),
            None => String::from_utf8(t.file(&path)).unwrap(),
        };
        let plain = text.replace(['\u{2068}', '\u{2069}'], "");
        assert!(plain.contains(&note), "{format} : {plain}");
    }

    // Plus aucune pièce fermée dans le lot : refus.
    open(&mut t, -100.0);
    let e = t.exec("shares.compute", json!({"base": 1000})).unwrap_err();
    assert_eq!(
        (e.code.as_str(), &e.params["number"]),
        ("empty_lot", &json!("1"))
    );
}

#[test]
fn coefficients_enregistres_controles() {
    let mut t = T::new();
    let a = t.room(4000.0, 5000.0, "living");
    let b = t.room(4000.0, 5000.0, "living");
    let l1 = t.lot("1", &[&a]);
    t.lot("2", &[&b]);
    for (weighting, path) in [
        (
            json!({"lots": {l1.clone(): -2.0}}),
            format!("/weighting/lots/{l1}"),
        ),
        (
            json!({"room_types": {"living": 101.0}}),
            "/weighting/room_types/living".to_owned(),
        ),
    ] {
        let e = t
            .exec("weighting.restore", json!({"weighting": weighting}))
            .unwrap_err();
        assert_eq!((e.code.as_str(), e.path), ("invalid_coefficient", path));
    }
    assert_eq!(
        t.ws.docs[&t.doc].project.weighting,
        plancraft_model::Weighting::default()
    );
    // Fichier modifié à la main : le calcul refuse aussi.
    let id = t.ws.docs[&t.doc].project.lots[0].id;
    let p = &mut t.ws.docs.get_mut(&t.doc).unwrap().project;
    p.weighting.lots.insert(id, -2.0);
    let e = t.exec("shares.compute", json!({"base": 1000})).unwrap_err();
    assert_eq!(e.code, "invalid_coefficient");
}

#[test]
fn surfaces_ponderees_toutes_nulles() {
    let mut t = T::new();
    let a = t.room(4000.0, 5000.0, "living");
    let l = t.lot("1", &[&a]);
    t.run("weighting.set", json!({"lots": {l.clone(): 0.0}}));
    let out = t.shares(1000);
    assert_eq!(out["warnings"], json!([{"code": "no_weighted_area"}]));
    assert_eq!(
        (&out["total"], &lot(&out, &l)["shares"]),
        (&json!(0), &json!(0))
    );
    let e = t
        .exec(
            "shares.export",
            json!({"path": "/t.xlsx", "format": "xlsx", "base": 1000}),
        )
        .unwrap_err();
    assert_eq!(e.code, "no_weighted_area");
    assert!(t.env.files.lock().unwrap().is_empty());
}
