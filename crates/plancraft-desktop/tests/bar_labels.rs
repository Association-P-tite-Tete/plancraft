//! Barre de commande : chaque réglage d'un outil a un nom court, dans chaque langue. Sans nom,
//! la barre montrerait la description du schéma, longue et en français seulement.

use std::collections::BTreeSet;

use plancraft_commands::mode::Mode;
use plancraft_desktop::commandbar;
use plancraft_desktop::inspector::FieldKind;

/// Longueur d'un nom, au-delà de laquelle une pastille prend la place de plusieurs.
const LONGEST: usize = 32;

#[test]
fn chaque_reglage_a_un_nom_court() {
    let reg = plancraft_render::command::registry();
    let mut missing = BTreeSet::new();
    let mut long = BTreeSet::new();
    let mut unit = BTreeSet::new();
    // Les textes que l'interface reçoit vraiment, pas tout le catalogue.
    let strings = ["fr", "en"].map(|lang| (lang, plancraft_desktop::ui_strings(lang)));
    for (command, tool) in reg.tools() {
        let schema = reg.input_schema(command).expect("commande de l'outil");
        for f in commandbar::fields(schema, &tool.defaults, Mode::Advanced).0 {
            // Même recherche que `CommandBar.svelte` : nom propre à la commande, sinon nom commun.
            let common = format!("inspector-field-{}", f.name.replace('.', "-"));
            let own = format!("inspector-field-{}-{}", command.replace('.', "-"), f.name);
            for (lang, strings) in &strings {
                let Some(name) = strings.get(&own).or_else(|| strings.get(&common)) else {
                    missing.insert(format!("{lang} {common} ({command})"));
                    continue;
                };
                if name.chars().count() > LONGEST {
                    long.insert(format!("{lang} {common}"));
                }
                // Une liste de choix n'a pas d'unité.
                if f.kind == FieldKind::Choice && name.ends_with("mm)") {
                    unit.insert(format!("{lang} {command} {}", f.name));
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
    assert!(unit.is_empty(), "choix nommés en mm : {unit:?}");
}
