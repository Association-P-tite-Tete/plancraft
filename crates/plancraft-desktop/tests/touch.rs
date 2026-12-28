//! S14.15 : stylet, doigts et éventail d'outils de la tablette, pilotés comme le fait la page.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::ui_layout::{Corner, Form};
use plancraft_commands::SystemEnv;
use plancraft_desktop::touch::{Contact, ContactKind, ContactPhase, FanItem, FanTarget};
use plancraft_desktop::{Desktop, Pointer};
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
            std::env::temp_dir().join(format!("plancraft-tactile-{name}-{}", std::process::id()));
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
    d.new_project("Tactile").unwrap();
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

use ContactKind::{Finger, Pen};
use ContactPhase::{Cancel, Down, Move, Up};

fn send(d: &mut Desktop, id: u64, kind: ContactKind, phase: ContactPhase, at: [f64; 2]) {
    d.contact(Contact {
        id,
        kind,
        phase,
        at,
        width_mm: Some(8.0),
        primary: false,
    })
    .unwrap();
}

/// Glissement de `a` à `b`, en pixels.
fn drag(d: &mut Desktop, id: u64, kind: ContactKind, a: [f64; 2], b: [f64; 2]) {
    send(d, id, kind, Down, a);
    for t in [0.25, 0.5, 0.75, 1.0] {
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        send(d, id, kind, Move, p);
    }
    send(d, id, kind, Up, b);
}

fn tap(d: &mut Desktop, id: u64, kind: ContactKind, at: [f64; 2]) {
    send(d, id, kind, Down, at);
    send(d, id, kind, Up, at);
}

fn walls(d: &mut Desktop, doc: &str) -> Vec<Value> {
    let out = d.execute("wall.list", json!({ "doc": doc })).unwrap();
    out["walls"].as_array().unwrap().clone()
}

fn item(d: &Desktop, target: &FanTarget) -> FanItem {
    let fan = d.fan();
    fan.iter()
        .find(|i| i.target == *target)
        .unwrap_or_else(|| panic!("{target:?} absent de {fan:?}"))
        .clone()
}

/// Touche la cible `target` de l'éventail.
fn touch(d: &mut Desktop, kind: ContactKind, target: &FanTarget) {
    let at = item(d, target).at;
    tap(d, 1, kind, at);
}

/// REQ-03 : un trait de stylet avec Cloison, une cloison et une seule étape d'historique.
#[test]
fn req03_trait_de_stylet() {
    let _g = gpu();
    let dir = Dir::new("stylet");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("partition").unwrap();
    let before = d.history_len();
    drag(&mut d, 1, Pen, [200.0, 300.0], [500.0, 300.0]);
    assert!(d.pen_seen());
    assert_eq!(walls(&mut d, &doc).len(), 1);
    assert_eq!(d.history_len(), before + 1);
    // Outil gardé : le trait suivant fait une autre cloison, raccordée au bout de la première.
    drag(&mut d, 1, Pen, [502.0, 301.0], [500.0, 450.0]);
    let w = walls(&mut d, &doc);
    assert_eq!(w.len(), 2);
    let gap = |i: usize| w[0]["end"][i].as_f64().unwrap() - w[1]["start"][i].as_f64().unwrap();
    // Raccordée à la face de la première, dans son épaisseur.
    assert!(gap(0).hypot(gap(1)) < 50.0, "{w:?}");
}

/// REQ-03 : des touchers posent les points un à un, comme des clics.
#[test]
fn req03_touchers_de_stylet() {
    let _g = gpu();
    let dir = Dir::new("points");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("partition").unwrap();
    for p in [[200.0, 200.0], [500.0, 200.0], [500.0, 400.0]] {
        tap(&mut d, 1, Pen, p);
    }
    assert!(walls(&mut d, &doc).is_empty());
    d.key("Enter").unwrap();
    assert_eq!(walls(&mut d, &doc).len(), 2);
}

/// REQ-04 : stylet déjà vu, un doigt déplace la vue sans rien créer, un toucher ne dessine pas.
#[test]
fn req04_un_doigt_deplace() {
    let _g = gpu();
    let dir = Dir::new("doigt");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("partition").unwrap();
    drag(&mut d, 1, Pen, [200.0, 300.0], [500.0, 300.0]);
    draw(&mut d);
    let (len, at) = (d.history_len(), d.to_screen([0.0, 0.0]).unwrap());
    drag(&mut d, 2, Finger, [300.0, 200.0], [360.0, 240.0]);
    tap(&mut d, 2, Finger, [600.0, 500.0]);
    draw(&mut d);
    let now = d.to_screen([0.0, 0.0]).unwrap();
    assert!((now[0] - at[0] - 60.0).abs() < 1.0, "{at:?} {now:?}");
    assert!((now[1] - at[1] - 40.0).abs() < 1.0, "{at:?} {now:?}");
    assert_eq!(d.history_len(), len);
    assert_eq!(walls(&mut d, &doc).len(), 1);
}

/// REQ-05 : deux doigts qui s'écartent zooment autour de leur milieu, le trait commencé par le
/// premier est abandonné.
#[test]
fn req05_pincement() {
    let _g = gpu();
    let dir = Dir::new("pince");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("partition").unwrap();
    let len = d.history_len();
    // Repère sous le milieu des doigts.
    let mid = [400.0, 300.0];
    let world = [1000.0, 1000.0];
    let from = d.to_screen(world).unwrap();
    d.pan_px(mid[0] - from[0], mid[1] - from[1]).unwrap();
    draw(&mut d);
    let unit = |d: &Desktop| {
        let (a, b) = (
            d.to_screen([0.0, 0.0]).unwrap(),
            d.to_screen([1000.0, 0.0]).unwrap(),
        );
        b[0] - a[0]
    };
    let before = unit(&d);
    send(&mut d, 1, Finger, Down, [300.0, 300.0]);
    send(&mut d, 1, Finger, Move, [320.0, 300.0]);
    send(&mut d, 2, Finger, Down, [480.0, 300.0]);
    for i in 1..=8 {
        let k = f64::from(i) * 10.0;
        send(&mut d, 1, Finger, Move, [320.0 - k, 300.0]);
        send(&mut d, 2, Finger, Move, [480.0 + k, 300.0]);
    }
    send(&mut d, 1, Finger, Up, [240.0, 300.0]);
    // Le doigt qui reste ne dessine pas.
    send(&mut d, 2, Finger, Move, [300.0, 500.0]);
    send(&mut d, 2, Finger, Up, [300.0, 500.0]);
    draw(&mut d);
    let at = d.to_screen(world).unwrap();
    assert!(
        (at[0] - mid[0]).hypot(at[1] - mid[1]) < 2.0,
        "milieu déplacé : {at:?}"
    );
    assert!(
        (unit(&d) / before - 2.0).abs() < 0.05,
        "{} {before}",
        unit(&d)
    );
    d.key("Enter").unwrap();
    assert_eq!(d.history_len(), len);
    assert!(walls(&mut d, &doc).is_empty());
}

/// REQ-06 : une paume posée pendant un trait au stylet ne le coupe pas ; sans stylet non plus.
#[test]
fn req06_paume() {
    let _g = gpu();
    let dir = Dir::new("paume");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("partition").unwrap();
    for (n, kind) in [(1, Finger), (2, Pen)] {
        let y = 150.0 * n as f64;
        send(&mut d, 1, kind, Down, [200.0, y]);
        send(&mut d, 1, kind, Move, [300.0, y]);
        for phase in [Down, Move, Up] {
            d.contact(Contact {
                id: 7,
                kind: Finger,
                phase,
                at: [600.0, 500.0],
                width_mm: Some(30.0),
                primary: false,
            })
            .unwrap();
        }
        send(&mut d, 1, kind, Move, [500.0, y]);
        send(&mut d, 1, kind, Up, [500.0, y]);
        assert_eq!(walls(&mut d, &doc).len(), n);
    }
}

/// REQ-08 : aucun stylet, un doigt dessine.
#[test]
fn req08_un_doigt_dessine() {
    let _g = gpu();
    let dir = Dir::new("sans-stylet");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("partition").unwrap();
    drag(&mut d, 4, Finger, [200.0, 300.0], [500.0, 300.0]);
    assert_eq!(walls(&mut d, &doc).len(), 1);
    // Geste repris par le système (appel, volet) : rien de créé, l'outil repart à neuf.
    send(&mut d, 5, Finger, Down, [200.0, 400.0]);
    send(&mut d, 5, Finger, Move, [400.0, 400.0]);
    send(&mut d, 5, Finger, Cancel, [400.0, 400.0]);
    d.key("Enter").unwrap();
    assert_eq!(walls(&mut d, &doc).len(), 1);
}

/// REQ-01, REQ-07 : la pastille de coin ouvre les métiers en arc, un métier ses outils, un outil
/// referme ; aucune cible sous 44 px, aucune ne chevauche une autre, toutes dans la vue.
#[test]
fn req01_req07_eventail() {
    let _g = gpu();
    let dir = Dir::new("eventail");
    let (mut d, _, _) = app(&dir);
    assert!(d.fan().is_empty(), "rien au bureau");
    for (size, scale) in [([800, 700], 1.0), ([1536, 1100], 2.0), ([780, 1000], 2.0)] {
        d.resize(size[0], size[1]);
        d.set_screen(Form::Tablet, scale);
        draw(&mut d);
        let hub = item(&d, &FanTarget::Hub);
        assert_eq!(d.fan().len(), 1);
        tap(&mut d, 1, Finger, hub.at);
        let trades: Vec<FanItem> = d.fan();
        let count = trades
            .iter()
            .filter(|i| matches!(i.target, FanTarget::Trade(_)))
            .count();
        assert!(count >= 8, "{count} métiers");
        check(&trades, size, scale);
        let ids: Vec<FanTarget> = trades
            .iter()
            .filter(|i| matches!(i.target, FanTarget::Trade(_)))
            .map(|i| i.target.clone())
            .collect();
        for t in ids {
            if d.fan().iter().all(|i| i.target != t) {
                touch(&mut d, Finger, &FanTarget::Hub);
            }
            touch(&mut d, Finger, &t);
            let tools = d.fan();
            assert!(
                tools.iter().any(|i| matches!(i.target, FanTarget::Tool(_))),
                "{t:?}"
            );
            let shown = tools
                .iter()
                .filter(|i| matches!(i.target, FanTarget::Tool(_)))
                .count();
            let trade = d.status().palette;
            let trade = trade.iter().find(|x| t == FanTarget::Trade(x.id.into()));
            assert_eq!(shown, trade.unwrap().tools.len(), "{t:?} à {size:?}");
            check(&tools, size, scale);
        }
        // Toucher ailleurs : l'éventail se referme et rien ne se dessine.
        let len = d.history_len();
        tap(&mut d, 1, Finger, [f64::from(size[0]) - 2.0, 2.0]);
        assert_eq!(d.fan().len(), 1);
        assert_eq!(d.history_len(), len);
    }
    let hub = item(&d, &FanTarget::Hub).at;
    tap(&mut d, 1, Finger, hub);
    touch(&mut d, Finger, &FanTarget::Trade("structure".into()));
    touch(&mut d, Pen, &FanTarget::Tool("partition".into()));
    assert_eq!(d.status().tool, "partition");
    assert_eq!(d.fan().len(), 1);
}

fn check(items: &[FanItem], [w, h]: [u32; 2], scale: f64) {
    for (n, i) in items.iter().enumerate() {
        assert!(2.0 * i.r / scale >= 44.0, "{i:?}");
        assert!(
            i.at[0] - i.r >= 0.0
                && i.at[1] - i.r >= 0.0
                && i.at[0] + i.r <= f64::from(w)
                && i.at[1] + i.r <= f64::from(h),
            "hors de la vue de {w} × {h} : {i:?}"
        );
        for o in &items[n + 1..] {
            let gap = (i.at[0] - o.at[0]).hypot(i.at[1] - o.at[1]) - i.r - o.r;
            assert!(gap >= 0.0, "{i:?}\n{o:?}");
        }
    }
}

/// REQ-02 : un appui long sur la pastille montre les quatre coins ; le coin touché est gardé.
#[test]
fn req02_coin_par_appui_long() {
    let _g = gpu();
    let dir = Dir::new("coin");
    let (mut d, _, _) = app(&dir);
    d.set_screen(Form::Tablet, 1.0);
    draw(&mut d);
    let hub = item(&d, &FanTarget::Hub).at;
    assert!(
        hub[0] < 400.0 && hub[1] > 300.0,
        "en bas à gauche : {hub:?}"
    );
    send(&mut d, 1, Finger, Down, hub);
    assert!(d.hold(1, hub).unwrap());
    send(&mut d, 1, Finger, Up, hub);
    assert_eq!(d.fan().len(), 4);
    touch(&mut d, Finger, &FanTarget::Corner(Corner::BottomRight));
    let hub = item(&d, &FanTarget::Hub).at;
    assert!(
        hub[0] > 400.0 && hub[1] > 300.0,
        "en bas à droite : {hub:?}"
    );
    let out = d.execute("ui.layout.get", json!({})).unwrap();
    assert_eq!(out["fan_corner"], "bottom_right");
    assert_eq!(out["form"], "tablet");
}

/// La souris touche aussi l'éventail, et l'image de la vue le montre.
#[test]
fn eventail_a_la_souris_et_dans_l_image() {
    let _g = gpu();
    let dir = Dir::new("souris");
    let (mut d, _, _) = app(&dir);
    d.set_screen(Form::Tablet, 1.0);
    draw(&mut d);
    let hub = item(&d, &FanTarget::Hub);
    d.pointer(Pointer::Move(hub.at)).unwrap();
    d.press(hub.at).unwrap();
    d.release(hub.at, false).unwrap();
    let first = d.fan()[0].clone();
    if let Ok(Some(img)) = d.frame() {
        let (x, y) = (first.at[0] as usize, first.at[1] as usize);
        let i = (y * img.width as usize + x) * 4;
        assert_eq!(img.rgba[i..i + 4], first.rgba);
    }
    assert!(d.fan().len() >= 9);
}

/// Contact d'un doigt large de `mm`.
fn finger(d: &mut Desktop, id: u64, phase: ContactPhase, at: [f64; 2], mm: f64, primary: bool) {
    d.contact(Contact {
        id,
        kind: Finger,
        phase,
        at,
        width_mm: Some(mm),
        primary,
    })
    .unwrap();
}

/// Outil Cloison prêt, vue dessinée.
fn ready(dir: &Dir) -> (Desktop, String) {
    let (mut d, doc, _) = app(dir);
    draw(&mut d);
    d.set_tool("partition").unwrap();
    (d, doc)
}

/// Une cloison de (200, 300) à (500, 300), outil Sélection, rien de choisi, écran de tablette.
fn one_wall(dir: &Dir, scale: f64) -> (Desktop, String) {
    let (mut d, doc) = ready(dir);
    d.set_screen(Form::Tablet, scale);
    drag(&mut d, 1, Pen, [200.0, 300.0], [500.0, 300.0]);
    draw(&mut d);
    d.set_tool("select").unwrap();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [] }))
        .unwrap();
    (d, doc)
}

fn selected(d: &mut Desktop, doc: &str) -> usize {
    let out = d.execute("selection.get", json!({ "doc": doc })).unwrap();
    out["object_ids"].as_array().unwrap().len()
}

/// Un appui long de la paume n'ouvre rien et ne coupe pas le geste du stylet.
#[test]
fn appui_long_de_la_paume() {
    let _g = gpu();
    let dir = Dir::new("paume-longue");
    let (mut d, doc) = one_wall(&dir, 1.0);
    send(&mut d, 1, Pen, Down, [150.0, 200.0]);
    send(&mut d, 1, Pen, Move, [300.0, 250.0]);
    finger(&mut d, 2, Down, [650.0, 500.0], 30.0, true);
    assert!(d.hold(2, [650.0, 500.0]).unwrap(), "menu de la paume");
    send(&mut d, 1, Pen, Move, [550.0, 400.0]);
    send(&mut d, 1, Pen, Up, [550.0, 400.0]);
    assert_eq!(selected(&mut d, &doc), 1);
    finger(&mut d, 2, Up, [650.0, 500.0], 30.0, true);
    // Sur la pastille non plus.
    let hub = item(&d, &FanTarget::Hub).at;
    send(&mut d, 1, Pen, Down, [150.0, 200.0]);
    finger(&mut d, 2, Down, hub, 30.0, true);
    assert!(d.hold(2, hub).unwrap());
    assert_eq!(d.fan().len(), 1);
}

/// Stylet maintenu jusqu'au menu : la main qui le tient ne déplace pas la vue.
#[test]
fn main_posee_apres_un_appui_long() {
    let _g = gpu();
    let dir = Dir::new("main-posee");
    let (mut d, _) = one_wall(&dir, 1.0);
    tap(&mut d, 1, Pen, [350.0, 300.0]);
    send(&mut d, 1, Pen, Down, [350.0, 300.0]);
    assert!(!d.hold(1, [350.0, 300.0]).unwrap());
    let at = d.to_screen([0.0, 0.0]).unwrap();
    drag(&mut d, 2, Finger, [600.0, 500.0], [500.0, 400.0]);
    assert_eq!(d.to_screen([0.0, 0.0]).unwrap(), at);
    send(&mut d, 1, Pen, Up, [350.0, 300.0]);
    drag(&mut d, 2, Finger, [600.0, 500.0], [500.0, 400.0]);
    assert_ne!(d.to_screen([0.0, 0.0]).unwrap(), at);
}

/// Un doigt choisit l'objet le plus proche à 14 pixels d'interface, un stylet à 6, la souris à 4.
#[test]
fn toucher_a_cote() {
    let _g = gpu();
    for scale in [1.0, 2.0] {
        let dir = Dir::new(&format!("a-cote-{scale}"));
        let (mut d, doc) = one_wall(&dir, scale);
        let wall = walls(&mut d, &doc)[0].clone();
        let half = wall["thickness"].as_f64().unwrap() / 2.0;
        let edge = d.to_screen([0.0, half]).unwrap()[1] - d.to_screen([0.0, 0.0]).unwrap()[1];
        // Point à `gap` pixels d'interface sous la cloison.
        let beside = |gap: f64| [350.0, 300.0 + edge.abs() + gap * scale];
        for (kind, gap, want) in [
            (Finger, 12.0, 1),
            (Finger, 17.0, 0),
            (Pen, 5.0, 1),
            (Pen, 12.0, 0),
        ] {
            // Rien de choisi avant : une poignée garderait la sélection.
            d.execute("selection.set", json!({ "doc": doc, "object_ids": [] }))
                .unwrap();
            tap(&mut d, 1, kind, beside(gap));
            assert_eq!(
                selected(&mut d, &doc),
                want,
                "{kind:?}, {gap} px, × {scale}"
            );
        }
        d.pointer(Pointer::Click(beside(6.0 / scale))).unwrap();
        assert_eq!(selected(&mut d, &doc), 0, "souris");
        // Menu de l'appui long : même écart, qui ne reste pas pour la souris.
        send(&mut d, 1, Pen, Down, beside(5.0));
        assert!(!d.hold(1, beside(5.0)).unwrap());
        assert!(!d.context_menu(beside(5.0)).unwrap().is_empty());
        d.execute("selection.set", json!({ "doc": doc, "object_ids": [] }))
            .unwrap();
        assert!(d.context_menu(beside(6.0 / scale)).unwrap().is_empty());
    }
}

/// Un contact qui tremble reste un toucher : il choisit, et ne déplace rien par une poignée.
#[test]
fn toucher_tremblant() {
    let _g = gpu();
    let dir = Dir::new("tremble");
    let (mut d, doc) = one_wall(&dir, 2.0);
    send(&mut d, 1, Pen, Down, [350.0, 300.0]);
    send(&mut d, 1, Pen, Move, [356.0, 301.0]);
    send(&mut d, 1, Pen, Up, [356.0, 301.0]);
    assert_eq!(selected(&mut d, &doc), 1);
    draw(&mut d);
    let (len, wall) = (d.history_len(), walls(&mut d, &doc)[0].clone());
    let end = [0, 1].map(|i| wall["end"][i].as_f64().unwrap());
    let p = d.to_screen(end).unwrap();
    send(&mut d, 1, Pen, Down, p);
    send(&mut d, 1, Pen, Move, [p[0] + 7.0, p[1] + 2.0]);
    send(&mut d, 1, Pen, Up, [p[0] + 7.0, p[1] + 2.0]);
    // Le toucher suivant non plus : la poignée n'est pas restée en main.
    tap(&mut d, 1, Pen, [600.0, 450.0]);
    assert_eq!(d.history_len(), len);
}

/// Une poignée se saisit d'un doigt à 22 pixels d'interface.
#[test]
fn poignee_au_doigt() {
    let _g = gpu();
    let dir = Dir::new("poignee");
    let (mut d, doc) = one_wall(&dir, 1.0);
    tap(&mut d, 1, Pen, [350.0, 300.0]);
    draw(&mut d);
    let (len, wall) = (d.history_len(), walls(&mut d, &doc)[0].clone());
    let end = [0, 1].map(|i| wall["end"][i].as_f64().unwrap());
    let p = d.to_screen(end).unwrap();
    drag(&mut d, 1, Pen, [p[0] + 18.0, p[1]], [p[0] + 90.0, p[1]]);
    assert_eq!(d.history_len(), len + 1);
    assert_ne!(walls(&mut d, &doc)[0]["end"], wall["end"]);
}

/// Poignée du sens d'ouverture de la porte choisie : elle change de place avec lui.
fn swing(d: &mut Desktop) -> [f64; 2] {
    draw(d);
    let handles = d.selection_handles();
    let swing = handles.iter().find(|h| h.role.as_deref() == Some("swing"));
    d.to_screen(swing.unwrap().point).unwrap()
}

/// Le sens d'une porte bascule quand le contact se lève dessus, pas dès la pose : un pincement, un
/// glissement ou une fin perdue ne touchent pas la porte.
#[test]
fn bascule_au_lever() {
    let _g = gpu();
    let dir = Dir::new("bascule");
    let (mut d, doc) = one_wall(&dir, 1.0);
    d.set_tool("door").unwrap();
    tap(&mut d, 1, Pen, [350.0, 300.0]);
    d.set_tool("select").unwrap();
    let out = d.execute("opening.list", json!({ "doc": doc })).unwrap();
    let door = out["openings"][0]["opening_id"].clone();
    let select = json!({ "doc": doc, "object_ids": [door], "mode": "replace" });
    d.execute("selection.set", select).unwrap();
    draw(&mut d);
    let p = swing(&mut d);
    let steps = d.history_len();

    // Premier doigt d'un pincement.
    let near = [p[0] + 10.0, p[1] + 10.0];
    send(&mut d, 1, Finger, Down, near);
    send(&mut d, 2, Finger, Down, [p[0] + 200.0, p[1]]);
    send(&mut d, 2, Finger, Up, [p[0] + 200.0, p[1]]);
    send(&mut d, 1, Finger, Up, near);
    // Glissement, même revenu à son départ.
    send(&mut d, 1, Finger, Down, p);
    send(&mut d, 1, Finger, Move, [p[0] + 60.0, p[1]]);
    send(&mut d, 1, Finger, Up, p);
    // Contact abandonné, puis souris relâchée ailleurs.
    send(&mut d, 1, Finger, Down, p);
    send(&mut d, 1, Finger, Cancel, p);
    d.press(p).unwrap();
    d.release([p[0] + 60.0, p[1]], false).unwrap();
    assert_eq!(d.history_len(), steps, "porte changée sans toucher franc");

    for kind in [Finger, Pen] {
        let (before, p) = (d.history_len(), swing(&mut d));
        send(&mut d, 1, kind, Down, p);
        assert_eq!(d.history_len(), before, "porte changée dès la pose");
        send(&mut d, 1, kind, Up, p);
        assert_eq!(d.history_len(), before + 1);
    }
    let (before, p) = (d.history_len(), swing(&mut d));
    d.press(p).unwrap();
    d.release(p, false).unwrap();
    assert_eq!(d.history_len(), before + 1, "clic de souris");
}

/// Points posés un à un puis Terminer, sans clavier ; un trait après un seul point repart à neuf.
#[test]
fn terminer_sans_clavier() {
    let _g = gpu();
    let dir = Dir::new("terminer");
    let (mut d, doc) = ready(&dir);
    let finish = |d: &Desktop| d.command_bar().unwrap().finish;
    assert!(!finish(&d));
    for p in [[200.0, 200.0], [500.0, 200.0], [500.0, 400.0]] {
        tap(&mut d, 1, Finger, p);
        assert!(finish(&d));
    }
    d.apply_tool().unwrap();
    assert_eq!(walls(&mut d, &doc).len(), 2);
    assert!(!finish(&d));
    // Un point seul : Terminer l'abandonne.
    tap(&mut d, 1, Finger, [100.0, 500.0]);
    d.apply_tool().unwrap();
    assert!(!finish(&d));
    assert_eq!(walls(&mut d, &doc).len(), 2);
    tap(&mut d, 1, Finger, [100.0, 500.0]);
    drag(&mut d, 1, Finger, [250.0, 520.0], [450.0, 520.0]);
    let w = walls(&mut d, &doc);
    assert_eq!(w.len(), 3);
    let start = d.to_screen([0, 1].map(|i| w[2]["start"][i].as_f64().unwrap()));
    assert!((start.unwrap()[0] - 250.0).abs() < 15.0, "{start:?}");
    assert!(!finish(&d));
}

/// Trait revenu à son départ, levé hors de la vue, ou paume qui s'élargit : rien n'est créé.
#[test]
fn traits_abandonnes() {
    let _g = gpu();
    let dir = Dir::new("abandons");
    let (mut d, doc) = ready(&dir);
    drag(&mut d, 1, Finger, [200.0, 300.0], [240.0, 300.0]);
    let kept = walls(&mut d, &doc).len();
    assert_eq!(kept, 1);
    send(&mut d, 1, Finger, Down, [200.0, 400.0]);
    send(&mut d, 1, Finger, Move, [230.0, 400.0]);
    send(&mut d, 1, Finger, Up, [201.0, 400.0]);
    send(&mut d, 1, Finger, Down, [200.0, 400.0]);
    send(&mut d, 1, Finger, Move, [100.0, 400.0]);
    send(&mut d, 1, Finger, Up, [-60.0, -40.0]);
    finger(&mut d, 1, Down, [600.0, 500.0], 10.0, true);
    finger(&mut d, 1, Move, [630.0, 506.0], 35.0, true);
    finger(&mut d, 1, Up, [660.0, 506.0], 35.0, true);
    d.key("Enter").unwrap();
    assert_eq!(walls(&mut d, &doc).len(), kept);
}

/// La fin d'un contact s'est perdue : le premier doigt suivant repart à neuf.
#[test]
fn doigt_perdu() {
    let _g = gpu();
    let dir = Dir::new("perdu");
    let (mut d, doc) = ready(&dir);
    finger(&mut d, 1, Down, [200.0, 300.0], 8.0, true);
    finger(&mut d, 1, Move, [260.0, 300.0], 8.0, true);
    finger(&mut d, 2, Down, [200.0, 400.0], 8.0, true);
    finger(&mut d, 2, Move, [300.0, 400.0], 8.0, true);
    finger(&mut d, 2, Up, [400.0, 400.0], 8.0, true);
    assert_eq!(walls(&mut d, &doc).len(), 1);
}

/// Une cote : le trait donne ce qu'elle mesure, le toucher suivant la place.
#[test]
fn cote_au_trait() {
    let _g = gpu();
    let dir = Dir::new("cote");
    let (mut d, _) = one_wall(&dir, 1.0);
    d.set_tool("dimension").unwrap();
    let len = d.history_len();
    drag(&mut d, 1, Pen, [200.0, 300.0], [500.0, 300.0]);
    assert_eq!(d.history_len(), len);
    tap(&mut d, 1, Pen, [350.0, 240.0]);
    assert_eq!(d.history_len(), len + 1);
}

// --- S14.16 : outil Croquis ----------------------------------------------------------------------

/// Trait tremblé de `a` à `b`, en pixels, au stylet.
fn sketch(d: &mut Desktop, a: [f64; 2], b: [f64; 2]) {
    send(d, 1, Pen, Down, a);
    for k in 1..=20 {
        let t = f64::from(k) / 20.0;
        let shake = 1.5 * f64::from(k).sin();
        let p = [
            a[0] + (b[0] - a[0]) * t - shake,
            a[1] + (b[1] - a[1]) * t + shake,
        ];
        send(d, 1, Pen, Move, p);
    }
    send(d, 1, Pen, Up, b);
}

/// Dernier appel gardé dans l'historique du projet.
fn last(d: &mut Desktop, doc: &str) -> Value {
    let out = d.execute("history.list", json!({ "doc": doc })).unwrap();
    let list = out["operations"].as_array().or(out["entries"].as_array());
    list.and_then(|l| l.last()).cloned().unwrap_or(out)
}

/// S14.16/REQ-06 : la proposition est montrée sans rien créer, puis Valider crée ce mur-là.
#[test]
fn croquis_req06_valider() {
    let _g = gpu();
    let dir = Dir::new("croquis");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("sketch").unwrap();
    let len = d.history_len();
    assert_eq!(
        d.command_bar().unwrap().hint.as_deref(),
        Some("sketch-hint-draw")
    );
    sketch(&mut d, [200.0, 300.0], [500.0, 306.0]);
    draw(&mut d);
    let bar = d.command_bar().unwrap();
    let shown = d.status().drawing_length.unwrap();
    assert!(bar.length.is_some() && bar.drawing, "{bar:?}");
    assert_eq!(bar.hint.as_deref(), Some("sketch-hint-check"));
    assert!((shown / 10.0).fract().abs() < 1e-9, "{shown}");
    assert_eq!(d.history_len(), len);
    d.apply_tool().unwrap();
    let w = walls(&mut d, &doc);
    assert_eq!(w.len(), 1);
    let at = |end: &str, i: usize| w[0][end][i].as_f64().unwrap();
    assert!((at("end", 0) - at("start", 0) - shown).abs() < 1e-6);
    assert_eq!(at("end", 1), at("start", 1));
    assert_eq!(d.history_len(), len + 1);
    assert!(last(&mut d, &doc).to_string().contains("wall.create"));
    // L'outil reste en main, prêt pour le trait suivant, accroché au mur posé.
    assert_eq!(d.status().tool, "sketch");
    assert!(d.command_bar().unwrap().length.is_none());
    sketch(&mut d, [502.0, 305.0], [504.0, 450.0]);
    d.key("Enter").unwrap();
    let w = walls(&mut d, &doc);
    assert_eq!(w.len(), 2);
    assert_eq!(w[1]["start"], w[0]["end"]);
}

/// La longueur, dans l'unité du projet (cm), se corrige avant de valider ; l'extrémité accrochée reste en place.
#[test]
fn croquis_longueur_corrigee() {
    let _g = gpu();
    let dir = Dir::new("croquis-longueur");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("sketch").unwrap();
    assert!(d.type_length("300").is_err());
    sketch(&mut d, [200.0, 300.0], [400.0, 300.0]);
    d.type_length("257").unwrap();
    assert!(d.type_length("abc").is_err());
    // Changer mur en cloison garde le trait et la longueur tapée.
    d.set_tool_param("kind", json!("partition")).unwrap();
    assert_eq!(d.status().drawing_length, Some(2570.0));
    d.key("Enter").unwrap();
    // Tracé vers la cloison : son bout reste accroché.
    sketch(&mut d, [200.0, 480.0], [200.0, 303.0]);
    d.type_length("100").unwrap();
    d.key("Enter").unwrap();
    let w = walls(&mut d, &doc);
    assert_eq!(w.len(), 2, "{w:?}");
    let len = |w: &Value| {
        let v = |e: &str, i: usize| w[e][i].as_f64().unwrap();
        (v("end", 0) - v("start", 0)).hypot(v("end", 1) - v("start", 1))
    };
    assert!((len(&w[0]) - 2570.0).abs() < 1e-6);
    assert!((len(&w[1]) - 1000.0).abs() < 1e-6);
    assert_eq!(w[1]["end"], w[0]["start"]);
}

/// S14.16/REQ-07 : Refaire efface le trait et la proposition ; un trait non reconnu ne laisse rien.
#[test]
fn croquis_req07_refaire() {
    let _g = gpu();
    let dir = Dir::new("croquis-refaire");
    let (mut d, doc, _) = app(&dir);
    draw(&mut d);
    d.set_tool("sketch").unwrap();
    let len = d.history_len();
    let empty = |d: &Desktop| match d.tool() {
        plancraft_desktop::Tool::Sketch(t) => !t.started() && t.stroke().is_empty(),
        _ => false,
    };
    // À la souris aussi.
    d.press([200.0, 300.0]).unwrap();
    for x in [260.0, 340.0, 420.0] {
        d.pointer(Pointer::Move([x, 301.0])).unwrap();
    }
    d.release([420.0, 301.0], false).unwrap();
    assert!(!empty(&d));
    d.key("Escape").unwrap();
    assert!(empty(&d));
    // Un appui, un trait refusé, un trait interrompu par un deuxième doigt.
    tap(&mut d, 1, Pen, [300.0, 300.0]);
    assert!(empty(&d));
    d.press([200.0, 300.0]).unwrap();
    for p in [[400.0, 300.0], [400.0, 450.0]] {
        d.pointer(Pointer::Move(p)).unwrap();
    }
    let e = d.release([200.0, 450.0], false).unwrap_err();
    assert_eq!(e.code, "not_recognized");
    assert!(empty(&d));
    assert_eq!(d.history_len(), len);
    assert!(walls(&mut d, &doc).is_empty());
    // Plus rien à refaire : Échap rend la main à Sélection.
    d.key("Escape").unwrap();
    assert_eq!(d.status().tool, "select");
}

fn proposed(d: &Desktop) -> bool {
    d.command_bar().unwrap().length.is_some()
}

/// Outil Croquis en main, vue dessinée.
fn sketching(dir: &Dir) -> (Desktop, String, Value) {
    let (mut d, doc, level) = app(dir);
    draw(&mut d);
    d.set_tool("sketch").unwrap();
    (d, doc, level)
}

/// Un toucher, un pincement ou un trait abandonné laissent la proposition ; un trait la remplace.
#[test]
fn croquis_proposition_gardee() {
    let _g = gpu();
    let dir = Dir::new("croquis-garde");
    let (mut d, doc, _) = sketching(&dir);
    drag(&mut d, 1, Finger, [200.0, 300.0], [500.0, 304.0]);
    let length = d.command_bar().unwrap().length;
    assert!(length.is_some());
    tap(&mut d, 1, Finger, [600.0, 500.0]);
    assert_eq!(d.command_bar().unwrap().length, length, "toucher");
    // Premier doigt déjà parti avant que le deuxième se pose.
    for start in [[300.0, 400.0], [330.0, 400.0]] {
        send(&mut d, 1, Finger, Down, [300.0, 400.0]);
        send(&mut d, 1, Finger, Move, start);
        send(&mut d, 2, Finger, Down, [420.0, 400.0]);
        send(&mut d, 2, Finger, Move, [470.0, 400.0]);
        send(&mut d, 1, Finger, Up, start);
        send(&mut d, 2, Finger, Up, [470.0, 400.0]);
        assert_eq!(d.command_bar().unwrap().length, length, "pincement");
    }
    // Souris lâchée hors de la vue : pas une proposition, et celle d'avant reste.
    d.press([200.0, 400.0]).unwrap();
    d.pointer(Pointer::Move([400.0, 400.0])).unwrap();
    assert!(!proposed(&d), "le trait en cours cache la proposition");
    d.release([-30.0, 400.0], false).unwrap();
    assert_eq!(d.command_bar().unwrap().length, length, "hors de la vue");
    drag(&mut d, 1, Finger, [200.0, 400.0], [350.0, 402.0]);
    assert!(proposed(&d) && d.command_bar().unwrap().length != length);
    d.apply_tool().unwrap();
    assert_eq!(walls(&mut d, &doc).len(), 1);
}

/// La proposition ne vaut que pour son niveau.
#[test]
fn croquis_niveau_change() {
    let _g = gpu();
    let dir = Dir::new("croquis-niveau");
    let (mut d, doc, ground) = sketching(&dir);
    let level = json!({ "doc": doc, "name": "Étage", "kind": "storey", "elevation": 3000.0, "storey_height": 2500.0,
        "floor_thickness": 200.0 });
    let upper = d.execute("level.create", level).unwrap()["level_id"].clone();
    let show = |d: &mut Desktop, level: &Value| {
        let input = json!({ "doc": doc, "view_id": "plan", "level_id": level });
        d.execute("view.show_level", input).unwrap();
    };
    show(&mut d, &ground);
    sketch(&mut d, [200.0, 300.0], [500.0, 304.0]);
    assert!(proposed(&d));
    show(&mut d, &upper);
    assert!(!proposed(&d));
    d.apply_tool().unwrap();
    show(&mut d, &ground);
    assert!(walls(&mut d, &doc).is_empty() && !proposed(&d));
}

/// Mur d'appui annulé : la proposition ne garde pas l'accroche à un mur disparu. Mur déjà là :
/// la barre le dit.
#[test]
fn croquis_mur_d_appui_et_doublon() {
    let _g = gpu();
    let dir = Dir::new("croquis-appui");
    let (mut d, doc, _) = sketching(&dir);
    sketch(&mut d, [200.0, 300.0], [500.0, 304.0]);
    assert!(!d.command_bar().unwrap().warning);
    d.apply_tool().unwrap();
    let end = walls(&mut d, &doc)[0]["end"].clone();
    // À 5 px du bout du premier mur.
    sketch(&mut d, [503.0, 306.0], [505.0, 450.0]);
    let start = |d: &Desktop| match d.tool() {
        plancraft_desktop::Tool::Sketch(t) => json!(t.segment().unwrap()[0]),
        _ => panic!("outil lâché"),
    };
    assert_eq!(start(&d), end);
    d.undo().unwrap();
    assert!(proposed(&d));
    assert_ne!(start(&d), end);
    d.redo().unwrap();
    d.key("Escape").unwrap();
    sketch(&mut d, [220.0, 301.0], [470.0, 303.0]);
    let bar = d.command_bar().unwrap();
    assert!(bar.warning && bar.note.is_some(), "{bar:?}");
    d.apply_tool().unwrap();
    assert_eq!(walls(&mut d, &doc).len(), 2, "prévenu, pas empêché");
}

/// L'aimant de la barre est le réglage d'angle du projet (F10) : la proposition suit.
#[test]
fn croquis_aimant() {
    let _g = gpu();
    let dir = Dir::new("croquis-aimant");
    let (mut d, _, _) = sketching(&dir);
    let heading = |d: &Desktop| match d.tool() {
        plancraft_desktop::Tool::Sketch(t) => {
            let [a, b] = t.segment().unwrap();
            (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees()
        }
        _ => panic!("outil lâché"),
    };
    assert_eq!(d.command_bar().unwrap().angles, Some(true));
    // 10° au-dessus de l'horizontale : 15° aimanté.
    drag(&mut d, 1, Pen, [200.0, 400.0], [500.0, 347.1]);
    assert!((heading(&d) - 15.0).abs() < 1e-3, "{}", heading(&d));
    d.key("F10").unwrap();
    assert_eq!(d.command_bar().unwrap().angles, Some(false));
    assert!((heading(&d) - 10.0).abs() < 0.2, "{}", heading(&d));
    d.key("F10").unwrap();
    assert!((heading(&d) - 15.0).abs() < 1e-3);
    // Alt : suspendu pour ce trait.
    d.set_snap_suspended(true);
    drag(&mut d, 1, Pen, [200.0, 400.0], [500.0, 347.1]);
    assert!((heading(&d) - 10.0).abs() < 0.2, "{}", heading(&d));
    d.set_snap_suspended(false);
    d.set_tool("wall").unwrap();
    assert_eq!(d.command_bar().unwrap().angles, None);
}

/// S14.18/REQ-06 : au téléphone, un doigt déplace la vue, sauf parti de la poignée d'un objet
/// choisi.
#[test]
fn telephone_poignee_au_doigt() {
    let _g = gpu();
    let dir = Dir::new("telephone-poignee");
    // Mur tracé au doigt : après un stylet, le doigt ne fait plus que déplacer la vue.
    let (mut d, doc) = ready(&dir);
    d.set_screen(Form::Phone, 1.0);
    drag(&mut d, 1, Finger, [200.0, 300.0], [500.0, 300.0]);
    draw(&mut d);
    d.set_tool("select").unwrap();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [] }))
        .unwrap();
    tap(&mut d, 1, Finger, [350.0, 300.0]);
    assert_eq!(selected(&mut d, &doc), 1);
    draw(&mut d);
    let (len, wall) = (d.history_len(), walls(&mut d, &doc)[0].clone());
    let end = [0, 1].map(|i| wall["end"][i].as_f64().unwrap());
    let p = d.to_screen(end).unwrap();
    drag(&mut d, 1, Finger, [p[0] + 10.0, p[1]], [p[0] + 90.0, p[1]]);
    assert_eq!(d.history_len(), len + 1);
    let moved = walls(&mut d, &doc)[0]["end"].clone();
    assert_ne!(moved, wall["end"]);
    draw(&mut d);
    let before = d.to_screen(end).unwrap();
    drag(&mut d, 1, Finger, [350.0, 500.0], [400.0, 520.0]);
    assert_eq!(d.history_len(), len + 1);
    assert_ne!(d.to_screen(end).unwrap(), before);
}
