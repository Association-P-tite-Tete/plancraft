//! Tests de la story S24.21 : plan par métier (`view.visibility.get`, `view.visibility.set`).

use std::path::PathBuf;
use std::sync::Arc;

use plancraft_commands::visibility::{objects, reveal, Trade};
use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{json, Value};

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("plancraft-s2421-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    /// Espace de travail neuf sur ce dossier : un redémarrage de l'application.
    fn ws(&self) -> Workspace {
        Workspace::new(Arc::new(SystemEnv::with_data_dir(self.0.join("donnees"))))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(ws: &mut Workspace, name: &str, input: Value) -> Result<Value, (String, String)> {
    registry()
        .execute(name, input, ws)
        .map(|r| r.output)
        .map_err(|e| (e.code, e.path))
}

fn ok(ws: &mut Workspace, name: &str, input: Value) -> Value {
    run(ws, name, input.clone()).unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
}

fn sample(ws: &mut Workspace) -> String {
    ok(ws, "sample.open", json!({"sample": "townhouse"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Métiers montrés, dans l'ordre des boutons.
fn visible(ws: &mut Workspace, doc: &str) -> Vec<String> {
    ok(
        ws,
        "view.visibility.get",
        json!({"doc": doc, "view_id": "plan"}),
    )["trades"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["visible"] == true)
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect()
}

const ALL: [&str; 6] = [
    "structure",
    "rooms",
    "electricity",
    "water",
    "kitchen_bath",
    "dimensions",
];

#[test]
fn req01_req02_req03_six_metiers_masquer_et_tout_remontrer() {
    let dir = Dir::new("metiers");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    assert_eq!(visible(&mut ws, &doc), ALL);
    let out = ok(
        &mut ws,
        "view.visibility.set",
        json!({"doc": doc, "view_id": "plan", "trades": ["dimensions", "structure", "structure"]}),
    );
    // Rendus dans l'ordre des boutons, sans doublon.
    assert_eq!(
        out,
        json!({"trades": ["structure", "dimensions"], "hidden": []})
    );
    assert_eq!(visible(&mut ws, &doc), ["structure", "dimensions"]);
    let set = json!({"doc": doc, "view_id": "plan", "trades": ALL});
    ok(&mut ws, "view.visibility.set", set);
    assert_eq!(visible(&mut ws, &doc), ALL);
    // Tout montrer ne laisse rien à garder.
    assert!(ws.ui_views[&doc].hidden_trades.is_empty());
}

#[test]
fn req02_chaque_objet_du_projet_a_son_metier() {
    let dir = Dir::new("table");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let p = &ws.docs[&doc].project;
    let all = objects(p);
    let trade = |id| all.iter().find(|o| o.0 == id).map(|o| o.2);
    // Tout objet décrit au registre est rangé.
    for l in &p.levels {
        for o in plancraft_commands::describe::level_objects(p, l) {
            assert!(trade(o.id).is_some(), "{} sans métier", o.category);
        }
    }
    let l = &p.levels[0];
    assert_eq!(trade(l.walls[0].id), Some(Trade::Structure));
    assert_eq!(trade(l.rooms[0].id), Some(Trade::Rooms));
    // Escaliers et planchers suivent les murs, les textes suivent les cotes.
    assert_eq!(Trade::of_kind("stair"), Some(Trade::Structure));
    assert_eq!(Trade::of_kind("slab"), Some(Trade::Structure));
    assert_eq!(Trade::of_kind("annotation"), Some(Trade::Dimensions));
    // Les désordres de visite ne se masquent pas.
    assert_eq!(Trade::of_kind("defect"), None);
    // Sanitaires dans l'aménagement, production d'eau chaude dans l'eau.
    let item = |id| Trade::of_item(plancraft_commands::library::item(id).unwrap());
    assert_eq!(item("bathtub-170"), Trade::KitchenBath);
    assert_eq!(item("wc"), Trade::KitchenBath);
    assert_eq!(item("water-heater"), Trade::Water);
    // Mêmes identifiants que le rail.
    for t in Trade::ALL {
        assert!(plancraft_commands::tools::TRADES.contains(&t.id()));
        assert_eq!(Trade::from_id(t.id()), Some(t));
        assert_eq!(serde_json::to_value(t).unwrap(), t.id());
    }
}

#[test]
fn req05_un_objet_masque_quitte_la_selection() {
    let dir = Dir::new("selection");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let l = &ws.docs[&doc].project.levels[0];
    let (wall, room) = (l.walls[0].id, l.rooms[0].id);
    ok(
        &mut ws,
        "selection.set",
        json!({"doc": doc, "object_ids": [wall, room]}),
    );
    ok(
        &mut ws,
        "view.visibility.set",
        json!({"doc": doc, "view_id": "plan", "trades": ["structure"]}),
    );
    assert_eq!(ws.docs[&doc].selection, [wall]);
}

/// Isoler un métier d'un double-clic l'éteint d'abord : sa sélection revient avec lui.
#[test]
fn req05_la_selection_revient_avec_son_metier() {
    let dir = Dir::new("selection-gardee");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let l = &ws.docs[&doc].project.levels[0];
    let (wall, room) = (l.walls[0].id, l.rooms[0].id);
    let show = |ws: &mut Workspace, trades: &[&str]| {
        ok(
            ws,
            "view.visibility.set",
            json!({"doc": doc, "view_id": "plan", "trades": trades}),
        );
        ws.docs[&doc].selection.clone()
    };
    let select = |ws: &mut Workspace, ids: Value| {
        ok(ws, "selection.set", json!({"doc": doc, "object_ids": ids}));
    };
    select(&mut ws, json!([wall, room]));
    assert_eq!(show(&mut ws, &["structure"]), [wall]);
    assert!(show(&mut ws, &[]).is_empty());
    assert_eq!(show(&mut ws, &["structure", "rooms"]), [wall, room]);
    // Un autre choix entre-temps : l'ancien ne revient pas.
    show(&mut ws, &["structure"]);
    select(&mut ws, json!([]));
    assert!(show(&mut ws, &ALL).is_empty());
    // Vidée exprès alors que tout ce qui était choisi est masqué : elle reste vide.
    select(&mut ws, json!([room]));
    assert!(show(&mut ws, &["structure"]).is_empty());
    select(&mut ws, json!([]));
    assert!(show(&mut ws, &ALL).is_empty());
}

/// Un appareil sanitaire se voit avec l'eau comme avec l'aménagement.
#[test]
fn req02_sanitaires_avec_l_eau_ou_l_amenagement() {
    let dir = Dir::new("sanitaires");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let level = ws.docs[&doc].project.levels[0].id;
    let mut place = |item: &str| -> plancraft_model::ProjectId {
        let out = ok(
            &mut ws,
            "library.place",
            json!({"doc": doc, "level_id": level, "item_id": item, "point": [0, 0]}),
        );
        serde_json::from_value(out["object_id"].clone()).unwrap()
    };
    let (wc, sofa, heater) = (place("wc"), place("sofa-3"), place("water-heater"));
    let p = &ws.docs[&doc].project;
    let masked = |t: &[Trade]| {
        let ids = plancraft_commands::visibility::masked(p, &t.iter().copied().collect());
        [wc, sofa, heater].map(|id| ids.contains(&id))
    };
    assert_eq!(masked(&[Trade::Water]), [false, false, true]);
    assert_eq!(masked(&[Trade::KitchenBath]), [false, true, false]);
    assert_eq!(masked(&[Trade::Water, Trade::KitchenBath]), [true; 3]);
    // Remontré, il ne rallume aucun métier.
    let mut show = |trades: &[&str]| {
        let set = |hide: Value| json!({"doc": doc, "view_id": "plan", "trades": trades, "hide": hide, "show": [wc]});
        ok(&mut ws, "view.visibility.set", set(json!([wc])))["trades"].clone()
    };
    assert_eq!(show(&["water"]), json!(["water"]));
    assert_eq!(show(&["rooms"]), json!(["rooms"]));
}

#[test]
fn req06_remontrer_les_metiers_d_un_outil() {
    use plancraft_commands::visibility::of_tool;
    let dir = Dir::new("outil");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    ok(
        &mut ws,
        "view.visibility.set",
        json!({"doc": doc, "view_id": "plan", "trades": ["structure"]}),
    );
    assert_eq!(of_tool("openings", "door.place"), [Trade::Structure]);
    assert_eq!(of_tool("rooms", "annotation.text"), [Trade::Dimensions]);
    assert!(of_tool("site", "site.feature.place").is_empty());
    let water = of_tool("water", "plumb.pipe.create");
    assert!(reveal(&mut ws, &doc, "plan", &water).unwrap());
    assert!(!reveal(&mut ws, &doc, "plan", &water).unwrap());
    assert_eq!(visible(&mut ws, &doc), ["structure", "water"]);
    // Un appareil sanitaire se voit déjà avec l'eau.
    let sanitary = of_tool("water", "plumb.fixture.place");
    assert!(!reveal(&mut ws, &doc, "plan", &sanitary).unwrap());
}

#[test]
fn req07_projet_et_historique_inchanges() {
    let dir = Dir::new("historique");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let history = |ws: &mut Workspace| ok(ws, "history.list", json!({"doc": doc}));
    let (project, before) = (ws.docs[&doc].project.clone(), history(&mut ws));
    let saved = ws.docs[&doc].save_state.clone();
    ok(
        &mut ws,
        "view.visibility.set",
        json!({"doc": doc, "view_id": "plan", "trades": ["rooms"]}),
    );
    assert_eq!(ws.docs[&doc].project, project);
    assert_eq!(history(&mut ws), before);
    assert_eq!(ws.docs[&doc].save_state, saved);
}

#[test]
fn req09_retablis_a_la_reouverture() {
    let dir = Dir::new("reouverture");
    let path = dir.0.join("maison.plancraft");
    let path = path.to_str().unwrap();
    {
        let mut ws = dir.ws();
        let doc = sample(&mut ws);
        ok(&mut ws, "project.save", json!({"doc": doc, "path": path}));
        ok(
            &mut ws,
            "view.visibility.set",
            json!({"doc": doc, "view_id": "plan", "trades": ["structure", "rooms", "water"]}),
        );
    }
    let mut ws = dir.ws();
    let doc = ok(&mut ws, "project.open", json!({"path": path}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(visible(&mut ws, &doc), ["structure", "rooms", "water"]);
    // Les onglets gardés à côté ne les perdent pas.
    ok(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "3d"}}),
    );
    assert_eq!(visible(&mut ws, &doc), ["structure", "rooms", "water"]);
}

/// Un autre projet enregistré au même endroit part avec tout affiché ; les titres des onglets ne
/// sortent pas du projet ; oublier le projet efface ses réglages.
#[test]
fn req09_reglages_propres_au_projet() {
    let dir = Dir::new("meme-nom");
    let path = dir.0.join("Nouveau projet.plancraft");
    let path = path.to_str().unwrap();
    let mut ws = dir.ws();
    let save = |ws: &mut Workspace| {
        let doc = sample(ws);
        ok(ws, "project.save", json!({"doc": doc, "path": path}));
        doc
    };
    let reopen = |ws: &mut Workspace| {
        *ws = dir.ws();
        let out = ok(ws, "project.open", json!({"path": path}));
        out["doc"].as_str().unwrap().to_owned()
    };
    let hide = |ws: &mut Workspace, doc: &str| {
        let input = json!({"doc": doc, "view_id": "plan", "trades": ["rooms"]});
        ok(ws, "view.visibility.set", input);
    };
    let doc = save(&mut ws);
    let level = ws.docs[&doc].project.levels[0].id;
    let section = ok(
        &mut ws,
        "section.create",
        json!({"doc": doc, "level_id": level, "line": [[0, 0], [3000, 0]], "look": "left", "name": "Chez Dupont"}),
    );
    let view = json!({"kind": "section", "id": section["view_id"]});
    ok(&mut ws, "ui.views.open", json!({"doc": doc, "view": view}));
    ok(&mut ws, "project.save", json!({"doc": doc}));
    hide(&mut ws, &doc);
    let kept = || -> Vec<String> {
        ws.env()
            .data_list("ui/tabs")
            .unwrap()
            .iter()
            .map(|(k, _)| String::from_utf8(ws.env().data_read(k).unwrap()).unwrap())
            .collect()
    };
    let files = kept();
    assert_eq!(files.len(), 1);
    assert!(!files[0].contains("Dupont"), "{}", files[0]);
    let doc = reopen(&mut ws);
    assert_eq!(visible(&mut ws, &doc), ["rooms"]);
    let tabs = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert!(tabs.to_string().contains("Chez Dupont"));

    // Autre projet, même fichier.
    ws = dir.ws();
    save(&mut ws);
    let doc = reopen(&mut ws);
    assert_eq!(visible(&mut ws, &doc), ALL);

    hide(&mut ws, &doc);
    ok(&mut ws, "recent.forget", json!({"path": path}));
    let doc = reopen(&mut ws);
    assert_eq!(visible(&mut ws, &doc), ALL);
}

#[test]
fn req10_metier_inconnu_refuse_sans_rien_changer() {
    let dir = Dir::new("inconnu");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let e = run(
        &mut ws,
        "view.visibility.set",
        json!({"doc": doc, "view_id": "plan", "trades": ["structure", "xyz"]}),
    )
    .unwrap_err();
    assert_eq!(e.0, "invalid_input");
    assert_eq!(visible(&mut ws, &doc), ALL);
    for name in ["view.visibility.get", "view.visibility.set"] {
        let mut input = json!({"doc": doc, "view_id": "inconnue"});
        if name.ends_with("set") {
            input["trades"] = json!([]);
        }
        assert_eq!(run(&mut ws, name, input).unwrap_err().0, "view_not_found");
    }
}

#[test]
fn le_compte_suit_le_niveau_affiche() {
    let dir = Dir::new("compte");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let get = json!({"doc": doc, "view_id": "plan"});
    let out = ok(&mut ws, "view.visibility.get", get);
    let p = &ws.docs[&doc].project;
    let level = ws.docs[&doc].views["plan"].active_level(p).unwrap();
    let rooms = &p.levels.iter().find(|l| l.id == level).unwrap().rooms;
    assert_eq!(out["trades"][1]["count"], rooms.len());
}

/// #647 : remontrer un seul objet d'un métier masqué laisse les autres masqués ; le métier est
/// dit partiel jusqu'à ce qu'il soit montré en entier.
#[test]
fn t647_un_seul_objet_d_un_metier_masque() {
    let dir = Dir::new("un-seul");
    let mut ws = dir.ws();
    let doc = sample(&mut ws);
    let (wall, door, other) = {
        let level = &ws.docs[&doc].project.levels[0];
        let wall = level.walls.iter().find(|w| w.openings.len() == 1).unwrap();
        let other = level.walls.iter().find(|w| w.id != wall.id).unwrap();
        (wall.id, wall.openings[0].id, other.id)
    };
    let set = |ws: &mut Workspace, mut v: Value| {
        v["doc"] = json!(doc);
        v["view_id"] = json!("plan");
        ok(ws, "view.visibility.set", v)
    };
    let masked = |ws: &Workspace| {
        let off = plancraft_commands::visibility::hidden(ws, &doc, "plan");
        let off = off.masked(&ws.docs[&doc].project);
        [wall, door, other].map(|id| off.contains(&id))
    };
    let structure = |ws: &mut Workspace| {
        let out = ok(
            ws,
            "view.visibility.get",
            json!({"doc": doc, "view_id": "plan"}),
        );
        let t = &out["trades"][0];
        (t["visible"] == true, t["partial"] == true)
    };
    let rest = [
        "rooms",
        "electricity",
        "water",
        "kitchen_bath",
        "dimensions",
    ];
    let out = set(&mut ws, json!({"trades": rest}));
    assert_eq!(masked(&ws), [true; 3]);
    // Une porte revient avec son mur, sans les autres murs.
    let after = set(&mut ws, json!({"show": [door]}));
    assert_eq!(after, out, "aucun métier rallumé");
    assert_eq!(masked(&ws), [false, false, true]);
    assert_eq!(structure(&mut ws), (false, true));
    // Masquée de nouveau, elle rejoint son métier.
    set(&mut ws, json!({"hide": [door]}));
    assert_eq!(masked(&ws), [false, true, true]);
    set(&mut ws, json!({"hide": [wall]}));
    assert_eq!(masked(&ws), [true; 3]);
    assert_eq!(structure(&mut ws), (false, false));
    // Un mur revient avec ce qu'il porte ; changer un autre métier n'y touche pas.
    set(&mut ws, json!({"show": [wall]}));
    set(&mut ws, json!({"trades": ["rooms"]}));
    assert_eq!(masked(&ws), [false, false, true]);
    // Le métier entier montré puis masqué oublie l'exception.
    set(&mut ws, json!({"trades": ALL}));
    assert_eq!(
        (masked(&ws), structure(&mut ws)),
        ([false; 3], (true, false))
    );
    set(&mut ws, json!({"trades": rest}));
    assert_eq!(masked(&ws), [true; 3]);
}
