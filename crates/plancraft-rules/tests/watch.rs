//! Tests de la story S18.8 : veille réglementaire. Le script `scripts/rules_watch.py` (ticket
//! d'alerte mensuel, contrôle du journal en PR) est testé par
//! `scripts/checks/test_rules_watch.py` ; ici, le journal couvre toutes les règles embarquées.

use std::path::Path;

use plancraft_rules::Referential;

/// REQ-02 : chaque règle embarquée a au moins une entrée dans `docs/rules-changelog.md`.
#[test]
fn req02_journal_cite_chaque_regle() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/rules-changelog.md");
    let journal = std::fs::read_to_string(&path).expect("docs/rules-changelog.md");
    let missing: Vec<&str> = Referential::builtin()
        .rules()
        .map(|r| r.id.as_str())
        .filter(|id| !journal.contains(&format!("`{id}`")))
        .collect();
    assert!(
        missing.is_empty(),
        "règles absentes de docs/rules-changelog.md : {missing:?}"
    );
}
