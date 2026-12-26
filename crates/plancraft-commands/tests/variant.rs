//! Tests de la story S13.3 : variantes d'aménagement (création, différences seules, bascule,
//! variante d'une proposition, suppression, propagation des changements de la principale,
//! limite). La comparaison avec images est testée avec le rendu
//! (plancraft-render/tests/variant.rs).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Origin, Registry, Workspace};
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

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
    /// Murs extérieurs (sud, est, nord, ouest).
    walls: Vec<String>,
    /// Cloison entre la cuisine et le séjour.
    partition: String,
}

impl T {
    /// Maison 8 × 6 m coupée en deux par une cloison (cuisine | séjour).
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
        let walls = reg
            .execute(
                "wall.create",
                json!({"doc": doc, "level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
                &mut ws,
            )
            .unwrap()
            .output["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        let partition = reg
            .execute(
                "partition.create",
                json!({"doc": doc, "level_id": level, "points": [[4000, 100], [4000, 5900]]}),
                &mut ws,
            )
            .unwrap()
            .output["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            reg,
            ws,
            doc,
            level,
            walls,
            partition,
        }
    }

    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute_from(name, input, &mut self.ws, Origin::Mcp)
            .map(|o| o.output)
    }

    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input.clone())
            .unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
    }

    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }

    fn main_id(&self) -> String {
        self.project().id.to_string()
    }

    fn create(&mut self, name: &str) -> String {
        self.run("variant.create", json!({"name": name}))["variant_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn switch(&mut self, id: &str) {
        self.run("variant.switch", json!({"variant_id": id}));
    }

    fn wall(&self, id: &str) -> Option<&plancraft_model::Wall> {
        self.project().levels[0]
            .walls
            .iter()
            .find(|w| w.id.to_string() == id)
    }

    fn variants(&mut self) -> Vec<Value> {
        self.run("variant.list", json!({}))["variants"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn active(&mut self) -> String {
        self.variants()
            .into_iter()
            .find(|v| v["active"] == json!(true))
            .unwrap()["variant_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

#[test]
fn req01_creation() {
    let mut t = T::new();
    let b = t.create("B — cuisine ouverte");
    let list = t.variants();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["main"], json!(true));
    assert_eq!(list[0]["name"], json!("Principale"));
    assert_eq!(list[0]["active"], json!(true));
    assert_eq!(list[1]["variant_id"], json!(b));
    assert_eq!(list[1]["name"], json!("B — cuisine ouverte"));
    assert_eq!(list[1]["changes"], json!(0));
    // Nom déjà pris, principale comprise.
    let e = t
        .exec("variant.create", json!({"name": "principale"}))
        .unwrap_err();
    assert_eq!(e.code, "variant_name_taken");
    // Annulation : la variante disparaît.
    t.run("history.undo", json!({}));
    assert_eq!(t.variants().len(), 1);
}

#[test]
fn req02_req03_differences_seules_et_bascule() {
    let mut t = T::new();
    let size_before = serde_json::to_vec(t.project()).unwrap().len();
    let b = t.create("B — cuisine ouverte");
    t.switch(&b);
    assert_eq!(t.active(), b);
    let partition = t.partition.clone();
    t.run("wall.delete", json!({"wall_id": partition}));
    assert!(t.wall(&partition).is_none());
    // Retour à la principale : la cloison est là ; B ne garde que ses différences (REQ-02).
    let main = t.main_id();
    t.switch(&main);
    assert!(t.wall(&partition).is_some(), "principale intacte");
    let p = t.project();
    let stored = &p.variants.list[0];
    assert!(stored
        .overrides
        .keys()
        .any(|k| k.ends_with(&format!("[{partition}]"))));
    assert!(
        !stored
            .overrides
            .keys()
            .any(|k| t.walls.iter().any(|w| k.ends_with(&format!("[{w}]")))),
        "murs extérieurs non copiés : {:?}",
        stored.overrides.keys().collect::<Vec<_>>()
    );
    let size_after = serde_json::to_vec(p).unwrap().len();
    assert!(
        size_after - size_before < size_before / 2,
        "{size_before} → {size_after}"
    );
    // Bascule sur B : plan de B (REQ-03), pièces recalculées.
    t.switch(&b);
    assert!(t.wall(&partition).is_none());
    assert_eq!(t.project().levels[0].rooms.len(), 1);
    t.switch(&main);
    assert_eq!(t.project().levels[0].rooms.len(), 2);
    // Annulation de la bascule.
    t.run("history.undo", json!({}));
    assert_eq!(t.active(), b);
    assert!(t.wall(&partition).is_none());
}

#[test]
fn req06_variante_d_une_proposition() {
    let mut t = T::new();
    let partition = t.partition.clone();
    let before = t.project().clone();
    let pid = t.run(
        "proposal.create",
        json!({"title": "Ouvrir la cuisine", "steps": [{"command": "wall.delete", "input": {"wall_id": partition}}]}),
    )["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.run(
        "variant.create",
        json!({"name": "B — cuisine ouverte", "proposal_id": pid}),
    );
    let b = out["variant_id"].as_str().unwrap().to_owned();
    assert!(out["changes"].as_u64().unwrap() > 0);
    // Courante inchangée (hors liste des variantes).
    let mut now = t.project().clone();
    now.variants = before.variants.clone();
    assert_eq!(now, before);
    t.switch(&b);
    assert!(t.wall(&partition).is_none());
    // Le rejeu de l'historique n'a plus besoin de la proposition (différences enregistrées).
    let list = t.run("history.list", json!({}));
    let ops = list.to_string();
    assert!(ops.contains("variant.create"));
    assert!(
        !ops.contains(&format!("\"proposal_id\":\"{pid}\"")),
        "{ops}"
    );
}

#[test]
fn req07_suppression_de_la_courante() {
    let mut t = T::new();
    let b = t.create("B");
    t.switch(&b);
    let partition = t.partition.clone();
    t.run("wall.delete", json!({"wall_id": partition}));
    t.run("variant.delete", json!({"variant_id": b}));
    let main = t.main_id();
    assert_eq!(t.active(), main);
    assert_eq!(t.variants().len(), 1);
    assert!(t.wall(&partition).is_some());
    let e = t
        .exec("variant.delete", json!({"variant_id": main}))
        .unwrap_err();
    assert_eq!(e.code, "cannot_delete_main");
    let e = t
        .exec("variant.switch", json!({"variant_id": b}))
        .unwrap_err();
    assert_eq!(e.code, "variant_not_found");
    // Annulation : B revient, courante, avec sa cloison en moins.
    t.run("history.undo", json!({}));
    assert_eq!(t.active(), b);
    assert!(t.wall(&partition).is_none());
}

#[test]
fn req09_propagation_sauf_elements_modifies() {
    let mut t = T::new();
    let b = t.create("B — cuisine");
    let main = t.main_id();
    let partition = t.partition.clone();
    let south = t.walls[0].clone();
    // B change la cloison de la cuisine.
    t.switch(&b);
    t.run(
        "wall.update",
        json!({"wall_id": partition, "start": [4500, 100], "end": [4500, 5900]}),
    );
    t.switch(&main);
    // La principale change une fenêtre (posée sur le mur sud) et la même cloison.
    let window = t.run(
        "window.place",
        json!({"wall_id": south, "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
    );
    assert!(window["opening_id"].is_string(), "{window}");
    t.run("wall.update", json!({"wall_id": partition, "height": 2400}));
    // B reçoit la fenêtre et garde sa cloison.
    t.switch(&b);
    let w = t.wall(&south).unwrap();
    assert_eq!(w.openings.len(), 1, "fenêtre propagée");
    let c = t.wall(&partition).unwrap();
    assert_eq!(c.start[0], 4500.0);
    assert_ne!(c.height, 2400.0, "cloison de B gardée");
    // La principale a gardé ses deux changements.
    t.switch(&main);
    let c = t.wall(&partition).unwrap();
    assert_eq!(c.start[0], 4000.0);
    assert_eq!(c.height, 2400.0);
}

#[test]
fn req08_limite_de_dix() {
    let mut t = T::new();
    for i in 0..9 {
        t.create(&format!("V{i}"));
    }
    assert_eq!(t.variants().len(), 10);
    let e = t
        .exec("variant.create", json!({"name": "V10"}))
        .unwrap_err();
    assert_eq!(e.code, "too_many_variants");
}

#[test]
fn enregistrement_avec_une_variante_courante() {
    let mut t = T::new();
    let b = t.create("B");
    t.switch(&b);
    let partition = t.partition.clone();
    t.run("wall.delete", json!({"wall_id": partition}));
    // Le fichier garde le corps de B et la version principale de ses différences.
    let text = serde_json::to_string(t.project()).unwrap();
    let back: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(&back, t.project());
    let main = plancraft_model::variant::materialize(&back, back.id)
        .unwrap()
        .unwrap();
    assert!(main.levels[0]
        .walls
        .iter()
        .any(|w| w.id.to_string() == partition));
    // Nouvelle variante créée depuis la courante : elle en reprend les différences.
    let c = t.create("C");
    let level = t.level.clone();
    t.switch(&c);
    assert!(t.wall(&partition).is_none());
    assert_eq!(t.project().levels[0].id.to_string(), level);
}

/// Annuler une bascule ou la suppression de la variante courante remet le projet à l'identique,
/// suivi des variantes et ordre des éléments compris.
#[test]
fn bascule_annulee_a_l_identique() {
    let mut t = T::new();
    let (main, part) = (t.main_id(), t.partition.clone());
    let walls = t.walls.clone();
    let b = t.create("B");
    t.switch(&b);
    // Un mur supprimé puis un autre modifié : les rangs diffèrent de ceux de la principale.
    t.run("wall.delete", json!({"wall_id": walls[1]}));
    t.run(
        "wall.update",
        json!({"wall_id": walls[3], "thickness": 300}),
    );
    t.run("wall.update", json!({"wall_id": part, "height": 2100}));
    t.switch(&main);
    // La principale rejoint la variante : la bascule n'y voit plus de différence.
    t.run(
        "wall.update",
        json!({"wall_id": walls[3], "thickness": 300}),
    );
    let c = t.create("C");
    for id in [&b, &c, &main, &b] {
        let before = t.project().clone();
        t.switch(id);
        let after = t.project().clone();
        t.run("history.undo", json!({}));
        assert!(*t.project() == before, "bascule vers {id}");
        t.run("history.redo", json!({}));
        assert!(*t.project() == after, "bascule rétablie vers {id}");
    }
    let before = t.project().clone();
    t.run("variant.delete", json!({"variant_id": b}));
    t.run("history.undo", json!({}));
    assert!(*t.project() == before, "suppression");
    // L'épaisseur propre à B survit au retour en arrière de la principale.
    t.switch(&main);
    t.run("history.undo", json!({}));
    let wrong = json!({"variant_id": main, "back": {"main_patch": {"/name": "removed"}}});
    assert_eq!(
        t.exec("variant.switch", wrong).unwrap_err().code,
        "invalid_input"
    );
}

/// Suites au hasard de modifications et de bascules : chaque bascule s'annule et se rétablit à
/// l'identique.
#[test]
fn bascules_au_hasard() {
    for seed in 1..=12u64 {
        let mut t = T::new();
        let walls = t.walls.clone();
        let mut ids = vec![t.main_id(), t.create("B"), t.create("C")];
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut next = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        for step in 0..40 {
            let wall = &walls[next(walls.len())];
            // Refus permis (mur déjà supprimé dans cette variante).
            let _ = match next(6) {
                0 => t.exec("wall.delete", json!({"wall_id": wall})),
                1 | 2 => t.exec(
                    "wall.update",
                    json!({"wall_id": wall, "thickness": 100 + 50 * next(4)}),
                ),
                3 => t.exec("history.undo", json!({})),
                _ => {
                    let known = |id: &String| {
                        *id == t.main_id()
                            || t.project()
                                .variants
                                .list
                                .iter()
                                .any(|v| v.id.to_string() == *id)
                    };
                    ids.retain(known);
                    let id = ids[next(ids.len())].clone();
                    let before = t.project().clone();
                    t.switch(&id);
                    let after = t.project().clone();
                    t.run("history.undo", json!({}));
                    assert!(*t.project() == before, "graine {seed}, pas {step}");
                    t.run("history.redo", json!({}));
                    assert!(*t.project() == after, "graine {seed}, pas {step}");
                    continue;
                }
            };
        }
    }
}

/// Une bascule n'enregistre rien des variantes qu'elle ne touche pas.
#[test]
fn bascule_sans_les_autres_variantes() {
    let mut t = T::new();
    let (main, walls) = (t.main_id(), t.walls.clone());
    let (b, c) = (t.create("B"), t.create("C"));
    for (id, thickness) in [(&b, 311), (&c, 322)] {
        t.switch(id);
        t.run(
            "wall.update",
            json!({"wall_id": walls[0], "thickness": thickness}),
        );
    }
    t.switch(&main);
    t.switch(&b);
    let ops = t.ws.docs[&t.doc].history.ops(t.ws.env()).unwrap();
    let inverse = serde_json::to_string(&ops.last().unwrap().inverse).unwrap();
    assert!(inverse.contains("311") && !inverse.contains("322"));
}
