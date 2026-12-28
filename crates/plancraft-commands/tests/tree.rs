//! Tests de la story S24.22 : objets en arborescence (`project.tree`) et masqués un à un
//! (`view.visibility.set`).

use std::collections::BTreeSet;
use std::sync::Arc;

use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{json, Value};

fn run(ws: &mut Workspace, name: &str, input: Value) -> Result<Value, (String, String)> {
    registry()
        .execute(name, input, ws)
        .map(|r| r.output)
        .map_err(|e| (e.code, e.path))
}

fn ok(ws: &mut Workspace, name: &str, input: Value) -> Value {
    run(ws, name, input.clone()).unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
}

fn sample() -> (Workspace, String) {
    let mut ws = Workspace::new(Arc::new(SystemEnv::default()));
    let doc = ok(&mut ws, "sample.open", json!({"sample": "townhouse"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    (ws, doc)
}

fn tree(ws: &mut Workspace, doc: &str, extra: Value) -> Vec<Value> {
    let mut input = json!({"doc": doc});
    input
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    ok(ws, "project.tree", input)["nodes"]
        .as_array()
        .unwrap()
        .clone()
}

fn children(n: &Value) -> &[Value] {
    n["children"].as_array().map_or(&[], |c| c)
}

fn flat(nodes: &[Value]) -> Vec<&Value> {
    nodes
        .iter()
        .flat_map(|n| std::iter::once(n).chain(flat(children(n))))
        .collect()
}

fn labels(nodes: &[Value]) -> Vec<&str> {
    nodes.iter().map(|n| n["label"].as_str().unwrap()).collect()
}

fn node<'a>(nodes: &'a [Value], label: &str) -> &'a Value {
    flat(nodes)
        .into_iter()
        .find(|n| n["label"] == label)
        .unwrap_or_else(|| panic!("{label} absent de {:?}", labels(nodes)))
}

fn level(ws: &mut Workspace, doc: &str, i: usize) -> Value {
    ok(
        ws,
        "project.describe",
        json!({"doc": doc, "detail": "summary"}),
    )["levels"][i]["id"]
        .clone()
}

/// Niveau du séjour.
fn ground(ws: &mut Workspace, doc: &str) -> Value {
    let d = ok(
        ws,
        "project.describe",
        json!({"doc": doc, "categories": ["room"]}),
    );
    let living = d["objects"].as_array().unwrap().iter().find(|o| {
        let name = o["props"]["name"].as_str().unwrap();
        name.starts_with("Séjour")
    });
    living.unwrap()["level_id"].clone()
}

#[test]
fn req01_par_categorie_metier_puis_sorte() {
    let (mut ws, doc) = sample();
    let g = ground(&mut ws, &doc);
    let t = tree(
        &mut ws,
        &doc,
        json!({"group_by": "category", "level_ids": [g]}),
    );
    let elec = node(&t, "Électricité");
    let kinds = labels(children(elec));
    assert_eq!(kinds[..3], ["Prises", "Éclairages", "Interrupteurs"]);
    assert_eq!(elec["trade"], "electricity");
    assert_eq!(elec["id"], "electricity");
    let order = labels(&t);
    assert_eq!(
        order[..4],
        [
            "Murs et structure",
            "Portes et fenêtres",
            "Pièces",
            "Électricité"
        ]
    );
    // Un appareil dit son circuit.
    let circuits = flat(children(elec));
    assert!(circuits
        .iter()
        .any(|n| n["detail"].as_str().is_some_and(|d| d.starts_with('C'))));
}

#[test]
fn req02_req03_par_piece_et_hors_piece() {
    let (mut ws, doc) = sample();
    let t = tree(&mut ws, &doc, json!({"group_by": "room"}));
    // La toiture, puis les niveaux de bas en haut.
    let top = labels(&t);
    let rank = |l: &str| top.iter().position(|x| *x == l).unwrap();
    assert_eq!(rank("Toiture"), 0);
    assert!(rank("Cave") < rank("Rez-de-chaussée") && rank("Rez-de-chaussée") < rank("Étage"));
    let living = flat(&t)
        .into_iter()
        .find(|n| n["trade"] == "rooms" && n["label"].as_str().unwrap().starts_with("Séjour"))
        .unwrap();
    let inside = children(living);
    assert!(inside.iter().any(|n| n["trade"] == "electricity"));
    assert!(inside.iter().any(|n| n["trade"] == "kitchen_bath"));
    assert!(living["object_id"].is_string());
    let outside = flat(&t)
        .into_iter()
        .find(|n| n["label"] == "Hors pièce" && labels(children(n)).contains(&"Éclairages"));
    assert!(outside.is_some(), "un luminaire extérieur est hors pièce");
}

#[test]
fn req04_la_toiture_montre_toits_lucarnes_et_fenetres_de_toit() {
    let (mut ws, doc) = sample();
    for by in ["room", "category"] {
        let t = tree(&mut ws, &doc, json!({"group_by": by}));
        let roof = node(&t, "Toiture");
        assert_eq!(roof["id"], "roof");
        let roofs = children(roof);
        assert_eq!(roofs.len(), 3, "{by}");
        let dormers: Vec<&Value> = roofs.iter().flat_map(children).collect();
        assert!(!dormers.is_empty());
        for d in dormers {
            assert_eq!(d["object_id"], d["id"], "la lucarne se choisit seule");
        }
    }
    assert_eq!(
        labels(&tree(&mut ws, &doc, json!({"group_by": "room"})))[0],
        "Toiture"
    );
}

/// Un groupe de fenêtres de toit (S15.9) est un seul objet, avec son nombre de fenêtres.
#[test]
fn groupe_de_fenetres_de_toit() {
    let (mut ws, doc) = sample();
    let p = &ws.docs[&doc].project;
    let level = p.levels.iter().find(|l| l.name == "Étage").unwrap();
    let roof = level.roofs[0].id;
    let mut names = Vec::new();
    for (columns, operation) in [(1, "pivot"), (2, "pivot"), (2, "glazed_roof")] {
        let w = json!({"doc": doc, "roof_id": roof, "plane_id": 0, "position": [6000, 1200], "width_mm": 300, "height_mm": 300, "columns": columns, "operation": operation});
        let id = ok(&mut ws, "roof_window.place", w)["window_id"].clone();
        let t = tree(&mut ws, &doc, json!({"group_by": "category"}));
        let n = flat(&t).into_iter().find(|n| n["id"] == id).unwrap();
        names.push(n["label"].as_str().unwrap().to_owned());
        ok(
            &mut ws,
            "roof_window.delete",
            json!({"doc": doc, "window_id": id}),
        );
    }
    let one = "Fenêtre de toit";
    assert_eq!(names, [one, "Fenêtre de toit ×2", one]);
}

#[test]
fn req05_memes_objets_et_memes_comptes_que_project_describe() {
    let (mut ws, doc) = sample();
    let mut cursor = Value::Null;
    let mut known = BTreeSet::new();
    loop {
        let mut input = json!({"doc": doc});
        if !cursor.is_null() {
            input["cursor"] = cursor.clone();
        }
        let d = ok(&mut ws, "project.describe", input);
        for o in d["objects"].as_array().unwrap() {
            known.insert(o["id"].as_str().unwrap().to_owned());
        }
        cursor = d["next_cursor"].clone();
        if cursor.is_null() {
            break;
        }
    }
    for by in ["category", "room"] {
        let t = tree(&mut ws, &doc, json!({"group_by": by}));
        let all = flat(&t);
        let seen: BTreeSet<String> = all
            .iter()
            .filter_map(|n| n["object_id"].as_str().map(str::to_owned))
            .collect();
        // Lucarnes et fenêtres de toit : décrites avec leur toiture, choisies seules (S15.10).
        assert!(known.is_subset(&seen), "{by}");
        for id in seen.difference(&known) {
            let o = ok(&mut ws, "object.get", json!({"doc": doc, "object_id": id}));
            let category = o["object"]["category"].as_str().unwrap();
            assert!(["dormer", "roof_window"].contains(&category), "{category}");
        }
        let ids: BTreeSet<&str> = all.iter().map(|n| n["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), all.len(), "{by} : lignes toutes distinctes");
        let parts = all
            .iter()
            .filter(|n| n["object_id"].is_string() && n["object_id"] != n["id"]);
        let total: u64 = t.iter().map(|n| n["count"].as_u64().unwrap()).sum();
        assert_eq!(total as usize, seen.len() + parts.count(), "{by}");
        for n in &all {
            let under = flat(children(n));
            let objects = under.iter().filter(|c| c["object_id"].is_string()).count();
            assert_eq!(n["count"], objects, "{}", n["label"]);
        }
    }
}

#[test]
fn req08_chercher_dans_le_nom_et_la_piece() {
    let (mut ws, doc) = sample();
    let t = tree(
        &mut ws,
        &doc,
        json!({"group_by": "category", "query": "SEJOUR"}),
    );
    let leaves: Vec<Value> = flat(&t)
        .into_iter()
        .filter(|n| n["object_id"].is_string())
        .cloned()
        .collect();
    assert!(leaves.len() > 10);
    for n in &leaves {
        assert!(n["label"].as_str().unwrap().contains("Séjour"), "{n}");
    }
    let two = tree(
        &mut ws,
        &doc,
        json!({"group_by": "category", "query": "prise sejour"}),
    );
    assert_eq!(labels(&two), ["Électricité"]);
    let none = tree(&mut ws, &doc, json!({"group_by": "room", "query": "zzz"}));
    assert!(none.is_empty());
}

#[test]
fn req09_masquer_un_objet_sans_toucher_au_projet() {
    let (mut ws, doc) = sample();
    let before = ws.doc(&doc).unwrap().project.clone();
    let of = |t: &[Value], id: &Value| {
        flat(t)
            .into_iter()
            .find(|n| n["id"] == *id)
            .map(|n| n["visible"].clone())
            .unwrap()
    };
    let view = json!({"group_by": "category", "view_id": "plan"});
    let t = tree(&mut ws, &doc, view.clone());
    assert!(flat(&t).iter().all(|n| n["visible"] == true));
    let window = children(&children(node(&t, "Portes et fenêtres"))[0])[0]["id"].clone();
    let wall = before
        .levels
        .iter()
        .flat_map(|l| &l.walls)
        .find(|w| w.openings.iter().any(|o| json!(o.id) == window))
        .unwrap();
    let set = |ws: &mut Workspace, extra: Value| {
        let mut i = json!({"doc": doc, "view_id": "plan"});
        i.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        ok(ws, "view.visibility.set", i)
    };
    ok(
        &mut ws,
        "selection.set",
        json!({"doc": doc, "object_ids": [window], "mode": "replace"}),
    );
    // Un mur emporte ses ouvertures, ici et dans la sélection.
    let out = set(&mut ws, json!({"hide": [wall.id]}));
    assert_eq!(out["hidden"], json!([wall.id]));
    assert_eq!(out["trades"].as_array().unwrap().len(), 6);
    assert_eq!(of(&tree(&mut ws, &doc, view.clone()), &window), false);
    let sel = ok(&mut ws, "selection.get", json!({"doc": doc}));
    assert_eq!(sel["object_ids"], json!([]));
    // Remontrer l'ouverture remontre son mur ; le reste de son métier masqué le reste (#647).
    set(&mut ws, json!({"trades": ["rooms"]}));
    let out = set(&mut ws, json!({"show": [window]}));
    assert_eq!(out["hidden"], json!([]));
    assert_eq!(out["trades"], json!(["rooms"]));
    assert_eq!(of(&tree(&mut ws, &doc, view.clone()), &window), true);
    let elec = tree(&mut ws, &doc, view);
    assert_eq!(node(&elec, "Électricité")["visible"], false);

    let bad = json!({"doc": doc, "view_id": "plan", "hide": [wall.id, before.id]});
    assert_eq!(
        run(&mut ws, "view.visibility.set", bad),
        Err(("object_not_found".into(), "/hide/1".into()))
    );
    assert_eq!(ws.doc(&doc).unwrap().project, before, "projet inchangé");
}

#[test]
fn req12_des_noms_traduits_jamais_un_identifiant() {
    let (mut ws, doc) = sample();
    for lang in ["fr", "en-US"] {
        for by in ["category", "room"] {
            let t = tree(&mut ws, &doc, json!({"group_by": by, "lang": lang}));
            for n in flat(&t) {
                let l = n["label"].as_str().unwrap();
                let raw = l.contains('_')
                    || l.contains("kind-")
                    || l.contains("tree-")
                    || l.contains("category")
                    || n["object_id"].as_str().is_some_and(|id| l.contains(id));
                assert!(!l.is_empty() && !raw, "{lang} {by} : {l}");
            }
        }
    }
    let en = tree(&mut ws, &doc, json!({"group_by": "category", "lang": "en"}));
    assert_eq!(labels(&en)[0], "Walls and structure");
}

#[test]
fn niveau_ou_vue_inconnus() {
    let (mut ws, doc) = sample();
    let l = level(&mut ws, &doc, 0);
    let project = ws.doc(&doc).unwrap().project.id;
    let e = run(
        &mut ws,
        "project.tree",
        json!({"doc": doc, "group_by": "room", "level_ids": [l, project]}),
    );
    assert_eq!(e, Err(("level_not_found".into(), "/level_ids/1".into())));
    let e = run(
        &mut ws,
        "project.tree",
        json!({"doc": doc, "group_by": "room", "view_id": "autre"}),
    );
    assert_eq!(e.unwrap_err().0, "view_not_found");
}

/// S14.17 : chercher tous les objets d'un coup rend ce que rend la recherche un par un.
#[test]
fn objets_situes_comme_un_par_un() {
    use plancraft_commands::describe::{find_object, locate};
    let (mut ws, doc) = sample();
    let level = ws.docs[&doc].project.levels[0].id;
    let cote = json!({"doc": doc, "view_id": "plan", "kind": "linear",
        "anchors": [{"point": [0, 0]}, {"point": [3000, 0]}]});
    ok(&mut ws, "dimension.create", cote);
    let p = &ws.docs[&doc].project;
    let mut ids: Vec<_> = p
        .levels
        .iter()
        .flat_map(|l| plancraft_commands::describe::level_objects(p, l))
        .map(|o| o.id)
        .collect();
    let roofs = || p.levels.iter().flat_map(|l| &l.roofs);
    ids.extend(roofs().flat_map(|r| r.dormers.iter().map(|d| d.id)));
    ids.extend(roofs().flat_map(|r| r.windows.iter().map(|w| w.id)));
    ids.extend(p.defects.iter().map(|d| d.id));
    for vd in p.dimensions.values() {
        ids.extend(vd.manual.iter().map(|d| d.id));
        ids.extend(vd.level_marks.iter().map(|m| m.id));
    }
    // Niveau : pas un objet.
    ids.push(level);
    let found = locate(p, &ids);
    for id in ids {
        let one = find_object(p, id).map(|o| (o.category, o.level_id));
        assert_eq!(found.get(&id).copied(), one, "{id}");
    }
}
