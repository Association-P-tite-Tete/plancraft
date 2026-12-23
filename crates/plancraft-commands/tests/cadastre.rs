//! S20.2 : parcelle depuis le cadastre ouvert (recherche, import du contour, projection, bâti,
//! provenance, panne du service, parcelle introuvable).
//!
//! Les tests tournent sans réseau, sur des réponses enregistrées des services publics
//! (`tests/fixtures/cadastre/`, index `index.json` : URL → fichier ; données IGN sous Licence
//! Ouverte Etalab 2.0). Pour les réenregistrer : `PLANCRAFT_RECORD_CADASTRE=1 cargo test -p
//! plancraft-commands --test cadastre` (accès au réseau requis).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, SystemEnv, Workspace};
use serde_json::{json, Value};

const RECORD_VAR: &str = "PLANCRAFT_RECORD_CADASTRE";
/// Adresse d'un bâtiment public (mairie de Talant, Côte-d'Or).
const ADDRESS: &str = "1 Place de la Mairie 21240 Talant";
/// Parcelle voisine, avec bâtiments.
const PARCEL: &str = "21617000BE0312";

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cadastre")
}

fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Description du service réduite à la couche des parcelles (le reste est inutile au test).
fn trim_capabilities(xml: &str) -> String {
    let name = "CADASTRALPARCELS.PARCELLAIRE_EXPRESS:parcelle</Name>";
    let Some(at) = xml.find(name) else {
        return xml.to_owned();
    };
    let start = xml[..at].rfind("<FeatureType").unwrap_or(at);
    let end = xml[at..]
        .find("</FeatureType>")
        .map(|e| at + e + "</FeatureType>".len())
        .unwrap_or(xml.len());
    format!("<FeatureTypeList>{}</FeatureTypeList>\n", &xml[start..end])
}

/// Environnement de test : horloge fixe, réponses enregistrées, coupure du réseau à la demande.
struct FixtureEnv {
    ids: AtomicU64,
    offline: AtomicBool,
    record: bool,
    index: Mutex<BTreeMap<String, String>>,
}

impl FixtureEnv {
    fn new() -> Arc<Self> {
        let record = std::env::var_os(RECORD_VAR).is_some_and(|v| !v.is_empty());
        let index = std::fs::read(dir().join("index.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Arc::new(Self {
            ids: AtomicU64::new(1),
            offline: AtomicBool::new(false),
            record,
            index: Mutex::new(index),
        })
    }
}

impl Env for FixtureEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn http_get(&self, url: &str) -> Result<Vec<u8>, IoError> {
        if self.offline.load(Ordering::SeqCst) {
            return Err(IoError {
                code: "io_error",
                path: url.to_owned(),
                detail: "réseau coupé (test)".to_owned(),
            });
        }
        if self.record {
            let bytes = SystemEnv::default().http_get(url)?;
            let xml = url.contains("GetCapabilities");
            let bytes = if xml {
                trim_capabilities(&String::from_utf8_lossy(&bytes)).into_bytes()
            } else {
                // JSON réindenté : relisible et comparable d'un enregistrement à l'autre.
                serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .and_then(|v| serde_json::to_vec_pretty(&v).ok())
                    .unwrap_or(bytes)
            };
            let file = format!("{}.{}", fnv(url), if xml { "xml" } else { "json" });
            std::fs::create_dir_all(dir()).unwrap();
            std::fs::write(dir().join(&file), &bytes).unwrap();
            let mut index = self.index.lock().unwrap();
            index.insert(url.to_owned(), file);
            let mut text = serde_json::to_string_pretty(&*index).unwrap();
            text.push('\n');
            std::fs::write(dir().join("index.json"), text).unwrap();
            return Ok(bytes);
        }
        let file = self.index.lock().unwrap().get(url).cloned();
        let file = file.unwrap_or_else(|| {
            panic!("réponse non enregistrée pour {url} : relancer avec {RECORD_VAR}=1")
        });
        Ok(std::fs::read(dir().join(file)).unwrap())
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<FixtureEnv>,
    doc: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let env = FixtureEnv::new();
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, env, doc }
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if !name.starts_with("cadastre.") {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.run(name, input).expect_err(name)
    }

    fn site(&mut self) -> Value {
        self.ok("site.get", json!({}))
    }

    fn project(&mut self) -> Value {
        serde_json::to_value(&self.ws.doc(&self.doc).unwrap().project).unwrap()
    }

    fn import(&mut self, buildings: bool) -> Value {
        self.ok(
            "site.parcel.import_cadastre",
            json!({"parcel_id": PARCEL, "buildings": buildings}),
        )
    }
}

#[test]
fn req01_recherche_par_adresse() {
    let mut t = T::new();
    let out = t.ok("cadastre.search", json!({"query": ADDRESS}));
    let parcels = out["parcels"].as_array().unwrap();
    assert!(!parcels.is_empty() && parcels.len() <= 5);
    // La mairie est sur la parcelle la plus proche du point de l'adresse.
    assert_eq!(parcels[0]["id"], "21617000BE0313");
    assert_eq!(parcels[0]["address"], ADDRESS);
    assert_eq!(parcels[0]["city"], "Talant");
    assert_eq!(parcels[0]["section"], "BE");
    assert!(parcels[0]["area_m2"].as_f64().unwrap() > 0.0);
    // Du plus proche au plus loin.
    let d: Vec<f64> = parcels
        .iter()
        .map(|p| p["distance_m"].as_f64().unwrap())
        .collect();
    assert!(d.windows(2).all(|w| w[0] <= w[1]), "{d:?}");
}

#[test]
fn req01_recherche_par_reference() {
    let mut t = T::new();
    let out = t.ok(
        "cadastre.search",
        json!({"query": {"insee": "21617", "section": "be", "number": "312"}}),
    );
    assert_eq!(out["parcels"].as_array().unwrap().len(), 1);
    assert_eq!(out["parcels"][0]["id"], PARCEL);
    assert_eq!(out["parcels"][0]["number"], "0312");
    assert_eq!(out["parcels"][0]["area_m2"], json!(740.0));
    assert!(out["parcels"][0]["address"].is_null());
    // Identifiant cadastral saisi d'un bloc (espaces et minuscules tolérés).
    let out = t.ok("cadastre.search", json!({"query": "21617 000 be 0312"}));
    assert_eq!(out["parcels"][0]["id"], PARCEL);
    // Référence mal formée : refusée sans requête.
    let e = t.err(
        "cadastre.search",
        json!({"query": {"insee": "216", "section": "BE", "number": "312"}}),
    );
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req02_req03_req05_import_du_contour() {
    let mut t = T::new();
    let out = t.import(false);
    assert!(out["parcel_id"].is_string());
    // Surface géométrique proche de la contenance cadastrale (740 m²), sans lui être égale :
    // la contenance est une surface fiscale.
    let area_m2 = out["area_mm2"].as_f64().unwrap() / 1e6;
    assert!((area_m2 - 740.0).abs() / 740.0 < 0.05, "{area_m2}");
    assert_eq!(out["buildings"], 0);
    // REQ-05 : provenance.
    let src = &out["source"];
    assert_eq!(src["provider"], "fr-cadastre");
    assert_eq!(src["reference"], PARCEL);
    assert_eq!(src["licence"], "Licence Ouverte Etalab 2.0");
    assert_eq!(src["vintage"], "2026-06-01");
    assert_eq!(src["imported_on"], "2026-12-07");
    assert_eq!(src["contenance_m2"], json!(740.0));
    // REQ-03 : Lambert-93, origine arrondie au mètre au centre de la parcelle, contour en mm
    // autour de l'origine.
    let geo = &out["geo"];
    assert_eq!(geo["crs"], "EPSG:2154");
    let origin = [
        geo["origin"][0].as_f64().unwrap(),
        geo["origin"][1].as_f64().unwrap(),
    ];
    assert_eq!(origin[0] % 1000.0, 0.0);
    assert_eq!(origin[1] % 1000.0, 0.0);
    // Talant (21) : environ 851,6 km E, 6 694,8 km N en Lambert-93.
    assert!((origin[0] / 1e6 - 851.6).abs() < 1.0, "{origin:?}");
    assert!((origin[1] / 1e6 - 6694.8).abs() < 1.0, "{origin:?}");
    let s = t.site();
    let poly = s["parcel"]["polygon"].as_array().unwrap();
    assert!(poly.len() >= 3);
    for q in poly {
        for c in q.as_array().unwrap() {
            let v = c.as_f64().unwrap();
            assert_eq!(v, v.round(), "arrondi au mm");
            assert!(v.abs() < 60_000.0, "autour de l'origine : {v}");
        }
    }
    // Nord géographique posé (Talant est à l'est du méridien de Lambert-93 : nord penché vers
    // l'ouest, angle juste sous 360°).
    let north = out["north_deg"].as_f64().unwrap();
    assert!((357.5..360.0).contains(&north), "{north}");
    assert_eq!(s["north_deg"], out["north_deg"]);
    // S24.15/REQ-04 : `site.get` rend la provenance (référence, millésime, contenance) au
    // panneau Terrain.
    assert_eq!(s["parcel"]["source"]["reference"], PARCEL);
    assert_eq!(s["parcel"]["source"]["vintage"], "2026-06-01");
    assert_eq!(s["parcel"]["source"]["contenance_m2"], json!(740.0));
    // Le projet garde la provenance.
    let p = t.project();
    assert_eq!(p["site"]["parcel"]["source"]["reference"], PARCEL);
    assert_eq!(p["site"]["geo"]["crs"], "EPSG:2154");
}

#[test]
fn req04_batiments_existants() {
    let mut t = T::new();
    let out = t.import(true);
    let n = out["buildings"].as_u64().unwrap();
    assert!(n >= 1, "au moins un bâtiment sur la parcelle");
    let p = t.project();
    let b = p["site"]["reference_buildings"].as_array().unwrap();
    assert_eq!(b.len() as u64, n);
    for building in b {
        assert!(["hard", "light"].contains(&building["kind"].as_str().unwrap()));
        assert!(building["polygon"].as_array().unwrap().len() >= 3);
    }
    // Réimport sans l'option : les bâtiments de référence sont retirés, l'origine est gardée.
    let origin = p["site"]["geo"]["origin"].clone();
    t.import(false);
    let p = t.project();
    assert!(p["site"].get("reference_buildings").is_none());
    assert_eq!(p["site"]["geo"]["origin"], origin);
}

#[test]
fn nord_deja_regle_garde() {
    let mut t = T::new();
    t.ok("site.set_north", json!({"angle_deg": 10}));
    let out = t.import(false);
    assert!(out["north_deg"].is_null());
    assert_eq!(t.site()["north_deg"], json!(10.0));
}

#[test]
fn annulation_et_rejeu_sans_reseau() {
    let mut t = T::new();
    t.ok(
        "site.parcel.set",
        json!({"points": [[0, 0], [1000, 0], [1000, 1000]]}),
    );
    let drawn = t.site();
    t.import(true);
    let imported = t.project()["site"].clone();
    t.ok("history.undo", json!({}));
    assert_eq!(t.site(), drawn, "parcelle précédente remise");
    assert!(t.project()["site"].get("geo").is_none());
    // Le rejeu reprend le résultat enregistré : aucune requête.
    t.env.offline.store(true, Ordering::SeqCst);
    t.ok("history.redo", json!({}));
    assert_eq!(t.project()["site"], imported);
}

#[test]
fn req07_service_injoignable() {
    let mut t = T::new();
    t.ok(
        "site.parcel.set",
        json!({"points": [[0, 0], [1000, 0], [1000, 1000]]}),
    );
    let before = t.project();
    t.env.offline.store(true, Ordering::SeqCst);
    let e = t.err(
        "site.parcel.import_cadastre",
        json!({"parcel_id": PARCEL, "buildings": true}),
    );
    assert_eq!(e.code, "cadastre_unreachable");
    assert_eq!(e.params["service"], "data.geopf.fr");
    assert_eq!(t.project(), before, "projet inchangé");
    let e = t.err("cadastre.search", json!({"query": ADDRESS}));
    assert_eq!(e.code, "cadastre_unreachable");
    let msg = e.message("fr");
    assert!(msg.contains("data.geopf.fr"), "{msg}");
}

#[test]
fn req08_parcelle_introuvable() {
    let mut t = T::new();
    let e = t.err(
        "cadastre.search",
        json!({"query": {"insee": "21617", "section": "BE", "number": "9999"}}),
    );
    assert_eq!(e.code, "parcel_not_found");
    assert!(
        e.message("fr").contains("21617 BE 9999"),
        "{}",
        e.message("fr")
    );
    let before = t.project();
    let e = t.err(
        "site.parcel.import_cadastre",
        json!({"parcel_id": "21617000BE9999"}),
    );
    assert_eq!(e.code, "parcel_not_found");
    assert_eq!(t.project(), before);
    // Le message historique de S20.1 (projet sans parcelle) est inchangé.
    let e = t.err(
        "site.parcel.update",
        json!({"vertex_index": 0, "point": [0, 0]}),
    );
    assert_eq!(e.message("fr"), "Le projet n'a pas de parcelle.");
}

#[test]
fn req06_aucune_cle() {
    // Les adresses des services sont publiques et sans paramètre d'authentification.
    let index: BTreeMap<String, String> =
        serde_json::from_slice(&std::fs::read(dir().join("index.json")).unwrap()).unwrap();
    assert!(!index.is_empty());
    for url in index.keys() {
        let lower = url.to_lowercase();
        assert!(url.starts_with("https://data.geopf.fr/"), "{url}");
        for secret in ["key", "token", "apikey", "password", "secret"] {
            assert!(!lower.contains(secret), "{url}");
        }
    }
}
