//! Noms des lignes de métré (#743) : une sorte s'affiche par son nom, jamais par son code.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::elec_bom::{protection_kind, BomProtection};
use plancraft_commands::plumbing::FixtureKind;
use plancraft_commands::takeoff::ROOF_KINDS;
use plancraft_commands::takeoff_name::{Item, Namer};
use plancraft_commands::{registry, Env, Registry, Workspace};
use plancraft_model as m;
use schemars::JsonSchema;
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
        Self { reg, ws, doc }
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
}

/// Valeurs d'une énumération, lues dans son schéma.
fn values<T: JsonSchema>() -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                out.extend(o.get("const").and_then(Value::as_str).map(str::to_owned));
                if let Some(Value::Array(a)) = o.get("enum") {
                    out.extend(a.iter().filter_map(Value::as_str).map(str::to_owned));
                }
                o.values().for_each(|v| walk(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(
        &serde_json::to_value(schemars::schema_for!(T)).unwrap(),
        &mut out,
    );
    assert!(!out.is_empty());
    out
}

fn item<'a>(category: &'a str, kind: Option<&'a str>) -> Item<'a> {
    Item {
        category,
        label: None,
        kind,
        material_id: None,
        unit: "u",
    }
}

fn namer(lang: &str) -> Namer<'_> {
    let t = T::new();
    Namer::new(&t.ws.docs[&t.doc].project, lang)
}

#[test]
fn chaque_sorte_a_un_nom_dans_les_deux_langues() {
    let own = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let mut kinds: Vec<(&str, Vec<String>)> = vec![
        ("door", values::<m::OpeningKind>()),
        ("electrical", values::<m::ElecKind>()),
        ("electrical_protection", values::<m::PanelEquipmentKind>()),
        ("hvac", values::<m::HvacKind>()),
        ("stair", values::<m::StairShape>()),
        ("boxing", values::<m::BoxingAgainst>()),
        ("boxing_face", values::<m::BoxingAgainst>()),
        ("roof_window", values::<m::RoofWindowOperation>()),
        ("plumbing_fixture", values::<FixtureKind>()),
        ("railing", own(&["handrail", "fence", "terrace"])),
    ];
    kinds.extend(ROOF_KINDS.map(|(category, codes)| (category, own(codes))));
    let networks = values::<m::PipeNetwork>();
    kinds.push((
        "plumbing_pipe",
        networks.iter().map(|n| format!("{n}_x_x")).collect(),
    ));
    kinds.push((
        "plumbing_fitting",
        networks
            .iter()
            .flat_map(|n| ["elbow", "tee", "reducer"].map(|k| format!("{n}_{k}_x")))
            .collect(),
    ));
    for lang in ["fr", "en"] {
        let n = namer(lang);
        for (category, codes) in &kinds {
            let bare = n.name(item(category, None));
            let mut seen = Vec::new();
            for code in codes {
                let name = n.name(item(category, Some(code)));
                assert_ne!(name, bare, "{lang} {category} {code} sans nom");
                assert!(
                    !name.contains(['_', '{']),
                    "{lang} {category} {code} : {name}"
                );
                assert!(
                    !seen.contains(&name),
                    "{lang} {category} : {name} en double"
                );
                seen.push(name);
            }
        }
        for member in [
            "wall_plate",
            "ridge",
            "purlin",
            "rafter",
            "hip",
            "valley",
            "trimmer",
            "top_chord",
            "bottom_chord",
            "web",
        ] {
            let name = n.name(item("framing", Some(&format!("{member}:75x225"))));
            assert!(
                name.ends_with(" 75 × 225 mm") && !name.contains('_'),
                "{name}"
            );
        }
    }
}

#[test]
fn noms_composes() {
    let (fr, en) = (namer("fr"), namer("en"));
    for (category, kind, a, b) in [
        ("door", "swing", "Porte battante", "Swing door"),
        (
            "flashing",
            "wall_flashing",
            "Zinguerie · Solin",
            "Flashing and gutters · Wall flashing",
        ),
        (
            "flashing",
            "box_gutter",
            "Zinguerie · Chéneau",
            "Flashing and gutters · Box gutter",
        ),
        (
            "electrical",
            "ceiling_light",
            "Appareil électrique · Point lumineux au plafond",
            "Electrical device · Ceiling light point",
        ),
        (
            "electrical_cable",
            "cable_1p5mm2",
            "Câble électrique · 1,5 mm²",
            "Electrical cable · 1.5 mm²",
        ),
        (
            "electrical_protection",
            "breaker_16a",
            "Disjoncteur, 16 A",
            "Circuit breaker, 16 A",
        ),
        (
            "plumbing_pipe",
            "cold_x_x",
            "Tube de plomberie · Eau froide",
            "Plumbing pipe · Cold water",
        ),
        (
            "plumbing_pipe",
            "waste_pvc_100",
            "Tube de plomberie · Évacuation, pvc, DN 100",
            "Plumbing pipe · Drainage, pvc, DN 100",
        ),
        (
            "plumbing_fitting",
            "cold_reducer_20x16",
            "Raccord de plomberie · Eau froide, réduction, DN 20 × 16",
            "Plumbing fitting · Cold water, reducer, DN 20 × 16",
        ),
    ] {
        assert_eq!(fr.name(item(category, Some(kind))), a);
        assert_eq!(en.name(item(category, Some(kind))), b);
    }
    let rcd = protection_kind(&BomProtection {
        kind: "rcd".into(),
        rating_a: Some(40.0),
        rcd_type: Some(m::RcdType::Ac),
        sensitivity_ma: Some(30),
        qty: 1,
    });
    assert_eq!(
        fr.name(item("electrical_protection", Some(&rcd))),
        "Interrupteur différentiel, type AC, 30 mA, 40 A"
    );
    let window = Item {
        label: Some("780 × 980"),
        ..item("roof_window", Some("pivot"))
    };
    assert_eq!(
        fr.name(window),
        "Fenêtre de toit · À rotation · 780 × 980 mm"
    );
    let posts = item("railing", Some("guard"));
    assert_eq!(fr.name(posts), "Garde-corps (poteaux)");
    assert_eq!(
        fr.name(Item {
            unit: "ml",
            ..posts
        }),
        "Garde-corps (longueur)"
    );
}

/// Projet complet : aucun code dans les noms, totaux et estimation compris ; le code reste
/// dans `kind`.
#[test]
fn projet_complet_sans_code_affiche() {
    let mut t = T::new();
    let doc = t.ok("sample.open", json!({ "sample": "townhouse" }))["doc"].clone();
    for lang in ["fr", "en"] {
        let a = t.ok("takeoff.compute", json!({ "doc": doc, "locale": lang }));
        let e = t.ok("estimate.build", json!({ "doc": doc, "locale": lang }));
        let rows = [&a["lines"], &a["totals"], &e["lines"]];
        for row in rows.iter().flat_map(|r| r.as_array().unwrap()) {
            let name = row["name"].as_str().unwrap();
            assert!(!name.is_empty() && !name.contains('_'), "{row}");
        }
        let kinds = a["lines"].as_array().unwrap().iter();
        assert!(kinds.filter(|l| l["kind"] == "swing").count() > 0);
    }
}

/// Un prix saisi avant #743 porte « Porte · swing », ou le nom dans la langue du jour : la ligne
/// montre le nom courant. Un libellé choisi par l'utilisateur reste tel quel.
#[test]
fn libelle_de_prix_rempli_par_l_application() {
    let mut t = T::new();
    let doc = t.ok("sample.open", json!({ "sample": "townhouse" }))["doc"].clone();
    for (label, shown) in [
        ("Porte · swing", None),
        ("Door · swing", None),
        ("Porte battante", None),
        ("Swing door", None),
        ("Porte chêne", Some("Porte chêne")),
    ] {
        t.ok(
            "pricebook.set",
            json!({"doc": doc, "scope": "project", "code": "DOOR-SWING", "label": label, "unit": "u",
                "unit_price_cents": 25000, "vat_rate": 10, "category": "door", "kind": "swing"}),
        );
        for (lang, name) in [("fr", "Porte battante"), ("en", "Swing door")] {
            let e = t.ok("estimate.build", json!({ "doc": doc, "locale": lang }));
            let lines = e["lines"].as_array().unwrap();
            let line = lines.iter().find(|l| l["kind"] == "swing").unwrap();
            assert_eq!(line["code"], "DOOR-SWING");
            assert_eq!(line["name"], name);
            assert_eq!(line["price_label"].as_str(), shown, "{label} {lang}");
        }
    }
}
