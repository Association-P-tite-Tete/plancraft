//! Tests de la story S06.2 : maillage 3D du projet, image 3D, ombres, niveaux masqués,
//! sélection par lancer de rayon.
//!
//! Les rendus passent par le verrou de `tests/gpu/mod.rs` (lavapipe) ; images de référence
//! régénérées avec `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test view3d`.

mod gpu;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::PlanView;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_geom::view3d::Camera3;
use plancraft_model::{Project, ProjectId};
use plancraft_render::model3d::scene_3d;
use plancraft_render::{plan_scene, Adapter, Image};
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

/// Maison de référence : rez-de-chaussée de 8 × 6 m en brique, porte au sud, fenêtre à l'est,
/// pièce détectée (plafond) ; étage avec fenêtre au sud, trémie à garde-corps et escalier.
struct House {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    rdc: ProjectId,
    r1: ProjectId,
    door: ProjectId,
    window: ProjectId,
    stair: ProjectId,
}

fn pid(v: &Value) -> ProjectId {
    v.as_str().unwrap().parse().unwrap()
}

impl House {
    fn new() -> Self {
        let reg = plancraft_render::command::registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let rdc = ws.docs[&doc].project.levels[0].id;
        let mut h = Self {
            reg,
            ws,
            doc,
            rdc,
            r1: ProjectId::nil(),
            door: ProjectId::nil(),
            window: ProjectId::nil(),
            stair: ProjectId::nil(),
        };
        let rect = json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000]]);
        let walls = h.ok(
            "wall.create",
            json!({"level_id": rdc, "points": rect, "closed": true, "thickness": 200}),
        )["wall_ids"]
            .clone();
        let brick = h.ok(
            "walltype.create",
            json!({"name": "Brique", "layers": [
                {"material_id": "brick", "thickness": 200, "function": "structure", "load_bearing": true},
                {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
            ]}),
        )["walltype_id"]
            .clone();
        h.ok(
            "wall.set_type",
            json!({"wall_ids": walls, "walltype_id": brick}),
        );
        h.door = pid(&h.ok(
            "door.place",
            json!({"wall_id": walls[0], "offset": 1000, "width": 900, "height": 2100, "kind": "swing"}),
        )["opening_id"]);
        h.window = pid(&h.ok(
            "window.place",
            json!({"wall_id": walls[1], "offset": 2000, "width": 1200, "height": 1200, "sill": 900, "kind": "double"}),
        )["opening_id"]);
        h.r1 = pid(&h.ok(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]);
        let upper = h.ok(
            "wall.create",
            json!({"level_id": h.r1, "points": rect, "closed": true, "thickness": 200}),
        )["wall_ids"]
            .clone();
        h.ok(
            "window.place",
            json!({"wall_id": upper[0], "offset": 2500, "width": 1400, "height": 1200, "sill": 1000, "kind": "double"}),
        );
        h.ok(
            "slab_opening.create",
            json!({"level_id": h.r1, "polygon": [[5500, 900], [6700, 900], [6700, 5000], [5500, 5000]], "usage": "stairs", "guard": {"sides": [3]}}),
        );
        h.stair = pid(&h.ok(
            "stair.create",
            json!({"from_level_id": rdc, "to_level_id": h.r1, "shape": "straight", "origin": [6100, 1000], "direction_deg": 90, "width": 1000}),
        )["stair_id"]);
        h.ok("room.detect", json!({"level_id": rdc}));
        h
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }
}

fn reference(img: &Image, name: &str) {
    let path = format!("{}/tests/references/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    if d > 0.01 {
        let out = std::env::temp_dir().join(format!("plancraft-{name}-obtenu.png"));
        std::fs::write(&out, img.to_png()).unwrap();
        panic!(
            "{name} : {:.2} % des pixels diffèrent (image obtenue : {})",
            d * 100.0,
            out.display()
        );
    }
}

/// Caméra de face sur la façade sud, à hauteur d'homme.
fn south_camera() -> Camera3 {
    Camera3 {
        position: [4000.0, -12000.0, 2500.0],
        target: [4000.0, 3000.0, 2000.0],
        fov_deg: 50.0,
    }
}

/// Caméra au-dessus du centre de la maison, regard vers le bas.
fn top_camera() -> Camera3 {
    Camera3 {
        position: [4000.0, 2990.0, 20000.0],
        target: [4000.0, 3000.0, 0.0],
        fov_deg: 40.0,
    }
}

macro_rules! renderer {
    () => {
        match gpu::open(Adapter::Auto) {
            Some(r) => r,
            None => return,
        }
    };
}

#[test]
fn req01_tous_les_types_d_objets() {
    let h = House::new();
    let s = scene_3d(h.project(), &View3d::default());
    let cats: BTreeSet<&str> = s.parts.iter().map(|p| p.category).collect();
    for c in [
        "wall",
        "frame",
        "glass",
        "door",
        "slab",
        "guardrail",
        "stair",
        "ceiling",
        "ground",
    ] {
        assert!(cats.contains(c), "{c} absent de {cats:?}");
    }
    // Chaque objet garde son identifiant.
    assert!(s
        .parts
        .iter()
        .any(|p| p.object_id == h.stair && p.category == "stair"));
    assert!(s
        .parts
        .iter()
        .any(|p| p.object_id == h.window && p.category == "glass"));
    // Murs à couches : brique dehors, plâtre dedans (REQ-06).
    let mats: BTreeSet<Option<&str>> = s
        .parts
        .iter()
        .filter(|p| p.category == "wall")
        .map(|p| p.material.as_deref())
        .collect();
    assert!(mats.contains(&Some("brick")) && mats.contains(&Some("plasterboard")));
}

#[test]
fn req01_murs_perces_et_tremie() {
    let h = House::new();
    let s = scene_3d(h.project(), &View3d::default());
    // Un rayon horizontal à 1 m de haut, au milieu de la porte, traverse le mur sud et touche
    // l'intérieur de la maison (mur nord ou escalier), pas le mur sud.
    let (i, t) = s
        .pick([1450.0, -5000.0, 1000.0], [0.0, 1.0, 0.0])
        .expect("objet derrière la porte");
    assert!(t > 5000.0 + 200.0, "{t} ({})", s.parts[i].category);
    // À côté de la porte, le mur sud arrête le rayon.
    let (i, t) = s.pick([3000.0, -5000.0, 1000.0], [0.0, 1.0, 0.0]).unwrap();
    assert_eq!(s.parts[i].category, "wall");
    assert!((t - (5000.0 - 106.5)).abs() < 1.0, "{t}");
    // Par la fenêtre est, le vitrage.
    let (i, _) = s.pick([12000.0, 2600.0, 1500.0], [-1.0, 0.0, 0.0]).unwrap();
    assert_eq!(
        (s.parts[i].object_id, s.parts[i].category),
        (h.window, "glass")
    );
    // À la verticale de la trémie, depuis le haut : pas le plancher de l'étage, l'escalier.
    let (i, _) = s.pick([6100.0, 4000.0, 20000.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(s.parts[i].object_id, h.stair);
}

#[test]
fn req01_req06_rendu_de_reference() {
    let h = House::new();
    let mut r = renderer!();
    let img = r.render_3d(h.project(), &View3d::default(), [640, 480]);
    assert_eq!((img.width, img.height), (640, 480));
    reference(&img, "s06-2-maison");
    // Façade sud en brique : pixel rougeâtre au milieu du mur, entre la porte et la fenêtre.
    let cam = south_camera();
    let img = r.render_3d_with(h.project(), &View3d::default(), &cam, [640, 480], true);
    let px = cam.project([640, 480], [3500.0, -110.0, 1300.0]).unwrap();
    let c = img.pixel(px[0] as u32, px[1] as u32);
    assert!(
        i32::from(c[0]) > i32::from(c[1]) + 40 && i32::from(c[0]) > i32::from(c[2]) + 40,
        "brique attendue : {c:?}"
    );
    reference(&img, "s06-2-facade-sud");
}

#[test]
fn req02_modification_visible_a_l_image_suivante() {
    let mut h = House::new();
    let mut r = renderer!();
    let v = View3d::default();
    let cam = south_camera();
    let before = r.render_3d_with(h.project(), &v, &cam, [320, 240], false);
    let built = r.scenes_3d;
    // Seule la caméra bouge : la scène n'est pas refaite.
    let moved = cam.orbit(10.0, 0.0);
    r.render_3d_with(h.project(), &v, &moved, [320, 240], false);
    assert_eq!(r.scenes_3d, built);
    // Un mur ajouté devant la façade apparaît à l'image suivante.
    let rdc = h.rdc;
    h.ok(
        "wall.create",
        json!({"level_id": rdc, "points": [[2000, -3000], [6000, -3000]], "thickness": 200, "height": 1500}),
    );
    let after = r.render_3d_with(h.project(), &v, &cam, [320, 240], false);
    assert_eq!(r.scenes_3d, built + 1);
    assert!(before.difference(&after, 32) > 0.05);
}

#[test]
fn req07_ombres_portees() {
    let h = House::new();
    let mut r = renderer!();
    let v = View3d::default();
    let cam = top_camera().orbit(0.0, -30.0);
    let lit = r.render_3d_with(h.project(), &v, &cam, [400, 300], false);
    let shaded = r.render_3d_with(h.project(), &v, &cam, [400, 300], true);
    // Des pixels nettement plus sombres avec les ombres (ombre portée de la maison sur le sol).
    let darker = lit
        .rgba
        .chunks_exact(4)
        .zip(shaded.rgba.chunks_exact(4))
        .filter(|(a, b)| i32::from(a[1]) - i32::from(b[1]) > 30)
        .count();
    let share = darker as f64 / f64::from(400 * 300);
    assert!(share > 0.03, "{:.2} % de pixels ombrés", share * 100.0);
    reference(&shaded, "s06-2-ombres");
}

#[test]
fn req08_etage_masque_rdc_vu_du_dessus() {
    let h = House::new();
    let mut r = renderer!();
    let cam = top_camera();
    let all = View3d::default();
    let rdc_only = View3d {
        visible_levels: Some(vec![h.rdc]),
        ..View3d::default()
    };
    let vp = [400, 300];
    // Tous les niveaux : le centre de l'image montre le plancher de l'étage.
    let (id, cat, _) = r
        .pick_3d(h.project(), &all, &cam, vp, [200.0, 150.0])
        .unwrap();
    assert_eq!(cat, "slab");
    let r1_slab = h
        .project()
        .levels
        .iter()
        .find(|l| l.id == h.r1)
        .unwrap()
        .slabs[0]
        .id;
    assert_eq!(id, r1_slab);
    // Étage masqué : on voit le rez-de-chaussée (le plafond ne cache rien vu du dessus).
    let (id, cat, _) = r
        .pick_3d(h.project(), &rdc_only, &cam, vp, [200.0, 150.0])
        .unwrap();
    assert_eq!(cat, "slab");
    assert_ne!(id, r1_slab);
    let img = r.render_3d_with(h.project(), &rdc_only, &cam.orbit(0.0, -35.0), vp, true);
    reference(&img, "s06-2-r1-masque");
}

#[test]
fn req10_selection_partagee_avec_le_plan() {
    let h = House::new();
    let mut r = renderer!();
    let v = View3d::default();
    let cam = south_camera();
    let vp = [640, 480];
    // Clic sur l'huisserie de la porte (montant gauche, à 1 m de haut).
    let px = cam.project(vp, [1020.0, -100.0, 1000.0]).unwrap();
    let (id, _, _) = r.pick_3d(h.project(), &v, &cam, vp, px).unwrap();
    assert_eq!(id, h.door);
    // La vue plan désigne le même objet : son vantail, ouvert vers l'intérieur depuis la paumelle.
    let scene = plan_scene(h.project());
    let mut pv = PlanView {
        viewport: [800, 600],
        level_id: Some(h.rdc),
        ..PlanView::default()
    };
    pv.fit([-500.0, -500.0, 8500.0, 6500.0]);
    let at = pv.to_screen([1000.0, 500.0]);
    let i = r.pick(&scene, &pv, Some(h.rdc), at).expect("objet en plan");
    assert_eq!(scene.items[i].object_id, h.door);
    // Le sol ne se sélectionne pas.
    assert!(r.pick_3d(h.project(), &v, &cam, vp, [5.0, 470.0]).is_none());
}
