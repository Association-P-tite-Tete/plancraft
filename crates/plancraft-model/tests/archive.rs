//! Tests de la story S01.2 côté format (archive, manifeste, cache par contenu).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use plancraft_model::cache::ContentCache;
use plancraft_model::{
    format_utc_millis, read_archive, sha256_hex, write_archive, ArchiveError, Asset, Level,
    LevelKind, Manifest, Project, Timestamp, FORMAT_VERSION,
};
use uuid::Uuid;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfausse image pour les tests";

fn now() -> Timestamp {
    Timestamp(format_utc_millis(1_796_651_100_000))
}

fn project_with_image() -> (Project, BTreeMap<String, Arc<Vec<u8>>>) {
    let mut p = Project::new(
        Uuid::from_u128(1),
        Uuid::from_u128(2),
        "Essai",
        "FR",
        None,
        now(),
    );
    let id = sha256_hex(PNG);
    p.assets.insert(
        id.clone(),
        Asset {
            media_type: "image/png".into(),
            size: PNG.len() as u64,
            name: Some("photo.png".into()),
        },
    );
    let mut assets = BTreeMap::new();
    assets.insert(id, Arc::new(PNG.to_vec()));
    (p, assets)
}

fn entries(archive: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut b = Vec::new();
        f.read_to_end(&mut b).unwrap();
        out.insert(f.name().unwrap().into_owned(), b);
    }
    out
}

/// Réécrit une archive en modifiant ses entrées (corruption volontaire).
fn rewrite(archive: &[u8], edit: impl FnOnce(&mut BTreeMap<String, Vec<u8>>)) -> Vec<u8> {
    let mut e = entries(archive);
    edit(&mut e);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in e {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(&bytes).unwrap();
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn req01_req02_req03_contenu_de_l_archive() {
    let (p, assets) = project_with_image();
    let archive = write_archive(&p, &assets, &BTreeMap::new(), "PlanCraft test", now());
    let e = entries(&archive);
    let id = sha256_hex(PNG);
    let names: Vec<_> = e.keys().cloned().collect();
    assert_eq!(
        names,
        [
            format!("assets/{id}.png"),
            "manifest.json".into(),
            "project.json".into()
        ]
    );
    assert_eq!(e[&format!("assets/{id}.png")], PNG);
    let m: Manifest = serde_json::from_slice(&e["manifest.json"]).unwrap();
    assert_eq!(m.format_version, FORMAT_VERSION);
    assert_eq!(m.application, "PlanCraft test");
    assert_eq!(m.saved_at, now());
    assert_eq!(m.files.len(), 2);
    for f in &m.files {
        assert_eq!(f.sha256, sha256_hex(&e[&f.path]));
        assert_eq!(f.size, e[&f.path].len() as u64);
    }
}

#[test]
fn req04_relecture() {
    let (p, assets) = project_with_image();
    let opened = read_archive(&write_archive(&p, &assets, &BTreeMap::new(), "t", now())).unwrap();
    assert_eq!(opened.project, p);
    assert_eq!(opened.assets, assets);
    assert!(opened.missing_assets.is_empty());
}

#[test]
fn ecriture_deterministe() {
    let (p, assets) = project_with_image();
    assert_eq!(
        write_archive(&p, &assets, &BTreeMap::new(), "t", now()),
        write_archive(&p, &assets, &BTreeMap::new(), "t", now())
    );
}

#[test]
fn req07_octet_modifie() {
    let (p, assets) = project_with_image();
    let archive = write_archive(&p, &assets, &BTreeMap::new(), "t", now());
    let bad = rewrite(&archive, |e| {
        let pj = e.get_mut("project.json").unwrap();
        let i = pj.iter().position(|b| *b == b'E').unwrap();
        pj[i] = b'F';
    });
    assert!(matches!(
        read_archive(&bad),
        Err(ArchiveError::Corrupted(_))
    ));
    let id = sha256_hex(PNG);
    let bad = rewrite(&archive, |e| {
        e.get_mut(&format!("assets/{id}.png")).unwrap()[0] ^= 1
    });
    assert!(matches!(
        read_archive(&bad),
        Err(ArchiveError::Corrupted(_))
    ));
    assert!(matches!(
        read_archive(b"pas un zip"),
        Err(ArchiveError::Corrupted(_))
    ));
    let bad = rewrite(&archive, |e| {
        e.remove("manifest.json");
    });
    assert!(matches!(
        read_archive(&bad),
        Err(ArchiveError::Corrupted(_))
    ));
}

#[test]
fn chemins_suspects_refuses() {
    let (p, assets) = project_with_image();
    let archive = write_archive(&p, &assets, &BTreeMap::new(), "t", now());
    for name in ["../evil.txt", "/abs.txt", "a/../../b", "C:\\x"] {
        let bad = rewrite(&archive, |e| {
            e.insert(name.into(), b"x".to_vec());
        });
        assert!(
            matches!(read_archive(&bad), Err(ArchiveError::Corrupted(_))),
            "{name}"
        );
    }
}

#[test]
fn req08_ressource_manquante() {
    let (p, assets) = project_with_image();
    let id = sha256_hex(PNG);
    let bad = rewrite(
        &write_archive(&p, &assets, &BTreeMap::new(), "t", now()),
        |e| {
            e.remove(&format!("assets/{id}.png"));
        },
    );
    let opened = read_archive(&bad).unwrap();
    assert_eq!(opened.missing_assets, [id]);
    assert!(opened.assets.is_empty());
    assert_eq!(opened.project, p, "la référence est gardée");
}

#[test]
fn req10_ressource_non_referencee_omise() {
    let (mut p, mut assets) = project_with_image();
    assets.insert(sha256_hex(b"orpheline"), Arc::new(b"orpheline".to_vec()));
    p.assets.clear();
    let e = entries(&write_archive(&p, &assets, &BTreeMap::new(), "t", now()));
    assert!(
        e.keys().all(|k| !k.starts_with("assets/")),
        "{:?}",
        e.keys()
    );
}

#[test]
fn format_invalide_dans_l_archive() {
    let (p, assets) = project_with_image();
    let archive = write_archive(&p, &assets, &BTreeMap::new(), "t", now());
    // project.json remplacé par un projet trop récent, manifeste mis à jour : erreur de format
    let mut v: serde_json::Value =
        serde_json::from_slice(&entries(&archive)["project.json"]).unwrap();
    v["schema_version"] = 99.into();
    let pj = serde_json::to_vec(&v).unwrap();
    let bad = rewrite(&archive, |e| {
        let mut m: Manifest = serde_json::from_slice(&e["manifest.json"]).unwrap();
        for f in &mut m.files {
            if f.path == "project.json" {
                f.sha256 = sha256_hex(&pj);
                f.size = pj.len() as u64;
            }
        }
        e.insert("manifest.json".into(), serde_json::to_vec(&m).unwrap());
        e.insert("project.json".into(), pj.clone());
    });
    match read_archive(&bad) {
        Err(ArchiveError::Format(f)) => assert_eq!(f.code, "schema_too_new"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn aller_retour_par_proprietes() {
    let mut seed: u64 = 42;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..50 {
        let mut p = Project::new(
            Uuid::from_u128(1),
            Uuid::from_u128(2),
            "P",
            "FR",
            None,
            now(),
        );
        let mut assets = BTreeMap::new();
        for _ in 0..(next() % 4) {
            let bytes: Vec<u8> = (0..(next() % 2000)).map(|_| next() as u8).collect();
            let id = sha256_hex(&bytes);
            p.assets.insert(
                id.clone(),
                Asset {
                    media_type: "image/jpeg".into(),
                    size: bytes.len() as u64,
                    name: None,
                },
            );
            assets.insert(id, Arc::new(bytes));
        }
        for i in 0..(next() % 5) {
            p.levels.push(Level {
                id: Uuid::from_u128(u128::from(next())),
                name: format!("N{i}"),
                elevation: (next() % 10_000) as f64 / 7.0,
                kind: LevelKind::Storey,
                storey_height: 2500.0,
                floor_thickness: 200.0,
                walls: Vec::new(),
                rooms: Vec::new(),
                room_counter: 0,
                slabs: Vec::new(),
                slab_openings: Vec::new(),
                stairs: Vec::new(),
                electrical_devices: Vec::new(),
                objects: Vec::new(),
                underlays: Vec::new(),
                guides: Vec::new(),
                takeoff_shapes: Vec::new(),
                pipes: Vec::new(),
                cabinets: Vec::new(),
                roofs: Vec::new(),
                railings: Vec::new(),
                roof_attachments: Vec::new(),
                sketch_blocks: Vec::new(),
                worktops: Vec::new(),
                appliances: Vec::new(),
                floor_layouts: Vec::new(),
                wall_finish_zones: Vec::new(),
                drop_ceilings: Vec::new(),
                boxings: Vec::new(),
                hvac: Vec::new(),
            });
        }
        let opened =
            read_archive(&write_archive(&p, &assets, &BTreeMap::new(), "t", now())).unwrap();
        assert_eq!((opened.project, opened.assets), (p, assets));
    }
}

#[test]
fn req13_cache_par_contenu() {
    let (mut p, _) = project_with_image();
    for i in 0..4 {
        p.levels.push(Level {
            id: Uuid::from_u128(10 + i),
            name: format!("N{i}"),
            elevation: 2700.0 * (i + 1) as f64,
            kind: LevelKind::Storey,
            storey_height: 2700.0,
            floor_thickness: 200.0,
            walls: Vec::new(),
            rooms: Vec::new(),
            room_counter: 0,
            slabs: Vec::new(),
            slab_openings: Vec::new(),
            stairs: Vec::new(),
            electrical_devices: Vec::new(),
            objects: Vec::new(),
            underlays: Vec::new(),
            guides: Vec::new(),
            takeoff_shapes: Vec::new(),
            pipes: Vec::new(),
            cabinets: Vec::new(),
            roofs: Vec::new(),
            railings: Vec::new(),
            roof_attachments: Vec::new(),
            sketch_blocks: Vec::new(),
            worktops: Vec::new(),
            appliances: Vec::new(),
            floor_layouts: Vec::new(),
            wall_finish_zones: Vec::new(),
            drop_ceilings: Vec::new(),
            boxings: Vec::new(),
            hvac: Vec::new(),
        });
    }
    // Résultat dérivé fictif par niveau (en attendant les maillages des murs).
    let derive = |l: &Level| l.storey_height * 2.0;
    let mut cache = ContentCache::<f64>::default();
    for l in &p.levels {
        cache.get_or_compute(l, derive);
    }
    assert_eq!(cache.computed, 5);
    // Réouverture : mêmes contenus, aucun recalcul
    let (_, assets) = project_with_image();
    let reopened = read_archive(&write_archive(&p, &assets, &BTreeMap::new(), "t", now()))
        .unwrap()
        .project;
    for l in &reopened.levels {
        cache.get_or_compute(l, derive);
    }
    assert_eq!(cache.computed, 5);
    // Un niveau modifié : un seul recalcul
    let mut changed = reopened.clone();
    changed.levels[2].storey_height = 3000.0;
    for l in &changed.levels {
        cache.get_or_compute(l, derive);
    }
    assert_eq!(cache.computed, 6);
    // Ménage : seules les empreintes vivantes restent
    let live: BTreeSet<String> = changed
        .levels
        .iter()
        .map(ContentCache::<f64>::key_of)
        .collect();
    cache.retain_keys(&live);
    assert_eq!(cache.len(), 5);
}

/// S01.3/REQ-08 : fichiers annexes (historique) écrits, listés au manifeste et relus.
#[test]
fn fichiers_annexes() {
    let (p, assets) = project_with_image();
    let mut extra = BTreeMap::new();
    extra.insert("history.jsonl".to_owned(), b"{\"a\":1}\n".to_vec());
    extra.insert("../evasion".to_owned(), b"x".to_vec());
    extra.insert("project.json".to_owned(), b"x".to_vec());
    let archive = write_archive(&p, &assets, &extra, "t", now());
    let opened = read_archive(&archive).unwrap();
    assert_eq!(opened.project, p);
    assert_eq!(opened.assets, assets);
    assert_eq!(opened.extra.len(), 1);
    assert_eq!(opened.extra["history.jsonl"], b"{\"a\":1}\n");
    assert!(opened
        .manifest
        .files
        .iter()
        .any(|f| f.path == "history.jsonl"));
}
