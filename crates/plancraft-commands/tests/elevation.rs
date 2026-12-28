//! S06.3 : commandes d'élévation (création, mise à jour, suppression, dessin, annulation).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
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
    walls: Vec<String>,
}

impl T {
    /// Maison 8 × 6 m (murs dans le sens trigonométrique : sud, est, nord, ouest), une fenêtre
    /// 120 × 125 allège 95 dans le mur sud.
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
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let walls: Vec<String> = reg
            .execute(
                "wall.create",
                json!({"doc": doc, "level_id": l0, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
                &mut ws,
            )
            .unwrap()
            .output["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        let mut t = Self {
            reg,
            ws,
            doc,
            walls,
        };
        t.ok(
            "window.place",
            json!({"wall_id": t.walls[0], "offset": 2000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
        );
        t
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn drawing(&mut self, view: &Value) -> Value {
        self.ok("elevation.drawing", json!({"view_id": view}))
    }
}

fn window_id(t: &T) -> String {
    t.ws.docs[&t.doc].project.levels[0].walls[0].openings[0]
        .id
        .to_string()
}

fn lines_of<'a>(d: &'a Value, id: &str) -> Vec<&'a Value> {
    d["drawing"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["object_id"] == id)
        .collect()
}

fn umin(lines: &[&Value]) -> f64 {
    lines
        .iter()
        .flat_map(|l| [l["a"][0].as_f64().unwrap(), l["b"][0].as_f64().unwrap()])
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn req01_facade_sud_fenetre_visible() {
    let mut t = T::new();
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    );
    let view = v["view_ids"][0].clone();
    let list = t.ok("elevation.list", json!({}));
    assert_eq!(list["elevations"][0]["name"], "Façade sud");
    assert_eq!(list["elevations"][0]["azimuth"], 180.0);
    let d = t.drawing(&view);
    let w = window_id(&t);
    // Contour, cadre et meneau de la fenêtre à deux vantaux.
    assert!(lines_of(&d, &w).len() >= 9, "{d}");
    // Façade nord : la fenêtre sud est cachée.
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "north"}),
    );
    let d = t.drawing(&v["view_ids"][0]);
    assert!(lines_of(&d, &w).is_empty());
}

#[test]
fn req02_quatre_facades() {
    let mut t = T::new();
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "all_facades": true}),
    );
    assert_eq!(v["view_ids"].as_array().unwrap().len(), 4);
    let list = t.ok("elevation.list", json!({}));
    let names: Vec<&str> = list["elevations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["Façade nord", "Façade est", "Façade sud", "Façade ouest"]
    );
    // Annulation : les quatre vues disparaissent.
    t.ok("history.undo", json!({}));
    assert!(t.ok("elevation.list", json!({}))["elevations"]
        .as_array()
        .unwrap()
        .is_empty());
}

/// #605 : la façade se désigne par un mur ou par une direction, pas les deux, et l'un des deux.
#[test]
fn t605_facade_par_un_mur_ou_une_direction() {
    let mut t = T::new();
    // Mur sud, tracé vers l'est : la façade regarde vers le sud, dehors.
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "wall_id": t.walls[0]}),
    );
    assert_eq!(t.drawing(&v["view_ids"][0])["name"], "Façade sud");
    for (input, path) in [
        (
            json!({"kind": "facade", "wall_id": t.walls[0], "direction": "north"}),
            "/wall_id",
        ),
        (json!({"kind": "facade"}), "/direction"),
        (
            json!({"kind": "facade", "wall_id": t.walls[0], "room_id": t.walls[1]}),
            "/room_id",
        ),
        (
            json!({"kind": "facade", "wall_id": t.walls[0], "wall_offset": 1000}),
            "/wall_offset",
        ),
    ] {
        let e = t.run("elevation.create", input).unwrap_err();
        assert_eq!(e.code, "invalid_input");
        assert_eq!(e.message_key, "error-facade-target");
        assert_eq!(e.path, path);
    }
}

/// #605 : ni un garage en face, ni l'aile d'en face ne retournent la façade.
#[test]
fn t605_facade_vers_le_dehors_malgre_les_murs_d_en_face() {
    let mut t = T::new();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let facade = |t: &mut T, wall: &str| {
        let v = t.ok(
            "elevation.create",
            json!({"kind": "facade", "wall_id": wall}),
        );
        t.drawing(&v["view_ids"][0])["name"].clone()
    };
    // Garage isolé, 3 m au sud.
    t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[2000, -9000], [6000, -9000], [6000, -3000], [2000, -3000]], "closed": true}),
    );
    let south = t.walls[0].clone();
    assert_eq!(facade(&mut t, &south), "Façade sud");

    // Maison en U ouverte au nord : les murs de la cour regardent la cour.
    let u = t.ok(
        "wall.create",
        json!({"level_id": level, "closed": true, "points": [
            [20000, 0], [32000, 0], [32000, 10000], [28000, 10000],
            [28000, 4000], [24000, 4000], [24000, 10000], [20000, 10000],
        ]}),
    );
    let court = |i: usize| u["wall_ids"][i].as_str().unwrap().to_owned();
    assert_eq!(facade(&mut t, &court(3)), "Façade ouest");
    assert_eq!(facade(&mut t, &court(5)), "Façade est");
    assert_eq!(facade(&mut t, &court(4)), "Façade nord");
    // Pièces détectées : même réponse.
    t.ok("room.detect", json!({"level_id": level}));
    assert_eq!(facade(&mut t, &court(3)), "Façade ouest 2");
    assert_eq!(facade(&mut t, &south), "Façade sud 2");
}

/// #605 : une cloison au milieu exact du mur et une clôture en face ne retournent pas la façade.
#[test]
fn t605_facade_avec_une_cloison_au_milieu_et_une_cloture() {
    let mut t = T::new();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    for points in [
        json!([[4000, 0], [4000, 6000]]),
        json!([[-3000, 9000], [11000, 9000]]),
    ] {
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": points, "thickness": 100}),
        );
    }
    t.ok("room.detect", json!({"level_id": level}));
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "wall_id": t.walls[2]}),
    );
    assert_eq!(t.drawing(&v["view_ids"][0])["name"], "Façade nord");
}

#[test]
fn req03_interieure_depuis_la_piece() {
    let mut t = T::new();
    let v = t.ok(
        "elevation.create",
        json!({"kind": "interior", "wall_id": t.walls[0], "side": "left"}),
    );
    let d = t.drawing(&v["view_ids"][0]);
    assert_eq!(d["name"], "Élévation 1");
    // Largeur : la pièce (intérieur des murs), 7,8 m ; fenêtre vue.
    let b = &d["drawing"]["bbox"];
    assert!(
        (b[2].as_f64().unwrap() - b[0].as_f64().unwrap() - 7800.0).abs() < 1e-6,
        "{b}"
    );
    assert!(!lines_of(&d, &window_id(&t)).is_empty());
    // Sol, plafond et murs latéraux coupés (REQ-04).
    let cuts = d["drawing"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "cut")
        .count();
    assert!(cuts >= 4);
    let e = t
        .run(
            "elevation.create",
            json!({"kind": "interior", "wall_id": "019b0a1e-9f40-7000-8000-000000000999", "side": "left"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
    let e = t
        .run(
            "elevation.create",
            json!({"kind": "interior", "wall_id": t.walls[0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .run("elevation.create", json!({"kind": "facade"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req05_echelle() {
    let mut t = T::new();
    let v = t.ok(
        "elevation.create",
        json!({"kind": "interior", "wall_id": t.walls[0], "side": "left", "scale": 50}),
    );
    let d = t.drawing(&v["view_ids"][0]);
    assert_eq!(d["scale"], "1:50");
    // 7,8 m au 1:50 : 156 mm sur le papier.
    assert!((d["paper_mm"][0].as_f64().unwrap() - 156.0).abs() < 1e-6);
}

#[test]
fn req08_fenetre_deplacee_elevation_a_jour() {
    let mut t = T::new();
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    );
    let view = v["view_ids"][0].clone();
    let w = window_id(&t);
    let before = umin(&lines_of(&t.drawing(&view), &w));
    t.ok("opening.update", json!({"opening_id": w, "offset": 3000}));
    let after = umin(&lines_of(&t.drawing(&view), &w));
    assert!((after - before - 1000.0).abs() < 1e-6, "{before} {after}");
}

#[test]
fn req09_profondeur_et_mise_a_jour() {
    let mut t = T::new();
    // Cloison intérieure parallèle à la façade sud, à 3 m : cachée derrière le mur sud…
    let l0 = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.ok(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 3000], [8000, 3000]], "thickness": 100}),
    );
    let v = t.ok(
        "elevation.create",
        json!({"kind": "interior", "wall_id": t.walls[0], "side": "left"}),
    );
    let view = v["view_ids"][0].clone();
    let partition = t.ws.docs[&t.doc].project.levels[0]
        .walls
        .last()
        .unwrap()
        .id
        .to_string();
    // … mais devant l'observateur placé dans la pièce sud : depuis la cloison, on voit le mur sud.
    let d = t.drawing(&view);
    assert!(
        lines_of(&d, &partition).is_empty(),
        "derrière l'observateur"
    );
    // Façade nord sans limite : on voit le mur nord ; avec 100 mm, toujours lui seul.
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "north", "depth": 100}),
    );
    let north = t.drawing(&v["view_ids"][0]);
    let south_wall = &t.walls[0];
    assert!(lines_of(&north, south_wall).is_empty());
    // Mise à jour : profondeur retirée, puis nom et échelle.
    let id = v["view_ids"][0].clone();
    t.ok(
        "elevation.update",
        json!({"view_id": id, "depth": null, "name": "Nord", "scale": 100}),
    );
    let list = t.ok("elevation.list", json!({}));
    let e = list["elevations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone();
    assert!(e.get("depth").is_none());
    assert_eq!(e["name"], "Nord");
    assert_eq!(e["scale"], 100);
    t.ok("history.undo", json!({}));
    let list = t.ok("elevation.list", json!({}));
    assert!(list["elevations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["id"] == id && e["depth"] == 100.0));
    // Suppression, puis annulation.
    t.ok("elevation.delete", json!({"view_id": id}));
    let e = t
        .run("elevation.drawing", json!({"view_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
    t.ok("history.undo", json!({}));
    t.ok("elevation.drawing", json!({"view_id": id}));
}

#[test]
fn req10_traits_de_niveau() {
    let mut t = T::new();
    t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    );
    let v = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    );
    let d = t.drawing(&v["view_ids"][0]);
    let texts: Vec<&str> = d["drawing"]["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["±0,00", "+2,70"]);
}

#[test]
fn nom_deja_pris_et_rejeu() {
    let mut t = T::new();
    t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    );
    // Même direction : nom suivant libre.
    t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": 180}),
    );
    let e = t
        .run(
            "elevation.create",
            json!({"kind": "facade", "direction": "east", "name": "Façade sud"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let names: Vec<String> = t.ok("elevation.list", json!({}))["elevations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["Façade sud", "Façade sud 2"]);
}

/// Maison du banc coiffée d'un toit à deux pans, avec une cave sous le rez-de-chaussée.
fn roofed() -> (T, String) {
    let mut t = T::new();
    let ground = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.ok(
        "roof.generate",
        json!({"level_id": ground, "shape": "gable", "pitch_deg": 35, "eave_overhang": 400, "verge_overhang": 200}),
    );
    let cellar = t.ok(
        "level.create",
        json!({"name": "Cave", "kind": "basement", "elevation": -2400, "storey_height": 2400, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let walls = t.ok(
        "wall.create",
        json!({"level_id": cellar, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
    );
    let south = walls["wall_ids"][0].as_str().unwrap().to_owned();
    (t, south)
}

fn facade(t: &mut T, direction: &str) -> plancraft_geom::elevation::Drawing {
    let id = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": direction}),
    )["view_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let p = &t.ws.docs[&t.doc].project;
    let e = p
        .elevations
        .iter()
        .find(|e| e.id.to_string() == id)
        .unwrap();
    plancraft_commands::elevation::drawing(p, e).unwrap()
}

#[test]
fn facade_egout_et_faitage() {
    let (mut t, _) = roofed();
    let d = facade(&mut t, "south");
    let texts: Vec<&str> = d.texts.iter().map(|x| x.text.as_str()).collect();
    let has = |start: &str| texts.iter().any(|x| x.starts_with(start));
    assert!(has("Égout +") && has("Faîtage +"), "{texts:?}");
    let p = &t.ws.docs[&t.doc].project;
    let (eave, ridge) = plancraft_geom::elevation::roof_heights(p)[0];
    // Du nu des murs à l'axe : 3 m et 40 cm de débord, à 35°.
    let rise = 3500.0 * 35f64.to_radians().tan();
    assert!((ridge - eave - rise).abs() < 100.0, "{eave} {ridge} {rise}");
}

#[test]
fn facade_cave_masquee_sauf_porte() {
    let (mut t, south) = roofed();
    let low = |d: &plancraft_geom::elevation::Drawing| {
        d.lines
            .iter()
            .filter(|l| l.a[1].min(l.b[1]) < -10.0)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(low(&facade(&mut t, "south")).is_empty());
    // Une porte sous le sol : la partie enterrée se dessine en tirets, sans couleur.
    t.ok(
        "door.place",
        json!({"wall_id": south, "offset": 1000, "width": 900, "height": 2000, "kind": "swing"}),
    );
    let d = facade(&mut t, "south");
    let buried = low(&d);
    assert!(!buried.is_empty());
    assert!(buried
        .iter()
        .all(|l| l.kind != plancraft_geom::elevation::LineKind::Visible));
    assert!(d
        .fills
        .iter()
        .flat_map(|f| f.polygons.iter().flatten())
        .all(|q| q[1] > -1.0));
}

/// Façade d'une lucarne : la vitre a la couleur du vitrage, le devant celle du mur ou de sa propre
/// finition, et seul le dessus celle de la toiture.
#[test]
fn facade_lucarne_couleurs() {
    use plancraft_geom::elevation::SurfaceKind;
    let (mut t, _) = roofed();
    let roof = p_roof(&t);
    let d = t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "shed", "position": [4000, 0], "width_mm": 1200, "height_mm": 900}),
    )["dormer_id"]
        .clone();
    let mut made = Vec::new();
    for (name, color) in [("Tuile rouge", "#b5533c"), ("Zinc", "#8a9299")] {
        let input = json!({"name": name, "family": "tile", "color": color});
        made.push(t.ok("material.create", input)["material_id"].clone());
    }
    t.ok(
        "material.apply",
        json!({"target": {"kind": "object", "id": roof}, "material_id": made[0]}),
    );
    // Couleur à mi-hauteur de la vitre, à `side` mm de son milieu.
    let seen = |t: &mut T, side: f64| {
        let drawing = facade(t, "south");
        let p = &t.ws.docs[&t.doc].project;
        let all = plancraft_commands::elevation::claddings(p, &drawing);
        // Repère pris sur la vitre de la lucarne, la seule rattachée à la toiture.
        let pane: Vec<[f64; 2]> = drawing
            .fills
            .iter()
            .filter(|f| f.surface.kind == SurfaceKind::Glass && json!(f.surface.object_id) == roof)
            .flat_map(|f| f.polygons.iter().flatten().copied())
            .collect();
        let range = |k: usize| {
            let v = pane.iter().map(|q| q[k]);
            (
                v.clone().fold(f64::MAX, f64::min),
                v.fold(f64::MIN, f64::max),
            )
        };
        let ((u0, u1), (z0, z1)) = (range(0), range(1));
        assert!(u1 > u0 && z1 > z0);
        let (u, z) = ((u0 + u1) / 2.0 + side, (z0 + z1) / 2.0);
        let inside = |r: &[[f64; 2]]| {
            (0..r.len()).fold(false, |odd, k| {
                let (a, b) = (r[k], r[(k + 1) % r.len()]);
                let cross = (a[1] > z) != (b[1] > z)
                    && u < a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]);
                odd != cross
            })
        };
        let hit = all
            .iter()
            .filter(|c| c.polygons.iter().filter(|r| inside(r)).count() % 2 == 1);
        hit.map(|c| c.color.clone()).collect::<Vec<_>>()
    };
    assert_eq!(seen(&mut t, 0.0), ["#b9d6e6"]);
    assert_eq!(seen(&mut t, 500.0), ["#f3efe6"]);
    assert_eq!(seen(&mut t, 1500.0), ["#b5533c"]);
    t.ok(
        "material.apply",
        json!({"target": {"kind": "object", "id": d}, "material_id": made[1]}),
    );
    assert_eq!(seen(&mut t, 0.0), ["#b9d6e6"]);
    assert_eq!(seen(&mut t, 500.0), ["#8a9299"]);
}

#[test]
fn facade_parements_et_legende() {
    let (mut t, _) = roofed();
    let d = facade(&mut t, "south");
    let keys = |t: &T, d: &plancraft_geom::elevation::Drawing| {
        let p = &t.ws.docs[&t.doc].project;
        plancraft_commands::elevation::claddings(p, d)
            .into_iter()
            .map(|c| (c.key, c.color))
            .collect::<Vec<_>>()
    };
    let mut found: Vec<String> = keys(&t, &d).into_iter().map(|k| k.0).collect();
    found.sort();
    assert_eq!(found, ["glass", "roof", "wall"]);
    // Surface des murs vus : façade de 8,2 × la hauteur vue sous l'égout, fenêtre déduite, donc
    // jamais plus que la façade entière.
    let p = &t.ws.docs[&t.doc].project;
    let area: f64 = plancraft_commands::elevation::claddings(p, &d)
        .iter()
        .filter(|c| c.key == "wall")
        .flat_map(|c| &c.polygons)
        .map(|r| {
            (0..r.len())
                .map(|i| {
                    let (a, b) = (r[i], r[(i + 1) % r.len()]);
                    (a[0] * b[1] - b[0] * a[1]) / 2.0
                })
                .sum::<f64>()
                .abs()
        })
        .sum();
    assert!(area > 8200.0 * 1500.0 && area < 8200.0 * 2700.0, "{area}");
    // Matériau posé sur le toit : son nom et sa couleur dans la légende de la feuille.
    let m = t.ok(
        "material.create",
        json!({"name": "Tuile rouge", "family": "tile", "color": "#b5533c"}),
    )["material_id"]
        .clone();
    let roof = p_roof(&t);
    t.ok(
        "material.apply",
        json!({"target": {"kind": "object", "id": roof}, "material_id": m}),
    );
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "Façades", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .clone();
    let view = t.ws.docs[&t.doc].project.elevations[0].id.to_string();
    t.ok(
        "viewport.add",
        json!({"sheet_id": sheet, "view_id": view, "rect_mm": [20, 60, 300, 200], "scale": "1:50"}),
    );
    let out = t.ok(
        "legend.create",
        json!({"view_id": sheet, "categories": ["materials"], "point": [330, 200]}),
    );
    let entries = out["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 3, "{entries:?}");
    let tile = entries
        .iter()
        .find(|e| e["label"] == "Tuile rouge")
        .unwrap();
    assert_eq!(tile["color"], "#b5533c");
    assert_eq!(tile["category"], "materials");
}

fn p_roof(t: &T) -> String {
    t.ws.docs[&t.doc].project.levels[0].roofs[0].id.to_string()
}
