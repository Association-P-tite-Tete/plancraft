//! Tests de la story S05.4 : contrôles de décence (tableau « Vérification », REQ-01 à REQ-08 ;
//! REQ-06 par MCP dans `plancraft-cli/tests/mcp_stdio.rs`).
//!
//! Règle de test : celle du pack France (9 m² et 2,20 m, ou 20 m³). Murs de 200 mm, cotes des
//! pièces au nu intérieur, niveau de 2,50 m sous plafond sauf mention.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::decency::check_with;
use plancraft_commands::surface::ReportPhase;
use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_rules::{Pack, Referential, BUILTIN_FILES};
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
    l0: String,
    next_x: f64,
}

impl T {
    /// Projet en France, niveau unique de `height` mm sous plafond.
    fn new(height: f64) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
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
        let mut t = Self {
            reg,
            ws,
            doc,
            l0,
            next_x: 0.0,
        };
        let level = t.l0.clone();
        t.run(
            "level.update",
            json!({"level_id": level, "storey_height": height}),
        );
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

    /// Pièce de `w` × `h` au nu intérieur, coin intérieur en `(x, 0)`, posée à droite des
    /// précédentes ; renvoie son identifiant et l'abscisse de son coin.
    fn room(&mut self, w: f64, h: f64) -> (String, f64) {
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
        (id, x)
    }

    fn lot(&mut self, number: &str, rooms: &[&str]) -> String {
        let id = self.run("lot.create", json!({"number": number, "kind": "dwelling"}))["lot_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.run("lot.assign_rooms", json!({"lot_id": id, "room_ids": rooms}));
        id
    }

    fn check(&mut self) -> Value {
        self.run("decency.check", json!({}))
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn criterion<'a>(room: &'a Value, key: &str) -> &'a Value {
    room["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == key)
        .expect("critère")
}

fn codes(out: &Value) -> Vec<String> {
    out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn req01_sejour_conforme_par_surface_et_hauteur() {
    let mut t = T::new(2500.0);
    let (r, _) = t.room(3000.0, 3200.0);
    let out = t.check();
    let d = &out["dwellings"][0];
    assert_eq!(d["ok"], true);
    assert_eq!(d["main_room_id"], r.as_str());
    assert!(d.get("lot_id").is_none());
    let room = &d["rooms"][0];
    let a = criterion(room, "area");
    assert!(close(a["measured"].as_f64().unwrap(), 9.6));
    assert_eq!(a["threshold"], 9.0);
    assert_eq!(a["ok"], true);
    assert_eq!(criterion(room, "ceiling_height")["measured"], 2500.0);
    assert!(close(
        criterion(room, "volume")["measured"].as_f64().unwrap(),
        24.0
    ));
}

#[test]
fn req01_studio_conforme_par_le_volume() {
    let mut t = T::new(2400.0);
    t.room(2800.0, 3000.0);
    let out = t.check();
    let room = &out["dwellings"][0]["rooms"][0];
    assert_eq!(criterion(room, "area")["ok"], false);
    assert!(close(
        criterion(room, "area")["measured"].as_f64().unwrap(),
        8.4
    ));
    let v = criterion(room, "volume");
    assert!(close(v["measured"].as_f64().unwrap(), 20.16));
    assert_eq!(v["ok"], true);
    assert_eq!(room["ok"], true);
    assert_eq!(out["dwellings"][0]["ok"], true);
}

#[test]
fn req01_rampant_volume_integre() {
    // Pièce 4 × 4 m sous un rampant à 45° parti de 1,00 m sur le bord bas, plafond plat à
    // 2,50 m : la partie habitable (≥ 1,80 m) va de y = 800 à 4000 ; hauteur 1,80 → 2,50 sur
    // 700 mm puis 2,50 sur 2 500 mm : volume 4 × (0,7 × 2,15 + 2,5 × 2,5) = 31,02 m³.
    let mut t = T::new(2500.0);
    let (r, x) = t.room(4000.0, 4000.0);
    t.run(
        "ceiling.set",
        json!({"room_id": r, "planes": [{"low_line": [[x, 0], [x + 4000.0, 0]], "low_height": 1000, "slope_deg": 45}], "max_height": 2500}),
    );
    let out = t.check();
    let room = &out["dwellings"][0]["rooms"][0];
    let v = criterion(room, "volume")["measured"].as_f64().unwrap();
    assert!((v - 31.02).abs() < 1e-3, "{v}");
    // Hauteur : la plus basse de la partie habitable, 1,80 m.
    let h = criterion(room, "ceiling_height")["measured"]
        .as_f64()
        .unwrap();
    assert!((h - 1800.0).abs() < 1e-3, "{h}");
}

/// Référentiel embarqué, règle de décence du pack France remplacée par `edit`.
fn referential(edit: impl Fn(&mut Value)) -> Referential {
    let mut files: Vec<(String, String)> = BUILTIN_FILES
        .iter()
        .map(|(n, t)| (n.to_string(), t.to_string()))
        .collect();
    let f = files
        .iter_mut()
        .find(|(n, _)| n == "fr/decence.json")
        .unwrap();
    let mut v: Value = serde_json::from_str(&f.1).unwrap();
    edit(&mut v["rules"][0]);
    f.1 = v.to_string();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    Referential::from_files(&refs).unwrap()
}

#[test]
fn req02_la_regle_du_referentiel() {
    let mut t = T::new(2500.0);
    t.room(3000.0, 3200.0);
    let refs = referential(|r| {
        r["versions"][0]["parameters"]["min_area"]["value"] = json!(12);
        r["versions"][0]["parameters"]["min_volume"]["value"] = json!(30);
        r["cases"][0]["parameters"]["min_area"] = json!(12);
        r["cases"][0]["parameters"]["min_volume"] = json!(30);
    });
    let p = &t.ws.docs[&t.doc].project;
    let out =
        serde_json::to_value(check_with(p, &refs, None, ReportPhase::Projected).unwrap()).unwrap();
    let room = &out["dwellings"][0]["rooms"][0];
    assert_eq!(criterion(room, "area")["threshold"], 12.0);
    assert_eq!(criterion(room, "volume")["threshold"], 30.0);
    assert_eq!(out["dwellings"][0]["ok"], false);
}

/// Pack de région `FR-21` fictif : décence à 10 m² et 25 m³.
fn local_pack() -> Pack {
    let manifest = json!({
        "comment": "Pack de test (S05.4) : fictif.",
        "jurisdiction": "FR-21",
        "version": "0.1.0",
        "published_on": "2026-12-19",
        "languages": ["fr"],
        "domains": ["decence"]
    });
    let rules = json!({"rules": [{
        "id": "fr.decence.main_room",
        "country": "FR",
        "domain": "decence",
        "summary": {"fr": "Règle de test : règlement sanitaire local plus strict."},
        "versions": [{
            "valid_from": "2020-01-01",
            "parameters": {
                "min_area": {"value": 10, "unit": "m2"},
                "min_ceiling_height": {"value": 2000, "unit": "mm"},
                "min_volume": {"value": 25, "unit": "m3"}
            },
            "source": {"text": "Texte de test", "article": "1", "version": "2020",
                       "url": "https://example.org/test"},
            "status": "verified",
            "verified_on": "2026-12-19",
            "verified_by": "Test"
        }],
        "cases": [{"name": "en vigueur", "date": "2026-12-19",
                   "parameters": {"min_area": 10, "min_ceiling_height": 2000, "min_volume": 25}}]
    }]});
    Pack::parse("fr-21", &manifest.to_string(), &mut |_| {
        Ok(rules.to_string())
    })
    .unwrap()
}

#[test]
fn req03_regle_locale_plus_stricte() {
    let mut t = T::new(2500.0);
    t.room(3000.0, 3200.0);
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .project
        .locale
        .jurisdiction = "FR-21".into();
    t.ws.add_rule_pack(local_pack()).unwrap();
    let out = t.check();
    // Pour chaque seuil, le plus strict : 10 m² et 25 m³ du local, 2,20 m du pays.
    assert_eq!(out["thresholds"]["min_area"], 10.0);
    assert_eq!(out["thresholds"]["min_volume"], 25.0);
    assert_eq!(out["thresholds"]["min_ceiling_height"], 2200.0);
    let room = &out["dwellings"][0]["rooms"][0];
    assert_eq!(criterion(room, "area")["ok"], false);
    assert_eq!(criterion(room, "volume")["ok"], false);
    assert_eq!(out["dwellings"][0]["ok"], false);
    let j: Vec<&str> = out["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["jurisdiction"].as_str().unwrap())
        .collect();
    assert_eq!(j, ["FR-21", "FR"]);
    // Règle locale appliquée : plus à vérifier ; colocations toujours hors du contrôle.
    assert!(!codes(&out).contains(&"local_rules_to_check".to_owned()));
    assert!(codes(&out).contains(&"individual_leases_not_covered".to_owned()));
}

#[test]
fn req04_critere_valeur_et_seuil_cites() {
    let mut t = T::new(2500.0);
    t.room(2000.0, 3500.0);
    let out = t.check();
    let d = &out["dwellings"][0];
    assert_eq!(d["ok"], false);
    assert!(d.get("main_room_id").is_none());
    let a = criterion(&d["rooms"][0], "area");
    assert!(close(a["measured"].as_f64().unwrap(), 7.0));
    assert_eq!(a["threshold"], 9.0);
    assert_eq!(a["unit"], "m2");
    assert_eq!(a["ok"], false);
    assert_eq!(criterion(&d["rooms"][0], "volume")["ok"], false);
}

#[test]
fn req05_un_resultat_par_lot() {
    let mut t = T::new(2500.0);
    let (a, _) = t.room(3000.0, 3200.0);
    let (b, _) = t.room(2000.0, 3500.0);
    let (c, _) = t.room(4000.0, 4000.0);
    let la = t.lot("1", &[&a]);
    let lb = t.lot("2", &[&b]);
    let lc = t.lot("3", &[&c]);
    let out = t.check();
    let ds = out["dwellings"].as_array().unwrap();
    assert_eq!(ds.len(), 3);
    let ok: Vec<(String, bool)> = ds
        .iter()
        .map(|d| {
            (
                d["lot_id"].as_str().unwrap().to_owned(),
                d["ok"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(ok, [(la, true), (lb.clone(), false), (lc, true)]);
    assert_eq!(ds[1]["number"], "2");
    // Un seul lot.
    let one = t.run("decency.check", json!({"lot_id": lb}));
    assert_eq!(one["dwellings"].as_array().unwrap().len(), 1);
    let e = t
        .exec(
            "decency.check",
            json!({"lot_id": "01900000-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lot_not_found");
}

#[test]
fn req07_profil_pas_location() {
    let mut t = T::new(2500.0);
    t.room(3000.0, 3200.0);
    assert!(codes(&t.check()).contains(&"profile_not_rental".to_owned()));
    t.run("project.regulatory.set", json!({"profile": "renovation"}));
    let out = t.check();
    assert!(codes(&out).contains(&"profile_not_rental".to_owned()));
    // Résultats non masqués.
    assert_eq!(out["dwellings"][0]["ok"], true);
    t.run("project.regulatory.set", json!({"profile": "rental"}));
    assert!(!codes(&t.check()).contains(&"profile_not_rental".to_owned()));
}

#[test]
fn req08_regle_non_verifiee_signalee() {
    let mut t = T::new(2500.0);
    t.room(3000.0, 3200.0);
    let cited = |out: &Value| {
        out["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "rule_unverified" && w["rule_id"] == "fr.decence.main_room")
    };
    let status = |s: &'static str| {
        referential(move |r| {
            let v = r["versions"][0].as_object_mut().unwrap();
            v.insert("status".into(), json!(s));
            v.remove("verified_on");
            v.remove("verified_by");
            if s == "verified" {
                v.insert("verified_on".into(), json!("2026-12-19"));
                v.insert("verified_by".into(), json!("Test"));
            }
        })
    };
    let p = &t.ws.docs[&t.doc].project;
    let check = |refs| {
        serde_json::to_value(check_with(p, &refs, None, ReportPhase::Projected).unwrap()).unwrap()
    };
    // Règle non vérifiée : signalée, résultats donnés quand même.
    let out = check(status("unverified"));
    assert_eq!(out["sources"][0]["verified"], false);
    assert!(cited(&out));
    assert_eq!(out["dwellings"][0]["ok"], true);
    // Règle vérifiée : pas d'avertissement pour elle.
    let out = check(status("verified"));
    assert_eq!(out["sources"][0]["verified"], true);
    assert!(!cited(&out));
}

#[test]
fn pieces_de_service_ignorees() {
    let mut t = T::new(2500.0);
    let (k, _) = t.room(4000.0, 4000.0);
    t.run("room.update", json!({"room_id": k, "usage": "kitchen"}));
    let out = t.check();
    assert!(out["dwellings"][0]["rooms"].as_array().unwrap().is_empty());
    assert_eq!(out["dwellings"][0]["ok"], false);
}

/// Avertissements visant des pièces : `(code, pièce)`.
fn room_warnings(out: &Value) -> Vec<(String, String)> {
    out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| {
            Some((
                w["code"].as_str()?.to_owned(),
                w["room_id"].as_str()?.to_owned(),
            ))
        })
        .collect()
}

#[test]
fn hauteur_supposee_et_piece_non_fermee_signalees() {
    let mut t = T::new(2500.0);
    let (a, x) = t.room(4000.0, 4000.0);
    let (b, _) = t.room(3000.0, 3200.0);
    let (c, _) = t.room(3000.0, 3200.0);
    let height = |id: &str| ("height_assumed".to_owned(), id.to_owned());
    // Projet sans lots : les trois pièces, sans plafond défini.
    assert_eq!(
        room_warnings(&t.check()),
        [height(&a), height(&b), height(&c)]
    );
    // Plafond défini : la hauteur n'est plus supposée.
    t.run(
        "ceiling.set",
        json!({"room_id": a, "planes": [{"low_line": [[x, 0], [x + 4000.0, 0]], "low_height": 1000, "slope_deg": 45}], "max_height": 2500}),
    );
    assert_eq!(room_warnings(&t.check()), [height(&b), height(&c)]);
    // Un lot demandé : ses pièces seulement ; une pièce hors lot n'est dans aucun logement.
    let l1 = t.lot("1", &[&a]);
    let l2 = t.lot("2", &[&b]);
    assert_eq!(room_warnings(&t.check()), [height(&b)]);
    let one = t.run("decency.check", json!({"lot_id": l1}));
    assert_eq!(room_warnings(&one), []);
    // Un mur de `b` supprimé : la pièce ignorée est nommée.
    let wall = t.ws.docs[&t.doc].project.levels[0]
        .walls
        .iter()
        .find(|w| (w.start[0] - 4900.0).abs() < 1.0 && (w.end[0] - 4900.0).abs() < 1.0)
        .expect("mur")
        .id;
    t.run("wall.delete", json!({"wall_ids": [wall]}));
    let two = t.run("decency.check", json!({"lot_id": l2}));
    assert_eq!(room_warnings(&two), [("room_not_closed".to_owned(), b)]);
    assert_eq!(two["dwellings"][0]["ok"], false);
}

/// Résultat de la seule pièce du projet, `w` × `h` mm sous `height` mm de plafond plat.
fn flat_room(w: f64, h: f64, height: f64) -> (Value, Value) {
    let mut t = T::new(height);
    t.room(w, h);
    let out = t.check();
    (out["dwellings"][0]["rooms"][0].clone(), out)
}

#[test]
fn seuils_inclusifs_cas_de_la_relecture() {
    // (largeur, profondeur, hauteur) en mm, volume en m³, résultat attendu.
    for (w, h, height, volume, ok) in [
        (3000.0, 3000.0, 2200.0, 19.8, true),
        (2000.0, 4000.0, 2500.0, 20.0, true),
        (2500.0, 4000.0, 2000.0, 20.0, true),
        (3000.0, 3000.0, 2100.0, 18.9, false),
        (2000.0, 4000.0, 2400.0, 19.2, false),
    ] {
        let (room, out) = flat_room(w, h, height);
        let v = criterion(&room, "volume")["measured"].as_f64().unwrap();
        assert!(close(v, volume), "{w} × {h} × {height} : {v}");
        assert_eq!(room["ok"], ok, "{w} × {h} × {height}");
        assert_eq!(out["dwellings"][0]["ok"], ok);
    }
}

#[test]
fn seuils_inclusifs_piece_tournee() {
    // 3 × 3 m sous 2,20 m et 2 × 4 m sous 2,50 m, tournées de 1° à 89° : l'arrondi des
    // coordonnées ne fait pas passer une pièce sous le seuil.
    for (w, h, height) in [(3000.0, 3000.0, 2200.0), (2000.0, 4000.0, 2500.0)] {
        for deg in (1..90).step_by(4) {
            let mut t = T::new(height);
            let (s, c) = f64::from(deg).to_radians().sin_cos();
            let points: Vec<[f64; 2]> = [
                (-100.0, -100.0),
                (w + 100.0, -100.0),
                (w + 100.0, h + 100.0),
                (-100.0, h + 100.0),
            ]
            .iter()
            .map(|(x, y)| [x * c - y * s, x * s + y * c])
            .collect();
            let level = t.l0.clone();
            t.run(
                "wall.create",
                json!({"level_id": level, "points": points, "closed": true, "thickness": 200}),
            );
            let room = t.check()["dwellings"][0]["rooms"][0].clone();
            assert_eq!(room["ok"], true, "{deg}° : {room}");
        }
    }
}

#[test]
fn rampant_plus_basse_hauteur_habitable() {
    // Lecture confirmée : sous un rampant, la hauteur est la plus basse de la partie habitable, la
    // pièce ne passe donc que par le volume. 3,50 × 3,40 m, rampant à 45° parti de 1,00 m : partie
    // habitable de 2,60 m de profondeur, 9,10 m².
    for (max, volume, ok) in [(2200.0, 19.74, false), (2300.0, 20.4925, true)] {
        let mut t = T::new(2500.0);
        let (r, x) = t.room(3500.0, 3400.0);
        t.run(
            "ceiling.set",
            json!({"room_id": r, "planes": [{"low_line": [[x, 0], [x + 3500.0, 0]], "low_height": 1000, "slope_deg": 45}], "max_height": max}),
        );
        let room = t.check()["dwellings"][0]["rooms"][0].clone();
        assert_eq!(criterion(&room, "area")["ok"], true);
        assert_eq!(criterion(&room, "ceiling_height")["ok"], false);
        let v = criterion(&room, "volume")["measured"].as_f64().unwrap();
        assert!((v - volume).abs() < 1e-3, "{v}");
        assert_eq!(room["ok"], ok, "plafond à {max}");
    }
}

#[test]
fn criteres_sur_une_meme_piece() {
    // 9 m² d'un côté, 2,20 m de l'autre : aucune pièce ne réunit les deux.
    let mut t = T::new(2500.0);
    let (a, xa) = t.room(3000.0, 3000.0);
    t.room(2000.0, 3500.0);
    t.run(
        "ceiling.set",
        json!({"room_id": a, "planes": [{"low_line": [[xa, 0], [xa + 3000.0, 0]], "low_height": 2100, "slope_deg": 1}], "max_height": 2100}),
    );
    let out = t.check();
    let rooms = out["dwellings"][0]["rooms"].as_array().unwrap();
    assert_eq!(criterion(&rooms[0], "area")["ok"], true);
    assert_eq!(criterion(&rooms[1], "ceiling_height")["ok"], true);
    assert_eq!(out["dwellings"][0]["ok"], false);
}

#[test]
fn regle_nationale_verifiee_et_limites_dites() {
    let (_, out) = flat_room(3000.0, 3200.0, 2500.0);
    assert_eq!(out["sources"][0]["verified"], true);
    let codes = codes(&out);
    assert!(!codes.contains(&"rule_unverified".to_owned()));
    assert!(codes.contains(&"local_rules_to_check".to_owned()));
    assert!(codes.contains(&"individual_leases_not_covered".to_owned()));
}

#[test]
fn juste_sous_le_seuil_non_conforme() {
    // 3,00 × 2,995 m = 8,985 m² et 19,767 m³ : la marge d'arrondi ne repêche pas la pièce.
    let (room, _) = flat_room(3000.0, 2995.0, 2200.0);
    assert_eq!(criterion(&room, "area")["ok"], false);
    assert_eq!(room["ok"], false);
    // 2,199 m sous plafond : 1 mm de moins ne passe pas.
    let (room, _) = flat_room(3000.0, 3000.0, 2199.0);
    assert_eq!(criterion(&room, "ceiling_height")["ok"], false);
    assert_eq!(room["ok"], false);
}
