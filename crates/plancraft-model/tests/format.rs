//! Tests de la story S01.1 côté modèle (tableau « Vérification »).

use std::path::PathBuf;

use plancraft_model::{
    format_utc_millis, migrate, project_schema, read_project, write_project, FormatError,
    LengthUnit, Level, LevelKind, Project, Timestamp, SCHEMA_VERSION,
};
use serde_json::{json, Value};
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn sample() -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Maison d'essai",
        "FR",
        None,
        Timestamp(format_utc_millis(1_796_651_100_000)),
    );
    p.levels.push(Level {
        roof_attachments: Vec::new(),
        railings: Vec::new(),
        id: id(3),
        name: "Étage".into(),
        elevation: 2700.0,
        kind: LevelKind::Storey,
        storey_height: 2550.5,
        floor_thickness: 200.0,
        walls: Vec::new(),
        rooms: Vec::new(),
        room_counter: 0,
        slabs: Vec::new(),
        slab_openings: Vec::new(),
        stairs: Vec::new(),
        underlays: Vec::new(),
        guides: Vec::new(),
        takeoff_shapes: Vec::new(),
        pipes: Vec::new(),
        cabinets: Vec::new(),
        roofs: Vec::new(),
        sketch_blocks: Vec::new(),
        worktops: Vec::new(),
        appliances: Vec::new(),
        floor_layouts: Vec::new(),
        wall_finish_zones: Vec::new(),
        drop_ceilings: Vec::new(),
        boxings: Vec::new(),
        hvac: Vec::new(),
        electrical_devices: Vec::new(),
        objects: Vec::new(),
    });
    p.levels.push(Level {
        roof_attachments: Vec::new(),
        railings: Vec::new(),
        id: id(4),
        name: "Cave".into(),
        elevation: -2400.25,
        kind: LevelKind::Storey,
        storey_height: 2200.0,
        floor_thickness: 200.0,
        walls: Vec::new(),
        rooms: Vec::new(),
        room_counter: 0,
        slabs: Vec::new(),
        slab_openings: Vec::new(),
        stairs: Vec::new(),
        underlays: Vec::new(),
        guides: Vec::new(),
        takeoff_shapes: Vec::new(),
        pipes: Vec::new(),
        cabinets: Vec::new(),
        roofs: Vec::new(),
        sketch_blocks: Vec::new(),
        worktops: Vec::new(),
        appliances: Vec::new(),
        floor_layouts: Vec::new(),
        wall_finish_zones: Vec::new(),
        drop_ceilings: Vec::new(),
        boxings: Vec::new(),
        hvac: Vec::new(),
        electrical_devices: Vec::new(),
        objects: Vec::new(),
    });
    p
}

fn schema_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/format/project.schema.json")
}

fn published_schema_text() -> String {
    let mut s = serde_json::to_string_pretty(&project_schema()).unwrap();
    s.push('\n');
    s
}

#[test]
fn req01_req02_schema_publie_a_jour() {
    let expected = published_schema_text();
    if std::env::var_os("PLANCRAFT_UPDATE_SCHEMA").is_some() {
        std::fs::write(schema_path(), &expected).unwrap();
    }
    let published = std::fs::read_to_string(schema_path()).unwrap_or_default();
    if published != expected {
        let diff: Vec<String> = published
            .lines()
            .zip(expected.lines())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(5)
            .map(|(i, (a, b))| format!("ligne {} : publié « {a} », généré « {b} »", i + 1))
            .collect();
        panic!(
            "docs/format/project.schema.json diffère du schéma généré depuis les types Rust.\n{}\n\
             Régénérer : PLANCRAFT_UPDATE_SCHEMA=1 cargo test -p plancraft-model --test format",
            if diff.is_empty() {
                "longueurs différentes".to_owned()
            } else {
                diff.join("\n")
            }
        );
    }
    let schema: Value = serde_json::from_str(&published).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    jsonschema::draft202012::meta::validate(&schema)
        .expect("schéma conforme au méta-schéma 2020-12");
}

#[test]
fn req03_req04_contenu_et_version() {
    let v: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert_eq!(v["schema_version"], json!(SCHEMA_VERSION));
    assert!(v["schema_version"].is_u64());
    for key in [
        "id",
        "name",
        "country",
        "language",
        "display_units",
        "created_at",
        "modified_at",
        "levels",
    ] {
        assert!(v.get(key).is_some(), "champ {key} absent");
    }
    assert_eq!(v["created_at"], "2026-12-07T13:45:00Z");
    // Le fichier écrit respecte le schéma publié
    let schema = project_schema();
    assert!(jsonschema::draft202012::new(&schema).unwrap().is_valid(&v));
}

#[test]
fn req05_aller_retour() {
    let p = sample();
    assert_eq!(read_project(&write_project(&p)).unwrap(), p);
    // Flottants : représentation la plus courte qui se relit identique
    let mut q = sample();
    q.levels[1].elevation = 0.1 + 0.2;
    q.levels[1].storey_height = 1000.0 / 3.0;
    assert_eq!(read_project(&write_project(&q)).unwrap(), q);
}

#[test]
fn req05_aller_retour_par_proprietes() {
    // Générateur pseudo-aléatoire déterministe (pas de dépendance) : 200 projets variés.
    let mut seed: u64 = 0x5eed;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..200 {
        let mut p = sample();
        p.name = format!("Projet {}", next() % 10_000);
        p.levels.clear();
        for i in 0..(next() % 6) {
            let f = f64::from_bits(0x3ff0_0000_0000_0000 | (next() >> 12)) * 1000.0;
            p.levels.push(Level {
                roof_attachments: Vec::new(),
                railings: Vec::new(),
                id: id(u128::from(next())),
                name: format!("N{i}"),
                elevation: f - 3000.0,
                kind: LevelKind::Storey,
                storey_height: f,
                floor_thickness: 200.0,
                walls: Vec::new(),
                rooms: Vec::new(),
                room_counter: 0,
                slabs: Vec::new(),
                slab_openings: Vec::new(),
                stairs: Vec::new(),
                underlays: Vec::new(),
                guides: Vec::new(),
                takeoff_shapes: Vec::new(),
                pipes: Vec::new(),
                cabinets: Vec::new(),
                roofs: Vec::new(),
                sketch_blocks: Vec::new(),
                worktops: Vec::new(),
                appliances: Vec::new(),
                floor_layouts: Vec::new(),
                wall_finish_zones: Vec::new(),
                drop_ceilings: Vec::new(),
                boxings: Vec::new(),
                hvac: Vec::new(),
                electrical_devices: Vec::new(),
                objects: Vec::new(),
            });
        }
        if next() % 2 == 0 {
            p.extensions
                .insert("outil".into(), json!({"n": next() % 100}));
        }
        assert_eq!(read_project(&write_project(&p)).unwrap(), p);
    }
}

#[test]
fn req06_ecriture_stable() {
    let p = sample();
    assert_eq!(write_project(&p), write_project(&p.clone()));
    // Extensions insérées dans un autre ordre : mêmes octets
    let mut a = sample();
    a.extensions.insert("b".into(), json!(1));
    a.extensions.insert("a".into(), json!({"z": 1, "y": 2}));
    let mut b = sample();
    b.extensions.insert("a".into(), json!({"y": 2, "z": 1}));
    b.extensions.insert("b".into(), json!(1));
    assert_eq!(write_project(&a), write_project(&b));
}

fn rename_title_to_name(mut v: Value) -> Result<Value, FormatError> {
    let title = v.as_object_mut().unwrap().remove("title").unwrap();
    v["name"] = title;
    Ok(v)
}

fn add_extensions(mut v: Value) -> Result<Value, FormatError> {
    v["extensions"] = json!({"migre": true});
    Ok(v)
}

#[test]
fn req07_migrations_successives() {
    // Fichier fictif en version 1 où le nom s'appelait « title », lu par un lecteur en version 3.
    let mut v1: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v1["schema_version"] = json!(1);
    let name = v1.as_object_mut().unwrap().remove("name").unwrap();
    v1["title"] = name;
    let migrated = migrate(v1, &[rename_title_to_name, add_extensions], 3).unwrap();
    assert_eq!(migrated["schema_version"], 3);
    assert_eq!(migrated["name"], "Maison d'essai");
    assert_eq!(migrated["extensions"]["migre"], true);
    // Partir de la version 2 n'applique que la seconde migration
    let mut v2: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v2["schema_version"] = json!(2);
    let m = migrate(v2, &[rename_title_to_name, add_extensions], 3).unwrap();
    assert_eq!(m["name"], "Maison d'essai");
    // Version courante : aucune migration
    let cur: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert_eq!(
        migrate(cur.clone(), plancraft_model::MIGRATIONS, SCHEMA_VERSION).unwrap(),
        cur
    );
    assert_eq!(
        plancraft_model::MIGRATIONS.len() + 1,
        SCHEMA_VERSION as usize
    );
}

#[test]
fn req08_version_future() {
    let mut v: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v["schema_version"] = json!(SCHEMA_VERSION + 1);
    let e = read_project(&serde_json::to_vec(&v).unwrap()).unwrap_err();
    assert_eq!(e.code, FormatError::SCHEMA_TOO_NEW);
    assert_eq!(e.found_version, Some(u64::from(SCHEMA_VERSION) + 1));
}

#[test]
fn req09_fichier_invalide() {
    let mut v: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v["levels"] = json!("pas une liste");
    let e = read_project(&serde_json::to_vec(&v).unwrap()).unwrap_err();
    assert_eq!(
        (e.code, e.path.as_str()),
        (FormatError::INVALID_PROJECT, "/levels")
    );
    // Champ inconnu hors extensions, pays invalide, JSON illisible
    let mut v: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v["inconnu"] = json!(1);
    assert_eq!(
        read_project(&serde_json::to_vec(&v).unwrap())
            .unwrap_err()
            .code,
        FormatError::INVALID_PROJECT
    );
    let mut v: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v["country"] = json!("France");
    assert_eq!(
        read_project(&serde_json::to_vec(&v).unwrap())
            .unwrap_err()
            .path,
        "/country"
    );
    assert_eq!(
        read_project(b"{pas du json").unwrap_err().code,
        FormatError::INVALID_PROJECT
    );
    assert_eq!(read_project(b"{}").unwrap_err().path, "/schema_version");
}

#[test]
fn req10_extensions_conservees() {
    let mut v: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v["extensions"] = json!({"outil_x": {"a": 1, "liste": [1, "deux", null]}});
    let p = read_project(&serde_json::to_vec(&v).unwrap()).unwrap();
    let back: Value = serde_json::from_slice(&write_project(&p)).unwrap();
    assert_eq!(
        back["extensions"]["outil_x"],
        json!({"a": 1, "liste": [1, "deux", null]})
    );
}

#[test]
fn req13_longueurs_en_millimetres() {
    let mut p = sample();
    p.display_units.length = LengthUnit::FootInch;
    let v: Value = serde_json::from_slice(&write_project(&p)).unwrap();
    assert_eq!(v["display_units"]["length"], "foot_inch");
    assert_eq!(v["levels"][0]["storey_height"], 2700.0);
    assert_eq!(v["levels"][1]["storey_height"], 2550.5);
}

/// S01.4 : un fichier de version 1 (niveaux sans type ni épaisseur, champ `height`) est migré.
#[test]
fn migration_v1_vers_v2_niveaux() {
    let v1 = json!({
        "schema_version": 1,
        "id": "019b0a1e-9f40-7000-8000-000000000001",
        "name": "Ancien",
        "country": "FR",
        "language": "fr-FR",
        "display_units": {"length": "centimeter", "area": "square_meter"},
        "created_at": "2026-12-07T13:45:00Z",
        "modified_at": "2026-12-07T13:45:00Z",
        "levels": [
            {"id": "019b0a1e-9f40-7000-8000-000000000002", "name": "RDC", "elevation": 0.0, "height": 2700.0},
            {"id": "019b0a1e-9f40-7000-8000-000000000003", "name": "Cave", "elevation": -2400.0, "height": 2200.0},
            {"id": "019b0a1e-9f40-7000-8000-000000000004", "name": "R+1", "elevation": 2700.0, "height": 2500.0}
        ]
    });
    let p = read_project(&serde_json::to_vec(&v1).unwrap()).unwrap();
    assert_eq!(p.schema_version, SCHEMA_VERSION);
    let kinds: Vec<LevelKind> = p.levels.iter().map(|l| l.kind).collect();
    assert_eq!(
        kinds,
        [LevelKind::GroundFloor, LevelKind::Cellar, LevelKind::Storey]
    );
    assert_eq!(p.levels[2].storey_height, 2500.0);
    assert!(p.levels.iter().all(|l| l.floor_thickness == 200.0));
    // La migration ne réécrit pas des champs déjà présents.
    let mut v = v1.clone();
    v["levels"][0]["kind"] = json!("basement");
    assert_eq!(
        plancraft_model::v1_to_v2(v).unwrap()["levels"][0]["kind"],
        "basement"
    );
}

#[test]
fn s03_1_migration_v2_vers_v3_preferences_et_murs() {
    // Fichier en version 2 : sans préférences ni murs.
    let mut v2: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v2["schema_version"] = json!(2);
    v2.as_object_mut().unwrap().remove("preferences");
    let p = read_project(&serde_json::to_vec(&v2).unwrap()).unwrap();
    assert_eq!(p.preferences.wall_thickness, 200.0);
    assert!(p.levels.iter().all(|l| l.walls.is_empty()));
    // Un mur s'enregistre dans son niveau et se relit à l'identique.
    let mut p = sample();
    p.levels[0].walls.push(plancraft_model::Wall {
        id: id(10),
        start: [0.0, 0.0],
        end: [5000.0, 0.0],
        thickness: 200.0,
        height: 2700.0,
        alignment: plancraft_model::WallAlignment::Left,
        walltype_id: None,
        reference: None,
        category: Default::default(),
        linings: Vec::new(),
        openings: Vec::new(),
        niches: Vec::new(),
        photos: Vec::new(),
        shape: None,
        contact: Default::default(),
    });
    let bytes = write_project(&p);
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains("\"alignment\": \"left\""));
    assert_eq!(read_project(&bytes).unwrap(), p);
    // Épaisseur nulle refusée par le schéma.
    let mut bad: Value = serde_json::from_slice(&bytes).unwrap();
    bad["levels"][0]["walls"][0]["thickness"] = json!(0);
    let e = read_project(&serde_json::to_vec(&bad).unwrap()).unwrap_err();
    assert_eq!(e.path, "/levels/0/walls/0/thickness");
}

/// S04.1 : un fichier de version 8 reçoit le plancher de chaque niveau, sans contour.
#[test]
fn s04_1_migration_v8_vers_v9_planchers() {
    let mut v8: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v8["schema_version"] = json!(8);
    let p = read_project(&serde_json::to_vec(&v8).unwrap()).unwrap();
    for l in &p.levels {
        assert_eq!(l.slabs, vec![plancraft_model::Slab::for_level(l.id)]);
        assert_eq!(l.slabs[0].basis, plancraft_model::SlabBasis::Level);
        assert!(l.slabs[0].polygon.is_empty());
    }
    // Identifiant dérivé du niveau : le même à chaque lecture, différent d'un niveau à l'autre.
    assert_ne!(p.levels[0].slabs[0].id, p.levels[1].slabs[0].id);
    assert_eq!(
        plancraft_model::v8_to_v9(plancraft_model::v8_to_v9(v8.clone()).unwrap()).unwrap(),
        plancraft_model::v8_to_v9(v8).unwrap()
    );
    // Planchers et types relus à l'identique.
    let mut p = sample();
    p.floor_types.push(plancraft_model::FloorType {
        id: id(20),
        name: "Dalle".into(),
        name_key: None,
        layers: vec![plancraft_model::Layer {
            material_id: "concrete".into(),
            thickness: 200.0,
            function: plancraft_model::LayerFunction::Structure,
            load_bearing: true,
        }],
    });
    p.levels[0].slabs.push(plancraft_model::Slab {
        id: id(21),
        basis: plancraft_model::SlabBasis::Room { room_id: id(22) },
        floortype_id: Some(id(20)),
        offset: -20.0,
        polygon: vec![vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0]]],
    });
    let bytes = write_project(&p);
    assert!(String::from_utf8(bytes.clone())
        .unwrap()
        .contains("\"kind\": \"room\""));
    assert_eq!(read_project(&bytes).unwrap(), p);
}

/// L'exemple minimal de docs/format/README.md est à la version courante et se lit sans erreur.
#[test]
fn exemple_minimal_de_la_documentation() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/format/README.md"),
    )
    .unwrap();
    let start = text.find("## Exemple minimal").unwrap();
    let body = &text[start..];
    let json = &body[body.find("```json\n").unwrap() + 8..];
    let json = &json[..json.find("```").unwrap()];
    let p = read_project(json.as_bytes()).unwrap();
    assert_eq!(p.schema_version, SCHEMA_VERSION);
    let l = &p.levels[0];
    assert_eq!(l.slabs, vec![plancraft_model::Slab::for_level(l.id)]);
}

/// S04.4 : plafond rampant d'une pièce relu à l'identique ; une version 9 se lit sans plafond.
#[test]
fn s04_4_plafond_de_piece() {
    let mut p = sample();
    p.levels[0].rooms.push(plancraft_model::Room {
        id: id(30),
        name: "Combles".into(),
        usage: None,
        color: None,
        polygon: vec![vec![
            [0.0, 0.0],
            [5000.0, 0.0],
            [5000.0, 4000.0],
            [0.0, 4000.0],
        ]],
        state: Default::default(),
        lot_id: None,
        label_point: None,
        ceiling: Some(plancraft_model::Ceiling {
            planes: vec![plancraft_model::CeilingPlane {
                low_line: [[0.0, 0.0], [5000.0, 0.0]],
                low_height: 1000.0,
                slope_deg: 30.0,
            }],
            max_height: Some(2300.0),
        }),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let mut bad: Value = serde_json::from_slice(&bytes).unwrap();
    bad["levels"][0]["rooms"][0]["ceiling"]["planes"][0]["slope_deg"] = json!(95);
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    let mut v9: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v9["schema_version"] = json!(9);
    assert_eq!(
        read_project(&serde_json::to_vec(&v9).unwrap())
            .unwrap()
            .schema_version,
        SCHEMA_VERSION
    );
}

#[test]
fn s04_2_tremies_aller_retour_et_migration() {
    let mut p = sample();
    p.levels[0]
        .slab_openings
        .push(plancraft_model::SlabOpening {
            id: plancraft_model::ProjectId::nil(),
            polygon: vec![[500.0, 500.0], [1500.0, 500.0], [1500.0, 3500.0]],
            usage: plancraft_model::SlabOpeningUsage::Stairs,
            guard: Some(plancraft_model::Guard {
                sides: vec![0, 1],
                height: 1000.0,
            }),
        });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["levels"][0]["slab_openings"][0]["usage"], "stairs");
    let mut bad = v.clone();
    bad["levels"][0]["slab_openings"][0]["usage"] = json!("chimney");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    // Un fichier v10 n'a pas de trémies : lu tel quel, sans réécriture.
    let mut v10: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v10["schema_version"] = json!(10);
    assert_eq!(plancraft_model::v10_to_v11(v10.clone()).unwrap(), v10);
    assert_eq!(
        read_project(&serde_json::to_vec(&v10).unwrap())
            .unwrap()
            .schema_version,
        SCHEMA_VERSION
    );
}

#[test]
fn s04_3_escaliers_aller_retour_et_migration() {
    let mut p = sample();
    let to = p.levels[0].id;
    p.levels[0].stairs.push(plancraft_model::Stair {
        id: plancraft_model::ProjectId::nil(),
        to_level_id: to,
        shape: plancraft_model::StairShape::QuarterRight,
        origin: [1000.0, 500.0],
        direction_deg: 90.0,
        width: 900.0,
        risers: Some(16),
        going: None,
        stringer: 40.0,
        max_run: Some(3000.0),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["levels"][0]["stairs"][0]["shape"], "quarter_right");
    let mut bad = v.clone();
    bad["levels"][0]["stairs"][0]["shape"] = json!("spiral");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    let mut v11: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v11["schema_version"] = json!(11);
    assert_eq!(plancraft_model::v11_to_v12(v11.clone()).unwrap(), v11);
    assert_eq!(
        read_project(&serde_json::to_vec(&v11).unwrap())
            .unwrap()
            .schema_version,
        SCHEMA_VERSION
    );
}

#[test]
fn s01_5_calques_par_defaut_et_migration() {
    use plancraft_model::{LayerCategory, ProjectId};
    let p = sample();
    // Un calque par défaut par catégorie, nommé dans la langue du projet.
    assert_eq!(p.layers.len(), LayerCategory::ALL.len());
    let walls = p.default_layer(LayerCategory::Wall).unwrap();
    let wall_id = ProjectId::from_u128(42);
    assert_eq!(
        p.layer_of(wall_id, LayerCategory::Wall).unwrap().id,
        walls.id
    );
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    // Fichier v12 sans calques : la migration ajoute les mêmes calques par défaut.
    let mut v12: Value = serde_json::from_slice(&bytes).unwrap();
    v12.as_object_mut().unwrap().remove("layers");
    v12["schema_version"] = json!(12);
    let v13 = plancraft_model::v12_to_v13(v12.clone()).unwrap();
    assert_eq!(plancraft_model::v12_to_v13(v13.clone()).unwrap(), v13);
    let read = read_project(&serde_json::to_vec(&v12).unwrap()).unwrap();
    assert_eq!(read.layers, p.layers);
    let mut bad = serde_json::from_slice::<Value>(&bytes).unwrap();
    bad["layers"][0]["color"] = json!("rouge");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
}

#[test]
fn s01_6_fiche_du_projet_aller_retour_et_migration() {
    let mut p = sample();
    p.info.client = Some(plancraft_model::Client {
        name: Some("Mme Martin".into()),
        email: Some("martin@exemple.fr".into()),
        ..Default::default()
    });
    p.info.site_address = Some(plancraft_model::Address {
        city: Some("Meursault".into()),
        ..Default::default()
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["info"]["client"]["name"], "Mme Martin");
    // Sans fiche, pas de champ `info`.
    let v13: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v13.get("info").is_none());
    assert_eq!(plancraft_model::v13_to_v14(v13.clone()).unwrap(), v13);
}

/// S06.3 : élévations enregistrées (format v15), relues à l'identique ; un fichier v14 n'a rien
/// à réécrire.
#[test]
fn s06_3_elevations_et_migration() {
    let mut p = sample();
    p.elevations.push(plancraft_model::Elevation {
        id: plancraft_model::ProjectId::from_u128(77),
        name: "Façade sud".into(),
        kind: plancraft_model::ElevationKind::Facade,
        azimuth: Some(180.0),
        wall_id: None,
        side: None,
        room_id: None,
        depth: Some(1000.0),
        scale: 50,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["elevations"][0]["kind"], "facade");
    let v14: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v14.get("elevations").is_none());
    assert_eq!(plancraft_model::v14_to_v15(v14.clone()).unwrap(), v14);
}

/// S07.1 : cotation des vues (options automatiques, style) ; migration v15 → v16 sans réécriture.
#[test]
fn s07_1_cotation_et_migration() {
    let mut p = sample();
    let level = p.levels[0].id;
    p.dimensions.insert(
        level,
        plancraft_model::ViewDimensions {
            auto: Some(plancraft_model::AutoDimensions::default()),
            style: Some(plancraft_model::DimensionStyle {
                arrow: plancraft_model::DimensionArrow::Arrow,
                ..plancraft_model::DimensionStyle::default_for(&p)
            }),
            ..Default::default()
        },
    );
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let d = &v["dimensions"][level.to_string()];
    assert_eq!(d["auto"]["exterior"], true);
    assert_eq!(d["style"]["arrow"], "arrow");
    assert_eq!(d["style"]["unit"], "cm");
    let v15: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v15.get("dimensions").is_none());
    assert_eq!(plancraft_model::v15_to_v16(v15.clone()).unwrap(), v15);
}

/// S07.2 : cotes manuelles et repères d'altitude ; migration v16 → v17 sans réécriture.
#[test]
fn s07_2_cotes_manuelles_et_migration() {
    use plancraft_model::{
        Anchor, AnchorRef, DimensionOrientation, LevelMark, ManualDimension, ManualDimensionKind,
        ProjectId, ViewDimensions,
    };
    let mut p = sample();
    let level = p.levels[0].id;
    let wall = ProjectId::from_u128(5);
    p.dimensions.insert(
        level,
        ViewDimensions {
            manual: vec![ManualDimension {
                id: ProjectId::from_u128(6),
                kind: ManualDimensionKind::Linear,
                anchors: vec![
                    Anchor {
                        object_id: Some(wall),
                        reference: Some(AnchorRef::StartLeft),
                        point: None,
                    },
                    Anchor {
                        object_id: None,
                        reference: None,
                        point: Some([1000.0, 0.0]),
                    },
                ],
                orientation: DimensionOrientation::Horizontal,
                offset_mm: -8.0,
                override_text: Some("400 env.".into()),
            }],
            level_marks: vec![LevelMark {
                id: ProjectId::from_u128(7),
                anchor: Anchor {
                    object_id: None,
                    reference: None,
                    point: Some([0.0, 0.0]),
                },
            }],
            ..Default::default()
        },
    );
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let d = &v["dimensions"][level.to_string()]["manual"][0];
    assert_eq!(d["anchors"][0]["ref"], "start_left");
    assert_eq!(d["orientation"], "horizontal");
    let v16: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert_eq!(plancraft_model::v16_to_v17(v16.clone()).unwrap(), v16);
}

/// S06.6 : vues enregistrées ; migration v17 → v18 qui ajoute les vues fournies.
#[test]
fn s06_6_vues_enregistrees_et_migration() {
    use plancraft_model::{BuiltinView, LayerCategory, ViewPhase};
    let mut p = sample();
    // Vues fournies à la création, nommées dans la langue du projet.
    let names: Vec<&str> = p.views.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Plan général",
            "Électricité",
            "Plomberie",
            "Démolition",
            "Projet",
            "Lots",
            "Métrés"
        ]
    );
    let elec = &p.views[1];
    assert_eq!(elec.builtin, Some(BuiltinView::Electrical));
    let layers = elec.layers.as_ref().unwrap();
    assert!(layers.contains(&p.default_layer(LayerCategory::Electrical).unwrap().id));
    assert!(!layers.contains(&p.default_layer(LayerCategory::Furniture).unwrap().id));
    assert_eq!(p.views[3].phase, Some(ViewPhase::Demolition));
    p.views[0].bbox = Some([0.0, 0.0, 8000.0, 6000.0]);
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    // Fichier v17 sans vues : la migration ajoute les mêmes vues fournies.
    let mut v17: Value = serde_json::from_slice(&bytes).unwrap();
    v17.as_object_mut().unwrap().remove("views");
    v17["schema_version"] = json!(17);
    let v18 = plancraft_model::v17_to_v18(v17.clone()).unwrap();
    assert_eq!(plancraft_model::v17_to_v18(v18.clone()).unwrap(), v18);
    let read = read_project(&serde_json::to_vec(&v17).unwrap()).unwrap();
    assert_eq!(read.views, sample().views);
    let mut bad: Value = serde_json::from_slice(&bytes).unwrap();
    bad["views"][0]["scale"] = json!(0);
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
}

/// S16.2 : phases des objets et phase active ; migration v18 → v19 sans réécriture.
#[test]
fn s16_2_phases_et_migration() {
    use plancraft_model::{CreatedPhase, ObjectPhase, ViewPhase};
    let mut p = sample();
    let wall = id(42);
    assert_eq!(p.phase_of(wall), ObjectPhase::default());
    p.phases.insert(
        wall,
        ObjectPhase {
            created: CreatedPhase::Existing,
            demolished: true,
            temporary: false,
        },
    );
    p.info.active_phase = Some(CreatedPhase::Existing);
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        v["phases"][wall.to_string()],
        json!({"created": "existing", "demolished": true})
    );
    assert_eq!(v["info"]["active_phase"], "existing");
    // Montré selon la phase de la vue.
    let ph = p.phase_of(wall);
    assert!(ph.shown_in(ViewPhase::Existing) && ph.shown_in(ViewPhase::Demolition));
    assert!(!ph.shown_in(ViewPhase::Project));
    let temp = ObjectPhase {
        temporary: true,
        ..Default::default()
    };
    assert!(!temp.shown_in(ViewPhase::Project) && !temp.shown_in(ViewPhase::Existing));
    let v18: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v18.get("phases").is_none());
    assert_eq!(plancraft_model::v18_to_v19(v18.clone()).unwrap(), v18);
}

#[test]
fn s16_1_styles_de_phase_et_migration() {
    use plancraft_model::{
        CreatedPhase, ObjectPhase, PhaseHatch, PhaseLine, PhaseState, PhaseStyle,
    };
    let mut p = sample();
    p.phase_styles.insert(
        PhaseState::Demolished,
        PhaseStyle {
            color: Some("#FF8000".into()),
            line: Some(PhaseLine::Dashed),
            hatch: Some(PhaseHatch::Cross),
        },
    );
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        v["phase_styles"]["demolished"],
        json!({"color": "#FF8000", "line": "dashed", "hatch": "cross"})
    );
    // État d'un objet dans une vue de phase (REQ-01).
    let st = |created, demolished| {
        ObjectPhase {
            created,
            demolished,
            temporary: false,
        }
        .state()
    };
    assert_eq!(st(CreatedPhase::Existing, false), PhaseState::Kept);
    assert_eq!(st(CreatedPhase::Existing, true), PhaseState::Demolished);
    assert_eq!(st(CreatedPhase::New, false), PhaseState::New);
    let v19: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v19.get("phase_styles").is_none());
    assert_eq!(plancraft_model::v19_to_v20(v19.clone()).unwrap(), v19);
}

/// S06.4 : coupes enregistrées (format v21), relues à l'identique ; un fichier v20 n'a rien à
/// réécrire.
#[test]
fn s06_4_coupes_et_migration() {
    let mut p = sample();
    let level = p.levels[0].id;
    p.sections.push(plancraft_model::Section {
        id: plancraft_model::ProjectId::from_u128(78),
        name: "A".into(),
        level_id: level,
        line: vec![[-1000.0, 3000.0], [9000.0, 3000.0]],
        look: plancraft_model::WallSide::Left,
        depth: Some(3000.0),
        scale: 50,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["sections"][0]["look"], "left");
    assert_eq!(v["sections"][0]["line"][1], json!([9000.0, 3000.0]));
    let v20: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v20.get("sections").is_none());
    assert_eq!(plancraft_model::v20_to_v21(v20.clone()).unwrap(), v20);
}

/// S20.1 : terrain enregistré (format v22), relu à l'identique ; un fichier v21 n'a rien à
/// réécrire.
#[test]
fn s20_1_terrain_et_migration() {
    let mut p = sample();
    p.site = plancraft_model::Site {
        parcel: Some(plancraft_model::Parcel {
            id: plancraft_model::ProjectId::from_u128(91),
            polygon: vec![
                [0.0, 0.0],
                [20000.0, 0.0],
                [20000.0, 30000.0],
                [0.0, 30000.0],
            ],
            source: None,
        }),
        north_deg: Some(15.0),
        ground_ngf: Some(245_300.0),
        level0_ngf: Some(245_500.0),
        ..Default::default()
    };
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["site"]["parcel"]["polygon"][2], json!([20000.0, 30000.0]));
    assert_eq!(v["site"]["level0_ngf"], json!(245500.0));
    let v21: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v21.get("site").is_none());
}

/// S12.1 : calques de fond des niveaux (format v23), relus à l'identique ; un fichier v22 n'a
/// rien à réécrire.
#[test]
fn s12_1_calques_de_fond_et_migration() {
    let mut p = sample();
    p.levels[0].underlays.push(plancraft_model::Underlay {
        id: plancraft_model::ProjectId::from_u128(91),
        name: Some("releve.pdf".into()),
        asset_id: "ab".repeat(32),
        page: Some(2),
        width_px: 1754,
        height_px: 1240,
        mm_per_px: 16.93,
        rotation_deg: -3.0,
        offset: [-250.0, 9000.0],
        opacity: 0.5,
        locked: true,
        visible: false,
        lines: vec![[[0.0, 10.0], [100.0, 10.0]]],
        vector: None,
        calibrated: false,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let u = &v["levels"][0]["underlays"][0];
    assert_eq!(u["page"], 2);
    assert_eq!(u["visible"], false);
    assert_eq!(u["offset"], json!([-250.0, 9000.0]));
    // Image du calque : le point (u, v) est à offset + s·R·(u, −v).
    let q = p.levels[0].underlays[0].to_project([0.0, 0.0]);
    assert_eq!(q, [-250.0, 9000.0]);
    let v21: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v21["levels"][0].get("underlays").is_none());
    assert_eq!(plancraft_model::v22_to_v23(v21.clone()).unwrap(), v21);
}

/// S05.5 : lots et rattachement des pièces relus à l'identique ; migration v23 → v24 qui ajoute
/// la vue fournie « Lots » aux projets qui ont les vues fournies.
#[test]
fn s05_5_lots_et_migration() {
    use plancraft_model::{BuiltinView, Lot, LotKind};
    let mut p = sample();
    let lot = Lot {
        id: id(40),
        number: "3".into(),
        name: Some("Appartement".into()),
        kind: LotKind::CommonPart,
        color: Some("#2A9D8F".into()),
    };
    p.lots.push(lot);
    p.levels[0].rooms.push(plancraft_model::Room {
        id: id(41),
        name: "Séjour".into(),
        usage: None,
        color: None,
        polygon: vec![vec![
            [0.0, 0.0],
            [4000.0, 0.0],
            [4000.0, 3000.0],
            [0.0, 3000.0],
        ]],
        state: Default::default(),
        ceiling: None,
        lot_id: Some(id(40)),
        label_point: None,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["lots"][0]["kind"], "common_part");
    assert_eq!(v["levels"][0]["rooms"][0]["lot_id"], id(40).to_string());
    // Vue fournie « Lots » à la création, style lots.
    let lots_view = p
        .views
        .iter()
        .find(|v| v.builtin == Some(BuiltinView::Lots))
        .unwrap();
    assert_eq!(lots_view.style_id, "lots");
    // Migration : un projet v23 sans la vue la reçoit, avec l'identifiant des vues fournies.
    let mut v23: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v23["schema_version"] = json!(23);
    let views = v23["views"].as_array_mut().unwrap();
    // Un projet v23 n'a pas non plus la vue « Métrés » (v33).
    views.retain(|v| v["builtin"] != "lots" && v["builtin"] != "takeoff");
    assert_eq!(views.len(), 5);
    let migrated = plancraft_model::v23_to_v24(v23.clone()).unwrap();
    let after = migrated["views"].as_array().unwrap();
    assert_eq!(after.len(), 6);
    assert_eq!(after[5]["builtin"], "lots");
    assert_eq!(after[5]["id"], lots_view.id.to_string());
    let read = read_project(&serde_json::to_vec(&v23).unwrap()).unwrap();
    assert_eq!(read.views, sample().views);
    // Déjà là, ou nom pris par une vue de l'utilisateur : rien n'est ajouté.
    assert_eq!(
        plancraft_model::v23_to_v24(migrated.clone()).unwrap(),
        migrated
    );
    let mut named = v23.clone();
    named["views"][0]["name"] = json!("Lots");
    assert_eq!(plancraft_model::v23_to_v24(named.clone()).unwrap(), named);
    // Sans vues fournies (vues retirées par l'utilisateur) : rien n'est ajouté.
    let mut bare = v23.clone();
    bare["views"] = json!([]);
    assert_eq!(plancraft_model::v23_to_v24(bare.clone()).unwrap(), bare);
}

/// S05.3 : étiquettes de pièces (format v25), relues à l'identique ; un fichier v24 n'a rien à
/// réécrire.
#[test]
fn s05_3_etiquettes_de_pieces_et_migration() {
    use plancraft_model::{RoomLabelField, RoomLabelFont, RoomLabelStyle};
    let mut p = sample();
    let level = p.levels[0].id;
    p.levels[0].rooms.push(plancraft_model::Room {
        id: id(31),
        name: "Séjour".into(),
        usage: None,
        color: None,
        polygon: vec![vec![
            [0.0, 0.0],
            [5000.0, 0.0],
            [5000.0, 4000.0],
            [0.0, 4000.0],
        ]],
        state: Default::default(),
        ceiling: None,
        label_point: Some([1000.0, 1500.0]),
        lot_id: None,
    });
    p.room_labels.insert(
        level,
        RoomLabelStyle {
            fields: vec![RoomLabelField::Name, RoomLabelField::Height],
            font: RoomLabelFont::Bold,
            size_mm: 3.0,
            frame: true,
        },
    );
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        v["levels"][0]["rooms"][0]["label_point"],
        json!([1000.0, 1500.0])
    );
    assert_eq!(
        v["room_labels"][level.to_string()],
        json!({"fields": ["name", "height"], "font": "bold", "size_mm": 3.0, "frame": true})
    );
    // Champs vides refusés par le schéma.
    let mut bad = v.clone();
    bad["room_labels"][level.to_string()]["fields"] = json!([]);
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    let v24: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v24.get("room_labels").is_none());
    assert_eq!(plancraft_model::v24_to_v25(v24.clone()).unwrap(), v24);
}

/// S18.9 : profil réglementaire et date de référence (format v26), relus à l'identique ; un
/// fichier v25 n'a rien à réécrire et prend le jour de création comme date de référence.
#[test]
fn s18_9_profil_reglementaire_et_migration() {
    use plancraft_model::RegulatoryProfile;
    let mut p = sample();
    assert_eq!(p.reference_date(), &p.created_at.0[..10]);
    p.info.regulatory.profile = Some(RegulatoryProfile::Renovation);
    p.info.regulatory.reference_date = Some("2022-06-01".into());
    assert_eq!(p.reference_date(), "2022-06-01");
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        v["info"]["regulatory"],
        json!({"profile": "renovation", "reference_date": "2022-06-01"})
    );
    for code in ["new_sale", "new_own", "renovation", "rental"] {
        assert_eq!(RegulatoryProfile::parse(code).unwrap().as_str(), code);
    }
    assert_eq!(RegulatoryProfile::parse("office"), None);
    let v25: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v25
        .get("info")
        .is_none_or(|i| i.get("regulatory").is_none()));
    assert_eq!(plancraft_model::v25_to_v26(v25.clone()).unwrap(), v25);
}

/// S11.1 : feuilles de mise en page (format v27), relues à l'identique ; un fichier v26 n'a rien
/// à réécrire.
#[test]
fn s11_1_feuilles_et_migration() {
    use plancraft_model::{Orientation, PaperFormat, Sheet, Viewport};
    let mut p = sample();
    let view = p.views[0].id;
    p.sheets.push(Sheet {
        id: id(90),
        name: "Plans".into(),
        format: PaperFormat::A3,
        size_mm: None,
        orientation: Orientation::Landscape,
        margins_mm: [10.0, 10.0, 10.0, 20.0],
        viewports: vec![Viewport {
            id: id(91),
            view_id: view,
            rect_mm: [20.0, 20.0, 200.0, 150.0],
            scale: Some(50),
            center: None,
            networks: Vec::new(),
        }],
        titleblock: None,
        revisions: Vec::new(),
        revision_scheme: Default::default(),
        revision_tables: Vec::new(),
        tables: Vec::new(),
    });
    p.sheets.push(Sheet {
        id: id(92),
        name: "Bandeau".into(),
        format: PaperFormat::Custom,
        size_mm: Some([1000.0, 300.0]),
        orientation: Orientation::Portrait,
        margins_mm: [5.0; 4],
        viewports: Vec::new(),
        titleblock: None,
        revisions: Vec::new(),
        revision_scheme: Default::default(),
        revision_tables: Vec::new(),
        tables: Vec::new(),
    });
    assert_eq!(p.sheets[0].size(), [420.0, 297.0]);
    assert_eq!(p.sheets[0].frame(), [20.0, 10.0, 410.0, 287.0]);
    assert_eq!(p.sheets[1].size(), [300.0, 1000.0]);
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["sheets"][0]["format"], "A3");
    assert_eq!(v["sheets"][1]["format"], "custom");
    assert_eq!(v["sheets"][0]["orientation"], "landscape");
    let mut bad = v.clone();
    bad["sheets"][0]["format"] = json!("B5");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    let v26: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v26.get("sheets").is_none());
    assert_eq!(plancraft_model::v26_to_v27(v26.clone()).unwrap(), v26);
}

/// S08.1 : appareils électriques des niveaux (format v28), relus à l'identique ; un fichier v27
/// n'a rien à réécrire.
#[test]
fn s08_1_appareils_electriques_et_migration() {
    let mut p = sample();
    p.levels[0]
        .electrical_devices
        .push(plancraft_model::ElecDevice {
            id: plancraft_model::ProjectId::from_u128(81),
            kind: plancraft_model::ElecKind::Socket,
            point: [1000.0, 0.0],
            height: 300.0,
            suspension: 0.0,
            quantity: 3,
            rotation_deg: 0.0,
            wall: Some(plancraft_model::ElecAnchor {
                wall_id: plancraft_model::ProjectId::from_u128(82),
                offset: 1100.0,
                side: plancraft_model::WallSide::Left,
            }),
        });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let d = &v["levels"][0]["electrical_devices"][0];
    assert_eq!(d["kind"], "socket");
    assert_eq!(d["quantity"], 3);
    assert!(d.get("rotation_deg").is_none());
    assert_eq!(d["wall"]["side"], "left");
    let v27: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v27["levels"][0].get("electrical_devices").is_none());
    assert_eq!(plancraft_model::v27_to_v28(v27.clone()).unwrap(), v27);
}

/// S08.2 : liaisons de commande (format v29), relues à l'identique ; un fichier v28 n'a rien à
/// réécrire.
#[test]
fn s08_2_liaisons_de_commande_et_migration() {
    let mut p = sample();
    p.electrical_links.push(plancraft_model::ElecLink {
        id: id(95),
        control_id: id(96),
        target_id: id(97),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["electrical_links"][0]["control_id"], id(96).to_string());
    let v28: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(v28.get("electrical_links").is_none());
    assert_eq!(plancraft_model::v28_to_v29(v28.clone()).unwrap(), v28);
}

/// S11.2 : cartouche et indices des feuilles (format v30), relus à l'identique ; un fichier v29
/// n'a rien à réécrire.
#[test]
fn s11_2_cartouche_et_migration() {
    use plancraft_model::{Orientation, PaperFormat, Revision, Sheet, SheetTitleblock};
    let mut p = sample();
    p.sheets.push(Sheet {
        id: id(98),
        name: "Plans".into(),
        format: PaperFormat::A3,
        size_mm: None,
        orientation: Orientation::Landscape,
        margins_mm: [10.0; 4],
        viewports: Vec::new(),
        titleblock: Some(SheetTitleblock {
            template_id: "compact".into(),
            fields: [("phase".to_owned(), "APD".to_owned())].into(),
        }),
        revisions: vec![Revision {
            index: "A".into(),
            date: "2026-12-13".into(),
            description: "Création".into(),
            author: None,
        }],
        revision_scheme: Default::default(),
        revision_tables: Vec::new(),
        tables: Vec::new(),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["sheets"][0]["titleblock"]["template_id"], "compact");
    assert_eq!(v["sheets"][0]["titleblock"]["fields"]["phase"], "APD");
    assert_eq!(v["sheets"][0]["revisions"][0]["index"], "A");
    let mut bad = v.clone();
    bad["sheets"][0]["revisions"][0]["index"] = json!("a1");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    let v29: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert_eq!(plancraft_model::v29_to_v30(v29.clone()).unwrap(), v29);
}

/// S07.3 : annotations des vues (format v31) : textes, repères fléchés, légendes, relus à
/// l'identique ; migration v30 → v31 sans réécriture.
#[test]
fn s07_3_annotations_v31() {
    use plancraft_model::{
        LeaderAnnotation, LeaderTarget, Legend, TextAlign, TextAnnotation, ViewAnnotations,
    };
    let mut p = sample();
    let level = p.levels[0].id;
    p.annotations.insert(
        level,
        ViewAnnotations {
            texts: vec![TextAnnotation {
                id: id(1),
                point: [100.0, 200.0],
                text: "Séjour\n{project.name}".into(),
                size_mm: 3.0,
                align: TextAlign::Center,
                rotation_deg: 90.0,
            }],
            leaders: vec![LeaderAnnotation {
                id: id(2),
                target: LeaderTarget {
                    point: [0.0, 0.0],
                    object_id: Some(id(9)),
                    offset: [10.0, 0.0],
                },
                text_point: [500.0, 500.0],
                text: "Mur porteur".into(),
                size_mm: 2.5,
            }],
            legends: vec![Legend {
                id: id(3),
                point: [6000.0, 4000.0],
                count: true,
                categories: Some(vec!["electrical".into()]),
                size_mm: 2.5,
            }],
        },
    );
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let a = &v["annotations"][level.to_string()];
    assert_eq!(a["texts"][0]["align"], "center");
    assert_eq!(a["leaders"][0]["target"]["object_id"], id(9).to_string());
    assert_eq!(a["legends"][0]["count"], true);
    let mut bad = v.clone();
    bad["annotations"][level.to_string()]["texts"][0]["size_mm"] = json!(0);
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    let v30: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert_eq!(plancraft_model::v30_to_v31(v30.clone()).unwrap(), v30);
}

#[test]
fn s06_7_materiaux_et_finitions_v32() {
    use plancraft_model::{Finishes, MaterialLicense, ProjectMaterial};
    let mut p = sample();
    let level = p.levels[0].id;
    p.materials.push(ProjectMaterial {
        id: "m1".into(),
        name: "Brique de parement".into(),
        family: "masonry".into(),
        color: "#a8553a".into(),
        texture_asset: Some("ab".repeat(32)),
        texture_scale_mm: Some(600.0),
        roughness: 0.9,
        hatch: Some("masonry".into()),
        license: Some(MaterialLicense {
            spdx: "CC0-1.0".into(),
            author: "Auteur".into(),
            source_url: "https://example.org/brique".into(),
        }),
    });
    let mut finishes = Finishes {
        project: Some("paint_white".into()),
        ..Finishes::default()
    };
    finishes.levels.insert(level, "render".into());
    finishes.rooms.insert(id(5), "tile".into());
    finishes.objects.insert(id(6), "m1".into());
    finishes
        .faces
        .entry(id(6))
        .or_default()
        .insert("left".into(), "brick".into());
    p.finishes = finishes;
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["finishes"]["project"], "paint_white");
    assert_eq!(v["materials"][0]["license"]["spdx"], "CC0-1.0");
    // Couleur invalide refusée par le schéma.
    let mut bad = v.clone();
    bad["materials"][0]["color"] = json!("rouge");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    // Rien d'écrit sans matériau ni finition ; migration v31 → v32 sans changement.
    let empty: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(empty.get("finishes").is_none() && empty.get("materials").is_none());
    let old = json!({"a": 1});
    assert_eq!(plancraft_model::v31_to_v32(old.clone()).unwrap(), old);
}

#[test]
fn s17_2_formes_de_metre_v33() {
    use plancraft_model::{BuiltinView, PhaseState, TakeoffShape};
    let mut p = sample();
    p.levels[0].takeoff_shapes.push(TakeoffShape {
        id: id(70),
        name: "Saignée".into(),
        category: "electrical_chase".into(),
        trade: Some("electrical".into()),
        points: vec![[0.0, 0.0], [4000.0, 0.0]],
        closed: false,
        height: Some(1200.0),
        lot_id: None,
        phase: Some(PhaseState::New),
    });
    p.levels[0].takeoff_shapes.push(TakeoffShape {
        id: id(71),
        name: "Ragréage".into(),
        category: "floor_covering".into(),
        trade: None,
        points: vec![[0.0, 0.0], [3000.0, 0.0], [3000.0, 2000.0]],
        closed: true,
        height: None,
        lot_id: None,
        phase: None,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let shapes = &v["levels"][0]["takeoff_shapes"];
    assert_eq!(shapes[0]["phase"], "new");
    assert!(shapes[0].get("closed").is_none());
    assert_eq!(shapes[1]["closed"], true);
    // Nom vide refusé par le schéma.
    let mut bad = v.clone();
    bad["levels"][0]["takeoff_shapes"][0]["name"] = json!("");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    // Vue fournie « Métrés » à la création, style takeoff.
    let view = p
        .views
        .iter()
        .find(|v| v.builtin == Some(BuiltinView::Takeoff))
        .unwrap();
    assert_eq!(view.style_id, "takeoff");
    // Migration v32 → v33 : la vue est ajoutée, nommée dans la langue du projet.
    let mut v32: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    v32["schema_version"] = json!(32);
    v32["views"]
        .as_array_mut()
        .unwrap()
        .retain(|v| v["builtin"] != "takeoff");
    let migrated = plancraft_model::v32_to_v33(v32.clone()).unwrap();
    let last = migrated["views"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["builtin"], "takeoff");
    assert_eq!(last["id"], view.id.to_string());
    assert_eq!(last["name"], view.name.as_str());
    assert_eq!(
        read_project(&serde_json::to_vec(&v32).unwrap())
            .unwrap()
            .views,
        sample().views
    );
    // Déjà là, nom pris, ou projet sans vues fournies : rien n'est ajouté.
    assert_eq!(
        plancraft_model::v32_to_v33(migrated.clone()).unwrap(),
        migrated
    );
    let mut named = v32.clone();
    named["views"][0]["name"] = json!("Takeoff");
    assert_eq!(plancraft_model::v32_to_v33(named.clone()).unwrap(), named);
    let old = json!({"id": id(1).to_string(), "views": []});
    assert_eq!(plancraft_model::v32_to_v33(old.clone()).unwrap(), old);
}

#[test]
fn s17_3_nomenclatures_v34() {
    use plancraft_model::{
        Orientation, PaperFormat, Schedule, ScheduleCategory, ScheduleColumn, ScheduleNumbering,
        ScheduleSort, Sheet, SheetTable,
    };
    let mut p = sample();
    p.schedules.push(Schedule {
        id: id(80),
        name: "Portes".into(),
        category: ScheduleCategory::Doors,
        columns: vec![ScheduleColumn {
            prop: "width".into(),
            label: Some("L".into()),
        }],
        sort: vec![ScheduleSort {
            prop: "width".into(),
            descending: true,
        }],
        group: true,
        level_ids: Some(vec![p.levels[0].id]),
        numbering: Some(ScheduleNumbering {
            pattern: "P{level}{n:02}".into(),
        }),
    });
    p.marks.insert(id(81), "P001".into());
    p.sheets.push(Sheet {
        id: id(82),
        name: "Menuiseries".into(),
        format: PaperFormat::A3,
        size_mm: None,
        orientation: Orientation::Landscape,
        margins_mm: [10.0; 4],
        viewports: Vec::new(),
        titleblock: None,
        revisions: Vec::new(),
        revision_scheme: Default::default(),
        revision_tables: Vec::new(),
        tables: vec![SheetTable {
            id: id(83),
            schedule_id: id(80),
            position_mm: [20.0, 280.0],
            text_mm: 2.5,
        }],
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["schedules"][0]["category"], "doors");
    assert_eq!(v["schedules"][0]["sort"][0]["descending"], true);
    assert_eq!(v["marks"][id(81).to_string()], "P001");
    assert_eq!(v["sheets"][0]["tables"][0]["text_mm"], 2.5);
    // Catégorie inconnue refusée par le schéma.
    let mut bad = v.clone();
    bad["schedules"][0]["category"] = json!("cars");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    // Rien d'écrit sans nomenclature ; migration v33 → v34 sans changement.
    let empty: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(empty.get("schedules").is_none() && empty.get("marks").is_none());
    let old = json!({"a": 1});
    assert_eq!(plancraft_model::v33_to_v34(old.clone()).unwrap(), old);
}

#[test]
fn s17_4_prix_du_projet_v35() {
    use plancraft_model::{Price, PriceUnit};
    let mut p = sample();
    p.prices.push(Price {
        code: "CLO-BA13".into(),
        label: "Cloison BA13".into(),
        unit: PriceUnit::M2,
        unit_price_cents: 3200,
        vat_rate: 10.0,
        category: Some("partition".into()),
        material_id: None,
        kind: None,
        copied_on: Some("2026-12-14".into()),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["prices"][0]["unit"], "m2");
    assert_eq!(v["prices"][0]["unit_price_cents"], 3200);
    // Unité inconnue refusée par le schéma.
    let mut bad = v.clone();
    bad["prices"][0]["unit"] = json!("kg");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    // Rien d'écrit sans prix ; migration v34 → v35 sans changement.
    let empty: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(empty.get("prices").is_none());
    let old = json!({"a": 1});
    assert_eq!(plancraft_model::v34_to_v35(old.clone()).unwrap(), old);
}

#[test]
fn s23_2_profil_pays_v36() {
    use plancraft_model::{LocaleField, PaperSize, UnitSystem};
    let mut p = sample();
    assert_eq!(p.locale.jurisdiction, p.country);
    p.locale.jurisdiction = "CA-QC".into();
    p.locale.paper = PaperSize::Letter;
    p.locale.units = UnitSystem::Imperial;
    p.locale.overridden = vec![LocaleField::Paper];
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["locale"]["paper"], "letter");
    assert_eq!(v["locale"]["overridden"], json!(["paper"]));
    // Monnaie mal formée refusée par le schéma.
    let mut bad = v.clone();
    bad["locale"]["currency"] = json!("eur");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
    // Migration : profil déduit du pays, de la langue et des unités.
    let fr = plancraft_model::v35_to_v36(json!({"country": "FR", "language": "fr-FR",
        "display_units": {"length": "centimeter", "area": "square_meter"}}))
    .unwrap();
    assert_eq!(
        fr["locale"],
        json!({"jurisdiction": "FR", "doc_language": "fr", "locale": "fr-FR", "units": "metric",
            "paper": "a4", "currency": "EUR", "vat_profile": "fr", "graphic_conventions": "fr"})
    );
    let us = plancraft_model::v35_to_v36(json!({"country": "US", "language": "en-US",
        "display_units": {"length": "foot_inch", "area": "square_foot"}}))
    .unwrap();
    assert_eq!(us["locale"]["units"], "imperial");
    assert_eq!(us["locale"]["paper"], "letter");
    assert_eq!(us["locale"]["currency"], "USD");
    // Langue différente de celle du pays : choix gardé.
    let en = plancraft_model::v35_to_v36(json!({"country": "FR", "language": "en"})).unwrap();
    assert_eq!(en["locale"]["doc_language"], "en");
    assert_eq!(en["locale"]["locale"], "fr-FR");
    assert_eq!(en["locale"]["overridden"], json!(["doc_language"]));
    // Déjà présent : inchangé.
    let done = json!({"locale": {"jurisdiction": "BE"}});
    assert_eq!(plancraft_model::v35_to_v36(done.clone()).unwrap(), done);
}

/// S12.4 : fond vectoriel d'un DXF (format v37), relu à l'identique ; un fichier v36 n'a rien
/// à réécrire.
#[test]
fn s12_4_fond_vectoriel_v37() {
    use plancraft_model::{VectorLayer, VectorPath, VectorUnderlay};
    let mut p = sample();
    p.levels[0].underlays.push(plancraft_model::Underlay {
        id: plancraft_model::ProjectId::from_u128(92),
        name: Some("releve.dxf".into()),
        asset_id: "cd".repeat(32),
        page: None,
        width_px: 5000,
        height_px: 200,
        mm_per_px: 1.0,
        rotation_deg: 0.0,
        offset: [0.0, 200.0],
        opacity: 1.0,
        locked: false,
        visible: true,
        lines: Vec::new(),
        vector: Some(VectorUnderlay {
            mm_per_unit: 1000.0,
            layers: vec![
                VectorLayer {
                    name: "MURS".into(),
                    visible: true,
                    color: Some("#ff0000".into()),
                    paths: vec![VectorPath {
                        points: vec![[0.0, 0.0], [5000.0, 0.0]],
                        closed: false,
                    }],
                },
                VectorLayer {
                    name: "AXES".into(),
                    visible: false,
                    color: None,
                    paths: Vec::new(),
                },
            ],
        }),
        calibrated: true,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let vector = &v["levels"][0]["underlays"][0]["vector"];
    assert_eq!(vector["layers"][1]["visible"], false);
    assert_eq!(
        vector["layers"][0]["paths"][0]["points"][1],
        json!([5000.0, 0.0])
    );
    let v36 = json!({"levels": []});
    assert_eq!(plancraft_model::v36_to_v37(v36.clone()).unwrap(), v36);
}

/// S14.4 : objets de bibliothèque posés (format v38), relus à l'identique ; un fichier v37 n'a
/// rien à réécrire.
#[test]
fn s14_4_objets_v38() {
    use plancraft_model::{ElecAnchor, PlacedObject, ProjectId, WallSide};
    let mut p = sample();
    p.levels[0].objects.push(PlacedObject {
        id: ProjectId::from_u128(93),
        item_id: "sofa-3".into(),
        point: [2000.0, 1500.0],
        elevation: 0.0,
        rotation_deg: 90.0,
        size: [2100.0, 900.0, 850.0],
        wall: None,
    });
    p.levels[0].objects.push(PlacedObject {
        id: ProjectId::from_u128(94),
        item_id: "wall-lamp".into(),
        point: [100.0, 50.0],
        elevation: 1800.0,
        rotation_deg: 0.0,
        size: [150.0, 100.0, 200.0],
        wall: Some(ElecAnchor {
            wall_id: ProjectId::from_u128(95),
            offset: 100.0,
            side: WallSide::Left,
        }),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let objects = &v["levels"][0]["objects"];
    assert_eq!(objects[0]["item_id"], "sofa-3");
    assert!(objects[0].get("elevation").is_none(), "0 omis");
    assert_eq!(objects[1]["wall"]["side"], "left");
    let v37 = json!({"levels": []});
    assert_eq!(plancraft_model::v37_to_v38(v37.clone()).unwrap(), v37);
}

/// S09.2 : tronçons de plomberie (format v39), relus à l'identique ; un fichier v38 n'a rien à
/// réécrire.
#[test]
fn s09_2_troncons_v39() {
    use plancraft_model::{Pipe, PipeNetwork, ProjectId};
    let mut p = sample();
    p.levels[0].pipes.push(Pipe {
        id: ProjectId::from_u128(96),
        network: PipeNetwork::Waste,
        points: vec![[100.0, 200.0, 450.0], [2100.0, 200.0, 410.0]],
        diameter_mm: Some(40.0),
        material: Some("PVC".into()),
    });
    p.levels[0].pipes.push(Pipe {
        id: ProjectId::from_u128(97),
        network: PipeNetwork::Cold,
        points: vec![[0.0, 0.0, 300.0], [0.0, 1000.0, 300.0]],
        diameter_mm: None,
        material: None,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let pipes = &v["levels"][0]["pipes"];
    assert_eq!(pipes[0]["network"], "waste");
    assert_eq!(pipes[0]["points"][1][2], 410.0);
    assert!(pipes[1].get("diameter_mm").is_none(), "absent omis");
    let v38 = json!({"levels": []});
    assert_eq!(plancraft_model::v38_to_v39(v38.clone()).unwrap(), v38);
}

/// S08.3 : tableaux électriques, équipements et circuits (format v40), relus à l'identique ; un
/// fichier v39 n'a rien à réécrire.
#[test]
fn s08_3_tableaux_v40() {
    use plancraft_model::{
        CircuitUsage, ElecCircuit, ElecPanel, PanelEquipment, PanelEquipmentKind, ProjectId,
        RcdType,
    };
    let mut p = sample();
    let level_id = p.levels[0].id;
    p.electrical_panels.push(ElecPanel {
        id: ProjectId::from_u128(98),
        name: "Tableau 1".into(),
        level_id,
        point: [5800.0, 600.0],
        rows: 3,
        gtl: true,
        equipment: vec![PanelEquipment {
            id: ProjectId::from_u128(99),
            kind: PanelEquipmentKind::Rcd,
            rcd_type: Some(RcdType::A),
            sensitivity_ma: Some(30),
            rating_a: Some(40.0),
            label: None,
        }],
        circuits: vec![ElecCircuit {
            id: ProjectId::from_u128(100),
            number: 1,
            usage: CircuitUsage::Cooking,
            section_mm2: 6.0,
            breaker_a: 32.0,
            rcd_id: Some(ProjectId::from_u128(99)),
            devices: vec![],
            label: Some("Plaque".into()),
        }],
        circuit_counter: 1,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let panel = &v["electrical_panels"][0];
    assert_eq!(panel["equipment"][0]["rcd_type"], "A");
    assert_eq!(panel["circuits"][0]["usage"], "cooking");
    assert!(panel["circuits"][0].get("devices").is_none(), "vide omis");
    let v39 = json!({"levels": []});
    assert_eq!(plancraft_model::v39_to_v40(v39.clone()).unwrap(), v39);
}

/// S10.1 : meubles de cuisine (format v41), relus à l'identique ; un fichier v40 n'a rien à
/// réécrire.
#[test]
fn s10_1_meubles_v41() {
    use plancraft_model::{
        Cabinet, CabinetFront, CabinetKind, ElecAnchor, FrontKind, FrontOpening, ProjectId,
        WallSide,
    };
    let mut p = sample();
    p.levels[0].cabinets.push(Cabinet {
        id: ProjectId::from_u128(101),
        kind: CabinetKind::Drawers,
        point: [400.0, 300.0],
        rotation_deg: 0.0,
        width: 600.0,
        depth: 600.0,
        height: 870.0,
        elevation: 0.0,
        wall: Some(ElecAnchor {
            wall_id: ProjectId::from_u128(102),
            offset: 400.0,
            side: WallSide::Left,
        }),
        fronts: vec![
            CabinetFront {
                kind: FrontKind::Drawer,
                opening: FrontOpening::Pull,
            };
            3
        ],
        run_id: Some(ProjectId::from_u128(103)),
        style: None,
    });
    p.levels[0].cabinets.push(Cabinet {
        id: ProjectId::from_u128(104),
        kind: CabinetKind::Filler,
        point: [735.0, 175.0],
        rotation_deg: 0.0,
        width: 70.0,
        depth: 350.0,
        height: 720.0,
        elevation: 1450.0,
        wall: None,
        fronts: vec![],
        run_id: None,
        style: Some("standard".into()),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let c = &v["levels"][0]["cabinets"];
    assert_eq!(c[0]["kind"], "drawers");
    assert_eq!(c[0]["fronts"][0]["opening"], "pull");
    assert!(c[1].get("fronts").is_none(), "vide omis");
    let v40 = json!({"levels": []});
    assert_eq!(plancraft_model::v40_to_v41(v40.clone()).unwrap(), v40);
}

/// S12.5 : objets 3D importés dans la bibliothèque du projet (format v42).
#[test]
fn s12_5_objets_importes_v42() {
    use plancraft_model::{ImportedItem, MaterialLicense};
    let mut p = sample();
    assert!(serde_json::to_value(&p)
        .unwrap()
        .get("imported_items")
        .is_none());
    p.imported_items.push(ImportedItem {
        id: "imported-0196a8f2-0000-7000-8000-000000000001".into(),
        name: "Chaise".into(),
        category: "dining".into(),
        size: [450.0, 500.0, 900.0],
        asset_id: "ab".repeat(32),
        triangles: 120,
        outline: vec![
            [-225.0, -250.0],
            [225.0, -250.0],
            [225.0, 250.0],
            [-225.0, 250.0],
        ],
        license: MaterialLicense {
            spdx: "CC0-1.0".into(),
            author: "Projet PlanCraft".into(),
            source_url: String::new(),
        },
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["imported_items"][0]["size"][2], 900.0);
    assert_eq!(v["imported_items"][0]["license"]["spdx"], "CC0-1.0");
    let v41 = json!({"levels": []});
    assert_eq!(plancraft_model::v41_to_v42(v41.clone()).unwrap(), v41);
}

/// S10.2 : plans de travail avec découpes et crédence (format v43), relus à l'identique ; un
/// fichier v42 n'a rien à réécrire.
#[test]
fn s10_2_plans_de_travail_v43() {
    use plancraft_model::{Backsplash, Cutout, CutoutKind, ProjectId, Worktop};
    let mut p = sample();
    p.levels[0].worktops.push(Worktop {
        id: ProjectId::from_u128(201),
        cabinet_ids: vec![ProjectId::from_u128(202), ProjectId::from_u128(203)],
        thickness: 38.0,
        front_overhang: 20.0,
        side_overhangs: [0.0, 30.0],
        material_id: Some("laminate".into()),
        max_length: None,
        min_cutout_edge: Some(50.0),
        cutouts: vec![Cutout {
            id: ProjectId::from_u128(204),
            kind: CutoutKind::Sink,
            center: [1200.0, 320.0],
            width: 800.0,
            depth: 450.0,
            rotation_deg: 0.0,
        }],
        backsplash: Some(Backsplash {
            id: ProjectId::from_u128(205),
            height: None,
            thickness: 10.0,
            material_id: None,
        }),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let w = &v["levels"][0]["worktops"][0];
    assert_eq!(w["cutouts"][0]["kind"], "sink");
    assert!(w["cutouts"][0].get("rotation_deg").is_none(), "nul omis");
    assert!(
        w["backsplash"].get("height").is_none(),
        "hauteur automatique omise"
    );
    let v42 = json!({"levels": []});
    assert_eq!(plancraft_model::v42_to_v43(v42.clone()).unwrap(), v42);
}

/// S15.4 : toitures simples (format v44), relues à l'identique ; un fichier v43 n'a rien à
/// réécrire.
#[test]
fn s15_4_toitures_v44() {
    use plancraft_model::{ProjectId, Roof, RoofShape};
    let mut p = sample();
    p.levels[0].roofs.push(Roof {
        id: ProjectId::from_u128(201),
        shape: RoofShape::Gable,
        pitch_deg: 35.0,
        ridge_direction_deg: Some(90.0),
        eave_overhang: 400.0,
        verge_overhang: 200.0,
        thickness: 250.0,
        base_height: None,
        edges: Vec::new(),
        dormers: Vec::new(),
        windows: Vec::new(),
        walls: Vec::new(),
        place: None,
        rooms: Vec::new(),
        fall: Default::default(),
        framing: None,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let r = &v["levels"][0]["roofs"][0];
    assert_eq!(r["shape"], "gable");
    assert!(r.get("base_height").is_none(), "absent omis");
    let v43 = json!({"levels": []});
    assert_eq!(plancraft_model::v43_to_v44(v43.clone()).unwrap(), v43);
}

/// S10.3 : électroménager (format v45), relu à l'identique ; un fichier v44 n'a rien à réécrire.
#[test]
fn s10_3_electromenager_v45() {
    use plancraft_model::{Appliance, ApplianceKind, ProjectId};
    let mut p = sample();
    p.levels[0].appliances.push(Appliance {
        id: ProjectId::from_u128(301),
        kind: ApplianceKind::Dishwasher,
        point: [300.0, 285.0],
        rotation_deg: 0.0,
        width: 600.0,
        depth: 570.0,
        height: 820.0,
        elevation: 0.0,
        host_cabinet_id: Some(ProjectId::from_u128(302)),
        worktop_id: None,
        cutout_id: None,
        power_w: None,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let a = &v["levels"][0]["appliances"][0];
    assert_eq!(a["kind"], "dishwasher");
    assert!(a.get("elevation").is_none(), "nul omis");
    let v44 = json!({"levels": []});
    assert_eq!(plancraft_model::v44_to_v45(v44.clone()).unwrap(), v44);
}

/// S13.1 : fond de plan calé (format v46) relu à l'identique ; la migration v45 → v46 marque
/// calés les calques déjà mis à l'échelle et les fonds vectoriels.
#[test]
fn s13_1_fond_cale_v46() {
    let mut p = sample();
    p.levels[0].underlays.push(plancraft_model::Underlay {
        id: plancraft_model::ProjectId::from_u128(93),
        name: None,
        asset_id: "ef".repeat(32),
        page: None,
        width_px: 100,
        height_px: 80,
        mm_per_px: 20.0,
        rotation_deg: 0.0,
        offset: [0.0, 1600.0],
        opacity: 0.5,
        locked: false,
        visible: true,
        lines: Vec::new(),
        vector: None,
        calibrated: true,
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["levels"][0]["underlays"][0]["calibrated"], true);

    let v45 = json!({"levels": [{"underlays": [
        {"mm_per_px": 10.0},
        {"mm_per_px": 16.5},
        {"mm_per_px": 10.0, "vector": {"mm_per_unit": 1.0, "layers": []}}
    ]}]});
    let v46 = plancraft_model::v45_to_v46(v45).unwrap();
    let u = &v46["levels"][0]["underlays"];
    assert!(
        u[0].get("calibrated").is_none(),
        "échelle d'import : non calé"
    );
    assert_eq!(u[1]["calibrated"], true);
    assert_eq!(u[2]["calibrated"], true);
}

/// S05.8 : pondération des surfaces (format v69) relue à l'identique ; absente si vide.
#[test]
fn s05_8_ponderation_v69() {
    use plancraft_model::{ProjectId, RoomUsage};
    let mut p = sample();
    assert!(serde_json::from_slice::<Value>(&write_project(&p))
        .unwrap()
        .get("weighting")
        .is_none());
    p.weighting.room_types.insert(RoomUsage::Cellar, 0.4);
    p.weighting.lots.insert(ProjectId::from_u128(77), 1.05);
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["weighting"]["room_types"]["cellar"], 0.4);
    let v68 = json!({"levels": []});
    assert_eq!(plancraft_model::v68_to_v69(v68.clone()).unwrap(), v68);
}

/// S24.19 : désordre rattaché à un mur, champs facultatifs ; un désordre v69 reste libre.
#[test]
fn s24_19_desordre_rattache_v70() {
    let v69 = json!({
        "id": "01a24f84-4c00-7000-8000-000000000003", "number": 1,
        "level_id": "01a24f84-4c00-7000-8000-000000000002", "position": [1000.0, 30.0],
        "kind": "crack", "severity": 2
    });
    let mut d: plancraft_model::Defect = serde_json::from_value(v69.clone()).unwrap();
    assert_eq!((&d.wall, d.wall_gap), (&None, 0.0));
    assert_eq!(serde_json::to_value(&d).unwrap(), v69);
    d.wall = Some(plancraft_model::ElecAnchor {
        wall_id: d.level_id,
        offset: 1000.0,
        side: plancraft_model::WallSide::Left,
    });
    d.wall_gap = -70.0;
    let v = serde_json::to_value(&d).unwrap();
    assert_eq!(
        (&v["wall"]["side"], &v["wall_gap"]),
        (&json!("left"), &json!(-70.0))
    );
    assert_eq!(
        serde_json::from_value::<plancraft_model::Defect>(v).unwrap(),
        d
    );
    let project = json!({ "levels": [], "defects": [v69] });
    assert_eq!(
        plancraft_model::v69_to_v70(project.clone()).unwrap(),
        project
    );
}

/// S19.3 : données thermiques, champ facultatif ; un fichier v74 n'a rien à réécrire.
#[test]
fn s19_3_thermique_v75() {
    let v74 = json!({"levels": []});
    assert_eq!(plancraft_model::v74_to_v75(v74.clone()).unwrap(), v74);
    let mut p = sample();
    assert!(
        serde_json::to_value(&p).unwrap().get("thermal").is_none(),
        "vide omis"
    );
    p.thermal.materials.insert(
        "mineral_wool".into(),
        plancraft_model::MaterialThermal {
            lambda_w_mk: Some(0.035),
            r_m2k_w: None,
            r_thickness_mm: None,
        },
    );
    p.thermal.heated_rooms.insert(id(90), false);
    p.thermal.openings.insert(
        id(91),
        plancraft_model::OpeningThermal {
            uw: Some(1.3),
            sw: Some(0.4),
        },
    );
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(
        v["thermal"]["materials"]["mineral_wool"]["lambda_w_mk"],
        0.035
    );
    let back: Project = serde_json::from_value(v).unwrap();
    assert_eq!(back, p);
}

/// S19.1 : équipements de chauffage et de ventilation, champ facultatif ; un fichier v72 n'a
/// rien à réécrire.
#[test]
fn s19_1_cvc_v73() {
    let v72 = json!({"levels": [{"walls": []}]});
    assert_eq!(plancraft_model::v72_to_v73(v72.clone()).unwrap(), v72);
    let mut p = sample();
    assert!(
        serde_json::to_value(&p).unwrap()["levels"][0]
            .get("hvac")
            .is_none(),
        "vide omis"
    );
    p.levels[0].hvac.push(plancraft_model::HvacEquipment {
        id: id(80),
        kind: plancraft_model::HvacKind::Radiator,
        mount: plancraft_model::HvacMount::Floor,
        point: [1000.0, 500.0],
        rotation_deg: 90.0,
        elevation: 0.0,
        size: [800.0, 100.0, 600.0],
        wall: None,
        zone: Vec::new(),
        power_w: Some(1500.0),
        airflow_m3h: None,
        volume_l: None,
    });
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["levels"][0]["hvac"][0]["kind"], "radiator");
    assert_eq!(v["levels"][0]["hvac"][0]["power_w"], 1500.0);
    let back: Project = serde_json::from_value(v).unwrap();
    assert_eq!(back, p);
}

/// S13.3 : variantes d'aménagement, champ facultatif ; un fichier v46 n'a rien à réécrire.
#[test]
fn s13_3_variantes_v47() {
    let v46 = json!({"levels": []});
    assert_eq!(plancraft_model::v46_to_v47(v46.clone()).unwrap(), v46);
    let mut p = sample();
    assert!(
        serde_json::to_value(&p).unwrap().get("variants").is_none(),
        "vide omis"
    );
    let main = p.id;
    p.variants.list.push(plancraft_model::variant::Variant {
        id: id(70),
        name: "B".into(),
        overrides: Default::default(),
    });
    let back: Project = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    assert_eq!(back, p);
    assert_eq!(plancraft_model::variant::active(&back), main);
}

/// S03.6 : ouvertures libres, hauts cintrés, linteaux et niches ; champs facultatifs, un fichier
/// v47 n'a rien à réécrire.
#[test]
fn s03_6_ouvertures_libres_v48() {
    let v47 = json!({"levels": []});
    assert_eq!(plancraft_model::v47_to_v48(v47.clone()).unwrap(), v47);
    let a = plancraft_model::Arch { rise: 300.0 };
    assert!((a.radius(1200.0) - 750.0).abs() < 1e-9);
    // Plein cintre : demi-disque.
    let half = plancraft_model::Arch { rise: 600.0 };
    let disc = std::f64::consts::PI * 600.0 * 600.0 / 2.0;
    assert!((half.segment_area(1200.0) - disc).abs() < 1e-6);
}

/// S15.1 : réglages par côté, lucarnes et fenêtres de toit (format v49), relus à l'identique ;
/// une toiture simple n'écrit aucun de ces champs ; un fichier v48 n'a rien à réécrire.
#[test]
fn s15_1_toitures_par_pans_v49() {
    use plancraft_model::{
        Dormer, DormerKind, ProjectId, Roof, RoofEdge, RoofEdgeKind, RoofShape, RoofWindow,
    };
    let mut p = sample();
    let simple = Roof {
        id: ProjectId::from_u128(201),
        shape: RoofShape::Hip,
        pitch_deg: 35.0,
        ridge_direction_deg: None,
        eave_overhang: 400.0,
        verge_overhang: 200.0,
        thickness: 250.0,
        base_height: None,
        edges: Vec::new(),
        dormers: Vec::new(),
        windows: Vec::new(),
        walls: Vec::new(),
        place: None,
        rooms: Vec::new(),
        fall: Default::default(),
        framing: None,
    };
    p.levels[0].roofs.push(simple.clone());
    let v: Value = serde_json::from_slice(&write_project(&p)).unwrap();
    let r = &v["levels"][0]["roofs"][0];
    assert!(r.get("edges").is_none() && r.get("dormers").is_none() && r.get("windows").is_none());
    p.levels[0].roofs[0] = Roof {
        edges: vec![
            RoofEdge {
                kind: RoofEdgeKind::Eave,
                slope_deg: Some(40.0),
                eave_overhang: None,
                verge_overhang: None,
            },
            RoofEdge {
                kind: RoofEdgeKind::Gable,
                slope_deg: None,
                eave_overhang: None,
                verge_overhang: Some(300.0),
            },
        ],
        dormers: vec![Dormer {
            id: ProjectId::from_u128(202),
            plane: 0,
            kind: DormerKind::Shed,
            position: [4000.0, 1000.0],
            width: 1200.0,
            height: 1000.0,
            height_follows_bay: false,
            slope_deg: None,
            placement: Default::default(),
            opening_id: None,
            front_overhang: None,
            pediment: None,
            rise: None,
            recess: None,
            cheek_thickness: Some(120.0),
            front_thickness: Some(150.0),
            roof_thickness: Some(200.0),
        }],
        windows: vec![RoofWindow {
            id: ProjectId::from_u128(203),
            plane: 2,
            position: [4000.0, 6000.0],
            width: 780.0,
            height: 980.0,
            operation: Default::default(),
            open_deg: None,
            grid: None,
            mullion: None,
        }],
        ..simple
    };
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let r = &v["levels"][0]["roofs"][0];
    assert_eq!(r["edges"][1]["kind"], "gable");
    assert_eq!(r["dormers"][0]["kind"], "shed");
    assert!(r["edges"][0].get("verge_overhang").is_none(), "absent omis");
    let v48 = json!({"levels": []});
    assert_eq!(plancraft_model::v48_to_v49(v48.clone()).unwrap(), v48);
}

/// S12.11 : remarques BCF (format v55), relues à l'identique ; un projet sans remarque n'écrit
/// pas `issues` ; un fichier v54 n'a rien à réécrire.
#[test]
fn s12_11_remarques_v55() {
    use plancraft_model::{Issue, IssueCamera, IssueComment, IssueViewpoint, ProjectId};
    let mut p = sample();
    let v = serde_json::to_value(&p).unwrap();
    assert!(v.get("issues").is_none());
    let id = |n: u128| ProjectId::from_u128(n);
    p.issues.push(Issue {
        id: id(1),
        title: "Linteau".into(),
        topic_type: "Issue".into(),
        status: "Open".into(),
        priority: None,
        labels: vec!["structure".into()],
        created_at: "2026-12-19T10:00:00Z".into(),
        author: "be".into(),
        modified_at: None,
        modified_by: None,
        assigned_to: None,
        description: None,
        comments: vec![IssueComment {
            id: id(2),
            date: "2026-12-19T10:00:00Z".into(),
            author: "be".into(),
            text: Some("à reprendre".into()),
            viewpoint_id: Some(id(3)),
        }],
        viewpoints: vec![IssueViewpoint {
            id: id(3),
            camera: Some(IssueCamera {
                position: [1000.0, 2000.0, 1600.0],
                direction: [1.0, 0.0, 0.0],
                up: [0.0, 0.0, 1.0],
                fov_deg: Some(60.0),
                view_height: None,
                aspect_ratio: 1.5,
            }),
            ifc_guids: vec!["01eb309s1m080000000003".into()],
            snapshot_asset_id: None,
        }],
    });
    let text = serde_json::to_string(&p).unwrap();
    let back: plancraft_model::Project = serde_json::from_str(&text).unwrap();
    assert_eq!(back.issues, p.issues);
    let v54 = json!({"levels": []});
    assert_eq!(plancraft_model::v54_to_v55(v54.clone()).unwrap(), v54);
}

/// S13.6 : blocs d'esquisse (format v50), relus à l'identique ; un fichier v49 n'a rien à réécrire.
#[test]
fn s13_6_esquisse_v50() {
    use plancraft_model::{ProjectId, RoomUsage, SketchBlock};
    let mut p = sample();
    p.levels[0].sketch_blocks.push(SketchBlock {
        id: ProjectId::from_u128(401),
        name: "Séjour".into(),
        polygon: vec![[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]],
        usage: Some(RoomUsage::Living),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["levels"][0]["sketch_blocks"][0]["usage"], "living");
    let v49 = json!({"levels": []});
    assert_eq!(plancraft_model::v49_to_v50(v49.clone()).unwrap(), v49);
}

/// S04.6 : faux plafonds et coffrages, champs facultatifs ; un fichier v51 n'a rien à réécrire.
#[test]
fn s04_6_faux_plafonds_v52() {
    let v51 = json!({"levels": []});
    assert_eq!(plancraft_model::v51_to_v52(v51.clone()).unwrap(), v51);
    let b = plancraft_model::Boxing {
        id: id(80),
        points: vec![[0.0, 0.0], [3000.0, 0.0]],
        width: 200.0,
        height: 200.0,
        against: plancraft_model::BoxingAgainst::Wall,
    };
    assert_eq!(b.length(), 3000.0);
    assert_eq!(b.face_width(), 400.0);
}

/// S20.2 : parcelle importée (provenance, position géographique, bâtiments existants) relue à
/// l'identique ; un fichier v50 n'a rien à réécrire.
#[test]
fn s20_2_parcelle_importee_v51() {
    let v50 = json!({"site": {"parcel": {"id": "x", "polygon": []}}});
    assert_eq!(plancraft_model::v50_to_v51(v50.clone()).unwrap(), v50);
    let mut p = sample();
    p.site = plancraft_model::Site {
        parcel: Some(plancraft_model::Parcel {
            id: plancraft_model::ProjectId::from_u128(92),
            polygon: vec![[0.0, 0.0], [20000.0, 0.0], [20000.0, 30000.0]],
            source: Some(plancraft_model::ParcelSource {
                provider: "fr-cadastre".into(),
                reference: "21617000BE0312".into(),
                dataset: "PCI Express".into(),
                vintage: Some("2026-06-01".into()),
                imported_on: "2026-12-19".into(),
                licence: "Licence Ouverte Etalab 2.0".into(),
                contenance_m2: Some(740.0),
            }),
        }),
        geo: Some(plancraft_model::GeoReference {
            crs: "EPSG:2154".into(),
            origin: [851_000_000.0, 6_695_000_000.0],
        }),
        reference_buildings: vec![plancraft_model::ReferenceBuilding {
            polygon: vec![[0.0, 0.0], [5000.0, 0.0], [5000.0, 5000.0]],
            kind: "hard".into(),
        }],
        ..Default::default()
    };
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["site"]["geo"]["crs"], "EPSG:2154");
    assert_eq!(v["site"]["parcel"]["source"]["contenance_m2"], json!(740.0));
}

/// S15.2 : charpente d'une toiture (format v53), relue à l'identique ; sans charpente, rien
/// d'écrit ; un fichier v52 n'a rien à réécrire.
#[test]
fn s15_2_charpente_v53() {
    use plancraft_model::{
        Framing, FramingSections, FramingSystem, ProjectId, Roof, RoofShape, TimberSection,
    };
    let mut p = sample();
    let mut roof = Roof {
        id: ProjectId::from_u128(201),
        shape: RoofShape::Gable,
        pitch_deg: 35.0,
        ridge_direction_deg: None,
        eave_overhang: 400.0,
        verge_overhang: 200.0,
        thickness: 250.0,
        base_height: None,
        edges: Vec::new(),
        dormers: Vec::new(),
        windows: Vec::new(),
        walls: Vec::new(),
        place: None,
        rooms: Vec::new(),
        fall: Default::default(),
        framing: None,
    };
    p.levels[0].roofs.push(roof.clone());
    let v: Value = serde_json::from_slice(&write_project(&p)).unwrap();
    assert!(v["levels"][0]["roofs"][0].get("framing").is_none());
    roof.framing = Some(Framing {
        id: ProjectId::from_u128(202),
        system: FramingSystem::Traditional,
        spacing: 600.0,
        purlin_span: None,
        sections: FramingSections {
            rafter: Some(TimberSection {
                width: 63.0,
                height: 175.0,
            }),
            ..Default::default()
        },
    });
    p.levels[0].roofs[0] = roof;
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let f = &v["levels"][0]["roofs"][0]["framing"];
    assert_eq!(f["system"], "traditional");
    assert_eq!(f["sections"]["rafter"]["height"], 175.0);
    assert!(f["sections"].get("purlin").is_none());
    let v52 = json!({"levels": []});
    assert_eq!(plancraft_model::v52_to_v53(v52.clone()).unwrap(), v52);
}

/// S20.3 : éléments du terrain et vues de plan de masse relus à l'identique ; un fichier v53
/// n'a rien à réécrire.
#[test]
fn s20_3_plan_de_masse_v54() {
    let v53 = json!({"site": {}});
    assert_eq!(plancraft_model::v53_to_v54(v53.clone()).unwrap(), v53);
    let mut p = sample();
    p.site.features = vec![plancraft_model::SiteFeature {
        id: plancraft_model::ProjectId::from_u128(93),
        kind: plancraft_model::SiteFeatureKind::Water,
        points: vec![[0.0, 0.0], [3000.0, 0.0]],
        rotation_deg: None,
        size_mm: None,
        label: Some("Compteur".into()),
    }];
    p.site.plans = vec![plancraft_model::SitePlan {
        id: plancraft_model::ProjectId::from_u128(94),
        name: "Plan de masse".into(),
        scale: 200,
        setbacks: true,
    }];
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["site"]["features"][0]["kind"], "water");
    assert_eq!(v["site"]["plans"][0]["setbacks"], true);
}

/// S03.9 : zones de revêtement mural, champ de niveau facultatif ; un fichier v56 n'a rien à
/// réécrire.
#[test]
fn s03_9_revetements_muraux_v57() {
    let v56 = json!({"levels": [{"walls": []}]});
    assert_eq!(plancraft_model::v56_to_v57(v56.clone()).unwrap(), v56);
    let mut p = sample();
    assert!(serde_json::to_value(&p).unwrap()["levels"][0]
        .get("wall_finish_zones")
        .is_none());
    p.levels[0]
        .wall_finish_zones
        .push(plancraft_model::WallFinishZone {
            id: id(80),
            segments: vec![plancraft_model::ZoneSegment {
                wall_id: id(81),
                side: plancraft_model::WallSide::Left,
                start: 0.0,
                end: 2400.0,
            }],
            bottom: 900.0,
            top: 1500.0,
            material_id: "wall_tile_white".into(),
        });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
}

/// S11.8 : auteur des indices, suite numérique et tables des révisions posées (format v58) ;
/// migration v57 → v58 sans réécriture.
#[test]
fn s11_8_revisions_v58() {
    use plancraft_model::{
        Orientation, PaperFormat, Revision, RevisionScheme, RevisionTable, Sheet,
    };
    let v57 = json!({"sheets": []});
    assert_eq!(plancraft_model::v57_to_v58(v57.clone()).unwrap(), v57);
    let mut p = sample();
    p.sheets.push(Sheet {
        id: id(97),
        name: "Plans".into(),
        format: PaperFormat::A3,
        size_mm: None,
        orientation: Orientation::Landscape,
        margins_mm: [10.0; 4],
        viewports: Vec::new(),
        titleblock: None,
        revisions: vec![Revision {
            index: "01".into(),
            date: "2026-12-19".into(),
            description: "Diffusion".into(),
            author: Some("C. P.".into()),
        }],
        revision_scheme: RevisionScheme::Numbers,
        revision_tables: vec![RevisionTable {
            id: id(96),
            position_mm: [20.0, 200.0],
        }],
        tables: Vec::new(),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["sheets"][0]["revision_scheme"], "numbers");
    assert_eq!(v["sheets"][0]["revisions"][0]["author"], "C. P.");
    // Suite par défaut omise.
    let plain: Value = serde_json::from_slice(&write_project(&sample())).unwrap();
    assert!(plain.get("sheets").is_none() || plain["sheets"][0].get("revision_scheme").is_none());
    assert_eq!(RevisionScheme::Letters.index(0), "A");
    assert_eq!(RevisionScheme::Letters.index(26), "AA");
    assert_eq!(RevisionScheme::Numbers.index(0), "01");
    assert_eq!(RevisionScheme::Numbers.index(99), "100");
}

/// S11.9 : références cadastrales de la fiche du projet (format v59), relues à l'identique ;
/// migration v58 → v59 sans réécriture.
#[test]
fn s11_9_references_cadastrales_v59() {
    let v58 = json!({"info": {}});
    assert_eq!(plancraft_model::v58_to_v59(v58.clone()).unwrap(), v58);
    let mut p = sample();
    p.info.cadastral_refs = vec!["AB 123".into(), "AB 124".into()];
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["info"]["cadastral_refs"][1], "AB 124");
}

/// S11.5 : descriptif des travaux (format v60), relu à l'identique ; migration v59 → v60 sans
/// réécriture.
#[test]
fn s11_5_descriptif_v60() {
    use plancraft_model::{Description, DescriptionParagraph, DescriptionPhase, DescriptionRubric};
    let v59 = json!({"levels": []});
    assert_eq!(plancraft_model::v59_to_v60(v59.clone()).unwrap(), v59);
    let mut p = sample();
    let level = p.levels[0].id;
    p.description = Some(Description {
        language: "fr".into(),
        phase: DescriptionPhase::Projected,
        paragraphs: vec![DescriptionParagraph {
            paragraph_id: format!("{}/floor", id(60)),
            level_id: level,
            room_id: id(60),
            rubric: DescriptionRubric::Floor,
            text: "Sol : grès cérame.".into(),
            generated: "Sol : Carrelage gris.".into(),
            source: "0123456789abcdef".into(),
            edited: true,
            stale: true,
        }],
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["description"]["paragraphs"][0]["rubric"], "floor");
    let mut bad = v.clone();
    bad["description"]["paragraphs"][0]["source"] = json!("xyz");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
}

/// S21.3 : désordres de visite, champ facultatif ; un fichier v60 n'a rien à réécrire.
#[test]
fn s21_3_desordres_v61() {
    let v60 = json!({"levels": []});
    assert_eq!(plancraft_model::v60_to_v61(v60.clone()).unwrap(), v60);
    let mut p = sample();
    assert!(
        serde_json::to_value(&p).unwrap().get("defects").is_none(),
        "vide omis"
    );
    p.defects.push(plancraft_model::Defect {
        id: id(80),
        number: 1,
        level_id: p.levels[0].id,
        position: [1200.0, 800.0],
        wall: None,
        wall_gap: 0.0,
        kind: plancraft_model::DefectKind::Crack,
        severity: 2,
        comment: Some("Fissure verticale".into()),
        photos: vec!["ab".repeat(32)],
        view_dir_deg: Some(90.0),
    });
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["defects"][0]["kind"], "crack");
    let back: Project = serde_json::from_value(v).unwrap();
    assert_eq!(back, p);
}

/// S04.5 : calepinages des sols, champ de niveau facultatif ; un fichier v61 n'a rien à
/// réécrire.
#[test]
fn s04_5_calepinage_v62() {
    let v61 = json!({"levels": [{"rooms": []}]});
    assert_eq!(plancraft_model::v61_to_v62(v61.clone()).unwrap(), v61);
    let mut p = sample();
    assert!(serde_json::to_value(&p).unwrap()["levels"][0]
        .get("floor_layouts")
        .is_none());
    p.levels[0]
        .floor_layouts
        .push(plancraft_model::FloorLayout {
            id: id(90),
            room_id: id(91),
            material_id: "tile".into(),
            tile: [600.0, 600.0],
            joint: 3.0,
            pattern: plancraft_model::LayoutPattern::Herringbone,
            offset_ratio: None,
            origin: Some([0.0, 0.0]),
            angle_deg: 0.0,
            reuse_offcuts: true,
            min_cut: Some(40.0),
        });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["levels"][0]["floor_layouts"][0]["pattern"], "herringbone");
}

/// S21.1 : diagnostics immobiliers, champ facultatif ; un fichier v62 n'a rien à réécrire.
#[test]
fn s21_1_diagnostics_v63() {
    let v62 = json!({"levels": []});
    assert_eq!(plancraft_model::v62_to_v63(v62.clone()).unwrap(), v62);
    let mut p = sample();
    assert!(
        serde_json::to_value(&p)
            .unwrap()
            .get("diagnostics")
            .is_none(),
        "vide omis"
    );
    p.diagnostics.push(plancraft_model::Diagnostic {
        id: id(81),
        kind: plancraft_model::DiagnosticKind::Dpe,
        date: "2025-03-15".into(),
        usage: plancraft_model::DiagnosticUsage::Rental,
        result: Some("Classe D".into()),
        below_threshold: false,
        lot_id: None,
        file: Some("cd".repeat(32)),
    });
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["diagnostics"][0]["type"], "dpe");
    assert_eq!(v["diagnostics"][0]["usage"], "rental");
    let back: Project = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(back, p);
    let mut bad = v;
    bad["diagnostics"][0]["type"] = json!("radon");
    assert!(read_project(&serde_json::to_vec(&bad).unwrap()).is_err());
}

/// S03.7 : forme des murs anciens, champ facultatif ; un fichier v63 n'a rien à réécrire.
#[test]
fn s03_7_murs_anciens_v64() {
    let v63 = json!({"levels": [{"walls": []}]});
    assert_eq!(plancraft_model::v63_to_v64(v63.clone()).unwrap(), v63);
    let mut p = sample();
    p.levels[0].walls.push(plancraft_model::Wall {
        id: id(95),
        start: [0.0, 0.0],
        end: [5000.0, 0.0],
        thickness: 500.0,
        height: 2500.0,
        alignment: plancraft_model::WallAlignment::Center,
        walltype_id: None,
        reference: None,
        category: Default::default(),
        linings: Vec::new(),
        openings: Vec::new(),
        niches: Vec::new(),
        photos: Vec::new(),
        shape: Some(plancraft_model::WallShape {
            thickness_end: Some(400.0),
            batter_left: 30.0,
            batter_right: 0.0,
        }),
        contact: Default::default(),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(v["levels"][0]["walls"][0]["shape"]
        .get("batter_right")
        .is_none());
    let w = &p.levels[0].walls[0];
    assert!((w.thickness_at(&[], 2500.0) - 450.0).abs() < 1e-9);
}

#[test]
fn s06_8_ensoleillement_v65() {
    let v64 = json!({"site": {}});
    assert_eq!(plancraft_model::v64_to_v65(v64.clone()).unwrap(), v64);
    let mut p = sample();
    p.site.location = Some(plancraft_model::Location {
        lat: 47.32,
        lon: 5.04,
        timezone: "Europe/Paris".into(),
    });
    p.site.sun = Some(plancraft_model::SunSetting {
        datetime: "2026-06-21T14:00".into(),
    });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["site"]["location"]["timezone"], "Europe/Paris");
    assert_eq!(v["site"]["sun"]["datetime"], "2026-06-21T14:00");
}

#[test]
fn s08_7_reseaux_sur_les_vues_v68() {
    use plancraft_model::ViewNetwork;
    let v67 = json!({"sheets": [{"viewports": [{"scale": 50}]}]});
    assert_eq!(plancraft_model::v67_to_v68(v67.clone()).unwrap(), v67);
    let vp = |networks: Vec<ViewNetwork>| plancraft_model::Viewport {
        id: id(1),
        view_id: id(2),
        rect_mm: [0.0, 0.0, 10.0, 10.0],
        scale: None,
        center: None,
        networks,
    };
    // Sans réseau, rien n'est écrit : le fichier est celui d'avant.
    let v = serde_json::to_value(vp(Vec::new())).unwrap();
    assert!(v.get("networks").is_none());
    let both = vp(vec![ViewNetwork::Electrical, ViewNetwork::Plumbing]);
    let v = serde_json::to_value(&both).unwrap();
    assert_eq!(v["networks"], json!(["electrical", "plumbing"]));
    assert_eq!(
        serde_json::from_value::<plancraft_model::Viewport>(v).unwrap(),
        both
    );
}

/// S03.10 : murs attachés à une toiture, champ de niveau facultatif ; un fichier v65 n'a rien à
/// réécrire.
#[test]
fn s03_10_murs_sous_toiture_v66() {
    let v65 = json!({"levels": [{"walls": []}]});
    assert_eq!(plancraft_model::v65_to_v66(v65.clone()).unwrap(), v65);
    let mut p = sample();
    assert!(serde_json::to_value(&p).unwrap()["levels"][0]
        .get("roof_attachments")
        .is_none());
    p.levels[0]
        .roof_attachments
        .push(plancraft_model::RoofAttachment {
            wall_id: id(95),
            roof_id: id(96),
        });
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
}

/// S03.8 : garde-corps des niveaux, champ facultatif ; un fichier v66 n'a rien à réécrire.
#[test]
fn s03_8_garde_corps_v67() {
    let v66 = json!({"levels": [{"walls": []}]});
    assert_eq!(plancraft_model::v66_to_v67(v66.clone()).unwrap(), v66);
    let mut p = sample();
    assert!(serde_json::to_value(&p).unwrap()["levels"][0]
        .get("railings")
        .is_none());
    p.levels[0].railings.push(plancraft_model::Railing {
        id: id(90),
        points: vec![[0.0, 0.0], [3000.0, 0.0]],
        kind: plancraft_model::RailingKind::Guard,
        height: 1000.0,
        infill: plancraft_model::RailingInfill {
            kind: plancraft_model::InfillKind::Balusters,
            spacing: Some(110.0),
            count: None,
            bar: None,
        },
        post_spacing: Some(1200.0),
        host_id: None,
    });
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["levels"][0]["railings"][0]["infill"]["type"], "balusters");
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
}

/// S06.9 : placement des textures par face (format v71), relu à l'identique ; valeurs par
/// défaut omises ; un fichier v70 n'a rien à réécrire.
#[test]
fn s06_9_textures_v71() {
    use plancraft_model::{ProjectId, TextureTransform};
    let mut p = sample();
    let mut faces = std::collections::BTreeMap::new();
    faces.insert(
        "floor".to_owned(),
        TextureTransform {
            scale_mm: Some(1200.0),
            rotation_deg: 90.0,
            offset_mm: [0.0, 0.0],
        },
    );
    p.finishes.textures.insert(ProjectId::from_u128(501), faces);
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let t = &v["finishes"]["textures"][ProjectId::from_u128(501).to_string()]["floor"];
    assert_eq!(t["scale_mm"], 1200.0);
    assert!(t.get("offset_mm").is_none(), "décalage nul omis");
    let v70 = json!({"levels": []});
    assert_eq!(plancraft_model::v70_to_v71(v70.clone()).unwrap(), v70);
}

/// S15.7 : lucarne capucine (format v72), relue à l'identique ; un fichier v71 n'a rien à
/// réécrire.
#[test]
fn s15_7_capucine_v72() {
    use plancraft_model::DormerKind;
    let kind = serde_json::to_value(DormerKind::Hip).unwrap();
    assert_eq!(kind, "hip");
    assert_eq!(
        serde_json::from_value::<DormerKind>(kind).unwrap(),
        DormerKind::Hip
    );
    let v71 = json!({"levels": []});
    assert_eq!(plancraft_model::v71_to_v72(v71.clone()).unwrap(), v71);
}

/// S15.6 : pose et baie d'une lucarne pendante (format v74), relues à l'identique ; un fichier v73
/// n'a rien à réécrire, et une lucarne posée sur le toit n'écrit rien de plus.
#[test]
fn s15_6_lucarne_pendante_v74() {
    use plancraft_model::{Dormer, DormerPlacement};
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "plane": 0, "kind": "gable",
        "position": [1000.0, 0.0], "width": 1200.0, "height": 900.0,
    });
    let d: Dormer = serde_json::from_value(old.clone()).unwrap();
    assert_eq!((d.placement, d.opening_id), (DormerPlacement::Roof, None));
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
    let mut new = old;
    new["placement"] = json!("hanging");
    new["opening_id"] = json!("01a24f84-4c00-7000-8000-000000000002");
    let d: Dormer = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(d.placement, DormerPlacement::Hanging);
    assert_eq!(serde_json::to_value(&d).unwrap(), new);
    let v73 = json!({"levels": []});
    assert_eq!(plancraft_model::v73_to_v74(v73.clone()).unwrap(), v73);
}

/// S15.8 : ouverture d'une fenêtre de toit (format v76), relue à l'identique ; un fichier v75 n'a
/// rien à réécrire, et une fenêtre fixe et fermée n'écrit rien de plus.
#[test]
fn s15_8_ouverture_v76() {
    use plancraft_model::{RoofWindow, RoofWindowOperation};
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "plane": 0,
        "position": [1000.0, 1000.0], "width": 780.0, "height": 980.0,
    });
    let w: RoofWindow = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(
        (w.operation, w.open_deg),
        (RoofWindowOperation::Fixed, None)
    );
    assert_eq!(serde_json::to_value(&w).unwrap(), old);
    for operation in ["pivot", "top_hung"] {
        let mut new = old.clone();
        new["operation"] = json!(operation);
        new["open_deg"] = json!(30.0);
        let w: RoofWindow = serde_json::from_value(new.clone()).unwrap();
        assert_eq!(serde_json::to_value(&w).unwrap(), new);
    }
    let v75 = json!({"levels": []});
    assert_eq!(plancraft_model::v75_to_v76(v75.clone()).unwrap(), v75);
}

/// S19.2 : passages de transit d'air des portes, omis quand vides.
#[test]
fn s19_2_ventilation_v77() {
    let v76 = json!({"levels": []});
    assert_eq!(plancraft_model::v76_to_v77(v76.clone()).unwrap(), v76);
    let mut p = sample();
    assert!(serde_json::to_value(&p)
        .unwrap()
        .get("ventilation")
        .is_none());
    p.ventilation.doors.insert(
        id(92),
        plancraft_model::AirTransfer {
            undercut_mm: Some(15.0),
            grille: false,
        },
    );
    let v = serde_json::to_value(&p).unwrap();
    let d = &v["ventilation"]["doors"][id(92).to_string()];
    assert_eq!(d["undercut_mm"], 15.0);
    assert!(d.get("grille").is_none());
    let back: Project = serde_json::from_value(v).unwrap();
    assert_eq!(back, p);
}

/// S15.9 : groupe de fenêtres de toit (format v78), relu à l'identique ; un fichier v77 n'a rien à
/// réécrire, et une fenêtre seule n'écrit rien de plus.
#[test]
fn s15_9_groupe_v78() {
    use plancraft_model::RoofWindow;
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "plane": 0,
        "position": [1000.0, 1000.0], "width": 780.0, "height": 980.0,
    });
    let w: RoofWindow = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(w.grid, None);
    assert_eq!(serde_json::to_value(&w).unwrap(), old);
    let mut new = old.clone();
    new["grid"] = json!({"columns": 2, "rows": 3, "gap": 120.0});
    let w: RoofWindow = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(serde_json::to_value(&w).unwrap(), new);
    new["grid"]["other"] = json!(1);
    assert!(serde_json::from_value::<RoofWindow>(new).is_err());
    let v77 = json!({"levels": []});
    assert_eq!(plancraft_model::v77_to_v78(v77.clone()).unwrap(), v77);
}

/// S15.11 et S15.12 : six formes de lucarne (format v79), relues à l'identique ; un fichier v78 n'a
/// rien à réécrire, et une lucarne d'avant n'écrit rien de plus.
#[test]
fn s15_11_formes_de_lucarne_v79() {
    use plancraft_model::{Dormer, DormerKind, PedimentShape};
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "plane": 0, "kind": "gable",
        "position": [1000.0, 1000.0], "width": 1200.0, "height": 900.0,
    });
    let d: Dormer = serde_json::from_value(old.clone()).unwrap();
    assert_eq!((d.front_overhang, d.pediment, d.rise), (None, None, None));
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
    for (kind, name) in [
        (DormerKind::HalfHip, "half_hip"),
        (DormerKind::Trapezoid, "trapezoid"),
        (DormerKind::Pediment, "pediment"),
        (DormerKind::Arched, "arched"),
        (DormerKind::Oculus, "oculus"),
        (DormerKind::Vent, "vent"),
    ] {
        let mut new = old.clone();
        new["kind"] = json!(name);
        new["front_overhang"] = json!(200.0);
        new["pediment"] = json!("segmental");
        new["rise"] = json!(100.0);
        let d: Dormer = serde_json::from_value(new.clone()).unwrap();
        assert_eq!((d.kind, d.pediment), (kind, Some(PedimentShape::Segmental)));
        assert_eq!(serde_json::to_value(&d).unwrap(), new);
    }
    let v78 = json!({"levels": []});
    assert_eq!(plancraft_model::v78_to_v79(v78.clone()).unwrap(), v78);
}

/// S15.13 et S15.14 : terrasse rentrante, verrière et fenêtre balcon (format v80), relues à
/// l'identique ; un fichier v79 n'a rien à réécrire.
#[test]
fn s15_13_terrasse_et_verriere_v80() {
    use plancraft_model::{Dormer, DormerPlacement, RoofWindow, RoofWindowOperation};
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "plane": 0, "kind": "gable",
        "position": [1000.0, 1000.0], "width": 1200.0, "height": 900.0,
    });
    let d: Dormer = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(d.recess, None);
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
    let mut new = old.clone();
    new["placement"] = json!("recessed");
    new["recess"] = json!({
        "depth": 1500.0, "floor": 300.0, "guard_height": 1000.0,
        "bay": {"width": 900.0, "height": 2000.0, "sill": 100.0},
    });
    let d: Dormer = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(d.placement, DormerPlacement::Recessed);
    assert_eq!(serde_json::to_value(&d).unwrap(), new);
    new["recess"]["other"] = json!(1);
    assert!(serde_json::from_value::<Dormer>(new).is_err());

    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "plane": 0,
        "position": [1000.0, 1000.0], "width": 780.0, "height": 980.0,
    });
    let w: RoofWindow = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(w.mullion, None);
    assert_eq!(serde_json::to_value(&w).unwrap(), old);
    for (operation, name) in [
        (RoofWindowOperation::GlazedRoof, "glazed_roof"),
        (RoofWindowOperation::Balcony, "balcony"),
    ] {
        let mut new = old.clone();
        new["operation"] = json!(name);
        new["mullion"] = json!(60.0);
        let w: RoofWindow = serde_json::from_value(new.clone()).unwrap();
        assert_eq!(w.operation, operation);
        assert_eq!(serde_json::to_value(&w).unwrap(), new);
    }
    let v79 = json!({"levels": []});
    assert_eq!(plancraft_model::v79_to_v80(v79.clone()).unwrap(), v79);
}

/// #514 : pièce d'une élévation intérieure (format v81), relue à l'identique ; un fichier v80 n'a
/// rien à réécrire, et une élévation sans pièce n'écrit rien de plus.
#[test]
fn piece_d_une_elevation_v81() {
    use plancraft_model::Elevation;
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "name": "Mur nord", "kind": "interior",
        "wall_id": "01a24f84-4c00-7000-8000-000000000002", "side": "left", "scale": 50,
    });
    let e: Elevation = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(e.room_id, None);
    assert_eq!(serde_json::to_value(&e).unwrap(), old);
    let mut new = old;
    new["room_id"] = json!("01a24f84-4c00-7000-8000-000000000003");
    let e: Elevation = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(serde_json::to_value(&e).unwrap(), new);
    let v80 = json!({"levels": []});
    assert_eq!(plancraft_model::v80_to_v81(v80.clone()).unwrap(), v80);
}

/// #696 : contact d'un mur et isolant d'un faux plafond (format v82), relus à l'identique ; un
/// fichier v81 n'a rien à réécrire, et sans eux rien de plus n'est écrit.
#[test]
fn t696_contact_et_isolant_v82() {
    use plancraft_model::{DropCeiling, WallContact};
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "height": 2400.0, "thickness": 50.0,
        "polygon": [[[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0]]],
    });
    let d: DropCeiling = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(d.insulation, 0.0);
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
    let mut new = old;
    new["insulation"] = json!(200.0);
    let d: DropCeiling = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(serde_json::to_value(&d).unwrap(), new);
    for (c, name) in [
        (WallContact::OpenAir, "open_air"),
        (WallContact::HeatedBuilding, "heated_building"),
        (WallContact::UnheatedBuilding, "unheated_building"),
        (WallContact::Ground, "ground"),
    ] {
        assert_eq!(serde_json::to_value(c).unwrap(), json!(name));
    }
    let v81 = json!({"levels": []});
    assert_eq!(plancraft_model::v81_to_v82(v81.clone()).unwrap(), v81);
}

/// S17.9 : nomenclatures de l'électroménager et du CVC, puissance de l'électroménager (format
/// v83) ; migration v82 → v83 sans réécriture.
#[test]
fn s17_9_nomenclatures_objets_v83() {
    use plancraft_model::{Appliance, ApplianceKind, ProjectId, Schedule, ScheduleCategory};
    let v82 = json!({"schedules": []});
    assert_eq!(plancraft_model::v82_to_v83(v82.clone()).unwrap(), v82);
    let mut p = sample();
    p.levels[0].appliances.push(Appliance {
        id: ProjectId::from_u128(311),
        kind: ApplianceKind::Oven,
        point: [300.0, 285.0],
        rotation_deg: 0.0,
        width: 595.0,
        depth: 550.0,
        height: 595.0,
        elevation: 900.0,
        host_cabinet_id: None,
        worktop_id: None,
        cutout_id: None,
        power_w: Some(3000.0),
    });
    for (i, c) in [ScheduleCategory::Appliances, ScheduleCategory::Hvac]
        .into_iter()
        .enumerate()
    {
        p.schedules.push(Schedule {
            id: ProjectId::from_u128(320 + i as u128),
            name: c.as_str().into(),
            category: c,
            columns: Vec::new(),
            sort: Vec::new(),
            group: false,
            level_ids: None,
            numbering: None,
        });
    }
    let bytes = write_project(&p);
    assert_eq!(read_project(&bytes).unwrap(), p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["levels"][0]["appliances"][0]["power_w"], 3000.0);
    assert_eq!(v["schedules"][0]["category"], "appliances");
    assert_eq!(v["schedules"][1]["category"], "hvac");
    assert_eq!(
        ScheduleCategory::parse("hvac"),
        Some(ScheduleCategory::Hvac)
    );
}

/// #726 et S15.15 : murs et endroit du bâtiment couvert, toit d'annexe à une pente (format v84),
/// relus à l'identique ; un fichier v83 n'a rien à réécrire.
#[test]
fn s15_15_batiment_couvert_et_annexe_v84() {
    use plancraft_model::{Roof, RoofFall, RoofShape};
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "shape": "gable", "pitch_deg": 35.0,
        "eave_overhang": 400.0, "verge_overhang": 200.0, "thickness": 250.0,
    });
    let r: Roof = serde_json::from_value(old.clone()).unwrap();
    assert!(r.walls.is_empty() && r.rooms.is_empty() && r.place.is_none());
    assert_eq!(r.fall, RoofFall::Outward);
    assert_eq!(serde_json::to_value(&r).unwrap(), old);
    let mut new = old.clone();
    new["walls"] = json!(["01a24f84-4c00-7000-8000-000000000002"]);
    new["place"] = json!([4000.0, 3000.0]);
    let r: Roof = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(r.place, Some([4000.0, 3000.0]));
    assert_eq!(serde_json::to_value(&r).unwrap(), new);
    let mut new = old;
    new["shape"] = json!("shed");
    new["rooms"] = json!(["01a24f84-4c00-7000-8000-000000000003"]);
    new["fall"] = json!("inward");
    let r: Roof = serde_json::from_value(new.clone()).unwrap();
    assert_eq!((r.shape, r.fall), (RoofShape::Shed, RoofFall::Inward));
    assert_eq!(serde_json::to_value(&r).unwrap(), new);
    new["fall"] = json!("sideways");
    assert!(serde_json::from_value::<Roof>(new).is_err());
    let v83 = json!({"levels": []});
    assert_eq!(plancraft_model::v83_to_v84(v83.clone()).unwrap(), v83);
}

/// S14.19 : relevé en cours et photos d'un mur (format v85), relus à l'identique ; un fichier v84
/// n'a rien à réécrire, et un projet sans relevé n'écrit rien de plus.
#[test]
fn releve_en_cours_v85() {
    let v84 = json!({"levels": []});
    assert_eq!(plancraft_model::v84_to_v85(v84.clone()).unwrap(), v84);
    let new = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001",
        "level_id": "01a24f84-4c00-7000-8000-000000000002",
        "room_name": "Chambre", "direction": "ccw", "wall_thickness_mm": 100.0,
        "walls": [{
            "length_mm": 3200.0, "angle_deg": 90.0,
            "openings": [{"kind": "door", "offset_mm": 400.0, "width_mm": 830.0}],
            "photos": ["aa"],
        }],
    });
    let s: plancraft_model::Survey = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(serde_json::to_value(&s).unwrap(), new);
}

/// #761 : épaisseurs facultatives des parois d'une lucarne (format v86), relues à l'identique ; un
/// fichier v85 n'a rien à réécrire.
#[test]
fn epaisseurs_de_lucarne_v86() {
    use plancraft_model::Dormer;
    let old = json!({
        "id": "01a24f84-4c00-7000-8000-000000000001", "plane": 0, "kind": "gable",
        "position": [1000.0, 1000.0], "width": 1200.0, "height": 900.0,
    });
    let d: Dormer = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(
        [d.cheek_thickness, d.front_thickness, d.roof_thickness],
        [None; 3]
    );
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
    let mut new = old;
    new["cheek_thickness"] = json!(120.0);
    new["front_thickness"] = json!(150.0);
    new["roof_thickness"] = json!(200.0);
    let d: Dormer = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(d.roof_thickness, Some(200.0));
    assert_eq!(serde_json::to_value(&d).unwrap(), new);
    let v85 = json!({"levels": []});
    assert_eq!(plancraft_model::v85_to_v86(v85.clone()).unwrap(), v85);
}

/// Hauteur d'une lucarne qui suit sa fenêtre (format v87) ; une lucarne v86 garde la sienne.
#[test]
fn hauteur_de_lucarne_v87() {
    let old = json!({"id": plancraft_model::ProjectId::from_u128(203), "plane": 0, "kind": "gable", "position": [0.0, 0.0], "width": 1200.0, "height": 700.0});
    let d: plancraft_model::Dormer = serde_json::from_value(old.clone()).unwrap();
    assert!(!d.height_follows_bay);
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
    let v86 = json!({"levels": []});
    assert_eq!(plancraft_model::v86_to_v87(v86.clone()).unwrap(), v86);
}
