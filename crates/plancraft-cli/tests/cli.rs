//! Tests de la story S02.2 : `plancraft-cli` (commandes, scripts, références, sortie, codes).

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::{json, Value};

/// Dossier de travail propre au test, avec un dossier de données de l'application isolé.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("plancraft-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
    fn cli(&self) -> Command {
        let mut c = Command::cargo_bin("plancraft-cli").unwrap();
        c.env("PLANCRAFT_DATA_DIR", self.0.join("donnees"));
        c
    }
    /// Projet `essai.plancraft` créé par un script (project.new puis project.save).
    fn project(&self) -> String {
        let file = self.path("essai.plancraft");
        let script = json!({"version": 1, "steps": [
            {"id": "p", "command": "project.new", "input": {"name": "Essai"}},
            {"command": "project.save", "input": {"doc": "$ref:p.doc", "path": file}}
        ]});
        let s = self.write("creer.json", &script);
        let (code, out) = run(self.cli().args(["run", &s]));
        assert_eq!(code, 0, "{out}");
        file
    }
    fn write(&self, name: &str, v: &Value) -> String {
        let p = self.path(name);
        std::fs::write(&p, serde_json::to_vec_pretty(v).unwrap()).unwrap();
        p
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Code de sortie et sortie standard ; la sortie standard doit être un seul document JSON
/// (REQ-07).
fn run(cmd: &mut Command) -> (i32, Value) {
    let out = cmd.output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let v: Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("sortie non JSON ({e}) : {text}"));
    (out.status.code().unwrap(), v)
}

/// Contenu exact du fichier, pour vérifier qu'il n'a pas changé.
fn content(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

const R1: &str =
    r#"{"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}"#;

#[test]
fn req01_une_commande() {
    let d = Dir::new("r01");
    let (code, v) = run(d.cli().args(["run", "--command", "command.list", "{}"]));
    assert_eq!(code, 0);
    assert_eq!(v["ok"], true);
    let names: Vec<&str> = v["results"][0]["output"]["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"level.create"));
}

#[test]
fn req02_projet() {
    let d = Dir::new("r02");
    let file = d.project();
    let (code, v) = run(d
        .cli()
        .args(["run", "--project", &file, "--command", "level.list", "{}"]));
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["results"][0]["output"]["levels"][0]["name"], "RDC");
}

#[test]
fn req03_enregistrement() {
    let d = Dir::new("r03");
    let file = d.project();
    let (code, v) = run(d.cli().args([
        "run",
        "--project",
        &file,
        "--save",
        "--command",
        "level.create",
        R1,
    ]));
    assert_eq!(code, 0, "{v}");
    let (_, v) = run(d
        .cli()
        .args(["run", "--project", &file, "--command", "level.list"]));
    assert_eq!(v["results"][0]["output"]["levels"][1]["name"], "R+1");
    // Sans --save, le fichier ne change pas.
    let before = content(&file);
    let r2 = R1.replace("R+1", "R+2");
    run(d
        .cli()
        .args(["run", "--project", &file, "--command", "level.create", &r2]));
    assert_eq!(content(&file), before);
}

#[test]
fn req04_req05_script_et_references() {
    let d = Dir::new("r04");
    let script = d.write(
        "s.json",
        &json!({"version": 1, "steps": [
            {"id": "p", "command": "project.new", "input": {"name": "Script"}},
            {"id": "n1", "command": "level.create", "input": {"doc": "$ref:p.doc", "name": "R+1",
              "kind": "storey", "storey_height": 2700, "floor_thickness": 200}},
            {"id": "maj", "command": "level.update", "input": {"doc": "$ref:p.doc",
              "level_id": "$ref:n1.level_id", "name": "Étage"}}
        ]}),
    );
    let (code, v) = run(d.cli().args(["run", &script]));
    assert_eq!(code, 0, "{v}");
    let results = v["results"].as_array().unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0]["id"], "p");
    assert_eq!(
        results[2]["output"]["level_id"],
        results[1]["output"]["level_id"]
    );
    // Référence à une étape inconnue : entrée invalide.
    let bad = d.write(
        "b.json",
        &json!({"version": 1, "steps": [{"command": "level.list", "input": {"doc": "$ref:x.doc"}}]}),
    );
    let (code, v) = run(d.cli().args(["run", &bad]));
    assert_eq!(code, 2);
    assert_eq!(v["error"]["code"], "invalid_reference");
    // Script mal formé.
    let bad = d.write("c.json", &json!({"version": 1, "etapes": []}));
    let (code, v) = run(d.cli().args(["run", &bad]));
    assert_eq!(code, 2);
    assert_eq!(v["error"]["code"], "invalid_script");
}

#[test]
fn req06_arret_sur_erreur_fichier_inchange() {
    let d = Dir::new("r06");
    let file = d.project();
    let before = content(&file);
    let step = |id: &str, name: &str| {
        json!({"id": id, "command": "level.create", "input": {"name": name, "kind": "storey",
               "storey_height": 2700, "floor_thickness": 200}})
    };
    let script = d.write(
        "s.json",
        &json!({"version": 1, "steps": [step("a", "R+1"), step("b", "RDC"), step("c", "R+2")]}),
    );
    let (code, v) = run(d.cli().args(["run", "--project", &file, "--save", &script]));
    assert_eq!(code, 4, "erreur métier");
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["step"], 1);
    assert_eq!(v["error"]["id"], "b");
    assert_eq!(v["error"]["code"], "level_name_taken");
    assert_eq!(v["results"].as_array().unwrap().len(), 1);
    assert_eq!(content(&file), before, "fichier inchangé");
}

#[test]
fn req07_req08_codes_de_sortie() {
    let d = Dir::new("r08");
    let cases: [(&[&str], i32, &str); 5] = [
        (
            &["run", "--command", "nope.x", "{}"],
            3,
            "command_not_found",
        ),
        (
            &["run", "--command", "level.list", "{\"doc\": 1}"],
            2,
            "invalid_input",
        ),
        (
            &["run", "--command", "level.list", "pas du json"],
            2,
            "invalid_json",
        ),
        (
            &[
                "run",
                "--project",
                "absent.plancraft",
                "--command",
                "level.list",
            ],
            5,
            "file_not_found",
        ),
        (
            &["run", "--command", "level.list", "{\"doc\": \"doc-9\"}"],
            3,
            "doc_not_found",
        ),
    ];
    for (args, expected, code) in cases {
        let (c, v) = run(d.cli().args(args));
        assert_eq!(c, expected, "{args:?}");
        assert_eq!(v["error"]["code"], code, "{args:?}");
        assert!(v["error"]["message"].as_str().unwrap().len() > 3);
    }
}

#[test]
fn req09_entree_standard() {
    let d = Dir::new("r09");
    let (code, v) = run(d
        .cli()
        .args(["run", "--command", "command.list", "-"])
        .write_stdin("{}"));
    assert_eq!(code, 0);
    let (_, direct) = run(d.cli().args(["run", "--command", "command.list", "{}"]));
    assert_eq!(v, direct);
    // Script lu sur l'entrée standard.
    let (code, v) = run(d
        .cli()
        .args(["run", "-"])
        .write_stdin(r#"{"version":1,"steps":[{"command":"command.list"}]}"#));
    assert_eq!(code, 0, "{v}");
}

#[test]
fn req10_liste_des_commandes() {
    let d = Dir::new("r10");
    let (code, v) = run(d.cli().arg("commands"));
    assert_eq!(code, 0);
    let level = v["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "level.create")
        .unwrap()
        .clone();
    assert_eq!(level["kind"], "write");
    assert!(level["summary"]
        .as_str()
        .unwrap()
        .starts_with("Ajoute un niveau"));
    let (code, v) = run(d.cli().args(["describe", "level.create"]));
    assert_eq!(code, 0);
    assert!(v["input_schema"]["properties"]["storey_height"].is_object());
    let (code, _) = run(d.cli().args(["describe", "nope.x"]));
    assert_eq!(code, 3);
}

#[test]
fn req11_sortie_texte() {
    let d = Dir::new("r11");
    let out = d
        .cli()
        .args(["--format", "text", "run", "--command", "nope.x", "{}"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text.trim(),
        "Erreur : La commande « nope.x » n'existe pas. (command_not_found)"
    );
}

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn req12_schema_des_scripts() {
    let generated = serde_json::to_string_pretty(&plancraft_cli::script_schema()).unwrap() + "\n";
    let path = repo("docs/format/script.schema.json");
    if std::env::var_os("PLANCRAFT_UPDATE_SCHEMA").is_some() {
        std::fs::write(&path, &generated).unwrap();
    }
    let published = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        published, generated,
        "docs/format/script.schema.json diffère ; régénérer : \
         PLANCRAFT_UPDATE_SCHEMA=1 cargo test -p plancraft-cli --test cli"
    );
    let schema: Value = serde_json::from_str(&published).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
}

/// Vérification de la story : le script d'exemple publié est conforme et s'exécute.
#[test]
fn exemple_publie() {
    let d = Dir::new("ex");
    let example = repo("docs/format/exemples/maison.script.json");
    let v: Value = serde_json::from_slice(&std::fs::read(&example).unwrap()).unwrap();
    let script: plancraft_cli::Script = serde_json::from_value(v).unwrap();
    assert_eq!(script.version, 1);
    let (code, v) = run(d.cli().args(["run", example.to_str().unwrap()]));
    assert_eq!(code, 0, "{v}");
    let levels = v["results"][4]["output"]["levels"].as_array().unwrap();
    let names: Vec<&str> = levels.iter().map(|l| l["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Cave", "RDC", "R+1", "Combles"]);
}

/// S01.3/REQ-11 : une opération lancée par la CLI est notée avec l'origine `cli`.
#[test]
fn origine_cli_dans_l_historique() {
    let d = Dir::new("orig");
    let script = d.write(
        "s.json",
        &json!({"version": 1, "steps": [
            {"id": "p", "command": "project.new", "input": {"name": "Origine"}},
            {"command": "level.create", "input": {"doc": "$ref:p.doc", "name": "R+1",
              "kind": "storey", "storey_height": 2700, "floor_thickness": 200}},
            {"id": "h", "command": "history.list", "input": {"doc": "$ref:p.doc"}}
        ]}),
    );
    let (code, v) = run(d.cli().args(["run", &script]));
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["results"][2]["output"]["ops"][0]["origin"], "cli");
}
