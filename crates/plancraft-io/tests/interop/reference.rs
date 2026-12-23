//! Projets de référence du corpus (`tests/corpus/reference/*.plancraft`), produits par le projet
//! (licence MIT) à partir des commandes publiques : relancer avec `PLANCRAFT_UPDATE_CORPUS=1`
//! après un changement voulu.

use serde_json::json;

use super::Bench;

/// Noms des projets de référence (fichiers `<nom>.plancraft`).
pub const NAMES: [&str; 3] = ["maison-plain-pied", "maison-r1-cave", "appartement"];

/// Construit un projet de référence.
pub fn build(name: &str) -> Bench {
    match name {
        "maison-plain-pied" => plain_pied(),
        "maison-r1-cave" => r1_cave(),
        "appartement" => appartement(),
        _ => panic!("projet de référence inconnu : {name}"),
    }
}

/// Maison de plain-pied de 10 × 8 m : séjour, deux chambres et salle d'eau ; trois portes et
/// quatre fenêtres.
fn plain_pied() -> Bench {
    let mut b = Bench::new("Maison de plain-pied");
    let l0 = b.level(0);
    let ext = b.walls(
        &l0,
        json!([[0, 0], [10000, 0], [10000, 8000], [0, 8000]]),
        true,
        200,
    );
    // Cloison nord-sud à x = 6000, puis cloison est-ouest dans la partie est (y = 4000).
    let c1 = b.walls(&l0, json!([[6000, 100], [6000, 7900]]), false, 100);
    let c2 = b.walls(&l0, json!([[6050, 4000], [9900, 4000]]), false, 100);
    b.door(&ext[0], 2000, 900);
    b.door(&c1[0], 1200, 830);
    b.door(&c1[0], 5200, 830);
    b.window(&ext[0], 4000, 1800, 2150, 0);
    b.window(&ext[1], 2000, 1200, 1250, 900);
    b.window(&ext[1], 6000, 1000, 1250, 900);
    b.window(&ext[2], 3000, 1400, 1250, 900);
    let _ = c2;
    b
}

/// Maison R+1 sur cave, environ 90 m² habitables : cave sous l'emprise, rez-de-chaussée et
/// étage de 8 × 6,5 m chacun.
fn r1_cave() -> Bench {
    let mut b = Bench::new("Maison R+1 avec cave");
    b.ok(
        "level.create",
        json!({"name": "Cave", "kind": "cellar", "elevation": -2400, "storey_height": 2200, "floor_thickness": 200}),
    );
    b.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2500, "floor_thickness": 200}),
    );
    let outline = json!([[0, 0], [8000, 0], [8000, 6500], [0, 6500]]);
    let ids: Vec<String> = b
        .project()
        .levels
        .iter()
        .map(|l| l.id.to_string())
        .collect();
    for (i, level) in ids.iter().enumerate() {
        let kind = b.project().levels[i].kind;
        let ext = b.walls(level, outline.clone(), true, 250);
        match kind {
            plancraft_model::LevelKind::Cellar => {
                b.door(&ext[3], 1000, 800);
            }
            plancraft_model::LevelKind::GroundFloor => {
                let c = b.walls(level, json!([[4500, 125], [4500, 6375]]), false, 100);
                b.door(&ext[0], 1200, 900);
                b.door(&c[0], 3000, 830);
                b.window(&ext[0], 5500, 1200, 1350, 900);
                // Baie du séjour à l'est de la cloison (x de 4900 à 7300).
                b.window(&ext[2], 700, 2400, 2150, 0);
                b.window(&ext[2], 5200, 1000, 1250, 900);
            }
            _ => {
                let c = b.walls(level, json!([[125, 3500], [7875, 3500]]), false, 100);
                let c2 = b.walls(level, json!([[4000, 3550], [4000, 6375]]), false, 100);
                b.door(&c[0], 1000, 830);
                b.door(&c[0], 5000, 830);
                b.door(&c2[0], 1200, 730);
                b.window(&ext[0], 2000, 1000, 1250, 900);
                b.window(&ext[0], 6000, 1000, 1250, 900);
                b.window(&ext[2], 3000, 800, 1000, 1100);
                b.window(&ext[2], 5500, 1000, 1250, 900);
            }
        }
    }
    b
}

/// Appartement au 2e étage (altitude 5,6 m) de 12 × 6 m : séjour, cuisine, chambre et salle de
/// bains.
fn appartement() -> Bench {
    let mut b = Bench::new("Appartement");
    let l0 = b.level(0);
    b.ok(
        "level.update",
        json!({"level_id": l0, "name": "R+2", "elevation": 5600}),
    );
    let ext = b.walls(
        &l0,
        json!([[0, 0], [12000, 0], [12000, 6000], [0, 6000]]),
        true,
        180,
    );
    let c1 = b.walls(&l0, json!([[7000, 90], [7000, 5910]]), false, 70);
    let c2 = b.walls(&l0, json!([[7035, 3200], [11910, 3200]]), false, 70);
    let c3 = b.walls(&l0, json!([[3500, 3800], [6965, 3800]]), false, 70);
    b.door(&ext[3], 800, 900);
    b.door(&c1[0], 1000, 830);
    b.door(&c2[0], 1500, 730);
    b.door(&c3[0], 1000, 830);
    b.window(&ext[0], 1500, 1400, 1450, 950);
    b.window(&ext[0], 5000, 1400, 1450, 950);
    b.window(&ext[0], 9000, 1200, 1450, 950);
    b.window(&ext[2], 2000, 600, 800, 1500);
    b
}
