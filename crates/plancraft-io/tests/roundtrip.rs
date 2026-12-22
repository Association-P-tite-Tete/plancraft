//! S12.9 : allers-retours d'export et de réimport sur les projets de référence du corpus.
//!
//! Chaque projet de `tests/corpus/reference/` est exporté puis relu, et les murs, ouvertures,
//! pièces et surfaces sont comparés avec les tolérances de REQ-04 (1 mm, 0,01 m²). Un rapport par
//! cas est écrit dans `target/tmp/interop/` et publié par le job CI `interop` (REQ-05). Les
//! fichiers exportés y sont aussi déposés pour les validateurs officiels (REQ-06) et pour la
//! comparaison IFC faite par IfcOpenShell (`scripts/ci/interop_ifc.py`), faute de lecteur IFC
//! dans PlanCraft (S12.3 prévue).

mod interop;

use std::collections::BTreeMap;

use interop::*;
use plancraft_io::{dxf, mesh};
use serde_json::json;

/// Projets de référence ouverts depuis le corpus (réécrits d'abord avec
/// `PLANCRAFT_UPDATE_CORPUS=1`).
fn references() -> Vec<(&'static str, Bench)> {
    let dir = corpus().join("reference");
    if update() {
        std::fs::create_dir_all(&dir).unwrap();
        for name in reference::NAMES {
            let mut b = reference::build(name);
            let path = format!("/corpus/{name}.plancraft");
            b.ok("project.save", json!({"path": path}));
            std::fs::write(dir.join(format!("{name}.plancraft")), b.written(&path)).unwrap();
        }
    }
    reference::NAMES
        .iter()
        .map(|n| (*n, Bench::open(&dir.join(format!("{n}.plancraft")))))
        .collect()
}

// --- Comparateur (REQ-04, REQ-05) ---------------------------------------------------------------

#[test]
fn req04_tolerances() {
    let e = [
        Measure::new("wall", "m1", "length", 5000.0, Unit::Mm),
        Measure::new("room", "p1", "area", 12.0, Unit::M2),
    ];
    // 1 mm et 0,01 m² : acceptés.
    let ok = [
        Measure::new("wall", "m1", "length", 5001.0, Unit::Mm),
        Measure::new("room", "p1", "area", 12.01, Unit::M2),
    ];
    assert!(compare(&e, &ok).is_empty());
    // 2 mm : refusé.
    let two = [
        Measure::new("wall", "m1", "length", 4998.0, Unit::Mm),
        Measure::new("room", "p1", "area", 12.0, Unit::M2),
    ];
    let d = compare(&e, &two);
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].id.as_str(), d[0].got), ("m1", Some(4998.0)));
    // 0,02 m² : refusé.
    let area = [
        Measure::new("wall", "m1", "length", 5000.0, Unit::Mm),
        Measure::new("room", "p1", "area", 12.02, Unit::M2),
    ];
    assert_eq!(compare(&e, &area).len(), 1);
}

#[test]
fn req05_rapport_mur_perdu() {
    let e = [
        Measure::new("wall", "mur-1", "length", 5000.0, Unit::Mm),
        Measure::new("wall", "mur-2", "length", 3000.0, Unit::Mm),
    ];
    let got = [Measure::new("wall", "mur-1", "length", 5000.0, Unit::Mm)];
    let d = compare(&e, &got);
    assert_eq!(d.len(), 1);
    let r = report("exemple", e.len(), &d);
    // Identifiant, attendu, obtenu.
    assert!(
        r.contains("| wall | mur-2 | length | 3000.0 mm | absent |"),
        "{r}"
    );
    // Un élément en trop est aussi rapporté.
    let d = compare(&got, &e);
    assert!(report("exemple", 1, &d).contains("| wall | mur-2 | length | absent | 3000.0 mm |"));
}

// --- Allers-retours ----------------------------------------------------------------------------

/// Corpus : trois projets de référence, dont la maison R+1 sur cave d'environ 90 m² habitables.
#[test]
fn req01_projets_de_reference() {
    let refs = references();
    assert_eq!(refs.len(), 3);
    let (_, house) = refs.iter().find(|(n, _)| *n == "maison-r1-cave").unwrap();
    let p = house.project();
    assert_eq!(p.levels.len(), 3);
    let habitable: f64 = p
        .levels
        .iter()
        .filter(|l| l.elevation >= 0.0)
        .flat_map(|l| &l.rooms)
        .map(|r| plancraft_geom::rooms::region_area(&r.polygon) / 1e6)
        .sum();
    assert!((85.0..100.0).contains(&habitable), "{habitable} m²");
    for (name, b) in &refs {
        let p = b.project();
        let openings: usize = p
            .levels
            .iter()
            .flat_map(|l| &l.walls)
            .map(|w| w.openings.len())
            .sum();
        let rooms: usize = p.levels.iter().map(|l| l.rooms.len()).sum();
        assert!(
            openings >= 5 && rooms >= 3,
            "{name} : {openings} ouvertures, {rooms} pièces"
        );
    }
}

/// `.plancraft` : enregistrer puis rouvrir.
#[test]
fn req03_plancraft() {
    for (name, mut b) in references() {
        let expected = model_measures(b.project());
        b.ok("project.save", json!({"path": "/aller-retour.plancraft"}));
        let bytes = b.written("/aller-retour.plancraft");
        let mut c = Bench::empty();
        c.env
            .files
            .lock()
            .unwrap()
            .insert("/r.plancraft".into(), bytes);
        c.doc = c.ok("project.open", json!({"path": "/r.plancraft"}))["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        check(
            &format!("{name} plancraft"),
            &expected,
            &model_measures(c.project()),
        );
    }
}

/// JSON du modèle : écrire puis relire.
#[test]
fn req03_project_json() {
    for (name, b) in references() {
        let expected = model_measures(b.project());
        let bytes = plancraft_model::write_project(b.project());
        let back = plancraft_model::read_project(&bytes).unwrap();
        check(&format!("{name} json"), &expected, &model_measures(&back));
    }
}

/// DXF : chaque niveau exporté puis relu ; tronçons de murs, pièces et ouvertures comparés.
#[test]
fn req03_dxf() {
    for (name, mut b) in references() {
        let levels: Vec<(String, String)> = b
            .project()
            .levels
            .iter()
            .map(|l| (l.id.to_string(), l.name.clone()))
            .collect();
        for (level, label) in levels {
            let path = format!("/{name}-{label}.dxf");
            b.ok("export.dxf", json!({"path": path, "level_id": level}));
            let bytes = b.written(&path);
            std::fs::write(out_dir().join(&path[1..]), &bytes).unwrap();
            let text = String::from_utf8(bytes.clone()).unwrap();
            let content = dxf::read(&bytes, None).unwrap();
            assert_eq!(content.to_mm, 1.0);
            let expected = dxf_expected(&mut b, &level);
            let got = dxf_got(&mut b, &level, &text, &content);
            check(&format!("{name} {label} dxf"), &expected, &got);
        }
    }
}

/// Vérification de la story : une ouverture retirée du DXF exporté est rapportée manquante,
/// avec son identifiant.
#[test]
fn req05_ouverture_cassee_dans_le_dxf() {
    let mut b = reference::build("maison-plain-pied");
    let level = b.level(0);
    b.ok("export.dxf", json!({"path": "/x.dxf", "level_id": level}));
    let bytes = b.written("/x.dxf");
    let text = String::from_utf8(bytes.clone()).unwrap();
    let mut content = dxf::read(&bytes, None).unwrap();
    // Casser l'export de la première ouverture : ses traits disparaissent.
    let w = b.project().levels[0].walls[0].clone();
    let op = w.openings[0].clone();
    let (o, u) = axis(w.start, w.end);
    content.paths.retain(|p| {
        !p.points.iter().any(|pt| {
            let (a, n) = along(o, u, *pt);
            n.abs() <= w.thickness / 2.0 + 0.5
                && a >= op.offset - 1.0
                && a <= op.offset + op.width + 1.0
        })
    });
    let diffs = compare(
        &dxf_expected(&mut b, &level),
        &dxf_got(&mut b, &level, &text, &content),
    );
    assert!(!diffs.is_empty());
    assert!(
        diffs
            .iter()
            .all(|d| d.kind == "opening" && d.id == op.id.to_string() && d.got.is_none()),
        "{diffs:?}"
    );
    let r = report("ouverture cassée", 0, &diffs);
    assert!(
        r.contains(&op.id.to_string()) && r.contains("absent"),
        "{r}"
    );
}

/// glTF et OBJ : maillage écrit puis relu ; triangles et boîtes englobantes par nœud.
#[test]
fn req03_gltf_obj() {
    for (name, mut b) in references() {
        let input = plancraft_render::export3d::Export3dInput {
            doc: b.doc.clone(),
            path: String::new(),
            levels: None,
            phase: None,
        };
        let expected = mesh_measures(&plancraft_render::export3d::model(&b.ws, &input).unwrap());
        let glb = format!("/{name}.glb");
        b.ok("export.gltf", json!({"path": glb}));
        let bytes = b.written(&glb);
        std::fs::write(out_dir().join(&glb[1..]), &bytes).unwrap();
        let back = mesh::read_gltf(&bytes, &mut |_| None).unwrap();
        check(&format!("{name} gltf"), &expected, &mesh_measures(&back));

        let obj = format!("/{name}.obj");
        b.ok("export.obj", json!({"path": obj}));
        let bytes = b.written(&obj);
        let files = b.env.files.lock().unwrap().clone();
        let back = mesh::read_obj(&bytes, &mut |n| files.get(&format!("/{n}")).cloned()).unwrap();
        check(&format!("{name} obj"), &expected, &mesh_measures(&back));
    }
}

/// IFC : fichier exporté et mesures attendues déposés pour IfcOpenShell, qui relit le fichier
/// en CI et fait la comparaison (`scripts/ci/interop_ifc.py`, job `interop`) : longueur et
/// hauteur des murs, largeur et hauteur des portes et fenêtres, surface des pièces.
#[test]
fn req03_ifc_attendus() {
    for (name, mut b) in references() {
        let ifc = format!("{name}.ifc");
        b.ok("export.ifc", json!({"path": ifc}));
        std::fs::write(out_dir().join(&ifc), b.written(&ifc)).unwrap();
        let p = b.project().clone();
        let mut measures = Vec::new();
        let mut axes = serde_json::Map::new();
        for l in &p.levels {
            // Longueur hors tout : étendue le long de l'axe du mur raccordé, sans percements
            // (le volume IFC reprend ces morceaux, raccords d'angle compris).
            let pieces = plancraft_geom::level_walls_uncut(&l.walls, &p.wall_types);
            for (w, pieces) in l.walls.iter().zip(&pieces) {
                let (o, u) = axis(w.start, w.end);
                axes.insert(w.id.to_string(), json!(u));
                let a = pieces.iter().flatten().map(|q| along(o, u, *q).0);
                let (lo, hi) = a.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
                measures.push(Measure::new("wall", w.id, "length", hi - lo, Unit::Mm));
                measures.push(Measure::new("wall", w.id, "height", w.height, Unit::Mm));
                for o in &w.openings {
                    measures.push(Measure::new("opening", o.id, "width", o.width, Unit::Mm));
                    measures.push(Measure::new("opening", o.id, "height", o.height, Unit::Mm));
                }
            }
            for r in &l.rooms {
                let area = plancraft_geom::rooms::region_area(&r.polygon) / 1e6;
                measures.push(Measure::new("room", r.id, "area", area, Unit::M2));
            }
        }
        let expected = json!({"case": format!("{name} ifc"), "measures": measures, "axes": axes});
        std::fs::write(
            out_dir().join(format!("{name}.ifc.expected.json")),
            serde_json::to_string_pretty(&expected).unwrap(),
        )
        .unwrap();
    }
}

/// Grandeurs d'un projet sans identifiants : par grandeur, valeurs triées (l'import crée de
/// nouveaux identifiants).
fn sorted_measures(p: &plancraft_model::Project) -> BTreeMap<String, Vec<f64>> {
    let mut m: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut put = |k: &str, v: f64| m.entry(k.to_owned()).or_default().push(v);
    for l in &p.levels {
        put("level.elevation", l.elevation);
        for w in &l.walls {
            put(
                "wall.length",
                (w.end[0] - w.start[0]).hypot(w.end[1] - w.start[1]),
            );
            put("wall.height", w.height);
            for o in &w.openings {
                let k = if o.kind.is_window() { "window" } else { "door" };
                put(&format!("{k}.offset"), o.offset);
                put(&format!("{k}.width"), o.width);
                put(&format!("{k}.height"), o.height);
                put(&format!("{k}.sill"), o.sill);
            }
        }
        for r in &l.rooms {
            let mut it = r.polygon.iter();
            let a = it.next().map_or(0.0, |o| ring_area(o).abs())
                - it.map(|h| ring_area(h).abs()).sum::<f64>();
            put("room.area_m2", a / 1e6);
        }
    }
    for v in m.values_mut() {
        v.sort_by(f64::total_cmp);
    }
    m
}

/// S12.3/REQ-11 : export IFC puis import des projets de référence : mêmes nombres de murs,
/// dalles, ouvertures et pièces, mêmes grandeurs (1 mm, 0,01 m²).
#[test]
fn req11_ifc_reimporte() {
    for (name, mut b) in references() {
        let ifc = format!("/{name}.ifc");
        b.ok("export.ifc", json!({"path": ifc}));
        let out = b
            .reg
            .execute("import.ifc", json!({"path": ifc, "mode": "new"}), &mut b.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output;
        let back = &b.ws.docs[out["doc"].as_str().unwrap()].project;
        let (want, got) = (sorted_measures(b.project()), sorted_measures(back));
        assert_eq!(
            want.iter().map(|(k, v)| (k, v.len())).collect::<Vec<_>>(),
            got.iter().map(|(k, v)| (k, v.len())).collect::<Vec<_>>(),
            "{name} : nombres d'objets"
        );
        for (k, w) in &want {
            let tol = if k.ends_with("m2") { 0.01 } else { 1.0 };
            for (a, g) in w.iter().zip(&got[k]) {
                assert!(
                    (a - g).abs() <= tol + 1e-9,
                    "{name} {k} : attendu {a}, obtenu {g}"
                );
            }
        }
        let slabs = |p: &plancraft_model::Project| {
            p.levels
                .iter()
                .flat_map(|l| &l.slabs)
                .filter(|s| !s.polygon.is_empty())
                .count()
        };
        assert_eq!(slabs(b.project()), slabs(back), "{name} : dalles");
    }
}
