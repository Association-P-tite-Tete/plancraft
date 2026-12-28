//! Hauteur d'une lucarne pendante laissée vide : elle suit la fenêtre, 200 mm au-dessus d'elle.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_geom::roof::{level_roofs, RoofGeometry};
use plancraft_model::{Dormer, Level, Project};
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
    roof: Value,
}

impl T {
    fn empty() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            reg,
            ws,
            doc,
            roof: Value::Null,
        }
    }

    /// Maison 10 × 10 m (faces extérieures), deux pans à 45°, débord de 400 mm,
    /// murs de 2,50 m.
    fn new() -> Self {
        let mut t = Self::empty();
        let l0 = t.level().id;
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 9900], [100, 9900]], "closed": true, "thickness": 200, "height": 2500}),
        );
        t.roof = t.run(
            "roof.generate",
            json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 400, "thickness": 250, "verge_overhang": 0}),
        )["roof_id"]
            .clone();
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
}

impl T {
    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }
    fn level(&self) -> &Level {
        &self.project().levels[0]
    }
    fn geometry(&self) -> RoofGeometry {
        level_roofs(self.project(), self.level()).remove(0)
    }
    /// Lucarne pendante sans hauteur saisie.
    fn create(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut v = json!({"roof_id": self.roof, "plane_id": 0, "kind": "gable", "position": [5000, 300], "width_mm": 1400, "placement": "hanging"});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        self.exec("dormer.create", v)
    }
    fn dormer(&self) -> &Dormer {
        &self.level().roofs[0].dormers[0]
    }
    /// Altitude du haut de la façade, là où commence le petit toit.
    fn eave(&self) -> f64 {
        let g = self.geometry();
        assert_eq!(g.dormers.len(), 1, "lucarne pas dessinée");
        let pan = g.pans.iter().find(|x| x.edge == 0).unwrap();
        pan.top(self.dormer().position) + self.dormer().height
    }
    fn at(&self, z: f64) {
        assert!(
            (self.eave() - z).abs() < 0.1,
            "{} au lieu de {z}",
            self.eave()
        );
    }
}

/// Fenêtre de 900 mm de 0,30 m à `top`.
fn window(top: f64) -> Value {
    json!({"bay": {"kind": "window", "width_mm": 900, "height_mm": top - 300.0, "sill_mm": 300}})
}

/// Toutes les formes à toit propre, avec une fenêtre ou une porte-fenêtre.
#[test]
fn juste_au_dessus_de_la_fenetre() {
    let kinds = "gable hip shed reverse half_hip trapezoid pediment arched";
    for kind in kinds.split(' ') {
        let door = json!({"kind": "door", "width_mm": 900, "height_mm": 3300});
        for bay in [window(3300.0)["bay"].clone(), door] {
            let mut t = T::new();
            let what = format!("{kind} {bay}");
            let made = t.create(json!({"kind": kind, "width_mm": 1200, "bay": bay}));
            assert!(made.is_ok(), "{what} : {made:?}");
            t.at(3500.0);
        }
    }
}

/// La fenêtre change, la lucarne la suit ; un seul geste annule les deux.
#[test]
fn suit_la_fenetre() {
    let mut t = T::new();
    let id = t.create(window(3300.0)).unwrap()["opening_id"].clone();
    for top in [3600.0, 3100.0] {
        let before = t.level().clone();
        t.run(
            "opening.update",
            json!({"opening_id": id, "height": top - 300.0}),
        );
        t.at(top + 200.0);
        let after = t.level().clone();
        t.run("history.undo", json!({}));
        assert_eq!(t.level(), &before);
        t.run("history.redo", json!({}));
        assert_eq!(t.level(), &after);
    }
    // Pente du toit : le pied de la façade bouge, pas son haut.
    let roof = t.roof.clone();
    t.run("roof.update", json!({"roof_id": roof, "pitch_deg": 40}));
    t.at(3300.0);
    // Plus haute que le toit de la maison : refusée, comme avant.
    let e = t.exec("opening.update", json!({"opening_id": id, "height": 9000}));
    assert!(e.is_err());
    t.at(3300.0);
}

/// Fenêtres posées après la lucarne : la plus haute commande.
#[test]
fn suit_la_plus_haute() {
    let mut t = T::new();
    t.create(json!({"width_mm": 2400})).unwrap();
    assert_eq!(t.dormer().height, 1000.0);
    let wall = t.level().walls[0].id;
    let mut place = |offset: f64, height: f64| {
        t.run(
            "window.place",
            json!({"wall_id": wall, "offset": offset, "width": 800, "height": height, "sill": 300, "kind": "single"}),
        );
        t.eave()
    };
    assert!((place(3950.0, 2700.0) - 3200.0).abs() < 0.1);
    assert!((place(5050.0, 2900.0) - 3400.0).abs() < 0.1);
}

/// Une hauteur saisie ne bouge plus ; la vider remet la lucarne au-dessus de sa fenêtre.
#[test]
fn hauteur_saisie_gardee() {
    let mut t = T::new();
    let mut input = window(3300.0);
    input["height_mm"] = json!(1200);
    let out = t.create(input).unwrap();
    let (id, bay) = (out["dormer_id"].clone(), out["opening_id"].clone());
    t.run("opening.update", json!({"opening_id": bay, "height": 2900}));
    assert_eq!(t.dormer().height, 1200.0);
    t.run("dormer.update", json!({"dormer_id": id, "height_mm": null}));
    t.at(3400.0);
    t.run("dormer.update", json!({"dormer_id": id, "width_mm": 1300}));
    t.at(3400.0);
    t.run("dormer.update", json!({"dormer_id": id, "height_mm": 1100}));
    t.run("opening.update", json!({"opening_id": bay, "height": 2800}));
    assert_eq!(t.dormer().height, 1100.0);
}

/// Un petit toit épais ne descend pas devant la fenêtre.
#[test]
fn sous_un_toit_epais() {
    let mut t = T::new();
    let mut input = window(3300.0);
    input["roof_thickness_mm"] = json!(200);
    t.create(input).unwrap();
    t.at(3300.0 + 200.0 * 2f64.sqrt() + 50.0);
}

/// Sur le toit ou sans fenêtre : la hauteur de départ de la forme.
#[test]
fn hauteur_de_depart() {
    for (kind, height) in [("gable", 1000.0), ("shed", 900.0), ("oculus", 600.0)] {
        let mut t = T::new();
        t.create(json!({"kind": kind, "placement": "roof", "position": [5000, 1200]}))
            .unwrap();
        assert_eq!(t.dormer().height, height, "{kind}");
    }
}

/// Mur de 600 mm : à la face intérieure, le toit de la maison ne coupe pas les coins de la fenêtre.
#[test]
fn degagee_a_travers_un_mur_epais() {
    for kind in ["gable", "hip", "shed", "reverse", "arched"] {
        let mut t = T::new();
        for w in t.level().walls.iter().map(|w| w.id).collect::<Vec<_>>() {
            t.run("wall.update", json!({"wall_id": w, "thickness": 600}));
        }
        t.create(json!({"kind": kind, "width_mm": 1000, "bay": window(2950.0)["bay"]}))
            .unwrap();
        let g = t.geometry();
        let d = &g.dormers[0];
        let x = t.dormer().position[0];
        let inner = 405.0; // face intérieure (0,40 m) et 5 mm
        for q in [[x - 440.0, inner], [x, inner], [x + 440.0, inner]] {
            assert!(
                d.openings()
                    .any(|r| plancraft_geom::ceiling::contains(&vec![r.to_vec()], q)),
                "{kind} {q:?} hors de {:?}",
                d.openings().collect::<Vec<_>>()
            );
        }
    }
}

/// `object.get` dit si la hauteur suit la fenêtre ; jamais pour une forme qui a ses proportions.
#[test]
fn suivi_rendu_par_la_lecture() {
    for (kind, follows) in [("gable", true), ("shed", true), ("oculus", false)] {
        let mut t = T::new();
        let bay = match follows {
            true => window(3300.0),
            false => json!({}),
        };
        let mut input = bay;
        input["kind"] = json!(kind);
        let id = t.create(input).unwrap()["dormer_id"].clone();
        let read = |t: &mut T| {
            let o = t.run("object.get", json!({"object_id": id}));
            o["object"]["properties"]["height_follows_bay"].clone()
        };
        assert_eq!(read(&mut t), json!(follows), "{kind}");
        t.run("dormer.update", json!({"dormer_id": id, "height_mm": 1000}));
        assert_eq!(read(&mut t), json!(false), "{kind}");
    }
}
