//! Barre de commande : chaque réglage d'un outil a un nom court, dans chaque langue. Sans nom,
//! la barre montrerait la description du schéma, longue et en français seulement.

use std::collections::BTreeSet;

use plancraft_commands::i18n;
use plancraft_commands::mode::Mode;
use plancraft_desktop::commandbar;

/// Longueur d'un nom, au-delà de laquelle une pastille prend la place de plusieurs.
const LONGEST: usize = 32;

#[test]
fn chaque_reglage_a_un_nom_court() {
    let reg = plancraft_render::command::registry();
    let mut missing = BTreeSet::new();
    let mut long = BTreeSet::new();
    for (command, tool) in reg.tools() {
        let schema = reg.input_schema(command).expect("commande de l'outil");
        for f in commandbar::fields(schema, &tool.defaults, Mode::Advanced).0 {
            // Même clé que `CommandBar.svelte`.
            let key = format!("inspector-field-{}", f.name.replace('.', "-"));
            for lang in ["fr", "en"] {
                if !i18n::has_key(lang, &key) {
                    missing.insert(format!("{lang} {key} ({command})"));
                } else if i18n::translate(lang, &key, &Default::default())
                    .chars()
                    .count()
                    > LONGEST
                {
                    long.insert(format!("{lang} {key}"));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "réglages sans nom, à ajouter dans inspector.ftl :\n{}",
        missing.into_iter().collect::<Vec<_>>().join("\n")
    );
    assert!(long.is_empty(), "noms trop longs : {long:?}");
}
