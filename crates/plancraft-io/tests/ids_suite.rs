//! Suite publique buildingSMART des cas de test IDS 1.0 (S12.12, REQ-06).
//!
//! Les cas ne sont pas copiés dans le dépôt (licence CC BY-ND) : la CI les télécharge à un
//! commit fixé (`scripts/ci/fetch_ids_suite.sh`) et donne leur dossier par `PLANCRAFT_IDS_SUITE`.
//! Sans cette variable, le test ne fait rien. Un cas `pass-` doit réussir ; un cas `fail-` ou
//! `invalid-` doit échouer ou être refusé. Le taux de réussite est écrit dans
//! `PLANCRAFT_IDS_REPORT` s'il est donné.

use std::path::Path;

use plancraft_io::ids;
use plancraft_io::ifc::parse;

fn outcome(ids_path: &Path, ifc_path: &Path) -> Result<bool, String> {
    let ids = ids::read(&std::fs::read(ids_path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let file = parse::parse(&std::fs::read(ifc_path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("ifc:{}:{}", e.line, e.detail))?;
    let r = ids::check(&ids, &file)?;
    Ok(r.passed)
}

#[test]
fn suite_publique_ids() {
    let Ok(root) = std::env::var("PLANCRAFT_IDS_SUITE") else {
        eprintln!("PLANCRAFT_IDS_SUITE absent : suite publique non jouée");
        return;
    };
    let mut total = 0;
    let mut ok = 0;
    let mut wrong = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|d| d.ok())
        .filter(|d| d.path().is_dir())
        .collect();
    dirs.sort_by_key(|d| d.path());
    for d in dirs {
        let mut files: Vec<_> = std::fs::read_dir(d.path())
            .unwrap()
            .filter_map(|f| f.ok())
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "ids"))
            .collect();
        files.sort();
        for ids_path in files {
            let ifc_path = ids_path.with_extension("ifc");
            let stem = ids_path.file_name().unwrap().to_string_lossy().to_string();
            let want = stem.starts_with("pass-");
            let got = outcome(&ids_path, &ifc_path);
            total += 1;
            let good = match &got {
                Ok(p) => *p == want,
                Err(_) => !want,
            };
            if good {
                ok += 1;
            } else {
                wrong.push(format!(
                    "{}/{stem}: {:?}",
                    d.file_name().to_string_lossy(),
                    got
                ));
            }
        }
    }
    let rate = ok as f64 * 100.0 / total.max(1) as f64;
    let summary = format!(
        "IDS 1.0, suite publique : {ok}/{total} cas conformes ({rate:.1} %)\n{}\n",
        wrong.join("\n")
    );
    eprintln!("{summary}");
    if let Ok(out) = std::env::var("PLANCRAFT_IDS_REPORT") {
        std::fs::write(out, &summary).unwrap();
    }
    assert!(total > 300, "suite incomplète : {total} cas");
    assert!(wrong.is_empty(), "{} cas en écart", wrong.len());
}
