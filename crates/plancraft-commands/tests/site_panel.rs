//! S24.15 : outils du métier Terrain (REQ-09) et contour saisi à la main quand le cadastre ne
//! répond pas (REQ-03). Le panneau lui-même est testé par vitest (apps/desktop/ui).

use plancraft_commands::tools::{trade_icon, Gesture, TRADES};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, Env, Workspace};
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

fn site_tools() -> Vec<(&'static str, plancraft_commands::tools::Tool)> {
    let reg = registry();
    let mut tools: Vec<_> = reg
        .tools()
        .filter(|(_, t)| t.trade == "site")
        .map(|(c, t)| (c, t.clone()))
        .collect();
    tools.sort_by_key(|(_, t)| t.rank);
    tools
}

#[test]
fn req09_metier_terrain_et_ses_outils() {
    assert!(TRADES.contains(&"site"));
    assert_eq!(trade_icon("site"), Some("metier-terrain"));
    let all = site_tools();
    let tools: Vec<_> = all.iter().map(|(_, t)| t.clone()).collect();
    assert_eq!(all[0].0, "site.parcel.set");
    assert!(all[1..].iter().all(|(c, _)| *c == "site.feature.place"));
    let ids: Vec<&str> = tools.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "site-parcel",
            "site-access",
            "site-parking",
            "site-fence",
            "site-tree",
            "site-water",
            "site-electricity",
            "site-sewer",
            "site-telecom",
            "site-gas"
        ]
    );
    for t in &tools[1..] {
        let kind = t.id.strip_prefix("site-").unwrap();
        assert_eq!(t.defaults["kind"], kind, "{}", t.id);
        if kind == "fence" {
            assert_eq!(t.gesture, Gesture::Polyline);
            assert_eq!(t.fills, ["points"]);
        } else {
            // Le point cliqué remplit `position` de `site.feature.place`.
            assert_eq!(t.gesture, Gesture::Point, "{}", t.id);
            assert_eq!(t.fills, ["position"], "{}", t.id);
        }
    }
    assert_eq!(tools[0].gesture, Gesture::Polygon);
    assert_eq!(tools[0].fills, ["points"]);
}

fn ws() -> (Workspace, String) {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Terrain"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    (ws, doc)
}

/// REQ-09 et REQ-03 : ce que remplit un geste suffit à la commande de l'outil.
#[test]
fn req09_gestes_des_outils_executes() {
    let reg = registry();
    let (mut ws, doc) = ws();
    let tools: Vec<_> = site_tools().into_iter().map(|(_, t)| t).collect();
    // Contour à la main (REQ-03).
    let mut input = json!({"doc": doc});
    input["points"] = json!([
        [0.0, 0.0],
        [20000.0, 0.0],
        [20000.0, 30000.0],
        [0.0, 30000.0]
    ]);
    reg.execute("site.parcel.set", input, &mut ws).unwrap();
    for t in &tools[1..] {
        let mut input: Value = Value::Object(t.defaults.clone());
        input["doc"] = json!(doc);
        if t.gesture == Gesture::Point {
            input["position"] = json!([5000.0, 5000.0]);
        } else {
            input["points"] = json!([[0.0, 0.0], [20000.0, 0.0]]);
        }
        let out = reg
            .execute("site.feature.place", input, &mut ws)
            .unwrap_or_else(|e| panic!("{} : {e:?}", t.id));
        assert!(out.output["feature_id"].is_string(), "{}", t.id);
    }
    let site = reg
        .execute("site.get", json!({"doc": doc}), &mut ws)
        .unwrap()
        .output;
    assert_eq!(site["features"].as_array().unwrap().len(), 9);
    assert!(site["parcel"]["area_m2"].as_f64().unwrap() > 599.0);
    assert!(site["parcel"].get("source").is_none());
}
