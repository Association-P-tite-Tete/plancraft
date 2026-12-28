//! S17.6 : export des métrés et des estimations en XLSX, ODS et CSV.

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::estimate::{BuildInput, EstimateBuild, EstimateGroupBy};
use plancraft_commands::spreadsheet::{eval, Cell};
use plancraft_commands::table_export::estimate_workbook;
use plancraft_commands::{registry, CommandError, Env, IoError, Query, Registry, Workspace};
use serde_json::{json, Value};

/// Environnement de test : fichiers en mémoire ; un dossier `/missing/` est introuvable.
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

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
}

impl T {
    /// Cloison de 4,40 × 2,50 m avec une porte (9,31 m² par couche, porte déduite) et le plancher
    /// du niveau ; prix au projet : cloison 32 € (TVA 10 %),
    /// porte 250 € (TVA 20 %).
    fn new() -> Self {
        let env = Arc::new(TestEnv::default());
        let reg = registry();
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut t = Self { reg, ws, env, doc };
        let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
        let wall = t.ok(
            "partition.create",
            json!({"level_id": level, "points": [[0, 0], [4400, 0]], "closed": false,
                   "height": 2500}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        t.ok(
            "door.place",
            json!({"wall_id": wall, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
        );
        t.ok(
            "pricebook.set",
            json!({"scope": "project", "code": "CLO", "label": "Placo BA13", "unit": "m2",
                   "unit_price_cents": 3200, "vat_rate": 10, "category": "partition"}),
        );
        t.ok(
            "pricebook.set",
            json!({"scope": "project", "code": "PORTE", "label": "Bloc-porte", "unit": "u",
                   "unit_price_cents": 25000, "vat_rate": 20, "category": "door"}),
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

    fn file(&self, path: &str) -> Vec<u8> {
        let bytes = self.env.files.lock().unwrap()[path].clone();
        // Copie pour une relecture manuelle dans un tableur (REQ-09).
        if let Ok(dir) = std::env::var("PLANCRAFT_EXPORT_DIR") {
            std::fs::write(format!("{dir}/{}", path.trim_start_matches('/')), &bytes).unwrap();
        }
        bytes
    }
}

fn entry(zip_bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn csv_text(bytes: &[u8]) -> String {
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "BOM UTF-8");
    String::from_utf8(bytes[3..].to_vec()).unwrap()
}

#[test]
fn req01_xlsx_une_feuille_par_groupe_et_synthese() {
    let mut t = T::new();
    let out = t.ok(
        "estimate.export",
        json!({"path": "/estimation.xlsx", "format": "xlsx", "group_by": ["trade"]}),
    );
    assert_eq!(
        out["sheets"],
        json!(["Plâtrerie", "Menuiserie", "Gros œuvre", "Synthèse"])
    );
    assert_eq!(out["path"], "/estimation.xlsx");
    let rows = out["rows"].as_u64().unwrap();
    assert!(rows >= 2);
    let x = t.file("/estimation.xlsx");
    let wb = entry(&x, "xl/workbook.xml");
    assert!(wb.contains("name=\"Plâtrerie\"") && wb.contains("name=\"Synthèse\""));
    assert!(wb.contains("fullCalcOnLoad=\"1\""));
    assert!(entry(&x, "[Content_Types].xml").contains("/xl/worksheets/sheet4.xml"));
    // Sans regroupement : une feuille de lignes et la synthèse.
    let out = t.ok(
        "estimate.export",
        json!({"path": "/e.xlsx", "format": "xlsx"}),
    );
    assert_eq!(out["sheets"], json!(["Estimation", "Synthèse"]));
}

#[test]
fn req02_csv_localise() {
    let mut t = T::new();
    t.ok(
        "estimate.export",
        json!({"path": "/e.csv", "format": "csv"}),
    );
    let text = csv_text(&t.file("/e.csv"));
    let lines: Vec<&str> = text.split("\r\n").filter(|l| !l.is_empty()).collect();
    assert!(lines[0].starts_with("Code;Libellé;Lot;Phase;Pièce;Quantité;Unité;"));
    let placo = lines.iter().find(|l| l.starts_with("CLO;")).unwrap();
    assert!(
        placo.contains(";9,31;m²;32,00;0,00;297,92;10,00"),
        "{placo}"
    );
    // Anglais : virgule et point décimal.
    t.ok(
        "estimate.export",
        json!({"path": "/e-en.csv", "format": "csv", "locale": "en-GB"}),
    );
    let text = csv_text(&t.file("/e-en.csv"));
    assert!(text.starts_with("Code,Description,Trade,"));
    assert!(text.contains(",9.31,m²,32.00,0.00,297.92,10.00"));
}

#[test]
fn req03_metres_sans_prix() {
    let mut t = T::new();
    let out = t.ok("takeoff.export", json!({"path": "/m.csv", "format": "csv"}));
    let text = csv_text(&t.file("/m.csv"));
    let header = text.lines().next().unwrap();
    assert_eq!(header, "Libellé;Lot;Phase;Pièce;Niveau;Quantité;Unité");
    assert!(!text.contains("32,00") && !text.contains("Prix"));
    assert!(out.get("sheets").is_none());
    assert!(out["rows"].as_u64().unwrap() >= 2);
    // Classeur par lot de travaux.
    let out = t.ok(
        "takeoff.export",
        json!({"path": "/m.xlsx", "format": "xlsx", "group_by": ["trade"]}),
    );
    assert_eq!(
        out["sheets"],
        json!(["Plâtrerie", "Menuiserie", "Gros œuvre"])
    );
    let sheet = entry(&t.file("/m.xlsx"), "xl/worksheets/sheet1.xml");
    assert!(!sheet.contains("<f>"));
}

#[test]
fn req04_nombres_avec_format() {
    let mut t = T::new();
    t.ok(
        "estimate.export",
        json!({"path": "/e.xlsx", "format": "xlsx", "group_by": ["trade"]}),
    );
    let x = t.file("/e.xlsx");
    let sheet = entry(&x, "xl/worksheets/sheet1.xml");
    // Quantité : nombre (pas de t="inlineStr"), format à deux décimales (style 2).
    assert!(
        sheet.contains("<c r=\"F2\" s=\"2\"><v>9.31</v></c>"),
        "{sheet}"
    );
    // Prix unitaire en euros, format monétaire (style 5) ; marge et TVA en pourcentage (7).
    assert!(sheet.contains("<c r=\"H2\" s=\"5\"><v>32</v></c>"));
    assert!(sheet.contains("<c r=\"I2\" s=\"7\"><v>0</v></c>"));
    assert!(sheet.contains("<c r=\"K2\" s=\"7\"><v>0.1</v></c>"));
    let styles = entry(&x, "xl/styles.xml");
    assert!(styles.contains("formatCode=\"0.00\"") && styles.contains("formatCode=\"0.00%\""));
}

#[test]
fn req05_formules_redonnent_les_totaux() {
    let mut t = T::new();
    let est = EstimateBuild
        .run(
            BuildInput {
                doc: t.doc.clone(),
                margin_pct: Some(15.0),
                overrides: Vec::new(),
                group_by: Vec::new(),
                locale: None,
            },
            &t.ws,
        )
        .unwrap();
    let p = &t.ws.docs[&t.doc].project;
    let wb = estimate_workbook(
        p,
        "fr",
        &est.lines,
        &[EstimateGroupBy::Trade, EstimateGroupBy::Phase],
    );
    // Chaque formule, recalculée depuis les cellules, redonne la valeur du logiciel.
    let mut formulas = 0;
    for (s, sheet) in wb.sheets.iter().enumerate() {
        for row in &sheet.rows {
            for cell in row {
                if let Cell::Formula(e, v, _) = cell {
                    formulas += 1;
                    assert!((eval(&wb, s, e) - v).abs() < 1e-9, "{e:?} : {v}");
                }
            }
        }
    }
    assert!(formulas >= 8);
    let summary = wb.sheets.last().unwrap();
    let ttc = summary.rows.last().unwrap();
    let Cell::Formula(e, _, _) = &ttc[1] else {
        panic!("TTC en formule")
    };
    let n = wb.sheets.len() - 1;
    assert!((eval(&wb, n, e) - est.totals.ttc_cents as f64 / 100.0).abs() < 1e-9);
    // Écriture des formules dans chaque format.
    t.ok(
        "estimate.export",
        json!({"path": "/e.xlsx", "format": "xlsx", "group_by": ["trade"], "margin_pct": 15}),
    );
    let sheet = entry(&t.file("/e.xlsx"), "xl/worksheets/sheet1.xml");
    assert!(
        sheet.contains("<f>ROUND(F2*H2*(1+I2),2)</f><v>342.61</v>"),
        "{sheet}"
    );
    let summary = entry(&t.file("/e.xlsx"), "xl/worksheets/sheet4.xml");
    assert!(
        summary.contains("SUMIF(&apos;Plâtrerie&apos;!K2:K"),
        "{summary}"
    );
}

#[test]
fn req06_colonnes() {
    let mut t = T::new();
    t.ok(
        "estimate.export",
        json!({"path": "/e.csv", "format": "csv"}),
    );
    let text = csv_text(&t.file("/e.csv"));
    let header: Vec<&str> = text.lines().next().unwrap().split(';').collect();
    assert_eq!(
        &header[..10],
        [
            "Code",
            "Libellé",
            "Lot",
            "Phase",
            "Pièce",
            "Quantité",
            "Unité",
            "Prix unitaire HT",
            "Marge",
            "Total HT"
        ]
    );
    // Puis le taux de TVA, qui sert aux totaux par taux de la synthèse.
    assert_eq!(header[10], "TVA");
}

#[test]
fn req07_libelles_dans_la_langue() {
    let mut t = T::new();
    let out = t.ok(
        "estimate.export",
        json!({"path": "/e.xlsx", "format": "xlsx", "group_by": ["trade"], "locale": "en"}),
    );
    assert_eq!(
        out["sheets"],
        json!(["Drywall", "Joinery", "Structural work", "Summary"])
    );
    let sheet = entry(&t.file("/e.xlsx"), "xl/worksheets/sheet1.xml");
    assert!(sheet.contains(">Description<") && sheet.contains(">Net total<"));
    // Langue des documents du projet par défaut.
    t.ws.docs.get_mut(&t.doc).unwrap().project.language = "en-US".into();
    let out = t.ok(
        "takeoff.export",
        json!({"path": "/m.xlsx", "format": "xlsx"}),
    );
    assert_eq!(out["sheets"], json!(["Takeoff"]));
}

#[test]
fn req08_chemin_invalide() {
    let mut t = T::new();
    for (cmd, path) in [
        ("estimate.export", "/missing/e.xlsx"),
        ("takeoff.export", "/missing/m.csv"),
    ] {
        let e = t
            .run(cmd, json!({"path": path, "format": "xlsx"}))
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("write_failed", "/path")
        );
        assert_eq!(e.params["path"], path);
    }
}

#[test]
fn req10_ods_memes_feuilles() {
    let mut t = T::new();
    let x = t.ok(
        "estimate.export",
        json!({"path": "/e.xlsx", "format": "xlsx", "group_by": ["trade"]}),
    );
    let o = t.ok(
        "estimate.export",
        json!({"path": "/e.ods", "format": "ods", "group_by": ["trade"]}),
    );
    assert_eq!(x["sheets"], o["sheets"]);
    assert_eq!(x["rows"], o["rows"]);
    let bytes = t.file("/e.ods");
    // Type MIME en premier, non compressé.
    assert_eq!(&bytes[30..38], b"mimetype");
    assert!(String::from_utf8_lossy(&bytes[38..90])
        .starts_with("application/vnd.oasis.opendocument.spreadsheet"));
    let content = entry(&bytes, "content.xml");
    for name in ["Plâtrerie", "Menuiserie", "Gros œuvre", "Synthèse"] {
        assert!(content.contains(&format!("table:name=\"{name}\"")));
    }
    assert!(content.contains("table:formula=\"of:=ROUND([.F2]*[.H2]*(1+[.I2]);2)\""));
    assert!(content.contains("office:value-type=\"currency\""));
    assert!(content.contains("of:=SUM([.J2:.J"));
    // Métrés en ODS.
    let m = t.ok(
        "takeoff.export",
        json!({"path": "/m.ods", "format": "ods", "group_by": ["phase"]}),
    );
    assert_eq!(m["sheets"], json!(["Neuf"]));
}
