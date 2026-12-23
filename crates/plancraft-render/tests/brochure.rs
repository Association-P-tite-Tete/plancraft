//! S11.10 : brochure de visite (tableau « Vérification », REQ-01 à REQ-18, REQ-20, REQ-21).
//!
//! Projet de test : maison fictive de deux niveaux sur cave, meublée, avec terrain, réseaux et
//! deux phases (`fixtures/maison-visite.plancraft`). Les pages sont lues avant l'écriture du PDF ;
//! seuls les tests qui le disent calculent une image.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use hayro_syntax::Pdf;
use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_geom::Point;
use plancraft_model::Project;
use plancraft_render::command::registry;
use plancraft_render::dossier::cameras::{obstacles, CUT_PLAN};
use plancraft_render::dossier::options::{EnergyClass, Equipment, Length};
use plancraft_render::dossier::page::Item;
use plancraft_render::dossier::visit::{
    compose, place_labels, Brochure, Chosen, Label, Options, Source,
};
use plancraft_render::dossier::Section;
use plancraft_render::hd::{png_with_metadata, AiInvolvement};
use plancraft_render::Image;
use serde_json::{json, Value};

const HOUSE: &[u8] = include_bytes!("fixtures/maison-visite.plancraft");

/// 2026-12-22 10:00 UTC, fichiers et données de l'application en mémoire.
#[derive(Default)]
struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
    /// Images de brochure gardées.
    stored: AtomicU64,
}

fn missing(path: &str) -> IoError {
    IoError {
        code: "file_not_found",
        path: path.into(),
        detail: String::new(),
    }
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
        let files = self.files.lock().unwrap();
        files.get(path).cloned().ok_or_else(|| missing(path))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        let mut files = self.files.lock().unwrap();
        files.insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        let data = self.data.lock().unwrap();
        data.get(key).cloned().ok_or_else(|| missing(key))
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        if key.starts_with("renders/") {
            self.stored.fetch_add(1, Ordering::SeqCst);
        }
        let mut data = self.data.lock().unwrap();
        data.insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_list(&self, dir: &str) -> Result<Vec<(String, u64)>, IoError> {
        let data = self.data.lock().unwrap();
        Ok(data
            .keys()
            .filter(|k| k.starts_with(&format!("{dir}/")))
            .map(|k| (k.clone(), 0))
            .collect())
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.data.lock().unwrap().remove(key);
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    env: Arc<TestEnv>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn new() -> Self {
        let env = Arc::new(TestEnv::default());
        env.files
            .lock()
            .unwrap()
            .insert("maison.plancraft".into(), HOUSE.to_vec());
        let mut t = Self {
            reg: registry(),
            ws: Workspace::new(env.clone()),
            env,
            doc: String::new(),
        };
        let out = t.ok("project.open", json!({ "path": "maison.plancraft" }));
        t.doc = out["doc"].as_str().unwrap().to_owned();
        t
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if !self.doc.is_empty() {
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

    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }

    fn room(&self, name: &str) -> String {
        let mut rooms = self.project().levels.iter().flat_map(|l| &l.rooms);
        rooms.find(|r| r.name == name).unwrap().id.to_string()
    }

    fn compose(&self, o: &Options) -> Brochure {
        compose(self.project(), &self.ws, "fr", o)
    }

    fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.env.files.lock().unwrap().get(path).cloned()
    }
}

/// Texte d'une page sur une ligne, espaces ordinaires.
fn flat(s: &str) -> String {
    s.split(|c: char| c.is_whitespace() || c == '\u{a0}' || c == '\u{202f}')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn text(b: &Brochure, section: Section) -> String {
    let pages: Vec<String> = b
        .sheets
        .iter()
        .filter(|s| s.section == section)
        .map(|s| flat(&s.page.text_content()))
        .collect();
    pages.join(" ")
}

fn whole(b: &Brochure) -> String {
    let pages: Vec<String> = b
        .sheets
        .iter()
        .map(|s| flat(&s.page.text_content()))
        .collect();
    pages.join(" ")
}

fn sections(b: &Brochure) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for s in &b.sheets {
        if !out.contains(&s.section) {
            out.push(s.section);
        }
    }
    out
}

fn picture(ai: bool) -> Vec<u8> {
    let img = Image {
        width: 32,
        height: 18,
        rgba: [90, 140, 200, 255].repeat(32 * 18),
    };
    png_with_metadata(&img, ai.then_some((AiInvolvement::Generated, "test-model")))
}

#[test]
fn req01_req16_pdf_a4_portrait_sans_les_rubriques_vides() {
    let mut t = T::new();
    let out = t.ok(
        "dossier.generate",
        json!({
            "template_id": "visit", "path": "b.pdf",
            "sections": ["site", "notice", "energy", "contact", "surfaces"],
        }),
    );
    // Une section du dossier acquéreur n'existe pas dans la brochure.
    assert_eq!(out["missing_sections"], json!(["surfaces"]));
    let pdf = Pdf::new(Arc::new(t.file("b.pdf").unwrap())).unwrap();
    assert_eq!(pdf.pages().len() as u64, out["pages"].as_u64().unwrap());
    for p in pdf.pages().iter() {
        let (w, h) = p.render_dimensions();
        assert!(
            (w - 595.3).abs() < 0.5 && (h - 841.9).abs() < 0.5,
            "{w} {h}"
        );
    }
}

#[test]
fn req02_la_version_courte_tient_sur_quatre_pages() {
    let t = T::new();
    let b = t.compose(&Options {
        length: Length::Short,
        energy_target: Some(EnergyClass::C),
        ..Options::default()
    });
    assert_eq!(b.sheets.len(), 4);
    let all = whole(&b);
    for x in ["87,6 m²", "Séjour", "Rez-de-chaussée", "Étage", "classe C"] {
        assert!(all.contains(x), "{x} : {all}");
    }
}

#[test]
fn req03_rubriques_choisies_dans_l_ordre_du_modele() {
    let t = T::new();
    let b = t.compose(&Options {
        sections: Some(vec![Section::Plans, Section::Cover]),
        ..Options::default()
    });
    assert_eq!(sections(&b), [Section::Cover, Section::Plans]);
    // Un plan par niveau habitable, pas de plan de cave.
    assert_eq!(b.sheets.len(), 3);
    let all = t.compose(&Options::default());
    let want: Vec<Section> = Section::VISIT.to_vec();
    let mut got = sections(&all);
    got.sort_by_key(|s| want.iter().position(|w| w == s));
    assert_eq!(got, want);
}

#[test]
fn req04_la_couverture_porte_titre_et_chiffres() {
    let t = T::new();
    let b = t.compose(&Options::default());
    let cover = text(&b, Section::Cover);
    for x in [
        "Maison avec jardin",
        "87,6 m²",
        "2 chambres",
        "440 m²",
        "de cave",
    ] {
        assert!(cover.contains(x), "{x} : {cover}");
    }
    let full = b.sheets[0].page.items.iter().any(|i| {
        matches!(i, Item::Slot { rect, .. } if rect[0] == 0.0 && rect[1] == 0.0
            && rect[2] == 210.0 && rect[3] == 297.0)
    });
    assert!(full, "image pleine page");
}

#[test]
fn req05_une_image_par_facade_et_par_piece_sans_camera_a_regler() {
    let t = T::new();
    let b = t.compose(&Options::default());
    let keys: Vec<&str> = b.slots.iter().map(|s| s.key.as_str()).collect();
    assert!(keys.contains(&"cover") && keys.contains(&"outside"));
    for r in ["Séjour", "Cuisine", "Salle d'eau", "Chambre 1"] {
        let key = format!("room:{}", t.room(r));
        assert!(keys.contains(&key.as_str()), "{r}");
    }
    assert!(b
        .slots
        .iter()
        .all(|s| matches!(s.source, Source::Shot { .. })));
    // Le palier et la cave n'ont pas de photo.
    assert!(!keys.contains(&format!("room:{}", t.room("Palier")).as_str()));
    // L'œil est dans la pièce, à hauteur d'homme, hors des meubles.
    for (level, r) in t
        .project()
        .levels
        .iter()
        .flat_map(|l| l.rooms.iter().map(move |r| (l, r)))
    {
        let key = format!("room:{}", r.id);
        let Some(slot) = b.slots.iter().find(|s| s.key == key) else {
            continue;
        };
        let Source::Shot { shot, .. } = &slot.source else {
            panic!()
        };
        let v = serde_json::to_value(&shot.camera).unwrap();
        let eye: [f64; 3] = serde_json::from_value(v["eye"].clone()).unwrap();
        let at: Point = [eye[0], eye[1]];
        assert!(
            plancraft_geom::label::signed_distance(&r.polygon, at) > 100.0,
            "{}",
            r.name
        );
        assert!((1200.0..1700.0).contains(&(eye[2] - level.elevation)));
        for o in obstacles(t.project(), level) {
            let tall = o.low < 1400.0 && o.high > 1400.0;
            let b = plancraft_geom::bbox(&o.ring).unwrap();
            let within = at[0] > b[0] && at[0] < b[2] && at[1] > b[1] && at[1] < b[3];
            assert!(!(tall && within), "{} : l'œil est dans un meuble", r.name);
        }
    }
}

#[test]
fn req06_vue_ou_fichier_a_la_place_du_cadrage() {
    let mut t = T::new();
    let key = format!("room:{}", t.room("Séjour"));
    let mut o = Options::default();
    o.images.insert(key.clone(), Chosen::View("3d".into()));
    let b = t.compose(&o);
    let slot = b.slots.iter().find(|s| s.key == key).unwrap();
    assert!(matches!(&slot.source, Source::View(v) if v == "3d"));

    // Par la commande : fichier d'IA signalé et mentionné, choix fautif refusé avant tout calcul.
    t.env
        .files
        .lock()
        .unwrap()
        .insert("ia.png".into(), picture(true));
    let ask = |images: Value| {
        json!({
            "template_id": "visit", "path": "b.pdf", "sections": ["outside"], "images": images,
        })
    };
    let out = t.ok(
        "dossier.generate",
        ask(json!({ "outside": { "path": "ia.png" } })),
    );
    assert_eq!(out["warnings"][0]["code"], "ai_generated_render");
    assert_eq!(
        t.env.stored.load(Ordering::SeqCst),
        0,
        "aucune image calculée"
    );
    let e = t
        .run(
            "dossier.generate",
            ask(json!({ "outside": { "view_id": "absente" } })),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("view_not_found", "/images/outside")
    );
    let e = t
        .run(
            "dossier.generate",
            ask(json!({ "outside": { "path": "absent.png" } })),
        )
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
}

#[test]
fn req07_le_plan_meuble_porte_noms_surfaces_echelle_et_nord_sans_cote() {
    let t = T::new();
    let b = t.compose(&Options {
        sections: Some(vec![Section::Plans]),
        ..Options::default()
    });
    let rdc = flat(&b.sheets[0].page.text_content());
    for x in [
        "Rez-de-chaussée",
        "Séjour",
        "23,4 m²",
        "Cuisine",
        "20,8 m²",
        "N",
        "2 m",
    ] {
        assert!(rdc.contains(x), "{x} : {rdc}");
    }
    // L'image vient du rendu réaliste, qui ne connaît ni cote ni réseau ; elle est coupée.
    let Source::Shot { level, .. } = &b.slots[0].source else {
        panic!()
    };
    assert_eq!(level.unwrap().1, CUT_PLAN);
    assert!(b.slots[0].cutout);
}

fn overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[test]
fn req08_les_etiquettes_restent_dans_leur_piece_sans_recouvrir_un_equipement() {
    let t = T::new();
    // Du plan pleine page au plan de la version courte.
    for k in [190.0 / 8250.0, 88.0 / 8250.0] {
        for l in &t.project().levels {
            let rooms: Vec<_> = l.rooms.iter().map(|r| (r, "10,8 m²".to_owned())).collect();
            let things = obstacles(t.project(), l);
            let labels = place_labels(&rooms, &things, k, 1.0);
            assert_eq!(labels.len(), rooms.len());
            let bounds = |x: &Label| {
                let [w, h] = [x.size[0] / k / 2.0, x.size[1] / k / 2.0];
                [
                    x.center[0] - w,
                    x.center[1] - h,
                    x.center[0] + w,
                    x.center[1] + h,
                ]
            };
            for (i, x) in labels.iter().enumerate() {
                let b = bounds(x);
                let r = rooms.iter().find(|(r, _)| r.name == x.name).unwrap().0;
                for q in [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]] {
                    assert!(
                        plancraft_geom::label::signed_distance(&r.polygon, q) >= -1.0,
                        "{} sort de sa pièce (k = {k})",
                        x.name
                    );
                }
                for y in &labels[..i] {
                    assert!(!overlap(b, bounds(y)), "{} sur {}", x.name, y.name);
                }
            }
        }
    }
    // Salle d'eau équipée de 4,6 m², plan pleine page : aucun appareil sous l'étiquette.
    let l = t.project().levels.iter().find(|l| l.name == "R+1").unwrap();
    let r = l.rooms.iter().find(|r| r.name == "Salle d'eau").unwrap();
    let k = 190.0 / 8250.0;
    let things = obstacles(t.project(), l);
    let x = &place_labels(&[(r, "4,6 m²".into())], &things, k, 1.0)[0];
    let [w, h] = [x.size[0] / k / 2.0, x.size[1] / k / 2.0];
    let b = [
        x.center[0] - w,
        x.center[1] - h,
        x.center[0] + w,
        x.center[1] + h,
    ];
    for o in things.iter().filter(|o| o.high > 60.0 && o.low < CUT_PLAN) {
        assert!(!overlap(b, plancraft_geom::bbox(&o.ring).unwrap()));
    }
}

#[test]
fn req09_req10_la_notice_dit_ce_qui_est_connu_et_son_etat() {
    let t = T::new();
    let only = |equipment| Options {
        sections: Some(vec![Section::Notice]),
        equipment,
        ..Options::default()
    };
    let n = whole(&t.compose(&only(None)));
    for x in [
        "Murs extérieurs Bloc béton (parpaing) de 20 cm",
        "Baie de 2,40 × 2,15 m, au nord.",
        "Stratifié, 5,70 m de long",
        "Douche 90 × 90",
        "12 circuits protégés",
        "Ballon électrique (cave).",
        "Deux pans à 35°",
    ] {
        assert!(n.contains(x), "{x} : {n}");
    }
    assert!(n.contains(
        "Bloc béton (parpaing) de 20 cm, avec enduit. Épaisseur totale : 25 cm. Conservé"
    ));
    // Un plancher sans phase suit les murs : il n'est jamais annoncé « créé » par défaut.
    assert!(
        n.contains("Planchers 3 niveaux. Épaisseur des planchers : 20 cm. Conservé"),
        "{n}"
    );
    // Salle d'eau fermée par une cloison neuve.
    assert!(n.contains("WC à poser. Créé"), "{n}");
    assert!(n.contains(
        "Isolation Murs, combles et plancher bas : nature et épaisseur à indiquer. À préciser"
    ));
    // Le ballon d'eau chaude n'est pas un chauffage.
    assert!(
        n.contains("Énergie, appareils et date d'installation à indiquer. À préciser"),
        "{n}"
    );
    // L'état des équipements se déclare.
    let n = whole(&t.compose(&only(Some(Equipment::New))));
    assert!(n.contains("Ballon électrique (cave). Créé"), "{n}");
}

#[test]
fn req11_textes_dans_la_langue_demandee_sans_cle_ni_valeur_manquante() {
    let t = T::new();
    for length in [Length::Full, Length::Short] {
        let o = Options {
            length,
            energy_target: Some(EnergyClass::B),
            ..Options::default()
        };
        for lang in ["fr", "en"] {
            let all = whole(&compose(t.project(), &t.ws, lang, &o));
            assert!(
                !all.contains("dossier-") && !all.contains('{'),
                "{lang} : {all}"
            );
        }
        let en = whole(&compose(t.project(), &t.ws, "en", &o));
        assert!(
            en.contains("Ground floor") && !en.contains("Rez-de-chaussée"),
            "{en}"
        );
        assert!(en.contains("This is not a certificate"), "{en}");
    }
}

#[test]
fn req12_un_texte_donne_remplace_le_texte_propose() {
    let t = T::new();
    let key = format!("room:{}", t.room("Séjour"));
    let proposed = t.compose(&Options::default());
    let slot = proposed.texts.iter().find(|x| x.key == key).unwrap();
    assert!(slot
        .text
        .starts_with("On entre directement dans la pièce à vivre."));
    assert_eq!(proposed.sheets[slot.page - 1].title, "Le séjour");
    let mut o = Options::default();
    o.texts.insert(
        key,
        "Une pièce baignée de lumière.\nLe poêle trouve sa place au fond.".into(),
    );
    let page = flat(&t.compose(&o).sheets[slot.page - 1].page.text_content());
    assert!(page.contains("Une pièce baignée de lumière.") && page.contains("Le poêle trouve"));
    assert!(!page.contains("On entre directement"), "{page}");
}

#[test]
fn req13_un_dpe_rattache_prime_sur_l_objectif() {
    let mut t = T::new();
    t.ok(
        "diagnostic.add",
        json!({ "type": "dpe", "date": "2026-05-04", "result": "Classe D, 214 kWh/m²/an" }),
    );
    let o = Options {
        sections: Some(vec![Section::Energy]),
        energy_target: Some(EnergyClass::B),
        ..Options::default()
    };
    let b = t.compose(&o);
    let page = whole(&b);
    for x in [
        "Le DPE classe la maison en D.",
        "4 mai 2026",
        "2036",
        "officiel",
    ] {
        assert!(page.contains(x), "{x} : {page}");
    }
    assert!(
        !page.contains("pas un diagnostic") && b.warnings.is_empty(),
        "{page}"
    );
    // Périmé : signalé à l'appelant.
    let mut t = T::new();
    t.ok(
        "diagnostic.add",
        json!({ "type": "dpe", "date": "2015-05-04", "result": "E" }),
    );
    assert_eq!(t.compose(&o).warnings[0].code, "diagnostic_expired");
}

#[test]
fn req14_req15_objectif_marque_comme_tel_et_aucune_lettre_sans_donnee() {
    let t = T::new();
    let ask = |energy_target| Options {
        sections: Some(vec![Section::Energy]),
        energy_target,
        ..Options::default()
    };
    let page = whole(&t.compose(&ask(Some(EnergyClass::C))));
    assert!(
        page.contains("L'objectif après travaux est la classe C."),
        "{page}"
    );
    assert!(page.contains("Ce n'est pas un diagnostic"), "{page}");
    let b = t.compose(&ask(None));
    let page = whole(&b);
    assert!(
        page.contains("Aucun DPE n'est joint à ce document."),
        "{page}"
    );
    let letters = |s: &str| {
        s.split(' ')
            .any(|w| matches!(w, "B" | "C" | "D" | "E" | "F" | "G"))
    };
    assert!(!letters(&page), "{page}");
}

#[test]
fn req16_projet_presque_vide() {
    let env = Arc::new(TestEnv::default());
    let reg = registry();
    let mut ws = Workspace::new(env);
    let doc = reg
        .execute(
            "project.new",
            json!({ "name": "Vide", "country": "FR" }),
            &mut ws,
        )
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let b = compose(&ws.docs[&doc].project, &ws, "fr", &Options::default());
    for s in [
        Section::Welcome,
        Section::Outside,
        Section::Rooms,
        Section::OpenHouse,
        Section::Site,
    ] {
        assert!(b.missing.contains(&s), "{s:?} : {:?}", b.missing);
        assert!(!b.sheets.iter().any(|x| x.section == s), "{s:?}");
    }
    let short = compose(
        &ws.docs[&doc].project,
        &ws,
        "fr",
        &Options {
            length: Length::Short,
            ..Options::default()
        },
    );
    assert!(!short.sheets.is_empty());
}

#[test]
fn req17_req18_apercu_sans_fichier_et_images_gardees() {
    let mut t = T::new();
    let ask = json!({ "sections": ["outside"], "page": 1 });
    let files = t.env.files.lock().unwrap().len();
    let a = t.ok("dossier.preview", ask.clone());
    assert_eq!(
        (a["page"].as_u64(), a["pages"].as_u64()),
        (Some(1), Some(1))
    );
    assert_eq!(a["title"], "La façade au nord");
    assert_eq!(a["slots"][0]["key"], "outside");
    let bytes = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        a["image"].as_str().unwrap(),
    )
    .unwrap();
    let (w, h) = plancraft_io::underlay::image_size(&bytes).unwrap();
    assert!(
        (f64::from(h) / f64::from(w) - 297.0 / 210.0).abs() < 0.01,
        "{w} × {h}"
    );
    assert_eq!(
        t.env.files.lock().unwrap().len(),
        files,
        "aucun fichier écrit"
    );
    let stored = || t.env.stored.load(Ordering::SeqCst);
    assert_eq!(stored(), 1);

    // Sans changement : image relue, page identique.
    let before = stored();
    let b = t.ok("dossier.preview", ask.clone());
    assert_eq!(t.env.stored.load(Ordering::SeqCst), before);
    assert_eq!(a["image"], b["image"]);

    // Projet changé : image refaite, l'ancienne est effacée.
    let floor = t.project().levels[0].id.to_string();
    t.ok(
        "library.place",
        json!({ "level_id": floor, "item_id": "plant-large", "point": [3000.0, 1000.0] }),
    );
    t.ok("dossier.preview", ask);
    assert_eq!(t.env.stored.load(Ordering::SeqCst), before + 1);
    let data = t.env.data.lock().unwrap();
    assert_eq!(data.keys().filter(|k| k.starts_with("renders/")).count(), 1);
}

#[test]
fn req18_erreurs_de_l_apercu() {
    let mut t = T::new();
    let e = t
        .run(
            "dossier.preview",
            json!({ "sections": ["energy"], "page": 2 }),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("page_not_found", "/page")
    );
    assert_eq!(e.params["pages"], 1);
    let e = t
        .run("dossier.preview", json!({ "template_id": "standard" }))
        .unwrap_err();
    assert_eq!(e.code, "template_not_found");
}

#[test]
fn req20_adresse_et_client_absents_sauf_demande() {
    let mut t = T::new();
    t.ok(
        "project.set_info",
        json!({ "client": { "name": "Camille Exemple" },
            "site_address": { "lines": ["1 rue des Essais"], "postal_code": "21000", "city": "Dijon" }, }),
    );
    for length in [Length::Full, Length::Short] {
        let mut o = Options {
            length,
            ..Options::default()
        };
        let all = whole(&t.compose(&o));
        for x in ["Essais", "21000", "Exemple"] {
            assert!(!all.contains(x), "{x}");
        }
        o.show_address = true;
        o.contact.phone = Some("01 23 45 67 89".into());
        let all = whole(&t.compose(&o));
        assert!(all.contains("1 rue des Essais, 21000 Dijon"), "{all}");
        assert!(
            all.contains("01 23 45 67 89") && !all.contains("Exemple"),
            "{all}"
        );
    }
}

#[test]
fn req21_chaque_page_porte_une_mention() {
    let t = T::new();
    for length in [Length::Full, Length::Short] {
        let b = t.compose(&Options {
            length,
            ..Options::default()
        });
        for s in &b.sheets {
            let page = flat(&s.page.text_content()).to_lowercase();
            assert!(page.contains("non contractuel"), "{} : {page}", s.title);
        }
        for s in b.sheets.iter().filter(|s| s.section == Section::Rooms) {
            assert!(
                flat(&s.page.text_content()).contains("suggestions"),
                "{}",
                s.title
            );
        }
    }
}
