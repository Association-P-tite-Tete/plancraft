//! S07.4 : cotes temporaires pilotantes, outil piloté sans interface (REQ-01, REQ-04 à REQ-09).
//! Chaque appel rendu par l'outil passe par le registre complet, comme dans l'application.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{CommandError, Env, Registry, Workspace};
use plancraft_geom::temporary::TemporaryId;
use plancraft_model::{LengthUnit, ProjectId};
use plancraft_render::command::registry;
use plancraft_render::tools::{
    eval_expression, eval_length, CommandCall, TemporaryTool, ToolEvent,
};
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
    /// Journal des commandes exécutées pour l'outil.
    log: Vec<&'static str>,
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
            log: Vec::new(),
        }
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn wall(&mut self, a: [f64; 2], b: [f64; 2]) -> ProjectId {
        let level = self.level.clone();
        let id = self.ok(
            "wall.create",
            json!({"level_id": level, "points": [a, b], "thickness": 200}),
        )["wall_ids"][0]
            .clone();
        serde_json::from_value(id).unwrap()
    }

    /// Mur de 5 m et porte de 83 cm à 1 m de son début.
    fn door(&mut self) -> (ProjectId, ProjectId) {
        let w = self.wall([0.0, 0.0], [5000.0, 0.0]);
        let id = self.ok(
            "door.place",
            json!({"wall_id": w, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
        )["opening_id"]
            .clone();
        (w, serde_json::from_value(id).unwrap())
    }

    fn tool(&self) -> TemporaryTool {
        TemporaryTool::new(self.doc.clone(), LengthUnit::Centimeter, "fr")
    }

    /// Exécute l'appel rendu par l'outil, comme l'application : succès → resélection,
    /// refus → erreur passée à l'outil.
    fn apply(&mut self, tool: &mut TemporaryTool, call: CommandCall) -> Result<(), CommandError> {
        self.log.push(call.command);
        match self.reg.execute(call.command, call.input, &mut self.ws) {
            Ok(_) => {
                let id = tool.object_id().unwrap();
                tool.select(&self.ws.docs[&self.doc].project, id).unwrap();
                Ok(())
            }
            Err(e) => {
                tool.fail(&e);
                Err(e)
            }
        }
    }

    fn opening(&self, id: ProjectId) -> (f64, f64) {
        let o = self.ws.docs[&self.doc].project.levels[0]
            .walls
            .iter()
            .flat_map(|w| &w.openings)
            .find(|o| o.id == id)
            .unwrap();
        (o.offset, o.width)
    }

    fn wall_ends(&self, id: ProjectId) -> ([f64; 2], [f64; 2]) {
        let w = self.ws.docs[&self.doc].project.levels[0]
            .walls
            .iter()
            .find(|w| w.id == id)
            .unwrap();
        (w.start, w.end)
    }
}

fn typed(tool: &mut TemporaryTool, text: &str) -> Option<CommandCall> {
    for c in text.chars() {
        assert!(tool.handle(ToolEvent::Char(c)).is_none());
    }
    tool.handle(ToolEvent::Enter)
}

#[test]
fn req01_req08_affichage_puis_disparition() {
    let mut t = T::new();
    let (w, door) = t.door();
    let mut tool = t.tool();
    let style = plancraft_model::DimensionStyle::default_for(&t.ws.docs[&t.doc].project);
    assert!(plancraft_render::dimension::temporary_items(&tool, &style, 50).is_empty());
    tool.select(&t.ws.docs[&t.doc].project, door).unwrap();
    assert_eq!(tool.dimensions().len(), 3);
    let items = plancraft_render::dimension::temporary_items(&tool, &style, 50);
    assert!(!items.is_empty());
    assert!(items
        .iter()
        .all(|i| i.category == "temporary" || i.category == "temporary_mark"));
    // Valeurs dans le style de la vue : 83, 100, 317 (cm).
    let texts: Vec<String> = tool
        .drawing(&style, 50)
        .dimensions
        .iter()
        .map(|d| d.label.text.clone())
        .collect();
    assert_eq!(texts, ["83", "100", "317"]);
    // Mur sélectionné : sa longueur.
    tool.select(&t.ws.docs[&t.doc].project, w).unwrap();
    assert_eq!(tool.dimensions()[0].id, TemporaryId::Length);
    // Échap sans saisie : la sélection est vidée, plus aucune cote (REQ-08).
    assert!(tool.handle(ToolEvent::Escape).is_none());
    assert!(tool.dimensions().is_empty());
    assert!(plancraft_render::dimension::temporary_items(&tool, &style, 50).is_empty());
}

#[test]
fn req04_req05_distance_porte_angle_de_1000_a_900() {
    let mut t = T::new();
    let (_, door) = t.door();
    let mut tool = t.tool();
    tool.select(&t.ws.docs[&t.doc].project, door).unwrap();
    // Clic sur la cote entre le début du mur et la porte (face gauche, y = 100).
    assert!(tool.handle(ToolEvent::Click([500.0, 150.0])).is_none());
    assert_eq!(tool.active(), Some(TemporaryId::OffsetStart));
    let call = typed(&mut tool, "90").expect("un appel");
    assert_eq!(call.command, "opening.update");
    assert_eq!(call.input["offset"], 900.0);
    assert!(call.input.get("width").is_none());
    t.apply(&mut tool, call).unwrap();
    assert_eq!(t.log, ["opening.update"]);
    assert_eq!(t.opening(door), (900.0, 830.0));
    assert_eq!(
        tool.dimensions()
            .iter()
            .find(|d| d.id == TemporaryId::OffsetStart)
            .unwrap()
            .value,
        900.0
    );
    // Annuler la remet.
    t.ok("history.undo", json!({}));
    assert_eq!(t.opening(door), (1000.0, 830.0));
}

#[test]
fn req04_largeur_et_distance_a_la_fin() {
    let mut t = T::new();
    let (_, door) = t.door();
    let mut tool = t.tool();
    tool.select(&t.ws.docs[&t.doc].project, door).unwrap();
    // Largeur : le bord de départ reste fixe.
    assert!(tool.pick(TemporaryId::Width));
    let call = typed(&mut tool, "90").unwrap();
    assert_eq!(
        call.input,
        json!({"doc": t.doc, "opening_id": door, "width": 900.0})
    );
    t.apply(&mut tool, call).unwrap();
    // Distance à la fin du mur : la porte se déplace.
    assert!(tool.pick(TemporaryId::OffsetEnd));
    let call = typed(&mut tool, "200").unwrap();
    t.apply(&mut tool, call).unwrap();
    assert_eq!(t.opening(door), (5000.0 - 900.0 - 2000.0, 900.0));
    assert_eq!(t.log, ["opening.update", "opening.update"]);
}

#[test]
fn req06_longueur_de_mur_depart_fixe() {
    let mut t = T::new();
    let w = t.wall([1000.0, 0.0], [1000.0, 4000.0]);
    let mut tool = t.tool();
    tool.select(&t.ws.docs[&t.doc].project, w).unwrap();
    assert!(tool.pick(TemporaryId::Length));
    let call = typed(&mut tool, "450").unwrap();
    assert_eq!(call.command, "wall.update");
    t.apply(&mut tool, call).unwrap();
    assert_eq!(t.wall_ends(w), ([1000.0, 0.0], [1000.0, 4500.0]));
    // Choix contraire : la fin reste fixe.
    tool.keep_far = true;
    assert!(tool.pick(TemporaryId::Length));
    let call = typed(&mut tool, "300").unwrap();
    t.apply(&mut tool, call).unwrap();
    assert_eq!(t.wall_ends(w), ([1000.0, 1500.0], [1000.0, 4500.0]));
}

#[test]
fn req06_distance_au_voisin_deplace_le_mur_selectionne() {
    let mut t = T::new();
    let south = t.wall([0.0, 0.0], [5000.0, 0.0]);
    let w = t.wall([0.0, 3000.0], [5000.0, 3000.0]);
    let mut tool = t.tool();
    tool.select(&t.ws.docs[&t.doc].project, w).unwrap();
    assert!(tool.pick(TemporaryId::NeighborRight));
    let call = typed(&mut tool, "250").unwrap();
    t.apply(&mut tool, call).unwrap();
    // Distance libre 2500 : axe à 2500 + 2 × 100.
    assert_eq!(t.wall_ends(w), ([0.0, 2700.0], [5000.0, 2700.0]));
    assert_eq!(t.wall_ends(south), ([0.0, 0.0], [5000.0, 0.0]));
}

#[test]
fn req07_valeur_impossible_erreur_traduite_porte_inchangee() {
    let mut t = T::new();
    let (_, door) = t.door();
    let mut tool = t.tool();
    tool.select(&t.ws.docs[&t.doc].project, door).unwrap();
    assert!(tool.pick(TemporaryId::Width));
    // 4,5 m de large à 1 m du début : la porte sortirait du mur.
    let call = typed(&mut tool, "450").unwrap();
    let e = t.apply(&mut tool, call).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    let msg = tool.error().expect("message affiché");
    assert!(msg.starts_with("L'ouverture dépasse du mur"), "{msg}");
    assert_eq!(t.opening(door), (1000.0, 830.0));
    // La saisie reste ouverte pour corriger ; Échap la ferme sans rien appeler.
    assert_eq!(tool.active(), Some(TemporaryId::Width));
    assert!(tool.handle(ToolEvent::Escape).is_none());
    assert_eq!(tool.active(), None);
    assert_eq!(tool.dimensions().len(), 3);
    // Saisie illisible : message, aucun appel.
    assert!(tool.pick(TemporaryId::Width));
    assert!(typed(&mut tool, "abc").is_none());
    assert!(tool.error().unwrap().contains("abc"));
    assert_eq!(t.log, ["opening.update"]);
}

#[test]
fn req09_expressions() {
    assert_eq!(eval_expression("350-7"), Some(343.0));
    assert_eq!(eval_expression("120/2"), Some(60.0));
    assert_eq!(eval_expression("(1 + 2) × 3"), Some(9.0));
    assert_eq!(eval_expression("2,5*2"), Some(5.0));
    assert_eq!(eval_expression("10 ÷ 4"), Some(2.5));
    assert_eq!(eval_expression("-(3-5)"), Some(2.0));
    assert_eq!(eval_expression("2+3*4"), Some(14.0));
    for bad in [
        "", "1/0", "2+", "(1", "1)", "abc", "1e3", "exit()", "1..2", "2 3",
    ] {
        assert_eq!(eval_expression(bad), None, "{bad}");
    }
    assert_eq!(eval_expression(&"(".repeat(100)), None);
    assert_eq!(eval_length("350-7", LengthUnit::Centimeter), Some(3430.0));
    assert_eq!(eval_length("1,2m+30cm", LengthUnit::Centimeter), None);
    assert_eq!(eval_length("120/2 cm", LengthUnit::Millimeter), Some(600.0));
    assert_eq!(eval_length("2-5", LengthUnit::Millimeter), None);
    // Dans l'outil : « 350-7 » appliqué comme 343 cm.
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [5000.0, 0.0]);
    let mut tool = t.tool();
    tool.select(&t.ws.docs[&t.doc].project, w).unwrap();
    tool.pick(TemporaryId::Length);
    let call = typed(&mut tool, "350-7").unwrap();
    assert_eq!(call.input["end"], json!([3430.0, 0.0]));
}
