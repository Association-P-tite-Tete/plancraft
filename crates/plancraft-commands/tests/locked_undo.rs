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
            ] {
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
