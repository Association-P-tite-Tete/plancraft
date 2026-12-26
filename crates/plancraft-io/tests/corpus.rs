//! S12.9 : corpus d'interopérabilité (`tests/corpus/`).
//!
//! - REQ-01 : au moins trois fichiers par format lu (registre de `plancraft-io`), rangés dans
//!   `tests/corpus/<format>/` (les projets de référence dans `reference/`).
//! - REQ-02 : chaque fichier a sa licence et sa source dans `tests/corpus/LICENSES.md`.
//! - Chaque fichier est lu par le lecteur de son format ; le résumé de lecture (comptes, tailles,
//!   étendues) est comparé à `tests/corpus/expected.json`, pour qu'une régression d'import se
//!   voie avant la fusion. `PLANCRAFT_UPDATE_CORPUS=1` réécrit les fichiers produits par le
//!   projet et ce résumé.

mod interop;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use interop::*;
use plancraft_io::registry::{formats, Direction, Level};
use plancraft_io::{dxf, mesh, underlay};
use serde_json::{json, Value};

/// Dossier du corpus d'un format.
fn folder(format: &str) -> &str {
    match format {
        "plancraft" => "reference",
        "ifc4_import" => "ifc",
        f => f,
    }
}

/// Formats lus sans corpus propre, avec la raison (doit rester vide autant que possible).
const EXEMPT: &[(&str, &str)] = &[(
    "dwg",
    "lu par conversion en DXF avec un outil externe (GPL) absent de la CI ; le DXF converti passe par le corpus dxf",
)];

/// Fichiers principaux d'un format (les fichiers liés, comme `.bin`, `.mtl` ou textures, sont
/// listés dans LICENSES.md mais ne comptent pas).
fn main_files(format: &str) -> Vec<PathBuf> {
    let f = formats().into_iter().find(|f| f.id == format).unwrap();
    let exts: Vec<String> = f
        .extension
        .split_whitespace()
        .map(|e| e.trim_start_matches('.').to_lowercase())
        // Fichier lié : la bibliothèque de matériaux d'un OBJ.
        .filter(|e| e != "mtl")
        .collect();
    let dir = corpus().join(folder(format));
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|r| r.filter_map(|e| Some(e.ok()?.path())).collect())
        .unwrap_or_default();
    out.retain(|p| {
        p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e.to_lowercase()))
    });
    out.sort();
    out
}

/// Formats lus et livrés.
fn read_formats() -> Vec<&'static str> {
    formats()
        .into_iter()
        .filter(|f| matches!(f.direction, Direction::Read | Direction::Both))
        .filter(|f| f.level != Level::Planned)
        .map(|f| f.id)
        .collect()
}

/// Tous les fichiers du corpus, chemins relatifs à `tests/corpus/`.
fn all_files() -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, base, out);
            } else {
                out.push(
                    p.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(&corpus(), &corpus(), &mut out);
    out.retain(|p| {
        // `format/` : témoins du format de projet (S26.4), produits par le projet et déclarés en
        // bloc dans leur propre section de LICENSES.md.
        !matches!(p.as_str(), "LICENSES.md" | "expected.json")
            && !p.starts_with("tools/")
            && !p.starts_with("format/")
    });
    out.sort();
    out
}

/// Licences admises : libres et compatibles avec la distribution du dépôt.
const LICENSES: &[&str] = &["MIT", "Apache-2.0", "CC0-1.0", "CC-BY-4.0"];

/// Lignes du tableau de LICENSES.md : fichier → (licence, auteur, source).
fn license_table(text: &str) -> BTreeMap<String, (String, String, String)> {
    text.lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| {
            let c: Vec<String> = l
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().trim_matches('`').to_owned())
                .collect();
            (c[0].clone(), (c[1].clone(), c[2].clone(), c[3].clone()))
        })
        .collect()
}

/// Défauts de licence : fichier absent du tableau, licence non admise, source ou auteur vides,
/// ligne sans fichier.
fn license_errors(
    files: &[String],
    table: &BTreeMap<String, (String, String, String)>,
) -> Vec<String> {
    let mut errors = Vec::new();
    for f in files {
        match table.get(f) {
            None => errors.push(format!("{f} : absent de LICENSES.md")),
            Some((lic, author, source)) => {
                if !LICENSES.contains(&lic.as_str()) {
                    errors.push(format!("{f} : licence « {lic} » non admise"));
                }
                if author.is_empty() || source.is_empty() {
                    errors.push(format!("{f} : auteur ou source manquant"));
                }
            }
        }
    }
    for f in table.keys() {
        if !files.contains(f) {
            errors.push(format!(
                "{f} : listé dans LICENSES.md mais absent du corpus"
            ));
        }
    }
    errors
}

#[test]
fn req01_trois_fichiers_par_format_lu() {
    generate();
    let mut missing = Vec::new();
    for f in read_formats() {
        if let Some((_, why)) = EXEMPT.iter().find(|(id, _)| *id == f) {
            assert!(!why.is_empty());
            continue;
        }
        let n = main_files(f).len();
        if n < 3 {
            missing.push(format!(
                "{f} : {n} fichier(s) dans tests/corpus/{}/",
                folder(f)
            ));
        }
    }
    assert!(
        missing.is_empty(),
        "corpus incomplet (REQ-01) :\n{}",
        missing.join("\n")
    );
}

#[test]
fn req02_licences() {
    generate();
    let text = std::fs::read_to_string(corpus().join("LICENSES.md")).unwrap();
    let errors = license_errors(&all_files(), &license_table(&text));
    assert!(
        errors.is_empty(),
        "licences du corpus (REQ-02) :\n{}",
        errors.join("\n")
    );
}

/// Un fichier sans licence fait échouer le contrôle.
#[test]
fn req02_fichier_sans_licence_refuse() {
    let table = license_table(
        "| `dxf/a.dxf` | MIT | Moi | produit par le projet |\n| `dxf/b.dxf` | Inconnue | X | https://exemple.org |\n",
    );
    let files = vec![
        "dxf/a.dxf".to_owned(),
        "dxf/b.dxf".to_owned(),
        "dxf/c.dxf".to_owned(),
    ];
    let e = license_errors(&files, &table);
    assert_eq!(e.len(), 2, "{e:?}");
    assert!(e.iter().any(|m| m.starts_with("dxf/c.dxf : absent")));
    assert!(e.iter().any(|m| m.starts_with("dxf/b.dxf : licence")));
}

// --- Lecture du corpus ---------------------------------------------------------------------------

fn round(v: f64) -> Value {
    json!((v * 10.0).round() / 10.0)
}

/// Résumé de lecture d'un fichier, ou son erreur (une erreur attendue est aussi un résultat).
fn summary(format: &str, path: &Path) -> Value {
    let bytes = std::fs::read(path).unwrap();
    let dir = path.parent().unwrap().to_owned();
    let mut sibling = |n: &str| std::fs::read(dir.join(n)).ok();
    match format {
        "plancraft" => {
            let b = Bench::open(path);
            project_summary(b.project())
        }
        "project_json" => match plancraft_model::read_project(&bytes) {
            Ok(p) => project_summary(&p),
            Err(e) => json!({"error": e.code}),
        },
        "plancraft_block" => {
            let mut b = Bench::empty();
            match b.run("block.import", json!({"path": path.to_str().unwrap()})) {
                Ok(o) => json!({"name": o["name"], "count": o["count"]}),
                Err(e) => json!({"error": e.code}),
            }
        }
        "bcf" => match plancraft_io::bcf::read(&bytes) {
            Ok(a) => json!({
                "topics": a.issues.len(),
                "comments": a.issues.iter().map(|i| i.comments.len()).sum::<usize>(),
                "viewpoints": a.issues.iter().map(|i| i.viewpoints.len()).sum::<usize>(),
                "cameras": a.issues.iter().flat_map(|i| &i.viewpoints).filter(|v| v.camera.is_some()).count(),
                "ifc_guids": a.issues.iter().flat_map(|i| &i.viewpoints).map(|v| v.ifc_guids.len()).sum::<usize>(),
                "snapshots": a.snapshots.len(),
            }),
            Err(e) => json!({"error": format!("{e:?}")}),
        },
        "dxf" => match dxf::read(&bytes, None) {
            Ok(c) => {
                let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                let mut points = 0;
                for p in &c.paths {
                    for q in &p.points {
                        points += 1;
                        bb = [
                            bb[0].min(q[0]),
                            bb[1].min(q[1]),
                            bb[2].max(q[0]),
                            bb[3].max(q[1]),
                        ];
                    }
                }
                json!({
                    "version": c.version,
                    "insunits": c.insunits,
                    "to_mm": c.to_mm,
                    "layers": c.layers.len(),
                    "paths": c.paths.len(),
                    "points": points,
                    "entities": c.entities,
                    "skipped": c.skipped,
                    "bbox_mm": if points == 0 { json!(null) } else { json!(bb.map(round)) },
                })
            }
            Err(e) => json!({"error": e.reason()}),
        },
        "sh3d" => match plancraft_io::sh3d::read(&bytes) {
            Ok(h) => json!({
                "levels": h.levels.len(),
                "walls": h.walls.len(),
                "rooms": h.rooms.len(),
                "doors_windows": h.pieces.iter().filter(|p| p.door_or_window).count(),
                "furniture": h.pieces.iter().filter(|p| !p.door_or_window).count(),
                "ignored": h.ignored,
            }),
            Err(e) => json!({"error": e.0}),
        },
        "gltf" | "obj" => match mesh::read(
            &bytes,
            path.file_name().unwrap().to_str().unwrap(),
            &mut sibling,
        ) {
            Ok(m) => {
                let ms = mesh_measures(&m);
                let mut bb = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
                for x in &ms {
                    let k = ["xmin", "ymin", "zmin", "xmax", "ymax", "zmax"]
                        .iter()
                        .position(|f| *f == x.field);
                    if let Some(k) = k {
                        bb[k] = if k < 3 {
                            bb[k].min(x.value)
                        } else {
                            bb[k].max(x.value)
                        };
                    }
                }
                json!({
                    "nodes": m.all_nodes().len(),
                    "triangles": m.triangles(),
                    "materials": m.materials.len(),
                    "textures": m.textures.len(),
                    "bbox_mm": bb.map(round),
                })
            }
            Err(e) => json!({"error": format!("{e:?}")}),
        },
        "ifc4_import" => match plancraft_io::ifc::read::read(&bytes, &mut |_, _| {}) {
            Ok(i) => json!({
                "schema": i.schema,
                "mm_per_unit": i.mm_per_unit,
                "storeys": i.storeys.iter().map(|s| json!({
                    "elevation": round(s.elevation),
                    "walls": s.walls.len(),
                    "openings": s.walls.iter().map(|w| w.openings.len()).sum::<usize>(),
                    "slabs": s.slabs.len(),
                    "spaces": s.spaces.len(),
                    "meshes": s.meshes.len(),
                })).collect::<Vec<_>>(),
                "by_class": i.report,
            }),
            Err(e) => json!({"error": format!("{e:?}")}),
        },
        "ids" => match plancraft_io::ids::read(&bytes) {
            Ok(i) => {
                let mut facets = std::collections::BTreeMap::<&str, usize>::new();
                for s in &i.specifications {
                    for f in s
                        .applicability
                        .iter()
                        .chain(s.requirements.iter().map(|(f, _)| f))
                    {
                        *facets.entry(f.kind()).or_default() += 1;
                    }
                }
                json!({"title": i.title, "specifications": i.specifications.len(), "facets": facets})
            }
            Err(e) => json!({"error": e.0}),
        },
        "pdf_underlay" => match underlay::sniff(&bytes) {
            Some(underlay::Kind::Pdf) => {
                let pages = underlay::pdf_page_count(&bytes).unwrap();
                let size = underlay::pdf_page_size(&bytes, 1).unwrap();
                let lines = underlay::pdf_lines(&bytes, 1).map(|l| l.len()).unwrap_or(0);
                let raster = underlay::rasterize_pdf(&bytes, 1, 0.25).unwrap();
                json!({"kind": "pdf", "pages": pages, "page_px": size, "lines": lines, "raster_px": [raster.width, raster.height]})
            }
            Some(kind) => match underlay::decode_image(&bytes) {
                Ok(r) => json!({"kind": kind.media_type(), "size_px": [r.width, r.height]}),
                Err(e) => json!({"error": format!("{e:?}")}),
            },
            None => json!({"error": "unsupported"}),
        },
        f => panic!("format lu sans lecteur dans le test du corpus : {f}"),
    }
}

fn project_summary(p: &plancraft_model::Project) -> Value {
    let walls: usize = p.levels.iter().map(|l| l.walls.len()).sum();
    let openings: usize = p
        .levels
        .iter()
        .flat_map(|l| &l.walls)
        .map(|w| w.openings.len())
        .sum();
    let rooms: usize = p.levels.iter().map(|l| l.rooms.len()).sum();
    let area: f64 = p
        .levels
        .iter()
        .flat_map(|l| &l.rooms)
        .map(|r| plancraft_geom::rooms::region_area(&r.polygon) / 1e6)
        .sum();
    // Sans la version du format : un projet lu est toujours migré à la version courante.
    json!({
        "levels": p.levels.len(),
        "walls": walls,
        "openings": openings,
        "rooms": rooms,
        "room_area_m2": (area * 100.0).round() / 100.0 + 0.0,
    })
}

/// Chaque fichier du corpus est lu par le lecteur de son format, et le résumé de lecture est
/// celui de `expected.json`.
#[test]
fn lecture_du_corpus() {
    generate();
    let mut got = BTreeMap::new();
    for f in read_formats() {
        if EXEMPT.iter().any(|(id, _)| *id == f) {
            continue;
        }
        for path in main_files(f) {
            let rel = path
                .strip_prefix(corpus())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            got.insert(rel, summary(f, &path));
        }
    }
    let file = corpus().join("expected.json");
    if update() {
        std::fs::write(&file, serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
    }
    let expected: BTreeMap<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let mut diffs = Vec::new();
    for (k, v) in &got {
        match expected.get(k) {
            None => diffs.push(format!("{k} : absent de expected.json, lu {v}")),
            Some(e) if e != v => diffs.push(format!("{k} :\n  attendu {e}\n  obtenu  {v}")),
            _ => {}
        }
    }
    for k in expected.keys() {
        if !got.contains_key(k) {
            diffs.push(format!("{k} : dans expected.json mais plus dans le corpus"));
        }
    }
    let text = if diffs.is_empty() {
        format!("- **corpus** : {} fichiers lus comme attendu\n", got.len())
    } else {
        format!("#### Échec : lecture du corpus\n\n{}\n", diffs.join("\n"))
    };
    std::fs::write(out_dir().join("corpus.md"), &text).unwrap();
    assert!(diffs.is_empty(), "{text}");
}

// --- Fichiers produits par le projet -----------------------------------------------------------

/// Réécrit les fichiers du corpus produits par PlanCraft (`PLANCRAFT_UPDATE_CORPUS=1`) : blocs,
/// JSON du modèle, exports DXF, glTF et OBJ, SVG source des images de décalque. Les fichiers
/// tiers et convertis par des outils indépendants sont produits par
/// `tests/corpus/tools/make_corpus.sh`.
fn generate() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if !update() {
        return;
    }
    ONCE.call_once(|| {
        let write = |rel: &str, bytes: &[u8]| {
            let p = corpus().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        };
        // Blocs de la bibliothèque de l'utilisateur.
        let mut b = Bench::new("Blocs");
        let l0 = b.level(0);
        let place = |b: &mut Bench, item: &str, at: [i32; 2]| -> String {
            b.ok("library.place", json!({"item_id": item, "level_id": l0, "point": at}))["object_id"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let salon = vec![
            place(&mut b, "sofa-3", [1500, 1500]),
            place(&mut b, "coffee-table", [1500, 2600]),
            place(&mut b, "armchair", [3000, 2600]),
        ];
        let repas = vec![
            place(&mut b, "dining-table-6", [6000, 1500]),
            place(&mut b, "chair", [5400, 1000]),
            place(&mut b, "chair", [6600, 1000]),
        ];
        let chambre = vec![
            place(&mut b, "bed-double", [1500, 6000]),
            place(&mut b, "side-table", [400, 5200]),
        ];
        for (name, ids, at) in [
            ("salon", salon, [1000, 1000]),
            ("coin-repas", repas, [5000, 800]),
            ("chambre", chambre, [300, 5000]),
        ] {
            let id = b.ok(
                "block.save",
                json!({"object_ids": ids, "name": name, "insertion_point": at}),
            )["block_id"]
                .clone();
            let path = format!("/{name}.plancraft-block");
            b.reg
                .execute("block.export", json!({"block_id": id, "path": path}), &mut b.ws)
                .unwrap();
            write(&format!("plancraft_block/{name}.plancraft-block"), &b.written(&path));
        }
        // JSON du modèle : version courante de deux projets de référence.
        for name in ["maison-plain-pied", "appartement"] {
            let r = reference::build(name);
            let mut v: Value =
                serde_json::from_slice(&plancraft_model::write_project(r.project())).unwrap();
            v.sort_all_objects();
            write(
                &format!("project_json/{name}.json"),
                (serde_json::to_string_pretty(&v).unwrap() + "\n").as_bytes(),
            );
        }
        // Exports du projet de référence de plain-pied.
        let mut r = reference::build("maison-plain-pied");
        let l = r.level(0);
        r.ok("export.dxf", json!({"path": "/m.dxf", "level_id": l}));
        write("dxf/plancraft-maison-plain-pied-r2013.dxf", &r.written("/m.dxf"));
        r.ok("export.gltf", json!({"path": "/m.glb"}));
        write("gltf/plancraft-maison-plain-pied.glb", &r.written("/m.glb"));
        r.ok("export.obj", json!({"path": "/plancraft-maison-plain-pied.obj"}));
        write("obj/plancraft-maison-plain-pied.obj", &r.written("/plancraft-maison-plain-pied.obj"));
        write("obj/plancraft-maison-plain-pied.mtl", &r.written("/plancraft-maison-plain-pied.mtl"));
        // IFC : projet de référence à trois niveaux.
        let mut c = reference::build("maison-r1-cave");
        c.ok("export.ifc", json!({"path": "/m.ifc"}));
        write("ifc/plancraft-maison-r1-cave.ifc", &c.written("/m.ifc"));
        r.ok(
            "view.export",
            json!({"view": "plan", "level_id": l, "format": "svg", "path": "/plan.svg", "scale": "1:50"}),
        );
        write("tools/plan-maison-plain-pied.svg", &r.written("/plan.svg"));
        // PDF de deux pages écrit par le lecteur de décalque lui-même (pages de tailles
        // différentes, tracés vectoriels).
        write(
            "pdf_underlay/plancraft-deux-pages.pdf",
            &underlay::minimal_pdf(&[([595.0, 842.0], "0 0 m 500 700 l S"), ([842.0, 595.0], "10 10 m 800 10 l 800 500 l S")]),
        );
    });
}
