//! S11.5 : descriptif des travaux (`description.generate`, `description.edit`,
//! `description.export`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv {
    ids: AtomicU64,
    files: Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_674_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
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
    level: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Default::default(),
        });
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison Martin"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            env,
            doc,
            level,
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

    fn ids(v: &Value, key: &str) -> Vec<String> {
        v[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_owned())
            .collect()
    }

    fn rect(&mut self, level: &str, existing: bool) -> Vec<String> {
        let out = self.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        );
        let w = Self::ids(&out, "wall_ids");
        if existing {
            self.ok("phase.set", json!({"object_ids": w, "created": "existing"}));
        }
        w
    }

    fn rooms(&self, level: usize) -> Vec<(String, Vec<Vec<[f64; 2]>>)> {
        self.ws.docs[&self.doc].project.levels[level]
            .rooms
            .iter()
            .map(|r| (r.id.to_string(), r.polygon.clone()))
            .collect()
    }

    /// Cuisine refaite au rez-de-chaussée (5 × 4 m, murs existants) : carrelage au sol, faïence
    /// aux murs, peinture au plafond, porte neuve, cloison existante démolie, deux meubles. Un
    /// étage existant sans rien.
    fn kitchen(&mut self) -> (String, String) {
        let l0 = self.level.clone();
        let w = self.rect(&l0, true);
        let cloison = self.ok(
            "partition.create",
            json!({"level_id": l0, "points": [[3500, 0], [3500, 4000]]}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        self.ok(
            "phase.set",
            json!({"object_ids": [cloison], "created": "existing"}),
        );
        self.ok("phase.demolish", json!({"object_ids": [cloison]}));
        self.ok(
            "door.place",
            json!({"wall_id": w[0], "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
        );
        let rooms = self.rooms(0);
        let kitchen = rooms
            .iter()
            .find(|(_, poly)| poly[0].iter().all(|p| p[0] <= 3500.0 + 1.0))
            .expect("pièce de gauche")
            .0
            .clone();
        for (m, target) in [
            ("wall_tile_white", json!({"kind": "room", "id": kitchen})),
            (
                "floor_tile_grey",
                json!({"kind": "face", "id": kitchen, "face": "floor"}),
            ),
            (
                "paint_white",
                json!({"kind": "face", "id": kitchen, "face": "ceiling"}),
            ),
        ] {
            self.ok(
                "material.apply",
                json!({"material_id": m, "target": target}),
            );
        }
        for (item, at) in [("sideboard", [1000, 3000]), ("armchair", [2000, 2000])] {
            self.ok(
                "library.place",
                json!({"level_id": l0, "item_id": item, "point": at}),
            );
        }
        let l1 = self.ok(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.rect(&l1, true);
        (kitchen, l1)
    }

    fn generate(&mut self, input: Value) -> Value {
        self.ok("description.generate", input)
    }

    fn paragraphs(out: &Value) -> Vec<Value> {
        out["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|l| l["rooms"].as_array().unwrap().clone())
            .flat_map(|r| r["paragraphs"].as_array().unwrap().clone())
            .collect()
    }

    fn room_text(out: &Value, room: &str) -> Vec<(String, String)> {
        out["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|l| l["rooms"].as_array().unwrap().clone())
            .find(|r| r["room_id"] == room)
            .unwrap_or_else(|| panic!("pièce {room} absente : {out}"))["paragraphs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p["rubric"].as_str().unwrap().to_owned(),
                    p["text"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }
}

/// REQ-01 : sections par niveau puis par pièce.
#[test]
fn req01_sections_par_niveau_et_piece() {
    let mut t = T::new();
    let (_, l1) = t.kitchen();
    let out = t.generate(json!({}));
    let levels = out["sections"].as_array().unwrap();
    assert_eq!(levels.len(), 2, "{out}");
    assert_eq!(levels[0]["level_id"], t.level.as_str());
    assert_eq!(levels[1]["level_id"], l1.as_str());
    assert_eq!(levels[1]["name"], "R+1");
    assert_eq!(levels[0]["rooms"].as_array().unwrap().len(), 2);
    assert_eq!(levels[1]["rooms"].as_array().unwrap().len(), 1);
    // Annulation : plus de descriptif.
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.description.is_none());
}

/// REQ-02 : la cuisine refaite liste sol, murs, plafond, équipements et travaux.
#[test]
fn req02_cuisine_refaite() {
    let mut t = T::new();
    let (kitchen, _) = t.kitchen();
    let out = t.generate(json!({}));
    let text = T::room_text(&out, &kitchen);
    let rubrics: Vec<&str> = text.iter().map(|(r, _)| r.as_str()).collect();
    assert_eq!(
        rubrics,
        ["floor", "walls", "ceiling", "equipment", "works"],
        "{text:?}"
    );
    let get = |r: &str| text.iter().find(|(x, _)| x == r).unwrap().1.clone();
    assert_eq!(get("floor"), "Sol : Carrelage gris.");
    assert!(get("walls").starts_with("Murs : "), "{}", get("walls"));
    assert!(get("walls").contains("aïence"), "{}", get("walls"));
    assert_eq!(get("ceiling"), "Plafond : Peinture blanche.");
    assert!(get("equipment").starts_with("Équipements : "));
    assert!(get("equipment").contains(", "), "{}", get("equipment"));
    let works = get("works");
    assert!(works.contains("dépose d'une cloison"), "{works}");
    assert!(works.contains("pose d'une porte neuve"), "{works}");
}

/// REQ-03 : phrases anglaises, sans modèle génératif.
#[test]
fn req03_anglais() {
    let mut t = T::new();
    let (kitchen, _) = t.kitchen();
    let out = t.generate(json!({"language": "en"}));
    let text = T::room_text(&out, &kitchen);
    assert_eq!(text[0].1, "Floor: Grey floor tiles.");
    assert!(text
        .iter()
        .any(|(r, s)| r == "works" && s.starts_with("Works: ")));
    let e = t
        .run("description.generate", json!({"language": "xx"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-04 : un paragraphe modifié est marqué corrigé ; annulation.
#[test]
fn req04_correction() {
    let mut t = T::new();
    let (kitchen, _) = t.kitchen();
    t.generate(json!({}));
    let id = format!("{kitchen}/floor");
    t.ok(
        "description.edit",
        json!({"paragraph_id": id, "text": "Sol : grès cérame 60 × 60, pose droite."}),
    );
    let d = t.ws.docs[&t.doc].project.description.clone().unwrap();
    let p = d.paragraphs.iter().find(|p| p.paragraph_id == id).unwrap();
    assert!(p.edited && !p.stale);
    assert_eq!(p.text, "Sol : grès cérame 60 × 60, pose droite.");
    assert_eq!(p.generated, "Sol : Carrelage gris.");
    t.ok("history.undo", json!({}));
    let d = t.ws.docs[&t.doc].project.description.clone().unwrap();
    assert!(
        !d.paragraphs
            .iter()
            .find(|p| p.paragraph_id == id)
            .unwrap()
            .edited
    );
    let e = t
        .run(
            "description.edit",
            json!({"paragraph_id": "inconnu", "text": "x"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "paragraph_not_found");
}

/// REQ-05 : changement de carrelage puis régénération : la correction est gardée et signalée ;
/// un paragraphe non corrigé suit le modèle.
#[test]
fn req05_regeneration() {
    let mut t = T::new();
    let (kitchen, _) = t.kitchen();
    t.generate(json!({}));
    let floor = format!("{kitchen}/floor");
    let walls = format!("{kitchen}/walls");
    t.ok(
        "description.edit",
        json!({"paragraph_id": floor, "text": "Sol : grès cérame."}),
    );
    t.ok(
        "description.edit",
        json!({"paragraph_id": walls, "text": "Murs : faïence toute hauteur."}),
    );
    // Régénérer sans changement : rien à relire.
    assert_eq!(t.generate(json!({}))["stale"], json!([]));
    t.ok(
        "material.apply",
        json!({"material_id": "terracotta_tile", "target": {"kind": "face", "id": kitchen, "face": "floor"}}),
    );
    t.ok(
        "material.apply",
        json!({"material_id": "paint_sage", "target": {"kind": "face", "id": kitchen, "face": "ceiling"}}),
    );
    let out = t.generate(json!({}));
    assert_eq!(out["stale"], json!([floor]));
    let text = T::room_text(&out, &kitchen);
    assert_eq!(text[0].1, "Sol : grès cérame.");
    assert!(text[2].1.starts_with("Plafond : "), "{text:?}");
    assert_ne!(text[2].1, "Plafond : Peinture blanche.");
    let p = T::paragraphs(&out);
    let f = p.iter().find(|x| x["paragraph_id"] == floor).unwrap();
    assert_eq!(
        (f["edited"].clone(), f["stale"].clone()),
        (json!(true), json!(true))
    );
    // Corriger de nouveau : n'est plus à relire.
    t.ok(
        "description.edit",
        json!({"paragraph_id": floor, "text": "Sol : tomettes."}),
    );
    assert_eq!(t.generate(json!({}))["stale"], json!([]));
}

/// REQ-07 : pièce sans finition ni travaux : phrase neutre.
#[test]
fn req07_piece_vide() {
    let mut t = T::new();
    t.kitchen();
    let out = t.generate(json!({}));
    let upstairs = &out["sections"][1]["rooms"][0]["paragraphs"];
    assert_eq!(upstairs.as_array().unwrap().len(), 1);
    assert_eq!(upstairs[0]["rubric"], "empty");
    assert_eq!(
        upstairs[0]["text"],
        "Aucune finition ni aucun travaux ne sont prévus dans cette pièce."
    );
    // État avant travaux : pas de rubrique travaux.
    let out = t.generate(json!({"phase": "existing"}));
    assert!(T::paragraphs(&out).iter().all(|p| p["rubric"] != "works"));
}

fn unzip(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
    s
}

/// REQ-06 : export DOCX, ODT et Markdown ; LibreOffice les relit quand il est installé.
#[test]
fn req06_export() {
    let mut t = T::new();
    let (kitchen, _) = t.kitchen();
    t.generate(json!({}));
    t.ok(
        "description.edit",
        json!({"paragraph_id": format!("{kitchen}/floor"), "text": "Sol : grès & cérame <60>"}),
    );
    for (format, path) in [
        ("md", "/sortie/descriptif.md"),
        ("docx", "/sortie/descriptif.docx"),
        ("odt", "/sortie/descriptif.odt"),
    ] {
        let out = t.ok(
            "description.export",
            json!({"path": path, "format": format}),
        );
        assert!(out["bytes"].as_u64().unwrap() > 100);
    }
    let files = t.env.files.lock().unwrap().clone();
    let md = String::from_utf8(files["/sortie/descriptif.md"].clone()).unwrap();
    assert!(
        md.starts_with("# Descriptif des travaux : Maison Martin\n"),
        "{md}"
    );
    assert!(md.contains("\n## RDC") || md.contains("\n## "), "{md}");
    assert!(md.contains("Sol : grès & cérame <60>"));
    let docx = unzip(&files["/sortie/descriptif.docx"], "word/document.xml");
    assert!(docx.contains("grès &amp; cérame &lt;60&gt;"));
    assert!(docx.contains("Heading2"));
    let odt = &files["/sortie/descriptif.odt"];
    assert!(odt[30..].starts_with(b"mimetypeapplication/vnd.oasis.opendocument.text"));
    assert!(unzip(odt, "content.xml").contains("text:outline-level=\"2\""));
    // Relecture par LibreOffice (installé sur les postes et le conteneur cloud).
    if std::process::Command::new("soffice")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        let dir = std::env::temp_dir().join(format!("plancraft-s11-5-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["docx", "odt"] {
            let f = dir.join(format!("descriptif.{ext}"));
            std::fs::write(&f, &files[&format!("/sortie/descriptif.{ext}")]).unwrap();
            let st = std::process::Command::new("soffice")
                .args([
                    "--headless",
                    "--convert-to",
                    "txt:Text (encoded):UTF8",
                    "--outdir",
                ])
                .arg(&dir)
                .arg(&f)
                .env("HOME", &dir)
                .output()
                .unwrap();
            assert!(st.status.success(), "{st:?}");
            let txt = std::fs::read_to_string(dir.join("descriptif.txt")).unwrap();
            assert!(txt.contains("grès & cérame <60>"), "{ext} : {txt}");
            assert!(txt.contains("Descriptif des travaux"), "{ext} : {txt}");
        }
    }
}
