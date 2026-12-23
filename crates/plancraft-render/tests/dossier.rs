//! S11.4 : dossier acquéreur en un PDF (tableau « Vérification », REQ-01 à REQ-10).
//!
//! Projet de test : deux niveaux de deux pièces, murs existants avec une cloison démolie (deux
//! phases), trois lots, un descriptif, un rendu marqué IA et des diagnostics. Les textes sont lus
//! avec `pdftotext` (poppler) quand il est installé (job CI `pdf`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use hayro_syntax::Pdf;
use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::hd::{png_with_metadata, AiInvolvement};
use plancraft_render::Image;
use plancraft_rules::{Referential, BUILTIN_FILES};
use serde_json::{json, Value};

/// 2026-12-22 10:00 UTC, aléa compté, fichiers en mémoire.
struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_933_600_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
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
                path: path.into(),
                detail: String::new(),
            })
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

/// Référentiel embarqué, règle Carrez remise à « non vérifiée ».
fn unverified() -> Referential {
    let mut files: Vec<(String, String)> = BUILTIN_FILES
        .iter()
        .map(|(n, t)| (n.to_string(), t.to_string()))
        .collect();
    let f = files
        .iter_mut()
        .find(|(n, _)| n == "fr/surface.json")
        .unwrap();
    let mut v: Value = serde_json::from_str(&f.1).unwrap();
    for r in v["rules"].as_array_mut().unwrap() {
        if r["id"] == "fr.surface.carrez" {
            for ver in r["versions"].as_array_mut().unwrap() {
                let o = ver.as_object_mut().unwrap();
                o.insert("status".into(), json!("unverified"));
                o.remove("verified_on");
                o.remove("verified_by");
            }
        }
    }
    f.1 = v.to_string();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    Referential::from_files(&refs).unwrap()
}

struct T {
    reg: Registry<Workspace>,
    env: Arc<TestEnv>,
    ws: Workspace,
    doc: String,
}

fn render(ai: bool) -> Vec<u8> {
    let img = Image {
        width: 32,
        height: 18,
        rgba: [90, 140, 200, 255].repeat(32 * 18),
    };
    png_with_metadata(&img, ai.then_some((AiInvolvement::Generated, "test-model")))
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Mutex::new(BTreeMap::new()),
        });
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison Lefèvre", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, env, ws, doc }
    }

    fn file(&self, path: &str, bytes: Vec<u8>) {
        self.env.files.lock().unwrap().insert(path.into(), bytes);
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if input.get("doc").is_none() {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn pdf(&self, path: &str) -> Vec<u8> {
        self.env.files.lock().unwrap()[path].clone()
    }

    /// Murs d'un rectangle et cloison médiane sur un niveau ; rend les ids des murs.
    fn house(&mut self, level: &str) -> Vec<String> {
        let mut ids = Vec::new();
        let out = self.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]],
                   "closed": true, "thickness": 200}),
        );
        for w in out["wall_ids"].as_array().unwrap() {
            ids.push(w.as_str().unwrap().to_owned());
        }
        let out = self.ok(
            "wall.create",
            json!({"level_id": level, "points": [[4000, 100], [4000, 5900]], "thickness": 100}),
        );
        for w in out["wall_ids"].as_array().unwrap() {
            ids.push(w.as_str().unwrap().to_owned());
        }
        ids
    }

    fn rooms(&mut self, level: &str) -> Vec<String> {
        self.ok("room.list", json!({"level_id": level}))["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["room_id"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Projet complet : 2 niveaux, 2 phases, 3 lots, descriptif, diagnostics.
    fn complete(&mut self) {
        let l0 = self.ws.docs[&self.doc].project.levels[0].id.to_string();
        let l1 = self.ok(
            "level.create",
            json!({"name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut walls = self.house(&l0);
        walls.extend(self.house(&l1));
        self.ok(
            "phase.set",
            json!({"object_ids": walls, "created": "existing"}),
        );
        let r0 = self.rooms(&l0);
        let r1 = self.rooms(&l1);
        assert_eq!((r0.len(), r1.len()), (2, 2), "deux pièces par niveau");
        for (n, rooms) in [
            ("1", vec![r0[0].clone()]),
            ("2", vec![r0[1].clone()]),
            ("3", r1.clone()),
        ] {
            let lot = self.ok("lot.create", json!({"number": n, "kind": "dwelling"}))["lot_id"]
                .as_str()
                .unwrap()
                .to_owned();
            self.ok(
                "lot.assign_rooms",
                json!({"lot_id": lot, "room_ids": rooms}),
            );
        }
        self.ok("description.generate", json!({}));
        self.ok(
            "diagnostic.add",
            json!({"type": "dpe", "date": "2019-05-02"}),
        );
        self.ok(
            "diagnostic.add",
            json!({"type": "electrical", "date": "2025-01-10"}),
        );
        self.file("/rendus/salon.png", render(true));
        self.file("/rendus/facade.png", render(false));
    }
}

fn pdf_text(bytes: &[u8], name: &str, page: Option<usize>) -> Option<String> {
    let path = std::env::temp_dir().join(format!("plancraft-s11-4-{name}.pdf"));
    std::fs::write(&path, bytes).unwrap();
    let mut cmd = std::process::Command::new("pdftotext");
    cmd.args(["-enc", "UTF-8"]);
    if let Some(p) = page {
        cmd.args(["-f", &p.to_string(), "-l", &p.to_string()]);
    }
    cmd.arg(&path)
        .arg("-")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Texte sans espaces : `pdftotext` peut couper un mot en deux à cause du placement des glyphes.
fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// REQ-01, REQ-03, REQ-08 : un PDF, 4 plans (2 niveaux × 2 phases), sommaire et signets.
#[test]
fn req01_req03_req08_dossier_complet() {
    let mut t = T::new();
    t.complete();
    let out = t.ok(
        "dossier.generate",
        json!({"path": "/dossier.pdf", "renders": ["/rendus/salon.png", "/rendus/facade.png"]}),
    );
    let bytes = t.pdf("/dossier.pdf");
    let pdf = Pdf::new(bytes.clone()).unwrap();
    assert_eq!(pdf.pages().len(), out["pages"].as_u64().unwrap() as usize);
    assert!(
        out["missing_sections"].as_array().unwrap().is_empty(),
        "{out}"
    );
    // Garde, sommaire, 4 plans (A4 paysage), surfaces, descriptif, 2 visuels, diagnostics.
    let landscape = pdf
        .pages()
        .iter()
        .filter(|p| {
            let r = p.media_box();
            r.width() > r.height()
        })
        .count();
    assert_eq!(landscape, 4, "plans existant et projeté des deux niveaux");
    // Signets PDF.
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("/Outlines"), "signets absents");
    if let Some(text) = pdf_text(&bytes, "complet", Some(2)) {
        let s = squash(&text);
        for want in [
            "Sommaire",
            "Plans",
            "Surfacesparlot",
            "Descriptifdestravaux",
            "Visuels",
            "Diagnostics",
        ] {
            assert!(s.contains(want), "{want} absent du sommaire : {text}");
        }
    }
}

/// REQ-02 : page de garde avec titre, adresse, visuel et date.
#[test]
fn req02_page_de_garde() {
    let mut t = T::new();
    t.complete();
    t.ok(
        "project.set_info",
        json!({"site_address": {"lines": ["12 rue des Tilleuls"], "postal_code": "21000", "city": "Dijon"}}),
    );
    t.ok(
        "dossier.generate",
        json!({"path": "/garde.pdf", "renders": ["/rendus/facade.png"]}),
    );
    let bytes = t.pdf("/garde.pdf");
    if let Some(text) = pdf_text(&bytes, "garde", Some(1)) {
        let s = squash(&text);
        for want in [
            "Dossieracquéreur",
            "MaisonLefèvre",
            "12ruedesTilleuls",
            "21000Dijon",
            "2026-12-22",
        ] {
            assert!(s.contains(want), "{want} absent : {text}");
        }
    }
}

/// REQ-04, REQ-10 : tableau des surfaces à 3 lots, règles citées, Carrez non vérifiée signalée.
#[test]
fn req04_req10_surfaces_par_lot() {
    let mut t = T::new();
    t.complete();
    t.ws.set_referential(unverified());
    let out = t.ok(
        "dossier.generate",
        json!({"path": "/surfaces.pdf", "sections": ["surfaces"]}),
    );
    let w = out["warnings"].as_array().unwrap();
    assert!(
        w.iter()
            .any(|x| x["code"] == "rule_unverified" && x["rule_id"] == "fr.surface.carrez"),
        "{out}"
    );
    let bytes = t.pdf("/surfaces.pdf");
    if let Some(text) = pdf_text(&bytes, "surfaces", None) {
        let s = squash(&text);
        for want in [
            "Lot1",
            "Lot2",
            "Lot3",
            "R156-1",
            "fr.surface.habitable",
            "fr.surface.carrez",
        ] {
            assert!(s.contains(want), "{want} absent : {text}");
        }
        assert!(
            s.contains("n'apasencoreétévérifiée"),
            "note Carrez : {text}"
        );
        assert!(!s.contains("Ensembledubien"), "{text}");
    }
    // Lots choisis : un seul.
    let lot = t.ws.docs[&t.doc].project.lots[2].id.to_string();
    t.ok(
        "dossier.generate",
        json!({"path": "/lot3.pdf", "sections": ["surfaces"], "lot_ids": [lot]}),
    );
    if let Some(text) = pdf_text(&t.pdf("/lot3.pdf"), "lot3", None) {
        let s = squash(&text);
        assert!(s.contains("Lot3") && !s.contains("Lot1"), "{text}");
    }
}

/// REQ-04 : la surface Carrez du dossier est celle de l'attestation (S05.6) : aucune pour un lot de
/// stationnement ni pour un lot sous la surface minimale.
#[test]
fn req04_carrez_comme_l_attestation() {
    let mut t = T::new();
    t.complete();
    let lots: Vec<String> = t.ws.docs[&t.doc]
        .project
        .lots
        .iter()
        .map(|l| l.id.to_string())
        .collect();
    t.ok("lot.update", json!({"lot_id": lots[1], "kind": "parking"}));
    let report = t.ok("carrez.report", json!({}));
    let m2 = |i: usize| report["lots"][i]["total_m2"].as_f64().unwrap();
    assert!(m2(0) > 8.0 && m2(1) == 0.0);
    for (i, lot) in lots.iter().enumerate().take(2) {
        let path = format!("/carrez{i}.pdf");
        t.ok(
            "dossier.generate",
            json!({"path": path, "sections": ["surfaces"], "lot_ids": [lot]}),
        );
        if let Some(text) = pdf_text(&t.pdf(&path), &format!("carrez{i}"), None) {
            let shown = format!("{:.2}", m2(0)).replace('.', ",");
            // Habitable, Carrez et surface au sol sont égales ici : la valeur trois fois avec
            // Carrez, deux fois sans.
            let n = squash(&text).matches(&shown).count();
            assert_eq!(n, if i == 0 { 3 } else { 2 }, "{text}");
        }
    }
}

/// REQ-05 : le descriptif des travaux figure dans le dossier.
#[test]
fn req05_descriptif() {
    let mut t = T::new();
    t.complete();
    t.ok(
        "dossier.generate",
        json!({"path": "/desc.pdf", "sections": ["description"]}),
    );
    if let Some(text) = pdf_text(&t.pdf("/desc.pdf"), "desc", None) {
        assert!(squash(&text).contains("Descriptifdestravaux"), "{text}");
        assert!(text.contains("Étage"), "niveau du descriptif : {text}");
    }
}

/// REQ-06 : un visuel marqué IA porte une mention visible ; un rendu du moteur non.
#[test]
fn req06_mention_ia() {
    let mut t = T::new();
    t.complete();
    let out = t.ok(
        "dossier.generate",
        json!({"path": "/ia.pdf", "sections": ["renders"], "renders": ["/rendus/salon.png"]}),
    );
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "ai_generated_render"));
    if let Some(text) = pdf_text(&t.pdf("/ia.pdf"), "ia", None) {
        assert!(
            squash(&text).contains("Imagegénéréeouretouchéeparintelligenceartificielle"),
            "{text}"
        );
    }
    let out = t.ok(
        "dossier.generate",
        json!({"path": "/moteur.pdf", "sections": ["renders"], "renders": ["/rendus/facade.png"]}),
    );
    assert!(out["warnings"].as_array().unwrap().is_empty(), "{out}");
    if let Some(text) = pdf_text(&t.pdf("/moteur.pdf"), "moteur", None) {
        assert!(
            !squash(&text).contains("intelligenceartificielle"),
            "{text}"
        );
    }
}

/// REQ-07 : diagnostics listés, DPE expiré signalé.
#[test]
fn req07_diagnostic_expire() {
    let mut t = T::new();
    t.complete();
    let out = t.ok(
        "dossier.generate",
        json!({"path": "/diag.pdf", "sections": ["diagnostics"]}),
    );
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "diagnostic_expired" && w["detail"] == "dpe"));
    if let Some(text) = pdf_text(&t.pdf("/diag.pdf"), "diag", None) {
        let s = squash(&text);
        assert!(s.contains("DPE") && s.contains("2019-05-02"), "{text}");
        assert!(s.contains("EXPIRÉ"), "{text}");
        assert!(s.contains("2028-01-10"), "électricité valable : {text}");
    }
}

/// REQ-09 : sections sans données omises et listées.
#[test]
fn req09_sections_manquantes() {
    let mut t = T::new();
    let out = t.ok("dossier.generate", json!({"path": "/vide.pdf"}));
    let missing: Vec<&str> = out["missing_sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert_eq!(
        missing,
        ["plans", "surfaces", "description", "renders", "diagnostics"]
    );
    // Garde et sommaire seulement.
    assert_eq!(out["pages"], 2);
    // Projet complet sans diagnostics : seule la section diagnostics manque.
    let mut t = T::new();
    t.complete();
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .project
        .diagnostics
        .clear();
    let out = t.ok("dossier.generate", json!({"path": "/sans-diag.pdf"}));
    assert_eq!(out["missing_sections"], json!(["renders", "diagnostics"]));
}

/// Erreurs : modèle inconnu, visuel absent, projet inchangé.
#[test]
fn erreurs_et_lecture_seule() {
    let mut t = T::new();
    t.complete();
    let before = serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap();
    let e = t
        .run(
            "dossier.generate",
            json!({"path": "/x.pdf", "template_id": "luxe"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "template_not_found");
    let e = t
        .run(
            "dossier.generate",
            json!({"path": "/x.pdf", "renders": ["/absent.png"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
    t.ok("dossier.generate", json!({"path": "/x.pdf"}));
    assert_eq!(
        serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap(),
        before,
        "projet inchangé"
    );
}
