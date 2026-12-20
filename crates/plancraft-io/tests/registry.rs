//! S12.8 : registre des formats et table `docs/formats.md`.

use std::collections::HashSet;

use plancraft_io::{filtered, formats, markdown, Direction, Level};

/// REQ-01 : chaque format est déclaré avec nom, version, sens, niveau, extension et
/// bibliothèque ; identifiants uniques ; les formats attendus sont présents.
#[test]
fn req01_tous_les_formats_declares() {
    let all = formats();
    let mut ids = HashSet::new();
    for f in &all {
        assert!(ids.insert(f.id), "identifiant en double : {}", f.id);
        assert!(!f.name.is_empty(), "{} : nom vide", f.id);
        assert!(!f.version.is_empty(), "{} : version vide", f.id);
        assert!(f.extension.starts_with('.'), "{} : extension", f.id);
        assert!(!f.library.is_empty(), "{} : bibliothèque vide", f.id);
        assert!(f.story.starts_with('S'), "{} : story", f.id);
    }
    for id in [
        "plancraft",
        "project_json",
        "gltf",
        "ifc4",
        "dxf",
        "pdf",
        "dwg",
    ] {
        assert!(ids.contains(id), "format absent : {id}");
    }
    let plancraft = all.iter().find(|f| f.id == "plancraft").unwrap();
    assert_eq!(plancraft.level, Level::Complete);
    assert_eq!(plancraft.direction, Direction::Both);
    assert!(plancraft
        .version
        .contains(&plancraft_model::SCHEMA_VERSION.to_string()));
}

/// REQ-02 : un format partiel ou prévu liste ses manques ; un format complet n'en liste pas.
#[test]
fn req02_format_partiel_liste_ses_manques() {
    let all = formats();
    let partial: Vec<_> = all.iter().filter(|f| f.level == Level::Partial).collect();
    assert!(!partial.is_empty());
    for f in &partial {
        assert!(!f.missing.is_empty(), "{} : manques absents", f.id);
    }
    for f in all.iter().filter(|f| f.level == Level::Complete) {
        assert!(
            f.missing.is_empty(),
            "{} : manques sur un format complet",
            f.id
        );
    }
    for f in all.iter().filter(|f| f.level == Level::Planned) {
        assert!(
            !f.missing.is_empty(),
            "{} : format prévu sans manques",
            f.id
        );
    }
    let json = serde_json::to_value(partial[0]).unwrap();
    assert_eq!(json["level"], "partial");
}

/// REQ-05 : chaque ligne donne une licence ; DWG passe par un outil externe dont la licence
/// est notée, hors produit.
#[test]
fn req05_licence_et_outil_externe_dwg() {
    for f in formats() {
        assert!(!f.license.is_empty(), "{} : licence vide", f.id);
    }
    let dwg = formats().into_iter().find(|f| f.id == "dwg").unwrap();
    assert!(dwg.library.contains("outil externe"), "{}", dwg.library);
    assert!(dwg.library.contains("LibreDWG"));
    assert!(dwg.license.contains("GPL-3.0"));
    assert!(dwg.license.contains("hors produit"));
}

/// Filtre par sens : `read` garde les formats lus (et lus-écrits), `both` seulement les
/// formats lus et écrits.
#[test]
fn filtre_par_sens() {
    let read = filtered(Some(Direction::Read));
    assert!(read.iter().all(|f| f.direction != Direction::Write));
    assert!(read.iter().any(|f| f.id == "e57"));
    assert!(!read.iter().any(|f| f.id == "pdf"));
    let both = filtered(Some(Direction::Both));
    assert!(both.iter().all(|f| f.direction == Direction::Both));
    assert_eq!(filtered(None).len(), formats().len());
}

/// REQ-03 (contenu) : la table liste glTF 2.0, IFC 4, DXF et PDF avec leur niveau.
#[test]
fn req03_table_markdown() {
    let md = markdown();
    assert!(md.starts_with("<!-- Fichier généré"));
    for f in formats() {
        assert!(md.contains(&format!("(`{}`)", f.id)), "{} absent", f.id);
    }
    let line = |id: &str| {
        md.lines()
            .find(|l| l.contains(&format!("(`{id}`)")))
            .unwrap()
            .to_string()
    };
    assert!(line("gltf").contains("glTF 2.0") && line("gltf").contains("partiel"));
    assert!(line("ifc4").contains("IFC 4") && line("ifc4").contains("partiel"));
    assert!(line("ifc4_import").contains("IFC 4.3") && line("ifc4_import").contains("partiel"));
    assert!(line("dxf").contains("R2013") && line("dxf").contains("partiel"));
    assert!(line("pdf").contains("PDF 1.7"));
    assert!(line("png_view").contains("complet") && line("svg").contains("SVG 1.1"));
    assert!(md.contains("## Manques des formats partiels"));
}
