//! S14.1 : cœur de l'application de bureau, piloté comme le fait la coquille (souris, clavier,
//! menus). Le rendu passe par l'adaptateur logiciel ; les tests de rendu sont sérialisés.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::inspector::FieldKind;
use plancraft_desktop::lang::ui_language;
use plancraft_desktop::log::LogOrigin;
use plancraft_desktop::{ui_strings, Desktop, Pointer};
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

/// Un seul rendu à la fois (pilote logiciel sensible aux accès concurrents).
fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-desktop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(dir: &Dir) -> Desktop {
    app_in(dir, "fr")
}

fn app_in(dir: &Dir, lang: &str) -> Desktop {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, lang, Adapter::Software);
    d.resize(800, 600);
    d
}

/// Rendu de la vue, ou `None` quand la machine n'a aucun adaptateur (runner macOS virtualisé
/// sans Metal). En CI Linux, `PLANCRAFT_REQUIRE_GPU=1` rend l'adaptateur obligatoire.
fn render(d: &mut Desktop) -> Option<plancraft_render::Image> {
    match d.frame() {
        Ok(img) => Some(img.expect("image").clone()),
        Err(e)
            if e.code == "render_unavailable"
                && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() =>
        {
            eprintln!("rendu ignoré, aucun adaptateur : {e:?}");
            None
        }
        Err(e) => panic!("rendu : {e:?}"),
    }
}

fn walls(d: &mut Desktop) -> Vec<Value> {
    let doc = d.doc().unwrap().to_owned();
    let out = d
        .execute("wall.list", json!({ "doc": doc }))
        .expect("wall.list");
    out["walls"].as_array().cloned().unwrap_or_default()
}

/// Trace un mur de 4 m avec l'outil Mur, à l'écran, comme l'utilisateur (REQ-04).
fn draw_wall(d: &mut Desktop) {
    d.new_project("Essai").unwrap();
    // Vue 1:50 à 100 % : 1 mm papier = 3,78 px environ ; on part d'une vue centrée sur 0.
    d.set_tool("wall").unwrap();
    d.pointer(Pointer::Click([200.0, 300.0])).unwrap();
    d.pointer(Pointer::Move([600.0, 300.0])).unwrap();
    d.pointer(Pointer::Click([600.0, 300.0])).unwrap();
    d.key("Enter").unwrap();
}

#[test]
fn req03_opens_a_file_with_project_open() {
    let _g = gpu();
    let dir = Dir::new("ouvrir");
    let path = dir.0.join("maison.plancraft");
    let mut d = app(&dir);
    d.new_project("Maison").unwrap();
    d.save(Some(path.to_str().unwrap())).unwrap();
    d.close().unwrap();
    assert!(d.doc().is_none());
    d.open(path.to_str().unwrap()).unwrap();
    assert_eq!(d.status().project.as_deref(), Some("Maison"));
    // REQ-12 : un projet juste ouvert n'est pas modifié.
    assert!(!d.modified());
    let commands: Vec<String> = d.log_rows(0, 100).into_iter().map(|e| e.command).collect();
    assert!(
        commands.contains(&"project.open".to_owned()),
        "{commands:?}"
    );
    // REQ-02 : une image de la vue centrale est rendue pour le projet ouvert.
    if let Some(img) = render(&mut d) {
        assert_eq!((img.width, img.height), (800, 600));
    }
}

#[test]
fn req04_wall_tool_runs_wall_create() {
    let _g = gpu();
    let dir = Dir::new("outil");
    let mut d = app(&dir);
    draw_wall(&mut d);
    let w = walls(&mut d);
    assert_eq!(w.len(), 1, "{w:?}");
    let last = d.log_rows(0, 100).pop().unwrap();
    assert_eq!(last.command, "wall.create");
    assert_eq!(last.origin, LogOrigin::Ui);
    assert!(last.error.is_none());
    // REQ-12 : projet modifié, puis enregistré.
    assert!(d.modified());
    d.save(Some(dir.0.join("m.plancraft").to_str().unwrap()))
        .unwrap();
    assert!(!d.modified());
}

#[test]
fn req05_req06_inspector_edits_through_update_command() {
    let _g = gpu();
    let dir = Dir::new("inspecteur");
    let mut d = app(&dir);
    draw_wall(&mut d);
    d.set_tool("select").unwrap();
    // Le rendu sert au clic : le mur est sous le milieu du tracé.
    if render(&mut d).is_none() {
        return;
    }
    d.pointer(Pointer::Click([400.0, 300.0])).unwrap();
    let sel = d.selection().unwrap();
    assert_eq!(sel.object_ids.len(), 1, "mur sélectionné par clic");
    let form = d.inspector().unwrap().expect("formulaire");
    assert_eq!(form.command, "wall.update");
    assert_eq!(form.id_field, "wall_id");
    let field = |n: &str| form.fields.iter().find(|f| f.name == n).cloned().unwrap();
    assert_eq!(field("thickness").kind, FieldKind::Number);
    assert!(field("thickness").editable);
    assert!(field("thickness").exclusive_minimum);
    assert_eq!(field("height").kind, FieldKind::Number);
    let align = field("alignment");
    assert_eq!(align.kind, FieldKind::Choice);
    let values: Vec<Value> = align.choices.iter().map(|c| c.value.clone()).collect();
    assert_eq!(values, vec![json!("center"), json!("left"), json!("right")]);
    assert_eq!(field("start").kind, FieldKind::Point);
    let before = field("thickness").value.as_f64().unwrap();
    assert!(before > 0.0);

    d.set_property("thickness", json!(300.0)).unwrap();
    let last = d.log_rows(0, 100).pop().unwrap();
    assert_eq!(last.command, "wall.update");
    let form = d.inspector().unwrap().unwrap();
    let t = form.fields.iter().find(|f| f.name == "thickness").unwrap();
    assert_eq!(t.value, json!(300.0));
    // Valeur refusée par le schéma : erreur traduite, rien de changé.
    let err = d.set_property("thickness", json!(-5.0)).unwrap_err();
    assert_eq!(err.code, "invalid_input");
    assert!(!err.message.is_empty());
}

#[test]
fn req07_selection_is_drawn_in_the_view() {
    let _g = gpu();
    let dir = Dir::new("selection");
    let mut d = app(&dir);
    draw_wall(&mut d);
    d.set_tool("select").unwrap();
    let id = walls(&mut d)[0]["wall_id"].clone();
    let blue = |img: &plancraft_render::Image| {
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| img.pixel(x, y) == plancraft_render::interactive::selection_rgba())
            .count()
    };
    let Some(before) = render(&mut d) else {
        return;
    };
    let none = blue(&before);
    let doc = d.doc().unwrap().to_owned();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [id] }))
        .unwrap();
    let some = blue(&render(&mut d).expect("image"));
    assert_eq!(none, 0);
    assert!(some > 100, "{some} pixels de sélection");
    // Échap vide la sélection.
    d.key("Escape").unwrap();
    assert!(d.selection().unwrap().object_ids.is_empty());
}

#[test]
fn req10_language_of_the_system_or_french() {
    assert_eq!(ui_language(Some("en-US")), "en");
    assert_eq!(ui_language(Some("en_GB.UTF-8")), "en");
    assert_eq!(ui_language(Some("fr-FR")), "fr");
    assert_eq!(ui_language(Some("de-DE")), "fr");
    assert_eq!(ui_language(None), "fr");
    let en = ui_strings("en");
    let fr = ui_strings("fr");
    assert_eq!(en["menu-file"], "File");
    assert_eq!(fr["menu-file"], "Fichier");
    assert_eq!(fr["dialog-unsaved-discard"], "Ne pas enregistrer");
    // Mêmes clés dans les deux langues, et seulement celles de l'interface.
    assert_eq!(en.keys().collect::<Vec<_>>(), fr.keys().collect::<Vec<_>>());
    assert!(fr.keys().all(|k| plancraft_desktop::UI_PREFIXES
        .iter()
        .any(|p| k.starts_with(p))));
}

#[test]
fn req13_log_rows_are_read_by_window() {
    let mut log = plancraft_desktop::log::CommandLog::default();
    for i in 0..(plancraft_desktop::log::LOG_MAX + 5) {
        log.push(&format!("c{i}"), LogOrigin::Ui, None);
    }
    assert_eq!(log.len(), plancraft_desktop::log::LOG_MAX);
    let rows = log.rows(100, 140);
    assert_eq!(rows.len(), 40);
    assert_eq!(rows[0].seq, 106);
    assert!(log.rows(9_990, 20_000).len() == 10);
}

#[test]
fn req14_assistant_calls_reach_the_log_and_the_view() {
    let _g = gpu();
    let dir = Dir::new("assistant");
    let mut d = app(&dir);
    d.new_project("Partagé").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let bridge = d.start_bridge(runtime.handle()).unwrap();
    let g0 = d.generation();
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "essai", "version": "0" }
    });
    let call = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {
            "name": "wall.create",
            "arguments": { "doc": doc, "level_id": level, "points": [[0, 0], [3000, 0]] },
            "_meta": meta,
        }
    });
    let mut out = Vec::new();
    runtime
        .block_on(plancraft_mcp::bridge::relay(
            &bridge.info,
            format!("{call}\n").as_bytes(),
            &mut out,
        ))
        .unwrap();
    let reply: Value = serde_json::from_slice(&out).expect("réponse");
    assert!(
        reply["result"]["structuredContent"]["wall_ids"].is_array(),
        "{reply}"
    );
    assert_eq!(walls(&mut d).len(), 1);
    let last = d.log_rows(0, 100).pop().unwrap();
    assert_eq!(
        (last.command.as_str(), last.origin),
        ("wall.create", LogOrigin::Mcp)
    );
    // S14.11/REQ-02 : l'opération de l'assistant porte son étiquette dans le journal.
    let op = &d.journal_rows(0, 1)[0];
    assert_eq!((op.command.as_str(), op.origin), ("wall.create", "agent"));
    assert!(d.generation() > g0);
    d.stop_bridge(bridge);
}

#[test]
fn opening_a_missing_file_gives_a_translated_error() {
    let dir = Dir::new("absent");
    let mut d = app(&dir);
    let e = d
        .open(dir.0.join("absent.plancraft").to_str().unwrap())
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
    assert!(e.message.contains("absent.plancraft"), "{}", e.message);
    assert!(d.doc().is_none());
}

fn objects(d: &mut Desktop) -> Vec<Value> {
    let doc = d.doc().unwrap().to_owned();
    let out = d
        .execute(
            "project.describe",
            json!({ "doc": doc, "categories": ["furniture"] }),
        )
        .expect("project.describe");
    out["objects"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|o| {
            d.execute("object.get", json!({ "doc": doc, "object_id": o["id"] }))
                .expect("object.get")["object"]
                .clone()
        })
        .collect()
}

/// S14.4/REQ-06, REQ-07 : panneau Bibliothèque, pose d'un objet à la souris, manipulation au
/// clavier, annulation.
#[test]
fn s14_4_pose_et_manipulation_d_un_objet() {
    let dir = Dir::new("bibliotheque");
    let mut d = app(&dir);
    assert!(d.set_tool("place:sofa-3").is_err(), "pas de projet");
    d.new_project("Séjour").unwrap();
    // Panneau : catégories, objets d'une catégorie avec vignette, recherche.
    let living = d.library(None, Some("living")).unwrap();
    assert!(living["categories"].as_array().unwrap().len() >= 6);
    let items = living["items"].as_array().unwrap();
    assert!(items.iter().all(|i| i["category"] == "living"));
    assert!(items[0]["thumbnail"].as_str().unwrap().starts_with("<svg"));
    let found = d.library(Some("canapé"), None).unwrap();
    assert!(found["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["item_id"] == "sofa-3"));
    assert!(!found["categories"].as_array().unwrap().is_empty());
    let e = d.set_tool("place:inconnu").unwrap_err();
    assert_eq!(e.code, "item_not_found");
    // Outil de pose : aperçu sous le curseur, `r` tourne, un clic pose et sélectionne.
    d.set_tool("place:sofa-3").unwrap();
    assert_eq!(d.status().tool, "place");
    d.pointer(Pointer::Move([400.0, 300.0])).unwrap();
    let plancraft_desktop::Tool::Place(t) = d.tool() else {
        panic!("outil de pose");
    };
    assert_eq!(t.preview().len(), 5);
    d.key("r").unwrap();
    d.pointer(Pointer::Click([400.0, 300.0])).unwrap();
    assert_eq!(d.status().tool, "select");
    let placed = objects(&mut d);
    assert_eq!(placed.len(), 1);
    let o = &placed[0]["properties"];
    assert_eq!(o["item_id"], "sofa-3");
    assert_eq!(o["rotation_deg"], 90.0);
    assert_eq!(d.selection().unwrap().object_ids.len(), 1);
    // Clavier : flèche, rotation, suppression ; puis annulation.
    let before = o["point"].clone();
    d.key("ArrowRight").unwrap();
    let after = objects(&mut d)[0]["properties"]["point"].clone();
    assert!(
        (after[0].as_f64().unwrap() - before[0].as_f64().unwrap() - plancraft_desktop::NUDGE_MM)
            .abs()
            < 1e-9
    );
    d.key("r").unwrap();
    assert_eq!(objects(&mut d)[0]["properties"]["rotation_deg"], 180.0);
    d.key("Delete").unwrap();
    assert!(objects(&mut d).is_empty());
    d.undo().unwrap();
    assert_eq!(objects(&mut d).len(), 1);
    // Échap quitte l'outil de pose sans rien poser.
    d.set_tool("place:armchair").unwrap();
    d.key("Escape").unwrap();
    assert_eq!(d.status().tool, "select");
    assert_eq!(objects(&mut d).len(), 1);
}

/// S14.3 : bascule simple / avancé dans l'interface, sans rechargement ni perte (REQ-01 à REQ-05,
/// REQ-07, REQ-09).
#[test]
fn s14_3_mode_simple_dans_l_interface() {
    let _g = gpu();
    let dir = Dir::new("modes");
    let mut d = app(&dir);
    d.new_project("Modes").unwrap();
    assert_eq!(d.status().mode, "advanced");
    assert!(d.status().tools.contains(&"section".to_owned()));

    // Un mur aligné à gauche, tracé en mode avancé.
    let doc = d.doc().unwrap().to_owned();
    let level = d.status().level_id.unwrap();
    let out = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]],
                    "alignment": "left" }),
        )
        .unwrap();
    let wall_id = out["wall_ids"][0].clone();
    d.execute(
        "selection.set",
        json!({ "doc": doc, "object_ids": [wall_id], "mode": "replace" }),
    )
    .unwrap();
    let form = d.inspector().unwrap().unwrap();
    assert!(form.fields.iter().any(|f| f.name == "alignment"));
    assert!(!form.advanced_hint);

    // REQ-01 / REQ-03 : bascule sans rechargement, outils avancés retirés.
    d.set_tool("wall").unwrap();
    d.set_mode("simple").unwrap();
    assert_eq!(d.doc(), Some(doc.as_str()));
    let st = d.status();
    assert_eq!(st.mode, "simple");
    assert_eq!(st.tools, vec!["select", "wall", "partition", "place"]);
    assert_eq!(st.tool, "wall", "outil visible gardé");
    assert!(d.strings().contains_key("mode-advanced"));

    // REQ-04 / REQ-09 : l'alignement est masqué, le repère signale sa valeur particulière.
    let form = d.inspector().unwrap().unwrap();
    assert!(!form.fields.iter().any(|f| f.name == "alignment"));
    assert!(form.fields.iter().any(|f| f.name == "thickness"));
    assert!(form.advanced_hint);
    // REQ-02 : rien n'a changé dans le projet.
    assert_eq!(walls(&mut d)[0]["alignment"], json!("left"));

    // REQ-05 : l'outil Mur envoie la valeur du profil pour le paramètre masqué.
    d.set_tool("select").unwrap();
    d.set_tool("wall").unwrap();
    d.pointer(Pointer::Click([200.0, 400.0])).unwrap();
    d.pointer(Pointer::Click([600.0, 400.0])).unwrap();
    d.key("Enter").unwrap();
    let w = walls(&mut d);
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w.iter().any(|w| w["alignment"] == json!("center")), "{w:?}");

    // Outil avancé refusé en mode simple, message traduit.
    let err = d.set_tool("dimension").unwrap_err();
    assert_eq!(err.code, "tool_hidden");
    assert!(err.message.contains("dimension"), "{}", err.message);

    // REQ-07 : préférence gardée pour une nouvelle session, hors du projet.
    let d2 = app(&dir);
    assert_eq!(d2.status().mode, "simple");

    // Retour en avancé : l'alignement revient, avec sa valeur.
    d.set_mode("advanced").unwrap();
    let form = d.inspector().unwrap().unwrap();
    let align = form.fields.iter().find(|f| f.name == "alignment").unwrap();
    assert_eq!(align.value, json!("left"));
    assert!(!form.advanced_hint);
    assert!(d.set_mode("expert").is_err());
}

/// S14.5 : « Enregistrer la sélection » puis pose du bloc depuis Mes blocs.
#[test]
fn s14_5_bloc_enregistre_et_pose() {
    let _g = gpu();
    let dir = Dir::new("blocs");
    let mut d = app(&dir);
    d.new_project("Blocs").unwrap();
    d.set_tool("place:sofa-3").unwrap();
    d.pointer(Pointer::Click([300.0, 300.0])).unwrap();
    assert_eq!(d.selection().unwrap().object_ids.len(), 1);
    let out = d.save_block("Canapé").unwrap();
    let block_id = out["block_id"].as_str().unwrap().to_owned();
    let blocks = d.blocks().unwrap();
    assert_eq!(blocks["blocks"][0]["name"], "Canapé");

    // Un autre projet, même bibliothèque : pose par l'outil, éléments sélectionnés.
    let mut d2 = app(&dir);
    d2.new_project("Autre").unwrap();
    d2.set_tool(&format!("block:{block_id}")).unwrap();
    assert_eq!(d2.status().tool, "place");
    d2.pointer(Pointer::Click([500.0, 300.0])).unwrap();
    assert_eq!(d2.status().tool, "select");
    assert_eq!(d2.selection().unwrap().object_ids.len(), 1);
    let last = d2
        .log_rows(0, 100)
        .into_iter()
        .map(|e| e.command)
        .collect::<Vec<_>>();
    assert!(last.contains(&"block.place".to_owned()), "{last:?}");
    assert_eq!(
        d2.set_tool("block:pas-un-id").unwrap_err().code,
        "block_not_found"
    );
}

/// S14.7 : thème choisi depuis le menu Affichage, sans fermer le projet, gardé hors du projet.
#[test]
fn s14_7_theme_sans_recharger() {
    let _g = gpu();
    let dir = Dir::new("theme");
    let mut d = app(&dir);
    d.new_project("Thème").unwrap();
    assert_eq!(d.status().theme, "system");
    d.set_theme("dark").unwrap();
    assert_eq!(d.status().theme, "dark");
    assert_eq!(d.status().project.as_deref(), Some("Thème"));
    assert!(!d.modified());
    assert_eq!(d.set_theme("blue").unwrap_err().code, "invalid_input");
    assert_eq!(d.status().theme, "dark");
    let s = d.strings();
    assert!(s.contains_key("theme-dark") && s.contains_key("menu-view-theme"));
    // Nouvelle session : thème conservé.
    assert_eq!(app(&dir).status().theme, "dark");
}

/// S14.9 : rail des métiers et palettes générés depuis le registre (REQ-03 à REQ-06).
#[test]
fn s14_9_rail_et_palette() {
    let _g = gpu();
    let dir = Dir::new("rail");
    let mut d = app(&dir);
    d.new_project("Rail").unwrap();

    // REQ-03 : un métier par pastille, dans l'ordre des jetons.
    let rail = d.status().palette;
    let ids: Vec<&str> = rail.iter().map(|t| t.id).collect();
    assert_eq!(
        ids,
        [
            "structure",
            "openings",
            "rooms",
            "electricity",
            "water",
            "hvac",
            "kitchen_bath",
            "roof",
            "dimensions",
            "layout",
            "site"
        ]
    );
    assert_eq!(rail[0].icon, "metier-structure");
    // REQ-04 : outils triés par rang.
    let elec: Vec<&str> = rail[3].tools.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        elec[..6],
        ["outlet", "switch", "light", "panel", "elec-link", "circuit"]
    );
    // S24.8/REQ-01 : puis un outil par type d'appareil.
    assert!(
        elec[6..].iter().all(|id| id.starts_with("elec-")),
        "{elec:?}"
    );
    assert!(rail[3].tools.windows(2).all(|w| w[0].rank <= w[1].rank));

    // REQ-05 : mode simple, outils avancés masqués, Mur et Cloison à la même place.
    let structure = |d: &Desktop| -> Vec<String> {
        d.status().palette[0]
            .tools
            .iter()
            .map(|t| t.id.clone())
            .collect()
    };
    let advanced = structure(&d);
    d.set_mode("simple").unwrap();
    let simple = structure(&d);
    assert_eq!(advanced[..2], simple[..2]);
    assert_eq!(simple[..2], ["wall", "partition"]);
    assert!(!simple.contains(&"lining".to_owned()));
    assert!(!d.status().palette.iter().any(|t| t.id == "layout"));
    assert_eq!(d.set_tool("lining").unwrap_err().code, "tool_hidden");

    // REQ-06 : Cloison devient l'outil actif et trace par partition.create.
    d.set_tool("partition").unwrap();
    assert_eq!(d.status().tool, "partition");
    d.pointer(Pointer::Click([200.0, 300.0])).unwrap();
    d.pointer(Pointer::Click([600.0, 300.0])).unwrap();
    d.key("Enter").unwrap();
    let w = walls(&mut d);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["category"], json!("partition"));
    assert_eq!(
        d.status().tool,
        "partition",
        "outil gardé pour la chaîne suivante"
    );

    // S24.1 : chaque outil déclaré est conduit par son geste ; un outil inconnu est refusé.
    d.set_mode("advanced").unwrap();
    d.set_tool("outlet").unwrap();
    assert_eq!(d.status().tool, "outlet");
}

/// S14.9/REQ-08 : les palettes de l'interface (jeu d'essai des tests d'interface) sont celles du
/// registre. `PLANCRAFT_UPDATE_FIXTURES=1` réécrit le fichier.
#[test]
fn s14_9_palette_de_l_interface_a_jour() {
    use plancraft_commands::mode::Mode;
    let reg = plancraft_render::command::registry();
    let ws = plancraft_commands::Workspace::new(Arc::new(SystemEnv::default()));
    let keymap = plancraft_commands::keymap::actions(&reg, &ws);
    let got = serde_json::to_string_pretty(&json!({
        "advanced": plancraft_desktop::palette::palette(&reg, &keymap, Mode::Advanced, "fr"),
        "simple": plancraft_desktop::palette::palette(&reg, &keymap, Mode::Simple, "fr"),
    }))
    .unwrap()
        + "\n";
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/ui/src/palette.generated.json"
    );
    if std::env::var_os("PLANCRAFT_UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &got).unwrap();
    }
    let want = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        got == want,
        "{path} périmé : relancer avec PLANCRAFT_UPDATE_FIXTURES=1"
    );
}

/// Longueur d'un mur (mm) d'après ses extrémités.
fn wall_length(w: &Value) -> f64 {
    let (a, b) = (&w["start"], &w["end"]);
    let d = |i: usize| a[i].as_f64().unwrap() - b[i].as_f64().unwrap();
    d(0).hypot(d(1))
}

#[test]
fn s14_10_barre_de_commande() {
    let _g = gpu();
    let dir = Dir::new("barre");
    let mut d = app(&dir);
    d.new_project("Barre").unwrap();

    // Sans outil : la barre existe (recherche), sans commande.
    let bar = d.status().command_bar.expect("barre");
    assert_eq!(bar.tool, "select");
    assert!(bar.command.is_none() && bar.fields.is_empty());

    // REQ-01, REQ-02, REQ-09 : Cloison, pastille, paramètres tirés du schéma, nom de commande.
    d.set_tool("partition").unwrap();
    let bar = d.status().command_bar.unwrap();
    assert_eq!(bar.tool, "partition");
    assert_eq!(bar.icon.as_deref(), Some("partition"));
    assert_eq!(bar.trade.as_deref(), Some("structure"));
    assert_eq!(bar.command.as_deref(), Some("partition.create"));
    let names: Vec<&str> = bar.fields.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"height"), "{names:?}");
    assert!(!names
        .iter()
        .any(|n| *n == "doc" || n.ends_with("_id") || *n == "points"));
    assert!(bar.lengths.contains(&"height".to_owned()));

    // Mode simple : les paramètres avancés (alignement) sont masqués.
    d.set_tool("wall").unwrap();
    let advanced = d.status().command_bar.unwrap();
    assert!(advanced.fields.iter().any(|f| f.name == "alignment"));
    d.set_mode("simple").unwrap();
    d.set_tool("wall").unwrap();
    let simple = d.status().command_bar.unwrap();
    assert!(!simple.fields.iter().any(|f| f.name == "alignment"));
    assert_eq!(simple.hidden, 1);
    d.set_mode("advanced").unwrap();
    d.set_tool("wall").unwrap();

    // REQ-03 : épaisseur passée à 10 cm, le mur suivant est tracé à 100 mm.
    d.set_tool_param("thickness", json!("10 cm")).unwrap();
    let bar = d.status().command_bar.unwrap();
    let thickness = bar.fields.iter().find(|f| f.name == "thickness").unwrap();
    assert_eq!(thickness.value, json!(100.0));
    assert!(
        bar.display["thickness"].starts_with("10"),
        "{:?}",
        bar.display
    );
    d.pointer(Pointer::Click([200.0, 300.0])).unwrap();
    d.pointer(Pointer::Click([600.0, 300.0])).unwrap();
    d.key("Enter").unwrap();
    let w = walls(&mut d);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["thickness"], json!(100.0));
    let doc = d.doc().unwrap().to_owned();
    let history = d.execute("history.list", json!({ "doc": doc })).unwrap();
    assert!(history.to_string().contains("wall.create"));

    // REQ-04 : « abc » refusé par le schéma, valeur précédente gardée, erreur traduite.
    let err = d.set_tool_param("thickness", json!("abc")).unwrap_err();
    assert_eq!(err.code, "invalid_input");
    assert!(!err.message.is_empty() && !err.message.contains("error-"));
    let bar = d.status().command_bar.unwrap();
    let thickness = bar.fields.iter().find(|f| f.name == "thickness").unwrap();
    assert_eq!(thickness.value, json!(100.0));

    // REQ-05 : tracé en cours, « 2,57 m » tapé, segment de 2570 mm.
    d.pointer(Pointer::Click([200.0, 400.0])).unwrap();
    d.pointer(Pointer::Move([600.0, 400.0])).unwrap();
    assert!(d.status().command_bar.unwrap().drawing);
    assert_eq!(
        d.type_length("abc").unwrap_err().code,
        "invalid_length",
        "saisie illisible refusée"
    );
    d.type_length("2,57 m").unwrap();
    d.key("Enter").unwrap();
    let w = walls(&mut d);
    assert_eq!(w.len(), 2);
    assert!((wall_length(&w[1]) - 2570.0).abs() < 1e-6, "{}", w[1]);

    // REQ-07 : `tool.set` venu d'ailleurs active l'outil et ses paramètres.
    d.set_tool("select").unwrap();
    d.execute(
        "tool.set",
        json!({ "tool": "wall", "params": { "thickness": 200.0 } }),
    )
    .unwrap();
    let _ = render(&mut d);
    d.sync_tool();
    assert_eq!(d.status().tool, "wall");
    let bar = d.status().command_bar.unwrap();
    assert_eq!(
        bar.fields
            .iter()
            .find(|f| f.name == "thickness")
            .unwrap()
            .value,
        json!(200.0)
    );
    assert!(
        bar.display["thickness"].starts_with("20"),
        "{:?}",
        bar.display
    );

    // REQ-08 : outil inconnu refusé, outil inchangé.
    let err = d
        .execute("tool.set", json!({ "tool": "inconnu" }))
        .unwrap_err();
    assert_eq!(err.code, "tool_not_found");
    d.sync_tool();
    assert_eq!(d.status().tool, "wall");

    // Échap revient à la sélection, partagée avec l'agent.
    d.key("Escape").unwrap();
    d.set_tool("select").unwrap();
    assert_eq!(
        d.execute("tool.get", json!({})).unwrap()["tool"],
        json!("select")
    );
}

/// Champ vide : valeur par défaut dans l'unité du projet, celle où le nombre tapé est lu ; ni nom ni
/// infobulle ne parlent de mm dans un projet en cm.
#[test]
fn barre_unite_des_champs_vides() {
    let _g = gpu();
    let cases = [
        ("mm", "millimeter", ["200 mm", "50 mm"], 20.0),
        ("cm", "centimeter", ["20,0 cm", "5,0 cm"], 200.0),
    ];
    for (unit, name, [thickness, snap], typed_mm) in cases {
        let dir = Dir::new(&format!("barre-unite-{unit}"));
        let mut d = app(&dir);
        d.create_project(json!({ "name": "Unités", "units": { "length": name } }))
            .unwrap();
        // La création se lit en français dans le journal, pas sous le nom de sa commande.
        assert_eq!(d.journal_rows(0, 1)[0].summary, "Projet créé");
        d.set_tool("wall").unwrap();
        let bar = d.status().command_bar.unwrap();
        assert_eq!(bar.placeholders["thickness"], thickness);
        assert!(bar.placeholders["height"].ends_with(unit), "{unit}");
        d.set_tool_param("thickness", json!("20")).unwrap();
        let bar = d.status().command_bar.unwrap();
        let field = bar.fields.iter().find(|f| f.name == "thickness").unwrap();
        assert_eq!(field.value, json!(typed_mm), "20 {unit}");
        assert!(!bar.placeholders.contains_key("thickness"));
        d.set_tool_param("thickness", Value::Null).unwrap();

        d.set_tool("partition").unwrap();
        let bar = d.status().command_bar.unwrap();
        assert_eq!(bar.placeholders["snap"], snap);
        assert!(bar.help.values().all(|h| !h.contains("en mm")), "{unit}");
        assert!(bar.help["snap"].contains(snap), "{}", bar.help["snap"]);

        // Une section et une taille sur le papier gardent leur unité.
        d.set_tool("circuit").unwrap();
        let bar = d.status().command_bar.unwrap();
        assert_eq!(bar.placeholders["section_mm2"], "mm²");
        d.set_tool_param("section_mm2", json!("2,5")).unwrap();
        let bar = d.status().command_bar.unwrap();
        let section = bar.fields.iter().find(|f| f.name == "section_mm2").unwrap();
        assert_eq!(section.value, json!(2.5));
    }
}

/// Une saisie refusée dit le réglage et ce qui est attendu, sans nom interne.
#[test]
fn barre_saisie_refusee_en_clair() {
    let _g = gpu();
    let cases = [
        (
            "fr",
            [
                "Épaisseur : une longueur, comme 20 cm.",
                "Épaisseur : plus de 0 cm.",
                "Section du fil (mm²) : un nombre, comme 10.",
                "Rangées de modules : un nombre entier, comme 3.",
                "Pente (%) : un nombre, comme 10.",
                "Hauteur de départ : une longueur, comme 20 cm.",
            ],
        ),
        (
            "en",
            [
                "Thickness: a length, such as 20 cm.",
                "Thickness: more than 0 cm.",
                "Wire size (mm²): a number, such as 10.",
                "Module rows: a whole number, such as 3.",
                "Slope (%): a number, such as 10.",
                "Start height: a length, such as 20 cm.",
            ],
        ),
    ];
    for (lang, want) in cases {
        let dir = Dir::new(&format!("barre-refus-{lang}"));
        let mut d = app_in(&dir, lang);
        d.create_project(json!({ "name": "Refus", "units": { "length": "centimeter" } }))
            .unwrap();
        let mut refuse = |tool: &str, field: &str, text: &str| {
            d.set_tool(tool).unwrap();
            let e = d.set_tool_param(field, json!(text)).unwrap_err();
            assert_eq!(e.code, "invalid_input");
            e.message
        };
        let got = [
            refuse("wall", "thickness", "abc"),
            refuse("wall", "thickness", "0"),
            refuse("circuit", "section_mm2", "gros"),
            refuse("panel", "rows", "1,5"),
            refuse("plumb-network", "slope_pct", "abc"),
            refuse("plumb-network", "start_z", "abc"),
        ];
        assert_eq!(got, want);
        // La hauteur de départ se lit dans l'unité du projet, comme les autres longueurs.
        d.set_tool_param("start_z", json!("25")).unwrap();
        let bar = d.command_bar().unwrap();
        let z = bar.fields.iter().find(|f| f.name == "start_z").unwrap();
        assert_eq!(z.value, json!(250.0));
        assert!(bar.lengths.contains(&z.name) && bar.display.contains_key(&z.name));
    }
}

/// Barre de commande de l'outil Cloison en français et en anglais, pour les tests de l'interface
/// (S14.10/REQ-01, REQ-09) : `apps/desktop/ui/src/commandbar.generated.json`.
#[test]
fn s14_10_barre_de_l_interface_a_jour() {
    let _g = gpu();
    let dir = Dir::new("barre-fixture");
    let mut out = serde_json::Map::new();
    for lang in ["fr", "en"] {
        let env = Arc::new(SystemEnv::with_data_dir(dir.0.join(lang)));
        let mut d = Desktop::with_adapter(env, lang, Adapter::Software);
        d.new_project("Barre").unwrap();
        d.set_tool("partition").unwrap();
        let bar = d.status().command_bar.unwrap();
        let strings: serde_json::Map<String, Value> = ui_strings(lang)
            .into_iter()
            .filter(|(k, _)| {
                k.starts_with("commandbar-")
                    || k.starts_with("tool-")
                    || k.starts_with("inspector-field-")
                    || k.starts_with("inspector-value-")
            })
            .map(|(k, v)| (k, Value::String(v)))
            .collect();
        out.insert(lang.into(), json!({ "bar": bar, "strings": strings }));
    }
    let got = serde_json::to_string_pretty(&out).unwrap() + "\n";
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/ui/src/commandbar.generated.json"
    );
    if std::env::var_os("PLANCRAFT_UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &got).unwrap();
    }
    let want = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        got == want,
        "{path} périmé : relancer avec PLANCRAFT_UPDATE_FIXTURES=1"
    );
}

/// Outils de bureau des stories livrées : plan de travail, crédence, découpe (S10.2) et toiture
/// (S15.4), exécutés depuis la palette avec le contexte tiré du schéma de leur commande.
#[test]
fn outils_cuisine_et_toiture() {
    let _g = gpu();
    let dir = Dir::new("outils-bureau");
    let mut d = app(&dir);
    d.new_project("Cuisine").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    // Pièce de 4 × 3 m tracée par commande.
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "closed": true,
                "points": [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]] }),
    )
    .unwrap();
    let mut cabinets = Vec::new();
    for x in [400.0, 1000.0] {
        let out = d
            .execute(
                "kitchen.cabinet.place",
                json!({ "doc": doc, "level_id": level, "kind": "base", "width_mm": 600.0,
                        "point": [x, 400.0] }),
            )
            .unwrap();
        cabinets.push(out["cabinet_id"].clone());
    }
    let palette = d.status().palette;
    let kitchen = palette.iter().find(|t| t.id == "kitchen_bath").unwrap();
    for id in ["worktop", "cutout", "backsplash"] {
        let t = kitchen.tools.iter().find(|t| t.id == id).unwrap();
        assert!(t.available, "{id}");
    }

    // Plan de travail : sans meuble sélectionné, message clair ; puis sur la sélection.
    d.set_tool("worktop").unwrap();
    let bar = d.status().command_bar.unwrap();
    assert_eq!(bar.command.as_deref(), Some("kitchen.worktop.create"));
    assert_eq!(bar.apply, Some(true));
    assert!(bar.fields.iter().any(|f| f.name == "thickness_mm"));
    let err = d.apply_tool().unwrap_err();
    assert_eq!(err.code, "selection_required");
    assert!(err.message.contains("Meuble de cuisine"), "{}", err.message);
    d.execute(
        "selection.set",
        json!({ "doc": doc, "object_ids": cabinets, "mode": "replace" }),
    )
    .unwrap();
    d.set_tool_param("thickness_mm", json!("4 cm")).unwrap();
    d.key("Enter").unwrap();
    assert_eq!(d.status().tool, "select");
    let sel = d.selection().unwrap().selection;
    assert_eq!(sel.len(), 1);
    assert_eq!(sel[0].category, "worktop");
    let worktop = sel[0].id;
    let list = d.execute("kitchen.list", json!({ "doc": doc })).unwrap();
    assert!(
        list.to_string().contains("40.0"),
        "épaisseur 40 mm : {list}"
    );

    // Crédence : sur le plan de travail sélectionné.
    d.set_tool("backsplash").unwrap();
    d.apply_tool().unwrap();

    // Découpe : un clic sur le plan de travail pose un évier de la taille de la barre.
    d.set_tool("cutout").unwrap();
    let bar = d.status().command_bar.unwrap();
    assert_eq!(bar.apply, None);
    assert_eq!(bar.hint.as_deref(), Some("gesture-hint-point"));
    let _ = render(&mut d);
    // Centre du plan de travail, lu dans son contour.
    let list = d.execute("kitchen.list", json!({ "doc": doc })).unwrap();
    let poly = list["worktops"][0]["polygons"][0]
        .as_array()
        .unwrap()
        .clone();
    let n = poly.len() as f64;
    let c = |i: usize| poly.iter().map(|p| p[i].as_f64().unwrap()).sum::<f64>() / n;
    let px = d.to_screen([c(0), c(1)]).unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
    assert_eq!(
        d.status().tool,
        "cutout",
        "outil gardé pour la découpe suivante"
    );
    let list = d.execute("kitchen.list", json!({ "doc": doc })).unwrap();
    let text = list.to_string();
    assert!(text.contains(&worktop.to_string()));
    assert!(text.contains("\"sink\""), "découpe d'évier : {text}");

    // Toiture : sur le niveau actif, deux pans par défaut, pente choisie dans la barre.
    d.set_tool("roof").unwrap();
    d.set_tool_param("pitch_deg", json!("35")).unwrap();
    d.apply_tool().unwrap();
    let roofs = d.execute("roof.list", json!({ "doc": doc })).unwrap();
    let text = roofs.to_string();
    assert!(text.contains("gable") && text.contains("35"), "{text}");
    assert_eq!(d.selection().unwrap().selection[0].category, "roof");
}

/// S13.3/REQ-05 : sélecteur de variante et comparaison de 2 à 4 variantes côte à côte.
#[test]
fn s13_3_variantes_dans_l_interface() {
    let _g = gpu();
    let dir = Dir::new("variantes");
    let mut d = app(&dir);
    d.new_project("Variantes").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let main = d.variants().unwrap()["variants"][0]["variant_id"].clone();
    assert_eq!(
        d.variants().unwrap()["variants"].as_array().unwrap().len(),
        1
    );
    let mut ids = vec![main.as_str().unwrap().to_owned()];
    for name in ["Option A", "Option B"] {
        let out = d
            .execute("variant.create", json!({ "doc": doc, "name": name }))
            .unwrap();
        ids.push(out["variant_id"].as_str().unwrap().to_owned());
    }

    // Bascule depuis l'interface : la variante devient la courante, l'annulation revient.
    d.switch_variant(&ids[1]).unwrap();
    let list = d.variants().unwrap();
    let active: Vec<&str> = list["variants"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["active"] == json!(true))
        .map(|v| v["variant_id"].as_str().unwrap())
        .collect();
    assert_eq!(active, [ids[1].as_str()]);
    d.undo().unwrap();
    assert_eq!(d.variants().unwrap()["variants"][0]["active"], json!(true));

    // Côte à côte : 3 variantes, indicateurs pour chacune.
    let out = d.compare_variants(&ids, 320, 240).unwrap();
    let figures = out["variants"].as_array().unwrap();
    assert_eq!(figures.len(), 3);
    for (f, id) in figures.iter().zip(&ids) {
        assert_eq!(f["variant_id"], json!(id));
        assert!(f["floor_mm2"].is_number());
        assert!(f["rooms"].is_number());
    }
    // 1 ou 5 variantes : refusé.
    assert_eq!(
        d.compare_variants(&ids[..1], 320, 240).unwrap_err().code,
        "invalid_input"
    );
    let five = vec![ids[0].clone(); 5];
    assert_eq!(
        d.compare_variants(&five, 320, 240).unwrap_err().code,
        "invalid_input"
    );
    assert!(d.strings().contains_key("variant-compare-title"));
}

/// S14.6 : « Remplacer partout » depuis la sélection, puis annulation en une fois.
#[test]
fn s14_6_remplacer_partout_depuis_la_selection() {
    let _g = gpu();
    let dir = Dir::new("remplacer");
    let mut d = app(&dir);
    draw_wall(&mut d);
    let doc = d.doc().unwrap().to_owned();
    let wall = walls(&mut d)[0]["wall_id"].as_str().unwrap().to_owned();
    let mut doors = Vec::new();
    for offset in [400.0, 1600.0, 2800.0] {
        let out = d
            .execute(
                "door.place",
                json!({"doc": doc, "wall_id": wall, "offset": offset, "width": 830,
                       "height": 2040, "kind": "swing", "hinge_side": "end", "opens_to": "left"}),
            )
            .expect("door.place");
        doors.push(out["opening_id"].as_str().unwrap().to_owned());
    }
    d.execute(
        "door.place",
        json!({"doc": doc, "wall_id": wall, "offset": 3500.0, "width": 730,
              "height": 2040, "kind": "swing", "hinge_side": "end", "opens_to": "left"}),
    )
    .ok();
    d.execute(
        "selection.set",
        json!({"doc": doc, "object_ids": [doors[0]]}),
    )
    .unwrap();

    let opts = d.replace_options().unwrap().expect("options");
    assert_eq!(opts.category, "door");
    assert_eq!(opts.count, 3);
    assert_eq!(opts.source.model_id, "opening:swing:830x2040");
    assert_eq!(opts.source.name, "Battante 830 × 2040");

    let out = d.replace_all("opening:swing:930x2040", "project").unwrap();
    assert_eq!(out["replaced"], 3);
    let widths = |d: &mut Desktop| {
        let out = d.execute("opening.list", json!({ "doc": doc })).unwrap();
        out["openings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| doors.iter().any(|id| o["opening_id"] == *id))
            .map(|o| o["width"].as_f64().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(widths(&mut d), vec![930.0; 3]);
    d.undo().unwrap();
    assert_eq!(widths(&mut d), vec![830.0; 3]);

    // Sans sélection : rien à proposer, et une erreur traduite.
    d.execute("selection.set", json!({"doc": doc, "object_ids": []}))
        .unwrap();
    assert!(d.replace_options().unwrap().is_none());
    let e = d
        .replace_all("opening:swing:930x2040", "project")
        .unwrap_err();
    assert_eq!(e.message, "Sélectionner un objet ou une ouverture.");
}

/// S14.21 : vignette en volume demandée par le panneau Bibliothèque.
#[test]
fn s14_21_vignette_du_panneau() {
    let dir = Dir::new("vignettes");
    let mut d = app(&dir);
    let out = d.thumbnail("washbasin", 64).unwrap();
    assert_eq!(out["source"], "drawn");
    assert!(out["png_base64"]
        .as_str()
        .unwrap()
        .starts_with("iVBORw0KGgo"));
    assert_eq!(
        d.thumbnail("inconnu", 64).unwrap_err().code,
        "item_not_found"
    );
}

#[test]
fn s14_12_legende_des_phases() {
    let _g = gpu();
    let dir = Dir::new("phases");
    let mut d = app(&dir);
    d.new_project("Phases").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let p = d.status().phases.expect("légende");
    assert!(!p.shown, "projet vide : légende repliée");
    let ids = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0]] }),
        )
        .unwrap()["wall_ids"]
        .clone();
    // Tout existant : légende repliée (REQ-01).
    d.execute(
        "phase.set",
        json!({ "doc": doc, "object_ids": ids, "created": "existing" }),
    )
    .unwrap();
    let p = d.status().phases.unwrap();
    assert!(!p.shown);
    assert_eq!(p.states[0].count, 2);
    // Une cloison démolie : légende dépliée, jaune contourné à l'encre.
    d.execute(
        "phase.demolish",
        json!({ "doc": doc, "object_ids": [ids[1]] }),
    )
    .unwrap();
    let p = d.status().phases.unwrap();
    assert!(p.shown);
    let demolished = p.states.iter().find(|s| s.state == "demolished").unwrap();
    assert_eq!(
        (
            demolished.count,
            demolished.line.as_str(),
            demolished.ink_outline
        ),
        (1, "dashed", true)
    );
    // REQ-03 : couleur réglée dans le projet.
    d.execute(
        "phase.style",
        json!({ "doc": doc, "state": "new", "color": "#0000AA" }),
    )
    .unwrap();
    let p = d.status().phases.unwrap();
    assert_eq!(p.states[2].color, "#0000AA");
    // REQ-04 : bascule de la vue par phase.view.
    d.set_view_phase(Some("demolition")).unwrap();
    assert_eq!(d.status().phases.unwrap().view_phase, Some("demolition"));
    render(&mut d);
    d.set_view_phase(None).unwrap();
    assert_eq!(d.status().phases.unwrap().view_phase, None);
    // REQ-05 : outil de création actif → état de l'objet créé.
    assert_eq!(d.status().tool_state, None);
    d.set_tool("wall").unwrap();
    assert_eq!(d.status().tool_state, Some("new"));
    d.set_tool("select").unwrap();
    // REQ-06 : état de l'objet sélectionné dans l'inspecteur.
    d.execute(
        "selection.set",
        json!({ "doc": doc, "object_ids": [ids[1]] }),
    )
    .unwrap();
    assert_eq!(d.inspector().unwrap().unwrap().phase, Some("demolished"));
    assert!(d.strings().contains_key("legend-phase-demolished"));
}

#[test]
fn s14_11_journal_survol_et_retour_cible() {
    let _g = gpu();
    let dir = Dir::new("journal");
    let mut d = app(&dir);
    d.new_project("Journal").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let mut ids = Vec::new();
    for i in 0..3 {
        let y = 3000.0 * f64::from(i);
        let out = d
            .execute(
                "wall.create",
                json!({ "doc": doc, "level_id": level, "points": [[0.0, y], [4000.0, y]] }),
            )
            .unwrap();
        ids.push(out["wall_ids"][0].as_str().unwrap().to_owned());
    }
    // REQ-01 : la plus récente en tête, commande, résumé traduit, origine.
    let rows = d.journal_rows(0, 100);
    assert_eq!(rows.len(), 3);
    assert_eq!(d.status().history_len, 3);
    assert!(rows
        .iter()
        .all(|r| r.command == "wall.create" && r.origin == "user"));
    assert_eq!(rows[0].summary, "Mur créé");
    // REQ-06 : survol de la deuxième opération → son mur est surligné.
    let hovered = d.hover_op(Some(&rows[1].op_id));
    assert!(hovered.iter().any(|h| h.to_string() == ids[1]));
    assert!(!hovered.iter().any(|h| h.to_string() == ids[0]));
    render(&mut d);
    assert!(d.hover_op(None).is_empty());
    // REQ-04 : revenir à la première opération : il reste un mur.
    let first = rows[2].op_id.clone();
    let out = d.undo_to(&first).unwrap();
    assert_eq!(out["undone"].as_array().unwrap().len(), 2);
    assert_eq!(walls(&mut d).len(), 1);
    let rows = d.journal_rows(0, 100);
    assert_eq!(
        rows.iter().map(|r| r.undone).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert_eq!(d.status().history_applied, 1);
    // REQ-05 : opération inconnue, rien n'est annulé.
    assert_eq!(d.undo_to("inconnu").unwrap_err().code, "op_not_found");
    assert_eq!(walls(&mut d).len(), 1);
    assert!(d.strings().contains_key("journal-back-here"));
}

/// Attend que `done` soit vrai, dix secondes au plus.
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let start = std::time::Instant::now();
    while !done() {
        assert!(start.elapsed().as_secs() < 10, "{what}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Récupérations présentes dans le stockage de l'application.
fn recovery_files(dir: &Dir) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir.0.join("donnees/projects"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("recovery.plancraft"))
        .filter(|p| p.exists())
        .collect()
}

fn add_wall(d: &mut Desktop) {
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]], "thickness": 200 }),
    )
    .unwrap();
}

/// S01.7/REQ-01, REQ-04 : l'application sauvegarde d'elle-même, sans assistant ni appel de
/// commande. Le même essai se relance dans un autre processus, tué net après la première
/// récupération, puis reprend le travail.
#[test]
fn s01_7_sauvegarde_automatique_puis_processus_tue() {
    const CHILD: &str = "PLANCRAFT_ESSAI_TUE";
    if let Some(root) = std::env::var_os(CHILD) {
        let env = Arc::new(SystemEnv::with_data_dir(
            std::path::Path::new(&root).join("donnees"),
        ));
        let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
        d.begin_session();
        d.execute("autosave.configure", json!({ "interval_s": 1 }))
            .unwrap();
        d.new_project("Maison").unwrap();
        add_wall(&mut d);
        // Tué par le parent ; sort de lui-même si le parent a disparu.
        std::thread::sleep(std::time::Duration::from_secs(20));
        return;
    }
    let dir = Dir::new("tue");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "s01_7_sauvegarde_automatique_puis_processus_tue"])
        .env(CHILD, &dir.0)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while recovery_files(&dir).is_empty() && start.elapsed().as_secs() < 15 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // Encore ouvert là-bas : rien n'est proposé ici.
    let mut alive = app(&dir);
    let held = &alive.execute("recovery.list", json!({})).unwrap()["items"][0];
    assert_eq!(held["in_use"], true);
    assert!(alive.recoveries().unwrap().is_empty());
    drop(alive);
    child.kill().unwrap();
    child.wait().unwrap();
    let mut d = app(&dir);
    assert!(d.begin_session(), "arrêt non propre détecté");
    let items = d.recoveries().unwrap();
    assert_eq!(items.len(), 1, "aucune récupération écrite");
    d.restore_recovery(&items[0]).unwrap();
    assert!(d.modified());
    assert_eq!(walls(&mut d).len(), 1);
}

/// S01.7/REQ-09 et reste du réglage : rien si la sauvegarde est coupée ni avant l'intervalle, et
/// le réglage changé en cours de session compte aussitôt.
#[test]
fn s01_7_minuterie_suit_le_reglage() {
    let dir = Dir::new("minuterie");
    let mut d = app(&dir);
    d.begin_session();
    d.new_project("Maison").unwrap();
    add_wall(&mut d);
    // Intervalle de deux minutes par défaut, puis sauvegarde coupée.
    std::thread::sleep(std::time::Duration::from_millis(2300));
    assert!(recovery_files(&dir).is_empty());
    d.execute(
        "autosave.configure",
        json!({ "interval_s": 1, "enabled": false }),
    )
    .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2300));
    assert!(recovery_files(&dir).is_empty());
    d.execute("autosave.configure", json!({ "enabled": true }))
        .unwrap();
    wait_for("récupération écrite", || {
        !recovery_files(&dir).is_empty()
    });
    // La fermeture arrête la minuterie.
    d.end_session();
    let file = recovery_files(&dir).remove(0);
    let before = std::fs::read(&file).unwrap();
    add_wall(&mut d);
    std::thread::sleep(std::time::Duration::from_millis(2300));
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

/// Pas d'écriture pendant une opération : l'espace de travail pris, la minuterie passe son tour.
#[test]
fn s01_7_attend_la_fin_de_l_operation() {
    let dir = Dir::new("occupe");
    let mut d = app(&dir);
    d.begin_session();
    d.execute("autosave.configure", json!({ "interval_s": 1 }))
        .unwrap();
    d.new_project("Maison").unwrap();
    add_wall(&mut d);
    let ws = d.shared_workspace();
    let busy = ws.lock().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2500));
    assert!(recovery_files(&dir).is_empty());
    drop(busy);
    wait_for("récupération écrite", || {
        !recovery_files(&dir).is_empty()
    });
}

/// Restaurer un projet, puis un autre : le travail du premier reste proposé. Restaurer un projet
/// déjà affiché et modifié garde les deux travaux.
#[test]
fn s01_7_restaurer_deux_projets_de_suite() {
    let dir = Dir::new("deux");
    for name in ["Maison", "Garage"] {
        let mut d = app(&dir);
        d.begin_session();
        d.execute("autosave.configure", json!({ "interval_s": 1 }))
            .unwrap();
        d.new_project(name).unwrap();
        let n = recovery_files(&dir).len();
        add_wall(&mut d);
        wait_for("récupération écrite", || recovery_files(&dir).len() > n);
        // Arrêt sans fermer le projet.
        d.end_session();
    }
    let mut d = app(&dir);
    let items = d.recoveries().unwrap();
    assert_eq!(items.len(), 2);
    for i in &items {
        d.restore_recovery(i).unwrap();
        assert_eq!(recovery_files(&dir).len(), 2);
    }
    add_wall(&mut d);
    d.restore_recovery(&items[1]).unwrap();
    assert_eq!(recovery_files(&dir).len(), 2);
    // Le mur ajouté avant de reprendre le même projet une seconde fois n'est pas perdu : fermer
    // celui-ci laisse la récupération de l'autre.
    d.close().unwrap();
    drop(d);
    let mut d = app(&dir);
    let left = d.recoveries().unwrap();
    assert_eq!(left.len(), 2);
    let same = left
        .iter()
        .find(|i| i["project_id"] == items[1]["project_id"]);
    d.restore_recovery(same.unwrap()).unwrap();
    assert_eq!(walls(&mut d).len(), 2);
    // Fermé normalement, comme en quittant : ce projet n'est plus proposé, l'autre si.
    d.close().unwrap();
    drop(d);
    let left = app(&dir).recoveries().unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["project_id"], items[0]["project_id"]);
}

/// Fiche de la récupération illisible : le travail s'ouvre quand même, la barre d'état dit que son
/// fichier est inconnu, jusqu'à l'enregistrement.
#[test]
fn s25_10_reprise_sans_fichier_connu() {
    let dir = Dir::new("fiche");
    let mut d = app(&dir);
    d.begin_session();
    d.execute("autosave.configure", json!({ "interval_s": 1 }))
        .unwrap();
    d.new_project("Maison").unwrap();
    add_wall(&mut d);
    wait_for("récupération écrite", || {
        !recovery_files(&dir).is_empty()
    });
    d.end_session();
    drop(d);
    let mut d = app(&dir);
    let items = d.recoveries().unwrap();
    let id = items[0]["project_id"].as_str().unwrap().to_owned();
    // Un dossier à la place de la fiche : présente, et illisible.
    let sheet = dir.0.join("donnees").join(format!("recoveries/{id}.json"));
    std::fs::remove_file(&sheet).unwrap();
    std::fs::create_dir(&sheet).unwrap();
    d.restore_recovery(&items[0]).unwrap();
    assert_eq!(walls(&mut d).len(), 1);
    let text = d.status().autosave_warning.expect("avertissement");
    assert!(text.contains("Enregistrer"), "{text}");
    let path = dir.0.join("reprise.plancraft");
    d.save(path.to_str()).unwrap();
    assert_eq!(d.status().autosave_warning, None);
    // Récupération choisie à la main par « Ouvrir » : même avertissement.
    let stored = dir.0.join("donnees/projects/essai/recovery.plancraft");
    std::fs::create_dir_all(stored.parent().unwrap()).unwrap();
    std::fs::copy(&path, &stored).unwrap();
    d.open_any(stored.to_str().unwrap()).unwrap();
    let text = d.status().autosave_warning.expect("avertissement");
    assert!(text.contains("Enregistrer"), "{text}");
}

/// S01.7/REQ-10 : stockage refusé, la barre d'état le dit, le travail continue, puis
/// l'avertissement part dès que l'écriture passe.
#[test]
fn s01_7_echec_affiche_puis_efface() {
    let dir = Dir::new("echec");
    let mut d = app(&dir);
    d.begin_session();
    d.execute("autosave.configure", json!({ "interval_s": 1 }))
        .unwrap();
    d.new_project("Maison").unwrap();
    // Un fichier à la place du dossier des projets : aucune récupération possible.
    let projects = dir.0.join("donnees/projects");
    let _ = std::fs::remove_dir_all(&projects);
    std::fs::write(&projects, b"").unwrap();
    add_wall(&mut d);
    wait_for("avertissement", || d.status().autosave_warning.is_some());
    let text = d.status().autosave_warning.unwrap();
    assert!(text.starts_with("La sauvegarde de récupération"), "{text}");
    add_wall(&mut d);
    // Une opération qui dure ne fait pas croire que l'écriture a réussi.
    {
        let ws = d.shared_workspace();
        let _busy = ws.lock().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2500));
    }
    assert!(d.status().autosave_warning.is_some());
    // Coupée par l'utilisateur, elle n'a plus rien à signaler.
    for enabled in [false, true] {
        d.execute("autosave.configure", json!({ "enabled": enabled }))
            .unwrap();
        assert_eq!(d.status().autosave_warning.is_some(), enabled);
        // Et la minuterie, qui passe chaque seconde, ne change pas la réponse.
        std::thread::sleep(std::time::Duration::from_millis(2500));
        assert_eq!(d.status().autosave_warning.is_some(), enabled);
    }
    std::fs::remove_file(&projects).unwrap();
    wait_for("avertissement parti", || {
        d.status().autosave_warning.is_none()
    });
    assert_eq!(recovery_files(&dir).len(), 1);
}

/// S25.10 : après un arrêt brutal, la reprise propose la récupération (REQ-01 à REQ-05).
#[test]
fn s25_10_reprise_apres_arret_brutal() {
    let dir = Dir::new("reprise");
    let path = dir.0.join("maison.plancraft");
    let p = path.to_str().unwrap();
    {
        let mut d = app(&dir);
        assert!(!d.begin_session());
        d.execute("autosave.configure", json!({ "interval_s": 1 }))
            .unwrap();
        d.new_project("Maison").unwrap();
        d.save(Some(p)).unwrap();
        let doc = d.doc().unwrap().to_owned();
        let level = d.levels().unwrap()["active"].clone();
        d.execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]], "thickness": 200 }),
        )
        .unwrap();
        // Écrite par la minuterie de l'application, sans appel de commande.
        wait_for("récupération écrite", || {
            !recovery_files(&dir).is_empty()
        });
        // Arrêt brutal : ni end_session ni fermeture.
    }
    let saved = std::fs::read(&path).unwrap();
    let mut d = app(&dir);
    assert!(d.begin_session(), "arrêt non propre détecté");
    let items = d.recoveries().unwrap();
    assert_eq!(items.len(), 1);
    // Comparer : un mur seulement dans la récupération, rien d'ouvert ni de retiré.
    let cmp = d
        .compare_recovery(&items[0])
        .unwrap()
        .expect("fichier d'origine");
    assert_eq!(
        cmp["unmatched"]["ours"].as_array().unwrap().len(),
        1,
        "{cmp}"
    );
    assert!(d.doc().is_none());
    assert_eq!(d.recoveries().unwrap().len(), 1);
    // Restaurer : projet modifié, lié au fichier, fichier inchangé.
    d.restore_recovery(&items[0]).unwrap();
    assert!(d.modified());
    assert_eq!(d.path().as_deref(), Some(p));
    assert_eq!(walls(&mut d).len(), 1);
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    d.end_session();
    assert!(!dir.0.join("donnees/session.lock").exists());
}

/// Comparer ne prend pas la récupération, même sur un stockage sans réservation : « Restaurer » et
/// « Abandonner » la trouvent encore ensuite.
#[test]
fn comparer_laisse_la_recuperation_a_sa_place() {
    for restore in [true, false] {
        let dir = Dir::new(&format!("comparer-{restore}"));
        std::fs::create_dir_all(dir.0.join("donnees")).unwrap();
        std::fs::write(dir.0.join("donnees/locks"), "").unwrap();
        let path = dir.0.join("maison.plancraft");
        {
            let mut d = app(&dir);
            d.begin_session();
            d.execute("autosave.configure", json!({ "interval_s": 1 }))
                .unwrap();
            d.new_project("Maison").unwrap();
            d.save(Some(path.to_str().unwrap())).unwrap();
            let doc = d.doc().unwrap().to_owned();
            d.execute("level.create", json!({"doc": doc, "name": "Étage", "kind": "storey", "storey_height": 2500, "floor_thickness": 200}))
                .unwrap();
            // Sans réservation, elle porte un numéro à elle.
            wait_for("récupération écrite", || {
                !d.recoveries().unwrap().is_empty()
            });
        }
        let mut d = app(&dir);
        let items = d.recoveries().unwrap();
        assert!(d.compare_recovery(&items[0]).unwrap().is_some());
        assert_eq!(d.recoveries().unwrap(), items);
        if restore {
            d.restore_recovery(&items[0]).unwrap();
        } else {
            d.discard_recovery(&items[0]).unwrap();
        }
    }
}

/// S25.9 : double-clic et dépôt passent par `file.open_any` (REQ-02, REQ-04, REQ-07, REQ-08).
#[test]
fn s25_9_open_any_opens_once_and_imports_into_the_shown_project() {
    let dir = Dir::new("open-any");
    let path = dir.0.join("maison.plancraft");
    let mut d = app(&dir);
    d.new_project("Maison").unwrap();
    d.save(Some(path.to_str().unwrap())).unwrap();
    d.close().unwrap();
    let p = path.to_str().unwrap();
    assert_eq!(d.detect(p).unwrap(), "plancraft");
    let first = d.open_any(p).unwrap();
    assert_eq!(first["action"], "opened");
    let doc = d.doc().unwrap().to_owned();
    // REQ-04 : le même fichier transmis deux fois reste un seul document.
    let again = d.open_any(p).unwrap();
    assert_eq!(again["already_open"], true);
    assert_eq!(d.doc(), Some(doc.as_str()));
    // REQ-07, REQ-08 : deux fichiers déposés, deux résultats, importés dans le projet affiché.
    let corpus = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus");
    let dropped = [
        corpus.join("dxf/ezdxf-small-r14.dxf"),
        corpus.join("pdf_underlay/imagemagick-plan.png"),
    ];
    let results: Vec<Value> = dropped
        .iter()
        .map(|f| d.open_any(f.to_str().unwrap()).unwrap())
        .collect();
    assert_eq!(results[0]["command"], "import.dxf");
    assert_eq!(results[1]["command"], "underlay.import");
    assert!(results.iter().all(|r| r["doc"] == doc.as_str()));
    assert_eq!(d.doc(), Some(doc.as_str()));
    // #606 : l'image est à une échelle provisoire, l'outil qui la règle s'ouvre.
    assert_eq!(d.status().tool, "underlay-scale");
    // REQ-09 : format inconnu, message traduit qui nomme le fichier.
    let junk = dir.0.join("bruit.bin");
    std::fs::write(&junk, [0u8, 159, 3, 250, 7, 1, 0, 200]).unwrap();
    let e = d.open_any(junk.to_str().unwrap()).unwrap_err();
    assert_eq!(e.code, "format_unknown");
    assert!(e.message.contains("bruit.bin"), "{}", e.message);
}

/// #607 : un objet 3D déposé attend sa licence dans une fiche ; importé, il suit le pointeur.
#[test]
fn t607_un_objet_3d_depose_demande_sa_licence() {
    let dir = Dir::new("objet-3d");
    let mut d = app(&dir);
    d.new_project("Maison").unwrap();
    let mut files = Vec::new();
    for name in ["Tabouret haut.obj", "Banc.obj"] {
        let path = dir.0.join(name);
        std::fs::write(
            &path,
            "v 0 0 0\nv 0.4 0 0\nv 0 0.8 0\nv 0 0 0.4\nf 1 2 3\nf 1 2 4\n",
        )
        .unwrap();
        files.push(path.to_str().unwrap().to_owned());
    }
    for f in &files {
        assert_eq!(d.open_any(f).unwrap()["action"], "license");
    }
    let form = d.proposal_state().model.unwrap();
    assert_eq!((form.name.as_str(), form.waiting), ("Tabouret haut", 1));
    assert!(d.band_height() > 0.0);
    assert!(
        form.categories.iter().all(|c| !c.name.contains('-')),
        "{:?}",
        form.categories
    );
    // Sans auteur : refusé en clair, la fiche reste.
    let answers = |author: &str, spdx: &str| {
        json!({ "name": "Tabouret", "category": form.categories[0].id,
                "license": { "spdx": spdx, "author": author, "source_url": "" } })
    };
    let e = d.import_model(answers("", "CC0-1.0")).unwrap_err();
    assert_eq!(e.code, "license_required");
    assert_eq!(d.model_form().unwrap().name, "Tabouret haut");
    for spdx in form.licenses {
        assert!(plancraft_commands::material::license_allowed(spdx));
    }
    let out = d.import_model(answers("Une artiste", "CC-BY-4.0")).unwrap();
    assert_eq!(out["command"], "import.model");
    assert_eq!(d.status().tool, "place");
    // La suivante, abandonnée.
    assert_eq!(d.model_form().unwrap().name, "Banc");
    d.import_model(Value::Null).unwrap();
    assert!(d.model_form().is_none());
    assert_eq!(d.band_height(), 0.0);
}

/// #607 : objet déposé depuis l'accueil : la fiche d'abord, puis un projet créé pour lui.
#[test]
fn t607_objet_depose_sans_projet() {
    let _g = gpu();
    let dir = Dir::new("modele-accueil");
    let path = dir.0.join("tabouret.obj");
    std::fs::write(
        &path,
        "v 0 0 0\nv 0.4 0 0\nv 0 0.8 0\nv 0 0 0.4\nf 1 2 3\nf 1 2 4\n",
    )
    .unwrap();
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    assert!(d.doc().is_none());
    let out = d.open_any(path.to_str().unwrap()).unwrap();
    assert_eq!(out["action"], "license");
    let form = d.model_form().unwrap();
    assert!(d.doc().is_none() && d.band_height() > 0.0);
    d.import_model(
        json!({ "name": "Tabouret", "category": form.categories[0].id,
        "license": { "spdx": "CC0-1.0", "author": "Une artiste", "source_url": "" } }),
    )
    .unwrap();
    assert!(d.doc().is_some() && d.model_form().is_none());
    assert_eq!(d.status().tool, "place");
}

/// S25.9/REQ-01 : l'installateur associe `.plancraft` à l'application, avec une icône.
#[test]
fn s25_9_installer_declares_the_file_association() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
    let conf: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("tauri.conf.json")).unwrap())
            .unwrap();
    let assoc = conf["bundle"]["fileAssociations"].as_array().unwrap();
    assert!(assoc.iter().any(|a| a["ext"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e == "plancraft")
        && a["mimeType"] == "application/x-plancraft"));
    let icons = conf["bundle"]["icon"].as_array().unwrap();
    for ext in ["png", "ico", "icns"] {
        let icon = icons
            .iter()
            .filter_map(Value::as_str)
            .find(|i| i.ends_with(ext))
            .unwrap_or_else(|| panic!("icône .{ext} absente : {icons:?}"));
        assert!(root.join(icon).is_file(), "{icon}");
    }
}

/// S22.2 : langue du système à la première ouverture, changée à chaud, gardée hors projet.
#[test]
fn s22_2_langue_changee_a_chaud() {
    let _g = gpu();
    let dir = Dir::new("langue");
    let env = || Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    // REQ-01 : système en en-GB, aucune langue choisie : anglais.
    let mut d = Desktop::with_adapter(env(), "en-GB", Adapter::Software);
    assert_eq!(d.lang(), "en");
    assert_eq!(d.strings()["menu-file"], "File");
    // Système dans une langue non livrée : français.
    assert_eq!(
        Desktop::with_adapter(env(), "de-DE", Adapter::Software).lang(),
        "fr"
    );
    d.new_project("Langue").unwrap();
    // REQ-02 : changement sans redémarrer, textes de l'interface et messages dans la langue.
    d.set_language("fr").unwrap();
    assert_eq!(d.lang(), "fr");
    assert_eq!(d.strings()["menu-file"], "Fichier");
    assert_eq!(d.strings()["prefs-language-title"], "Langue");
    assert_eq!(d.strings()["prefs-language-name-en"], "English");
    assert!(!d.modified(), "la langue ne touche pas le projet");
    assert_eq!(d.status().project.as_deref(), Some("Langue"));
    // REQ-05 : langue non livrée refusée, langue inchangée, message dans la langue active.
    let e = d.set_language("xx").unwrap_err();
    assert_eq!(e.code, "unknown_language");
    assert!(
        e.message.contains("xx") && e.message.contains("livrée"),
        "{}",
        e.message
    );
    assert_eq!(d.lang(), "fr");
    d.set_language("en").unwrap();
    assert!(d
        .set_language("xx")
        .unwrap_err()
        .message
        .contains("available"));
    // REQ-03 : redémarrage, même système en en-GB mais choix gardé.
    d.set_language("fr").unwrap();
    let d2 = Desktop::with_adapter(env(), "en-GB", Adapter::Software);
    assert_eq!(d2.lang(), "fr");
}

/// S25.2 : préférences relues au démarrage (sauvegarde automatique) et langue à chaud.
#[test]
fn s25_2_preferences_au_demarrage() {
    let _g = gpu();
    let dir = Dir::new("prefs");
    let env = || Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env(), "fr-FR", Adapter::Software);
    d.execute(
        "prefs.set",
        json!({"values": {"autosave.interval_s": 300, "autosave.keep_archives": 3}}),
    )
    .unwrap();
    // REQ-11 : la langue change sans redémarrer.
    d.execute("prefs.set", json!({"values": {"language": "en"}}))
        .unwrap();
    assert_eq!(d.lang(), "en");
    assert_eq!(d.strings()["menu-file"], "File");
    // REQ-13 : fenêtre générée depuis le schéma, un groupe par `groups`.
    let form = d.prefs().unwrap();
    assert_eq!(form["groups"].as_array().unwrap().len(), 6);
    assert_eq!(form["values"]["autosave.interval_s"], 300);
    d.set_pref("theme", json!("dark")).unwrap();
    d.reset_prefs(&["theme".to_owned()]).unwrap();
    assert_eq!(d.prefs().unwrap()["values"]["theme"], "system");
    // REQ-04, REQ-10 : relu et appliqué au lancement suivant.
    let mut d = Desktop::with_adapter(env(), "fr-FR", Adapter::Software);
    assert_eq!(d.lang(), "en");
    let s = d.execute("autosave.configure", json!({})).unwrap();
    assert_eq!(s["interval_s"], 300);
    assert_eq!(s["keep_archives"], 3);
}

/// S25.1 : écran d'accueil (récents, gabarits, valeurs par défaut) et nouveau projet guidé.
#[test]
fn s25_1_accueil_et_nouveau_projet() {
    let _g = gpu();
    let dir = Dir::new("accueil");
    let mut d = app(&dir);

    // REQ-01 : sans projet, l'écran d'accueil remplace la vue plan.
    assert!(d.status().project.is_none());
    let home = d.home().unwrap();
    assert_eq!(home["open"], false);
    assert_eq!(home["recent"], json!([]));

    // REQ-10 : assistant prérempli depuis les préférences.
    d.set_pref("country", json!("BE")).unwrap();
    d.set_pref("units.length", json!("cm")).unwrap();
    let home = d.home().unwrap();
    assert_eq!(home["defaults"]["country"], "BE");
    assert_eq!(home["defaults"]["units"]["length"], "centimeter");
    let countries = home["countries"].as_array().unwrap();
    assert!(countries.contains(&json!("BE")) && countries.contains(&json!("FR")));

    // REQ-12 : nom vide refusé, aucun projet créé.
    let e = d.create_project(json!({ "name": "  " })).unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert!(d.doc().is_none());

    // REQ-09, REQ-11 : création avec niveaux et cave, profil pays posé dans un groupe.
    d.create_project(json!({
        "name": "Essai",
        "country": "BE",
        "template_id": "",
        "units": home["defaults"]["units"],
        "levels": { "count": 2, "basement": true },
    }))
    .unwrap();
    assert_eq!(d.status().project.as_deref(), Some("Essai"));
    let levels = d.levels().unwrap();
    assert_eq!(levels["levels"].as_array().unwrap().len(), 3);
    let locale = d.ui_call("project.get_locale", json!({})).unwrap();
    assert_eq!(locale["locale"]["jurisdiction"], "BE");
    // Une seule annulation : projet fermé, retour à l'accueil.
    d.undo().unwrap();
    assert!(d.doc().is_none());
    assert_eq!(d.home().unwrap()["open"], false);

    // Pays couvert par un pack (FR) : profil posé par project.set_locale dans un groupe, que la
    // même annulation unique défait en fermant le projet.
    d.create_project(json!({ "name": "Essai FR", "country": "FR" }))
        .unwrap();
    let ops = d.ui_call("history.list", json!({})).unwrap();
    assert_eq!(ops["ops"][0]["command"], "project.set_locale");
    assert_eq!(ops["ops"][0]["group"]["label"], "project.new");
    d.undo().unwrap();
    assert!(d.doc().is_none());

    // REQ-07 : gabarits fournis et de l'utilisateur.
    d.create_project(json!({ "name": "Modèle" })).unwrap();
    d.ui_call("template.save", json!({ "name": "Mon modèle" }))
        .unwrap();
    let home = d.home().unwrap();
    let sources: Vec<&str> = home["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["source"].as_str().unwrap())
        .collect();
    assert!(
        sources.contains(&"builtin") && sources.contains(&"user"),
        "{sources:?}"
    );
    // Une autre opération après la création : annuler ne ferme plus le projet tant qu'elle
    // n'est pas annulée.
    d.set_tool("wall").unwrap();
    d.pointer(Pointer::Click([200.0, 300.0])).unwrap();
    d.pointer(Pointer::Click([600.0, 300.0])).unwrap();
    d.key("Enter").unwrap();
    d.undo().unwrap();
    assert!(d.doc().is_some());

    // REQ-02, REQ-04, REQ-05 : enregistré, puis fichier disparu et oublié.
    let path = dir
        .0
        .join("modele.plancraft")
        .to_string_lossy()
        .into_owned();
    d.save(Some(&path)).unwrap();
    let recent = d.home().unwrap()["recent"].clone();
    assert_eq!(recent[0]["path"], json!(path));
    assert_eq!(recent[0]["exists"], true);
    assert!(recent[0]["thumbnail"].is_string());
    std::fs::remove_file(&path).unwrap();
    assert_eq!(d.home().unwrap()["recent"][0]["exists"], false);
    assert_eq!(d.forget_recent(&path).unwrap()["removed"], true);
    assert_eq!(d.home().unwrap()["recent"], json!([]));
}

/// S03.11 : outils Scinder, Joindre, Prolonger et Décaler de la palette Structure.
#[test]
fn s03_11_outils_d_edition_des_murs() {
    let _g = gpu();
    let dir = Dir::new("outils-murs");
    let mut d = app(&dir);
    d.new_project("Murs").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let wall = |d: &mut Desktop, a: [f64; 2], b: [f64; 2]| {
        let out = d
            .execute(
                "wall.create",
                json!({ "doc": doc, "level_id": level, "points": [a, b], "thickness": 200 }),
            )
            .unwrap();
        out["wall_ids"][0].as_str().unwrap().to_owned()
    };
    let main = wall(&mut d, [0.0, 0.0], [6000.0, 0.0]);
    let stub = wall(&mut d, [3000.0, 1000.0], [3000.0, 3000.0]);
    let select = |d: &mut Desktop, ids: Vec<Value>| {
        d.execute(
            "selection.set",
            json!({ "doc": doc, "object_ids": ids, "mode": "replace" }),
        )
        .unwrap();
    };
    d.fit().unwrap();
    let _ = render(&mut d);

    // Prolonger : mur choisi, puis clic sur la cible.
    d.set_tool("wall-extend").unwrap();
    let px = d.to_screen([1000.0, 0.0]).unwrap();
    assert_eq!(
        d.pointer(Pointer::Click(px)).unwrap_err().code,
        "selection_required"
    );
    d.set_tool("select").unwrap();
    select(&mut d, vec![json!(stub)]);
    d.set_tool("wall-extend").unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
    let w = walls(&mut d);
    let s = w.iter().find(|w| w["wall_id"] == json!(stub)).unwrap();
    assert_eq!(s["start"], json!([3000.0, 0.0]));

    // Scinder : un clic au point de coupe.
    d.set_tool("wall-split").unwrap();
    let _ = render(&mut d);
    let px = d.to_screen([2000.0, 0.0]).unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
    let w = walls(&mut d);
    assert_eq!(w.len(), 3);
    let piece = w
        .iter()
        .map(|w| w["wall_id"].clone())
        .find(|id| *id != json!(main) && *id != json!(stub))
        .unwrap();

    // Joindre : les deux morceaux choisis, puis Entrée.
    select(&mut d, vec![json!(main), piece]);
    d.set_tool("wall-join").unwrap();
    d.key("Enter").unwrap();
    assert_eq!(walls(&mut d).len(), 2);

    // Décaler : distance de la barre, positive vers la droite du tracé.
    select(&mut d, vec![json!(main)]);
    d.set_tool("wall-offset").unwrap();
    d.set_tool_param("distance", json!("-0,5 m")).unwrap();
    d.key("Enter").unwrap();
    let w = walls(&mut d);
    let m = w.iter().find(|w| w["wall_id"] == json!(main)).unwrap();
    assert_eq!(m["start"], json!([0.0, 500.0]));
}

/// S24.25/REQ-08 : chaque commande qui modifie le projet a son résumé d'action faite, dans
/// chaque langue, et aucun résumé ne vise une commande disparue.
#[test]
fn s24_25_req08_un_resume_par_action() {
    use plancraft_desktop::journal::{done_key, DONE};
    use std::collections::BTreeSet;
    let registry = plancraft_render::command::registry();
    let mut ws = plancraft_commands::Workspace::new(Arc::new(SystemEnv::default()));
    let expected: BTreeSet<String> = registry
        .names()
        .into_iter()
        .filter(|name| {
            let input = json!({ "name": name });
            let d = registry.execute("command.describe", input, &mut ws);
            d.unwrap().output["kind"] == "write"
        })
        .map(done_key)
        .collect();
    for lang in plancraft_i18n::languages() {
        let texts: BTreeSet<String> = plancraft_i18n::keys(lang)
            .into_iter()
            .filter(|k| k.starts_with(DONE))
            .map(str::to_owned)
            .collect();
        assert_eq!(texts, expected, "{lang}");
    }
}
