//! Témoins du format (S26.4) : un projet enregistré par chaque version passée de PlanCraft
//! s'ouvre dans la version courante, sans perte.
//!
//! Les témoins `tests/corpus/format/vNN.plancraft` sont construits par
//! `plancraft-cli dev corpus-format --version NN` depuis l'historique git ; les attendus
//! `vNN.expected.json` se régénèrent avec `PLANCRAFT_UPDATE_CORPUS=1`.

use std::io::Read;
use std::path::{Path, PathBuf};

use plancraft_model::{
    migrate, project_schema, read_archive, read_project, write_project, MIGRATIONS, SCHEMA_VERSION,
};
use serde_json::Value;

fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/format")
}

/// Versions de 1 à `current` sans témoin ou sans attendu, avec leur message d'échec.
fn missing_witnesses(dir: &Path, current: u32) -> Vec<String> {
    (1..=current)
        .filter(|v| {
            !dir.join(format!("v{v:02}.plancraft")).exists()
                || !dir.join(format!("v{v:02}.expected.json")).exists()
        })
        .map(|v| format!("témoin v{v:02} manquant"))
        .collect()
}

/// `project.json` brut d'une archive `.plancraft`.
fn raw_project(path: &Path) -> Value {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let mut text = String::new();
    zip.by_name("project.json")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Vrai si `path` (`levels[].walls[].openings`, `{}` pour les valeurs d'une table) mène à au
/// moins une valeur non nulle et non vide.
fn present(value: &Value, path: &str) -> bool {
    fn walk(v: &Value, parts: &[&str]) -> bool {
        let Some((head, rest)) = parts.split_first() else {
            return match v {
                Value::Null => false,
                Value::Array(a) => !a.is_empty(),
                Value::Object(o) => !o.is_empty(),
                _ => true,
            };
        };
        let (key, many) = match head.strip_suffix("[]").or_else(|| head.strip_suffix("{}")) {
            Some(k) => (k, true),
            None => (*head, false),
        };
        let Some(child) = v.get(key) else {
            return false;
        };
        if !many {
            return walk(child, rest);
        }
        match child {
            Value::Array(a) => a.iter().any(|x| walk(x, rest)),
            Value::Object(o) => o.values().any(|x| walk(x, rest)),
            _ => false,
        }
    }
    let parts: Vec<&str> = path.split('.').collect();
    walk(value, &parts)
}

fn fields() -> Value {
    serde_json::from_str(&std::fs::read_to_string(corpus().join("fields.json")).unwrap()).unwrap()
}

#[test]
fn req01_req06_un_temoin_par_version() {
    let missing = missing_witnesses(&corpus(), SCHEMA_VERSION);
    assert!(
        missing.is_empty(),
        "{} (lancer `cargo run -p plancraft-cli -- dev corpus-format --version NN`, puis \
         `PLANCRAFT_UPDATE_CORPUS=1 cargo test -p plancraft-model --test format_versions`)",
        missing.join(", ")
    );
    assert_eq!(MIGRATIONS.len() as u32 + 1, SCHEMA_VERSION);
}

#[test]
fn req06_version_sans_temoin_nommee() {
    let missing = missing_witnesses(&corpus(), 99);
    assert!(missing.contains(&"témoin v99 manquant".to_owned()));
    assert!(!missing.contains(&"témoin v01 manquant".to_owned()));
}

#[test]
fn req02_chaque_temoin_porte_les_champs_de_sa_version() {
    let fields = fields();
    let versions = fields["versions"].as_object().unwrap();
    assert_eq!(
        versions.len() as u32,
        SCHEMA_VERSION,
        "fields.json à régénérer"
    );
    let mut absent = Vec::new();
    for (name, paths) in versions {
        let raw = raw_project(&corpus().join(format!("{name}.plancraft")));
        assert_eq!(
            format!("v{:02}", raw["schema_version"].as_u64().unwrap()),
            *name,
            "version du témoin {name}"
        );
        for p in paths.as_array().unwrap() {
            let p = p.as_str().unwrap();
            if fields["exempt"][name.as_str()][p].is_string() {
                continue;
            }
            if !present(&raw, p) {
                absent.push(format!("{name}: {p}"));
            }
        }
    }
    assert!(
        absent.is_empty(),
        "champs absents des témoins : {absent:#?}"
    );
}

#[test]
fn req03_req04_req05_req08_migration_sans_perte() {
    let update = std::env::var_os("PLANCRAFT_UPDATE_CORPUS").is_some();
    let schema = project_schema();
    let published: Value = serde_json::from_str(
        &std::fs::read_to_string(corpus().join("../../../docs/format/project.schema.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(schema, published, "schéma publié à régénérer");
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let mut opened = 0;
    for v in 1..=SCHEMA_VERSION {
        let witness = corpus().join(format!("v{v:02}.plancraft"));
        if !witness.exists() {
            continue; // REQ-06 : signalé par req01_req06_un_temoin_par_version.
        }
        // REQ-03 : migration complète.
        let migrated = migrate(raw_project(&witness), MIGRATIONS, SCHEMA_VERSION)
            .unwrap_or_else(|e| panic!("v{v:02} : migration en échec : {e:?}"));
        assert_eq!(migrated["schema_version"], SCHEMA_VERSION);
        // REQ-05 : valide contre le schéma publié.
        let errors: Vec<String> = validator
            .iter_errors(&migrated)
            .map(|e| format!("{} : {e}", e.instance_path().as_str()))
            .collect();
        assert!(errors.is_empty(), "v{v:02} invalide : {errors:#?}");
        // REQ-04 : égal, champ par champ, à l'attendu.
        let expected_path = corpus().join(format!("v{v:02}.expected.json"));
        let mut text = serde_json::to_string_pretty(&migrated).unwrap();
        text.push('\n');
        if update {
            std::fs::write(&expected_path, &text).unwrap();
        }
        let expected: Value = serde_json::from_str(
            &std::fs::read_to_string(&expected_path)
                .unwrap_or_else(|e| panic!("{} : {e}", expected_path.display())),
        )
        .unwrap();
        assert_eq!(migrated, expected, "v{v:02} : différent de l'attendu");
        // REQ-08 : écrit puis relu, identique.
        let project = read_project(text.as_bytes())
            .unwrap_or_else(|e| panic!("v{v:02} : lecture en échec : {e:?}"));
        let written = write_project(&project);
        let again = read_project(&written).unwrap();
        assert_eq!(again, project, "v{v:02} : aller-retour");
        assert_eq!(write_project(&again), written, "v{v:02} : octets stables");
        // L'archive entière s'ouvre (ressources, manifeste).
        read_archive(&std::fs::read(&witness).unwrap())
            .unwrap_or_else(|e| panic!("v{v:02} : archive illisible : {e:?}"));
        opened += 1;
    }
    println!("{opened} versions ouvertes sans perte");
}

#[test]
fn chemins_presents() {
    let v: Value = serde_json::json!({"a": [{"b": null}, {"b": [1]}], "m": {"k": {"c": 1}}});
    assert!(present(&v, "a[].b"));
    assert!(present(&v, "m{}.c"));
    assert!(!present(&v, "m{}.d"));
    assert!(!present(&serde_json::json!({"a": []}), "a"));
}
