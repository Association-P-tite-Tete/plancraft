//! Tests de la story S15.6 : lucarne pendante posée en une fois (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_geom::roof::{level_roofs, DormerGeometry, DormerPart, RoofGeometry};
use plancraft_model::{DormerPlacement, Level, Project, Wall};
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
    fn create(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut v = json!({"roof_id": self.roof, "plane_id": 0, "kind": "gable", "position": [5000, 300], "width_mm": 1200, "height_mm": 900, "placement": "hanging"});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        self.exec("dormer.create", v)
    }
    /// Fenêtre de 900 mm, de 0,30 à 3,20 m : elle dépasse le mur de 0,70 m.
    fn bay() -> Value {
        json!({"bay": {"kind": "window", "width_mm": 900, "height_mm": 2900, "sill_mm": 300}})
    }
    fn wall(&self) -> &Wall {
        &self.level().walls[0]
    }
}

/// REQ-01, REQ-02, REQ-06 : façade au nu extérieur du mur, fenêtre centrée dans le mur, le tout
/// annulé d'un coup, puis refait à l'identique.
#[test]
fn req01_req02_req06_pose_en_une_fois() {
    let mut t = T::new();
    let before = t.level().clone();
    let out = t
        .create(
            json!({"bay": {"kind": "window", "width_mm": 900, "height_mm": 2100, "sill_mm": 300}}),
        )
        .unwrap();
    let d = &t.level().roofs[0].dormers[0];
    assert_eq!(d.placement, DormerPlacement::Hanging);
    assert_eq!(d.position, [5000.0, 0.0]);
    assert_eq!(out["opening_id"], d.opening_id.unwrap().to_string());
    let o = &t.wall().openings[0];
    assert_eq!(Some(o.id), d.opening_id);
    assert_eq!((o.width, o.height, o.sill), (900.0, 2100.0, 300.0));
    // Le mur part de x = 100 : axe de la baie à 5 000.
    assert_eq!(o.offset + o.width / 2.0, 4900.0);
    let after = t.level().clone();
    t.run("history.undo", json!({}));
    assert_eq!(t.level(), &before);
    t.run("history.redo", json!({}));
    assert_eq!(t.level(), &after);
}

/// REQ-03, REQ-04 : le mur monte jusqu'à la lucarne sur sa largeur, baie percée, sans changer sa
/// hauteur enregistrée ni traverser un toit ; le pan s'arrête de part et d'autre.
#[test]
fn req03_req04_mur_raccorde() {
    for kind in ["gable", "hip", "shed", "reverse"] {
        let mut t = T::new();
        t.create(json!({"kind": kind, "bay": T::bay()["bay"]}))
            .unwrap_or_else(|e| panic!("{kind} {e:?}"));
        assert_eq!(t.wall().height, 2500.0);
        let g = t.geometry();
        let (r, d) = (&g.rises[0], &g.dormers[0]);
        assert_eq!(r.wall_id, t.wall().id);
        assert_eq!(r.span(), [4300.0, 5500.0], "{kind}");
        assert_eq!(r.base, 2500.0);
        assert!(d.breaks_eave());
        // Pas de second vitrage : la fenêtre du mur est la baie.
        assert!(d.faces.iter().all(|(k, _)| *k != DormerPart::Glass));
        // Morceaux du mur : autour de la baie, du haut du mur au toit de la lucarne.
        let area = |p: &[[f64; 2]]| plancraft_geom::signed_area(p).abs();
        let whole = area(&r.outline);
        let pieces: f64 = r.pieces.iter().map(|x| area(&x.outline)).sum();
        assert!(
            (whole - pieces - 900.0 * 700.0).abs() < 6000.0,
            "{kind} {whole} {pieces}"
        );
        // Aucun point du mur prolongé au-dessus du toit de la lucarne.
        for q in r.pieces.iter().flat_map(|x| x.faces()).flatten() {
            let z = roof_over(d, [q[0], q[1]]).unwrap_or_else(|| panic!("{kind} {q:?} dehors"));
            assert!(q[2] < z, "{kind} {q:?} au-dessus de {z}");
        }
        // Vu de dessus : le débord est interrompu sur toute la largeur, pas à côté.
        for x in [4401.0, 5000.0, 5599.0] {
            assert!(!g.covers([x, -200.0]), "{kind} {x}");
        }
        assert!(g.covers([4399.0, -200.0]) && g.covers([5601.0, -200.0]));
    }
}

/// Altitude du toit d'une lucarne au-dessus de `q`.
fn roof_over(d: &DormerGeometry, q: [f64; 2]) -> Option<f64> {
    d.faces
        .iter()
        .filter(|(k, _)| *k == DormerPart::Roof)
        .filter_map(|(_, f)| {
            let inside = (0..f.len()).all(|k| {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= -1e-3
            });
            let (a, b, c) = (f[0], f[1], f[2]);
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            inside.then(|| a[2] - (n[0] * (q[0] - a[0]) + n[1] * (q[1] - a[1])) / n[2])
        })
        .reduce(f64::max)
}

/// REQ-05 : le mur prolongé et sa baie entière comptent dans la surface du mur.
#[test]
fn req05_metres() {
    let mut t = T::new();
    let area = |t: &mut T| {
        let out = t.run(
            "takeoff.compute",
            json!({"categories": ["wall_layer"], "rules": [{"category": "wall_layer", "deduct_openings_over_m2": 0.5}]}),
        );
        out["totals"][0]["quantity"].as_f64().unwrap()
    };
    let before = area(&mut t);
    t.create(T::bay()).unwrap();
    // Pan au nu du mur : 2 500 + 250 · √2. Lucarne : 0,90 m de façade et un pignon de 0,60 m.
    let foot = 353.553;
    let raised = 1200.0 * (foot + 900.0) + 1200.0 * 600.0 / 2.0;
    let expected = (raised - 900.0 * 2900.0) / 1e6;
    let got = area(&mut t) - before;
    assert!((got - expected).abs() < 0.02, "{got} contre {expected}");
}

/// REQ-07, REQ-08 : la baie suit la lucarne ; supprimer la lucarne la retire du mur.
#[test]
fn req07_req08_suit_puis_disparait() {
    let mut t = T::new();
    let before = t.level().clone();
    let out = t.create(T::bay()).unwrap();
    let (d, o) = (out["dormer_id"].clone(), out["opening_id"].clone());
    let created = t.level().clone();
    // Fenêtre décalée de 50 mm par l'utilisateur : elle garde son décalage.
    t.run("opening.update", json!({"opening_id": o, "offset": 4500}));
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "position": [5500, 900]}),
    );
    assert_eq!(t.wall().openings[0].offset, 5000.0);
    assert_eq!(t.level().roofs[0].dormers[0].position, [5500.0, 0.0]);
    t.run("dormer.update", json!({"dormer_id": d, "width_mm": 1600}));
    assert_eq!(t.wall().openings[0].offset, 5000.0);
    for _ in 0..3 {
        t.run("history.undo", json!({}));
    }
    assert_eq!(t.level(), &created);
    // Sur un autre mur.
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "plane_id": 2, "position": [3000, 9000]}),
    );
    assert!(t.wall().openings.is_empty());
    let o = &t.level().walls[2].openings[0];
    assert_eq!(9900.0 - o.offset - o.width / 2.0, 3000.0);
    t.run("history.undo", json!({}));
    // Posée sur le pan : la baie s'en va aussi.
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "placement": "roof"}),
    );
    assert!(t.wall().openings.is_empty() && t.geometry().rises.is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.level(), &created);
    t.run("dormer.delete", json!({"dormer_id": d}));
    assert_eq!(t.level(), &before);
    t.run("history.undo", json!({}));
    assert_eq!(t.level(), &created);
    let roof = t.roof.clone();
    t.run("roof.delete", json!({"roof_id": roof}));
    assert!(t.wall().openings.is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.level(), &created);
}

/// Baie supprimée directement dans le mur : la lucarne reste, son lien est vidé à sa modification
/// suivante, et rien d'autre ne disparaît avec elle.
#[test]
fn baie_supprimee_dans_le_mur() {
    let mut t = T::new();
    let out = t.create(T::bay()).unwrap();
    let (d, o) = (out["dormer_id"].clone(), out["opening_id"].clone());
    t.run("opening.delete", json!({"opening_id": o}));
    assert_eq!(t.level().roofs[0].dormers.len(), 1);
    t.run("dormer.update", json!({"dormer_id": d, "width_mm": 1400}));
    let dormer = &t.level().roofs[0].dormers[0];
    assert_eq!((dormer.width, dormer.opening_id), (1400.0, None));
    assert!(t.wall().openings.is_empty());
    t.run("dormer.delete", json!({"dormer_id": d}));
    assert!(t.level().roofs[0].dormers.is_empty());
}

/// REQ-09, REQ-10 et entrées refusées : rien ne change dans le projet.
#[test]
fn req09_req10_refus() {
    let mut t = T::new();
    let before = t.level().clone();
    for (extra, code) in [
        (
            json!({"bay": {"kind": "window", "width_mm": 1300, "height_mm": 1000}}),
            "bay_out_of_dormer",
        ),
        (
            json!({"bay": {"kind": "window", "width_mm": 900, "height_mm": 3700, "sill_mm": 300}}),
            "bay_out_of_dormer",
        ),
        (
            json!({"placement": "roof", "bay": {"kind": "door", "width_mm": 900, "height_mm": 2100}}),
            "invalid_input",
        ),
        (
            json!({"bay": {"kind": "door", "width_mm": 900, "height_mm": 2100, "sill_mm": 300}}),
            "invalid_input",
        ),
        (json!({"position": [9900, 0]}), "dormer_out_of_plane"),
        (json!({"plane_id": 7}), "dormer_out_of_plane"),
    ] {
        assert_eq!(t.create(extra.clone()).unwrap_err().code, code, "{extra}");
        assert_eq!(t.level(), &before);
    }
    // Fenêtre déjà là, au même endroit.
    let wall = t.wall().id;
    t.run(
        "window.place",
        json!({"wall_id": wall, "offset": 4000, "width": 800, "height": 1000, "kind": "single"}),
    );
    assert_eq!(t.create(T::bay()).unwrap_err().code, "opening_overlap");
    // Aucun mur sous cette partie de l'égout.
    t.run("wall.update", json!({"wall_id": wall, "end": [7000, 100]}));
    let e = t.create(json!({"position": [8000, 300]})).unwrap_err();
    assert_eq!(e.code, "facade_wall_not_found");
}

/// La baie se règle comme une autre fenêtre, sans sortir de la lucarne ; sans baie, la lucarne
/// garde son vitrage et une fenêtre peut être posée ensuite dans le mur prolongé.
#[test]
fn baie_reglable() {
    let mut t = T::new();
    let o = t.create(T::bay()).unwrap()["opening_id"].clone();
    t.run("opening.update", json!({"opening_id": o, "height": 3400}));
    let e = t
        .exec("opening.update", json!({"opening_id": o, "height": 3700}))
        .unwrap_err();
    assert_eq!(e.code, "opening_too_high");
    let wall = t.wall().id;
    t.run("wall.update", json!({"wall_id": wall, "height": 2600}));
    let mut t = T::new();
    t.create(json!({})).unwrap();
    let glass = |t: &T| {
        let g = t.geometry();
        let n = g.dormers[0].faces.iter();
        n.filter(|(k, _)| *k == DormerPart::Glass).count()
    };
    assert_eq!(glass(&t), 1);
    let wall = t.wall().id;
    t.run(
        "window.place",
        json!({"wall_id": wall, "kind": "single", "offset": 4450, "width": 900, "height": 2900, "sill": 300}),
    );
    assert_eq!(glass(&t), 0);
}

/// S15.10/REQ-04 : à l'aplomb du mur, sans mur de façade sous la lucarne, la pose est refusée et
/// rien ne change.
#[test]
fn aplomb_sans_mur() {
    let mut t = T::new();
    let wall = t.wall().id;
    t.run("wall.update", json!({"wall_id": wall, "end": [7000, 100]}));
    let before = t.level().clone();
    let e = t
        .create(json!({"placement": "wall", "position": [8000, 300]}))
        .unwrap_err();
    assert_eq!(e.code, "facade_wall_not_found");
    assert_eq!(t.level(), &before);
}

/// S15.10/REQ-04 : une lucarne pendante remise à l'aplomb du mur perd la baie créée avec elle,
/// et l'égout redevient entier ; l'annulation rend les deux.
#[test]
fn pendante_remise_a_l_aplomb() {
    let mut t = T::new();
    let whole = t.geometry().eave_runs();
    let d = t.create(T::bay()).unwrap()["dormer_id"].clone();
    let before = t.level().clone();
    assert_ne!(t.geometry().eave_runs(), whole);
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "placement": "wall"}),
    );
    let x = &t.level().roofs[0].dormers[0];
    assert_eq!((x.placement, x.opening_id), (DormerPlacement::Roof, None));
    assert_eq!(x.position, [5000.0, 0.0]);
    assert!(t.wall().openings.is_empty());
    assert_eq!(t.geometry().eave_runs(), whole);
    t.run("history.undo", json!({}));
    assert_eq!(t.level(), &before);
}

/// S15.10/REQ-04 : à l'aplomb du mur, l'égout reste entier ; une baie du mur qui monte dans la
/// lucarne l'emporte et le coupe (#619).
#[test]
fn aplomb_et_baie_qui_monte() {
    let mut t = T::new();
    t.create(json!({"placement": "wall"})).unwrap();
    let whole = t.geometry().eave_runs();
    let (wall, roof) = (t.wall().id, t.roof.clone());
    t.run("roof.update", json!({"roof_id": roof, "base_height": 2500}));
    t.run("wall.update", json!({"wall_id": wall, "height": 3400}));
    assert_eq!(t.geometry().eave_runs(), whole);
    t.run(
        "window.place",
        json!({"wall_id": wall, "offset": 4450, "width": 900, "height": 2900, "sill": 300, "kind": "single"}),
    );
    let cut = t.geometry().eave_runs();
    assert_eq!((whole[0].len(), cut[0].len()), (1, 2));
}

/// REQ-05 : surface des murs en m², par `takeoff.compute`.
fn walls_m2(t: &mut T) -> f64 {
    let out = t.run("takeoff.compute", json!({"categories": ["wall_layer"]}));
    let lines = out["lines"].as_array().unwrap().iter();
    lines.map(|l| l["quantity"].as_f64().unwrap()).sum()
}

/// REQ-05 : un métré déjà calculé suit la lucarne et la toiture, sans que le mur ait changé.
#[test]
fn metres_a_jour() {
    let mut t = T::new();
    let bare = walls_m2(&mut t);
    let d = t.create(json!({})).unwrap()["dormer_id"].clone();
    let up = |t: &mut T, k: &str, x: Value| {
        let mut v = json!({"dormer_id": d});
        v[k] = x;
        t.run("dormer.update", v);
    };
    let mut seen = vec![bare, walls_m2(&mut t)];
    up(&mut t, "height_mm", json!(1200));
    seen.push(walls_m2(&mut t));
    up(&mut t, "slope_deg", json!(30));
    seen.push(walls_m2(&mut t));
    // Le calcul repris de zéro donne la même chose.
    let doc = t.doc.clone();
    t.ws.docs.get_mut(&doc).unwrap().takeoff = Default::default();
    assert_eq!(walls_m2(&mut t), *seen.last().unwrap());
    assert!(
        seen[1] > seen[0] && seen[2] > seen[1] && seen[3] < seen[2],
        "{seen:?}"
    );
    t.run("dormer.delete", json!({"dormer_id": d}));
    assert_eq!(walls_m2(&mut t), bare);
    // Même chose pour un mur attaché à la toiture (S03.10).
    let gable = t.level().walls[1].id;
    let roof = t.roof.clone();
    t.run("wall.attach_to_roof", json!({"wall_ids": [gable]}));
    let low = walls_m2(&mut t);
    t.run("roof.update", json!({"roof_id": roof, "pitch_deg": 60}));
    assert!(walls_m2(&mut t) > low + 5.0);
}

/// REQ-01 : maison tournée, sans débord : la lucarne se pose sur ses quatre façades.
#[test]
fn maison_tournee() {
    for angle in [30.0_f64, 45.0, 60.0, 17.3] {
        let (sin, cos) = angle.to_radians().sin_cos();
        let turn = |x: f64, y: f64| [cos * x - sin * y, sin * x + cos * y];
        for (plane, mid) in [
            [5000.0, 0.0],
            [10_000.0, 5000.0],
            [5000.0, 10_000.0],
            [0.0, 5000.0],
        ]
        .into_iter()
        .enumerate()
        {
            let mut t = T::empty();
            let l0 = t.level().id;
            let points = [
                [100.0, 100.0],
                [9900.0, 100.0],
                [9900.0, 9900.0],
                [100.0, 9900.0],
            ]
            .map(|[x, y]| turn(x, y));
            t.run("wall.create", json!({"level_id": l0, "points": points, "closed": true, "thickness": 200, "height": 2500}));
            t.roof = t.run("roof.generate", json!({"level_id": l0, "shape": "hip", "pitch_deg": 45, "eave_overhang": 0, "thickness": 250}))["roof_id"].clone();
            let at = turn(mid[0], mid[1]);
            for placement in ["hanging", "wall", "roof"] {
                let extra = json!({"plane_id": plane, "position": at, "placement": placement});
                let out = t
                    .create(extra)
                    .unwrap_or_else(|e| panic!("{angle} {plane} {placement} {e:?}"));
                assert_eq!(t.geometry().dormers.len(), 1);
                t.run("dormer.delete", json!({"dormer_id": out["dormer_id"]}));
            }
        }
    }
}

/// REQ-07 : la lucarne suit sa baie quand le mur ou la maison bouge le long de la façade ; une
/// seule annulation remet tout.
#[test]
fn lucarne_suit_le_mur() {
    let mut t = T::new();
    t.create(T::bay()).unwrap();
    // Baie réglée à côté de l'axe : la lucarne reste en place.
    let o = t.wall().openings[0].id;
    t.run("opening.update", json!({"opening_id": o, "offset": 4400}));
    let d = |t: &T| t.level().roofs[0].dormers[0].position;
    assert_eq!(d(&t), [5000.0, 0.0]);
    let before = t.level().clone();
    let wall = t.wall().id;
    let all: Vec<_> = t.level().walls.iter().map(|w| w.id).collect();
    for (name, input, x) in [
        (
            "edit.move",
            json!({"ids": all, "vector": [1500, 0]}),
            6500.0,
        ),
        (
            "wall.update",
            json!({"wall_id": wall, "start": [600, 100]}),
            5500.0,
        ),
    ] {
        t.run(name, input);
        let bay = &t.wall().openings[0];
        let center = t.wall().start[0] + bay.offset + bay.width / 2.0;
        assert_eq!(d(&t)[0], x, "{name}");
        assert_eq!(d(&t)[0] - center, 50.0, "{name}");
        assert_eq!(t.geometry().rises.len(), 1);
        let after = t.level().clone();
        t.run("history.undo", json!({}));
        assert_eq!(t.level(), &before, "{name}");
        t.run("history.redo", json!({}));
        assert_eq!(t.level(), &after, "{name}");
        t.run("history.undo", json!({}));
    }
    // Mur coupé hors de la baie : elle garde sa place, la lucarne aussi.
    t.run("wall.split", json!({"wall_id": wall, "at": 2000}));
    assert_eq!(d(&t), [5000.0, 0.0]);
}

/// REQ-03 : façade en deux murs sous la lucarne : les deux montent, l'égout est coupé sur toute
/// la largeur, comme avec un seul mur.
#[test]
fn facade_en_deux_murs() {
    let mut t = T::new();
    t.create(json!({})).unwrap();
    let whole = t.geometry();
    let area = walls_m2(&mut t);
    let wall = t.wall().id;
    t.run("wall.split", json!({"wall_id": wall, "at": 4900}));
    let g = t.geometry();
    assert_eq!((whole.rises.len(), g.rises.len()), (1, 2));
    let wide =
        |g: &RoofGeometry| -> f64 { g.rises.iter().map(|r| r.span()[1] - r.span()[0]).sum() };
    assert!((wide(&g) - 1200.0).abs() < 1e-6 && (wide(&whole) - 1200.0).abs() < 1e-6);
    let runs = |g: &RoofGeometry| -> Vec<Vec<i64>> {
        let round = |r: &Vec<f64>| r.iter().map(|x| x.round() as i64).collect();
        g.eave_runs().iter().map(round).collect()
    };
    assert_eq!(runs(&g), runs(&whole));
    assert!((walls_m2(&mut t) - area).abs() < 0.021);
}

/// Mur plus haut que la lucarne : rien à prolonger, rien à compter en plus.
#[test]
fn mur_plus_haut_que_la_lucarne() {
    let mut t = T::new();
    let (wall, roof) = (t.wall().id, t.roof.clone());
    t.run("roof.update", json!({"roof_id": roof, "base_height": 2500}));
    t.run("wall.update", json!({"wall_id": wall, "height": 5000}));
    let area = walls_m2(&mut t);
    t.create(json!({})).unwrap();
    assert!(t.geometry().rises.is_empty());
    assert_eq!(walls_m2(&mut t), area);
}

/// S15.7, S15.11, S15.12 : toutes les formes pendantes tiennent leurs métrés à jour, se posent sur
/// une maison tournée, suivent leur baie et montent sur une façade en deux murs.
#[test]
fn toutes_les_formes_pendantes() {
    let kinds = [
        "gable",
        "shed",
        "reverse",
        "hip",
        "half_hip",
        "trapezoid",
        "pediment",
        "arched",
        "oculus",
        "vent",
    ];
    for kind in kinds {
        let mut t = T::new();
        let bare = walls_m2(&mut t);
        let d = t.create(json!({"kind": kind})).unwrap()["dormer_id"].clone();
        let raised = walls_m2(&mut t);
        assert!(raised > bare, "{kind}");
        let g = t.geometry();
        let whole = g.eave_runs();
        // L'égout est coupé sur toute la largeur du mur prolongé, pied élargi compris.
        let span = g.rises[0].span();
        let run: f64 = whole[0].iter().sum();
        assert!(
            (10_000.0 - run - (span[1] - span[0])).abs() < 0.1,
            "{kind} {run} {span:?}"
        );
        // Coupé tout près du bord de la lucarne, où seul un pied élargi dépasse sa largeur.
        let wall = t.wall().id;
        t.run("wall.split", json!({"wall_id": wall, "at": span[0] + 50.0}));
        let g = t.geometry();
        assert_eq!(g.rises.len(), 2, "{kind}");
        for (a, b) in whole.iter().flatten().zip(g.eave_runs().iter().flatten()) {
            assert!((a - b).abs() < 0.1, "{kind} {a} {b}");
        }
        assert!((walls_m2(&mut t) - raised).abs() < 0.021, "{kind}");
        t.run("dormer.delete", json!({"dormer_id": d}));
        assert!((walls_m2(&mut t) - bare).abs() < 0.011, "{kind}");
        // Baie qui suit : la façade reste couverte par le même prolongement.
        let mut t = T::new();
        t.create(json!({"kind": kind, "bay": {"kind": "window", "width_mm": 600, "height_mm": 2100, "sill_mm": 300}}))
            .unwrap_or_else(|e| panic!("{kind} {e:?}"));
        let span = t.geometry().rises[0].span();
        let all: Vec<_> = t.level().walls.iter().map(|w| w.id).collect();
        t.run("edit.move", json!({"ids": all, "vector": [1500, 0]}));
        let moved = t.geometry().rises[0].span();
        // Abscisses le long du mur, qui a bougé avec elle.
        assert!(
            (moved[0] - span[0]).abs() < 0.01 && (moved[1] - span[1]).abs() < 0.01,
            "{kind}"
        );
        // Maison tournée de 30°.
        let (sin, cos) = 30.0_f64.to_radians().sin_cos();
        let turn = |x: f64, y: f64| [cos * x - sin * y, sin * x + cos * y];
        let mut t = T::empty();
        let l0 = t.level().id;
        let points = [
            [100.0, 100.0],
            [9900.0, 100.0],
            [9900.0, 9900.0],
            [100.0, 9900.0],
        ]
        .map(|[x, y]| turn(x, y));
        t.run("wall.create", json!({"level_id": l0, "points": points, "closed": true, "thickness": 200, "height": 2500}));
        t.roof = t.run("roof.generate", json!({"level_id": l0, "shape": "hip", "pitch_deg": 45, "eave_overhang": 0, "thickness": 250}))["roof_id"].clone();
        for placement in ["hanging", "wall"] {
            let extra =
                json!({"kind": kind, "position": turn(5000.0, 0.0), "placement": placement});
            let out = t
                .create(extra)
                .unwrap_or_else(|e| panic!("{kind} {placement} {e:?}"));
            assert_eq!(t.geometry().dormers.len(), 1, "{kind} {placement}");
            t.run("dormer.delete", json!({"dormer_id": out["dormer_id"]}));
        }
    }
}

/// Façade déplacée par `wall.update`, plus épaisse ou plus haute : la lucarne reste au nu, et
/// l'annulation remet tout, même si la baie dépasse le mur.
#[test]
fn mur_modifie_puis_annule() {
    for shape in ["gable", "hip"] {
        for input in [
            json!({"start": [100, 900], "end": [9900, 900]}),
            json!({"start": [100, -600], "end": [9900, -600]}),
            json!({"end": [9900, 1100]}),
            json!({"end": [10500, 100]}),
            json!({"start": [-500, 100]}),
            json!({"start": [4400, 100]}),
            json!({"start": [600, 100]}),
            json!({"thickness": 400}),
            json!({"height": 5000}),
        ] {
            let mut t = T::new();
            let roof = t.roof.clone();
            t.run("roof.update", json!({"roof_id": roof, "shape": shape}));
            t.create(T::bay()).unwrap();
            let before = t.level().clone();
            let mut change = input.clone();
            change["wall_id"] = json!(t.wall().id);
            t.run("wall.update", change);
            if input.get("thickness").is_some() {
                assert_eq!(t.level().roofs[0].dormers[0].position, [5000.0, -100.0]);
                assert_eq!(t.geometry().rises.len(), 1);
            }
            let after = t.level().clone();
            for _ in 0..2 {
                t.run("history.undo", json!({}));
                assert_eq!(t.level(), &before, "{shape} {input}");
                t.run("history.redo", json!({}));
                assert_eq!(t.level(), &after, "{shape} {input}");
            }
        }
    }
}

/// Mur changé puis baie déplacée dans une variante : chaque variante retrouve sa lucarne.
#[test]
fn variantes_gardent_leur_lucarne() {
    let mut t = T::new();
    t.create(T::bay()).unwrap();
    let main = t.project().id;
    let v2 = t.run("variant.create", json!({"name": "V2"}))["variant_id"].clone();
    t.run("variant.switch", json!({"variant_id": v2}));
    let wall = t.wall().id;
    let o = t.wall().openings[0].id;
    let offset = t.wall().openings[0].offset;
    let first = t.level().clone();
    t.run("wall.update", json!({"wall_id": wall, "end": [9600, 100]}));
    t.run(
        "opening.update",
        json!({"opening_id": o, "offset": offset + 100.0}),
    );
    let second = t.level().clone();
    for _ in 0..2 {
        t.run("variant.switch", json!({"variant_id": main}));
        assert_eq!(t.level().roofs, first.roofs);
        assert_eq!(t.level().walls, first.walls);
        t.run("variant.switch", json!({"variant_id": v2}));
        assert_eq!(t.level().roofs, second.roofs);
    }
    t.run("history.undo", json!({}));
    assert_eq!(t.level().roofs, first.roofs);
}

/// Baie qui tient dans un mur plus haut que la lucarne : acceptée, à la création comme au
/// réglage ; hors de la largeur de la lucarne ou du mur, refusée avec le bon code.
#[test]
fn baie_dans_un_mur_haut() {
    let mut t = T::new();
    let (wall, roof) = (t.wall().id, t.roof.clone());
    t.run("roof.update", json!({"roof_id": roof, "base_height": 2500}));
    // Au-dessus de la lucarne, puis entre son égout et son faîtage.
    for height in [5000, 3700] {
        t.run("wall.update", json!({"wall_id": wall, "height": height}));
        let bay = json!({"kind": "window", "width_mm": 900, "height_mm": 1200, "sill_mm": 900});
        let d = t.create(json!({"bay": bay})).unwrap()["dormer_id"].clone();
        t.run("dormer.update", json!({"dormer_id": d, "height_mm": 950}));
        assert_eq!(t.wall().openings.len(), 1);
        t.run("dormer.delete", json!({"dormer_id": d}));
        let wide = json!({"kind": "window", "width_mm": 1300, "height_mm": 1200, "sill_mm": 900});
        let e = t.create(json!({"bay": wide})).unwrap_err();
        assert_eq!(e.code, "bay_out_of_dormer");
    }
    // Baie à cheval sur deux murs.
    t.run("wall.split", json!({"wall_id": wall, "at": 4700}));
    let e = t.create(T::bay()).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
}

/// Relevé : deux murs de façade décalés de 8 mm montent tous les deux.
#[test]
fn facade_relevee_a_8_mm_pres() {
    let mut t = T::new();
    let wall = t.wall().id;
    t.run("wall.split", json!({"wall_id": wall, "at": 4900}));
    let right = t
        .level()
        .walls
        .iter()
        .position(|w| w.end == [9900.0, 100.0]);
    let id = t.level().walls[right.unwrap()].id;
    t.run(
        "wall.update",
        json!({"wall_id": id, "start": [5000, 108], "end": [9900, 108]}),
    );
    t.create(json!({})).unwrap();
    assert_eq!(t.geometry().rises.len(), 2);
}

/// Joue `ops`, seules puis en un groupe, et vérifie que l'annulation remet chaque état et que le
/// rétablissement redonne le dernier.
fn aller_retour(start: impl Fn() -> T, ops: &dyn Fn(&T) -> Vec<(&'static str, Value)>) {
    for grouped in [false, true] {
        let mut t = start();
        let mut states = vec![t.level().clone()];
        let ops = ops(&t);
        if grouped {
            t.run("history.begin_group", json!({"label": "essai"}));
        }
        for (name, input) in &ops {
            t.run(name, input.clone());
            states.push(t.level().clone());
        }
        if grouped {
            t.run("history.end_group", json!({}));
            states = vec![states[0].clone(), states.pop().unwrap()];
        }
        let last = states.pop().unwrap();
        for _ in 0..2 {
            for s in states.iter().rev() {
                t.run("history.undo", json!({}));
                assert_eq!(t.level(), s, "{grouped} {ops:?}");
            }
            for _ in &states {
                t.run("history.redo", json!({}));
            }
            assert_eq!(t.level(), &last, "{grouped} {ops:?}");
        }
    }
}

/// Façade reculée, puis baie baissée, déplacée ou supprimée : tout s'annule, une opération après
/// l'autre ou en groupe, même si la baie dépassait alors le mur.
#[test]
fn baie_changee_apres_un_recul() {
    let start = || {
        let mut t = T::new();
        t.create(T::bay()).unwrap();
        t
    };
    for back in ["wall.update", "edit.move"] {
        for (last, input) in [
            ("opening.update", json!({"height": 1000})),
            ("opening.update", json!({"height": 1000, "offset": 5000})),
            ("opening.delete", json!({})),
            ("edit.delete", json!({})),
        ] {
            aller_retour(start, &|t| {
                let (w, o) = (t.wall(), t.wall().openings[0].id);
                let back = match back {
                    "wall.update" => (
                        back,
                        json!({"wall_id": w.id, "start": [100, 900], "end": [9900, 900]}),
                    ),
                    _ => (back, json!({"ids": [w.id], "vector": [0, 900]})),
                };
                let mut input = input.clone();
                if last == "edit.delete" {
                    input["ids"] = json!([o]);
                } else {
                    input["opening_id"] = json!(o);
                }
                vec![back, (last, input)]
            });
        }
    }
}

/// Doublage et niche remis dans un mur changé depuis leur pose.
#[test]
fn annulation_sans_nouveau_controle() {
    aller_retour(T::new, &|t| {
        let id = "01a24f84-4c00-7000-8000-0000000000f1";
        let w = t.wall().id;
        vec![
            (
                "lining.create",
                json!({"wall_id": w, "side": "left", "from": 5000, "to": 9500, "mode": "glued", "insulation": 100, "board": 13, "lining_id": id}),
            ),
            ("wall.update", json!({"wall_id": w, "end": [6000, 100]})),
            ("lining.delete", json!({"lining_id": id})),
        ]
    });
    aller_retour(T::new, &|t| {
        let id = "01a24f84-4c00-7000-8000-0000000000f1";
        let thin = "0193d2a0-0000-7000-8000-000000000011";
        let w = t.wall().id;
        vec![
            (
                "niche.place",
                json!({"wall_id": w, "side": "left", "offset": 1000, "width": 500, "height": 500, "sill": 1000, "depth": 150, "niche_id": id}),
            ),
            (
                "wall.set_type",
                json!({"wall_ids": [w], "walltype_id": thin}),
            ),
            ("niche.delete", json!({"niche_id": id})),
        ]
    });
}

/// Toiture sur un calque verrouillé : la lucarne suit quand même son mur, et annuler remet
/// exactement le projet d'avant.
#[test]
fn toiture_verrouillee_annulable() {
    let mut t = T::new();
    t.create(T::bay()).unwrap();
    let w = t.wall().id;
    let layers = t.run("layer.list", json!({}));
    let layers = layers["layers"].as_array().unwrap();
    for l in layers.iter().filter(|l| l["name"] != "Murs") {
        t.run(
            "layer.update",
            json!({"layer_id": l["layer_id"], "locked": true}),
        );
    }
    let before = t.project().clone();
    let run = t.exec("edit.move", json!({"ids": [w], "vector": [0, -500]}));
    run.unwrap();
    assert_ne!(t.level().roofs, before.levels[0].roofs, "lucarne en place");
    t.run("history.undo", json!({}));
    assert!(*t.project() == before, "annulation inexacte");
}

/// Résultats de `roof.check` : code, dépassement et objets.
fn issues(t: &mut T) -> Vec<(String, Value, Value)> {
    let out = t.run("roof.check", json!({}));
    let list = out["issues"].as_array().unwrap().iter();
    list.map(|i| {
        let kind = i["kind"].as_str().unwrap().to_owned();
        (kind, i["value"].clone(), i["object_ids"].clone())
    })
    .collect()
}

/// Fenêtre posée à la main dans le mur prolongé (#698) : elle reste quand la lucarne ou la toiture
/// disparaît, et le contrôle du projet la signale, avec son dépassement.
#[test]
fn fenetre_sans_sa_lucarne_signalee() {
    let mut t = T::new();
    let d = t.create(json!({})).unwrap()["dormer_id"].clone();
    let wall = t.wall().id;
    let o = t.run(
        "window.place",
        json!({"wall_id": wall, "kind": "single", "offset": 4450, "width": 900, "height": 2900, "sill": 300}),
    )["opening_id"]
        .clone();
    assert_eq!(issues(&mut t), []);
    let roof = t.roof.clone();
    let lost = [("opening_above_wall".to_owned(), json!(700.0), json!([o]))];
    for (name, input) in [
        ("dormer.delete", json!({"dormer_id": d})),
        (
            "dormer.update",
            json!({"dormer_id": d, "placement": "roof"}),
        ),
        ("roof.delete", json!({"roof_id": roof})),
    ] {
        t.run(name, input);
        assert_eq!(t.wall().openings.len(), 1, "{name}");
        assert_eq!(issues(&mut t), lost, "{name}");
        let all = t.run("checks.run", json!({}));
        let mut found = all["findings"].as_array().unwrap().iter();
        let f = found.find(|f| f["source"] == "roof.check").unwrap();
        assert_eq!(f["message_key"], "checks-roof-opening-above-wall");
        assert_eq!(f["severity"], "warning");
        t.run("history.undo", json!({}));
        assert_eq!(issues(&mut t), [], "{name}");
    }
}

/// Combles à murs de 1 m : une porte sous le pignon, ou dans un refend qui suit le toit, est dans le
/// mur dessiné et n'est pas signalée ; au bout du pignon, ou dans un refend détaché, elle l'est.
#[test]
fn porte_sous_le_rampant_saine() {
    let mut t = T::empty();
    let l0 = t.level().id;
    let points = json!([[100, 100], [9900, 100], [9900, 9900], [100, 9900]]);
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": points, "closed": true, "thickness": 200, "height": 1000}),
    );
    t.run(
        "roof.generate",
        json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 400, "thickness": 250, "verge_overhang": 0}),
    );
    let gable = t.level().walls[1].id;
    let inner = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[5000, 200], [5000, 9800]], "thickness": 100, "height": 1000}),
    )["wall_ids"][0]
        .clone();
    let door = |w: Value, offset: f64| json!({"wall_id": w, "kind": "swing", "offset": offset, "width": 830, "height": 2040});
    t.run("door.place", door(json!(gable), 4400.0));
    assert_eq!(issues(&mut t), []);
    let o = t.run("door.place", door(inner.clone(), 4400.0))["opening_id"].clone();
    let over = |v: f64, o: &Value| ("opening_above_wall".to_owned(), json!(v), json!([o]));
    assert_eq!(issues(&mut t), [over(1040.0, &o)]);
    t.run("wall.attach_to_roof", json!({"wall_ids": [inner]}));
    assert_eq!(issues(&mut t), []);
    let low = t.run("door.place", door(json!(gable), 100.0))["opening_id"].clone();
    let found = issues(&mut t);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].2, json!([low]));
    // Le bas du rampant décide, pas son haut : la porte dépasse à un seul de ses bouts.
    let v = found[0].1.as_f64().unwrap();
    assert!(v > 0.0 && v < 1040.0, "{v}");
}

/// Coffre de volet posé au-dessus d'une fenêtre à ras du mur : compté comme à la pose. Porte plus
/// haute que son mur, sans lucarne ni toiture : signalée aussi.
#[test]
fn coffre_et_porte_trop_hauts_signales() {
    let mut t = T::new();
    let d = t.create(json!({})).unwrap()["dormer_id"].clone();
    let w = t.wall().id;
    let o = t.run(
        "window.place",
        json!({"wall_id": w, "kind": "single", "offset": 4450, "width": 900, "height": 2200, "sill": 300, "shutter": {"kind": "roller", "box": "outside", "box_height": 250}}),
    )["opening_id"]
        .clone();
    assert_eq!(issues(&mut t), []);
    t.run("dormer.delete", json!({"dormer_id": d}));
    let kind = "opening_above_wall".to_owned();
    assert_eq!(issues(&mut t), [(kind.clone(), json!(250.0), json!([o]))]);
    t.run("opening.delete", json!({"opening_id": o}));
    let o = t.run(
        "door.place",
        json!({"wall_id": w, "kind": "swing", "offset": 4450, "width": 900, "height": 2600}),
    )["opening_id"]
        .clone();
    assert_eq!(issues(&mut t), [(kind, json!(100.0), json!([o]))]);
}

/// Porche creusé dans la façade sous une lucarne pendante sans baie (#701) : le toit couvre le
/// porche, la lucarne reste dessinée, et la toiture comme le contrôle disent que le mur manque.
#[test]
fn mur_de_facade_manquant_signale() {
    let mut t = T::new();
    let d = t.create(json!({})).unwrap()["dormer_id"].clone();
    let (roof, l0, south) = (t.roof.clone(), t.level().id, t.wall().id);
    let codes = |t: &mut T| {
        let out = t.run("roof.list", json!({}));
        out["roofs"][0]["computed"]["warnings"].clone()
    };
    assert_eq!(codes(&mut t), json!([]));
    assert_eq!(issues(&mut t), []);
    t.run("wall.delete", json!({"wall_id": south}));
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[100, 100], [3000, 100], [3000, 2000], [7000, 2000], [7000, 100], [9900, 100]], "thickness": 200, "height": 2500}),
    );
    assert_eq!(t.geometry().dormers.len(), 1);
    assert!(t.geometry().rises.is_empty());
    let has = |w: Value| {
        w.as_array()
            .unwrap()
            .contains(&json!("dormer_wall_missing"))
    };
    assert!(has(codes(&mut t)));
    let missing = ("dormer_wall_missing".to_owned(), Value::Null, json!([roof]));
    assert_eq!(issues(&mut t), [missing]);
    let update = json!({"dormer_id": d, "placement": "roof"});
    t.run("dormer.update", update);
    assert!(!has(codes(&mut t)));
    assert_eq!(issues(&mut t), []);
}

/// Identifiant imposé déjà pris par un objet d'une autre sorte (#700) : refusé partout, sans rien
/// changer ; l'annulation et le rétablissement gardent les identifiants d'origine.
#[test]
fn identifiant_deja_pris() {
    let mut t = T::new();
    let (wall, l0, roof) = (t.wall().id, t.level().id, t.roof.clone());
    let before = t.project().clone();
    let refused = |t: &mut T, name: &str, input: Value, path: &str| {
        let e = t.exec(name, input).unwrap_err();
        assert_eq!(e.code, "invalid_input", "{name} {path}");
        assert_eq!(e.path, path, "{name} {e:?}");
        assert_eq!(t.project(), &before, "{name}");
    };
    let dormer = json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5000, 300], "width_mm": 1200, "height_mm": 900, "placement": "hanging", "bay": T::bay()["bay"]});
    let mut v = dormer.clone();
    v["dormer_id"] = json!(wall);
    refused(&mut t, "dormer.create", v, "/dormer_id");
    let mut v = dormer.clone();
    v["bay"]["opening_id"] = json!(wall);
    refused(&mut t, "dormer.create", v, "/bay/opening_id");
    let points = json!([[3000, 200], [3000, 9800], [6000, 9800]]);
    let walls = json!({"level_id": l0, "points": points, "thickness": 200});
    let free = "01900000-0000-7000-8000-000000000001";
    for ids in [json!([free, roof]), json!([free, free])] {
        let mut v = walls.clone();
        v["wall_ids"] = ids;
        refused(&mut t, "wall.create", v, "/wall_ids/1");
    }
    refused(
        &mut t,
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [5000, 250], "device_id": wall}),
        "/device_id",
    );
    // Dans une séquence, à toutes les écritures d'un identifiant, et pour une variante.
    let id = roof.as_str().unwrap();
    for written in [
        id.to_owned(),
        id.to_uppercase(),
        id.replace('-', ""),
        format!("urn:uuid:{id}"),
        format!("{{{id}}}"),
    ] {
        let mut v = walls.clone();
        v["wall_ids"] = json!([free, written]);
        refused(&mut t, "wall.create", v.clone(), "/wall_ids/1");
        v["doc"] = json!(t.doc);
        refused(
            &mut t,
            "command.sequence",
            json!({"steps": [{"command": "wall.create", "input": v}]}),
            "/steps/0/input/wall_ids/1",
        );
    }
    refused(
        &mut t,
        "variant.create",
        json!({"name": "B", "variant_id": wall}),
        "/variant_id",
    );
    // Un objet supprimé puis recréé sous son identifiant dans la même séquence est légitime.
    let mut v = walls.clone();
    v["points"] = json!([[3000, 200], [3000, 9800]]);
    v["wall_ids"] = json!([free]);
    v["doc"] = json!(t.doc);
    let gone = json!({"doc": t.doc, "wall_id": free});
    let steps = json!({"steps": [
        {"command": "wall.create", "input": v},
        {"command": "wall.delete", "input": gone},
        {"command": "wall.create", "input": v},
        {"command": "wall.delete", "input": gone},
    ]});
    t.run("command.sequence", steps);
    // Libre : accepté, annulé, rétabli.
    let mut v = dormer;
    v["dormer_id"] = json!(free);
    t.run("dormer.create", v);
    let after = t.project().clone();
    t.run("history.undo", json!({}));
    t.run("history.redo", json!({}));
    assert_eq!(t.level(), &after.levels[0]);
    // Modifier un objet existant n'est pas une création.
    t.run("wall.update", json!({"wall_id": wall, "height": 2600}));
}

/// Toit raide, mur épais et lucarne basse (#699) : le mur prolongé reste sous le pan derrière la
/// lucarne, et garde toute sa hauteur en façade.
#[test]
fn mur_epais_sous_le_pan() {
    let tan = |deg: f64| f64::to_radians(deg).tan();
    // Montée du pan, depuis la façade, au bout de laquelle le toit de la lucarne le rejoint.
    let mono = 500.0 * tan(60.0) / (tan(60.0) - tan(20.0));
    for (kind, turned, reach) in [
        ("gable", false, 500.0),
        ("shed", true, mono),
        ("reverse", false, 500.0),
        ("hip", true, 500.0),
        ("half_hip", false, 500.0),
        ("trapezoid", true, mono),
        ("pediment", false, 500.0),
        ("arched", true, 500.0),
        // Naissance du cintre : la moitié de la baie et 100 mm de façade.
        ("oculus", false, 350.0),
    ] {
        let mut t = T::empty();
        let l0 = t.level().id;
        let mut points = vec![[200, 200], [9800, 200], [9800, 9800], [200, 9800]];
        if turned {
            points.reverse();
        }
        t.run("wall.create", json!({"level_id": l0, "points": points, "closed": true, "thickness": 400, "height": 2500}));
        t.roof = t.run("roof.generate", json!({"level_id": l0, "shape": "gable", "pitch_deg": 60, "ridge_direction_deg": 0, "eave_overhang": 400, "thickness": 250}))["roof_id"].clone();
        t.create(json!({"kind": kind, "height_mm": 500})).unwrap();
        let g = t.geometry();
        let pan = g.pan(0).unwrap();
        let r = &g.rises[0];
        let mut front = false;
        for piece in &r.pieces {
            for q in &piece.outline {
                for o in [piece.frame.lo, piece.frame.hi] {
                    let at = piece.frame.at(q[0], o);
                    // Sous la lucarne, le mur peut dépasser le pan ; derrière elle, il est dessous.
                    if at[1] * 3.0_f64.sqrt() > reach + 1.0 {
                        let under = pan.top(at) - pan.vt;
                        assert!(q[1] <= under, "{kind} {at:?} : {} contre {under}", q[1]);
                    }
                    front |= at[1].abs() < 0.1 && q[1] > r.foot + 300.0;
                }
            }
        }
        assert!(front, "{kind}");
        // Les bandes ne se recouvrent pas et tiennent dans le mur.
        let depth = r.pieces.iter().map(|x| x.frame.hi - x.frame.lo);
        assert!(depth.clone().all(|e| e > 1.0 && e <= 400.0 + 1e-6));
        // La coupe au milieu de la lucarne montre la même limite.
        let section = plancraft_model::Section {
            id: plancraft_model::ProjectId::from_u128(9),
            name: "AA".into(),
            level_id: l0,
            line: vec![[5000.0, -1000.0], [5000.0, 5000.0]],
            look: plancraft_model::WallSide::Left,
            depth: None,
            scale: 50,
        };
        let project = &t.ws.docs[&t.doc].project;
        let drawing = plancraft_geom::section::drawing(project, &section, &[], "fr").unwrap();
        let wall = drawing.cuts.iter().filter(|c| c.object_id == r.wall_id);
        let mut top = 0.0_f64;
        for q in wall.flat_map(|c| &c.polygon) {
            let y = q[0] - 1000.0;
            top = top.max(q[1]);
            if (0.0..=400.1).contains(&y) && y * tan(60.0) > reach + 1.0 {
                let under = pan.top([5000.0, y]) - pan.vt;
                assert!(q[1] <= under, "coupe {kind} {y} : {} contre {under}", q[1]);
            }
        }
        assert!(top > r.foot + 200.0, "coupe {kind} : {top}");
    }
}

/// Lucarne au ras d'un coin (#699) : le prolongement va jusqu'à la face extérieure du mur d'angle.
#[test]
fn prolongement_jusqu_au_coin() {
    for (x, corner) in [(600.0, 0.0), (9400.0, 10_000.0)] {
        let mut t = T::new();
        t.create(json!({"position": [x, 300.0]})).unwrap();
        let g = t.geometry();
        let r = &g.rises[0];
        let start = t.wall().start[0];
        let ends = r.span().map(|s| s + start);
        assert!(ends.iter().any(|e| (e - corner).abs() < 0.1), "{ends:?}");
        assert!((ends[1] - ends[0] - 1200.0).abs() < 0.1, "{ends:?}");
    }
}

/// Façade en deux murs alignés près du coin (#699) : celui du bout va seul jusqu'au coin, et rien
/// n'est compté deux fois.
#[test]
fn facade_coupee_pres_du_coin() {
    let area = |cut: Option<f64>| {
        let mut t = T::empty();
        let l0 = t.level().id;
        let mut points = vec![[100.0, 100.0]];
        points.extend(cut.map(|x| [x, 100.0]));
        points.extend([[9900.0, 100.0], [9900.0, 9900.0], [100.0, 9900.0]]);
        t.run("wall.create", json!({"level_id": l0, "points": points, "closed": true, "thickness": 200, "height": 2500}));
        t.roof = t.run("roof.generate", json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 400, "thickness": 250, "verge_overhang": 0}))["roof_id"].clone();
        t.create(json!({"position": [9400, 300]})).unwrap();
        let g = t.geometry();
        let pieces = g.rises.iter().flat_map(|r| &r.pieces);
        pieces
            .map(|x| plancraft_geom::wall_roof::area(&x.outline))
            .sum::<f64>()
    };
    let whole = area(None);
    for cut in [9700.0, 9600.0, 9300.0] {
        let split = area(Some(cut));
        assert!(
            (split - whole).abs() < whole * 0.01,
            "{cut} : {split} contre {whole}"
        );
    }
}
