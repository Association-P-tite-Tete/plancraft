//! Test d'intégration de la story S23.3/REQ-04 : un projet sans pays porte la mention traduite
//! « aucune conformité réglementaire vérifiée » dans le cartouche de chaque feuille, donc dans
//! chaque document exporté (PDF, SVG, PNG, DXF des feuilles). Aucun rendu GPU.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::Object;
use hayro_syntax::Pdf;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::ProjectId;
use plancraft_render::command::registry;
use plancraft_render::pdf::{write, PdfOptions};
use plancraft_render::sheet::sheet_scene;
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_595_200_000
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
    sheet: String,
}

impl T {
    /// Projet avec une feuille A3 à cartouche `compact`, puis `locale` appliqué.
    fn new(locale: Option<Value>) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut t = Self {
            reg,
            ws,
            doc,
            sheet: String::new(),
        };
        t.sheet = t.ok(
            "sheet.create",
            json!({"name": "Plan RDC", "format": "A3", "orientation": "landscape"}),
        )["sheet_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let sheet = t.sheet.clone();
        t.ok(
            "titleblock.apply",
            json!({"titleblock_id": "compact", "sheet_ids": [sheet]}),
        );
        if let Some(l) = locale {
            t.ok("project.set_locale", l);
        }
        t
    }
    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    /// Textes posés sur la feuille (repères de texte de la scène).
    fn texts(&self) -> Vec<String> {
        let p = &self.ws.docs[&self.doc].project;
        let id: ProjectId = self.sheet.parse().unwrap();
        let sheet = p.sheets.iter().find(|s| s.id == id).unwrap();
        sheet_scene(p, sheet)
            .unwrap()
            .items
            .iter()
            .filter_map(|it| it.text.clone())
            .collect()
    }
    /// Nombre de textes écrits dans le PDF de la feuille.
    fn pdf_texts(&self) -> usize {
        let p = &self.ws.docs[&self.doc].project;
        let sheets: Vec<_> = p.sheets.iter().collect();
        let options = PdfOptions {
            image_dpi: 150,
            pdfa: false,
            title: p.name.clone(),
            author: None,
            subject: String::new(),
            language: p.language.clone(),
            date: [2026, 12, 18, 12, 0, 0],
            layers: false,
        };
        let bytes = write(p, &sheets, None, &options, &mut |_| Ok(())).unwrap();
        let pdf = Pdf::new(bytes).unwrap();
        let mut shown = 0;
        for o in pdf.objects() {
            if let Object::Stream(st) = o {
                let Ok(data) = st.decoded() else { continue };
                let mut ops = hayro_syntax::content::TypedIter::new(&data);
                while let Some(op) = ops.next() {
                    if matches!(
                        op,
                        TypedInstruction::ShowText(_) | TypedInstruction::ShowTexts(_)
                    ) {
                        shown += 1;
                    }
                }
            }
        }
        shown
    }
}

const FR: &str = "Aucune conformité réglementaire vérifiée";
const EN: &str = "No regulatory compliance checked";

#[test]
fn req04_mention_dans_le_cartouche_et_le_pdf() {
    let national = T::new(None);
    assert!(!national.texts().iter().any(|t| t == FR || t == EN));
    let none_fr = T::new(Some(json!({"jurisdiction": "none", "doc_language": "fr"})));
    assert!(
        none_fr.texts().iter().any(|t| t == FR),
        "{:?}",
        none_fr.texts()
    );
    // Mention traduite dans la langue des documents.
    let none_en = T::new(Some(json!({"jurisdiction": "none", "doc_language": "en"})));
    assert!(
        none_en.texts().iter().any(|t| t == EN),
        "{:?}",
        none_en.texts()
    );
    // Le cartouche résolu (sheet.list) la porte aussi.
    let mut t = none_fr;
    let sheets = t.ok("sheet.list", json!({}));
    assert_eq!(sheets["sheets"][0]["titleblock"]["notice"], FR, "{sheets}");
    // Le PDF écrit un texte de plus que celui du projet national.
    assert_eq!(t.pdf_texts(), national.pdf_texts() + 1);
}
