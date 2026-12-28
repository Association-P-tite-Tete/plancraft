//! Tests de la story S15.4 : toiture simple générée (tableau « Vérification »).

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
    l0: String,
}

impl T {
    fn new() -> Self {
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
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        Self { reg, ws, doc, l0 }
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
    /// Murs de 200 dont les faces extérieures font le rectangle 10 × 8 m ; identifiants des murs
    /// sud, est, nord, ouest.
    fn house(&mut self) -> Vec<String> {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
    fn generate(&mut self, extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "shape": "gable", "pitch_deg": 35,
            "eave_overhang": 0, "verge_overhang": 0, "thickness": 250});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("roof.generate", input)
    }
    fn listed(&mut self) -> Value {
        self.run("roof.list", json!({}))["roofs"].clone()
    }
}

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() < eps
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn extent(pans: &Value, axis: usize) -> (f64, f64) {
    let vals: Vec<f64> = pans
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["pieces"].as_array().unwrap().iter())
        .flat_map(|piece| {
            piece["outline"]
                .as_array()
                .unwrap()
                .iter()
                .map(move |q| f(&q[axis]))
        })
        .collect();
    (
        vals.iter().copied().fold(f64::INFINITY, f64::min),
        vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    )
}

/// REQ-01, REQ-03 : rectangle 10 × 8 m, toiture qui le couvre, faîtage parallèle au côté de
/// 10 m ; annulation et rétablissement.
#[test]
fn req01_req03_generation_et_annulation() {
    let mut t = T::new();
    t.house();
    let out = t.generate(json!({}));
    assert_eq!(out["warnings"], json!([]));
    let roofs = t.listed();
    assert_eq!(roofs.as_array().unwrap().len(), 1);
    let c = &roofs[0]["computed"];
    assert_eq!(extent(&c["pans"], 0), (0.0, 10_000.0));
    assert_eq!(extent(&c["pans"], 1), (0.0, 8_000.0));
    let ridge = &c["ridge"];
    assert!(close(f(&ridge[0][1]), 4000.0, 1e-6) && close(f(&ridge[1][1]), 4000.0, 1e-6));
    assert!(close(
        (f(&ridge[1][0]) - f(&ridge[0][0])).abs(),
        10_000.0,
        1e-6
    ));
    t.run("history.undo", json!({}));
    assert_eq!(t.listed(), json!([]));
    t.run("history.redo", json!({}));
    assert_eq!(t.listed()[0]["roof_id"], out["roof_id"]);
}

/// REQ-02 : quatre pans.
#[test]
fn req02_quatre_pans() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"shape": "hip"}));
    let c = &t.listed()[0]["computed"];
    assert_eq!(c["pans"].as_array().unwrap().len(), 4);
    assert_eq!(c["gables"], json!([]));
}

/// REQ-04 : 35° sur 8 m sans débord, faîtage 2,80 m au-dessus de l'égout ; la pente en
/// pourcentage donne la même toiture.
#[test]
fn req04_pente() {
    let mut t = T::new();
    t.house();
    t.generate(json!({}));
    let c = &t.listed()[0]["computed"];
    let eave_top = f(&c["eave_z"]) + f(&c["vertical_thickness"]);
    let rise = f(&c["ridge"][0][2]) - eave_top;
    assert!(
        close(rise, 4000.0 * 35f64.to_radians().tan(), 1e-6),
        "{rise}"
    );
    assert!(close(rise, 2800.0, 1.0));
    let mut t2 = T::new();
    t2.house();
    let pct = 35f64.to_radians().tan() * 100.0;
    t2.generate(json!({"pitch_deg": null, "pitch_pct": pct}));
    let r = &t2.listed()[0];
    assert!(close(f(&r["roof"]["pitch_deg"]), 35.0, 1e-9));
    // Les deux formes à la fois : refusé.
    let e = t2
        .exec(
            "roof.generate",
            json!({"level_id": t2.l0, "shape": "gable", "pitch_deg": 30, "pitch_pct": 50}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-05 : débord d'égout 400 (et de rive 300).
#[test]
fn req05_debords() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"eave_overhang": 400, "verge_overhang": 300}));
    let c = &t.listed()[0]["computed"];
    assert_eq!(extent(&c["pans"], 1), (-400.0, 8_400.0));
    assert_eq!(extent(&c["pans"], 0), (-300.0, 10_300.0));
}

/// REQ-06 : complexe de 250 mm (épaisseur perpendiculaire au pan).
#[test]
fn req06_epaisseur() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"thickness": 250}));
    let c = &t.listed()[0]["computed"];
    assert!(close(
        f(&c["vertical_thickness"]) * 35f64.to_radians().cos(),
        250.0,
        1e-9
    ));
    let id = t.listed()[0]["roof_id"].clone();
    t.run("roof.update", json!({"roof_id": id, "thickness": 300}));
    assert_eq!(t.listed()[0]["roof"]["thickness"], json!(300.0));
    t.run("history.undo", json!({}));
    assert_eq!(t.listed()[0]["roof"]["thickness"], json!(250.0));
}

/// REQ-07 : les murs pignons montent au rampant, sans que les murs changent ; supprimer la
/// toiture les rend à leur hauteur.
#[test]
fn req07_pignons_reversibles() {
    let mut t = T::new();
    let walls = t.house();
    let before = t.ws.docs[&t.doc].project.levels[0].walls.clone();
    let id = t.generate(json!({}))["roof_id"].clone();
    let c = &t.listed()[0]["computed"];
    let mut gables: Vec<String> = c["gables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["wall_id"].as_str().unwrap().to_owned())
        .collect();
    gables.sort();
    let mut expected = vec![walls[1].clone(), walls[3].clone()];
    expected.sort();
    assert_eq!(gables, expected, "murs est et ouest");
    for g in c["gables"].as_array().unwrap() {
        assert!(close(f(&g["base"]), 2500.0, 1e-9));
        assert!(close(
            f(&g["top"]),
            2500.0 + 4000.0 * 35f64.to_radians().tan(),
            1e-6
        ));
    }
    assert_eq!(
        t.ws.docs[&t.doc].project.levels[0].walls, before,
        "murs inchangés"
    );
    t.run("roof.delete", json!({"roof_id": id}));
    assert_eq!(t.listed(), json!([]));
    t.run("history.undo", json!({}));
    assert_eq!(t.listed()[0]["roof_id"], id);
}

/// REQ-08 : maison en L, toiture rectangulaire signalée `roof_simplified`.
#[test]
fn req08_maison_en_l() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 4900], [5100, 4900], [5100, 7900], [100, 7900]], "closed": true, "thickness": 200}),
    );
    let out = t.generate(json!({}));
    assert_eq!(out["warnings"], json!(["roof_simplified"]));
    let c = &t.listed()[0]["computed"];
    assert_eq!(c["warnings"], json!(["roof_simplified"]));
    assert_eq!(c["rectangle"].as_array().unwrap().len(), 4);
    assert_eq!(extent(&c["pans"], 0), (0.0, 10_000.0));
}

impl T {
    /// Murs fermés de faces extérieures `[x0, y0]` à `[x1, y1]`.
    fn block(&mut self, [x0, y0]: [i32; 2], [x1, y1]: [i32; 2]) -> Vec<Value> {
        let l0 = self.l0.clone();
        let (a, b, c, d) = (x0 + 100, y0 + 100, x1 - 100, y1 - 100);
        let points = json!([[a, b], [c, b], [c, d], [a, d]]);
        let input = json!({"level_id": l0, "points": points, "closed": true, "thickness": 200, "height": 2500});
        let out = self.run("wall.create", input);
        out["wall_ids"].as_array().unwrap().clone()
    }
    /// Rectangle, pans et avertissements de la toiture `k`.
    fn roof(&mut self, k: usize) -> (Value, Value, Value) {
        let c = self.listed()[k]["computed"].clone();
        let of = |x: &str| c[x].clone();
        (of("rectangle"), of("pans"), of("warnings"))
    }
}

/// Un muret de jardin tracé après coup, ou resté en place, ne change pas le toit et n'appelle
/// aucun avis (#726).
#[test]
fn muret_detache() {
    let mut t = T::new();
    t.house();
    let l0 = t.l0.clone();
    t.generate(json!({}));
    let before = t.roof(0);
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[40000, 0], [46000, 0]], "thickness": 200, "height": 1200}),
    );
    assert_eq!(t.roof(0), before);
    assert_eq!(before.2, json!([]));
}

/// Un mur de jardin accolé, même bien plus long que la maison, ne l'ouvre pas, ne porte pas de toit et
/// ne la relie pas au garage ; une maison en L à longues ailes est fermée (#726).
#[test]
fn murs_de_jardin_accoles() {
    let whole = json!([[0.0, 0.0], [10000.0, 0.0], [10000.0, 8000.0], [0.0, 8000.0]]);
    for garden in [
        json!([[10_000, 4000], [30_000, 4000]]),
        json!([[9900, 100], [30_000, 100]]),
        json!([
            [10_000, 1000],
            [30_000, 1000],
            [30_000, 20_000],
            [5000, 20_000]
        ]),
        // Jusqu'au garage.
        json!([[10_000, 1000], [40_000, 1000]]),
    ] {
        for late in [false, true] {
            let mut t = T::new();
            t.house();
            t.block([40_000, 0], [42_000, 2000]);
            let l0 = t.l0.clone();
            let wall = json!({"level_id": l0, "points": garden, "thickness": 200, "height": 1800});
            if late {
                t.generate(json!({}));
                t.run("wall.create", wall);
            } else {
                t.run("wall.create", wall);
                t.generate(json!({}));
            }
            let (rect, _, warnings) = t.roof(0);
            let label = format!("{garden} {late}");
            assert_eq!(rect, whole, "{label}");
            assert_eq!(warnings, json!(["roof_walls_uncovered"]), "{label}");
        }
    }
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.block([40_000, 0], [42_000, 2000]);
    let points = json!([
        [100, 100],
        [19_900, 100],
        [19_900, 3900],
        [3900, 3900],
        [3900, 19_900],
        [100, 19_900]
    ]);
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": points, "closed": true, "thickness": 200, "height": 2500}),
    );
    t.generate(json!({}));
    let (rect, _, warnings) = t.roof(0);
    assert_eq!(rect[2], json!([20_000.0, 20_000.0]));
    assert_eq!(warnings, json!(["roof_walls_uncovered", "roof_simplified"]));
}

/// Mur épais coupé tout près d'un angle : son bout, sans pièce devant lui, reste du bâtiment.
#[test]
fn bout_de_mur_dans_un_angle() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let points = json!([[0, 0], [9450, 0], [10_000, 0], [10_000, 8000], [0, 8000]]);
    let out = t.run(
        "wall.create",
        json!({"level_id": l0, "points": points, "closed": true, "thickness": 575, "height": 2500}),
    );
    let roof = t.generate(json!({}));
    assert_eq!(roof["wall_ids"], out["wall_ids"]);
    assert_eq!(t.roof(0).0[1], json!([10_287.5, -287.5]));
}

/// Un placard fermé dans une maison ouverte n'en prend pas le toit, à un ou à quatre murs à lui.
#[test]
fn placard_dans_une_maison_ouverte() {
    for closet in [
        json!([[1500, 100], [1500, 1500], [100, 1500]]),
        json!([
            [300, 300],
            [1700, 300],
            [1700, 1700],
            [300, 1700],
            [300, 300]
        ]),
    ] {
        let mut t = T::new();
        let walls = t.house();
        let l0 = t.l0.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": closet, "thickness": 200, "height": 2500}),
        );
        t.generate(json!({}));
        let before = t.roof(0);
        assert_eq!(before.0[2], json!([10_000.0, 8000.0]));
        // Le mur nord disparaît, puis revient.
        t.run("wall.delete", json!({"wall_id": walls[2]}));
        let after = t.roof(0);
        assert_eq!((&after.0, &after.1), (&before.0, &before.1), "{closet}");
        assert_eq!(after.2, json!(["roof_building_open"]), "{closet}");
    }
}

/// Maison supprimée, d'un coup ou mur après mur : le toit n'est plus dessiné et un avis le dit ; il ne
/// va ni sur le garage ni sur un abri construit ailleurs, et revient sur la maison retracée (#726).
#[test]
fn maison_supprimee_puis_retracee() {
    let notices = |t: &T| {
        let p = &t.ws.docs[&t.doc].project;
        let all = plancraft_commands::roof::notices(p);
        all.into_iter().map(|n| n.warnings).collect::<Vec<_>>()
    };
    for one_by_one in [false, true] {
        let mut t = T::new();
        let walls = t.house();
        t.block([20_000, 0], [26_000, 5000]);
        t.generate(json!({}));
        let before = t.roof(0);
        if one_by_one {
            for (k, w) in walls.iter().enumerate() {
                t.run("wall.delete", json!({"wall_id": w}));
                if k < 3 {
                    let open = t.roof(0).2;
                    assert_eq!(open[0], "roof_building_open", "{k}");
                }
            }
        } else {
            t.run("wall.delete", json!({"wall_ids": walls}));
        }
        let missing = || vec![vec!["roof_walls_missing".to_owned()]];
        assert_eq!(t.listed()[0]["error"], "no_exterior_walls");
        assert_eq!(notices(&t), missing());
        t.block([40_000, 0], [70_000, 20_000]);
        assert_eq!(notices(&t), missing());
        t.house();
        assert_eq!(t.roof(0), before, "{one_by_one}");
        t.run("history.undo", json!({}));
        assert_eq!(notices(&t), missing());
    }
}

/// Maison ouverte puis déplacée : son toit l'attend à sa nouvelle place, pas à l'ancienne.
#[test]
fn maison_ouverte_deplacee_puis_retracee() {
    let mut t = T::new();
    let walls = t.house();
    t.generate(json!({}));
    t.run("wall.delete", json!({"wall_id": walls[3]}));
    t.run(
        "edit.move",
        json!({"ids": walls[..3], "vector": [30_000, 0]}),
    );
    t.run("wall.delete", json!({"wall_ids": walls[..3]}));
    t.house();
    assert_eq!(t.listed()[0]["error"], "no_exterior_walls");
    t.block([30_000, 0], [40_000, 8000]);
    assert_eq!(t.roof(0).0[0], json!([30_000.0, 0.0]));
}

/// Toit posé sur une maison pas encore fermée : il la garde quand un garage se ferme avant elle.
#[test]
fn toit_pose_avant_la_fermeture() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run("wall.create", json!({"level_id": l0, "points": [[9900, 100], [100, 100], [100, 7900], [9900, 7900]], "thickness": 200, "height": 2500}));
    t.generate(json!({}));
    t.block([20_000, 0], [26_000, 5000]);
    assert_eq!(t.roof(0).0[0], json!([0.0, 0.0]));
    t.run("wall.create", json!({"level_id": l0, "points": [[9900, 100], [9900, 7900]], "thickness": 200, "height": 2500}));
    let (rect, _, warnings) = t.roof(0);
    assert_eq!(rect[2], json!([10_000.0, 8000.0]));
    assert_eq!(warnings, json!(["roof_walls_uncovered"]));
}

/// Deux murs supprimés : l'avis « maison non fermée » reste (#726).
#[test]
fn deux_murs_supprimes() {
    for pair in [[0, 1], [0, 2], [1, 3]] {
        let mut t = T::new();
        let walls = t.house();
        t.generate(json!({}));
        let before = t.roof(0);
        t.run("wall.delete", json!({"wall_ids": pair.map(|k| &walls[k])}));
        let after = t.roof(0);
        // À une demi-épaisseur de mur près : l'angle des murs supprimés n'est plus rempli.
        for (a, b) in (0..4).flat_map(|k| [(k, 0), (k, 1)]) {
            assert!(
                close(f(&after.0[a][b]), f(&before.0[a][b]), 101.0),
                "{pair:?}"
            );
        }
        assert_eq!(after.2, json!(["roof_building_open"]), "{pair:?}");
    }
}

/// Un petit jeu, jusqu'à l'accrochage du dessin (50 mm), n'ouvre pas la maison ; au-delà, le toit reste
/// en place et un avis le dit, qu'un abri fermé soit à côté ou non (#726).
#[test]
fn maison_entrouverte() {
    for by_side in [false, true] {
        for (gap, open) in [(3, false), (49, false), (60, true), (1500, true)] {
            let mut t = T::new();
            let walls = t.house();
            t.block([20_000, 0], [22_000, 2000]);
            let roof = t.generate(json!({}))["roof_id"].clone();
            if by_side {
                t.run(
                    "roof.plane.update",
                    json!({"roof_id": roof, "plane_id": 0, "slope_deg": 40}),
                );
            }
            let before = t.roof(0);
            assert_eq!(before.2, json!(["roof_walls_uncovered"]));
            // Le mur sud s'arrête avant l'angle.
            t.run(
                "wall.update",
                json!({"wall_id": walls[0], "end": [9800 - gap, 100]}),
            );
            let after = t.roof(0);
            let label = format!("{gap} {by_side}");
            assert_eq!((&after.0, &after.1), (&before.0, &before.1), "{label}");
            let want = if open {
                json!(["roof_building_open", "roof_walls_uncovered"])
            } else {
                json!(["roof_walls_uncovered"])
            };
            assert_eq!(after.2, want, "{label}");
        }
    }
}

/// Mur coupé avec un jeu de 3 mm, avant la pose : la maison reste le bâtiment à couvrir.
#[test]
fn petit_jeu_avant_la_pose() {
    let mut t = T::new();
    let walls = t.house();
    let l0 = t.l0.clone();
    t.block([20_000, 0], [22_000, 2000]);
    t.run(
        "wall.update",
        json!({"wall_id": walls[0], "end": [5000, 100]}),
    );
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[5003, 100], [9900, 100]], "thickness": 200, "height": 2500}),
    );
    t.generate(json!({}));
    let (rect, _, warnings) = t.roof(0);
    assert_eq!(
        rect,
        json!([[0.0, 0.0], [10000.0, 0.0], [10000.0, 8000.0], [0.0, 8000.0]])
    );
    assert_eq!(warnings, json!(["roof_walls_uncovered"]));
}

/// Un mur supprimé laisse le toit en place, avec un avis ; le remettre l'efface (#726).
#[test]
fn mur_supprime() {
    for k in 0..4 {
        let mut t = T::new();
        let walls = t.house();
        t.block([20_000, 0], [22_000, 2000]);
        t.generate(json!({}));
        let before = t.roof(0);
        t.run("wall.delete", json!({"wall_id": walls[k]}));
        let after = t.roof(0);
        assert_eq!((&after.0, &after.1), (&before.0, &before.1), "{k}");
        assert_eq!(
            after.2,
            json!(["roof_building_open", "roof_walls_uncovered"])
        );
        t.run("history.undo", json!({}));
        assert_eq!(t.roof(0), before);
    }
}

/// Une annexe agrandie au-delà de la maison ne prend pas son toit (#726).
#[test]
fn annexe_agrandie() {
    let mut t = T::new();
    t.house();
    let annex = t.block([20_000, 0], [22_000, 2000]);
    t.generate(json!({}));
    let before = t.roof(0);
    t.run("wall.delete", json!({"wall_ids": annex}));
    t.block([20_000, 0], [50_000, 20_000]);
    assert_eq!(t.roof(0), before);
}

impl T {
    /// Rend la toiture du niveau à l'état d'un projet d'avant : elle ne retient pas de murs.
    fn older(&mut self) {
        let p = &mut self.ws.docs.get_mut(&self.doc).unwrap().project;
        for r in &mut p.levels[0].roofs {
            r.walls.clear();
        }
    }

    /// Étendue en `x` et en `y` de la première toiture, au mm, et ses avertissements.
    fn reach(&mut self) -> Value {
        let (ring, _, warnings) = self.roof(0);
        let ring = ring.as_array().unwrap();
        let range = |k: usize| {
            let v = ring.iter().map(|q| f(&q[k]));
            let (lo, hi) = (
                v.clone().fold(f64::MAX, f64::min),
                v.fold(f64::MIN, f64::max),
            );
            json!([lo.round() as i64, hi.round() as i64])
        };
        json!({"x": range(0), "y": range(1), "warnings": warnings})
    }
}

/// #726 : vingt-six plans, maisons mitoyennes, garages, porches, murets, hangars. Une toiture d'un
/// projet d'avant garde l'emprise qu'elle avait ; une toiture neuve se pose sur le bâtiment. Une toiture
/// d'avant ne change pas non plus quand un mur bouge, et prend l'emprise neuve sur demande.
#[test]
fn vingt_six_plans() {
    let plans: Vec<Value> = serde_json::from_str(include_str!("data/roof_buildings.json")).unwrap();
    assert_eq!(plans.len(), 26);
    let mut wrong = Vec::new();
    for plan in &plans {
        let mut t = T::new();
        for w in plan["walls"].as_array().unwrap() {
            let l0 = t.l0.clone();
            t.run(
                "wall.create",
                json!({"level_id": l0, "points": w["points"], "closed": w["closed"], "thickness": 200, "height": 2500}),
            );
        }
        t.generate(json!({}));
        let kept = t.reach();
        if kept != plan["new"] {
            wrong.push(format!("{} neuf {kept}", plan["name"]));
        }
        t.older();
        let older = t.reach();
        if older != plan["older"] {
            wrong.push(format!("{} ancien {older}", plan["name"]));
        }
        let p = &t.ws.docs[&t.doc].project;
        let roof = p.levels[0].roofs[0].id;
        let choices = plancraft_commands::roof::choices(p, roof);
        if let [c] = choices.as_slice() {
            assert_eq!(c.key, "follow");
            t.run(
                "roof.update",
                json!({"roof_id": roof, "wall_ids": c.wall_ids}),
            );
            assert_eq!(t.reach(), kept, "{}", plan["name"]);
        } else {
            println!("{} sans choix", plan["name"]);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// #726 : un auvent ou un porche accolé, qui ne ferme aucune pièce, est couvert sur demande, à la pose
/// ou ensuite ; seul, ou avec un muret détaché, il est refusé.
#[test]
fn murs_accoles_couverts_sur_demande() {
    let mut t = T::new();
    let house = t.house();
    let l0 = t.l0.clone();
    let wall = |t: &mut T, points: Value| {
        let input = json!({"level_id": l0, "points": points, "thickness": 200, "height": 2500});
        t.run("wall.create", input)["wall_ids"]
            .as_array()
            .unwrap()
            .clone()
    };
    let carport = wall(&mut t, json!([[9900, 100], [14_900, 100], [14_900, 5900]]));
    let lone = wall(&mut t, json!([[30_000, 0], [35_000, 0]]));
    t.generate(json!({}));
    assert_eq!(t.reach()["x"], json!([0, 10_000]));
    let id = t.listed()[0]["roof_id"].clone();
    for bad in [json!([]), json!(carport), json!([house[0], lone[0]])] {
        let e = t
            .exec("roof.update", json!({"roof_id": id, "wall_ids": bad}))
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_input", "/wall_ids")
        );
    }
    let p = &t.ws.docs[&t.doc].project;
    let choices = plancraft_commands::roof::choices(p, p.levels[0].roofs[0].id);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].key, "attached");
    let before = t.roof(0);
    t.run(
        "roof.update",
        json!({"roof_id": id, "wall_ids": choices[0].wall_ids}),
    );
    assert_eq!(t.reach()["x"], json!([0, 15_000]));
    let covered = t.roof(0);
    t.run("history.undo", json!({}));
    assert_eq!(t.roof(0), before);
    t.run("roof.delete", json!({"roof_id": id}));
    t.generate(json!({"wall_ids": [house[1], carport[0], carport[1]]}));
    assert_eq!(t.roof(0), covered);
    // Un seul des deux murs du porche, celui qui touche la maison ; l'autre seul n'y tient pas.
    let id = t.listed()[0]["roof_id"].clone();
    let far = json!({"roof_id": id, "wall_ids": [house[1], carport[1]]});
    assert_eq!(
        t.exec("roof.update", far).unwrap_err().code,
        "invalid_input"
    );
    t.run(
        "roof.update",
        json!({"roof_id": id, "wall_ids": [house[1], carport[0]]}),
    );
    assert_eq!(t.reach()["y"], json!([0, 8000]));
    // L'auvent supprimé, la toiture revient à la maison.
    t.run("wall.delete", json!({"wall_ids": carport}));
    assert_eq!(t.reach()["x"], json!([0, 10_000]));
}

/// Maison de 10 × 8 à toit réglé par côté : le nord à 50°, avec une lucarne et une fenêtre de toit.
fn sided(older: bool, walls: &[Value]) -> (T, Vec<String>) {
    let mut t = T::new();
    t.house();
    let l0 = t.l0.clone();
    let mut added = Vec::new();
    let build = |t: &mut T, added: &mut Vec<String>| {
        for points in walls {
            let w = json!({"level_id": l0, "points": points, "thickness": 200, "height": 2500});
            let out = t.run("wall.create", w);
            let ids = out["wall_ids"].as_array().unwrap().iter();
            added.extend(ids.map(|v| v.as_str().unwrap().to_owned()));
        }
    };
    if older {
        build(&mut t, &mut added);
    }
    t.generate(json!({}));
    if older {
        t.older();
    }
    let id = t.listed()[0]["roof_id"].clone();
    // Un premier réglage fait passer aux côtés du contour, numérotés autrement que ceux du rectangle.
    let plane = |t: &mut T, n: usize, slope: u32| {
        let input = json!({"roof_id": id, "plane_id": n, "slope_deg": slope});
        t.run("roof.plane.update", input);
    };
    plane(&mut t, 0, 35);
    let north = t.side([0.0, 1.0]);
    plane(&mut t, north, 50);
    if !older {
        t.run("dormer.create", json!({"roof_id": id, "plane_id": north, "kind": "gable", "position": [3000, 7200], "width_mm": 1200, "height_mm": 1000}));
        t.run("roof_window.place", json!({"roof_id": id, "plane_id": north, "position": [6000, 6500], "width_mm": 780, "height_mm": 980}));
        build(&mut t, &mut added);
    }
    (t, added)
}

impl T {
    /// Numéro du plus long côté de la première toiture qui regarde vers `n`.
    fn side(&mut self, n: [f64; 2]) -> usize {
        let all = self.sides();
        let facing = all.iter().enumerate().filter(|(_, s)| s.0 == n);
        facing.max_by(|a, b| a.1 .3.total_cmp(&b.1 .3)).unwrap().0
    }
    /// Type, pente et longueur au centimètre des côtés, à partir du plus long de la plus forte pente.
    fn kinds(&mut self) -> Vec<(String, f64, f64)> {
        let c = self.listed()[0]["computed"]["edges"].clone();
        let side = |e: &Value| {
            let (a, b) = (&e["segment"][0], &e["segment"][1]);
            let l = (f(&b[0]) - f(&a[0])).hypot(f(&b[1]) - f(&a[1]));
            let kind = e["kind"].as_str().unwrap().to_owned();
            (kind, f(&e["slope_deg"]), (l / 10.0).round())
        };
        let mut all: Vec<_> = c.as_array().unwrap().iter().map(side).collect();
        let first = (0..all.len()).max_by(|&i, &j| {
            let by = |k: usize| (all[k].1, all[k].2);
            by(i).partial_cmp(&by(j)).unwrap()
        });
        all.rotate_left(first.unwrap());
        all
    }
    /// Côtés de la première toiture : normale, type, pente, longueur.
    fn sides(&mut self) -> Vec<([f64; 2], String, f64, f64)> {
        let c = self.listed()[0]["computed"].clone();
        let edges = c["edges"].as_array().unwrap().iter();
        let side = |e: &Value| {
            let (a, b) = (&e["segment"][0], &e["segment"][1]);
            let v = [f(&b[0]) - f(&a[0]), f(&b[1]) - f(&a[1])];
            let l = v[0].hypot(v[1]);
            let n = [v[1] / l, -v[0] / l].map(|x| x.round() + 0.0);
            let kind = e["kind"].as_str().unwrap().to_owned();
            (n, kind, f(&e["slope_deg"]), l)
        };
        edges.map(side).collect()
    }
}

/// Une autre emprise garde les réglages par côté (#726) : le nord reste à 50°, égouts et pignons ne
/// s'échangent pas, la lucarne et la fenêtre de toit restent sur leur pan.
#[test]
fn autre_emprise_garde_les_cotes() {
    let near = json!([[9900, 100], [14_900, 100], [14_900, 5900]]);
    let west = json!([[100, 5900], [-4900, 5900], [-4900, 100]]);
    let porch = [
        json!([[3000, 0], [3000, -2500]]),
        json!([[6000, 0], [6000, -2500]]),
    ];
    let back = json!([[1000, 8000], [1000, 9000], [5000, 9000]]);
    let single = json!([[9900, 100], [14_900, 100]]);
    let cases = [
        vec![near],
        vec![west],
        porch.to_vec(),
        vec![back],
        vec![single],
    ];
    for (k, walls) in cases.iter().enumerate() {
        for older in [false, true] {
            // Le toit d'avant ne suivait pas le contour de deux bouts de mur : rien à garder.
            if older && k == 2 {
                continue;
            }
            let (mut t, added) = sided(older, walls);
            let warnings = t.reach()["warnings"].to_string();
            assert!(!warnings.contains("roof_sides_ignored"), "{k} {older}");
            let id = t.listed()[0]["roof_id"].clone();
            let before = t.listed();
            let p = &t.ws.docs[&t.doc].project;
            let roof = &p.levels[0].roofs[0];
            let choices = plancraft_commands::roof::choices(p, roof.id);
            let ids = match choices.first() {
                Some(c) => json!(c.wall_ids),
                // Un mur seul n'est pas proposé, mais se demande encore.
                None => {
                    assert_eq!(k, 4);
                    let own = roof.walls.iter().map(|w| w.to_string());
                    json!(own.chain(added.clone()).collect::<Vec<_>>())
                }
            };
            assert_eq!(choices.is_empty(), k == 4 && !older);
            let out = t.run("roof.update", json!({"roof_id": id, "wall_ids": ids}));
            for (n, kind, slope, _) in t.sides() {
                let want = if n[1] == 0.0 { "gable" } else { "eave" };
                assert_eq!(kind, want, "{k} {older} {n:?}");
                if n[1] != 0.0 {
                    let deg = if n[1] > 0.0 { 50.0 } else { 35.0 };
                    assert_eq!(slope, deg, "{k} {older} {n:?}");
                }
            }
            for bad in ["out_of_plane", "roof_sides_ignored"] {
                assert!(!out["warnings"].to_string().contains(bad), "{k} {out}");
            }
            if !older {
                // Le mur supprimé, la toiture revient à la maison, réglages compris.
                t.run("wall.delete", json!({"wall_ids": added}));
                let now = t.listed();
                for key in ["edges", "dormers", "windows"] {
                    let of = |l: &Value| l[0]["roof"][key].clone();
                    assert_eq!(of(&now), of(&before), "{k} {key}");
                }
            }
        }
    }
}

/// Un toit neuf sur la seule pièce fermée d'un grand bâtiment ouvert le dit, à la pose et dans les
/// messages ; le bâtiment refermé, il le couvre en entier (#726).
#[test]
fn petite_piece_d_un_batiment_ouvert() {
    let shed = json!([[0, 8000], [0, 0], [12_000, 0], [12_000, 8000]]);
    let house = json!([[0, 8000], [0, 0], [10_000, 0], [10_000, 8000]]);
    for (walls, room, end) in [
        (&shed, 3700, 12_000),
        (&shed, 5000, 12_000),
        (&house, 4000, 10_000),
    ] {
        for older in [false, true] {
            let mut t = T::new();
            let l0 = t.l0.clone();
            let office = json!([[0, room], [room, room], [room, 0]]);
            for points in [walls, &office] {
                let w = json!({"level_id": l0, "points": points, "thickness": 200, "height": 2500});
                t.run("wall.create", w);
            }
            let mut out = t.generate(json!({}));
            if older {
                t.older();
                assert!(!t.reach()["warnings"].to_string().contains("small_part"));
                let p = &t.ws.docs[&t.doc].project;
                let roof = p.levels[0].roofs[0].id;
                let c = plancraft_commands::roof::choices(p, roof);
                let input = json!({"roof_id": roof, "wall_ids": c[0].wall_ids});
                out = t.run("roof.update", input);
            }
            assert_eq!(out["warnings"], json!(["roof_small_part"]), "{room}");
            assert_eq!(t.reach()["x"], json!([-100, room + 100]));
            let shut = json!({"level_id": l0, "points": [[0, 8000], [end, 8000]], "thickness": 200, "height": 2500});
            t.run("wall.create", shut);
            let whole = json!({"x": [-100, end + 100], "y": [-100, 8100], "warnings": []});
            assert_eq!(t.reach(), whole, "{room}");
        }
    }
}

/// Mitoyens inclinés qui dépassent la maison, façade arrière en biais, tracée jusqu'à l'axe ou à la face
/// des mitoyens (#751) : le toit couvre la maison, ni moins ni la suite des mitoyens, à tout angle.
#[test]
fn facade_en_biais_entre_mitoyens_inclines() {
    // Inclinaison des mitoyens, angle de la façade arrière, dépassement, façade à l'axe, rotation.
    let plans = [
        (0.0f64, 5.0f64, 5000.0, true, 30.0f64),
        (0.0, 15.0, 5000.0, false, 0.0),
        (0.0, 30.0, 15_000.0, true, 0.0),
        (3.0, 0.0, 15_000.0, true, 45.0),
        (3.0, 5.0, 5000.0, false, 30.0),
        (3.0, 30.0, 15_000.0, false, 0.0),
        (10.0, 15.0, 5000.0, true, 0.0),
        (10.0, 15.0, 15_000.0, true, 45.0),
        (10.0, 30.0, 5000.0, false, 30.0),
        (-10.0, 30.0, 5000.0, true, 30.0),
        (-10.0, -15.0, 15_000.0, true, 0.0),
        (-10.0, -15.0, 5000.0, false, 45.0),
    ];
    let mut wrong = Vec::new();
    for (lean, back, beyond, on_axis, angle) in plans {
        let (u, b) = (lean.to_radians().sin_cos(), back.to_radians().sin_cos());
        let side = |x: f64, t: f64| [x + u.0 * t, u.1 * t];
        // Coins arrière : le gauche à 8 m, le droit où la façade coupe l'autre mitoyen.
        let left = side(0.0, 8000.0);
        let sin = b.1 * u.1 - b.0 * u.0;
        let depth = (b.1 * left[1] + b.0 * (8000.0 - left[0])) / sin;
        let right = side(8000.0, depth);
        let stop = if on_axis { 0.0 } else { 100.0 / sin };
        let turn = angle.to_radians().sin_cos();
        let r = |q: [f64; 2]| {
            let round = |v: f64| (v * 1000.0).round() / 1000.0;
            json!([
                round(q[0] * turn.1 - q[1] * turn.0),
                round(q[0] * turn.0 + q[1] * turn.1)
            ])
        };
        let mut t = T::new();
        let l0 = t.l0.clone();
        for [from, to] in [
            [[0.0, 0.0], side(0.0, 8000.0 + beyond)],
            [[8000.0, 0.0], side(8000.0, depth.max(8000.0) + beyond)],
            [[0.0, 0.0], [8000.0, 0.0]],
            [
                [left[0] + b.1 * stop, left[1] + b.0 * stop],
                [right[0] - b.1 * stop, right[1] - b.0 * stop],
            ],
        ] {
            let wall = json!({"level_id": l0, "points": [r(from), r(to)], "thickness": 200, "height": 2500});
            t.run("wall.create", wall);
        }
        t.generate(json!({}));
        let p = &t.ws.docs[&t.doc].project;
        let level = &p.levels[0];
        let covered = plancraft_geom::building::covered(p, level, &level.roofs[0]);
        let area = |ring: &[[f64; 2]]| plancraft_geom::signed_area(ring).abs() / 1e6;
        let got: f64 = covered.rings.iter().map(|ring| area(ring)).sum();
        // Tracé des axes, plus une demi-épaisseur tout autour ; les angles se tiennent à 0,2 m².
        let axes = [[0.0, 0.0], [8000.0, 0.0], right, left];
        let around: f64 = (0..4)
            .map(|k| (axes[k], axes[(k + 1) % 4]))
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .sum();
        let want = area(&axes) + around * 100.0 / 1e6;
        if !covered.closed || (got - want).abs() > 0.2 {
            wrong.push(format!(
                "{lean} {back} {beyond} {on_axis} {angle} : {got:.2} m² pour {want:.2}, fermé {}",
                covered.closed
            ));
        }
    }
    assert!(wrong.is_empty(), "{} :\n{}", wrong.len(), wrong.join("\n"));
}

/// Mitoyens dessinés à leur face, dedans ou dehors, qui dépassent une façade en biais tracée jusqu'à leur
/// tracé ou arrêtée à leur face : même surface couverte qu'à l'axe, quelle que soit la rotation.
#[test]
fn facade_en_biais_mitoyens_traces_a_la_face() {
    let mut wrong = Vec::new();
    for (alignment, side) in [("left", 1.0), ("right", -1.0)] {
        for back in [-30.0f64, -10.0, -2.0, 0.0, 2.0, 10.0, 30.0, 45.0] {
            for (same, at_face, beyond, turn) in [
                (true, false, 5000.0, 0.0f64),
                (false, false, 1000.0, 30.0),
                (true, true, 5000.0, 30.0),
                (true, true, 1000.0, 0.0),
            ] {
                // Tracé à la face intérieure : il n'y a pas d'autre face où s'arrêter.
                if at_face && alignment == "left" {
                    continue;
                }
                let (thick, rear) = (200.0, 300.0);
                let y = |x: f64| 9000.0 + x * back.to_radians().tan();
                let stop = if at_face { thick } else { 0.0 };
                let (s, c) = turn.to_radians().sin_cos();
                let r = |x: f64, y: f64| {
                    [x * c - y * s, x * s + y * c].map(|v| (v * 1000.0).round() / 1000.0)
                };
                let mut t = T::new();
                let l0 = t.l0.clone();
                let own = if same { alignment } else { "center" };
                for (points, th, al) in [
                    ([r(0.0, 0.0), r(8000.0, 0.0)], thick, alignment),
                    (
                        [r(8000.0, 0.0), r(8000.0, y(8000.0).max(9000.0) + beyond)],
                        thick,
                        alignment,
                    ),
                    (
                        [r(8000.0 - stop, y(8000.0 - stop)), r(stop, y(stop))],
                        rear,
                        own,
                    ),
                    (
                        [r(0.0, y(0.0).max(9000.0) + beyond), r(0.0, 0.0)],
                        thick,
                        alignment,
                    ),
                ] {
                    t.run("wall.create", json!({"level_id": l0, "points": points, "thickness": th, "height": 2500, "alignment": al}));
                }
                t.generate(json!({}));
                let (got, closed) = covered_area(&t);
                // Faces extérieures des quatre murs.
                let out = side * thick / 2.0 + thick / 2.0;
                let rear = if same { side * rear / 2.0 } else { 0.0 } + rear / 2.0;
                let top = |x: f64| y(x) + rear / back.to_radians().cos();
                let mean = (top(-out) + top(8000.0 + out)) / 2.0;
                let want = (mean + out) * (8000.0 + 2.0 * out) / 1e6;
                if !closed || (got - want).abs() > 0.3 {
                    wrong.push(format!(
                        "{alignment} {back} {same} {at_face} {beyond} {turn} : {got:.2} m² pour {want:.2}, fermé {closed}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} :\n{}", wrong.len(), wrong.join("\n"));
}

/// Plans tirés au hasard, avec cloisons et mitoyens coupés en biais : aucune pièce ne perd son toit.
#[test]
fn plans_en_biais_toujours_couverts() {
    let plans = [
        // Graine 18.
        json!([
            [
                [-822337.0, -830799.0],
                [-817089.0, -822615.0],
                200.01,
                "center"
            ],
            [
                [-817089.0, -822615.0],
                [-821240.0, -819953.0],
                200.01,
                "center"
            ],
            [
                [-821240.0, -819953.0],
                [-824420.0, -824912.0],
                200.01,
                "center"
            ],
            [
                [-828570.0, -822252.0],
                [-830638.0, -825477.0],
                200.01,
                "center"
            ],
            [
                [-830638.0, -825477.0],
                [-822337.0, -830799.0],
                200.01,
                "center"
            ],
            [
                [-821886.0, -820959.0],
                [-824021.0, -829719.0],
                100.0,
                "center"
            ],
            [
                [-826796.0, -823493.0],
                [-827069.0, -827661.0],
                72.0,
                "center"
            ],
            [
                [-824437.0, -829453.0],
                [-829871.0, -824282.0],
                72.0,
                "center"
            ],
        ]),
        // Graine 109.
        json!([
            [
                [-46901.972, -88163.693],
                [-44364.462, -92973.565],
                365.0,
                "left"
            ],
            [
                [-44364.462, -92973.565],
                [-40856.602, -91122.947],
                150.0,
                "left"
            ],
            [
                [-40856.602, -91122.947],
                [-41632.922, -89651.426],
                300.0,
                "left"
            ],
            [
                [-41632.922, -89651.426],
                [-33779.081, -85508.029],
                200.0,
                "left"
            ],
            [
                [-33779.081, -85508.029],
                [-34763.951, -83641.2],
                72.5,
                "left"
            ],
            [
                [-34763.951, -83641.2],
                [-42617.792, -87784.597],
                150.0,
                "left"
            ],
            [
                [-42617.792, -87784.597],
                [-43394.113, -86313.076],
                365.0,
                "left"
            ],
            [
                [-43394.113, -86313.076],
                [-46901.972, -88163.693],
                200.0,
                "left"
            ],
            [
                [-40856.602, -91122.947],
                [-37097.753, -89139.917],
                200.0,
                "center"
            ],
        ]),
        // Graine 525.
        json!([
            [[-71261.0, 80349.0], [-64570.0, 80349.0], 250.0, "left"],
            [[-64570.0, 80349.0], [-64570.0, 93161.0], 250.0, "left"],
            [[-64570.0, 93161.0], [-71261.0, 95308.0], 200.01, "left"],
            [[-71261.0, 95308.0], [-71261.0, 80349.0], 250.0, "left"],
            [[-64570.0, 87587.0], [-71261.0, 88800.0], 72.0, "center"],
            [[-71261.0, 95308.0], [-76156.0, 96878.0], 200.0, "center"],
        ]),
    ];
    for (k, plan) in plans.iter().enumerate() {
        let mut t = T::new();
        let l0 = t.l0.clone();
        for w in plan.as_array().unwrap() {
            t.run("wall.create", json!({"level_id": l0, "points": [w[0], w[1]], "thickness": w[2], "height": 2500, "alignment": w[3]}));
        }
        t.generate(json!({}));
        let level = &t.ws.docs[&t.doc].project.levels[0];
        let rooms = level
            .rooms
            .iter()
            .filter(|r| r.state == plancraft_model::RoomState::Closed);
        let rooms: f64 = rooms
            .map(|r| plancraft_geom::rooms::region_area(&r.polygon) / 1e6)
            .sum();
        let (got, _) = covered_area(&t);
        assert!(
            rooms > 20.0 && got > rooms,
            "plan {k} : {got:.2} m² pour {rooms:.2} de pièces"
        );
    }
}

/// Surface que couvre le premier toit du niveau, en m², et s'il couvre une maison fermée.
fn covered_area(t: &T) -> (f64, bool) {
    let p = &t.ws.docs[&t.doc].project;
    let level = &p.levels[0];
    let covered = plancraft_geom::building::covered(p, level, &level.roofs[0]);
    let area = |r: &Vec<[f64; 2]>| plancraft_geom::signed_area(r).abs() / 1e6;
    (covered.rings.iter().map(area).sum(), covered.closed)
}

/// Une maison tournée garde son porche et ses réglages, et l'auvent est encore proposé (#726).
#[test]
fn maison_tournee() {
    let plans = [
        vec![
            json!([[3000, 0], [3000, -2500]]),
            json!([[6000, 0], [6000, -2500]]),
        ],
        vec![json!([[9900, 100], [14_900, 100], [14_900, 5900]])],
        vec![json!([[100, 5900], [-4900, 5900], [-4900, 100]])],
        vec![json!([[1000, 8000], [1000, 9000], [5000, 9000]])],
    ];
    let mut wrong = Vec::new();
    for (k, walls) in plans.iter().enumerate() {
        for angle in [7.5, 22.5, 45.0, 60.0, 97.5, 127.5, 172.5] {
            for before in [false, true] {
                let (mut t, _) = sided(false, walls);
                let id = t.listed()[0]["roof_id"].clone();
                let mut ids: Vec<Value> = Vec::new();
                for w in &t.ws.docs[&t.doc].project.levels[0].walls {
                    ids.push(json!(w.id));
                }
                // Un grand hangar d'aplomb, au loin, ne tourne pas.
                t.block([60_000, 0], [90_000, 30_000]);
                let turned = json!({"ids": ids, "center": [2000, 1500], "angle_deg": angle});
                if !before {
                    t.run("edit.rotate", turned.clone());
                }
                let p = &t.ws.docs[&t.doc].project;
                let c = plancraft_commands::roof::choices(p, p.levels[0].roofs[0].id);
                let [c] = c.as_slice() else {
                    wrong.push(format!("{k} {angle} rien à proposer"));
                    continue;
                };
                t.run(
                    "roof.update",
                    json!({"roof_id": id, "wall_ids": c.wall_ids}),
                );
                let straight = before.then(|| t.kinds());
                if before {
                    t.run("edit.rotate", turned);
                }
                let (_, _, warnings) = t.roof(0);
                if warnings != json!(["roof_walls_uncovered"]) {
                    wrong.push(format!("{k} {angle} {before} {warnings}"));
                }
                let fifty = t.kinds().iter().filter(|s| s.1 == 50.0).count();
                if fifty == 0 || straight.is_some_and(|s| s != t.kinds()) {
                    wrong.push(format!("{k} {angle} {before} {:?}", t.kinds()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} :\n{}", wrong.len(), wrong.join("\n"));
}

/// Une maison tournée puis ramenée d'aplomb garde l'arrondi des deux rotations : son toit reste celui
/// d'avant (#726), et l'avis d'une maison ouverte ne dépend pas de l'angle.
#[test]
fn maison_ramenee_d_aplomb() {
    // Petite maison au bout de deux longs mitoyens ; hangar ouvert avec un bureau ; trois maisons en
    // bande.
    let party = vec![
        json!([[0, 0], [0, 23_000]]),
        json!([[8000, 0], [8000, 23_000]]),
        json!([[0, 0], [8000, 0]]),
        json!([[0, 8000], [8000, 8000]]),
    ];
    let hangar = vec![
        json!([[0, 8000], [0, 0], [12_000, 0], [12_000, 8000]]),
        json!([[0, 3000], [3000, 3000], [3000, 0]]),
    ];
    let mut row = vec![
        json!([[100, 100], [18_100, 100]]),
        json!([[100, 9100], [18_100, 9100]]),
    ];
    for x in [100, 6100, 12_100, 18_100] {
        row.push(json!([[x, -3000], [x, 14_000]]));
    }
    // Maison ouverte plus grande que la maison couverte, étroite et longue, d'où l'avis.
    let open = vec![
        json!([
            [100, 100],
            [19_900, 100],
            [19_900, 4900],
            [100, 4900],
            [100, 100]
        ]),
        json!([
            [41_000, 100],
            [30_000, 100],
            [30_000, 10_000],
            [41_000, 10_000]
        ]),
    ];
    let mut wrong = Vec::new();
    for (k, walls) in [party, hangar, row, open].iter().enumerate() {
        for angles in [
            [45.0, -45.0],
            [30.0, -30.0],
            [22.5, -22.5],
            [7.5, 82.5],
            [60.0, 120.0],
            [33.0, 0.0],
        ] {
            let mut t = T::new();
            let l0 = t.l0.clone();
            for points in walls {
                t.run(
                    "wall.create",
                    json!({"level_id": l0, "points": points, "thickness": 200, "height": 2500}),
                );
            }
            t.generate(json!({}));
            let area = |t: &mut T| {
                let (_, _, warnings) = t.roof(0);
                let p = &t.ws.docs[&t.doc].project;
                let g = &plancraft_geom::roof::level_roofs(p, &p.levels[0])[0];
                let ring: Vec<[f64; 2]> = g.outline.iter().map(|e| e.a).collect();
                (plancraft_geom::signed_area(&ring).abs() / 1e6, warnings)
            };
            let before = area(&mut t);
            // La dernière maison a l'avis, que l'angle ne doit pas éteindre.
            assert_eq!(
                before.1 == json!(["roof_walls_uncovered"]),
                k == 3,
                "{before:?}"
            );
            let ids: Vec<Value> = (t.ws.docs[&t.doc].project.levels[0].walls.iter())
                .map(|w| json!(w.id))
                .collect();
            for a in angles {
                if a != 0.0 {
                    t.run(
                        "edit.rotate",
                        json!({"ids": ids, "center": [2000, 1500], "angle_deg": a}),
                    );
                }
                let after = area(&mut t);
                if (after.0 - before.0).abs() > 0.05 || after.1 != before.1 {
                    wrong.push(format!("{k} {angles:?} {a} : {before:?} {after:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} :\n{}", wrong.len(), wrong.join("\n"));
}

/// Façade coupée par un porche (#726) : le toit reprend la pente de son plus long morceau.
#[test]
fn facade_coupee_par_un_porche() {
    for (from, to, want) in [(4800, 5000, 25.0), (5200, 5400, 50.0)] {
        let mut t = T::new();
        t.house();
        let l0 = t.l0.clone();
        let porch = json!([[from, 7900], [from, 9900], [to, 9900], [to, 7900]]);
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": porch, "thickness": 200, "height": 2500}),
        );
        t.generate(json!({}));
        t.older();
        let id = t.listed()[0]["roof_id"].clone();
        let plane = |t: &mut T, n: usize, slope: f64| {
            let input = json!({"roof_id": id, "plane_id": n, "slope_deg": slope});
            t.run("roof.plane.update", input);
        };
        plane(&mut t, 0, 35.0);
        let sides = t.listed()[0]["computed"]["edges"].clone();
        let north = sides
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, e)| f(&e["segment"][0][1]) == 8000.0 && f(&e["segment"][1][1]) == 8000.0);
        let north: Vec<(usize, f64)> = north.map(|(k, e)| (k, f(&e["segment"][0][0]))).collect();
        assert_eq!(north.len(), 2, "{sides}");
        for (k, x) in north {
            plane(&mut t, k, if x < 9000.0 { 50.0 } else { 25.0 });
        }
        let ids: Vec<Value> = t.ws.docs[&t.doc].project.levels[0].walls[..4]
            .iter()
            .map(|w| json!(w.id))
            .collect();
        t.run("roof.update", json!({"roof_id": id, "wall_ids": ids}));
        let north = t.side([0.0, 1.0]);
        assert_eq!(t.sides()[north].2, want, "{from}");
    }
}

/// Propositions et avis qui n'ont pas lieu d'être (#726) : mur de jardin, muret, abri pour le toit de la
/// maison ouverte, petite maison entre deux longs mitoyens.
#[test]
fn propositions_et_avis_de_trop() {
    let build = |walls: &[(Value, u32)]| {
        let mut t = T::new();
        let l0 = t.l0.clone();
        for (points, height) in walls {
            let w = json!({"level_id": l0, "points": points, "thickness": 200, "height": height});
            t.run("wall.create", w);
        }
        t.generate(json!({}));
        t
    };
    let choices = |t: &T| {
        let p = &t.ws.docs[&t.doc].project;
        plancraft_commands::roof::choices(p, p.levels[0].roofs[0].id)
    };
    let house = json!([[0, 0], [10_000, 0], [10_000, 8000], [0, 8000], [0, 0]]);
    let carport = json!([[10_000, 0], [15_000, 0], [15_000, 6000]]);
    for (garden, height) in [
        (json!([[10_000, 0], [35_000, 0]]), 2500),
        (json!([[10_000, 0], [35_000, 0], [35_000, 20_000]]), 2500),
        (carport.clone(), 1200),
    ] {
        let mut t = build(&[(house.clone(), 2500), (garden.clone(), height)]);
        assert_eq!(choices(&t), [], "{garden} {height}");
        assert_eq!(t.reach()["x"], json!([-100, 10_100]));
    }
    // Jardin clos à hauteur de la maison : ni proposition, ni « petite pièce d'un bâtiment ouvert ».
    for garden in [
        json!([[10_000, 0], [25_000, 0], [25_000, 20_000]]),
        json!([[10_000, 0], [25_000, 0], [25_000, 20_000], [0, 20_000]]),
        json!([[10_000, 0], [25_000, 0], [25_000, 8000]]),
    ] {
        let mut t = build(&[(house.clone(), 2500), (garden.clone(), 2500)]);
        assert_eq!(t.reach()["warnings"], json!([]), "{garden}");
        assert_eq!(choices(&t), [], "{garden}");
    }
    // L'auvent est proposé sans le mur de jardin d'à côté.
    let far = json!([[0, 8000], [-25_000, 8000]]);
    let mut t = build(&[(house, 2500), (far, 2500), (carport, 2500)]);
    let c = choices(&t);
    let id = t.listed()[0]["roof_id"].clone();
    t.run(
        "roof.update",
        json!({"roof_id": id, "wall_ids": c[0].wall_ids}),
    );
    assert_eq!(t.reach()["x"], json!([-100, 15_100]));

    let open = json!([[0, 8000], [0, 0], [10_000, 0], [10_000, 8000]]);
    let shed = json!([
        [20_000, 0],
        [23_000, 0],
        [23_000, 2000],
        [20_000, 2000],
        [20_000, 0]
    ]);
    let mut t = build(&[(open, 2500), (shed, 2500)]);
    t.older();
    assert_eq!(choices(&t), []);

    // Mitoyens d'un trait, ou en deux murs bout à bout.
    let facade = |y: i32| (json!([[0, y], [3000, y]]), 2500);
    let side = |x: i32, a: i32, b: i32| (json!([[x, a], [x, b]]), 2500);
    for walls in [
        vec![side(0, -5000, 20_000), side(3000, -5000, 20_000)],
        vec![
            side(0, -5000, 6000),
            side(0, 6000, 20_000),
            side(3000, -5000, 20_000),
        ],
    ] {
        let mut t = build(&[walls, vec![facade(0), facade(4000)]].concat());
        let now = json!({"x": [-100, 3100], "y": [-100, 4100], "warnings": []});
        assert_eq!(t.reach(), now);
        assert_eq!(choices(&t), []);
    }
}

/// #726 : un mur de la maison poussé contre le garage n'y emmène pas le toit, et un garage amené à la
/// place d'une maison supprimée ne prend pas le sien.
#[test]
fn garage_et_maison_ne_se_volent_pas_le_toit() {
    let mut t = T::new();
    let house = t.house();
    let garage = t.block([20_000, 0], [26_000, 8000]);
    t.generate(json!({}));
    let against = json!({"wall_id": house[1], "start": [19_900, 100], "end": [19_900, 7900]});
    t.run("wall.update", against);
    let now = t.reach();
    assert_eq!(now["x"], json!([0, 10_000]), "{now}");
    t.run("history.undo", json!({}));
    t.run("wall.delete", json!({"wall_ids": house}));
    assert_eq!(t.listed()[0]["error"], "no_exterior_walls");
    let there = json!({"ids": garage, "vector": [-18_000, 0]});
    t.run("edit.move", there);
    assert_eq!(t.listed()[0]["error"], "no_exterior_walls");
}

/// À taille égale, le bâtiment de gauche est couvert, quel que soit l'ordre du dessin.
#[test]
fn batiments_egaux() {
    let mut t = T::new();
    t.block([20_000, 0], [26_000, 5000]);
    t.block([0, 3000], [6000, 8000]);
    t.generate(json!({}));
    assert_eq!(t.roof(0).0[0], json!([0.0, 3000.0]));
}

/// Le toit suivant se pose sur le plus grand bâtiment fermé encore découvert ; `wall_ids` en désigne
/// un autre (#654, #726).
#[test]
fn garage_detache() {
    let mut t = T::new();
    t.house();
    let garage = t.block([20_000, 0], [26_000, 5000]);
    let shed = t.block([30_000, 0], [32_000, 2000]);
    let corner = |t: &mut T, k: usize| t.roof(k).0[0].clone();
    assert_eq!(
        t.generate(json!({}))["warnings"],
        json!(["roof_walls_uncovered"])
    );
    let second = t.generate(json!({"wall_ids": [shed[1]]}));
    assert_eq!(second["warnings"], json!(["roof_walls_uncovered"]));
    let third = t.generate(json!({}));
    assert_eq!(third["warnings"], json!([]));
    assert_eq!(third["wall_ids"], json!(garage));
    assert_eq!(corner(&mut t, 0), json!([0.0, 0.0]));
    assert_eq!(corner(&mut t, 1), json!([30_000.0, 0.0]));
    assert_eq!(corner(&mut t, 2), json!([20_000.0, 0.0]));
    assert_eq!(t.generate(json!({}))["warnings"], json!(["roof_overlap"]));
    let l0 = t.l0.clone();
    let muret = json!({"level_id": l0, "points": [[0, 20_000], [5000, 20_000]], "thickness": 200, "height": 1200});
    let muret = t.run("wall.create", muret)["wall_ids"][0].clone();
    for bad in [
        json!([]),
        json!([l0]),
        json!([muret]),
        json!([garage[0], shed[0]]),
        json!([garage[0], muret]),
    ] {
        let input = json!({"level_id": l0, "shape": "hip", "wall_ids": bad});
        let e = t.exec("roof.generate", input).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_input", "/wall_ids")
        );
    }
}

/// Second toit sur un niveau déjà couvert (#654) : créé, avec un avertissement que `roof.list` et
/// les messages de l'interface répètent sur lui seul, jusqu'à la suppression de l'un des deux.
#[test]
fn second_toit_averti() {
    let warned = |t: &mut T| -> Vec<(Value, Value)> {
        let list = t.listed();
        let list = list.as_array().unwrap().iter();
        list.map(|r| (r["roof_id"].clone(), r["computed"]["warnings"].clone()))
            .collect()
    };
    let mut t = T::new();
    t.house();
    let first = t.generate(json!({}));
    assert_eq!(first["warnings"], json!([]));
    let second = t.generate(json!({"shape": "hip"}));
    let (first, second_id) = (first["roof_id"].clone(), second["roof_id"].clone());
    let overlap = json!(["roof_overlap"]);
    assert_eq!(second["warnings"], overlap);
    let both = vec![(first.clone(), json!([])), (second_id.clone(), overlap)];
    assert_eq!(warned(&mut t), both);
    let again = t.run(
        "roof.update",
        json!({"roof_id": second_id, "pitch_deg": 40}),
    );
    assert_eq!(again["warnings"], json!(["roof_overlap"]));
    t.run("roof.delete", json!({"roof_id": first}));
    assert_eq!(warned(&mut t), [(second_id, json!([]))]);
    t.run("history.undo", json!({}));
    assert_eq!(warned(&mut t), both);
}

/// Erreurs : niveau inconnu, aucun mur extérieur, toiture inconnue, pente hors plage.
#[test]
fn erreurs() {
    let mut t = T::new();
    let e = t
        .exec("roof.generate", json!({"level_id": t.l0, "shape": "hip"}))
        .unwrap_err();
    assert_eq!(e.code, "no_exterior_walls");
    let e = t
        .exec(
            "roof.generate",
            json!({"level_id": "00000000-0000-0000-0000-000000000001", "shape": "hip"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let e = t
        .exec(
            "roof.delete",
            json!({"roof_id": "00000000-0000-0000-0000-000000000002"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "roof_not_found");
    t.house();
    let e = t
        .exec(
            "roof.generate",
            json!({"level_id": t.l0, "shape": "gable", "pitch_deg": 85}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-10 : combles, plafond rampant dérivé de la sous-face et posé par `ceiling.set`.
#[test]
fn req10_plafond_rampant_derive() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"base_height": 1000}));
    let planes = t.listed()[0]["computed"]["ceiling_planes"].clone();
    assert_eq!(planes.as_array().unwrap().len(), 2);
    let room = t.run("room.list", json!({}))["rooms"][0]["room_id"].clone();
    t.run("ceiling.set", json!({"room_id": room, "planes": planes}));
    let tan = 35f64.to_radians().tan();
    // Le long des murs sud (face intérieure à 200 de la face extérieure) et au faîtage.
    let h = |t: &mut T, x: f64, y: f64| {
        f(&t.run(
            "ceiling.height_at",
            json!({"room_id": room, "point": [x, y]}),
        )["height"])
    };
    assert!(close(h(&mut t, 5000.0, 200.0), 1000.0 + 200.0 * tan, 1e-6));
    assert!(close(
        h(&mut t, 5000.0, 4000.0),
        1000.0 + 4000.0 * tan,
        1e-6
    ));
    assert!(close(
        h(&mut t, 3000.0, 7000.0),
        1000.0 + 1000.0 * tan,
        1e-6
    ));
}

/// REQ-11 : mur est allongé de 1 m, toiture régénérée avec ses paramètres.
#[test]
fn req11_suit_les_murs() {
    let mut t = T::new();
    let w = t.house();
    t.generate(json!({"eave_overhang": 400}));
    let before = t.listed()[0]["roof"].clone();
    // Mur est déplacé de 1 m vers l'est ; murs sud et nord prolongés.
    t.run(
        "wall.update",
        json!({"wall_id": w[1], "start": [10_900, 100], "end": [10_900, 7900]}),
    );
    t.run(
        "wall.update",
        json!({"wall_id": w[0], "end": [10_900, 100]}),
    );
    t.run(
        "wall.update",
        json!({"wall_id": w[2], "start": [10_900, 7900]}),
    );
    let r = &t.listed()[0];
    assert_eq!(r["roof"], before, "paramètres gardés");
    let c = &r["computed"];
    assert_eq!(extent(&c["pans"], 0), (0.0, 11_000.0), "11 m");
    assert_eq!(extent(&c["pans"], 1), (-400.0, 8_400.0));
    // Tous les murs supprimés : la toiture reste, sans calcul.
    for id in &w {
        t.run("wall.delete", json!({"wall_id": id}));
    }
    let r = &t.listed()[0];
    assert_eq!(r["error"], json!("no_exterior_walls"));
    assert!(r.get("computed").is_none());
}
