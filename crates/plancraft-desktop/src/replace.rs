//! « Remplacer partout » (S14.6) : modèle de l'objet ou de l'ouverture sélectionné, modèles
//! cibles de la même catégorie, puis `object.replace_all` avec la portée choisie.

use plancraft_commands::replace::opening_model_id;
use plancraft_model::{Opening, Project, ProjectId};
use serde::Serialize;

use plancraft_commands::i18n;

/// Un modèle proposé.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Model {
    pub model_id: String,
    /// Nom dans la langue de l'interface.
    pub name: String,
}

/// Ce que propose « Remplacer partout » pour la sélection.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Options {
    pub source: Model,
    /// Catégorie commune à la source et aux cibles (`door`, `window` ou celle de l'article).
    pub category: String,
    /// Occurrences de la source dans le projet.
    pub count: u64,
    /// Modèles cibles de la même catégorie, la source exclue.
    pub targets: Vec<Model>,
}

fn opening_name(lang: &str, o: &Opening) -> String {
    let kind = serde_json::to_value(o.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let domain = if o.kind.is_window() { "window" } else { "door" };
    let mut params = serde_json::Map::new();
    params.insert(
        "kind".into(),
        i18n::translate(lang, &format!("{domain}-kind-{kind}"), &Default::default()).into(),
    );
    params.insert("width".into(), o.width.round().into());
    params.insert("height".into(), o.height.round().into());
    i18n::translate(lang, "replace_all-opening-model", &params)
}

fn openings(p: &Project) -> impl Iterator<Item = &Opening> {
    p.levels
        .iter()
        .flat_map(|l| l.walls.iter().flat_map(|w| w.openings.iter()))
}

/// Options pour la sélection `ids` (le premier élément sélectionné désigne la source).
pub fn options(p: &Project, ids: &[ProjectId], lang: &str) -> Option<Options> {
    let first = *ids.first()?;
    if let Some(o) = openings(p).find(|o| o.id == first) {
        let source_id = opening_model_id(o);
        let category = if o.kind.is_window() { "window" } else { "door" };
        let mut targets: Vec<Model> = Vec::new();
        for x in openings(p).filter(|x| x.kind.is_window() == o.kind.is_window()) {
            let id = opening_model_id(x);
            if id != source_id && !targets.iter().any(|t| t.model_id == id) {
                targets.push(Model {
                    model_id: id,
                    name: opening_name(lang, x),
                });
            }
        }
        targets.sort_by(|a, b| a.name.cmp(&b.name));
        return Some(Options {
            count: openings(p)
                .filter(|x| opening_model_id(x) == source_id)
                .count() as u64,
            source: Model {
                model_id: source_id,
                name: opening_name(lang, o),
            },
            category: category.to_owned(),
            targets,
        });
    }
    let o = p
        .levels
        .iter()
        .flat_map(|l| l.objects.iter())
        .find(|o| o.id == first)?;
    let item = plancraft_commands::library::item(&o.item_id)?;
    let mut targets: Vec<Model> = plancraft_commands::library::catalog()
        .iter()
        .filter(|i| i.category == item.category && i.id != item.id && !i.id.starts_with("test-"))
        .map(|i| Model {
            model_id: i.id.clone(),
            name: plancraft_commands::library::name(lang, &i.id),
        })
        .collect();
    targets.sort_by(|a, b| a.name.cmp(&b.name));
    Some(Options {
        count: p
            .levels
            .iter()
            .flat_map(|l| l.objects.iter())
            .filter(|x| x.item_id == o.item_id)
            .count() as u64,
        source: Model {
            model_id: item.id.clone(),
            name: plancraft_commands::library::name(lang, &item.id),
        },
        category: item.category.clone(),
        targets,
    })
}
