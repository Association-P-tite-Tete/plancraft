//! Banc de performance de PlanCraft (S00.5).
//!
//! - Projets de référence construits par des commandes publiques (jamais un fichier binaire
//!   versionné qui vieillirait avec le format) : maison R+1 sur cave d'environ 90 m² habitables
//!   ([`house`], REQ-01, REQ-02) et immeuble R+8 de 120 logements ([`tower`], REQ-08).
//! - Mesures : ouverture par `project.open` ([`measure_open`], REQ-03), temps de trame en plan et
//!   en 3D ([`measure_frames`], REQ-08), pas du curseur du soleil dans l'application
//!   ([`measure_sun_step`]), taille compressée du wasm ([`gzip_size`], REQ-09).
//! - Budgets de l'architecture (ADR 0001, § 4) et comparaison avec la branche principale
//!   ([`Report::check`], REQ-04, REQ-05, REQ-09).

#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub mod immeuble;
pub use immeuble::immeuble;
use plancraft_commands::view::PlanView;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_desktop::Desktop;
use plancraft_model::{LevelKind, Project, ProjectId};
use plancraft_render::{plan_scene, Adapter, PlanRenderer};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// --- Budgets (ADR 0001, § 4) ------------------------------------------------------------------

/// Ouverture d'une maison de 90 m² : 2 s (REQ-04).
pub const OPEN_BUDGET_MS: f64 = 2000.0;
/// Navigation en plan à 120 images par seconde : temps de trame p99 (REQ-09).
pub const PLAN_FRAME_BUDGET_MS: f64 = 1000.0 / 120.0;
/// Vue 3D à 60 images par seconde : temps de trame p99 (REQ-09).
pub const FRAME_3D_BUDGET_MS: f64 = 1000.0 / 60.0;
/// Ombres de l'heure choisie au curseur du soleil : temps de trame p99 (S24.24/REQ-06).
pub const SUN_FRAME_BUDGET_MS: f64 = 100.0;
/// Paquet wasm compressé : 15 Mo (REQ-09).
pub const WASM_BUDGET_BYTES: u64 = 15 * 1000 * 1000;
/// Hausse de la médiane d'ouverture au-delà de laquelle la PR reçoit un avertissement (REQ-05).
pub const REGRESSION_RATIO: f64 = 0.20;
/// Ouvertures par mesure (REQ-04).
pub const OPEN_RUNS: usize = 10;
/// Images par mesure de trame.
pub const FRAME_RUNS: usize = 120;
/// Nombre de pas du curseur du soleil mesurés, un par quart d'heure de 6 h à 21 h.
pub const SUN_STEP_RUNS: usize = 60;
/// Taille de la fenêtre des mesures de trame, en pixels.
pub const VIEWPORT: [u32; 2] = [1280, 720];

// --- Environnement --------------------------------------------------------------------------

/// Fichiers sur le disque, données de l'application en mémoire, horloge réelle, identifiants
/// uniques par compteur.
#[derive(Default)]
pub struct BenchEnv {
    ids: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
    /// Horloge figée (S26.1/REQ-02 : fichier identique à chaque génération) ; sinon l'heure.
    fixed_clock: Option<i64>,
}

impl BenchEnv {
    /// Environnement à horloge figée au 2026-12-07 08:00 UTC.
    pub fn fixed() -> Self {
        Self {
            fixed_clock: Some(1_796_630_400_000),
            ..Self::default()
        }
    }
}

fn io_error(path: &str, e: &std::io::Error) -> IoError {
    IoError {
        code: if e.kind() == std::io::ErrorKind::NotFound {
            "file_not_found"
        } else {
            "io_error"
        },
        path: path.to_owned(),
        detail: e.to_string(),
    }
}

impl Env for BenchEnv {
    fn now_millis(&self) -> i64 {
        if let Some(t) = self.fixed_clock {
            return t;
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&(self.ids.fetch_add(1, Ordering::SeqCst) + 1).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        std::fs::read(path).map_err(|e| io_error(path, &e))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        let tmp = format!("{path}.tmp");
        std::fs::write(&tmp, bytes).map_err(|e| io_error(path, &e))?;
        std::fs::rename(&tmp, path).map_err(|e| io_error(path, &e))
    }
    fn spill_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data_write(&format!("spill/{key}"), bytes)
    }
    fn spill_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data_read(&format!("spill/{key}"))
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data
            .lock()
            .unwrap()
            .insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: key.to_owned(),
                detail: String::new(),
            })
    }
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.starts_with(prefix))
            .map(|(k, v)| (k.clone(), v.len() as u64))
            .collect())
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.data.lock().unwrap().remove(key);
        Ok(())
    }
}

// --- Constructeur de projets -----------------------------------------------------------------

/// Registre complet (commandes et rendu, comme la CLI) et document en cours.
pub struct Builder {
    pub reg: Registry<Workspace>,
    pub ws: Workspace,
    pub doc: String,
}

impl Builder {
    /// Nouveau projet français.
    pub fn new(name: &str) -> Self {
        Self::with_env(name, BenchEnv::default())
    }

    /// Nouveau projet français dans l'environnement `env`.
    pub fn with_env(name: &str, env: BenchEnv) -> Self {
        let reg = plancraft_render::command::registry();
        let mut ws = Workspace::new(Arc::new(env));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": name, "country": "FR"}),
                &mut ws,
            )
            .expect("project.new")
            .output["doc"]
            .as_str()
            .expect("doc")
            .to_owned();
        Self { reg, ws, doc }
    }

    /// Exécute une commande sur le document (le champ `doc` est ajouté s'il manque).
    pub fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if input.get("doc").is_none() {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    /// Exécute une commande qui doit réussir.
    pub fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    pub fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }

    /// Identifiant du niveau de rang `i`.
    pub fn level(&self, i: usize) -> String {
        self.project().levels[i].id.to_string()
    }

    /// Murs créés par `wall.create` (un par segment du tracé).
    pub fn walls(
        &mut self,
        level: &str,
        points: Value,
        closed: bool,
        thickness: i32,
    ) -> Vec<String> {
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": points, "closed": closed, "thickness": thickness}),
        )["wall_ids"]
            .as_array()
            .expect("wall_ids")
            .iter()
            .map(|v| v.as_str().expect("id").to_owned())
            .collect()
    }

    pub fn door(&mut self, wall: &str, offset: i32, width: i32) {
        self.ok(
            "door.place",
            json!({"wall_id": wall, "offset": offset, "width": width, "height": 2150, "kind": "swing"}),
        );
    }

    pub fn window(&mut self, wall: &str, offset: i32, width: i32, height: i32, sill: i32) {
        self.ok(
            "window.place",
            json!({"wall_id": wall, "offset": offset, "width": width, "height": height, "sill": sill, "kind": "double"}),
        );
    }

    /// Appareil électrique posé en `point` (mm).
    pub fn device(&mut self, level: &str, kind: &str, point: [i32; 2]) {
        self.ok(
            "elec.place",
            json!({"level_id": level, "kind": kind, "point": point}),
        );
    }

    /// Enregistre le projet dans `path`.
    pub fn save(&mut self, path: &Path) {
        self.ok(
            "project.save",
            json!({"path": path.to_str().expect("chemin UTF-8")}),
        );
    }
}

/// Maison R+1 sur cave (REQ-01, REQ-02) : cave sous l'emprise, rez-de-chaussée et étage de
/// 8 × 6,5 m à murs de 25 cm, soit environ 90 m² habitables ; ouvertures, pièces détectées,
/// escalier, électricité, plomberie et cuisine.
pub fn house() -> Builder {
    let mut b = Builder::new("Maison R+1 avec cave");
    b.ok(
        "level.create",
        json!({"name": "Cave", "kind": "cellar", "elevation": -2400, "storey_height": 2200, "floor_thickness": 200}),
    );
    b.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2500, "floor_thickness": 200}),
    );
    let outline = json!([[0, 0], [8000, 0], [8000, 6500], [0, 6500]]);
    let levels: Vec<(String, LevelKind)> = b
        .project()
        .levels
        .iter()
        .map(|l| (l.id.to_string(), l.kind))
        .collect();
    let (mut ground, mut upper) = (String::new(), String::new());
    for (level, kind) in &levels {
        let ext = b.walls(level, outline.clone(), true, 250);
        match kind {
            LevelKind::Cellar => {
                b.door(&ext[3], 1000, 800);
                b.device(level, "ceiling_light", [4000, 3250]);
                b.device(level, "switch", [1600, 300]);
            }
            LevelKind::GroundFloor => {
                ground.clone_from(level);
                // Séjour à l'ouest, cuisine à l'est.
                let c = b.walls(level, json!([[4500, 125], [4500, 6375]]), false, 100);
                b.door(&ext[0], 1200, 900);
                b.door(&c[0], 3000, 830);
                b.window(&ext[0], 5500, 1200, 1350, 900);
                b.window(&ext[2], 1500, 2400, 2150, 0);
                b.window(&ext[2], 5200, 1000, 1250, 900);
                // Cuisine : meubles bas le long du mur est, évier, alimentation et évacuation.
                b.ok(
                    "kitchen.run.create",
                    json!({"wall_id": ext[1], "side": "left", "from": 600, "to": 3000, "kind": "base"}),
                );
                b.ok(
                    "plumb.fixture.place",
                    json!({"level_id": level, "kind": "sink", "point": [7550, 1500], "wall_id": ext[1]}),
                );
                for (network, z) in [("cold", 500), ("hot", 500), ("waste", 400)] {
                    b.ok(
                        "plumb.pipe.create",
                        json!({"level_id": level, "network": network, "points": [[7700, 300, z], [7700, 1500, z]]}),
                    );
                }
                for (kind, p) in [
                    ("socket", [7800, 2500]),
                    ("socket", [5000, 6300]),
                    ("socket", [300, 3000]),
                    ("switch", [1700, 300]),
                    ("ceiling_light", [2250, 3250]),
                    ("ceiling_light", [6250, 3250]),
                    ("hob", [7800, 2800]),
                    ("smoke_detector", [4000, 3250]),
                ] {
                    b.device(level, kind, p);
                }
            }
            _ => {
                upper.clone_from(level);
                // Deux chambres au sud, palier et salle de bains au nord.
                let c = b.walls(level, json!([[125, 3500], [7875, 3500]]), false, 100);
                let c2 = b.walls(level, json!([[4000, 3550], [4000, 6375]]), false, 100);
                b.door(&c[0], 1000, 830);
                b.door(&c[0], 5000, 830);
                b.door(&c2[0], 1200, 730);
                b.window(&ext[0], 2000, 1000, 1250, 900);
                b.window(&ext[0], 6000, 1000, 1250, 900);
                b.window(&ext[2], 3000, 800, 1000, 1100);
                b.ok(
                    "plumb.fixture.place",
                    json!({"level_id": level, "kind": "washbasin", "point": [6000, 6150], "wall_id": ext[2]}),
                );
                b.ok(
                    "plumb.fixture.place",
                    json!({"level_id": level, "kind": "shower", "point": [7400, 5700]}),
                );
                for (kind, p) in [
                    ("socket", [300, 1500]),
                    ("socket", [7700, 1500]),
                    ("ceiling_light", [2000, 1750]),
                    ("ceiling_light", [6000, 1750]),
                    ("ceiling_light", [6000, 5000]),
                    ("smoke_detector", [2000, 5000]),
                ] {
                    b.device(level, kind, p);
                }
            }
        }
    }
    // Escalier droit du rez-de-chaussée à l'étage, dans le séjour, le long du mur ouest.
    b.ok(
        "stair.create",
        json!({"from_level_id": ground, "to_level_id": upper, "shape": "straight", "origin": [700, 2000], "direction_deg": 90.0, "width": 900}),
    );
    b
}

/// Logements par étage de l'immeuble de référence.
pub const DWELLINGS_PER_STOREY: usize = 15;
/// Étages de logements de l'immeuble (R+1 à R+8).
pub const DWELLING_STOREYS: usize = 8;

/// Immeuble R+8 de 120 logements (REQ-08) : rez-de-chaussée de hall et huit étages de
/// 15 logements de 7 × 9 m de part et d'autre d'un couloir de 2 m (56 × 20 m).
pub fn tower() -> Builder {
    let mut b = Builder::new("Immeuble R+8");
    for i in 1..=DWELLING_STOREYS {
        b.ok(
            "level.create",
            json!({"name": format!("R+{i}"), "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
        );
    }
    const BAY: i32 = 7000;
    const BAYS: i32 = 8;
    let (south, north) = (
        (0..=BAYS).map(|k| [k * BAY, 0]),
        (0..=BAYS).rev().map(|k| [k * BAY, 20000]),
    );
    let outline: Vec<[i32; 2]> = south.chain(north).collect();
    let corridor =
        |y: i32| -> Value { json!((0..=BAYS).map(|k| [k * BAY, y]).collect::<Vec<_>>()) };
    let levels: Vec<String> = (0..=DWELLING_STOREYS).map(|i| b.level(i)).collect();
    for (i, level) in levels.iter().enumerate() {
        // Segments 0 à 7 : façade sud d'ouest en est ; 8 : pignon est ; 9 à 16 : façade nord
        // d'est en ouest ; 17 : pignon ouest.
        let ext = b.walls(level, json!(outline), true, 300);
        let cs = b.walls(level, corridor(9000), false, 200);
        let cn = b.walls(level, corridor(11000), false, 200);
        for k in 1..BAYS {
            b.walls(level, json!([[k * BAY, 0], [k * BAY, 9000]]), false, 180);
            b.walls(
                level,
                json!([[k * BAY, 11000], [k * BAY, 20000]]),
                false,
                180,
            );
        }
        if i == 0 {
            // Hall : portes d'entrée au sud et au nord.
            b.door(&ext[0], 3000, 1400);
            b.door(&ext[16], 3000, 1400);
            continue;
        }
        for k in 0..BAYS as usize {
            // Logement sud k : entrée sur le couloir, cloison jour/nuit, deux fenêtres.
            let x = k as i32 * BAY;
            b.door(&cs[k], 1000, 900);
            let c = b.walls(level, json!([[x, 4500], [x + BAY, 4500]]), false, 70);
            b.door(&c[0], 2500, 830);
            b.window(&ext[k], 1500, 1400, 1450, 950);
            b.window(&ext[k], 4500, 1400, 1450, 950);
            // Logement nord (la dernière travée nord, à l'est, est la cage d'escalier).
            if k + 1 < BAYS as usize {
                b.door(&cn[k], 1000, 900);
                let c = b.walls(level, json!([[x, 15500], [x + BAY, 15500]]), false, 70);
                b.door(&c[0], 2500, 830);
                let n = 16 - k;
                b.window(&ext[n], 1500, 1400, 1450, 950);
                b.window(&ext[n], 4500, 1400, 1450, 950);
            }
        }
    }
    b
}

// --- Mesures ---------------------------------------------------------------------------------

/// Médiane et percentile 99 d'une série, en millisecondes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub runs: usize,
    pub median_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

impl Stats {
    pub fn of(samples: &[Duration]) -> Self {
        let mut ms: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
        ms.sort_by(f64::total_cmp);
        Self {
            runs: ms.len(),
            median_ms: median(&ms),
            p99_ms: percentile(&ms, 0.99),
            max_ms: ms.last().copied().unwrap_or(0.0),
        }
    }
}

/// Médiane d'une série triée.
pub fn median(sorted: &[f64]) -> f64 {
    match sorted.len() {
        0 => 0.0,
        n if n % 2 == 1 => sorted[n / 2],
        n => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    }
}

/// Percentile `q` (0 à 1) d'une série triée, par la méthode du rang supérieur.
pub fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (q * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// Dossier de travail du banc (`target/bench/`).
pub fn work_dir() -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bench");
    std::fs::create_dir_all(&d).expect("dossier du banc");
    d
}

/// Construit et enregistre un projet de référence ; rend son chemin.
pub fn write_reference(name: &str, build: fn() -> Builder) -> PathBuf {
    let path = work_dir().join(format!("{name}.plancraft"));
    build().save(&path);
    path
}

/// Délai artificiel ajouté à chaque ouverture (`PLANCRAFT_BENCH_DELAY_MS`), pour vérifier que
/// le seuil et l'avertissement de régression se déclenchent (REQ-04, REQ-05).
pub fn injected_delay() -> Duration {
    std::env::var("PLANCRAFT_BENCH_DELAY_MS")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .map(|ms| Duration::from_secs_f64(ms.max(0.0) / 1000.0))
        .unwrap_or_default()
}

/// Ouvre `path` par `project.open` dans un espace de travail neuf et rend le temps écoulé
/// jusqu'au modèle prêt à interroger (REQ-03). Le registre est construit avant la mesure.
pub fn open_once(reg: &Registry<Workspace>, path: &Path) -> Duration {
    let mut ws = Workspace::new(Arc::new(BenchEnv::default()));
    let delay = injected_delay();
    let start = Instant::now();
    let out = reg
        .execute(
            "project.open",
            json!({"path": path.to_str().expect("chemin")}),
            &mut ws,
        )
        .unwrap_or_else(|e| panic!("project.open {} : {e:?}", path.display()));
    if !delay.is_zero() {
        std::thread::sleep(delay);
    }
    let elapsed = start.elapsed();
    let doc = out.output["doc"].as_str().expect("doc");
    assert!(ws.docs.contains_key(doc), "document ouvert");
    elapsed
}

/// `runs` ouvertures de `path` (REQ-03, REQ-04).
pub fn measure_open(path: &Path, runs: usize) -> Stats {
    let reg = plancraft_render::command::registry();
    // Une ouverture d'échauffement (caches du système de fichiers), hors mesure.
    let _ = open_once(&reg, path);
    let samples: Vec<Duration> = (0..runs).map(|_| open_once(&reg, path)).collect();
    Stats::of(&samples)
}

/// Temps de trame en navigation (REQ-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frames {
    /// Adaptateur graphique utilisé.
    pub adapter: String,
    /// Adaptateur logiciel : les budgets de trame sont indicatifs (pas de GPU sur la machine).
    pub software: bool,
    pub plan: Stats,
    #[serde(rename = "3d")]
    pub view3d: Stats,
    /// 3D quand l'heure du soleil change (S24.24/REQ-06) ; absent d'un ancien rapport.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun: Option<Stats>,
    /// Pas entier du curseur du soleil dans l'application, plan et 3D côte à côte (#674) ;
    /// absent d'un ancien rapport.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun_step: Option<Stats>,
}

/// Mesure `runs` images en plan (déplacement de la vue sur le niveau du milieu) et en 3D
/// (rotation autour du projet, ombres comprises), image relue comprise. `None` sans
/// adaptateur graphique.
pub fn measure_frames(p: &Project, runs: usize) -> Option<Frames> {
    let mut r = match PlanRenderer::new(Adapter::Auto) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("banc : pas d'adaptateur graphique ({e}), temps de trame non mesurés");
            return None;
        }
    };
    let adapter = r.gpu().describe();
    let software = r.gpu().is_software();
    let level: ProjectId = p.levels[p.levels.len() / 2].id;
    let scene = plan_scene(p);
    let (min, max) = extent(p);
    let mid = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
    let base = PlanView {
        level_id: Some(level),
        scale: 100,
        center: mid,
        zoom: 1.0,
        viewport: VIEWPORT,
        ..PlanView::default()
    };
    // Image d'échauffement (pavage, envoi au GPU), hors mesure.
    let _ = r.render_full(&scene, &base, Some(level), None, &[]);
    let span = [(max[0] - min[0]) / 2.0, (max[1] - min[1]) / 2.0];
    let plan: Vec<Duration> = (0..runs)
        .map(|i| {
            let t = i as f64 / runs as f64 * std::f64::consts::TAU;
            let view = PlanView {
                center: [mid[0] + span[0] * t.cos(), mid[1] + span[1] * t.sin()],
                ..base.clone()
            };
            let start = Instant::now();
            let img = r.render_full(&scene, &view, Some(level), None, &[]);
            let d = start.elapsed();
            assert_eq!(img.width, VIEWPORT[0]);
            d
        })
        .collect();
    let view = View3d::default();
    let cam = view.camera(p);
    let _ = r.render_3d_with(p, &view, &cam, VIEWPORT, true);
    let frames3d: Vec<Duration> = (0..runs)
        .map(|i| {
            let c = cam.orbit(360.0 * i as f64 / runs as f64, 0.0);
            let start = Instant::now();
            let img = r.render_3d_with(p, &view, &c, VIEWPORT, true);
            let d = start.elapsed();
            assert_eq!(img.width, VIEWPORT[0]);
            d
        })
        .collect();
    let mut located = p.clone();
    located.site.location = Some(plancraft_model::Location {
        lat: 47.32,
        lon: 5.04,
        timezone: "Europe/Paris".into(),
    });
    let _ = r.render_3d(&located, &view, VIEWPORT);
    let sun: Vec<Duration> = (0..runs)
        .map(|i| {
            // De 6 h à 21 h le 21 juin, comme le curseur.
            let minutes = 6 * 60 + 15 * 60 * i / runs;
            let v = View3d {
                sun_preview: Some(format!(
                    "2026-06-21T{:02}:{:02}",
                    minutes / 60,
                    minutes % 60
                )),
                ..view.clone()
            };
            let start = Instant::now();
            let img = r.render_3d(&located, &v, VIEWPORT);
            let d = start.elapsed();
            assert_eq!(img.width, VIEWPORT[0]);
            d
        })
        .collect();
    Some(Frames {
        adapter,
        software,
        plan: Stats::of(&plan),
        view3d: Stats::of(&frames3d),
        sun: Some(Stats::of(&sun)),
        sun_step: None,
    })
}

/// Mesure `runs` pas du curseur du soleil comme l'application les fait (#674), plan et 3D côte à
/// côte : la commande, ce que les panneaux relisent, puis l'image de la zone de dessin. `None`
/// sans adaptateur graphique.
pub fn measure_sun_step(path: &Path, runs: usize) -> Option<Stats> {
    let env = plancraft_commands::SystemEnv::with_data_dir(work_dir().join("bureau"));
    let mut d = Desktop::with_adapter(Arc::new(env), "fr", Adapter::Auto);
    d.resize(VIEWPORT[0], VIEWPORT[1]);
    let path = path.to_str().expect("chemin en UTF-8");
    d.open(path).expect("ouverture du projet");
    let doc = d.doc().expect("projet ouvert").to_owned();
    let call = |d: &mut Desktop, name: &str, input: Value| {
        d.ui_call(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    };
    call(
        &mut d,
        "site.set_location",
        json!({ "lat": 47.32, "lon": 5.04 }),
    );
    let right = json!({ "doc": doc, "view": { "kind": "3d" }, "pane": "right" });
    call(&mut d, "ui.views.open", right);
    call(
        &mut d,
        "ui.views.split",
        json!({ "doc": doc, "split": true }),
    );
    // Image d'échauffement, hors mesure. Seule l'absence d'adaptateur se passe de mesure.
    match d.frame() {
        Ok(_) => {}
        Err(e) if e.code == "render_unavailable" => {
            eprintln!("banc : {}, pas du soleil non mesuré", e.message);
            return None;
        }
        Err(e) => panic!("image de la zone de dessin : {e:?}"),
    }
    let steps: Vec<Duration> = (0..runs)
        .map(|i| {
            let minutes = 6 * 60 + 15 * 60 * i / runs;
            let instant = format!("2026-06-21T{:02}:{:02}", minutes / 60, minutes % 60);
            let start = Instant::now();
            call(
                &mut d,
                "view.3d.mode",
                json!({ "doc": doc, "view_id": "3d", "sun_preview": instant }),
            );
            let _ = (d.status(), d.levels(), d.inspector(), d.variants());
            let _ = (d.panels(), d.layout(), d.views_state());
            d.frame().expect("image de la zone de dessin");
            start.elapsed()
        })
        .collect();
    Some(Stats::of(&steps))
}

/// Emprise en plan des murs du projet, en mm.
fn extent(p: &Project) -> ([f64; 2], [f64; 2]) {
    let mut min = [f64::MAX; 2];
    let mut max = [f64::MIN; 2];
    for w in p.levels.iter().flat_map(|l| &l.walls) {
        for q in [w.start, w.end] {
            min = [min[0].min(q[0]), min[1].min(q[1])];
            max = [max[0].max(q[0]), max[1].max(q[1])];
        }
    }
    if min[0] > max[0] {
        return ([0.0; 2], [0.0; 2]);
    }
    (min, max)
}

/// Taille compressée (gzip, niveau maximal) d'un fichier, en octets (REQ-09).
pub fn gzip_size(path: &Path) -> std::io::Result<u64> {
    let bytes = std::fs::read(path)?;
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(&bytes)?;
    Ok(enc.finish()?.len() as u64)
}

// --- Rapport ---------------------------------------------------------------------------------

/// Résultat d'une exécution du banc (archivé sur la branche principale, REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// Ouverture de la maison de référence.
    pub open_house: Stats,
    /// Ouverture de l'immeuble R+8 (indicatif, sans budget).
    pub open_tower: Stats,
    /// Temps de trame sur l'immeuble R+8 ; absent sans adaptateur graphique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames: Option<Frames>,
    /// Taille compressée du wasm ; absente si aucun wasm n'a été fourni.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wasm_gzip_bytes: Option<u64>,
}

/// Verdict du banc.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Verdict {
    /// Budgets dépassés : la CI échoue (REQ-04, REQ-09).
    pub failures: Vec<String>,
    /// Régressions : avertissement sur la PR (REQ-05).
    pub warnings: Vec<String>,
    /// Budgets de trame dépassés sur un adaptateur logiciel : indicatif, sans avertissement.
    pub notes: Vec<String>,
}

impl Report {
    /// Compare aux budgets et, s'il y en a un, au résultat de la branche principale. Les budgets
    /// de trame ne s'imposent que sur un vrai GPU : sur un adaptateur logiciel ils sont
    /// seulement signalés.
    pub fn check(&self, baseline: Option<&Report>) -> Verdict {
        let mut v = Verdict::default();
        let open = self.open_house.median_ms;
        if open > OPEN_BUDGET_MS {
            v.failures.push(format!(
                "ouverture de la maison : médiane {open:.1} ms > budget {OPEN_BUDGET_MS:.0} ms"
            ));
        }
        if let Some(base) = baseline {
            let before = base.open_house.median_ms;
            if before > 0.0 && open > before * (1.0 + REGRESSION_RATIO) {
                v.warnings.push(format!(
                    "ouverture de la maison : médiane {open:.1} ms, +{:.0} % par rapport à main ({before:.1} ms)",
                    (open / before - 1.0) * 100.0
                ));
            }
        }
        if let Some(f) = &self.frames {
            let (sun, step) = (f.sun.as_ref(), f.sun_step.as_ref());
            let measures = [
                ("plan", &f.plan, PLAN_FRAME_BUDGET_MS),
                ("3D", &f.view3d, FRAME_3D_BUDGET_MS),
            ];
            for (name, stats, budget) in measures
                .into_iter()
                .chain(sun.map(|s| ("3D au soleil", s, SUN_FRAME_BUDGET_MS)))
                .chain(step.map(|s| ("du curseur du soleil", s, SUN_FRAME_BUDGET_MS)))
            {
                if stats.p99_ms > budget {
                    let msg = format!(
                        "trame {name} de l'immeuble R+8 : p99 {:.1} ms > budget {budget:.1} ms ({})",
                        stats.p99_ms, f.adapter
                    );
                    if f.software {
                        v.notes
                            .push(format!("{msg}, adaptateur logiciel : indicatif"));
                    } else {
                        v.failures.push(msg);
                    }
                }
            }
        }
        if let Some(size) = self.wasm_gzip_bytes {
            if size > WASM_BUDGET_BYTES {
                v.failures.push(format!(
                    "wasm compressé : {:.2} Mo > budget {:.0} Mo",
                    size as f64 / 1e6,
                    WASM_BUDGET_BYTES as f64 / 1e6
                ));
            }
        }
        v
    }

    /// Tableau Markdown du résultat (résumé du job de CI).
    pub fn markdown(&self, baseline: Option<&Report>, verdict: &Verdict) -> String {
        let mut s = String::from("## Banc de performance (S00.5)\n\n| Mesure | Résultat | Budget | main |\n|---|---|---|---|\n");
        let base_open = baseline.map(|b| format!("{:.1} ms", b.open_house.median_ms));
        s += &format!(
            "| Ouverture maison R+1, médiane sur {} | {:.1} ms | {OPEN_BUDGET_MS:.0} ms | {} |\n",
            self.open_house.runs,
            self.open_house.median_ms,
            base_open.unwrap_or_else(|| "—".into())
        );
        s += &format!(
            "| Ouverture immeuble R+8, médiane sur {} | {:.1} ms | — | {} |\n",
            self.open_tower.runs,
            self.open_tower.median_ms,
            baseline
                .map(|b| format!("{:.1} ms", b.open_tower.median_ms))
                .unwrap_or_else(|| "—".into())
        );
        match &self.frames {
            Some(f) => {
                s += &format!(
                    "| Trame plan R+8, p99 ({}) | {:.1} ms | {PLAN_FRAME_BUDGET_MS:.1} ms | — |\n",
                    f.adapter, f.plan.p99_ms
                );
                s += &format!(
                    "| Trame 3D R+8, p99 ({}) | {:.1} ms | {FRAME_3D_BUDGET_MS:.1} ms | — |\n",
                    f.adapter, f.view3d.p99_ms
                );
                if let Some(sun) = &f.sun {
                    s += &format!(
                        "| Trame 3D R+8 quand l'heure change, p99 ({}) | {:.1} ms | {SUN_FRAME_BUDGET_MS:.0} ms | — |\n",
                        f.adapter, sun.p99_ms
                    );
                }
                if let Some(step) = &f.sun_step {
                    s += &format!(
                        "| Pas du curseur du soleil R+8, plan et 3D, p99 ({}) | {:.1} ms | {SUN_FRAME_BUDGET_MS:.0} ms | — |\n",
                        f.adapter, step.p99_ms
                    );
                }
            }
            None => {
                s += "| Trames plan et 3D | non mesurées (pas d'adaptateur graphique) | — | — |\n"
            }
        }
        if let Some(size) = self.wasm_gzip_bytes {
            s += &format!(
                "| wasm compressé (gzip) | {:.2} Mo | {:.0} Mo | — |\n",
                size as f64 / 1e6,
                WASM_BUDGET_BYTES as f64 / 1e6
            );
        }
        for f in &verdict.failures {
            s += &format!("\n- Échec : {f}");
        }
        for w in &verdict.warnings {
            s += &format!("\n- Avertissement : {w}");
        }
        for n in &verdict.notes {
            s += &format!("\n- Note : {n}");
        }
        s.push('\n');
        s
    }
}
