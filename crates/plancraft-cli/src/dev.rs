//! Outils de développement cachés de la CLI.
//!
//! `dev corpus-format --version NN` (S26.4) écrit le projet témoin du format `vNN` :
//! `tests/corpus/format/vNN.plancraft`. Le témoin est construit par le binaire du dernier commit
//! de la branche (premiers parents) où `SCHEMA_VERSION` vaut `NN`, dans un arbre `git worktree`
//! temporaire, en jouant les étapes de `tests/corpus/format/scripts/steps.json` dont
//! `since <= NN` (et `NN <= until`). L'horloge et l'aléa du binaire sont fixés
//! (`PLANCRAFT_CORPUS_FIXED`) : deux générations donnent le même fichier, octet pour octet.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

/// Dossier des témoins, relatif à la racine du dépôt.
pub const CORPUS_DIR: &str = "tests/corpus/format";

/// Instant fixé des témoins : 2026-01-01T00:00:00Z.
const FIXED_MILLIS: &str = "1_767_225_600_000";

/// Nom de fichier du témoin d'une version (`v07.plancraft`).
pub fn witness_name(version: u32) -> String {
    format!("v{version:02}.plancraft")
}

/// Version déclarée par un texte source (`pub const SCHEMA_VERSION: u32 = 49;`).
pub fn parse_schema_version(source: &str) -> Option<u32> {
    source.lines().find_map(|l| {
        let rest = l.split("SCHEMA_VERSION: u32 =").nth(1)?;
        rest.trim().trim_end_matches(';').trim().parse().ok()
    })
}

/// Script de la version : étapes retenues et enregistrement final dans `out`.
pub fn script_for(steps: &Value, version: u32, files: &Path, out: &Path) -> Result<Value, String> {
    let list = steps["steps"]
        .as_array()
        .ok_or("steps.json : tableau `steps` attendu")?;
    let mut chosen = Vec::new();
    for s in list {
        let since = s["since"].as_u64().ok_or("étape sans `since`")? as u32;
        let until = s["until"].as_u64().map(|u| u as u32);
        if since <= version && until.is_none_or(|u| version <= u) {
            let mut step = json!({"command": s["command"], "input": s["input"]});
            if let Some(id) = s["id"].as_str() {
                step["id"] = json!(id);
            }
            chosen.push(step);
        }
    }
    chosen.push(json!({
        "command": "project.save",
        "input": {"doc": "$ref:p.doc", "path": "@OUT@"}
    }));
    let mut script = json!({"version": 1, "steps": chosen});
    substitute(
        &mut script,
        &files.to_string_lossy(),
        &out.to_string_lossy(),
    );
    Ok(script)
}

fn substitute(v: &mut Value, files: &str, out: &str) {
    match v {
        Value::String(s) => {
            if s.contains("@FILES@") || s.contains("@OUT@") {
                *s = s.replace("@FILES@", files).replace("@OUT@", out);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| substitute(x, files, out)),
        Value::Object(o) => o.values_mut().for_each(|x| substitute(x, files, out)),
        _ => {}
    }
}

/// Rend l'horloge et l'aléa de `SystemEnv` déterministes quand `PLANCRAFT_CORPUS_FIXED` est posé.
pub fn patch_env_source(source: &str) -> Result<String, String> {
    const NOW: &str = "fn now_millis(&self) -> i64 {";
    const RANDOM: &str = "fn random_bytes(&self) -> [u8; 10] {";
    if !source.contains(NOW) || !source.contains(RANDOM) {
        return Err("SystemEnv : horloge ou aléa introuvable dans project.rs".into());
    }
    let now = format!(
        "{NOW}\n        if std::env::var_os(\"PLANCRAFT_CORPUS_FIXED\").is_some() {{ return {FIXED_MILLIS}; }}"
    );
    let random = format!(
        "{RANDOM}\n        if std::env::var_os(\"PLANCRAFT_CORPUS_FIXED\").is_some() {{\n            \
         static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);\n            \
         let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n            \
         let mut b = [0u8; 10];\n            b[2..].copy_from_slice(&n.to_be_bytes());\n            \
         return b;\n        }}"
    );
    let source = source.replace(NOW, &now).replace(RANDOM, &random);
    // Depuis la v51 (S20.2), les services en ligne répondent par les réponses enregistrées du
    // corpus (`PLANCRAFT_CORPUS_HTTP` : `index.json` associe l'URL à son fichier) : pas de réseau.
    const HTTP: &str = "fn http_get(&self, url: &str) -> Result<Vec<u8>, IoError> {";
    if !source.contains(HTTP) {
        return Ok(source);
    }
    let http = format!(
        "{HTTP}\n        if let Some(dir) = std::env::var_os(\"PLANCRAFT_CORPUS_HTTP\") {{\n            \
         let dir = std::path::PathBuf::from(dir);\n            \
         let index: std::collections::BTreeMap<String, String> = std::fs::read(dir.join(\"index.json\"))\n                \
         .ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();\n            \
         return index.get(url).and_then(|f| std::fs::read(dir.join(f)).ok()).ok_or_else(|| IoError {{\n                \
         code: \"io_error\", path: url.to_owned(), detail: \"réponse absente du corpus\".to_owned() }});\n        }}"
    );
    Ok(source.replacen(HTTP, &http, 2))
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("git : {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {} : {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Version du format à un commit.
fn version_at(repo: &Path, commit: &str) -> Option<u32> {
    let out = git(
        repo,
        &[
            "grep",
            "-h",
            "SCHEMA_VERSION: u32 =",
            commit,
            "--",
            "crates/plancraft-model/src",
        ],
    )
    .ok()?;
    parse_schema_version(&out)
}

/// Branche où chercher `version` : `origin/main` pour une version que main a déjà dépassée (une
/// branche qui a intégré main d'un coup n'en a pas les versions intermédiaires) ou que `HEAD` a
/// dépassée (la branche a pu porter ce numéro avant d'être renumérotée), sinon `HEAD`.
fn branch_for(repo: &Path, version: u32) -> &'static str {
    match version_at(repo, "origin/main") {
        Some(main) if version < main => "origin/main",
        Some(main) if version == main && version_at(repo, "HEAD") > Some(main) => "origin/main",
        _ => "HEAD",
    }
}

/// Dernier commit (premiers parents) dont le format vaut `version`.
pub fn commit_for(repo: &Path, version: u32) -> Result<String, String> {
    let list = git(
        repo,
        &["rev-list", "--first-parent", branch_for(repo, version)],
    )?;
    for c in list.lines() {
        match version_at(repo, c) {
            Some(v) if v == version => return Ok(c.to_owned()),
            Some(v) if v < version => break,
            _ => {}
        }
    }
    Err(format!(
        "aucun commit en format v{version} (historique incomplet : `git fetch --unshallow` ?)"
    ))
}

fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{what} : {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} : échec ({status})"))
    }
}

/// Construit le témoin de `version` ; avec `check`, le compare au fichier versionné sans
/// l'écrire. Rend le chemin du témoin.
pub fn corpus_format(repo: &Path, version: u32, check: bool) -> Result<PathBuf, String> {
    let repo = repo
        .canonicalize()
        .map_err(|e| format!("{} : {e}", repo.display()))?;
    let corpus = repo.join(CORPUS_DIR);
    let commit = commit_for(&repo, version)?;
    let steps: Value = serde_json::from_str(
        &std::fs::read_to_string(corpus.join("scripts/steps.json"))
            .map_err(|e| format!("steps.json : {e}"))?,
    )
    .map_err(|e| format!("steps.json : {e}"))?;

    let tmp = std::env::temp_dir().join(format!(
        "plancraft-corpus-v{version}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("{} : {e}", tmp.display()))?;
    let tree = tmp.join("src");
    let tree_s = tree.to_string_lossy().into_owned();
    git(&repo, &["worktree", "add", "--detach", &tree_s, &commit])?;
    let result = build_in(&repo, &corpus, &tree, &tmp, &steps, version, check);
    let _ = git(&repo, &["worktree", "remove", "--force", &tree_s]);
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

fn build_in(
    repo: &Path,
    corpus: &Path,
    tree: &Path,
    tmp: &Path,
    steps: &Value,
    version: u32,
    check: bool,
) -> Result<PathBuf, String> {
    let env_rs = tree.join("crates/plancraft-commands/src/project.rs");
    let source = std::fs::read_to_string(&env_rs).map_err(|e| format!("project.rs : {e}"))?;
    std::fs::write(&env_rs, patch_env_source(&source)?).map_err(|e| e.to_string())?;

    let out = tmp.join(witness_name(version));
    let script = script_for(steps, version, &corpus.join("scripts/files"), &out)?;
    let script_path = tmp.join("script.json");
    std::fs::write(
        &script_path,
        serde_json::to_vec_pretty(&script).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;

    let target = repo.join("target/corpus-format");
    let has_run = std::fs::read_to_string(tree.join("crates/plancraft-cli/src/main.rs"))
        .map(|m| m.contains("Run {"))
        .unwrap_or(false);
    let mut cmd = if has_run {
        run(
            Command::new("cargo")
                .args(["build", "-q", "-p", "plancraft-cli"])
                .env("CARGO_TARGET_DIR", &target)
                .current_dir(tree),
            "cargo build",
        )?;
        let mut c = Command::new(
            target
                .join("debug")
                .join(format!("plancraft-cli{}", std::env::consts::EXE_SUFFIX)),
        );
        c.arg("run").arg(&script_path);
        c
    } else {
        // Format v1 : pas encore de `run` dans la CLI, pilote joué sur le registre.
        let ex = tree.join("crates/plancraft-commands/examples");
        std::fs::create_dir_all(&ex).map_err(|e| e.to_string())?;
        std::fs::copy(
            corpus.join("tools/corpus_driver.rs"),
            ex.join("corpus_driver.rs"),
        )
        .map_err(|e| format!("corpus_driver.rs : {e}"))?;
        let mut c = Command::new("cargo");
        c.args([
            "run",
            "-q",
            "-p",
            "plancraft-commands",
            "--example",
            "corpus_driver",
            "--",
        ])
        .arg(&script_path)
        .env("CARGO_TARGET_DIR", &target);
        c
    };
    run(
        cmd.current_dir(tree)
            .env("PLANCRAFT_CORPUS_FIXED", "1")
            .env("PLANCRAFT_CORPUS_HTTP", corpus.join("scripts/files/http"))
            .env("PLANCRAFT_DATA_DIR", tmp.join("data"))
            .stdout(std::process::Stdio::null()),
        &format!("script du témoin v{version}"),
    )?;
    let bytes = std::fs::read(&out).map_err(|e| format!("{} : {e}", out.display()))?;
    let dest = corpus.join(witness_name(version));
    if check {
        let current = std::fs::read(&dest).map_err(|e| format!("{} : {e}", dest.display()))?;
        if current != bytes {
            return Err(format!(
                "{} diffère du témoin reconstruit depuis l'historique git",
                dest.display()
            ));
        }
    } else {
        std::fs::write(&dest, bytes).map_err(|e| format!("{} : {e}", dest.display()))?;
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_lue_dans_le_source() {
        assert_eq!(
            parse_schema_version("x\npub const SCHEMA_VERSION: u32 = 49;\n"),
            Some(49)
        );
        assert_eq!(parse_schema_version("rien"), None);
    }

    #[test]
    fn script_retient_les_etapes_de_la_version() {
        let steps = json!({"steps": [
            {"since": 1, "id": "p", "command": "project.new", "input": {"name": "x"}},
            {"since": 3, "command": "wall.create", "input": {"doc": "$ref:p.doc", "p": "@FILES@/a"}},
            {"since": 1, "until": 2, "command": "old", "input": {}}
        ]});
        let s = script_for(&steps, 2, Path::new("/f"), Path::new("/o.plancraft")).unwrap();
        let names: Vec<_> = s["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["command"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["project.new", "old", "project.save"]);
        assert_eq!(s["steps"][2]["input"]["path"], "/o.plancraft");
        let s = script_for(&steps, 3, Path::new("/f"), Path::new("/o")).unwrap();
        assert_eq!(s["steps"][1]["input"]["p"], "/f/a");
    }

    #[test]
    fn horloge_et_alea_fixes() {
        let src = "fn now_millis(&self) -> i64 {\n 1\n}\nfn random_bytes(&self) -> [u8; 10] {\n [0; 10]\n}";
        let p = patch_env_source(src).unwrap();
        assert!(p.contains("PLANCRAFT_CORPUS_FIXED"));
        assert!(patch_env_source("fn autre() {}").is_err());
    }
}
