//! S24.10 : cotes et annotations à la souris, pilotées comme le fait la coquille (pointeur en
//! pixels, clavier, champ de texte en place), et moteur de pose seul.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::annotate::{edit, AnnotateTool, Edited, Input, Pick, Step};
use plancraft_desktop::{Desktop, Pointer};
use plancraft_model::ProjectId;
use plancraft_render::gpu::Adapter;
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
