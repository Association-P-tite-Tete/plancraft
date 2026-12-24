//! Outil « Mur » de la vue plan (S03.1, REQ-19 à REQ-22), piloté sans interface.

use std::sync::Arc;

use plancraft_commands::{registry, SystemEnv, Workspace};
use plancraft_model::{LengthUnit, ProjectId};
use plancraft_render::tools::{parse_length, ToolEvent, WallTool};
use serde_json::json;

fn tool() -> WallTool {
    WallTool::new("doc-1", ProjectId::from_u128(2), LengthUnit::Millimeter)
}

#[test]
fn req19_longueur_au_clavier() {
    let mut t = tool();
    t.handle(ToolEvent::Click([0.0, 0.0]));
    t.handle(ToolEvent::Move([800.0, 0.0]));
    for c in "3500".chars() {
        t.handle(ToolEvent::Char(c));
    }
    assert_eq!(t.current_length(), Some(3500.0));
    assert!(t.handle(ToolEvent::Enter).is_none());
    assert_eq!(t.points(), [[0.0, 0.0], [3500.0, 0.0]]);
    // Direction du curseur, unité tapée.
    t.handle(ToolEvent::Move([3500.0, 10.0]));
    for c in "2,5m".chars() {
        t.handle(ToolEvent::Char(c));
    }
    t.handle(ToolEvent::Enter);
    assert_eq!(t.points()[2], [3500.0, 2500.0]);
    assert_eq!(parse_length("350", LengthUnit::Centimeter), Some(3500.0));
    assert_eq!(parse_length("abc", LengthUnit::Millimeter), None);
}

#[test]
fn req20_echap_garde_les_murs_poses() {
    let mut t = tool();
    t.handle(ToolEvent::Click([0.0, 0.0]));
    t.handle(ToolEvent::Click([4000.0, 0.0]));
    t.handle(ToolEvent::Click([4000.0, 3000.0]));
    let call = t.handle(ToolEvent::Escape).expect("chaîne terminée");
    assert_eq!(call.command, "wall.create");
    assert_eq!(
        call.input["points"],
        json!([[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0]])
    );
    assert!(call.input.get("closed").is_none());
    // Outil prêt pour une nouvelle chaîne.
    assert!(t.points().is_empty());
    assert!(t.handle(ToolEvent::Escape).is_none());
}

#[test]
fn req21_clic_sur_le_premier_point_ferme() {
    let mut t = tool();
    t.thickness = Some(300.0);
    for p in [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]] {
        assert!(t.handle(ToolEvent::Click(p)).is_none());
    }
    let call = t
        .handle(ToolEvent::Click([10.0, -20.0]))
        .expect("chaîne fermée");
    assert_eq!(call.input["closed"], json!(true));
    assert_eq!(call.input["points"].as_array().unwrap().len(), 4);
    assert_eq!(call.input["thickness"], json!(300.0));
}

#[test]
fn req22_un_seul_appel_par_trace() {
    // Tracé interactif de 3 segments exécuté sur le registre : une seule opération au journal.
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::with_data_dir(
        std::env::temp_dir().join("plancraft-wall-tool"),
    )));
    let doc = reg
        .execute("project.new", json!({"name": "Maison"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id;
    let mut t = WallTool::new(doc.clone(), level, LengthUnit::Centimeter);
    let mut calls = Vec::new();
    for e in [
        ToolEvent::Click([0.0, 0.0]),
        ToolEvent::Move([5000.0, 0.0]),
        ToolEvent::Click([5000.0, 0.0]),
        ToolEvent::Click([5000.0, 4000.0]),
        ToolEvent::Move([0.0, 4000.0]),
        ToolEvent::Char('5'),
        ToolEvent::Char('0'),
        ToolEvent::Char('0'),
        ToolEvent::Enter,
        ToolEvent::Escape,
    ] {
        calls.extend(t.handle(e));
    }
    assert_eq!(calls.len(), 1);
    for c in &calls {
        reg.execute(c.command, c.input.clone(), &mut ws).unwrap();
    }
    let history = reg
        .execute("history.list", json!({"doc": doc}), &mut ws)
        .unwrap()
        .output;
    let ops = history["ops"].as_array().expect("journal");
    assert_eq!(ops.len(), 1, "{ops:?}");
    assert_eq!(ops[0]["command"], "wall.create");
    assert_eq!(ws.docs[&doc].project.levels[0].walls.len(), 3);
    assert_eq!(ws.docs[&doc].project.levels[0].walls[2].end, [0.0, 4000.0]);
}

/// Réglages d'accrochage du projet (S24.18/REQ-05, REQ-07) : la souris trace droit, le contour se
/// ferme sur son premier point, une face arrête le tracé, Alt rend le curseur brut.
#[test]
fn angles_contraints_a_la_souris() {
    let mut t = tool();
    t.snap_settings = Some(plancraft_model::snap::SnapSettings::default());
    t.handle(ToolEvent::Click([0.0, 0.0]));
    // Presque horizontal, longueur tapée : mur horizontal.
    t.handle(ToolEvent::Move([5000.0, 90.0]));
    for c in "8000".chars() {
        t.handle(ToolEvent::Char(c));
    }
    t.handle(ToolEvent::Enter);
    assert_eq!(t.points()[1], [8000.0, 0.0]);
    t.handle(ToolEvent::Move([8100.0, -3000.0]));
    for c in "5000".chars() {
        t.handle(ToolEvent::Char(c));
    }
    t.handle(ToolEvent::Enter);
    assert_eq!(t.points()[2], [8000.0, -5000.0]);
    // Le premier point reste une cible : le contour se ferme.
    let call = t.handle(ToolEvent::Click([20.0, -20.0])).unwrap();
    assert_eq!(call.input["closed"], true);

    // Une face à portée arrête le tracé contraint à 45°.
    t.snap_targets = vec![plancraft_render::tools::SnapTarget::Segment(
        [3000.0, -9000.0],
        [3000.0, 9000.0],
    )];
    t.handle(ToolEvent::Click([0.0, 0.0]));
    t.handle(ToolEvent::Move([2980.0, 2950.0]));
    let end = *t.preview().last().unwrap();
    assert!(
        (end[0] - 3000.0).abs() < 1e-6 && (end[1] - 3000.0).abs() < 1e-6,
        "{end:?}"
    );

    // Alt maintenu : point brut.
    t.suspended = true;
    t.handle(ToolEvent::Move([2980.0, 2950.0]));
    assert_eq!(*t.preview().last().unwrap(), [2980.0, 2950.0]);
}
