//! Tests de la story S02.4 : `view.render` (REQ-06 à REQ-09).
//!
//! Chaque test passe par le registre complet ; le verrou sérialise les rendus du binaire
//! (lavapipe, voir tests/gpu/mod.rs).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use plancraft_commands::{CommandError, Env, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::Image;
use serde_json::{json, Value};

static GPU: Mutex<()> = Mutex::new(());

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
        let walls = reg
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
        Self {
            reg,
            ws,
            doc,
            walls,
        }
    }

    /// Rendu, ou `None` sans moteur de rendu (sauf si `PLANCRAFT_REQUIRE_GPU` est posé).
    fn render(&mut self, mut input: Value) -> Result<Option<(Value, Image)>, CommandError> {
        input["doc"] = self.doc.clone().into();
        match self.reg.execute("view.render", input, &mut self.ws) {
            Ok(o) => {
                let png = base64::engine::general_purpose::STANDARD
                    .decode(o.output["png_base64"].as_str().unwrap())
                    .unwrap();
                let img = Image::from_png(&png).expect("PNG valide");
                Ok(Some((o.output, img)))
            }
            Err(e)
                if e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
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
    assert!(
        d <= 0.01,
        "{name} : {:.2} % des pixels diffèrent",
        d * 100.0
    );
}

fn dark(p: [u8; 4]) -> bool {
    p[0] < 128 && p[1] < 128 && p[2] < 128
}

#[test]
fn req06_png_aux_dimensions_par_defaut() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some((out, img)) = t.render(json!({"view": "plan"})).unwrap() else {
        return;
    };
    assert_eq!(
        (out["width"].clone(), out["height"].clone()),
        (json!(1024), json!(768))
    );
    assert_eq!((img.width, img.height), (1024, 768));
    assert_eq!(out["scale"], "1:50");
    // Tout le niveau est cadré : la partie montrée contient les murs.
    let b = &out["bbox"];
    assert!(b[0].as_f64().unwrap() < -100.0 && b[2].as_f64().unwrap() > 8100.0);
    assert!((0..img.width).any(|x| dark(img.pixel(x, img.height / 2))));
}

#[test]
fn req07_cadrage_sur_un_objet() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    // Mur du bas, de (0, 0) à (8000, 0).
    let w = t.walls[0].clone();
    let Some((out, img)) = t
        .render(json!({"object_ids": [w], "width": 400, "height": 300}))
        .unwrap()
    else {
        return;
    };
    let b: Vec<f64> = serde_json::from_value(out["bbox"].clone()).unwrap();
    // Cadré sur le mur : centré sur y = 0, le haut de la pièce (y = 6000) hors champ.
    assert!(((b[1] + b[3]) / 2.0).abs() < 1.0, "{b:?}");
    assert!(b[3] < 6000.0, "{b:?}");
    reference(&img, "s02-4-cadrage-mur");
    let e = t
        .render(json!({"object_ids": ["01a24f84-4c00-7000-8000-00000000ffff"]}))
        .unwrap_err();
    assert_eq!(e.code, "object_not_found");
}

#[test]
fn req08_reperes() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some((_, img)) = t
        .render(json!({"labels": true, "width": 480, "height": 380}))
        .unwrap()
    else {
        return;
    };
    // Repères en bleu.
    let blue = (0..img.height)
        .flat_map(|y| (0..img.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.pixel(x, y);
            p[2] > 150 && p[0] < 100
        })
        .count();
    reference(&img, "s02-4-reperes");
    assert!(blue > 50, "{blue}");
}

#[test]
fn req09_image_trop_grande() {
    let mut t = T::new();
    let e = t.render(json!({"width": 8000})).unwrap_err();
    assert_eq!(e.code, "image_too_large");
    assert_eq!(e.path.as_str(), "/width");
    // Vue inconnue (la vue `3d` existe depuis S06.2).
    let e = t.render(json!({"view": "inconnue"})).unwrap_err();
    assert_eq!(e.code, "view_not_found");
}

/// S01.8 REQ-08 : `view.render` dessine le niveau fantôme réglé sur la vue.
#[test]
fn s01_8_req08_fantome_dans_le_rendu() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    let r1 = t
        .reg
        .execute(
            "level.create",
            json!({"doc": doc, "name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
            &mut t.ws,
        )
        .unwrap()
        .output["level_id"]
        .clone();
    t.reg
        .execute(
            "wall.create",
            json!({"doc": doc, "level_id": r1, "points": [[2000, 2000], [6000, 2000], [6000, 4000], [2000, 4000]], "closed": true, "thickness": 200}),
            &mut t.ws,
        )
        .unwrap();
    let ghosts = |img: &Image| {
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                // Teinte du fantôme (bleu-gris), même pâlie par l'anticrénelage du trait fin.
                let p = img.pixel(x, y);
                p[2] as i32 - p[0] as i32 > 8
            })
            .count()
    };
    let input =
        json!({"level_id": r1, "width": 400, "height": 300, "bbox": [-500, -500, 8500, 6500]});
    let Some((_, img)) = t.render(input.clone()).unwrap() else {
        return;
    };
    assert_eq!(ghosts(&img), 0);
    t.reg
        .execute(
            "view.set_ghost_level",
            json!({"doc": doc, "view_id": "plan", "ghost_level_id": "below"}),
            &mut t.ws,
        )
        .unwrap();
    let (_, img) = t.render(input).unwrap().unwrap();
    assert!(ghosts(&img) > 50, "{}", ghosts(&img));
}

/// S01.5 REQ-05 : un calque masqué dans la vue disparaît du rendu.
#[test]
fn s01_5_req05_calque_masque() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    let input = json!({"width": 400, "height": 300});
    let Some((_, img)) = t.render(input.clone()).unwrap() else {
        return;
    };
    let dark_px = |img: &Image| {
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| dark(img.pixel(x, y)))
            .count()
    };
    assert!(dark_px(&img) > 100);
    let layers = t
        .reg
        .execute("layer.list", json!({"doc": doc}), &mut t.ws)
        .unwrap()
        .output["layers"]
        .clone();
    let murs = layers
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["default_for"] == "wall")
        .unwrap()["layer_id"]
        .clone();
    t.reg
        .execute(
            "layer.update",
            json!({"doc": doc, "layer_id": murs, "visibility": {"plan": false}}),
            &mut t.ws,
        )
        .unwrap();
    // Calque des pièces masqué aussi : leurs étiquettes (S05.3) sont dessinées en noir.
    let pieces = layers
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["default_for"] == "room")
        .unwrap()["layer_id"]
        .clone();
    t.reg
        .execute(
            "layer.update",
            json!({"doc": doc, "layer_id": pieces, "visibility": {"plan": false}}),
            &mut t.ws,
        )
        .unwrap();
    let (_, img) = t.render(input).unwrap().unwrap();
    assert_eq!(dark_px(&img), 0);
}

/// S06.3 REQ-01, REQ-04, REQ-10 : rendu d'une façade (fenêtre, traits de niveau, altitudes).
#[test]
fn s06_3_facade_sud_rendue() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    t.reg
        .execute(
            "window.place",
            json!({"doc": doc, "wall_id": t.walls[0], "offset": 2000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
            &mut t.ws,
        )
        .unwrap();
    t.reg
        .execute(
            "level.create",
            json!({"doc": doc, "name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
            &mut t.ws,
        )
        .unwrap();
    let view = t
        .reg
        .execute(
            "elevation.create",
            json!({"doc": doc, "kind": "facade", "direction": "south"}),
            &mut t.ws,
        )
        .unwrap()
        .output["view_ids"][0]
        .clone();
    let Some((out, img)) = t
        .render(json!({"view": view, "width": 600, "height": 300}))
        .unwrap()
    else {
        return;
    };
    assert_eq!(out["scale"], "1:50");
    reference(&img, "s06-3-facade-sud");
}

/// S06.3 REQ-07 : repère et nom de l'élévation sur le plan.
#[test]
fn s06_3_req07_repere_en_plan() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    let input = json!({"width": 400, "height": 400, "bbox": [-1000, -4000, 9000, 6500]});
    let Some((_, before)) = t.render(input.clone()).unwrap() else {
        return;
    };
    t.reg
        .execute(
            "elevation.create",
            json!({"doc": doc, "kind": "facade", "direction": "south"}),
            &mut t.ws,
        )
        .unwrap();
    let (_, after) = t.render(input).unwrap().unwrap();
    // Sous le bâtiment (y < 0, bas de l'image) : le repère et son nom ajoutent des traits.
    let changed = (after.height * 2 / 3..after.height)
        .flat_map(|y| (0..after.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (a, b) = (after.pixel(x, y), before.pixel(x, y));
            a.iter().zip(b.iter()).any(|(p, q)| p.abs_diff(*q) > 32)
        })
        .count();
    assert!(changed > 100, "{changed}");
    // Rien ne change au-dessus.
    let above = (0..after.height / 2)
        .flat_map(|y| (0..after.width).map(move |x| (x, y)))
        .filter(|&(x, y)| after.pixel(x, y) != before.pixel(x, y))
        .count();
    assert_eq!(above, 0);
    reference(&after, "s06-3-repere-plan");
}

/// S06.3 REQ-03, REQ-04 : élévation intérieure du mur sud, vue depuis la pièce.
#[test]
fn s06_3_interieure_rendue() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    t.reg
        .execute(
            "window.place",
            json!({"doc": doc, "wall_id": t.walls[0], "offset": 2000, "width": 1200, "height": 1250, "sill": 950, "kind": "single"}),
            &mut t.ws,
        )
        .unwrap();
    t.reg
        .execute(
            "door.place",
            json!({"doc": doc, "wall_id": t.walls[0], "offset": 5000, "width": 900, "height": 2150, "kind": "swing"}),
            &mut t.ws,
        )
        .unwrap();
    let view = t
        .reg
        .execute(
            "elevation.create",
            json!({"doc": doc, "kind": "interior", "wall_id": t.walls[0], "side": "left"}),
            &mut t.ws,
        )
        .unwrap()
        .output["view_ids"][0]
        .clone();
    let Some((_, img)) = t
        .render(json!({"view": view, "width": 600, "height": 300}))
        .unwrap()
    else {
        return;
    };
    reference(&img, "s06-3-interieure");
}

impl T {
    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    /// Maison 8 × 6 m avec deux fenêtres au sud, une à l'est, une cloison et une porte.
    fn furnished(&mut self) {
        let w = self.walls.clone();
        for (wall, offset) in [(&w[0], 1000), (&w[0], 4500), (&w[1], 2000)] {
            self.ok(
                "window.place",
                json!({"wall_id": wall, "offset": offset, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
            );
        }
        let l0 = self.ws.docs[&self.doc].project.levels[0].id.to_string();
        let p = self.ok(
            "partition.create",
            json!({"level_id": l0, "points": [[4000, 100], [4000, 5900]]}),
        )["wall_ids"][0]
            .clone();
        self.ok(
            "door.place",
            json!({"wall_id": p, "offset": 2500, "width": 830, "height": 2040, "kind": "swing"}),
        );
    }
}

/// S07.1 : plan coté automatiquement (chaînes, pièces, ouverture, notes), traits obliques.
#[test]
fn s07_1_plan_cote() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    t.furnished();
    t.ok("dimension.auto", json!({"view_id": "plan"}));
    let Some((_, img)) = t.render(json!({"width": 700, "height": 600})).unwrap() else {
        return;
    };
    reference(&img, "s07-1-plan-cote");
}

/// S07.1 REQ-09 : le style change les extrémités (flèches au lieu de traits obliques).
#[test]
fn s07_1_req09_fleches() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    t.ok(
        "dimension.auto",
        json!({"view_id": "plan", "interior": false, "openings": false, "opening_heights": false}),
    );
    let input = json!({"width": 500, "height": 400});
    let Some((_, ticks)) = t.render(input.clone()).unwrap() else {
        return;
    };
    t.ok(
        "dimension.auto_style",
        json!({"view_id": "plan", "arrow": "arrow"}),
    );
    let (_, arrows) = t.render(input).unwrap().unwrap();
    assert!(ticks.difference(&arrows, 64) > 0.0);
    reference(&arrows, "s07-1-fleches");
}

/// S07.1 REQ-11 : façade cotée (hauteur d'étage, allège, baie).
#[test]
fn s07_1_req11_facade_cotee() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    t.furnished();
    let view = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    )["view_ids"][0]
        .clone();
    t.ok("dimension.auto", json!({"view_id": view}));
    let Some((_, img)) = t
        .render(json!({"view": view, "width": 700, "height": 350}))
        .unwrap()
    else {
        return;
    };
    reference(&img, "s07-1-facade-cotee");
}

/// S07.2 : cotes manuelles (linéaire à texte forcé souligné, angulaire, rayon) et repère
/// d'altitude.
#[test]
fn s07_2_cotes_manuelles() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let w = t.walls.clone();
    let input = json!({"width": 600, "height": 500, "bbox": [-1500, -1500, 9500, 7500]});
    t.ok(
        "dimension.create",
        json!({"view_id": "plan", "kind": "linear", "anchors": [{"object_id": w[0], "ref": "start"}, {"object_id": w[0], "ref": "end"}], "offset_mm": -10}),
    );
    let Some((_, plain)) = t.render(input.clone()).unwrap() else {
        return;
    };
    let id = t.ws.docs[&t.doc]
        .project
        .dimensions
        .values()
        .next()
        .unwrap()
        .manual[0]
        .id;
    t.ok(
        "dimension.update",
        json!({"dimension_id": id, "override_text": "800 env."}),
    );
    t.ok(
        "dimension.create",
        json!({"view_id": "plan", "kind": "angular", "anchors": [{"object_id": w[0]}, {"object_id": w[1]}], "offset_mm": 15}),
    );
    t.ok(
        "dimension.create",
        json!({"view_id": "plan", "kind": "radius", "anchors": [{"point": [4000, 1000]}, {"point": [2500, 2500]}, {"point": [1000, 1000]}]}),
    );
    t.ok(
        "level_mark.create",
        json!({"view_id": "plan", "point": [2000, 4000]}),
    );
    let (_, img) = t.render(input).unwrap().unwrap();
    assert!(plain.difference(&img, 64) > 0.0);
    reference(&img, "s07-2-cotes-manuelles");
}

/// S06.6 REQ-04, REQ-06, REQ-07 : une vue enregistrée se dessine avec ses réglages (style
/// Électricité : murs grisés) et montre l'état courant du modèle.
#[test]
fn s06_6_vue_enregistree_rendue() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    let views = t
        .reg
        .execute("view.list", json!({"doc": doc}), &mut t.ws)
        .unwrap()
        .output["views"]
        .clone();
    let elec = views
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["builtin"] == "electrical")
        .unwrap()["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let size = json!({"width": 400, "height": 300});
    let mut input = size.clone();
    input["view"] = elec.clone().into();
    let Some((out, saved)) = t.render(input.clone()).unwrap() else {
        return;
    };
    assert_eq!(out["scale"], "1:50");
    // Murs grisés : aucun pixel noir dans le style Électricité (les noms des pièces y restent en
    // gris soutenu, lisibles).
    let black = |p: [u8; 4]| p[0] < 90 && p[1] < 90 && p[2] < 90;
    let dark_px = |img: &Image| {
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| black(img.pixel(x, y)))
            .count()
    };
    assert_eq!(dark_px(&saved), 0);
    let (_, plan) = t.render(size.clone()).unwrap().unwrap();
    assert!(dark_px(&plan) > 0);
    // Même rendu que la vue ouverte une fois la vue appliquée (REQ-06).
    t.reg
        .execute(
            "view.apply",
            json!({"doc": doc, "view_id": elec}),
            &mut t.ws,
        )
        .unwrap();
    let (_, applied) = t.render(size).unwrap().unwrap();
    assert!(applied.difference(&saved, 0) == 0.0);
    // Mur ajouté : visible dans la vue enregistrée (REQ-07).
    let level = t.ws.docs[&doc].project.levels[0].id;
    t.reg
        .execute(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 3000], [8000, 3000]]}),
            &mut t.ws,
        )
        .unwrap();
    let (_, after) = t.render(input).unwrap().unwrap();
    assert!(after.difference(&saved, 16) > 0.001);
}

/// S16.2 REQ-07 : un objet provisoire est absent de la vue projet.
#[test]
fn s16_2_provisoire_absent_de_la_vue_projet() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    let level = t.ws.docs[&doc].project.levels[0].id;
    let etai = t
        .reg
        .execute(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 3000], [8000, 3000]], "thickness": 100}),
            &mut t.ws,
        )
        .unwrap()
        .output["wall_ids"][0]
        .clone();
    let views = t
        .reg
        .execute("view.list", json!({"doc": doc}), &mut t.ws)
        .unwrap()
        .output["views"]
        .clone();
    let projet = views
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["builtin"] == "project")
        .unwrap()["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut input = json!({"width": 400, "height": 300, "bbox": [-500, -500, 8500, 6500]});
    input["view"] = projet.into();
    let Some((_, with)) = t.render(input.clone()).unwrap() else {
        return;
    };
    let plain = json!({"width": 400, "height": 300, "bbox": [-500, -500, 8500, 6500]});
    let (_, plan_before) = t.render(plain.clone()).unwrap().unwrap();
    t.reg
        .execute(
            "phase.set",
            json!({"doc": doc, "object_ids": [etai], "created": "new", "temporary": true}),
            &mut t.ws,
        )
        .unwrap();
    let (_, without) = t.render(input.clone()).unwrap().unwrap();
    assert!(without.difference(&with, 16) > 0.001);
    // Hors des vues de phase, il reste dessiné, sans code de phase (S16.1).
    let (_, plan) = t.render(plain).unwrap().unwrap();
    assert!(plan.difference(&plan_before, 0) == 0.0);
}

#[test]
fn s06_2_req11_set_camera_puis_rendu_3d() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let doc = t.doc.clone();
    t.reg
        .execute(
            "view.3d.set_camera",
            json!({"doc": doc, "view_id": "3d", "position": [-6000, -9000, 7000], "target": [4000, 3000, 1000], "fov_deg": 45}),
            &mut t.ws,
        )
        .unwrap();
    let Some((out, img)) = t
        .render(json!({"view": "3d", "width": 400, "height": 300}))
        .unwrap()
    else {
        return;
    };
    assert_eq!(out["scale"], "perspective");
    assert_eq!((img.width, img.height), (400, 300));
    reference(&img, "s06-2-camera");
    // Cadrage sur un mur : autre image.
    let w = t.walls[0].clone();
    let (_, framed) = t
        .render(json!({"view": "3d", "object_ids": [w], "width": 400, "height": 300}))
        .unwrap()
        .unwrap();
    assert!(img.difference(&framed, 32) > 0.05);
    // Niveau inconnu, vue inconnue.
    let e = t
        .render(json!({"view": "3d", "level_id": "0193d2a1-0000-7000-8000-00000000ffff"}))
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    assert_eq!(
        t.render(json!({"view": "4d"})).unwrap_err().code,
        "view_not_found"
    );
}

#[test]
fn s06_2_req10_pick_par_commande() {
    let mut t = T::new();
    let doc = t.doc.clone();
    // Face au mur sud, depuis le sud : le centre de l'image est sur le mur.
    t.reg
        .execute(
            "view.3d.set_camera",
            json!({"doc": doc, "position": [4000, -8000, 1200], "target": [4000, 0, 1200]}),
            &mut t.ws,
        )
        .unwrap();
    let out = t
        .reg
        .execute(
            "view.3d.pick",
            json!({"doc": doc, "pixel": [320, 240], "viewport": [640, 480]}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    assert_eq!(out["object_id"], json!(t.walls[0]));
    assert_eq!(out["part"], "wall");
    assert!((out["point"][1].as_f64().unwrap() + 100.0).abs() < 1.0);
    // Face visée, celle que prend `material.apply` (S24.14) : dehors, à droite du tracé.
    assert_eq!(
        out["face"],
        json!({"object_id": t.walls[0], "face": "right"})
    );
    // Ciel : rien.
    let out = t
        .reg
        .execute(
            "view.3d.pick",
            json!({"doc": doc, "pixel": [320, 5], "viewport": [640, 480]}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    assert!(out.get("object_id").is_none() && out.get("face").is_none());
}
