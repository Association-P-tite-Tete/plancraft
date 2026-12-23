//! Tests de rendu de la story S11.1 : scène vectorielle d'une feuille (même code pour l'écran et
//! l'export) et image d'une feuille.
//!
//! Les rendus passent par `gpu::open` (un seul rendu à la fois par binaire, voir
//! tests/gpu/mod.rs) ; les contrôles de la scène vectorielle ne demandent pas de GPU.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::{ProjectId, Sheet};
use plancraft_render::command::registry;
use plancraft_render::sheet::{clip_polygon, clip_polyline, render_sheet, sheet_scene};
use plancraft_render::{Adapter, Image, Scene};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn id(v: &Value) -> String {
        v.as_str().unwrap().to_owned()
    }

    fn wall(&mut self, points: Value) -> Vec<ProjectId> {
        let l = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": l, "points": points, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().parse().unwrap())
            .collect()
    }

    /// Vue enregistrée du rez-de-chaussée, à l'échelle donnée, cadrage large.
    fn plan_view(&mut self, scale: &str) -> String {
        let l = self.level.clone();
        Self::id(
            &self.ok(
                "view.save",
                json!({"name": format!("Plan {scale}"), "level_id": l, "scale": scale, "bbox": [-20000, -20000, 40000, 40000]}),
            )["view_id"],
        )
    }

    fn sheet(&mut self, format: &str, orientation: &str) -> String {
        Self::id(
            &self.ok(
                "sheet.create",
                json!({"name": "Planche", "format": format, "orientation": orientation}),
            )["sheet_id"],
        )
    }

    fn get_sheet(&self, id: &str) -> Sheet {
        let id: ProjectId = id.parse().unwrap();
        self.ws.docs[&self.doc]
            .project
            .sheets
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .clone()
    }

    fn scene(&self, id: &str) -> Scene {
        let p = &self.ws.docs[&self.doc].project;
        sheet_scene(p, &self.get_sheet(id)).unwrap()
    }
}

/// Étendue `[xmin, ymin, xmax, ymax]` des éléments d'un objet sur la feuille.
fn extent(scene: &Scene, object: ProjectId) -> [f64; 4] {
    plancraft_render::scene::bbox(
        scene
            .items
            .iter()
            .filter(|it| it.object_id == object)
            .flat_map(|it| it.shape.points().iter()),
    )
}

fn inside(scene: &Scene, r: [f64; 4]) -> bool {
    scene
        .items
        .iter()
        .filter(|it| it.category != plancraft_render::sheet::FRAME_CATEGORY)
        .flat_map(|it| {
            it.shape
                .points()
                .iter()
                .chain(it.layers.iter().flat_map(|l| l.polygon.iter()))
        })
        .all(|p| {
            p[0] >= r[0] - 1e-6 && p[0] <= r[2] + 1e-6 && p[1] >= r[1] - 1e-6 && p[1] <= r[3] + 1e-6
        })
}

#[test]
fn rognage_polygone_et_ligne() {
    let r = [0.0, 0.0, 10.0, 10.0];
    let sq = [[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    let c = clip_polygon(&sq, r);
    let b = plancraft_render::scene::bbox(c.iter());
    assert_eq!(b, [0.0, 0.0, 5.0, 5.0]);
    assert!(clip_polygon(&[[20.0, 20.0], [30.0, 20.0], [30.0, 30.0]], r).is_empty());
    // Ligne qui entre, sort et revient : deux morceaux.
    let runs = clip_polyline(&[[-5.0, 5.0], [15.0, 5.0], [15.0, 8.0], [5.0, 8.0]], r);
    assert_eq!(
        runs,
        vec![vec![[0.0, 5.0], [10.0, 5.0]], vec![[10.0, 8.0], [5.0, 8.0]]]
    );
    assert!(clip_polyline(&[[20.0, 0.0], [20.0, 10.0]], r).is_empty());
}

/// REQ-03 : cadre à 10 mm du bord ; REQ-06 : un mur de 5000 mm fait 100 mm au 1:50.
#[test]
fn req03_req06_cadre_et_exactitude() {
    let mut t = T::new();
    let wall = t.wall(json!([[0, 0], [5000, 0]]))[0];
    let view = t.plan_view("1:50");
    let a3 = t.sheet("A3", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 200, 150]}),
    );
    let scene = t.scene(&a3);
    let frame = scene
        .items
        .iter()
        .find(|it| it.category == plancraft_render::sheet::FRAME_CATEGORY)
        .unwrap();
    assert_eq!(
        plancraft_render::scene::bbox(frame.shape.points().iter()),
        [10.0, 10.0, 410.0, 287.0]
    );
    let e = extent(&scene, wall);
    assert!((e[2] - e[0] - 100.0).abs() < 1e-6, "{e:?}");
    // Épaisseur 200 mm : 4 mm sur la feuille ; mur centré dans le cadre.
    assert!((e[3] - e[1] - 4.0).abs() < 1e-6, "{e:?}");
    assert!(((e[0] + e[2]) / 2.0 - 120.0).abs() < 1e-6);
    assert!(((e[1] + e[3]) / 2.0 - 95.0).abs() < 1e-6);
    // Au 1:100 : 50 mm.
    let vp = t.get_sheet(&a3).viewports[0].id;
    t.ok(
        "viewport.update",
        json!({"viewport_id": vp, "scale": "1:100"}),
    );
    let e = extent(&t.scene(&a3), wall);
    assert!((e[2] - e[0] - 50.0).abs() < 1e-6, "{e:?}");
}

/// REQ-07 : plan et deux façades sur une même feuille, chacune dans son cadre.
#[test]
fn req07_plusieurs_vues_dans_leurs_cadres() {
    let mut t = T::new();
    let l = t.level.clone();
    t.ok(
        "wall.create",
        json!({"level_id": l, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
    );
    let plan = t.plan_view("1:50");
    let south = T::id(
        &t.ok(
            "elevation.create",
            json!({"kind": "facade", "direction": "south", "scale": 100}),
        )["view_ids"][0],
    );
    let north = T::id(
        &t.ok(
            "elevation.create",
            json!({"kind": "facade", "direction": "north", "scale": 100}),
        )["view_ids"][0],
    );
    let a1 = t.sheet("A1", "landscape");
    let rects = [
        [20.0, 200.0, 400.0, 300.0],
        [440.0, 300.0, 200.0, 100.0],
        [440.0, 150.0, 200.0, 100.0],
    ];
    for (view, r) in [&plan, &south, &north].into_iter().zip(rects) {
        t.ok(
            "viewport.add",
            json!({"sheet_id": a1, "view_id": view, "rect_mm": r}),
        );
    }
    let scene = t.scene(&a1);
    for r in rects {
        let b = [r[0], r[1], r[0] + r[2], r[1] + r[3]];
        let n = scene
            .items
            .iter()
            .filter(|it| {
                let c = it.bbox();
                c[0] >= b[0] - 1e-6
                    && c[2] <= b[2] + 1e-6
                    && c[1] >= b[1] - 1e-6
                    && c[3] <= b[3] + 1e-6
            })
            .count();
        assert!(n > 0, "cadre {r:?} vide");
    }
}

/// Étiquettes de pièces (S05.3) sur la feuille : mêmes traits qu'à l'écran, ramenés au papier, à
/// deux échelles ; absentes quand la vue masque les calques.
#[test]
fn etiquettes_des_pieces_sur_la_feuille() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000], [0, 0]]));
    let room = T::id(&t.ok("room.list", json!({}))["rooms"][0]["room_id"]);
    t.ok(
        "room.update",
        json!({"room_id": room, "name": "Séjour", "usage": "living"}),
    );
    let a1 = t.sheet("A1", "landscape");
    for (scale, denominator, x) in [("1:50", 50, 20.0), ("1:100", 100, 440.0)] {
        let view = t.plan_view(scale);
        let viewport = T::id(
            &t.ok(
                "viewport.add",
                json!({"sheet_id": a1, "view_id": view, "rect_mm": [x, 100.0, 380.0, 400.0]}),
            )["viewport_id"],
        );
        let p = &t.ws.docs[&t.doc].project;
        let expected = plancraft_render::room_label::plan_items(p, denominator, &[]);
        assert!(!expected.is_empty());
        // Traits et repères de texte (texte sélectionnable du PDF) de la pièce.
        let label = |it: &&plancraft_render::Item| {
            it.object_id.to_string() == room && expected.iter().any(|e| e.category == it.category)
        };
        let scene = t.scene(&a1);
        let placed: Vec<_> = scene.items.iter().filter(label).collect();
        assert!(placed.iter().any(|it| it.text.as_deref() == Some("Séjour")));
        assert_eq!(placed.len(), expected.len(), "{scale}");
        for (a, b) in placed.iter().zip(&expected) {
            assert_eq!(a.text, b.text);
            let (a, b) = (a.bbox(), b.bbox());
            let k = f64::from(denominator);
            assert!((a[2] - a[0] - (b[2] - b[0]) / k).abs() < 1e-6, "{scale}");
            assert!((a[3] - a[1] - (b[3] - b[1]) / k).abs() < 1e-6, "{scale}");
        }
        t.ok("view.update", json!({"view_id": view, "layers": []}));
        assert_eq!(t.scene(&a1).items.iter().filter(label).count(), 0);
        t.ok("viewport.delete", json!({"viewport_id": viewport}));
    }
}

/// Chaque vue posée garde son style, porte son titre et son échelle ; un plan de métier laisse
/// de côté les repères de coupe et d'élévation.
#[test]
fn vue_posee_avec_son_style_et_son_titre() {
    let mut t = T::new();
    let l = t.level.clone();
    t.wall(json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000], [0, 0]]));
    t.ok(
        "plumb.pipe.create",
        json!({"level_id": l, "network": "cold", "points": [[1000, 1000, 200], [4000, 1000, 200]]}),
    );
    let section = T::id(
        &t.ok(
            "section.create",
            json!({"level_id": l, "line": [[4000, -1000], [4000, 7000]], "look": "left", "name": "A"}),
        )["view_id"],
    );
    let a1 = t.sheet("A1", "landscape");
    for (k, (name, style)) in [("Plan", "standard"), ("Eau", "plomberie")]
        .iter()
        .enumerate()
    {
        let view = t.ok(
            "view.save",
            json!({"name": name, "level_id": l, "scale": "1:50", "style_id": style}),
        )["view_id"]
            .clone();
        t.ok(
            "viewport.add",
            json!({"sheet_id": a1, "view_id": view, "rect_mm": [20 + 260 * k, 250, 250, 250]}),
        );
    }
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": section, "rect_mm": [540, 250, 250, 250]}),
    );
    let scene = t.scene(&a1);
    let has = |c: &str| scene.items.iter().any(|it| it.category == c);
    assert!(has("pipe_cold") && has("plomberie/pipe_cold"));
    let texts: Vec<_> = scene
        .items
        .iter()
        .filter_map(|it| it.text.as_deref())
        .collect();
    for title in ["Plan", "Eau", "Coupe A"] {
        assert_eq!(texts.iter().filter(|x| **x == title).count(), 1, "{title}");
    }
    assert_eq!(texts.iter().filter(|x| **x == "Échelle 1:50").count(), 3);
    // Le repère de la coupe est sur le plan d'architecte seul.
    assert!(has("section_marker") && !has("plomberie/section_marker"));
    // Même couleur qu'à l'écran : celle du style plomberie.
    let standard = plancraft_commands::view::style("standard").unwrap();
    let plumbing = plancraft_commands::view::style("plomberie").unwrap();
    assert_eq!(
        standard.category("plomberie/pipe_cold"),
        plumbing.category("pipe_cold")
    );
}

/// Les hachures d'un mur percé d'une porte vont avec son dernier morceau : aucun fond ne les
/// recouvre.
#[test]
fn hachures_apres_tous_les_morceaux_du_mur() {
    let mut t = T::new();
    let wall = t.wall(json!([[0, 0], [6000, 0]]))[0];
    let layers = json!([{"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true}]);
    let kind =
        t.ok("walltype.create", json!({"name": "Bloc", "layers": layers}))["walltype_id"].clone();
    t.ok(
        "wall.set_type",
        json!({"wall_ids": [wall], "walltype_id": kind}),
    );
    t.ok(
        "door.place",
        json!({"wall_id": wall, "offset": 2000, "width": 900, "height": 2100, "kind": "swing"}),
    );
    let p = &t.ws.docs[&t.doc].project;
    let scene = plancraft_render::plan_scene(p);
    let pieces: Vec<_> = scene
        .items
        .iter()
        .filter(|it| it.object_id == wall && it.category == "wall")
        .collect();
    assert_eq!(pieces.len(), 2);
    assert!(pieces[0].layers.is_empty() && !pieces[1].layers.is_empty());
}

/// Légende posée sur une feuille : elle réunit les vues posées, conduites comprises.
#[test]
fn legende_de_feuille() {
    let mut t = T::new();
    let l = t.level.clone();
    t.ok(
        "plumb.pipe.create",
        json!({"level_id": l, "network": "hot", "points": [[1000, 1000, 200], [4000, 1000, 200]]}),
    );
    let a3 = t.sheet("A3", "landscape");
    t.ok(
        "legend.create",
        json!({"view_id": a3, "categories": ["plumbing"], "point": [30, 250]}),
    );
    let hot = |t: &T| {
        t.scene(&a3)
            .items
            .iter()
            .any(|it| it.text.as_deref() == Some("Eau chaude"))
    };
    assert!(!hot(&t), "aucune vue posée");
    let view = t.plan_view("1:50");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [100, 60, 250, 200]}),
    );
    assert!(hot(&t));
}

/// REQ-09 : plan de 15 m au 1:50 sur A4 : rien ne sort du cadre de la fenêtre.
#[test]
fn req09_dessin_rogne_au_cadre() {
    let mut t = T::new();
    let l = t.level.clone();
    t.ok(
        "wall.create",
        json!({"level_id": l, "points": [[0, 0], [15000, 0], [15000, 8000], [0, 8000]], "closed": true, "thickness": 200}),
    );
    let view = t.plan_view("1:50");
    let a4 = t.sheet("A4", "portrait");
    let out = t.ok(
        "viewport.add",
        json!({"sheet_id": a4, "view_id": view, "rect_mm": [10, 10, 190, 150]}),
    );
    assert_eq!(out["warnings"][0]["code"], "viewport_clipped");
    let scene = t.scene(&a4);
    assert!(scene.items.len() > 1);
    assert!(inside(&scene, [10.0, 10.0, 200.0, 160.0]));
}

/// REQ-10 : un mur ajouté après la mise en page apparaît sur la feuille.
#[test]
fn req10_mur_ajoute_visible_sur_la_feuille() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [5000, 0]]));
    let view = t.plan_view("1:50");
    let a3 = t.sheet("A3", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 380, 250]}),
    );
    let before = t.scene(&a3);
    let added = t.wall(json!([[0, 3000], [5000, 3000]]))[0];
    let after = t.scene(&a3);
    assert!(before.items.iter().all(|it| it.object_id != added));
    assert!(after.items.iter().any(|it| it.object_id == added));
}

/// S16.1/REQ-08 : la légende des phases est posée avec une vue de phase.
#[test]
fn legende_des_phases_posee_avec_la_vue() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [5000, 0]]));
    let demolition = t.ws.docs[&t.doc]
        .project
        .views
        .iter()
        .find(|v| v.builtin == Some(plancraft_model::BuiltinView::Demolition))
        .unwrap()
        .id
        .to_string();
    let a3 = t.sheet("A3", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": demolition, "rect_mm": [20, 20, 380, 250]}),
    );
    let scene = t.scene(&a3);
    assert!(scene
        .items
        .iter()
        .any(|it| it.category == "wall@demolished"));
}

/// Pixel encré : un trait de 1 px à cheval sur deux pixels les gris à moitié.
fn dark(px: [u8; 4]) -> bool {
    px[0] < 200 && px[1] < 200 && px[2] < 200
}

fn dark_in(img: &Image, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> usize {
    y.flat_map(|y| x.clone().map(move |x| (x, y)))
        .filter(|&(x, y)| dark(img.pixel(x, y)))
        .count()
}

/// Image d'une feuille : cadre et murs dessinés aux bons endroits ; le mur ajouté apparaît.
#[test]
fn image_de_la_feuille() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [5000, 0]]));
    let view = t.plan_view("1:50");
    let a4 = t.sheet("A4", "landscape");
    // Fenêtre dans la moitié gauche de la feuille (297 × 210).
    t.ok(
        "viewport.add",
        json!({"sheet_id": a4, "view_id": view, "rect_mm": [20, 20, 120, 170]}),
    );
    let Some(mut g) = gpu::open(Adapter::Auto) else {
        return;
    };
    let size = [594, 420];
    let p = t.ws.docs[&t.doc].project.clone();
    let img = render_sheet(&mut *g, &p, &t.get_sheet(&a4), size).unwrap();
    assert_eq!([img.width, img.height], size);
    // 2 px par mm : cadre à 20 px du bord gauche ; mur de 100 mm au centre de la fenêtre.
    assert!(dark_in(&img, 18..23, 100..300) > 50, "cadre gauche");
    assert!(dark_in(&img, 30..270, 200..220) > 100, "mur");
    assert_eq!(dark_in(&img, 30..270, 120..180), 0);
    // Moitié droite vide (hors cadre).
    assert_eq!(dark_in(&img, 300..570, 40..380), 0);
    // Mur ajouté : visible sur la feuille (REQ-10).
    t.wall(json!([[0, 2000], [5000, 2000]]));
    let p = t.ws.docs[&t.doc].project.clone();
    let after = render_sheet(&mut *g, &p, &t.get_sheet(&a4), size).unwrap();
    assert!(after.difference(&img, 16) > 0.001);
    assert!(dark_in(&after, 30..270, 120..180) > 100, "mur ajouté");
}

/// Maison cotée avec ses repères de façade, d'élévation intérieure et de coupe.
fn marked_house(t: &mut T) -> Vec<ProjectId> {
    let l = t.level.clone();
    let walls = t.wall(json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000], [0, 0]]));
    t.ok("dimension.auto", json!({"view_id": "plan"}));
    let mut out = Vec::new();
    for (direction, name) in [("south", "Façade sud sur rue"), ("west", "Façade ouest")] {
        out.push(t.ok(
            "elevation.create",
            json!({"kind": "facade", "direction": direction, "name": name}),
        ));
    }
    out.push(t.ok(
        "elevation.create",
        json!({"kind": "interior", "wall_id": walls[1], "side": "left", "name": "Cuisine côté évier"}),
    ));
    out.push(t.ok(
        "section.create",
        json!({"level_id": l, "line": [[5000, -1500], [5000, 7500]], "look": "left", "name": "Coupe sur séjour"}),
    ));
    let p = &t.ws.docs[&t.doc].project;
    let ids: Vec<ProjectId> = p
        .elevations
        .iter()
        .map(|e| e.id)
        .chain(p.sections.iter().map(|s| s.id))
        .collect();
    assert_eq!(ids.len(), out.len());
    ids
}

/// Cadre `[xmin, ymin, xmax, ymax]` de chaque ligne de texte des objets `ids`.
fn names(scene: &Scene, ids: &[ProjectId]) -> Vec<(String, [f64; 4])> {
    scene
        .items
        .iter()
        .filter(|it| ids.contains(&it.object_id))
        .filter_map(|it| Some((it.text.clone()?, it.bbox())))
        .collect()
}

fn overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

/// #536 : les noms des repères restent entiers dans la fenêtre, de la même taille sur le papier à
/// toutes les échelles, sans se croiser ni couvrir une cote.
#[test]
fn noms_des_reperes_entiers_et_lisibles() {
    let mut t = T::new();
    let ids = marked_house(&mut t);
    let view = t.plan_view("1:50");
    let a1 = t.sheet("A1", "landscape");
    let mut heights = Vec::new();
    // Au 1:50, le bord gauche de la fenêtre passe tout près du repère ouest.
    for (scale, rect) in [
        ("1:100", [100.0, 100.0, 180.0, 160.0]),
        ("1:50", [100.0, 100.0, 246.0, 200.0]),
        ("1:50", [100.0, 100.0, 300.0, 250.0]),
        ("1:20", [100.0, 20.0, 600.0, 550.0]),
    ] {
        let viewport = T::id(
            &t.ok(
                "viewport.add",
                json!({"sheet_id": a1, "view_id": view, "rect_mm": rect, "scale": scale, "center": [4000, 3000]}),
            )["viewport_id"],
        );
        let scene = t.scene(&a1);
        let rows = names(&scene, &ids);
        let all: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        let all = all.join(" ");
        for name in ["Façade sud sur rue", "Façade ouest", "Cuisine côté évier"] {
            assert!(all.contains(name), "{scale} : {all}");
        }
        assert_eq!(
            all.matches("Coupe sur séjour").count(),
            2,
            "{scale} : {all}"
        );
        for (k, (name, b)) in rows.iter().enumerate() {
            assert!(
                b[0] >= rect[0]
                    && b[1] >= rect[1]
                    && b[2] <= rect[0] + rect[2]
                    && b[3] <= rect[1] + rect[3],
                "{scale} : {name} sort du cadre"
            );
            for (other, c) in &rows[..k] {
                assert!(!overlap(*b, *c), "{scale} : {name} sur {other}");
            }
            for it in &scene.items {
                if it.text.is_some() && it.category.contains("dim") {
                    assert!(!overlap(*b, it.bbox()), "{scale} : {name} sur une cote");
                }
            }
            if name.contains("évier") {
                heights.push(b[3] - b[1]);
            }
        }
        t.ok("viewport.delete", json!({"viewport_id": viewport}));
    }
    assert!(heights.iter().all(|h| (h - heights[0]).abs() < 1e-6));
}

/// #536 : à l'écran, les noms restent à leur place habituelle et sur une ligne.
#[test]
fn noms_des_reperes_a_l_ecran_inchanges() {
    let mut t = T::new();
    let ids = marked_house(&mut t);
    let scene = plancraft_render::plan_scene(&t.ws.docs[&t.doc].project);
    let rows = names(&scene, &ids);
    assert_eq!(rows.len(), 5);
    assert!(rows.iter().any(|r| r.0 == "Cuisine côté évier"));
}

/// #536 : le titre d'une vue se pose sous son cadre ; quand une autre vue occupe la place, il
/// reste dans le cadre.
#[test]
fn titre_sous_le_cadre_de_la_vue() {
    let mut t = T::new();
    t.wall(json!([
        [0, 0],
        [15000, 0],
        [15000, 15000],
        [0, 15000],
        [0, 0]
    ]));
    let view = t.plan_view("1:50");
    let a1 = t.sheet("A1", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": view, "rect_mm": [100, 300, 200, 200]}),
    );
    let title = |t: &T| -> Vec<[f64; 4]> {
        let scene = t.scene(&a1);
        let is = |it: &&plancraft_render::Item| {
            matches!(it.text.as_deref(), Some("Plan 1:50" | "Échelle 1:50"))
        };
        scene.items.iter().filter(is).map(|it| it.bbox()).collect()
    };
    let alone = title(&t);
    assert_eq!(alone.len(), 2);
    assert!(
        alone.iter().all(|b| b[3] < 300.0 && b[1] > 280.0),
        "{alone:?}"
    );
    // Une vue pleine collée dessous : le premier titre reste dans son cadre.
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": view, "rect_mm": [100, 100, 200, 199]}),
    );
    let both = title(&t);
    assert_eq!(both.len(), 4);
    assert_eq!(both.iter().filter(|b| b[1] >= 300.0).count(), 2, "{both:?}");
    assert_eq!(both.iter().filter(|b| b[3] < 100.0).count(), 2, "{both:?}");
}

/// #550 : le nom d'un repère trop grand pour la fenêtre n'est pas dessiné, avec un avertissement ;
/// un plan de métier, sans repère, n'avertit pas.
#[test]
fn nom_de_repere_trop_grand_signale() {
    let mut t = T::new();
    let ids = marked_house(&mut t);
    let view = t.plan_view("1:50");
    let a1 = t.sheet("A1", "landscape");
    let add = |t: &mut T, view: &str, rect: [f64; 4]| -> Vec<String> {
        let out = t.ok(
            "viewport.add",
            json!({"sheet_id": a1, "view_id": view, "rect_mm": rect, "center": [7200, 3000]}),
        );
        out["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["code"] == "marker_name_hidden")
            .map(|w| w["params"]["name"].as_str().unwrap().to_owned())
            .collect()
    };
    // Le nom le plus étroit, « Cuisine / côté / évier », demande environ 25 mm.
    assert!(add(&mut t, &view, [100.0, 100.0, 60.0, 60.0]).is_empty());
    assert_eq!(
        add(&mut t, &view, [200.0, 100.0, 18.0, 60.0]),
        ["Cuisine côté évier"]
    );
    // La liste des feuilles suit un changement de nom fait après la pose.
    let hidden = |t: &mut T| t.ok("sheet.list", json!({}))["sheets"][0]["viewports"][1].clone();
    assert_eq!(
        hidden(&mut t)["hidden_names"],
        json!(["Cuisine côté évier"])
    );
    let l = t.level.clone();
    let trade = T::id(
        &t.ok(
            "view.save",
            json!({"name": "Eau", "level_id": l, "scale": "1:50", "style_id": "plomberie"}),
        )["view_id"],
    );
    assert!(add(&mut t, &trade, [300.0, 100.0, 18.0, 60.0]).is_empty());
    let drawn = names(&t.scene(&a1), &ids);
    assert!(drawn.iter().all(|(_, b)| b[2] <= 160.0), "{drawn:?}");
}

/// #550 : sans place sous le cadre ni en bas du cadre, le titre passe au-dessus ; un titre plus
/// long que la fenêtre passe à la ligne.
#[test]
fn titre_ecarte_du_dessin_et_a_la_ligne() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000], [0, 0]]));
    let l = t.level.clone();
    let view = T::id(
        &t.ok(
            "view.save",
            json!({"name": "Plan du rez-de-chaussée après travaux", "level_id": l, "scale": "1:50"}),
        )["view_id"],
    );
    let a1 = t.sheet("A1", "landscape");
    // Le mur du bas passe à la hauteur du titre dans le cadre ; une vue vide occupe le dessous.
    let main = T::id(
        &t.ok(
            "viewport.add",
            json!({"sheet_id": a1, "view_id": view, "rect_mm": [100, 300, 120, 130], "center": [4000, 2850]}),
        )["viewport_id"],
    );
    t.ok(
        "viewport.add",
        json!({"sheet_id": a1, "view_id": view, "rect_mm": [100, 100, 120, 199], "center": [90000, 90000]}),
    );
    let scene = t.scene(&a1);
    let title: Vec<_> = scene
        .items
        .iter()
        .filter(|it| it.object_id.to_string() == main && it.text.is_some())
        .collect();
    assert_eq!(title.len(), 3, "titre sur deux lignes et échelle");
    for it in &title {
        let b = it.bbox();
        assert!(b[1] >= 430.0, "{:?} {b:?}", it.text);
        assert!(b[0] >= 100.0 && b[2] <= 220.0, "{:?} {b:?}", it.text);
    }
}

/// #550 : le schéma unifilaire suit la largeur de sa fenêtre.
#[test]
fn schema_unifilaire_sur_une_feuille_a4() {
    let mut t = T::new();
    let l = t.level.clone();
    let panel = t.ok(
        "elec.panel.create",
        json!({"level_id": l, "point": [1000, 1000], "rows": 2}),
    )["panel_id"]
        .clone();
    for _ in 0..8 {
        t.ok(
            "elec.circuit.create",
            json!({"panel_id": panel, "usage": "sockets"}),
        );
    }
    let a4 = t.sheet("A4", "portrait");
    let out = t.ok(
        "viewport.add",
        json!({"sheet_id": a4, "view_id": panel, "rect_mm": [10, 30, 190, 250]}),
    );
    assert_eq!(out["warnings"], json!([]));
    let texts: Vec<String> = t
        .scene(&a4)
        .items
        .iter()
        .filter_map(|it| it.text.clone())
        .collect();
    for n in 1..=8 {
        assert!(texts.contains(&format!("C{n}")), "C{n} : {texts:?}");
    }
    // Fenêtre trop basse : averti, le haut du schéma reste visible, la suite est rognée.
    let low = t.sheet("A4", "portrait");
    let out = t.ok(
        "viewport.add",
        json!({"sheet_id": low, "view_id": panel, "rect_mm": [10, 30, 190, 60]}),
    );
    assert_eq!(out["warnings"][0]["code"], "viewport_clipped");
    let vp = &t.get_sheet(&low).viewports[0];
    let p = &t.ws.docs[&t.doc].project;
    let (pl, _, extent) = plancraft_commands::sheet::placement(p, vp).unwrap();
    let (window, e) = (pl.window(), extent.unwrap());
    assert!((window[3] - e[3]).abs() < 1e-6, "{window:?} {e:?}");
    assert!(window[1] > e[1], "{window:?} {e:?}");
}

/// #550 : le titre d'une fenêtre étroite au bord de la feuille reste dans le cadre.
#[test]
fn titre_d_une_fenetre_etroite_au_bord() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [8000, 0]]));
    let l = t.level.clone();
    let view = T::id(
        &t.ok(
            "view.save",
            json!({"name": "Plan du rez-de-chaussée après travaux", "level_id": l, "scale": "1:50"}),
        )["view_id"],
    );
    let a1 = t.sheet("A1", "landscape");
    let frame = t.get_sheet(&a1).frame();
    for x in [frame[0], frame[2] - 20.0] {
        t.ok(
            "viewport.add",
            json!({"sheet_id": a1, "view_id": view, "rect_mm": [x, 300, 20, 100], "center": [90000, 90000]}),
        );
    }
    let titles: Vec<_> = t
        .scene(&a1)
        .items
        .into_iter()
        .filter(|it| {
            it.text
                .as_deref()
                .is_some_and(|s| s.contains("chaussée") || s.contains("1:50"))
        })
        .collect();
    assert!(titles.len() >= 4, "{}", titles.len());
    for it in titles {
        let b = it.bbox();
        assert!(
            b[0] >= frame[0] - 1e-6 && b[2] <= frame[2] + 1e-6,
            "{:?} {b:?}",
            it.text
        );
    }
}

/// #550 : le titre d'une fenêtre étroite n'atteint pas la fenêtre d'à côté.
#[test]
fn titre_d_une_fenetre_etroite_a_cote_d_une_autre() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [8000, 0]]));
    let l = t.level.clone();
    let view = T::id(
        &t.ok(
            "view.save",
            json!({"name": "Plan du rez-de-chaussée après travaux", "level_id": l, "scale": "1:50"}),
        )["view_id"],
    );
    let a1 = t.sheet("A1", "landscape");
    let mut add = |rect: [f64; 4]| {
        T::id(
            &t.ok(
                "viewport.add",
                json!({"sheet_id": a1, "view_id": view, "rect_mm": rect, "center": [90000, 90000]}),
            )["viewport_id"],
        )
    };
    let narrow = add([100.0, 300.0, 40.0, 100.0]);
    add([145.0, 300.0, 100.0, 100.0]);
    for it in t.scene(&a1).items {
        if it.object_id.to_string() == narrow && it.text.is_some() {
            let b = it.bbox();
            assert!(b[2] <= 145.0, "{:?} {b:?}", it.text);
        }
    }
}

/// #571 : entre le bord de la feuille et une voisine, la mention des réseaux passe à la ligne ;
/// rien ne touche la voisine ni ne sort du cadre.
#[test]
fn mention_des_reseaux_entre_le_bord_et_une_voisine() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [8000, 0]]));
    let l = t.level.clone();
    let view = T::id(
        &t.ok(
            "view.save",
            json!({"name": "Rez-de-chaussée", "level_id": l, "scale": "1:50"}),
        )["view_id"],
    );
    let a1 = t.sheet("A1", "landscape");
    let frame = t.get_sheet(&a1).frame();
    let mut add = |x: f64, networks: Value| {
        T::id(
            &t.ok(
                "viewport.add",
                json!({"sheet_id": a1, "view_id": view, "rect_mm": [x, 300, 20, 100],
                   "center": [90000, 90000], "networks": networks}),
            )["viewport_id"],
        )
    };
    let narrow = add(frame[0], json!(["electrical", "plumbing"]));
    add(frame[0] + 30.0, json!([]));
    let texts: Vec<_> = t
        .scene(&a1)
        .items
        .into_iter()
        .filter(|it| it.object_id.to_string() == narrow && it.text.is_some())
        .collect();
    assert!(texts.len() > 4, "{}", texts.len());
    for (k, it) in texts.iter().enumerate() {
        let b = it.bbox();
        assert!(
            b[0] >= frame[0] - 1e-6 && b[2] <= frame[0] + 30.0,
            "{:?} {b:?}",
            it.text
        );
        // Les lignes ne se recouvrent pas.
        for o in &texts[k + 1..] {
            let q = o.bbox();
            assert!(b[1] >= q[3] || b[3] <= q[1], "{:?} {:?}", it.text, o.text);
        }
    }
}
