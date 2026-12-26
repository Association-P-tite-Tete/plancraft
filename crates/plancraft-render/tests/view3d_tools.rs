//! S24.24 : toit, niveaux, coupe et soleil de la vue 3D, sur la maison d'exemple.

mod gpu;

use std::sync::Arc;

use plancraft_commands::view3d::{view3d, View3d};
use plancraft_commands::{Registry, SystemEnv, Workspace};
use plancraft_geom::view3d::{Camera3, P3};
use plancraft_model::{Level, Project};
use plancraft_render::Image;
use serde_json::{json, Value};

const VP: [u32; 2] = [480, 320];

macro_rules! renderer {
    () => {
        match gpu::open(plancraft_render::Adapter::Auto) {
            Some(r) => r,
            None => return,
        }
    };
}

struct House {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl House {
    fn new() -> Self {
        let reg = plancraft_render::command::registry();
        let mut ws = Workspace::new(Arc::new(SystemEnv::default()));
        let out = reg.execute("sample.open", json!({"sample": "townhouse"}), &mut ws);
        let doc = out.unwrap().output["doc"].as_str().unwrap().to_owned();
        Self { reg, ws, doc }
    }
    fn run(
        &mut self,
        name: &str,
        mut input: Value,
    ) -> Result<Value, plancraft_commands::CommandError> {
        input["doc"] = json!(self.doc);
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn mode(&mut self, input: Value) -> View3d {
        self.run("view.3d.mode", input).unwrap();
        self.view()
    }
    fn view(&self) -> View3d {
        view3d(&self.ws, &self.doc, "3d").unwrap().clone()
    }
    fn project(&self) -> Project {
        self.ws.docs[&self.doc].project.clone()
    }
    fn history(&mut self) -> usize {
        let h = self.run("history.list", json!({})).unwrap();
        h["total"].as_u64().unwrap() as usize
    }
}

/// Dernier niveau qui porte un toit, et une pièce de ce niveau : son centre.
fn upper(p: &Project) -> &Level {
    let under_roof = p.levels.iter().filter(|l| !l.roofs.is_empty());
    under_roof
        .max_by(|a, b| a.elevation.total_cmp(&b.elevation))
        .unwrap()
}

/// Vue de dessus, centrée sur le projet.
fn top(view: &View3d, p: &Project) -> Camera3 {
    let c = view.camera(p).target;
    Camera3 {
        position: [c[0], c[1] - 10.0, c[2] + 22_000.0],
        target: c,
        fov_deg: 50.0,
    }
}

fn hits(
    r: &mut plancraft_render::PlanRenderer,
    p: &Project,
    v: &View3d,
    cam: &Camera3,
) -> Vec<(String, P3)> {
    let mut out = Vec::new();
    for x in (0..VP[0]).step_by(12) {
        for y in (0..VP[1]).step_by(12) {
            if let Some((_, cat, at)) = r.pick_3d(p, v, cam, VP, [f64::from(x), f64::from(y)]) {
                out.push((cat.to_owned(), at));
            }
        }
    }
    out
}

fn differs(a: &Image, b: &Image) -> f64 {
    let n = a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4));
    let d = n
        .filter(|(x, y)| (0..3).any(|k| x[k].abs_diff(y[k]) > 12))
        .count();
    d as f64 / f64::from(a.width * a.height)
}

/// Images écrites pour les regarder : `PLANCRAFT_VIEW3D_DIR=…`.
fn save(name: &str, img: &Image) {
    if let Ok(dir) = std::env::var("PLANCRAFT_VIEW3D_DIR") {
        std::fs::write(format!("{dir}/{name}.png"), img.to_png()).unwrap();
    }
}

/// REQ-02, REQ-10 : toit éteint, l'étage se voit du dessus ; « Tout » rend l'image de départ.
#[test]
fn req02_req10_toit_eteint_puis_tout_revoir() {
    let mut h = House::new();
    let mut r = renderer!();
    let start = h.view();
    let p = h.project();
    let before = r.render_3d(&p, &start, VP);
    save("depart", &before);
    let cam = top(&start, &p);
    assert!(hits(&mut r, &p, &start, &cam)
        .iter()
        .any(|(c, _)| c == "roof"));

    let off = h.mode(json!({"show_roof": false}));
    assert_eq!(off.camera(&p), start.camera(&p), "caméra gardée");
    let seen = hits(&mut r, &p, &off, &cam);
    assert!(seen.iter().all(|(c, _)| c != "roof"));
    let floor = upper(&p).elevation;
    assert!(seen
        .iter()
        .any(|(c, at)| c == "floor" || (c == "slab" && at[2] >= floor - 50.0)));
    save("sans-toit", &r.render_3d(&p, &off, VP));
    save(
        "sans-toit-dessus",
        &r.render_3d_with(&p, &off, &cam, VP, true),
    );

    h.mode(json!({"cut_height_mm": floor + 1200.0}));
    let all = json!({"show_roof": true, "visible_levels": null, "cut_height_mm": null});
    let back = h.mode(all);
    assert_eq!(back, start);
    assert_eq!(r.render_3d(&p, &back, VP).rgba, before.rgba);
}

/// REQ-03 : le rez-de-chaussée seul, ni étage ni toit, sans que la caméra bouge.
#[test]
fn req03_un_seul_niveau() {
    let mut h = House::new();
    let mut r = renderer!();
    let p = h.project();
    let cam = h.view().camera(&p);
    let ground = p
        .levels
        .iter()
        .min_by(|a, b| a.elevation.abs().total_cmp(&b.elevation.abs()));
    let ground = ground.unwrap();
    let v = h.mode(json!({"visible_levels": [ground.id]}));
    assert_eq!(v.camera(&p), cam);
    let shown = r.scene_3d(&p, &v);
    let parts = shown.parts.iter().filter(|p| !p.object_id.is_nil());
    assert!(parts.into_iter().all(|x| x.level_id == ground.id));
    save("rdc", &r.render_3d(&p, &v, VP));
}

/// REQ-04 : rien ne dépasse la coupe, ni à l'image ni au clic ; les murs se voient coupés.
#[test]
fn req04_coupe_horizontale() {
    let mut h = House::new();
    let mut r = renderer!();
    let p = h.project();
    let whole = h.view();
    let z = upper(&p).elevation + 1200.0;
    let v = h.mode(json!({"cut_height_mm": z}));
    let cam = top(&whole, &p);
    let seen = hits(&mut r, &p, &v, &cam);
    assert!(!seen.is_empty() && seen.iter().all(|(_, at)| at[2] <= z + 1.0));
    let img = r.render_3d(&p, &v, VP);
    save("coupe", &img);
    save("coupe-dessus", &r.render_3d_with(&p, &v, &cam, VP, true));
    // Même scène que sans coupe : la maison n'est pas recalculée.
    let scenes = r.scenes_3d;
    let mut lower = v.clone();
    lower.cut_height_mm = Some(z - 600.0);
    let other = r.render_3d(&p, &lower, VP);
    assert_eq!(r.scenes_3d, scenes);
    assert!(differs(&img, &other) > 0.005);
    // Refus : valeur qui n'est pas un nombre.
    let e = h.run("view.3d.mode", json!({"cut_height_mm": "haut"}));
    assert_eq!(e.unwrap_err().code, "invalid_input");
}

/// REQ-06, REQ-07 : l'aperçu déplace les ombres sans écrire ; `sun.set` écrit une fois.
#[test]
fn req06_req07_soleil_en_apercu() {
    let mut h = House::new();
    let mut r = renderer!();
    h.run("site.set_location", json!({"lat": 47.32, "lon": 5.04}))
        .unwrap();
    h.run("sun.set", json!({"datetime": "2026-06-21T08:00"}))
        .unwrap();
    let p = h.project();
    let before = h.history();
    let morning = r.render_3d(&p, &h.view(), VP);
    let scenes = r.scenes_3d;
    let mut last = morning.clone();
    for hour in 9..=18 {
        let v = h.mode(json!({"sun_preview": format!("2026-06-21T{hour:02}:00")}));
        last = r.render_3d(&p, &v, VP);
    }
    let v = h.mode(json!({"sun_preview": "2026-06-21T19:15"}));
    let evening = r.render_3d(&p, &v, VP);
    save("matin", &morning);
    save("soir", &evening);
    assert!(differs(&morning, &evening) > 0.05 && differs(&last, &evening) > 0.0);
    assert_eq!(h.project(), p, "rien n'est écrit pendant le glisser");
    h.run("sun.set", json!({"datetime": "2026-06-21T19:15"}))
        .unwrap();
    let v = h.mode(json!({"sun_preview": null}));
    assert_eq!(h.history(), before + 1);
    assert_eq!(r.render_3d(&h.project(), &v, VP).rgba, evening.rgba);
    // Le modèle n'est pas recalculé quand l'heure change.
    assert_eq!(r.scenes_3d, scenes);
    // Ombres éteintes.
    let v = h.mode(json!({"shadows": false}));
    assert!(differs(&r.render_3d(&h.project(), &v, VP), &evening) > 0.02);
}

/// REQ-08 : sans lieu, l'aperçu est refusé et rien ne change.
#[test]
fn req08_lieu_inconnu() {
    let mut h = House::new();
    let doc = h
        .reg
        .execute("project.new", json!({"name": "Neuf"}), &mut h.ws);
    h.doc = doc.unwrap().output["doc"].as_str().unwrap().to_owned();
    let before = h.view();
    let e = h.run(
        "view.3d.mode",
        json!({"sun_preview": "2026-06-21T12:00", "show_roof": false}),
    );
    assert_eq!(e.unwrap_err().code, "location_missing");
    assert_eq!(h.view(), before);
}

/// REQ-04 : le curseur de coupe monte jusqu'au faîtage, pas seulement au haut des murs.
#[test]
fn req04_course_de_la_coupe_jusqu_au_faitage() {
    let mut h = House::new();
    let state = h.run("view.3d.get", json!({})).unwrap();
    let ridge = plancraft_geom::elevation::roof_heights(&h.project())
        .iter()
        .fold(f64::MIN, |z, r| z.max(r.1));
    let top = state["height_range"][1].as_f64().unwrap();
    assert!(top >= ridge && top < ridge + 50.0, "{top} {ridge}");
}

/// REQ-05 : la visite de la maison d'exemple part dans une pièce, le regard dégagé.
#[test]
fn req05_visite_part_dans_la_grande_piece() {
    let mut h = House::new();
    h.run("view.3d.mode", json!({ "mode": "walk" })).unwrap();
    let state = h.run("view.3d.get", json!({})).unwrap();
    let at = [0, 1].map(|i| state["position"][i].as_f64().unwrap());
    let p = h.project();
    let level = p
        .levels
        .iter()
        .min_by(|a, b| a.elevation.abs().total_cmp(&b.elevation.abs()))
        .unwrap();
    let room = level
        .rooms
        .iter()
        .find(|r| plancraft_geom::label::signed_distance(&r.polygon, at) > 0.0);
    let area = |r: &plancraft_model::Room| plancraft_geom::slabs::area(&r.polygon);
    let largest = level.rooms.iter().map(area).fold(0.0, f64::max);
    assert_eq!(room.map(area), Some(largest));
    let step = h.run("view.3d.walk", json!({ "forward": 2000 })).unwrap();
    assert_eq!(step["blocked"], false);
}

/// En visite, un mur peint rend le mur, pas l'identifiant de sa zone de revêtement.
#[test]
fn un_mur_peint_rend_son_mur() {
    let mut h = House::new();
    let v = h.mode(json!({ "mode": "walk" }));
    let p = h.project();
    let scene = plancraft_render::model3d::scene_3d(&p, &v);
    let start = v.camera(&p);
    let [x, y, z] = start.position;
    let mut painted = 0;
    // Tourner sur place.
    for a in (0..4).map(|k| f64::from(k * 90).to_radians()) {
        let cam = Camera3 {
            target: [x + 1000.0 * a.cos(), y + 1000.0 * a.sin(), z],
            ..start
        };
        for px in (40..VP[0]).step_by(80).map(|px| [f64::from(px), 160.0]) {
            let hit = plancraft_render::view3d::pick(&scene, &v, &cam, VP, px);
            if let Some((id, "finish_zone", _)) = hit {
                painted += 1;
                let mut walls = p.levels.iter().flat_map(|l| &l.walls);
                assert!(walls.any(|w| w.id == id));
            }
        }
    }
    assert!(painted > 0, "aucun mur peint touché");
}

fn mean(img: &Image) -> f64 {
    let sum: u64 = img
        .rgba
        .chunks_exact(4)
        .map(|c| u64::from(c[0]) + u64::from(c[1]) + u64::from(c[2]))
        .sum();
    sum as f64 / f64::from(img.width * img.height * 3)
}

/// En visite, la pièce est éclairée ; une vue prise de dehors ne change pas.
#[test]
fn interieur_eclaire_en_visite() {
    use plancraft_render::sunlight::indoors;
    let mut r = renderer!();
    let mut h = House::new();
    let p = h.project();
    let outside = h.view();
    assert_eq!(indoors(&p, &outside, &outside.camera(&p)), 0.0);
    save("dehors", &r.render_3d(&p, &outside, VP));
    let v = h.mode(json!({ "mode": "walk" }));
    let cam = v.camera(&p);
    assert_eq!(indoors(&p, &v, &cam), 1.0);
    let inside = r.render_3d(&p, &v, VP);
    save("visite", &inside);
    assert!(mean(&inside) > 135.0, "{}", mean(&inside));
    // Niveau masqué, ou caméra au-dessus du plafond : dehors.
    let hidden = View3d {
        visible_levels: Some(Vec::new()),
        ..v.clone()
    };
    assert_eq!(indoors(&p, &hidden, &cam), 0.0);
    let mut above = cam;
    above.position[2] += 50_000.0;
    assert_eq!(indoors(&p, &v, &above), 0.0);
    // Au soleil sous une coupe : l'appoint ne brûle pas les sols et les plans de travail.
    let z = cam.position[2] + 300.0;
    let v = h.mode(json!({ "cut_height_mm": z }));
    let cut = r.render_3d(&p, &v, VP);
    save("visite-coupe", &cut);
    let white = |c: &&[u8]| c[..3] == [255, 255, 255];
    let burnt = cut.rgba.chunks_exact(4).filter(white).count() as f64;
    let share = burnt / f64::from(VP[0] * VP[1]);
    assert!(share < 0.02, "blanc pur : {share}");
}

/// L'éclairage tient sur le seuil des portes et baisse sans saut en sortant.
#[test]
fn eclairage_tenu_au_seuil_des_portes() {
    use plancraft_render::sunlight::indoors;
    let h = House::new();
    let (p, v) = (h.project(), h.view());
    let mut doors = 0;
    for l in p.levels.iter().filter(|l| !l.rooms.is_empty()) {
        let all = l
            .walls
            .iter()
            .flat_map(|w| w.openings.iter().map(move |o| (w, o)));
        for (w, o) in all {
            let d = [w.end[0] - w.start[0], w.end[1] - w.start[1]];
            let len = d[0].hypot(d[1]);
            let u = [d[0] / len, d[1] / len];
            let s = o.offset + o.width / 2.0;
            let point = |side: f64| {
                [
                    w.start[0] + u[0] * s - u[1] * side,
                    w.start[1] + u[1] * s + u[0] * side,
                ]
            };
            let lit = |side: f64| {
                let [x, y] = point(side);
                let at = [x, y, l.elevation + 1600.0];
                let cam = Camera3 {
                    position: at,
                    target: [at[0] + 1000.0, at[1], at[2]],
                    fov_deg: 60.0,
                };
                indoors(&p, &v, &cam)
            };
            // Baie qui donne sur une pièce, d'un côté au moins.
            let near = w.thickness + 100.0;
            let room = |side| {
                let mut rooms = l.rooms.iter();
                rooms.any(|r| plancraft_geom::ceiling::contains(&r.polygon, point(side)))
            };
            if !room(near) && !room(-near) {
                continue;
            }
            doors += 1;
            assert_eq!(lit(0.0), 1.0, "{}", l.name);
            for i in -400..400 {
                let (a, b) = (lit(f64::from(i) * 10.0), lit(f64::from(i + 1) * 10.0));
                assert!((a - b).abs() < 0.02, "saut à {i} : {a} {b}");
            }
        }
    }
    assert!(doors > 10, "{doors}");
}

/// Une cave montrée seule n'est pas cachée par le terrain ; avec le rez-de-chaussée, il reste.
#[test]
fn cave_seule_sans_terrain() {
    let mut h = House::new();
    let p = h.project();
    let by = |z: &dyn Fn(f64) -> bool| p.levels.iter().find(|l| z(l.elevation)).unwrap().id;
    let (cellar, ground) = (by(&|z| z < -1000.0), by(&|z| z.abs() < 1.0));
    let mut soil = |ids: Vec<plancraft_model::ProjectId>| {
        let v = h.mode(json!({ "visible_levels": ids }));
        let s = plancraft_render::model3d::scene_3d(&p, &v);
        s.parts.iter().any(|q| q.category == "ground")
    };
    assert!(!soil(vec![cellar]));
    assert!(soil(vec![cellar, ground]));
    assert!(soil(vec![ground]));
    // Un toit bas dont le niveau est sous zéro reste posé sur le terrain.
    let low: Vec<_> = p
        .levels
        .iter()
        .filter(|l| l.elevation < 0.0 && !l.roofs.is_empty())
        .collect();
    assert_eq!(low.len(), 2, "véranda et buanderie");
    for l in &low {
        assert!(soil(vec![l.id]), "{}", l.name);
    }
    // De même son toit éteint, ou une dalle seule au rez-de-chaussée d'un projet neuf.
    let drawn = |p: &Project, v: &View3d| {
        let s = plancraft_render::model3d::scene_3d(p, v);
        let ground = s.parts.iter().any(|q| q.category == "ground");
        (s.parts.len(), ground)
    };
    for l in &low {
        let v = h.mode(json!({ "visible_levels": [l.id], "show_roof": false }));
        assert!(drawn(&p, &v).1, "{} sans toit", l.name);
    }
    let now = p.created_at.clone();
    let mut new = Project::new(p.id, ground, "Neuf", "FR", None, now);
    let house = p.levels.iter().find(|l| l.id == ground).unwrap();
    new.levels[0].slabs = house.slabs.clone();
    let (parts, terrain) = drawn(&new, &View3d::default());
    assert!(parts > 1 && terrain, "dalle seule : {parts} morceaux");
    if let Some(mut r) = gpu::open(plancraft_render::Adapter::Auto) {
        let v = h.mode(json!({ "visible_levels": [cellar] }));
        save("cave", &r.render_3d(&p, &v, VP));
    }
}
