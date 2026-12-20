//! S12.3 : import IFC (`import.ifc`).
//!
//! Projet de référence exporté par `export.ifc` (S12.2) puis réimporté (REQ-02 à REQ-06,
//! REQ-11) ; petits fichiers écrits à la main pour les unités (REQ-08), le mur courbe maillé
//! (REQ-07) et les fichiers invalides (REQ-10) ; fichiers d'exemple publics du corpus (REQ-01).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

#[derive(Default)]
struct Files(Mutex<HashMap<String, Vec<u8>>>);

struct TestEnv {
    counter: AtomicU64,
    files: Arc<Files>,
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_242_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        if let Some(b) = self.files.0.lock().unwrap().get(path) {
            return Ok(b.clone());
        }
        std::fs::read(path).map_err(|e| IoError {
            code: "file_not_found",
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .0
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    files: Arc<Files>,
}

impl T {
    fn new() -> Self {
        let files = Arc::new(Files::default());
        let ws = Workspace::new(Arc::new(TestEnv {
            counter: AtomicU64::new(1),
            files: files.clone(),
        }));
        Self {
            reg: plancraft_commands::registry(),
            ws,
            files,
        }
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn put(&self, path: &str, text: &str) {
        self.files
            .0
            .lock()
            .unwrap()
            .insert(path.to_owned(), text.as_bytes().to_vec());
    }

    fn new_doc(&mut self) -> String {
        self.ok("project.new", json!({"name": "Maison", "country": "FR"}))["doc"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn project(&self, doc: &str) -> &plancraft_model::Project {
        &self.ws.docs[doc].project
    }

    fn import(&mut self, path: &str) -> Value {
        self.ok("import.ifc", json!({"path": path, "mode": "new"}))
    }

    /// Projet de référence : cave, rez-de-chaussée (deux pièces, porte, fenêtre), étage.
    fn reference(&mut self) -> String {
        let doc = self.new_doc();
        let l0 = self.project(&doc).levels[0].id.to_string();
        let cave = self.ok(
            "level.create",
            json!({"doc": doc, "name": "Cave", "kind": "cellar", "elevation": -2400, "storey_height": 2400, "floor_thickness": 200}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let r1 = self.ok(
            "level.create",
            json!({"doc": doc, "name": "R+1", "kind": "storey", "storey_height": 2500, "floor_thickness": 220}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let walls = self.ok(
            "wall.create",
            json!({"doc": doc, "level_id": l0, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 250}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        self.ok(
            "partition.create",
            json!({"doc": doc, "level_id": l0, "points": [[5000, 0], [5000, 6000]]}),
        );
        self.ok(
            "door.place",
            json!({"doc": doc, "wall_id": walls[0], "offset": 1000, "width": 900, "height": 2150, "kind": "swing"}),
        );
        self.ok(
            "window.place",
            json!({"doc": doc, "wall_id": walls[2], "offset": 1500, "width": 1200, "height": 1250, "sill": 900, "kind": "double"}),
        );
        let rooms = self.ok("room.list", json!({"doc": doc, "level_id": l0}))["rooms"]
            .as_array()
            .unwrap()
            .clone();
        for (r, name) in rooms.iter().zip(["Séjour", "Chambre"]) {
            self.ok(
                "room.update",
                json!({"doc": doc, "room_id": r["room_id"], "name": name}),
            );
        }
        for l in [&cave, &r1] {
            self.ok(
                "wall.create",
                json!({"doc": doc, "level_id": l, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 250}),
            );
        }
        doc
    }
}

fn counts(p: &plancraft_model::Project) -> [usize; 4] {
    let mut c = [0; 4];
    for l in &p.levels {
        c[0] += l.walls.len();
        c[1] += l.slabs.iter().filter(|s| !s.polygon.is_empty()).count();
        c[2] += l.walls.iter().map(|w| w.openings.len()).sum::<usize>();
        c[3] += l.rooms.len();
    }
    c
}

#[test]
fn req11_aller_retour_meme_nombre_d_objets() {
    let mut t = T::new();
    let doc = t.reference();
    t.ok("export.ifc", json!({"doc": doc, "path": "ref.ifc"}));
    let out = t.import("ref.ifc");
    let back = out["doc"].as_str().unwrap().to_owned();
    assert_eq!(counts(t.project(&back)), counts(t.project(&doc)));
    let r = &out["report"];
    assert_eq!(r["schema"], "IFC4");
    assert_eq!(r["by_class"]["IFCWALL"]["rebuilt"], 13);
    assert_eq!(r["by_class"]["IFCDOOR"]["rebuilt"], 1);
    assert_eq!(r["by_class"]["IFCWINDOW"]["rebuilt"], 1);
}

#[test]
fn req02_a_req06_niveaux_murs_dalles_baies_pieces() {
    let mut t = T::new();
    let doc = t.reference();
    t.ok("export.ifc", json!({"doc": doc, "path": "ref.ifc"}));
    let back = t.import("ref.ifc")["doc"].as_str().unwrap().to_owned();
    let p = t.project(&back);
    // REQ-02 : trois niveaux et leurs altitudes.
    let levels: Vec<(String, f64)> = p
        .levels
        .iter()
        .map(|l| (l.name.clone(), l.elevation))
        .collect();
    assert_eq!(
        levels,
        vec![
            ("Cave".into(), -2400.0),
            ("RDC".into(), 0.0),
            ("R+1".into(), 2700.0)
        ]
    );
    assert_eq!(p.levels[0].kind, plancraft_model::LevelKind::Cellar);
    assert_eq!(p.levels[1].kind, plancraft_model::LevelKind::GroundFloor);
    assert_eq!(p.levels[0].storey_height, 2400.0);
    // REQ-03 : murs droits, épaisseur et hauteur, axes raccordés aux angles.
    let rdc = &p.levels[1];
    let ext: Vec<&plancraft_model::Wall> =
        rdc.walls.iter().filter(|w| w.thickness == 250.0).collect();
    assert_eq!(ext.len(), 4);
    let mut ends: Vec<[i64; 2]> = ext
        .iter()
        .flat_map(|w| [w.start, w.end])
        .map(|q| [q[0].round() as i64, q[1].round() as i64])
        .collect();
    ends.sort();
    ends.dedup();
    assert_eq!(ends, vec![[0, 0], [0, 6000], [8000, 0], [8000, 6000]]);
    assert!(rdc.walls.iter().all(|w| (w.height - 2700.0).abs() < 1e-6));
    let part = rdc
        .walls
        .iter()
        .find(|w| w.category == plancraft_model::WallCategory::Partition)
        .unwrap();
    let original = t.project(&doc).levels[0]
        .walls
        .iter()
        .find(|w| w.category == plancraft_model::WallCategory::Partition)
        .map(|w| {
            let b = w.bands(&t.project(&doc).wall_types);
            b[b.len() - 1].hi - b[0].lo
        })
        .unwrap();
    assert!(
        (part.thickness - original).abs() < 1e-6,
        "{}",
        part.thickness
    );
    let src = t.project(&doc).levels[0]
        .walls
        .iter()
        .find(|w| w.category == plancraft_model::WallCategory::Partition)
        .unwrap();
    let ys = |w: &plancraft_model::Wall| {
        let mut v = [w.start[1].round(), w.end[1].round()];
        v.sort_by(f64::total_cmp);
        v
    };
    // L'export raccorde les murs (la cloison s'arrête contre leurs faces) : relue telle quelle,
    // à une demi-épaisseur de mur près de son tracé d'origine.
    let (got, want) = (ys(part), ys(src));
    for k in 0..2 {
        assert!(
            (got[k] - want[k]).abs() <= 126.0,
            "cloison arrêtée contre les faces des murs : {got:?} pour {want:?}"
        );
    }
    // REQ-04 : dalle du niveau, contour et épaisseur.
    let r1 = &p.levels[2];
    assert_eq!(r1.floor_thickness, 220.0);
    let slab = r1
        .slabs
        .iter()
        .find(|s| s.basis == plancraft_model::SlabBasis::Level)
        .unwrap();
    assert!(!slab.polygon.is_empty());
    // REQ-05 : porte et fenêtre dans leurs murs.
    let all: Vec<&plancraft_model::Opening> = rdc.walls.iter().flat_map(|w| &w.openings).collect();
    let door = all.iter().find(|o| !o.kind.is_window()).unwrap();
    assert_eq!(
        (door.offset, door.width, door.height),
        (1000.0, 900.0, 2150.0)
    );
    let window = all.iter().find(|o| o.kind.is_window()).unwrap();
    assert_eq!(
        (window.offset, window.width, window.height, window.sill),
        (1500.0, 1200.0, 1250.0, 900.0)
    );
    // REQ-06 : pièces nommées.
    let mut names: Vec<&str> = rdc.rooms.iter().map(|r| r.name.as_str()).collect();
    names.sort();
    assert_eq!(names, vec!["Chambre", "Séjour"]);
}

/// Fichier IFC minimal : projet en `unit` (`.MILLI.` ou `$` pour le mètre), un étage, les
/// entités données à partir de `#100`.
fn ifc(schema: &str, unit: &str, body: &str) -> String {
    format!(
        "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('ViewDefinition [ReferenceView_V1.2]'),'2;1');
FILE_NAME('t.ifc','2026-12-19T00:00:00',(''),(''),'','','');
FILE_SCHEMA(('{schema}'));
ENDSEC;
DATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCDIRECTION((0.,0.,1.));
#3=IFCDIRECTION((1.,0.,0.));
#4=IFCAXIS2PLACEMENT3D(#1,#2,#3);
#5=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#6=IFCSIUNIT(*,.LENGTHUNIT.,{unit},.METRE.);
#7=IFCUNITASSIGNMENT((#6));
#8=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'Essai',$,$,$,$,(#5),#7);
#9=IFCLOCALPLACEMENT($,#4);
#10=IFCBUILDING('2FCZDorxHDT8NI01kdXi8P',$,'B',$,$,#9,$,$,.ELEMENT.,$,$,$);
#11=IFCLOCALPLACEMENT(#9,#4);
#12=IFCBUILDINGSTOREY('0C87kaqBXF$xpGmTZ7zxN$',$,'Rez',$,$,#11,$,$,.ELEMENT.,0.);
#13=IFCRELAGGREGATES('1aLQbzcXT0hO5$3Qd3Bxv8',$,$,$,#10,(#12));
{body}
ENDSEC;
END-ISO-10303-21;
"
    )
}

#[test]
fn req08_unites_converties_en_millimetres() {
    // Mur de 4 m × 0,2 m × 2,5 m décrit en mètres (profil rectangle centré sur l'axe).
    let body = "#100=IFCCARTESIANPOINT((2.,0.));
#101=IFCAXIS2PLACEMENT2D(#100,$);
#102=IFCRECTANGLEPROFILEDEF(.AREA.,$,#101,4.,0.2);
#103=IFCEXTRUDEDAREASOLID(#102,#4,#2,2.5);
#104=IFCSHAPEREPRESENTATION(#5,'Body','SweptSolid',(#103));
#105=IFCPRODUCTDEFINITIONSHAPE($,$,(#104));
#106=IFCLOCALPLACEMENT(#11,#4);
#107=IFCWALL('3vB2YO$MX4xv5uCqZZG05x',$,'Mur',$,$,#106,#105,$,.STANDARD.);
#108=IFCRELCONTAINEDINSPATIALSTRUCTURE('2mFOh9MVr0nxAAHblX$cKg',$,$,$,(#107),#12);";
    let mut t = T::new();
    t.put("m.ifc", &ifc("IFC4", "$", body));
    let out = t.import("m.ifc");
    assert_eq!(out["report"]["mm_per_unit"], 1000.0);
    let p = t.project(out["doc"].as_str().unwrap());
    let w = &p.levels[0].walls[0];
    assert_eq!(
        (w.start, w.end, w.thickness, w.height),
        ([0.0, 0.0], [4000.0, 0.0], 200.0, 2500.0)
    );
}

/// Mur courbe : profil d'arcs (`IfcIndexedPolyCurve`) ; cercle de 5 m, épaisseur 0,2 m.
const CURVED: &str = "#100=IFCCARTESIANPOINTLIST2D(((5000.,0.),(3535.53,3535.53),(0.,5000.),(0.,4800.),(3394.11,3394.11),(4800.,0.)),$);
#101=IFCINDEXEDPOLYCURVE(#100,(IFCARCINDEX((1,2,3)),IFCLINEINDEX((3,4)),IFCARCINDEX((4,5,6)),IFCLINEINDEX((6,1))),$);
#102=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#101);
#103=IFCEXTRUDEDAREASOLID(#102,#4,#2,2500.);
#104=IFCSHAPEREPRESENTATION(#5,'Body','SweptSolid',(#103));
#105=IFCPRODUCTDEFINITIONSHAPE($,$,(#104));
#106=IFCLOCALPLACEMENT(#11,#4);
#107=IFCWALL('1hqIFTRjfV6AWq_bMtnZwI',$,'Mur courbe',$,$,#106,#105,$,.STANDARD.);
#108=IFCRELCONTAINEDINSPATIALSTRUCTURE('2mFOh9MVr0nxAAHblX$cKg',$,$,$,(#107,#109),#12);
#109=IFCWALL('0ZIMPtsBX3E9Uu6q7wxk7R',$,'Mur sans forme',$,$,#106,$,$,.STANDARD.);";

#[test]
fn req07_req09_mur_courbe_maille_et_rapport() {
    let mut t = T::new();
    t.put("c.ifc", &ifc("IFC4", ".MILLI.", CURVED));
    let out = t.import("c.ifc");
    assert_eq!(
        out["report"]["by_class"]["IFCWALL"],
        json!({"read": 2, "rebuilt": 0, "meshed": 1, "skipped": 1})
    );
    assert_eq!(out["report"]["meshed_objects"], 1);
    let doc = out["doc"].as_str().unwrap().to_owned();
    let p = t.project(&doc);
    assert!(p.levels[0].walls.is_empty());
    let item = &p.imported_items[0];
    assert_eq!(item.name, "Mur courbe");
    assert!(p.assets.contains_key(&item.asset_id));
    let o = &p.levels[0].objects[0];
    assert_eq!(o.item_id, item.id);
    assert!((o.size[2] - 2500.0).abs() < 0.2, "{:?}", o.size);
    assert!((o.size[0] - 5000.0).abs() < 0.2, "{:?}", o.size);
}

#[test]
fn req10_fichier_invalide_avec_ligne() {
    let mut t = T::new();
    let text = ifc("IFC4", ".MILLI.", CURVED);
    let cut = &text[..text.find("#105").unwrap() + 20];
    t.put("cut.ifc", cut);
    let e = t
        .run("import.ifc", json!({"path": "cut.ifc", "mode": "new"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_ifc");
    assert_eq!(e.params["line"], 26, "{e:?}");
    t.put("old.ifc", &ifc("IFC2X3", ".MILLI.", ""));
    let e = t
        .run("import.ifc", json!({"path": "old.ifc", "mode": "new"}))
        .unwrap_err();
    assert_eq!(e.code, "unsupported_schema");
    t.put("txt.ifc", "bonjour");
    let e = t
        .run("import.ifc", json!({"path": "txt.ifc", "mode": "new"}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), &e.params["line"]),
        ("invalid_ifc", &json!(1))
    );
}

fn corpus(name: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/ifc");
    root.join(name).to_string_lossy().into_owned()
}

#[test]
fn req01_fichiers_publics_ifc4_et_ifc4x3() {
    for name in [
        "buildingsmart-simple-scene-ifc4.ifc",
        "buildingsmart-simple-scene-ifc4x3.ifc",
    ] {
        let mut t = T::new();
        let out = t.import(&corpus(name));
        let r = &out["report"];
        assert_eq!(r["by_class"]["IFCWALL"]["rebuilt"], 4, "{name}");
        assert_eq!(r["by_class"]["IFCSPACE"]["rebuilt"], 2, "{name}");
        let p = t.project(out["doc"].as_str().unwrap());
        let mut rooms: Vec<&str> = p.levels[0].rooms.iter().map(|r| r.name.as_str()).collect();
        rooms.sort();
        assert!(
            rooms.contains(&"entry hall") && rooms.contains(&"living room"),
            "{rooms:?}"
        );
    }
}

#[test]
fn fusion_dans_le_projet_ouvert_puis_annulation() {
    let mut t = T::new();
    let doc = t.reference();
    t.ok("export.ifc", json!({"doc": doc, "path": "ref.ifc"}));
    let target = t.new_doc();
    let before = t.project(&target).clone();
    let out = t.ok(
        "import.ifc",
        json!({"doc": target, "path": "ref.ifc", "mode": "merge"}),
    );
    assert_eq!(out["doc"], target);
    let p = t.project(&target);
    // Le rez-de-chaussée existant (altitude 0) reçoit l'étage de même altitude.
    assert_eq!(p.levels.len(), 3);
    assert_eq!(p.levels[1].id, before.levels[0].id);
    assert_eq!(counts(p), counts(t.project(&doc)));
    t.ok("history.undo", json!({"doc": target}));
    assert_eq!(t.project(&target).levels, before.levels);
    t.ok("history.redo", json!({"doc": target}));
    assert_eq!(counts(t.project(&target)), counts(t.project(&doc)));
    // Correspondance imposée vers un niveau absent : refusée.
    let e = t
        .run(
            "import.ifc",
            json!({"doc": target, "path": "ref.ifc", "mode": "merge", "level_map": {"RDC": "01a24f84-4c00-7000-8000-00000000ffff"}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    // Mode et document incohérents.
    let e = t
        .run("import.ifc", json!({"path": "ref.ifc", "mode": "merge"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn meme_graine_memes_identifiants() {
    let mut t = T::new();
    let doc = t.reference();
    t.ok("export.ifc", json!({"doc": doc, "path": "ref.ifc"}));
    let seed = "01a24f84-4c00-7000-8000-0000000000aa";
    let a = t.ok(
        "import.ifc",
        json!({"path": "ref.ifc", "mode": "new", "import_id": seed}),
    );
    let b = t.ok(
        "import.ifc",
        json!({"path": "ref.ifc", "mode": "new", "import_id": seed}),
    );
    let (pa, pb) = (
        t.project(a["doc"].as_str().unwrap()),
        t.project(b["doc"].as_str().unwrap()),
    );
    assert_eq!(pa.levels, pb.levels);
}
