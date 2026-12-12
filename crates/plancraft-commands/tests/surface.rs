//! S05.2 : surfaces au sol et habitable (`surface.report`).
//!
//! Projet en France, niveau de 2 500 mm d'étage, murs de 200 mm ; les cotes des pièces sont au
//! nu intérieur.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::surface::{report_with, ReportPhase};
use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_rules::Referential;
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

const M2: f64 = 1_000_000.0;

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

    /// Pièce de `w` × `h` au nu intérieur, coin intérieur en `(x, y)` ; son identifiant.
    fn room(&mut self, x: f64, y: f64, w: f64, h: f64) -> String {
        let l = self.level.clone();
        let (a, b, c, d) = (x - 100.0, y - 100.0, x + w + 100.0, y + h + 100.0);
        self.ok(
            "wall.create",
            json!({"level_id": l, "points": [[a, b], [c, b], [c, d], [a, d]], "closed": true, "thickness": 200}),
        );
        self.room_at(x + w / 2.0, y + h / 2.0)
    }

    fn room_at(&mut self, x: f64, y: f64) -> String {
        let rooms = self.ok("room.list", json!({}))["rooms"].clone();
        rooms
            .as_array()
            .unwrap()
            .iter()
            .find(|r| {
                let ring = r["polygon"][0].as_array().unwrap();
                let xs: Vec<f64> = ring.iter().map(|p| p[0].as_f64().unwrap()).collect();
                let ys: Vec<f64> = ring.iter().map(|p| p[1].as_f64().unwrap()).collect();
                let (x0, x1) = (
                    xs.iter().cloned().fold(f64::MAX, f64::min),
                    xs.iter().cloned().fold(f64::MIN, f64::max),
                );
                let (y0, y1) = (
                    ys.iter().cloned().fold(f64::MAX, f64::min),
                    ys.iter().cloned().fold(f64::MIN, f64::max),
                );
                x0 < x && x < x1 && y0 < y && y < y1
            })
            .expect("pièce")["room_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn report(&mut self, input: Value) -> Value {
        self.ok("surface.report", input)
    }

    fn room_report(&mut self, id: &str) -> Value {
        let r = self.report(json!({}));
        r["levels"][0]["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["room_id"] == id)
            .cloned()
            .unwrap()
    }

    /// Séjour 5 × 4, chambre sous rampant 5 × 4, séjour 5 × 4 avec trémie 1 × 3, garage 6 × 3.
    fn four_rooms(&mut self) -> [String; 4] {
        let sejour = self.room(0.0, 0.0, 5000.0, 4000.0);
        let chambre = self.room(10000.0, 0.0, 5000.0, 4000.0);
        self.ok(
            "ceiling.set",
            json!({"room_id": chambre, "planes": [{"low_line": [[10000, 0], [15000, 0]], "low_height": 1000, "high_height": 2600, "high_line_offset": 4000}]}),
        );
        let tremie = self.room(20000.0, 0.0, 5000.0, 4000.0);
        let l = self.level.clone();
        self.ok(
            "slab_opening.create",
            json!({"level_id": l, "polygon": [[21000, 500], [22000, 500], [22000, 3500], [21000, 3500]], "usage": "stairs"}),
        );
        let garage = self.room(30000.0, 0.0, 6000.0, 3000.0);
        self.ok("room.update", json!({"room_id": garage, "usage": "garage"}));
        [sejour, chambre, tremie, garage]
    }
}

fn close(a: &Value, b: f64) -> bool {
    (a.as_f64().unwrap() - b).abs() < 1.0
}

fn reasons(r: &Value) -> Vec<(String, f64)> {
    r["exclusions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["reason_key"].as_str().unwrap().to_owned(),
                e["area_mm2"].as_f64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn req01_req02_surface_au_sol_et_regle_fr() {
    let mut t = T::new("FR");
    let id = t.room(0.0, 0.0, 5000.0, 4000.0);
    let r = t.report(json!({}));
    assert_eq!(r["rule"]["id"], "fr.surface.habitable");
    assert_eq!(r["rule"]["country"], "FR");
    assert_eq!(r["rule"]["verified"], true);
    assert_eq!(r["phase"], "projected");
    // Règle vérifiée : seul l'avertissement de hauteur supposée (pas de plafond).
    let codes: Vec<&str> = r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["height_assumed"]);
    let room = t.room_report(&id);
    assert!(close(&room["floor_mm2"], 20.0 * M2));
    assert!(close(&room["habitable_mm2"], 20.0 * M2));
    assert_eq!(room["exclusions"], json!([]));
}

#[test]
fn req03_partie_sous_le_seuil() {
    let mut t = T::new("FR");
    let [_, chambre, _, _] = t.four_rooms();
    let r = t.room_report(&chambre);
    assert!(close(&r["floor_mm2"], 20.0 * M2));
    assert!(close(&r["habitable_mm2"], 10.0 * M2), "{r}");
    let ex = reasons(&r);
    assert_eq!(ex.len(), 1);
    assert_eq!(ex[0].0, "reason.height_below_min");
    assert!((ex[0].1 - 10.0 * M2).abs() < 1.0);
    // Plafond défini : pas de hauteur supposée.
    assert!(r.get("height_assumed").is_none());
}

#[test]
fn req04_tremie_d_escalier_deduite() {
    let mut t = T::new("FR");
    let [_, _, tremie, _] = t.four_rooms();
    let r = t.room_report(&tremie);
    assert!(close(&r["habitable_mm2"], 17.0 * M2), "{r}");
    let ex = reasons(&r);
    assert_eq!(ex.len(), 1);
    assert_eq!(ex[0].0, "reason.stairs");
    assert!((ex[0].1 - 3.0 * M2).abs() < 1.0);
    assert_eq!(r["exclusions"][0]["category"], "steps_and_stairwells");
}

#[test]
fn req05_usage_exclu() {
    let mut t = T::new("FR");
    let [_, _, _, garage] = t.four_rooms();
    let r = t.room_report(&garage);
    assert!(close(&r["floor_mm2"], 18.0 * M2));
    assert!(close(&r["habitable_mm2"], 0.0));
    assert_eq!(r["exclusions"][0]["reason_key"], "reason.excluded_use");
    assert_eq!(r["exclusions"][0]["category"], "garages");
    assert!(close(&r["exclusions"][0]["area_mm2"], 18.0 * M2));
}

#[test]
fn req06_req07_rapport_et_totaux() {
    let mut t = T::new("FR");
    t.four_rooms();
    let r = t.report(json!({}));
    let level = &r["levels"][0];
    assert_eq!(level["rooms"].as_array().unwrap().len(), 4);
    assert!(close(&level["totals"]["floor_mm2"], 78.0 * M2));
    assert!(close(&level["totals"]["habitable_mm2"], 47.0 * M2));
    assert!(close(&r["totals"]["floor_mm2"], 78.0 * M2));
    assert!(close(&r["totals"]["habitable_mm2"], 47.0 * M2));
    // Filtre par niveau, niveau inconnu.
    let l = t.level.clone();
    assert_eq!(
        t.report(json!({"level_id": l}))["levels"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let e = t
        .run(
            "surface.report",
            json!({"level_id": "01900000-0000-7000-8000-000000000000"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

#[test]
fn req08_millimetres_carres_sans_arrondi() {
    let mut t = T::new("FR");
    let id = t.room(0.0, 0.0, 3333.0, 3333.0);
    let r = t.room_report(&id);
    assert_eq!(r["floor_mm2"].as_f64().unwrap(), 11_108_889.0);
    let shown = format!("{:.2}", r["floor_mm2"].as_f64().unwrap() / M2);
    assert_eq!(shown, "11.11");
}

#[test]
fn req09_regle_non_verifiee() {
    let mut t = T::new("FR");
    t.room(0.0, 0.0, 5000.0, 4000.0);
    // Pack FR dont la règle de surface habitable n'est pas vérifiée.
    let mut pack: Value =
        serde_json::from_str(include_str!("../../../data/rules/fr/surface.json")).unwrap();
    for rule in pack["rules"].as_array_mut().unwrap() {
        if rule["id"] == "fr.surface.habitable" {
            for v in rule["versions"].as_array_mut().unwrap() {
                let o = v.as_object_mut().unwrap();
                o.insert("status".into(), "unverified".into());
                o.remove("verified_on");
                o.remove("verified_by");
            }
        }
    }
    let text = pack.to_string();
    let refs = Referential::load(&[("fr/surface.json", &text)]).unwrap();
    let p = &t.ws.docs[&t.doc].project;
    let r = serde_json::to_value(report_with(p, &refs, None, ReportPhase::Projected)).unwrap();
    assert_eq!(r["rule"]["verified"], false);
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "rule_unverified" && w["rule_id"] == "fr.surface.habitable"));
}

#[test]
fn req10_pays_sans_regle() {
    let mut t = T::new("XX");
    let id = t.room(0.0, 0.0, 5000.0, 4000.0);
    let r = t.report(json!({}));
    assert!(r.get("rule").is_none());
    let room = t.room_report(&id);
    assert!(close(&room["floor_mm2"], 20.0 * M2));
    assert!(room.get("habitable_mm2").is_none());
    assert!(r["totals"].get("habitable_mm2").is_none());
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "rule_missing_for_country"));
}

#[test]
fn req11_hauteur_supposee() {
    let mut t = T::new("FR");
    let id = t.room(0.0, 0.0, 5000.0, 4000.0);
    let r = t.report(json!({}));
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "height_assumed" && w["room_id"] == id.as_str()));
    assert_eq!(t.room_report(&id)["height_assumed"], true);
    // Étage de 1 700 mm : toute la pièce sous le seuil.
    let l = t.level.clone();
    t.ok(
        "level.update",
        json!({"level_id": l, "storey_height": 1700}),
    );
    let room = t.room_report(&id);
    assert!(close(&room["habitable_mm2"], 0.0));
    assert_eq!(
        room["exclusions"][0]["reason_key"],
        "reason.height_below_min"
    );
}

#[test]
fn req12_piece_non_fermee_hors_totaux() {
    let mut t = T::new("FR");
    let a = t.room(0.0, 0.0, 5000.0, 4000.0);
    t.room(10000.0, 0.0, 3000.0, 3000.0);
    // Ouvrir la première pièce : supprimer un de ses murs.
    let p = &t.ws.docs[&t.doc].project;
    let wall = p.levels[0].walls[0].id.to_string();
    t.ok("wall.delete", json!({"wall_ids": [wall]}));
    let r = t.report(json!({}));
    let room = r["levels"][0]["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["room_id"] == a.as_str())
        .cloned()
        .unwrap();
    assert_eq!(room["not_closed"], true);
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "room_not_closed" && w["room_id"] == a.as_str()));
    assert!(
        close(&r["totals"]["floor_mm2"], 9.0 * M2),
        "{}",
        r["totals"]
    );
}

#[test]
fn req13_rapport_selon_la_phase() {
    let mut t = T::new("FR");
    let l = t.level.clone();
    let outer = t.ok(
        "wall.create",
        json!({"level_id": l, "points": [[-100, -100], [6100, -100], [6100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
    )["wall_ids"]
        .clone();
    let inner = t.ok(
        "wall.create",
        json!({"level_id": l, "points": [[3000, -100], [3000, 4100]], "thickness": 100}),
    )["wall_ids"][0]
        .clone();
    let mut all = outer.as_array().unwrap().clone();
    all.push(inner.clone());
    t.ok(
        "phase.set",
        json!({"object_ids": all, "created": "existing"}),
    );
    t.ok("phase.demolish", json!({"object_ids": [inner]}));
    let existing = t.report(json!({"phase": "existing"}));
    let projected = t.report(json!({}));
    assert_eq!(existing["phase"], "existing");
    assert_eq!(existing["levels"][0]["rooms"].as_array().unwrap().len(), 2);
    assert_eq!(projected["levels"][0]["rooms"].as_array().unwrap().len(), 1);
    // Le refend démoli de 100 mm s'ajoute à la surface en projet.
    assert!(close(&existing["totals"]["floor_mm2"], 5900.0 * 4000.0));
    assert!(close(&projected["totals"]["floor_mm2"], 6000.0 * 4000.0));
}

#[test]
fn req04_piece_coupee_en_deux_par_une_tremie() {
    let mut t = T::new("FR");
    let id = t.room(0.0, 0.0, 5000.0, 4000.0);
    let l = t.level.clone();
    t.ok(
        "slab_opening.create",
        json!({"level_id": l, "polygon": [[-200, 1500], [5200, 1500], [5200, 2500], [-200, 2500]], "usage": "stairs"}),
    );
    let r = t.room_report(&id);
    assert!(close(&r["habitable_mm2"], 15.0 * M2), "{r}");
    assert!(close(&r["exclusions"][0]["area_mm2"], 5.0 * M2));
}
