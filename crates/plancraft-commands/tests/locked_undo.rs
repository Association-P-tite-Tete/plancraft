//! Calque verrouillé et éléments accrochés à un mur : une commande acceptée s'annule toujours et
//! remet le projet exactement comme avant ; la règle est la même pour les quatre sortes
//! d'éléments accrochés (appareil électrique, chauffage, objet, meuble de cuisine).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_model::Project;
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

const KINDS: [&str; 4] = ["electrical", "hvac", "object", "cabinet"];

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    /// Mur en biais (pente 4 pour 3) qui porte l'élément.
    wall: Value,
    other_level: Value,
    item: Value,
}

impl T {
    fn new(kind: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let out = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output;
        let doc = out["doc"].as_str().unwrap().to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            wall: Value::Null,
            other_level: Value::Null,
            item: Value::Null,
        };
        t.other_level = t.run(
            "level.create",
            json!({"name": "Haut", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .clone();
        t.wall = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [4100.3, 3070.7]], "thickness": 137}),
        )["wall_ids"][0]
            .clone();
        let (wall, near) = (t.wall.clone(), json!([1500, 1200]));
        t.item = match kind {
            "electrical" => t.run(
                "elec.place",
                json!({"level_id": l0, "kind": "socket", "wall_id": wall, "point": near}),
            )["device_id"]
                .clone(),
            "hvac" => t.run(
                "hvac.place",
                json!({"type": "radiator", "host": {"wall_id": wall}, "position": near}),
            )["equipment_id"]
                .clone(),
            "object" => t.run(
                "library.place",
                json!({"level_id": l0, "item_id": "wall-lamp", "point": near}),
            )["object_id"]
                .clone(),
            _ => t.run(
                "kitchen.cabinet.place",
                json!({"level_id": l0, "kind": "base", "point": near, "width_mm": 600, "wall_id": wall}),
            )["cabinet_id"]
                .clone(),
        };
        assert!(t.item.is_string(), "{kind}");
        t
    }

    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn project(&self) -> Project {
        self.ws.docs[&self.doc].project.clone()
    }

    /// Verrouille tous les calques, sauf celui des murs.
    fn lock(&mut self) {
        for l in self.run("layer.list", json!({}))["layers"]
            .as_array()
            .unwrap()
        {
            if ["electrical", "plumbing", "furniture"]
                .iter()
                .any(|d| l["default_for"] == *d)
            {
                self.run(
                    "layer.update",
                    json!({"layer_id": l["layer_id"], "locked": true}),
                );
            }
        }
    }

    /// Exécute, annule, rétablit : l'état d'avant et celui d'après reviennent
    /// exactement. Rend ce qui n'a pas marché.
    fn round_trip(&mut self, name: &str, input: Value) -> Result<(), String> {
        let before = self.project();
        self.exec(name, input)
            .map_err(|e| format!("refusé, {}", e.code))?;
        let after = self.project();
        self.exec("history.undo", json!({}))
            .map_err(|e| format!("annulation refusée, {}", e.code))?;
        if self.project() != before {
            return Err("annulation inexacte".into());
        }
        self.run("history.redo", json!({}));
        if self.project() != after {
            return Err("rétablissement inexact".into());
        }
        Ok(())
    }
}

#[test]
fn commande_acceptee_toujours_annulable() {
    let mut failed = Vec::new();
    for locked in [false, true] {
        for kind in KINDS {
            let mut check = |what: &str, r: Result<(), String>| {
                if let Err(e) = r {
                    failed.push(format!("{what}, {kind}, verrouillé {locked} : {e}"));
                }
            };
            let start = || {
                let mut t = T::new(kind);
                if locked {
                    t.lock();
                }
                t
            };
            let mut t = start();
            let (w, item, up) = (t.wall.clone(), t.item.clone(), t.other_level.clone());
            let v = json!([333.3, -777.7]);
            for (what, name, input) in [
                ("mur déplacé", "edit.move", json!({"ids": [w], "vector": v})),
                (
                    "mur tourné",
                    "edit.rotate",
                    json!({"ids": [w], "center": [0, 0], "angle_deg": 17.3}),
                ),
                (
                    "mur et élément déplacés",
                    "edit.move",
                    json!({"ids": [w, item], "vector": v}),
                ),
                (
                    "mur et élément tournés",
                    "edit.rotate",
                    json!({"ids": [w, item], "center": [0, 0], "angle_deg": 17.3}),
                ),
                (
                    "mur changé de niveau",
                    "edit.move",
                    json!({"ids": [w], "vector": v, "level_id": up}),
                ),
                (
                    "mur allongé",
                    "wall.update",
                    json!({"wall_id": w, "end": [5000, 1234.5]}),
                ),
                ("mur supprimé", "edit.delete", json!({"ids": [w]})),
                (
                    "mur coupé avant l'élément",
                    "wall.split",
                    json!({"wall_id": w, "at": 1000}),
                ),
                (
                    "mur retourné",
                    "edit.mirror",
                    json!({"ids": [w], "axis": [[0, 0], [100, 900]], "copy": false}),
                ),
                (
                    "mur et élément retournés",
                    "edit.mirror",
                    json!({"ids": [w, item], "axis": [[0, 0], [100, 900]], "copy": false}),
                ),
            ] {
                // Un meuble de cuisine ne se retourne pas lui-même, verrouillé ou non.
                if kind == "cabinet" && what == "mur et élément retournés" {
                    continue;
                }
                check(what, start().round_trip(name, input));
            }
            // Mur en biais déplacé, puis coupé : les deux s'annulent dans l'ordre.
            let origin = t.project();
            t.run("edit.move", json!({"ids": [w], "vector": v}));
            let split = t.round_trip("wall.split", json!({"wall_id": w, "at": 3500}));
            let accepted = split.is_ok();
            check("mur coupé", split);
            if accepted {
                t.run("history.undo", json!({}));
            }
            t.run("history.undo", json!({}));
            assert_eq!(t.project(), origin, "{kind}, {locked}");
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// L'élément choisi sans son mur reste protégé.
#[test]
fn element_verrouille_choisi_seul() {
    for kind in KINDS {
        let mut t = T::new(kind);
        t.lock();
        let item = t.item.clone();
        for (name, input) in [
            ("edit.move", json!({"ids": [item], "vector": [100, 75]})),
            (
                "edit.rotate",
                json!({"ids": [item], "center": [0, 0], "angle_deg": 10}),
            ),
            ("edit.delete", json!({"ids": [item]})),
        ] {
            assert_eq!(
                t.exec(name, input).unwrap_err().code,
                "layer_locked",
                "{name}, {kind}"
            );
        }
    }
}

/// Élément glissé le long d'un mur en biais, calque verrouillé ensuite, mur déplacé puis annulé.
#[test]
fn element_glisse_puis_mur_deplace() {
    for kind in KINDS {
        let mut t = T::new(kind);
        let (w, item) = (t.wall.clone(), t.item.clone());
        t.run(
            "edit.move",
            json!({"ids": [item], "vector": [211.1, 158.1]}),
        );
        t.lock();
        t.round_trip("edit.move", json!({"ids": [w], "vector": [17.7, 91.3]}))
            .unwrap_or_else(|e| panic!("{kind} : {e}"));
    }
}

/// Mur prolongé par son départ : l'accroche se décale, l'élément verrouillé reste où il est.
#[test]
fn mur_prolonge_par_son_depart() {
    for kind in KINDS {
        let mut t = T::new(kind);
        let l0 = t.project().levels[0].id;
        let target = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-800, -2000], [-800, 2000]], "thickness": 100}),
        )["wall_ids"][0]
            .clone();
        t.lock();
        let w = t.wall.clone();
        t.round_trip(
            "wall.extend",
            json!({"wall_id": w, "to_wall_id": target, "end": "start"}),
        )
        .unwrap_or_else(|e| panic!("{kind} : {e}"));
    }
}

/// Morceaux d'un mur raccordés : l'élément verrouillé reste où il est, sur le mur réuni.
#[test]
fn murs_raccordes() {
    for kind in KINDS {
        let mut t = T::new(kind);
        let w = t.wall.clone();
        t.run("wall.split", json!({"wall_id": w, "at": 1000}));
        let halves: Vec<_> = t.project().levels[0].walls.iter().map(|w| w.id).collect();
        t.lock();
        for ids in [[halves[0], halves[1]], [halves[1], halves[0]]] {
            t.round_trip("wall.join", json!({"wall_ids": ids}))
                .unwrap_or_else(|e| panic!("{kind} : {e}"));
            t.run("history.undo", json!({}));
        }
    }
}

/// Mur raccourci au-delà de l'élément verrouillé, par un bout ou par l'autre : refusé, l'élément
/// ne glisse pas. Raccourci sans l'atteindre, ou élément libre : accepté.
#[test]
fn mur_raccourci_au_dela_de_l_element() {
    for kind in KINDS {
        for (end, across, locked, ok) in [
            ("end", 700.0, true, false),
            ("end", 700.0, false, true),
            ("end", 3500.0, true, true),
            ("start", 3500.0, true, false),
            ("start", 3500.0, false, true),
            ("start", 700.0, true, true),
        ] {
            let mut t = T::new(kind);
            let l0 = t.project().levels[0].id;
            let target = t.run(
                "wall.create",
                json!({"level_id": l0, "points": [[across, -3000], [across, 6000]], "thickness": 100}),
            )["wall_ids"][0]
                .clone();
            if locked {
                t.lock();
            }
            let input = json!({"wall_id": t.wall, "to_wall_id": target, "end": end});
            let what = format!("{kind}, {end}, {across}, verrouillé {locked}");
            if ok {
                t.round_trip("wall.extend", input)
                    .unwrap_or_else(|e| panic!("{what} : {e}"));
            } else {
                let before = t.project();
                let e = t.exec("wall.extend", input).expect_err(&what);
                assert_eq!(e.code, "layer_locked", "{what}");
                assert!(t.project() == before, "{what}");
            }
        }
    }
}

/// Élément posé au bout de son mur : un mur raccourci ne l'emmène pas non plus.
#[test]
fn element_au_bout_du_mur() {
    let mut t = T::new("electrical");
    let (w, l0) = (t.wall.clone(), t.project().levels[0].id);
    let shorten = |t: &mut T, x: i32| {
        let target = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[x, -3000], [x, 6000]], "thickness": 100}),
        )["wall_ids"][0]
            .clone();
        t.exec(
            "wall.extend",
            json!({"wall_id": w, "to_wall_id": target, "end": "end"}),
        )
    };
    // Sans verrou, l'appareil recule avec le bout du mur.
    shorten(&mut t, 900).unwrap();
    let l = &t.project().levels[0];
    let anchor = l.electrical_devices[0].wall.as_ref().unwrap();
    assert!((anchor.offset - l.walls[0].length()).abs() < 0.05);
    t.lock();
    assert_eq!(shorten(&mut t, 600).unwrap_err().code, "layer_locked");
}

/// `edit.restore` appelé directement avec un état fabriqué ne contourne pas le verrou, même quand
/// le mur bouge aussi.
#[test]
fn etat_fabrique_refuse() {
    for (kind, list) in KINDS
        .iter()
        .zip(["electrical_devices", "hvac", "objects", "cabinets"])
    {
        let mut t = T::new(kind);
        let mut p = serde_json::to_value(t.project()).unwrap();
        let mut l = p["levels"][0].take();
        l["walls"][0]["end"][0] = json!(4101.3);
        l[list][0]["wall"]["offset"] = json!(300.0);
        let or = |v: &Value, empty: Value| if v.is_null() { empty } else { v.clone() };
        let mut state = json!({"level_id": l["id"], "walls": l["walls"],
            "room_counter": or(&l["room_counter"], json!(0)), "layers": p["layers"],
            "object_layers": or(&p["object_layers"], json!({})),
            "finishes": or(&p["finishes"], json!({})), "hvac": or(&l["hvac"], json!([]))});
        for k in ["rooms", "objects", "electrical_devices", "cabinets"] {
            state[k] = or(&l[k], json!([]));
        }
        for k in ["electrical_links", "wall_types", "materials"] {
            state[k] = or(&p[k], json!([]));
        }
        // Le même état passe sans verrou : seul le verrou l'arrête ensuite.
        t.run("edit.restore", state.clone());
        t.run("history.undo", json!({}));
        t.lock();
        state["layers"] = serde_json::to_value(t.project().layers).unwrap();
        let e = t.exec("edit.restore", state).expect_err(kind);
        assert_eq!(e.code, "layer_locked", "{kind}");
    }
}
