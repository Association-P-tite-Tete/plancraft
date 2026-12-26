//! Ticket #570 : `rules.check` évalue vraiment les règles françaises contrôlables et dit ce qui
//! n'a pas été vérifié.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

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
}

impl T {
    fn open(command: &str, input: Value) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg.execute(command, input, &mut ws).unwrap().output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
    }
    fn townhouse() -> Self {
        Self::open("sample.open", json!({"sample": "townhouse"}))
    }
    fn run(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    fn check(&mut self, profile: &str) -> Value {
        self.run("project.regulatory.set", json!({ "profile": profile }));
        self.run("rules.check", json!({}))
    }
}

/// Le défaut du ticket : la maison de ville s'ouvrait sans aucun écart, sans rien dire.
#[test]
fn maison_de_ville_dit_ce_qui_est_evalue() {
    let mut t = T::townhouse();
    for profile in ["rental", "renovation", "new_own", "new_sale"] {
        let out = t.check(profile);
        assert!(
            out["evaluated"].as_array().is_some_and(|e| !e.is_empty()),
            "{profile} : {out}"
        );
    }
}

impl T {
    /// Maison française vide, avec un étage : `(doc, rez-de-chaussée, étage)`.
    fn house() -> (Self, String, String) {
        let mut t = Self::open("project.new", json!({"name": "Maison", "country": "FR"}));
        let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
        t.run(
            "level.update",
            json!({"level_id": l0, "storey_height": 2720}),
        );
        let up = t.run(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        (t, l0, up)
    }
    fn walls(&mut self, level: &str, w: i32, h: i32) -> Vec<String> {
        self.run(
            "wall.create",
            json!({"level_id": level, "points": [[-100, -100], [w + 100, -100], [w + 100, h + 100], [-100, h + 100]], "closed": true, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_str().unwrap().to_owned())
            .collect()
    }
    fn window(&mut self, wall: &str, sill: i32) -> String {
        self.run(
            "window.place",
            json!({"wall_id": wall, "kind": "double", "offset": 1000, "width": 1000, "height": 1200, "sill": sill}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

/// Écarts d'une règle : `(objet, propriété, valeur, limite, gravité)`.
fn of(out: &Value, rule: &str) -> Vec<(String, String, f64, f64, String)> {
    out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == rule)
        .map(|f| {
            (
                f["object_ids"][0].as_str().unwrap().to_owned(),
                f["values"]["property"].as_str().unwrap().to_owned(),
                f["values"]["value"].as_f64().unwrap(),
                f["values"]["limit"].as_f64().unwrap(),
                f["severity"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn objects(out: &Value, rule: &str) -> Option<u64> {
    out["evaluated"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule_id"] == rule)
        .map(|r| r["objects"].as_u64().unwrap())
}

fn codes(out: &Value) -> Vec<&str> {
    out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect()
}

const STAIR: &str = "fr.stairs.new_dwelling";
const WINDOW: &str = "fr.safety.window_guard";
const RAILING: &str = "fr.safety.guardrail_height";
const DECENCE: &str = "fr.decence.main_room";

/// Escalier non conforme d'un logement neuf vendu ; la règle ne vise ni la rénovation ni la maison
/// construite pour soi.
#[test]
fn escalier_de_logement_neuf() {
    let (mut t, l0, up) = T::house();
    let id = t.run(
        "stair.create",
        json!({"from_level_id": l0, "to_level_id": up, "shape": "straight", "origin": [1000, 500], "direction_deg": 0, "width": 790, "risers": 14, "going": 230}),
    )["stair_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let found = of(&t.check("new_sale"), STAIR);
    let riser = 2720.0 / 14.0;
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.iter().all(|f| f.0 == id && f.4 == "error"));
    for (property, value, limit) in [
        ("clear_width", 790.0, 800.0),
        ("riser_height", riser, 180.0),
        ("going", 230.0, 240.0),
    ] {
        assert!(
            found
                .iter()
                .any(|f| f.1 == property && (f.2 - value).abs() < 1e-6 && f.3 == limit),
            "{property} : {found:?}"
        );
    }
    for profile in ["new_own", "renovation", "rental"] {
        assert_eq!(objects(&t.check(profile), STAIR), None, "{profile}");
    }
    // Corrigé : aux seuils, plus d'écart, et la règle a bien été comparée.
    t.run(
        "stair.update",
        json!({"stair_id": id, "width": 800, "risers": 16, "going": 240}),
    );
    let out = t.check("new_sale");
    assert_eq!(of(&out, STAIR), []);
    assert_eq!(objects(&out, STAIR), Some(1));
}

/// Sans profil, la règle du neuf vendu sert aussi : `checks.run` dit pourquoi, le profil l'enlève.
#[test]
fn sans_profil_annonce() {
    let mut t = T::townhouse();
    t.run("project.regulatory.set", json!({ "profile": null }));
    // Avertissements généraux ; ceux repris d'un contrôle ont une `source`.
    let general = |out: &Value| -> Vec<String> {
        out["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["source"].is_null())
            .map(|w| w["code"].as_str().unwrap().to_owned())
            .collect()
    };
    let out = t.run("checks.run", json!({}));
    assert_eq!(general(&out), ["profile_missing"]);
    assert!(!of_rule(&out, STAIR).is_empty());
    t.run("project.regulatory.set", json!({ "profile": "renovation" }));
    let out = t.run("checks.run", json!({}));
    assert!(general(&out).is_empty(), "{out}");
    assert!(of_rule(&out, STAIR).is_empty());
}

fn of_rule<'a>(out: &'a Value, rule: &str) -> Vec<&'a Value> {
    out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == rule)
        .collect()
}

/// Fenêtre basse : à l'étage seulement, et si rien ne la sépare du vide.
#[test]
fn fenetre_basse_a_l_etage() {
    let (mut t, l0, up) = T::house();
    let low = t.walls(&l0, 6000, 4000);
    let high = t.walls(&up, 6000, 4000);
    t.window(&low[0], 400);
    let w = t.window(&high[0], 400);
    t.window(&high[1], 900);
    let out = t.check("renovation");
    assert_eq!(
        of(&out, WINDOW),
        [(w, "sill".into(), 400.0, 900.0, "warning".into())]
    );
    assert_eq!(objects(&out, WINDOW), Some(2));
    let f = out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == WINDOW)
        .unwrap();
    assert_eq!(f["message_key"], "finding-low-window");
}

/// Le garde-corps doit protéger cette fenêtre : à la fenêtre même, ou au bord d'un balcon dessiné
/// devant elle, sur toute sa largeur, à la hauteur de la règle.
#[test]
fn garde_corps_qui_protege_la_fenetre() {
    // Fenêtre basse de x = 900 à 1900 sur le mur dont la face extérieure est à y = -200.
    let flagged = |rail: Value, height: i32, balcony: Option<Value>| {
        let (mut t, _, up) = T::house();
        let walls = t.walls(&up, 6000, 4000);
        t.window(&walls[0], 400);
        if let Some(polygon) = balcony {
            t.run("slab.create", json!({"level_id": up, "polygon": polygon}));
        }
        t.run(
            "railing.create",
            json!({"level_id": up, "points": rail, "kind": "guard", "height_mm": height, "infill": {"type": "panel"}}),
        );
        !of(&t.check("renovation"), WINDOW).is_empty()
    };
    let balcony = || Some(json!([[0, -200], [3000, -200], [3000, -1400], [0, -1400]]));
    let edge = || json!([[0, -200], [0, -1400], [3000, -1400], [3000, -200]]);
    // Au bord du balcon, et à la fenêtre même.
    assert!(!flagged(edge(), 1000, balcony()));
    assert!(!flagged(json!([[850, -250], [1950, -250]]), 1000, None));
    // De l'autre côté du vide : à 15 m, ou à 1,20 m sans plancher entre les deux.
    assert!(flagged(json!([[0, -15200], [3000, -15200]]), 1000, None));
    assert!(flagged(edge(), 1000, None));
    // Balcon présent, mais garde-corps bien au-delà.
    assert!(flagged(
        json!([[0, -15200], [3000, -15200]]),
        1000,
        balcony()
    ));
    // Trop bas ; trop court.
    assert!(flagged(edge(), 900, balcony()));
    assert!(flagged(json!([[850, -250], [1950, -250]]), 900, None));
    assert!(flagged(json!([[1200, -250], [1600, -250]]), 1000, None));
    assert!(flagged(
        json!([[1200, -1400], [3000, -1400]]),
        1000,
        balcony()
    ));
}

/// Un autre mur entre la fenêtre et le garde-corps : celui-ci ne la protège pas. Mur sans pièce
/// autour : le côté extérieur est inconnu, seul un garde-corps à la fenêtre même compte.
#[test]
fn garde_corps_derriere_un_mur_ou_mur_sans_piece() {
    let balcony = json!([[0, -200], [3000, -200], [3000, -1400], [0, -1400]]);
    let guard = |t: &mut T, up: &str, y: i32| {
        t.run(
            "railing.create",
            json!({"level_id": up, "points": [[0, y], [3000, y]], "kind": "guard", "height_mm": 1000, "infill": {"type": "panel"}}),
        );
    };
    let flagged = |t: &mut T| !of(&t.check("renovation"), WINDOW).is_empty();
    let wall = |t: &mut T, up: &str, y: i32| {
        t.run(
            "wall.create",
            json!({"level_id": up, "points": [[-100, y], [6100, y]], "thickness": 200}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned()
    };

    let (mut t, _, up) = T::house();
    let walls = t.walls(&up, 6000, 4000);
    t.window(&walls[0], 400);
    t.run("slab.create", json!({"level_id": up, "polygon": balcony}));
    guard(&mut t, &up, -1400);
    assert!(!flagged(&mut t));
    wall(&mut t, &up, -800);
    assert!(flagged(&mut t));

    let (mut t, _, up) = T::house();
    let alone = wall(&mut t, &up, -100);
    t.window(&alone, 400);
    t.run("slab.create", json!({"level_id": up, "polygon": balcony}));
    guard(&mut t, &up, -1400);
    assert!(flagged(&mut t));
    guard(&mut t, &up, -250);
    assert!(!flagged(&mut t));
}

/// Projet sans pays : ses conseils ne passent pas pour un contrôle réglementaire.
#[test]
fn sans_pays_annonce_par_checks_run() {
    let mut t = T::open("project.new", json!({"name": "Essai", "country": "ZZ"}));
    let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let walls = t.walls(&l0, 6000, 4000);
    t.run(
        "door.place",
        json!({"wall_id": walls[0], "kind": "swing", "offset": 1000, "width": 930, "height": 2040}),
    );
    for profile in [Value::Null, json!("rental")] {
        t.run("project.regulatory.set", json!({ "profile": profile }));
        let out = t.run("checks.run", json!({}));
        let compared = out["rules"]["evaluated"].as_array().unwrap();
        assert!(compared.iter().any(|r| r["objects"] != 0), "{out}");
        assert_eq!(codes(&out), ["no_regulatory_check"]);
        assert_eq!(out["warnings"][0]["jurisdiction"], "ZZ");
    }
}

/// Une règle écartée par le profil est nommée, avec ce que la location laisse sans contrôle.
#[test]
fn regles_hors_profil_listees() {
    let mut t = T::townhouse();
    let mut outside = |profile: &str| {
        let out = t.check(profile);
        assert_eq!(
            t.run("checks.run", json!({}))["rules"]["out_of_profile"],
            out["out_of_profile"]
        );
        out["out_of_profile"].clone()
    };
    let stair = json!({"rule_id": STAIR, "status": "verified", "profiles": ["new_sale"]});
    let decence = json!({"rule_id": DECENCE, "status": "verified", "profiles": ["rental"]});
    assert_eq!(outside("renovation"), json!([decence, stair]));
    assert_eq!(outside("new_sale"), json!([decence]));
    let mut rental = stair;
    rental["note_key"] = "checks-new-rental-not-checked".into();
    assert_eq!(outside("rental"), json!([rental]));
}

/// Garde-corps trop bas : à l'étage ; rien au rez-de-chaussée, rien pour une clôture.
#[test]
fn garde_corps_d_etage() {
    let (mut t, l0, up) = T::house();
    let mut rail = |level: &str, kind: &str, h: i32| {
        t.run(
            "railing.create",
            json!({"level_id": level, "points": [[0, 0], [3000, 0]], "kind": kind, "height_mm": h, "infill": {"type": "panel"}}),
        )["railing_id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    rail(&l0, "guard", 900);
    rail(&up, "fence", 900);
    rail(&up, "guard", 1000);
    let id = rail(&up, "guard", 900);
    let out = t.check("new_own");
    assert_eq!(
        of(&out, RAILING),
        [(id.clone(), "height".into(), 900.0, 1000.0, "error".into())]
    );
    let f = of_rule(&out, RAILING)[0];
    assert_eq!(f["message_key"], "finding-low-guardrail");
    // Même règle, même dessin : même gravité que `railing.check`.
    let own = t.run("railing.check", json!({"railing_id": id}));
    assert_eq!(of_rule(&own, RAILING)[0]["severity"], f["severity"]);
    assert_eq!(objects(&out, RAILING), Some(2));
}

/// Location sans pièce principale assez grande : l'écart de `decency.check` est dans `rules.check`.
#[test]
fn logement_loue_trop_petit() {
    let (mut t, l0, _) = T::house();
    t.walls(&l0, 2800, 2500);
    let out = t.check("rental");
    let found = of(&out, DECENCE);
    assert_eq!(found.len(), 1, "{out}");
    assert_eq!(found[0].1, "main_room_area");
    assert!((found[0].2 - 7.0).abs() < 1e-3);
    assert_eq!((found[0].3, found[0].4.as_str()), (9.0, "error"));
    assert_eq!(objects(&out, DECENCE), Some(1));
    // Hors location, la règle ne s'applique pas.
    assert_eq!(objects(&t.check("renovation"), DECENCE), None);
}

/// Rien à comparer : dit clairement, jamais un résultat vide muet.
#[test]
fn rien_d_evalue_est_annonce() {
    let mut t = T::open("project.new", json!({"name": "Vide", "country": "FR"}));
    let out = t.check("rental");
    assert_eq!(out["findings"], json!([]));
    assert_eq!(codes(&out), ["nothing_evaluated"]);
    assert_eq!(objects(&out, DECENCE), Some(0));
    let rest = out["not_evaluated"].as_array().unwrap();
    // Règle sans contrôle ici : son statut et la commande qui la contrôle.
    assert!(rest.contains(
        &json!({"rule_id": "fr.stairs.blondel", "status": "verified", "checked_by": "stair.check"})
    ));
    assert!(rest.contains(&json!({"rule_id": "fr.electrical.rooms", "status": "unverified", "checked_by": "elec.check"})));
    let run = t.run("checks.run", json!({}));
    assert_eq!(codes(&run), ["nothing_evaluated"]);
    assert_eq!(run["rules"]["not_evaluated"], out["not_evaluated"]);
    // Domaine sans règle contrôlable.
    let out = t.run("rules.check", json!({"domains": ["electrical"]}));
    assert_eq!(codes(&out), ["nothing_evaluated"]);
    assert_eq!(out["evaluated"], json!([]));
    assert_eq!(out["not_evaluated"].as_array().unwrap().len(), 4);
    // Pays sans pack : aucune règle du tout.
    let mut t = T::open("project.new", json!({"name": "Haus", "country": "DE"}));
    let out = t.check("rental");
    assert_eq!(codes(&out), ["nothing_evaluated"]);
    assert_eq!(out["not_evaluated"], json!([]));
    assert_eq!(
        codes(&t.run("checks.run", json!({}))),
        ["no_regulatory_check"]
    );
    for lang in ["fr", "en"] {
        for key in ["warning-nothing-evaluated", "checks-nothing-evaluated"] {
            let s = plancraft_commands::i18n::translate(lang, key, &Default::default());
            assert!(s.len() > 30, "{lang} {key} : {s}");
        }
    }
}

/// Un objet démoli n'est pas contrôlé.
#[test]
fn fenetre_demolie_ignoree() {
    let (mut t, _, up) = T::house();
    let walls = t.walls(&up, 6000, 4000);
    let w = t.window(&walls[0], 400);
    assert_eq!(of(&t.check("renovation"), WINDOW).len(), 1);
    t.run(
        "phase.set",
        json!({"object_ids": [w], "created": "existing"}),
    );
    t.run("phase.demolish", json!({"object_ids": [w]}));
    assert_eq!(objects(&t.check("renovation"), WINDOW), Some(0));
}

/// `checked_by` nomme une commande qui existe ; chaque propriété contrôlée a un libellé.
#[test]
fn les_controles_des_packs_sont_joignables() {
    let names = registry().names();
    let refs = plancraft_rules::Referential::builtin();
    let mut checks = 0;
    for j in ["FR", "ZZ"] {
        for r in refs.pack(j).unwrap().rules() {
            if let Some(c) = &r.checked_by {
                assert!(names.contains(&c.as_str()), "{} : {c}", r.id);
            }
            for k in r.profile_notes.values() {
                let s = plancraft_commands::i18n::translate("fr", k, &Default::default());
                assert_ne!(&s, k, "{}", r.id);
            }
            for c in &r.check {
                checks += 1;
                let key = format!("finding-property-{}", c.property.replace('_', "-"));
                for k in std::iter::once(&key).chain(&c.message_key) {
                    let s = plancraft_commands::i18n::translate("fr", k, &Default::default());
                    assert_ne!(&s, k, "{}", r.id);
                }
            }
        }
    }
    assert!(checks >= 5);
}
