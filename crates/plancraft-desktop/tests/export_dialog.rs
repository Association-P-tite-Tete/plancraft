//! S24.16 : dialogue Exporter et imprimer, piloté comme le fait la coquille : formats et
//! options depuis le registre, export en tâche avec progression, annulation, erreurs, mémoire
//! des options, PDF d'impression.

use std::sync::Arc;

use plancraft_commands::SystemEnv;
use plancraft_desktop::export::{ExportRequest, ExportState};
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Map, Value};

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-export-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn file(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Projet « Maison » avec des murs et `sheets` feuilles.
fn app(dir: &Dir, sheets: usize) -> (Desktop, String, Vec<String>) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.new_project("Maison").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level,
                "points": [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]], "closed": true }),
    )
    .unwrap();
    let ids = (0..sheets)
        .map(|i| {
            let out = d
                .execute(
                    "sheet.create",
                    json!({ "doc": doc, "name": format!("Feuille {}", i + 1), "format": "A4",
                            "orientation": "landscape" }),
                )
                .unwrap();
            out["sheet_id"].as_str().unwrap().to_owned()
        })
        .collect();
    (d, doc, ids)
}

fn request(format: &str, path: &str, options: Value) -> ExportRequest {
    ExportRequest {
        format: format.into(),
        path: path.into(),
        options: options.as_object().cloned().unwrap_or_else(Map::new),
        sheet_ids: None,
    }
}

/// REQ-01 : les formats écrits dont la commande est dans l'application, nom du projet proposé.
#[test]
fn req01_formats_de_l_application() {
    let dir = Dir::new("formats");
    let (mut d, ..) = app(&dir, 0);
    let dialog = d.export_dialog().unwrap();
    let ids: Vec<&str> = dialog.formats.iter().map(|f| f.id.as_str()).collect();
    for id in [
        "pdf", "dxf", "ifc4", "svg", "png_view", "gltf", "obj", "usdz", "print3d", "bcf",
    ] {
        assert!(ids.contains(&id), "{id} absent : {ids:?}");
    }
    assert!(
        !ids.contains(&"plancraft"),
        "le projet s'enregistre, il ne s'exporte pas"
    );
    assert_eq!(dialog.file_stem, "Maison");
    let pdf = dialog.formats.iter().find(|f| f.id == "pdf").unwrap();
    assert_eq!(pdf.command, "export.pdf");
    assert_eq!(pdf.extensions, [".pdf"]);
    assert!(pdf.long_running);
    let svg = dialog.formats.iter().find(|f| f.id == "svg").unwrap();
    assert_eq!(svg.fixed["format"], "svg");
    // Nom proposé : l'extension du fichier réellement écrit (glTF binaire).
    let gltf = dialog.formats.iter().find(|f| f.id == "gltf").unwrap();
    assert_eq!(gltf.extensions[0], ".glb");
}

/// REQ-13 : chaque format a une ligne et une seule dans la fenêtre Exporter, dite en français et en
/// anglais ; le PDF des feuilles est dans la fenêtre Imprimer.
#[test]
fn req13_formats_ranges_par_usage() {
    let dir = Dir::new("groupes");
    let (mut d, ..) = app(&dir, 1);
    let dialog = d.export_dialog().unwrap();
    let mut listed: Vec<&str> = dialog
        .groups
        .iter()
        .flat_map(|g| &g.families)
        .flat_map(|f| &f.formats)
        .map(String::as_str)
        .collect();
    let mut expected: Vec<&str> = dialog.formats.iter().map(|f| f.id.as_str()).collect();
    expected.retain(|id| *id != "pdf");
    listed.sort_unstable();
    expected.sort_unstable();
    assert_eq!(listed, expected);
    let ids: Vec<&str> = dialog.groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(
        ids,
        ["pro", "show", "solid"],
        "un nouveau format attend son usage"
    );
    for lang in ["fr", "en"] {
        let known = |key: String| {
            assert!(
                plancraft_commands::i18n::has_key(lang, &key),
                "{lang} {key}"
            );
        };
        for g in &dialog.groups {
            known(format!("export-group-{}", g.id));
            for f in &g.families {
                for part in ["", "-hint", "-detail"] {
                    known(format!("export-family-{}{part}", f.id));
                }
            }
        }
    }
    let image = dialog.groups[1].families.iter().find(|f| f.id == "image");
    assert_eq!(image.unwrap().extensions, [".png", ".svg"]);
    let maquette = dialog.groups[2].families.last().unwrap();
    assert_eq!(maquette.extensions, [".stl", ".3mf"]);
    // Le réglage qui compte d'abord ; ceux d'un spécialiste sous « Plus de réglages ».
    let dxf = dialog.formats.iter().find(|f| f.id == "dxf").unwrap();
    let option = |name: &str| dxf.options.iter().find(|o| o.name == name).unwrap();
    assert!(option("level_id").main && !option("version").main);
    assert_eq!(option("level_id").empty, "Niveau affiché");
}

/// REQ-11 : enregistrer un PDF ne change pas le format que propose la fenêtre Exporter.
#[test]
fn req11_le_pdf_ne_change_pas_le_format_propose() {
    let dir = Dir::new("memoire-pdf");
    let (mut d, ..) = app(&dir, 1);
    for (format, file) in [("dxf", "maison.dxf"), ("pdf", "maison.pdf")] {
        d.export_start(request(format, &dir.file(file), json!({})))
            .unwrap();
        assert_eq!(d.export_wait(60_000).state, ExportState::Done);
    }
    assert_eq!(d.export_dialog().unwrap().format.as_deref(), Some("dxf"));
}

/// REQ-02 : options du schéma hors `doc` et `path` ; DXF : version, format, niveau ou feuille.
#[test]
fn req02_options_depuis_le_schema() {
    let dir = Dir::new("options");
    let (mut d, ..) = app(&dir, 1);
    let dialog = d.export_dialog().unwrap();
    let dxf = dialog.formats.iter().find(|f| f.id == "dxf").unwrap();
    let names: Vec<&str> = dxf.options.iter().map(|o| o.name.as_str()).collect();
    assert!(names.contains(&"version"), "{names:?}");
    assert!(names.contains(&"sheet_id"), "{names:?}");
    assert!(names.contains(&"level_id"), "{names:?}");
    assert!(!names.contains(&"doc") && !names.contains(&"path"));
    // `format` est imposé par le format choisi (DXF ou DWG) : pas une option.
    assert!(!names.contains(&"format"), "{names:?}");
    let sheet = dxf.options.iter().find(|o| o.name == "sheet_id").unwrap();
    assert_eq!(sheet.choices.len(), 1);
    assert_eq!(sheet.choices[0].label, "Feuille 1");
    // Libellé traduit (INV-6).
    let pdfa = dialog
        .formats
        .iter()
        .find(|f| f.id == "pdf")
        .unwrap()
        .options
        .iter()
        .find(|o| o.name == "pdfa")
        .unwrap();
    assert_eq!(pdfa.label, "PDF/A (archivage)");
    // Vue exportée obligatoire : premier choix proposé.
    let svg = dialog.formats.iter().find(|f| f.id == "svg").unwrap();
    let view = svg.options.iter().find(|o| o.name == "view").unwrap();
    assert!(view.required);
    assert_eq!(view.value, "plan");
}

/// INV-6 : chaque format et chaque option du dialogue a son libellé en français et en anglais ;
/// un nouvel export sans ses clés échoue ici.
#[test]
fn req02_libelles_traduits() {
    let dir = Dir::new("libelles");
    let (mut d, doc, _) = app(&dir, 1);
    d.execute(
        "elevation.create",
        json!({ "doc": doc, "kind": "facade", "direction": "south" }),
    )
    .unwrap();
    let dialog = d.export_dialog().unwrap();
    for lang in ["fr", "en"] {
        for f in &dialog.formats {
            let key = format!("export-format-{}", f.id);
            assert!(
                plancraft_commands::i18n::has_key(lang, &key),
                "{lang} {key}"
            );
            for o in &f.options {
                let key =
                    format!("export-option-{}-{}", f.command, o.name).replace(['.', '_'], "-");
                assert!(
                    plancraft_commands::i18n::has_key(lang, &key),
                    "{lang} {key}"
                );
            }
        }
    }
}

/// REQ-02 : une façade se choisit par son nom, et la sorte de vue de l'export la suit.
#[test]
fn req02_facade_exportee() {
    let dir = Dir::new("facade");
    let (mut d, doc, _) = app(&dir, 0);
    let svg = |d: &mut Desktop| {
        let dialog = d.export_dialog().unwrap();
        dialog.formats.into_iter().find(|f| f.id == "svg").unwrap()
    };
    // Sans façade ni coupe : seulement le plan.
    let f = svg(&mut d);
    assert!(f.options.iter().all(|o| o.name != "view_id"));
    let view = f.options.iter().find(|o| o.name == "view").unwrap();
    assert_eq!(view.choices.len(), 1);
    let out = d
        .execute(
            "elevation.create",
            json!({ "doc": doc, "kind": "facade", "direction": "south" }),
        )
        .unwrap();
    let f = svg(&mut d);
    let choice = &f
        .options
        .iter()
        .find(|o| o.name == "view_id")
        .unwrap()
        .choices[0];
    assert!(out.to_string().contains(choice.value.as_str().unwrap()));
    assert!(!choice.label.is_empty());
    let path = dir.file("facade.svg");
    d.export_start(request(
        "svg",
        &path,
        json!({ "view": "plan", "view_id": choice.value }),
    ))
    .unwrap();
    let s = d.export_wait(60_000);
    assert_eq!(s.state, ExportState::Done, "{s:?}");
    assert!(std::fs::read_to_string(&path).unwrap().contains("<svg"));
}

/// REQ-04 : la maquette imprimable s'écrit en STL ou en 3MF, l'extension suit l'option.
#[test]
fn req04_extension_selon_l_option() {
    let dir = Dir::new("maquette");
    let (mut d, ..) = app(&dir, 0);
    let dialog = d.export_dialog().unwrap();
    let f = dialog.formats.iter().find(|f| f.id == "print3d").unwrap();
    let ext = |o: Value| f.extension(o.as_object().unwrap()).to_owned();
    assert_eq!(ext(json!({ "format": "3mf" })), ".3mf");
    assert_eq!(ext(json!({ "format": "stl" })), ".stl");
    assert_eq!(ext(json!({})), ".stl");
    let scale = f.options.iter().find(|o| o.name == "scale").unwrap();
    assert!(scale.required);
    for name in ["maquette.stl", "maquette.3mf"] {
        let path = dir.file(name);
        let format = name.rsplit('.').next().unwrap();
        d.export_start(request(
            "print3d",
            &path,
            json!({ "format": format, "scale": 100.0 }),
        ))
        .unwrap();
        let s = d.export_wait(60_000);
        assert_eq!(s.state, ExportState::Done, "{s:?}");
        assert!(std::path::Path::new(&path).exists());
    }
}

/// REQ-03 : le PDF propose ses feuilles ; un export de 2 feuilles cochées sur 3 fait 2 pages.
#[test]
fn req03_feuilles_cochees() {
    let dir = Dir::new("feuilles");
    let (mut d, _, sheets) = app(&dir, 3);
    let dialog = d.export_dialog().unwrap();
    assert_eq!(dialog.sheets.len(), 3);
    assert!(
        dialog
            .formats
            .iter()
            .find(|f| f.id == "pdf")
            .unwrap()
            .sheets
    );
    assert!(
        !dialog
            .formats
            .iter()
            .find(|f| f.id == "ifc4")
            .unwrap()
            .sheets
    );
    let path = dir.file("maison.pdf");
    let mut req = request("pdf", &path, json!({}));
    req.sheet_ids = Some(sheets[..2].to_vec());
    d.export_start(req).unwrap();
    let s = d.export_wait(60_000);
    assert_eq!(s.state, ExportState::Done, "{s:?}");
    assert_eq!(s.output["pages"], 2, "{s:?}");
    assert!(std::path::Path::new(&path).exists());
}

/// REQ-06 : un export long publie sa progression et finit à 100 %.
#[test]
fn req06_progression() {
    let dir = Dir::new("progression");
    let (mut d, ..) = app(&dir, 0);
    let path = dir.file("maison.ifc");
    let s = d.export_start(request("ifc4", &path, json!({}))).unwrap();
    assert!(s.cancellable);
    let s = d.export_wait(60_000);
    assert_eq!(s.state, ExportState::Done, "{s:?}");
    assert_eq!(s.percent, 100);
    assert!(!s.message.is_empty());
    assert!(std::path::Path::new(&path).exists());
}

/// REQ-07 : annuler un export long rend `cancelled` et ne laisse aucun fichier.
#[test]
fn req07_annulation_sans_fichier() {
    let dir = Dir::new("annulation");
    let (mut d, ..) = app(&dir, 0);
    d.export_throttle(300);
    let path = dir.file("maison.ifc");
    d.export_start(request("ifc4", &path, json!({}))).unwrap();
    d.export_cancel();
    let s = d.export_wait(60_000);
    assert_eq!(s.state, ExportState::Cancelled, "{s:?}");
    assert_eq!(s.error.as_ref().unwrap().code, "cancelled");
    let left: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name())
        .filter(|n| n != "donnees")
        .collect();
    assert!(left.is_empty(), "fichiers restants : {left:?}");
}

/// REQ-08 : chemin non inscriptible : message traduit, options gardées (rien n'est retenu).
#[test]
fn req08_erreur_d_ecriture() {
    let dir = Dir::new("erreur");
    let (mut d, ..) = app(&dir, 0);
    let path = dir.file("absent/sous/dossier.dxf");
    d.export_start(request("dxf", &path, json!({ "version": "R2013" })))
        .unwrap();
    let s = d.export_wait(60_000);
    assert_eq!(s.state, ExportState::Failed, "{s:?}");
    let e = s.error.unwrap();
    assert!(!e.message.is_empty() && e.message != e.code, "{e:?}");
    assert!(
        d.export_dialog().unwrap().format.is_none(),
        "échec : rien de retenu"
    );
}

/// REQ-11 : après un export réussi, format et options sont présélectionnés pour ce projet, sans
/// modifier le projet.
#[test]
fn req11_options_retenues() {
    let dir = Dir::new("memoire");
    let (mut d, ..) = app(&dir, 0);
    let before = d.modified();
    let path = dir.file("maison.dxf");
    d.export_start(request("dxf", &path, json!({ "version": "R2013" })))
        .unwrap();
    assert_eq!(d.export_wait(60_000).state, ExportState::Done);
    assert_eq!(d.modified(), before, "le projet n'est pas modifié");
    let dialog = d.export_dialog().unwrap();
    assert_eq!(dialog.format.as_deref(), Some("dxf"));
    let dxf = dialog.formats.iter().find(|f| f.id == "dxf").unwrap();
    let version = dxf.options.iter().find(|o| o.name == "version").unwrap();
    assert_eq!(version.value, "R2013");
}

/// REQ-09 : l'impression passe par le PDF des feuilles cochées.
#[test]
fn req09_pdf_d_impression() {
    let dir = Dir::new("impression");
    let (mut d, _, sheets) = app(&dir, 2);
    let path = dir.file("impression.pdf");
    let out = d.print_pdf(Some(sheets.clone()), &path).unwrap();
    assert_eq!(out["pages"], 2);
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
}

/// Commande d'impression du système (REQ-09, appel simulé).
#[test]
fn req09_commande_d_impression_du_systeme() {
    use plancraft_desktop::export::print_command;
    let (p, args) = print_command("windows", "C:\\t\\a.pdf");
    assert_eq!(p, "powershell");
    assert!(args.iter().any(|a| a.contains("-Verb Print")), "{args:?}");
    assert!(args.iter().any(|a| a.contains("C:\\t\\a.pdf")));
    let (p, args) = print_command("macos", "/tmp/a.pdf");
    assert_eq!((p, args), ("open", vec!["/tmp/a.pdf".to_owned()]));
    let (p, args) = print_command("linux", "/tmp/a.pdf");
    assert_eq!((p, args), ("xdg-open", vec!["/tmp/a.pdf".to_owned()]));
}

/// Format inconnu : erreur traduite, rien ne démarre.
#[test]
fn format_inconnu() {
    let dir = Dir::new("inconnu");
    let (mut d, ..) = app(&dir, 0);
    let e = d
        .export_start(request("e57", &dir.file("x.e57"), json!({})))
        .unwrap_err();
    assert_eq!(e.code, "format_not_supported");
    assert_eq!(d.export_status().state, ExportState::Idle);
}

/// S14.17 : « Partager pour revue » écrit un dossier, avec les feuilles cochées.
#[test]
fn s14_17_dossier_de_revue() {
    let dir = Dir::new("revue");
    let (mut d, _, ids) = app(&dir, 2);
    let dialog = d.export_dialog().unwrap();
    let (format, stem) = dialog.target("review").unwrap();
    assert_eq!(stem, "Maison - revue");
    assert!(format.sheets && format.long_running && format.extensions.is_empty());
    assert_eq!(format.folder.as_ref().unwrap().entry, "index.html");
    let mut req = request("review", &dir.file("Maison - revue"), json!({}));
    req.sheet_ids = Some(vec![ids[0].clone()]);
    d.export_start(req).unwrap();
    let s = d.export_wait(120_000);
    assert_eq!(s.state, ExportState::Done, "{:?}", s.error);
    let page = std::fs::read_to_string(dir.0.join("Maison - revue/index.html")).unwrap();
    assert!(page.contains("Maison") && page.contains("review-pdf"));
}

/// « Partager pour revue » : les feuilles dont le cartouche montre l'adresse du chantier sont connues
/// avant l'envoi.
#[test]
fn s14_17_feuilles_avec_adresse() {
    let dir = Dir::new("adresse");
    let (mut d, doc, ids) = app(&dir, 2);
    let template = d.execute("titleblock.list", json!({ "doc": doc })).unwrap()["titleblocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| {
            t["fields"]
                .as_array()
                .unwrap()
                .contains(&json!("site_address"))
        })
        .unwrap()["titleblock_id"]
        .clone();
    d.execute(
        "titleblock.apply",
        json!({ "doc": doc, "sheet_ids": [ids[0]], "titleblock_id": template }),
    )
    .unwrap();
    let shown = |d: &mut Desktop| -> Vec<bool> {
        let sheets = d.export_dialog().unwrap().sheets;
        sheets.iter().map(|s| s.shows_address).collect()
    };
    assert_eq!(shown(&mut d), [false, false]);
    d.execute(
        "project.set_info",
        json!({ "doc": doc, "site_address": { "lines": ["1 rue de l'Exemple"], "city": "Ville" } }),
    )
    .unwrap();
    assert_eq!(shown(&mut d), [true, false]);
}

/// S14.17/REQ-06 : ouvrir des remarques reçues montre le panneau qui les liste.
#[test]
fn s14_17_remarques_recues() {
    let dir = Dir::new("remarques");
    let (mut d, doc, _) = app(&dir, 0);
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/corpus/bcf/plancraft-deux-remarques.bcf"
    );
    d.open_any(file).unwrap();
    let list = d.execute("issue.list", json!({ "doc": doc })).unwrap();
    assert_eq!(list["issues"].as_array().unwrap().len(), 2);
    assert_eq!(d.layout().unwrap()["active"]["right"], "issues");

    // Ce qui n'a pas été repris se dit dans le panneau, tant que l'import n'est pas annulé.
    let missing = list["issues"].as_array().unwrap().iter();
    let missing: usize = missing
        .map(|i| i["missing_guids"].as_array().unwrap().len())
        .sum();
    let notes = d.status().issue_notes;
    assert_eq!(notes.len(), usize::from(missing > 0), "{notes:?}");
    assert!(notes.iter().all(|n| n.contains("gardée")), "{notes:?}");
    let broken = dir.file("capture.bcf");
    // La capture change de nom dans l'archive : la remarque ne la trouve plus.
    let mut bytes = include_bytes!("../../../tests/corpus/bcf/bcf-client-mur.bcf").to_vec();
    let name = b"snapshot.png";
    for at in 0..bytes.len() - name.len() {
        if bytes[at..].starts_with(name) {
            bytes[at] = b'x';
        }
    }
    std::fs::write(&broken, bytes).unwrap();
    d.open_any(&broken).unwrap();
    let notes = d.status().issue_notes;
    assert!(notes[0].contains("pas pu être reprise"), "{notes:?}");
    d.execute("history.undo", json!({ "doc": doc })).unwrap();
    assert!(d.status().issue_notes.is_empty());
}
