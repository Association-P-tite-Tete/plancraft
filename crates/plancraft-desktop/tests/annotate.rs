//! S24.10 : cotes et annotations à la souris, pilotées comme le fait la coquille (pointeur en
//! pixels, clavier, champ de texte en place), et moteur de pose seul.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::annotate::{edit, AnnotateTool, Edited, Input, Pick, Step};
use plancraft_desktop::{Desktop, Pointer};
use plancraft_model::ProjectId;
use plancraft_render::gpu::Adapter;
use plancraft_render::grid::AnchorMark;
use serde_json::{json, Value};

fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-annote-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert, mode avancé (tous les outils), vue dessinée une fois.
fn app(dir: &Dir) -> (Desktop, String, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Gestes").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    (d, doc, level)
}

fn draw(d: &mut Desktop) {
    if let Err(e) = d.frame() {
        assert!(
            e.code == "render_unavailable" && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu : {e:?}"
        );
    }
}

/// Clic au point `world` du projet (mm).
fn click(d: &mut Desktop, world: [f64; 2]) {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
}

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

fn tool(name: &'static str) -> AnnotateTool {
    AnnotateTool::new(name, "plan").unwrap()
}

fn on_wall(n: u128, a: [f64; 2], b: [f64; 2], at: [f64; 2]) -> Pick {
    Pick {
        point: at,
        anchor: None,
        object: Some(id(n)),
        wall: Some((a, b)),
    }
}

fn call(step: Step) -> serde_json::Map<String, Value> {
    match step {
        Step::Call(m) => m,
        s => panic!("appel attendu : {s:?}"),
    }
}

/// REQ-05 : deux accroches puis un troisième clic : `dimension.create` linéaire, décalage égal
/// à la distance du troisième clic (vue à l'échelle 1 : mm du projet = mm papier).
#[test]
fn req05_cote_lineaire() {
    let mut t = tool("dimension");
    let a = Pick {
        point: [0.0, 0.0],
        anchor: Some((id(7), "start".into())),
        object: Some(id(7)),
        wall: None,
    };
    let b = Pick {
        anchor: Some((id(7), "end".into())),
        point: [4000.0, 0.0],
        ..a.clone()
    };
    assert_eq!(t.handle(Input::Click(a)), Step::Pending);
    assert_eq!(t.handle(Input::Click(b)), Step::Pending);
    let m = call(t.handle(Input::Click(Pick::free([2000.0, 600.0]))));
    assert_eq!(m["kind"], "linear");
    assert_eq!(m["offset_mm"], 600.0);
    assert_eq!(m["orientation"], "aligned");
    assert_eq!(m["anchors"][0], json!({"object_id": id(7), "ref": "start"}));
    assert_eq!(m["view_id"], "plan");
    // Échelle 1:50 : 600 mm du projet = 12 mm papier.
    let mut t = tool("dimension");
    t.scale = 50.0;
    t.handle(Input::Click(Pick::free([0.0, 0.0])));
    t.handle(Input::Click(Pick::free([4000.0, 0.0])));
    let m = call(t.handle(Input::Click(Pick::free([2000.0, 600.0]))));
    assert_eq!(m["offset_mm"], 12.0);
    assert_eq!(m["anchors"][1], json!({"point": [4000.0, 0.0]}));
}

/// REQ-06 : Tab deux fois pendant la pose : orientation verticale.
#[test]
fn req06_orientation_au_tab() {
    let mut t = tool("dimension");
    t.handle(Input::Click(Pick::free([0.0, 0.0])));
    t.handle(Input::Tab);
    t.handle(Input::Tab);
    t.handle(Input::Click(Pick::free([0.0, 3000.0])));
    assert_eq!(t.hint(), "dimension-hint-tab");
    let m = call(t.handle(Input::Click(Pick::free([-500.0, 1500.0]))));
    assert_eq!(m["orientation"], "vertical");
    assert_eq!(m["offset_mm"], 500.0);
}

/// REQ-07, REQ-08 : deux murs à 90° : cote angulaire ; deux murs parallèles : refus traduit,
/// sans appel.
#[test]
fn req07_req08_cote_angulaire() {
    let mut t = tool("dimension-angular");
    assert_eq!(
        t.handle(Input::Click(Pick::free([10.0, 10.0]))),
        Step::Refused("dimension-wall-required")
    );
    t.handle(Input::Click(on_wall(
        1,
        [0.0, 0.0],
        [4000.0, 0.0],
        [100.0, 0.0],
    )));
    let m = call(t.handle(Input::Click(on_wall(
        2,
        [0.0, 0.0],
        [0.0, 3000.0],
        [0.0, 100.0],
    ))));
    assert_eq!(m["kind"], "angular");
    assert_eq!(
        m["anchors"],
        json!([{"object_id": id(1)}, {"object_id": id(2)}])
    );
    t.handle(Input::Click(on_wall(
        1,
        [0.0, 0.0],
        [4000.0, 0.0],
        [100.0, 0.0],
    )));
    assert_eq!(
        t.handle(Input::Click(on_wall(
            3,
            [0.0, 3000.0],
            [4000.0, 3000.0],
            [10.0, 3000.0]
        ))),
        Step::Refused("dimension-walls-parallel")
    );
    assert!(t.points().is_empty(), "pose abandonnée");
}

/// Cote de rayon : trois points.
#[test]
fn cote_de_rayon() {
    let mut t = tool("dimension-radius");
    for q in [[0.0, 0.0], [1000.0, 1000.0]] {
        assert_eq!(t.handle(Input::Click(Pick::free(q))), Step::Pending);
    }
    let m = call(t.handle(Input::Click(Pick::free([2000.0, 0.0]))));
    assert_eq!(m["kind"], "radius");
    assert_eq!(m["anchors"].as_array().unwrap().len(), 3);
}

/// REQ-09, REQ-14 : un clic ouvre le champ au point cliqué, Entrée appelle `annotation.text` ;
/// un texte vide abandonne la pose sans appel.
#[test]
fn req09_req14_texte() {
    let mut t = tool("annotation-text");
    assert_eq!(
        t.handle(Input::Click(Pick::free([500.0, 700.0]))),
        Step::AskText([500.0, 700.0])
    );
    assert_eq!(t.asking(), Some([500.0, 700.0]));
    let m = call(t.handle(Input::Text("Placard".into())));
    assert_eq!(m["point"], json!([500.0, 700.0]));
    assert_eq!(m["text"], "Placard");
    assert_eq!(t.asking(), None);
    t.handle(Input::Click(Pick::free([0.0, 0.0])));
    assert_eq!(t.handle(Input::Text("  ".into())), Step::Cancelled);
    assert_eq!(t.asking(), None, "outil prêt pour une autre pose");
}

/// REQ-10 : cible puis position du texte, puis le texte : `annotation.leader`.
#[test]
fn req10_repere_a_fleche() {
    let mut t = tool("annotation-leader");
    t.handle(Input::Click(on_wall(
        4,
        [0.0, 0.0],
        [4000.0, 0.0],
        [1000.0, 0.0],
    )));
    assert_eq!(
        t.handle(Input::Click(Pick::free([1500.0, 800.0]))),
        Step::AskText([1500.0, 800.0])
    );
    let m = call(t.handle(Input::Text("BA13".into())));
    assert_eq!(m["target"], json!({"object_id": id(4)}));
    assert_eq!(m["text_point"], json!([1500.0, 800.0]));
    assert_eq!(m["text"], "BA13");
}

/// REQ-11 : un clic sur un objet : `level_mark.create` avec sa référence ; dans le vide : le
/// point.
#[test]
fn req11_repere_de_niveau() {
    let mut t = tool("level-mark");
    let m = call(t.handle(Input::Click(on_wall(5, [0.0, 0.0], [1.0, 0.0], [0.5, 0.0]))));
    assert_eq!(m["object_ref"], json!({"object_id": id(5)}));
    let m = call(t.handle(Input::Click(Pick::free([10.0, 20.0]))));
    assert_eq!(m["point"], json!([10.0, 20.0]));
}

/// REQ-12 : édition en place : texte d'une cote ou d'une annotation.
#[test]
fn req12_edition_en_place() {
    let (c, m) = edit(Edited::Dimension(id(8)), "2,40 env.").unwrap();
    assert_eq!(c, "dimension.update");
    assert_eq!(m["override_text"], "2,40 env.");
    let (_, m) = edit(Edited::Dimension(id(8)), "").unwrap();
    assert!(m["override_text"].is_null(), "retour à la valeur mesurée");
    let (c, m) = edit(Edited::Annotation(id(9)), "Placard").unwrap();
    assert_eq!(c, "annotation.update");
    assert_eq!(m["text"], "Placard");
    assert!(edit(Edited::Annotation(id(9)), " ").is_none());
}

/// REQ-13 : chaque appel porte la vue affichée.
#[test]
fn req13_vue_affichee() {
    let mut t = AnnotateTool::new("annotation-text", "coupe-a").unwrap();
    t.handle(Input::Click(Pick::free([0.0, 0.0])));
    let m = call(t.handle(Input::Text("Cave".into())));
    assert_eq!(m["view_id"], "coupe-a");
}

/// REQ-02 à REQ-05 dans l'application : deux clics près des extrémités d'un mur de 4 m, un
/// troisième à côté : une cote accrochée au mur, en une opération ; elle suit le mur.
#[test]
fn appli_cote_lineaire_accrochee() {
    let _g = gpu();
    let dir = Dir::new("lineaire");
    let (mut d, doc, level) = app(&dir);
    let w = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
        )
        .unwrap()["wall_ids"][0]
        .clone();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    draw(&mut d);
    d.set_tool("dimension").unwrap();
    let before = d.history_len();
    click(&mut d, [3.0, 3.0]);
    click(&mut d, [3997.0, -3.0]);
    click(&mut d, [2000.0, 1500.0]);
    assert_eq!(d.history_len(), before + 1, "une opération");
    let out = d
        .execute("dimension.list", json!({ "doc": doc, "view_id": "plan" }))
        .unwrap();
    let m = &out["manual"]["dimensions"][0];
    assert_eq!(m["value"], 4000.0, "{out}");
    // La cote suit le mur allongé : accroches d'objet, pas des points libres.
    d.execute(
        "wall.update",
        json!({ "doc": doc, "wall_id": w, "end": [5000.0, 0.0] }),
    )
    .unwrap();
    let out = d
        .execute("dimension.list", json!({ "doc": doc, "view_id": "plan" }))
        .unwrap();
    assert_eq!(out["manual"]["dimensions"][0]["value"], 5000.0, "{out}");
}

/// Une cote posée se choisit, se règle et se supprime seule ; un outil qui la touche vise
/// toujours le mur mesuré, et une cote automatique renvoie toujours à lui.
#[test]
fn appli_cote_posee_se_choisit() {
    let _g = gpu();
    let dir = Dir::new("cote-choisie");
    let (mut d, doc, level) = app(&dir);
    let w = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
        )
        .unwrap()["wall_ids"][0]
        .clone();
    let anchors = json!([{ "object_id": w, "ref": "start" }, { "object_id": w, "ref": "end" }]);
    let cote = d
        .execute(
            "dimension.create",
            json!({ "doc": doc, "view_id": "plan", "kind": "linear", "anchors": anchors }),
        )
        .unwrap()["dimension_id"]
        .clone();
    let mark = d
        .execute(
            "level_mark.create",
            json!({ "doc": doc, "view_id": "plan", "point": [6000.0, 3000.0] }),
        )
        .unwrap();
    let mark = mark["mark_id"].clone();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    draw(&mut d);
    let line = d
        .execute("dimension.list", json!({ "doc": doc, "view_id": "plan" }))
        .unwrap()["manual"]["dimensions"][0]["line"]
        .clone();
    let line: [[f64; 2]; 2] = serde_json::from_value(line).unwrap();
    let on_line = [line[0][0] + 700.0, line[0][1]];

    click(&mut d, on_line);
    let s = d.execute("selection.get", json!({ "doc": doc })).unwrap();
    assert_eq!(s["object_ids"], json!([cote]), "{s}");
    assert_eq!(s["selection"][0]["category"], "dimension");
    // Propriétés : valeur mesurée, réglages de `dimension.update`.
    let form = d.inspector().unwrap().unwrap();
    assert_eq!(form.command, "dimension.update");
    let names: Vec<&str> = form.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["offset_mm", "orientation", "override_text"]);
    let o = json!({ "doc": doc, "object_id": cote });
    let o = d.execute("object.get", o).unwrap();
    assert_eq!(o["object"]["computed"]["value"], 4000.0, "{o}");
    d.set_property("override_text", json!("4 m env.")).unwrap();
    // Champ vidé : la valeur mesurée revient.
    d.set_property("override_text", json!("")).unwrap();
    let get = json!({ "doc": doc, "object_id": cote });
    let o = d.execute("object.get", get).unwrap();
    assert!(o["object"]["properties"]["override_text"].is_null(), "{o}");
    d.set_property("override_text", json!("4 m env.")).unwrap();

    // Autour de la cote, rien n'est tracé : le mur garde ses clics, le vide reste vide.
    draw(&mut d);
    let diagonal = [2000.0, line[0][1] / 2.0];
    for (at, want) in [([2000.0, 0.0], json!([w])), (diagonal, json!([]))] {
        click(&mut d, at);
        let s = d.execute("selection.get", json!({ "doc": doc })).unwrap();
        assert_eq!(s["object_ids"], want, "{at:?}");
    }

    // Un outil qui touche la cote vise le mur qu'elle mesure.
    draw(&mut d);
    d.set_tool("wall-offset").unwrap();
    click(&mut d, on_line);
    let s = d.execute("selection.get", json!({ "doc": doc })).unwrap();
    assert_eq!(s["object_ids"], json!([w]), "{s}");
    d.set_tool("select").unwrap();

    // Ensemble : cote, mur et repère partent d'un coup et reviennent d'un coup.
    d.execute(
        "selection.set",
        json!({ "doc": doc, "object_ids": [cote, w, mark] }),
    )
    .unwrap();
    d.key("Delete").unwrap();
    let list = json!({ "doc": doc, "view_id": "plan" });
    let out = d.execute("dimension.list", list.clone()).unwrap();
    assert_eq!(out["manual"]["dimensions"], json!([]), "{out}");
    // Une seule annulation rend le tout.
    d.execute("history.undo", json!({ "doc": doc })).unwrap();
    let all = json!({ "doc": doc, "object_ids": [cote, w, mark] });
    d.execute("selection.set", all).unwrap();
    let out = d.execute("dimension.list", list).unwrap();
    assert_eq!(out["manual"]["dimensions"][0]["id"], cote, "{out}");

    // Suppr sur la cote seule : le mur reste.
    draw(&mut d);
    click(&mut d, on_line);
    d.key("Delete").unwrap();
    let walls = d
        .execute("project.describe", json!({ "doc": doc, "detail": "full" }))
        .unwrap();
    assert!(walls["objects"].to_string().contains(w.as_str().unwrap()));
}

/// REQ-09, REQ-14 dans l'application : outil Texte, clic, champ en place, Entrée.
#[test]
fn appli_texte_en_place() {
    let _g = gpu();
    let dir = Dir::new("texte");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("annotation-text").unwrap();
    let before = d.history_len();
    click(&mut d, [1000.0, 1000.0]);
    assert!(d.annotation_text_at().is_some(), "champ ouvert");
    d.annotation_text("").unwrap();
    assert_eq!(d.history_len(), before, "texte vide : rien");
    click(&mut d, [1000.0, 1000.0]);
    d.annotation_text("Placard").unwrap();
    assert_eq!(d.history_len(), before + 1);
    let out = d.execute("annotation.list", json!({ "doc": doc })).unwrap();
    let a = &out["annotations"][0];
    assert_eq!(a["text"], "Placard", "{out}");
    // Édition en place (REQ-12).
    let aid: ProjectId = serde_json::from_value(a["annotation_id"].clone()).unwrap();
    d.edit_annotation(aid, "Placard 60").unwrap();
    let out = d.execute("annotation.list", json!({ "doc": doc })).unwrap();
    assert_eq!(out["annotations"][0]["text"], "Placard 60");
}

/// Déplace le curseur à `px` pixels du point `world` du projet.
fn hover(d: &mut Desktop, world: [f64; 2], px: [f64; 2]) {
    let s = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move([s[0] + px[0], s[1] + px[1]]))
        .unwrap();
}

/// Pixels de la couleur du métier Cotation à moins de 9 px du point `world`.
fn marked(d: &mut Desktop, world: [f64; 2]) -> usize {
    let c = d.to_screen(world).unwrap();
    let rgba = plancraft_render::grid::anchor_rgba();
    let Ok(Some(img)) = d.frame() else {
        return 0;
    };
    let mut n = 0;
    for y in (c[1] as i64 - 9)..=(c[1] as i64 + 9) {
        for x in (c[0] as i64 - 9)..=(c[0] as i64 + 9) {
            if x < 0 || y < 0 || x >= i64::from(img.width) || y >= i64::from(img.height) {
                continue;
            }
            let i = ((y * i64::from(img.width) + x) * 4) as usize;
            n += usize::from(img.rgba[i..i + 4] == rgba);
        }
    }
    n
}

/// REQ-02 : au survol, l'accroche visée est marquée sur l'extrémité (carré), le milieu
/// (triangle) ; loin de tout objet, une croix de point libre. L'outil Texte ne marque rien.
#[test]
fn req02_marque_de_l_accroche_visee() {
    let _g = gpu();
    let dir = Dir::new("marque");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    draw(&mut d);
    d.set_tool("dimension").unwrap();
    hover(&mut d, [0.0, 0.0], [3.0, 0.0]);
    assert_eq!(d.aimed(), Some((AnchorMark::End, [0.0, 0.0])));
    if d.frame().is_ok() {
        assert!(marked(&mut d, [0.0, 0.0]) > 30, "marque dessinée");
        assert_eq!(marked(&mut d, [4000.0, 0.0]), 0, "une seule marque");
    }
    hover(&mut d, [2000.0, 0.0], [2.0, 2.0]);
    assert_eq!(d.aimed(), Some((AnchorMark::Middle, [2000.0, 0.0])));
    hover(&mut d, [2000.0, 0.0], [0.0, 60.0]);
    assert_eq!(d.aimed().unwrap().0, AnchorMark::Free);
    d.set_tool("annotation-text").unwrap();
    hover(&mut d, [0.0, 0.0], [3.0, 0.0]);
    assert_eq!(d.aimed(), None);
}

/// REQ-06 : Tab passe l'orientation à la commande et à la pastille de la barre.
#[test]
fn appli_orientation_au_tab() {
    let _g = gpu();
    let dir = Dir::new("tab");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("dimension").unwrap();
    click(&mut d, [0.0, 0.0]);
    d.key("Tab").unwrap();
    d.key("Tab").unwrap();
    let bar = d.command_bar().unwrap();
    assert_eq!(bar.hint.as_deref(), Some("dimension-hint-tab"));
    let f = bar.fields.iter().find(|f| f.name == "orientation").unwrap();
    assert_eq!(f.value, "vertical");
    click(&mut d, [3000.0, 1000.0]);
    click(&mut d, [4000.0, 500.0]);
    let out = d
        .execute("dimension.list", json!({ "doc": doc, "view_id": "plan" }))
        .unwrap();
    let v = out["manual"]["dimensions"][0]["value"].as_f64().unwrap();
    assert!((v - 1000.0).abs() < 30.0, "{out}");
}

/// Paramètre de la barre de commande (taille du texte) repris par la pose.
#[test]
fn appli_taille_du_texte() {
    let _g = gpu();
    let dir = Dir::new("taille");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("annotation-text").unwrap();
    d.set_tool_param("size_mm", json!(5.0)).unwrap();
    click(&mut d, [1000.0, 1000.0]);
    d.annotation_text("Grand").unwrap();
    let p = d.execute("annotation.list", json!({ "doc": doc })).unwrap();
    assert_eq!(p["annotations"][0]["size_mm"], 5.0, "{p}");
}

/// REQ-12 : double-clic sur une cote puis sur un texte : champ ouvert avec le texte en cours ;
/// Entrée : une opération ; Échap ou texte inchangé : aucune.
#[test]
fn req12_double_clic() {
    let _g = gpu();
    let dir = Dir::new("double");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    draw(&mut d);
    d.set_tool("dimension").unwrap();
    click(&mut d, [0.0, 0.0]);
    click(&mut d, [4000.0, 0.0]);
    click(&mut d, [2000.0, 1500.0]);
    d.set_tool("annotation-text").unwrap();
    click(&mut d, [1000.0, -1500.0]);
    d.annotation_text("Placard").unwrap();
    d.set_tool("select").unwrap();
    let before = d.history_len();

    let px = d.to_screen([3000.0, 1500.0]).unwrap();
    assert!(d.double_click(px).unwrap(), "ligne de cote");
    assert_eq!(d.inline_text().unwrap().text, "");
    d.annotation_text("4,00 env.").unwrap();
    assert!(d.inline_text().is_none());
    assert_eq!(d.history_len(), before + 1);
    let out = d
        .execute("dimension.list", json!({ "doc": doc, "view_id": "plan" }))
        .unwrap();
    assert!(out["manual"].to_string().contains("4,00 env."), "{out}");

    let mut px = d.to_screen([1000.0, -1500.0]).unwrap();
    px[0] += 4.0;
    px[1] -= 3.0;
    // Le premier clic d'un double-clic sur le texte n'est pas une erreur.
    draw(&mut d);
    d.pointer(Pointer::Click(px)).unwrap();
    assert!(d.double_click(px).unwrap(), "texte");
    assert_eq!(d.inline_text().unwrap().text, "Placard");
    d.annotation_text("Placard").unwrap();
    assert_eq!(d.history_len(), before + 1, "texte inchangé");
    assert!(d.double_click(px).unwrap());
    d.cancel_text().unwrap();
    assert!(d.inline_text().is_none());
    assert_eq!(d.history_len(), before + 1, "abandon");

    let empty = d.to_screen([1000.0, 5000.0]).unwrap();
    assert!(!d.double_click(empty).unwrap(), "vide");

    // Cotes et textes masqués (S24.21/REQ-05) : rien à éditer.
    d.execute(
        "view.visibility.set",
        json!({ "doc": doc, "view_id": "plan", "trades": ["structure"] }),
    )
    .unwrap();
    let line = d.to_screen([3000.0, 1500.0]).unwrap();
    for hidden in [px, line] {
        assert!(!d.double_click(hidden).unwrap(), "masqué");
        assert!(d.inline_text().is_none());
    }
}

/// S24.21/REQ-05 : une cote ne s'accroche plus à un mur masqué.
#[test]
fn s24_21_pas_d_accroche_sur_un_mur_masque() {
    let _g = gpu();
    let dir = Dir::new("accroche-masquee");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    draw(&mut d);
    d.set_tool("dimension").unwrap();
    // Clics à 30 mm des bouts : ramenés aux bouts du mur s'il est montré, laissés là sinon.
    for (trades, value) in [
        (json!(["dimensions"]), 3940.0),
        (json!(["structure"]), 4000.0),
    ] {
        d.execute(
            "view.visibility.set",
            json!({ "doc": doc, "view_id": "plan", "trades": trades }),
        )
        .unwrap();
        draw(&mut d);
        for at in [[30.0, 0.0], [3970.0, 0.0], [2000.0, 1500.0]] {
            click(&mut d, at);
        }
        let out = d
            .execute("dimension.list", json!({ "doc": doc, "view_id": "plan" }))
            .unwrap();
        let last = out["manual"]["dimensions"].as_array().unwrap().last();
        let v = last.unwrap()["value"].as_f64().unwrap();
        assert!((v - value).abs() < 15.0, "{v} au lieu de {value}");
    }
}

/// Métiers montrés dans le plan.
fn shown(d: &Desktop) -> Vec<String> {
    let v = d.views_state();
    let on = v["trades"].as_array().unwrap().iter();
    on.filter(|t| t["visible"] == true)
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect()
}

/// S24.21/REQ-06 : murs masqués, puis Mur ou Cloison choisi (rail ou `tool.set`) : les murs
/// reparaissent et le premier clic s'y accroche.
#[test]
fn s24_21_premier_clic_accroche_au_metier_remontre() {
    let _g = gpu();
    let dir = Dir::new("remontre");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    draw(&mut d);
    for name in ["wall", "partition"] {
        for by_command in [false, true] {
            d.set_tool("select").unwrap();
            d.execute(
                "view.visibility.set",
                json!({ "doc": doc, "view_id": "plan", "trades": ["rooms"] }),
            )
            .unwrap();
            if by_command {
                d.ui_call("tool.set", json!({ "tool": name })).unwrap();
                d.sync_tool();
            } else {
                d.set_tool(name).unwrap();
            }
            assert_eq!(shown(&d), ["structure", "rooms"], "{name} {by_command}");
            click(&mut d, [40.0, 30.0]);
            let plancraft_desktop::Tool::Wall(t) = d.tool() else {
                panic!("outil {name}");
            };
            assert_eq!(t.points(), [[0.0, 0.0]], "{name} {by_command}");
        }
    }
}

/// S24.21/REQ-06 : métier masqué alors que son outil est en main : ce qui se pose se voit.
#[test]
fn s24_21_metier_remontre_a_la_pose() {
    let _g = gpu();
    let dir = Dir::new("pose");
    let (mut d, doc, _) = app(&dir);
    let hide = |d: &mut Desktop| {
        d.execute(
            "view.visibility.set",
            json!({ "doc": doc, "view_id": "plan", "trades": ["rooms"] }),
        )
        .unwrap();
        draw(d);
        assert_eq!(shown(d), ["rooms"]);
    };
    d.set_tool("wall").unwrap();
    hide(&mut d);
    click(&mut d, [0.0, 0.0]);
    assert_eq!(shown(&d), ["rooms"], "rien n'est encore posé");
    click(&mut d, [4000.0, 0.0]);
    d.key("Enter").unwrap();
    assert_eq!(shown(&d), ["structure", "rooms"]);
    // Et le mur posé sert d'accroche au suivant.
    click(&mut d, [40.0, 30.0]);
    let plancraft_desktop::Tool::Wall(t) = d.tool() else {
        panic!("outil Mur");
    };
    let [x, y] = t.points()[0];
    assert!(x.abs() < 0.01 && y.abs() < 0.01, "[{x}, {y}]");

    d.set_tool("dimension").unwrap();
    hide(&mut d);
    for at in [[0.0, 500.0], [2000.0, 500.0], [1000.0, 1500.0]] {
        click(&mut d, at);
    }
    assert_eq!(shown(&d), ["rooms", "dimensions"]);

    d.set_tool("place:sofa-3").unwrap();
    hide(&mut d);
    click(&mut d, [2000.0, 2000.0]);
    assert_eq!(shown(&d), ["rooms", "kitchen_bath"]);
    let v = d.execute("selection.get", json!({ "doc": doc })).unwrap();
    assert_eq!(
        v["object_ids"].as_array().unwrap().len(),
        1,
        "objet posé choisi"
    );
}

/// REQ-13 : outil Texte dans l'onglet d'une coupe : `annotation.text` avec la coupe, au point du
/// dessin cliqué ; le texte se retrouve au double-clic, pas dans le plan. Cote refusée.
#[test]
fn req13_texte_dans_une_coupe() {
    let _g = gpu();
    let dir = Dir::new("coupe");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    let section = d
        .execute(
            "section.create",
            json!({ "doc": doc, "level_id": level, "line": [[2000, -1000], [2000, 1000]], "look": "left" }),
        )
        .unwrap()["view_id"]
        .clone();
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "section", "id": section } }),
    )
    .unwrap();
    let kind = d.panes()[0].tab.kind;
    assert_eq!(kind, plancraft_commands::ui_views::ViewKind::Section);
    d.set_tool("annotation-text").unwrap();
    let px = [400.0, 300.0];
    d.pointer(Pointer::Move(px)).unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
    assert_eq!(d.inline_text().unwrap().at, px, "champ au point cliqué");
    d.annotation_text("Cave").unwrap();
    let list = |d: &mut Desktop, view: &Value| {
        d.execute("annotation.list", json!({ "doc": doc, "view_id": view }))
            .unwrap()["annotations"]
            .clone()
    };
    let out = list(&mut d, &section);
    assert_eq!(out[0]["text"], "Cave", "{out}");
    assert_eq!(list(&mut d, &json!("plan")), json!([]));

    d.set_tool("dimension").unwrap();
    let e = d.pointer(Pointer::Click(px)).unwrap_err();
    assert_eq!(e.code, "dimension_view_unsupported");

    d.set_tool("select").unwrap();
    assert!(d.double_click([px[0] + 3.0, px[1] - 2.0]).unwrap());
    assert_eq!(d.inline_text().unwrap().text, "Cave");
}

/// REQ-13 : cote linéaire dans une élévation, par points libres `[u, z]`.
#[test]
fn req13_cote_dans_une_elevation() {
    let _g = gpu();
    let dir = Dir::new("elevation");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    let out = d
        .execute(
            "elevation.create",
            json!({ "doc": doc, "kind": "facade", "direction": "south" }),
        )
        .unwrap();
    let view = out["view_ids"][0].clone();
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "elevation", "id": view } }),
    )
    .unwrap();
    d.set_tool("dimension").unwrap();
    let before = d.history_len();
    for px in [[300.0, 300.0], [500.0, 300.0], [400.0, 200.0]] {
        d.pointer(Pointer::Click(px)).unwrap();
    }
    assert_eq!(d.history_len(), before + 1);
    let out = d
        .execute("dimension.list", json!({ "doc": doc, "view_id": view }))
        .unwrap();
    assert!(
        out["manual"]["dimensions"][0]["value"].as_f64().unwrap() > 0.0,
        "{out}"
    );
}
