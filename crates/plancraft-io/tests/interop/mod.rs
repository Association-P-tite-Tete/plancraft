//! Outils communs aux tests d'interopérabilité (S12.9) : banc de commandes, projets de référence,
//! mesures comparables, comparateur à tolérances et rapport des écarts.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_model::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub mod reference;

// --- Banc -----------------------------------------------------------------------------------

/// Horloge fixe, identifiants déterministes, fichiers en mémoire (lecture repliée sur le disque).
pub struct TestEnv {
    ids: AtomicU64,
    pub files: Mutex<BTreeMap<String, Vec<u8>>>,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_242_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        if let Some(b) = self.files.lock().unwrap().get(path) {
            return Ok(b.clone());
        }
        std::fs::read(path).map_err(|e| IoError {
            code: if e.kind() == std::io::ErrorKind::NotFound {
                "file_not_found"
            } else {
                "io_error"
            },
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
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

/// Registre complet (commandes et rendu) et espace de travail sur un document.
pub struct Bench {
    pub reg: Registry<Workspace>,
    pub ws: Workspace,
    pub env: Arc<TestEnv>,
    pub doc: String,
}

impl Bench {
    /// Banc sans document.
    pub fn empty() -> Self {
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Default::default(),
            data: Default::default(),
        });
        Self {
            reg: plancraft_render::command::registry(),
            ws: Workspace::new(env.clone()),
            env,
            doc: String::new(),
        }
    }

    /// Nouveau projet français.
    pub fn new(name: &str) -> Self {
        let mut b = Self::empty();
        b.doc = b
            .reg
            .execute(
                "project.new",
                json!({"name": name, "country": "FR"}),
                &mut b.ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        b
    }

    /// Projet ouvert depuis un fichier `.plancraft` du disque.
    pub fn open(path: &Path) -> Self {
        let mut b = Self::empty();
        b.doc = b
            .reg
            .execute(
                "project.open",
                json!({"path": path.to_str().unwrap()}),
                &mut b.ws,
            )
            .unwrap_or_else(|e| panic!("ouverture de {} : {e:?}", path.display()))
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        b
    }

    pub fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if !self.doc.is_empty() && input.get("doc").is_none() {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    pub fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    pub fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }

    pub fn level(&self, i: usize) -> String {
        self.project().levels[i].id.to_string()
    }

    /// Fichier écrit par une commande (en mémoire).
    pub fn written(&self, path: &str) -> Vec<u8> {
        self.env.files.lock().unwrap()[path].clone()
    }

    /// Murs créés par `wall.create`.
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
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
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
}

// --- Chemins ---------------------------------------------------------------------------------

/// Racine du dépôt.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `tests/corpus/`.
pub fn corpus() -> PathBuf {
    root().join("tests/corpus")
}

/// Dossier des fichiers produits pour la CI (`target/tmp/interop/`).
pub fn out_dir() -> PathBuf {
    let d = root().join("target/tmp/interop");
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `PLANCRAFT_UPDATE_CORPUS=1` : réécrire les fichiers produits par le projet et les attendus.
pub fn update() -> bool {
    std::env::var("PLANCRAFT_UPDATE_CORPUS").is_ok_and(|v| v == "1")
}

// --- Mesures et comparaison (REQ-03 à REQ-05) ------------------------------------------------

/// Unité d'une mesure : elle choisit la tolérance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// Longueur en mm : écart accepté 1 mm (REQ-04).
    Mm,
    /// Surface en m² : écart accepté 0,01 m² (REQ-04).
    M2,
    /// Compte exact.
    Count,
}

impl Unit {
    pub fn tolerance(self) -> f64 {
        match self {
            Unit::Mm => 1.0,
            Unit::M2 => 0.01,
            Unit::Count => 0.0,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Unit::Mm => "mm",
            Unit::M2 => "m²",
            Unit::Count => "",
        }
    }
}

/// Une valeur mesurée sur un élément : `wall` / identifiant / `length` = 5000 mm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    /// Famille : `wall`, `opening`, `room`, `level`, `mesh`…
    pub kind: String,
    /// Identifiant de l'élément (celui du projet quand il existe).
    pub id: String,
    /// Grandeur : `length`, `width`, `area`…
    pub field: String,
    pub value: f64,
    pub unit: Unit,
}

impl Measure {
    pub fn new(kind: &str, id: impl ToString, field: &str, value: f64, unit: Unit) -> Self {
        Self {
            kind: kind.into(),
            id: id.to_string(),
            field: field.into(),
            value,
            unit,
        }
    }
    fn key(&self) -> (String, String, String) {
        (self.kind.clone(), self.id.clone(), self.field.clone())
    }
}

/// Un élément différent : absent d'un côté, ou valeur hors tolérance.
#[derive(Debug, Clone, PartialEq)]
pub struct Diff {
    pub kind: String,
    pub id: String,
    pub field: String,
    pub expected: Option<f64>,
    pub got: Option<f64>,
    pub unit: Unit,
}

/// Compare deux jeux de mesures, élément par élément (REQ-03, REQ-04). Un écart égal à la
/// tolérance est accepté ; au-delà, ou s'il manque d'un côté, l'élément est rapporté.
pub fn compare(expected: &[Measure], got: &[Measure]) -> Vec<Diff> {
    let e: BTreeMap<_, _> = expected.iter().map(|m| (m.key(), m)).collect();
    let g: BTreeMap<_, _> = got.iter().map(|m| (m.key(), m)).collect();
    let mut diffs = Vec::new();
    for (k, m) in &e {
        match g.get(k) {
            None => diffs.push(Diff {
                kind: k.0.clone(),
                id: k.1.clone(),
                field: k.2.clone(),
                expected: Some(m.value),
                got: None,
                unit: m.unit,
            }),
            Some(o) => {
                // Marge d'arrondi des flottants : 1 mm « pile » reste accepté.
                if (m.value - o.value).abs() > m.unit.tolerance() + 1e-9 {
                    diffs.push(Diff {
                        kind: k.0.clone(),
                        id: k.1.clone(),
                        field: k.2.clone(),
                        expected: Some(m.value),
                        got: Some(o.value),
                        unit: m.unit,
                    });
                }
            }
        }
    }
    for (k, m) in &g {
        if !e.contains_key(k) {
            diffs.push(Diff {
                kind: k.0.clone(),
                id: k.1.clone(),
                field: k.2.clone(),
                expected: None,
                got: Some(m.value),
                unit: m.unit,
            });
        }
    }
    diffs
}

fn value(v: Option<f64>, unit: Unit) -> String {
    match v {
        None => "absent".into(),
        Some(v) => match unit {
            Unit::Count => format!("{v}"),
            Unit::Mm => format!("{v:.1} {}", unit.label()),
            Unit::M2 => format!("{v:.3} {}", unit.label()),
        },
    }
}

/// Rapport Markdown d'un aller-retour (REQ-05) : une ligne par élément différent, avec son
/// identifiant, la valeur attendue et la valeur obtenue.
pub fn report(case: &str, compared: usize, diffs: &[Diff]) -> String {
    let mut s = String::new();
    if diffs.is_empty() {
        let _ = writeln!(
            s,
            "- **{case}** : {compared} mesures identiques (tolérances 1 mm, 0,01 m²)"
        );
        return s;
    }
    let _ = writeln!(
        s,
        "#### Échec : {case} ({} élément(s) différent(s))\n",
        diffs.len()
    );
    let _ = writeln!(s, "| Élément | Identifiant | Grandeur | Attendu | Obtenu |");
    let _ = writeln!(s, "| --- | --- | --- | --- | --- |");
    for d in diffs {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} |",
            d.kind,
            d.id,
            d.field,
            value(d.expected, d.unit),
            value(d.got, d.unit)
        );
    }
    s
}

/// Compare, écrit le rapport dans `target/tmp/interop/<cas>.md` (publié par le job CI
/// `interop`) et échoue en listant les éléments différents.
pub fn check(case: &str, expected: &[Measure], got: &[Measure]) {
    assert!(!expected.is_empty(), "{case} : aucune mesure attendue");
    let diffs = compare(expected, got);
    let text = report(case, expected.len(), &diffs);
    let file = case.replace(['/', ' '], "-");
    std::fs::write(out_dir().join(format!("{file}.md")), &text).unwrap();
    assert!(diffs.is_empty(), "aller-retour {case} en échec :\n{text}");
}

// --- Mesures du modèle ------------------------------------------------------------------------

/// Murs (longueur, épaisseur, hauteur), ouvertures (largeur, hauteur, allège), pièces (surface)
/// et nombre d'éléments par niveau.
pub fn model_measures(p: &Project) -> Vec<Measure> {
    let mut out = Vec::new();
    for l in &p.levels {
        out.push(Measure::new(
            "level",
            l.id,
            "walls",
            l.walls.len() as f64,
            Unit::Count,
        ));
        out.push(Measure::new(
            "level",
            l.id,
            "rooms",
            l.rooms.len() as f64,
            Unit::Count,
        ));
        out.push(Measure::new(
            "level",
            l.id,
            "elevation",
            l.elevation,
            Unit::Mm,
        ));
        for w in &l.walls {
            out.push(Measure::new("wall", w.id, "length", w.length(), Unit::Mm));
            out.push(Measure::new(
                "wall",
                w.id,
                "thickness",
                w.thickness,
                Unit::Mm,
            ));
            for o in &w.openings {
                out.push(Measure::new("opening", o.id, "width", o.width, Unit::Mm));
                out.push(Measure::new("opening", o.id, "height", o.height, Unit::Mm));
                out.push(Measure::new("opening", o.id, "offset", o.offset, Unit::Mm));
            }
        }
        for r in &l.rooms {
            let area = plancraft_geom::rooms::region_area(&r.polygon) / 1e6;
            out.push(Measure::new("room", r.id, "area", area, Unit::M2));
        }
    }
    out
}

/// Aire signée d'un anneau (mm²).
pub fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

// --- DXF ---------------------------------------------------------------------------------------

/// Hachure lue dans le texte d'un DXF : calque et contour (une seule boucle polyligne, telle que
/// l'écrit PlanCraft). Le lecteur de `plancraft-io` ignore les hachures (manque déclaré) : ce
/// petit lecteur de codes de groupe sert seulement au test.
pub fn dxf_hatches(text: &str) -> Vec<(String, Vec<[f64; 2]>)> {
    let lines: Vec<&str> = text.lines().collect();
    let pairs: Vec<(i32, &str)> = lines
        .chunks(2)
        .filter(|c| c.len() == 2)
        .filter_map(|c| Some((c[0].trim().parse().ok()?, c[1].trim())))
        .collect();
    let num = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
    let mut out = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i] != (0, "HATCH") {
            i += 1;
            continue;
        }
        let mut layer = String::new();
        let mut ring = Vec::new();
        i += 1;
        while i < pairs.len() && pairs[i].0 != 0 {
            match pairs[i].0 {
                8 => layer = pairs[i].1.to_owned(),
                93 => {
                    let n: usize = pairs[i].1.parse().unwrap_or(0);
                    for k in 0..n {
                        let (x, y) = (pairs.get(i + 1 + 2 * k), pairs.get(i + 2 + 2 * k));
                        if let (Some(x), Some(y)) = (x, y) {
                            ring.push([num(x.1), num(y.1)]);
                        }
                    }
                    i += 2 * n;
                }
                _ => {}
            }
            i += 1;
        }
        out.push((layer, ring));
    }
    out
}

/// Centre de gravité d'un anneau.
pub fn centroid(ring: &[[f64; 2]]) -> [f64; 2] {
    let a = ring_area(ring);
    if a.abs() < 1e-9 {
        let n = ring.len().max(1) as f64;
        return [
            ring.iter().map(|p| p[0]).sum::<f64>() / n,
            ring.iter().map(|p| p[1]).sum::<f64>() / n,
        ];
    }
    let n = ring.len();
    let (mut cx, mut cy) = (0.0, 0.0);
    for i in 0..n {
        let (p, q) = (ring[i], ring[(i + 1) % n]);
        let c = p[0] * q[1] - q[0] * p[1];
        cx += (p[0] + q[0]) * c;
        cy += (p[1] + q[1]) * c;
    }
    [cx / (6.0 * a), cy / (6.0 * a)]
}

/// Repère d'un mur : origine, direction unitaire de l'axe.
pub fn axis(start: [f64; 2], end: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let d = [end[0] - start[0], end[1] - start[1]];
    let l = d[0].hypot(d[1]).max(1e-12);
    (start, [d[0] / l, d[1] / l])
}

/// Coordonnées d'un point dans le repère d'un mur : (le long de l'axe, de côté).
pub fn along(o: [f64; 2], u: [f64; 2], p: [f64; 2]) -> (f64, f64) {
    let r = [p[0] - o[0], p[1] - o[1]];
    (r[0] * u[0] + r[1] * u[1], -r[0] * u[1] + r[1] * u[0])
}

/// Mesures d'un contour : surface (m²), centre (mm) et, si un axe est donné, étendue le long de
/// cet axe (mm).
pub fn shape_measures(
    kind: &str,
    id: &str,
    ring: &[[f64; 2]],
    axis: Option<([f64; 2], [f64; 2])>,
) -> Vec<Measure> {
    let c = centroid(ring);
    let mut out = vec![
        Measure::new(kind, id, "area", ring_area(ring).abs() / 1e6, Unit::M2),
        Measure::new(kind, id, "x", c[0], Unit::Mm),
        Measure::new(kind, id, "y", c[1], Unit::Mm),
    ];
    if let Some((o, u)) = axis {
        let a: Vec<f64> = ring.iter().map(|p| along(o, u, *p).0).collect();
        let lo = a.iter().copied().fold(f64::MAX, f64::min);
        let hi = a.iter().copied().fold(f64::MIN, f64::max);
        out.push(Measure::new(kind, id, "length", hi - lo, Unit::Mm));
    }
    out
}

/// Morceau attendu d'un dessin DXF : famille, identifiant, calque, contour, axe éventuel.
pub struct Piece {
    pub kind: &'static str,
    pub id: String,
    pub layer: &'static str,
    pub ring: Vec<[f64; 2]>,
    pub axis: Option<([f64; 2], [f64; 2])>,
}

/// Ce que le DXF d'un niveau doit porter : un morceau hachuré par tronçon de mur (entre deux
/// baies) sur le calque des murs, une hachure par pièce sur le calque des pièces, et le
/// symbole de chaque ouverture sur le calque des ouvertures.
pub fn dxf_pieces(b: &mut Bench, level: &str) -> Vec<Piece> {
    let walls = b.ok("wall.list", json!({"level_id": level}));
    let rooms = b.ok("room.list", json!({"level_id": level}));
    let mut out = Vec::new();
    for w in walls["walls"].as_array().unwrap() {
        let id = w["wall_id"].as_str().unwrap();
        let start: [f64; 2] = serde_json::from_value(w["start"].clone()).unwrap();
        let end: [f64; 2] = serde_json::from_value(w["end"].clone()).unwrap();
        let outline: Vec<Vec<[f64; 2]>> = serde_json::from_value(w["outline"].clone()).unwrap();
        for (k, ring) in outline.into_iter().enumerate() {
            out.push(Piece {
                kind: "wall",
                id: format!("{id}/{}", k + 1),
                layer: "Murs",
                ring,
                axis: Some(axis(start, end)),
            });
        }
    }
    for r in rooms["rooms"].as_array().unwrap() {
        let poly: Vec<Vec<[f64; 2]>> = serde_json::from_value(r["polygon"].clone()).unwrap();
        out.push(Piece {
            kind: "room",
            id: r["room_id"].as_str().unwrap().to_owned(),
            layer: "Pièces",
            ring: poly[0].clone(),
            axis: None,
        });
    }
    out
}

/// Mesures attendues dans le DXF d'un niveau (REQ-03) : tronçons de murs et pièces
/// (surface, centre, longueur), ouvertures (début le long du mur, largeur).
pub fn dxf_expected(b: &mut Bench, level: &str) -> Vec<Measure> {
    let mut out = Vec::new();
    for p in dxf_pieces(b, level) {
        out.extend(shape_measures(p.kind, &p.id, &p.ring, p.axis));
    }
    let lid: plancraft_model::ProjectId = level.parse().unwrap();
    let l = b.project().levels.iter().find(|l| l.id == lid).unwrap();
    for w in &l.walls {
        for o in &w.openings {
            out.push(Measure::new("opening", o.id, "start", o.offset, Unit::Mm));
            out.push(Measure::new("opening", o.id, "width", o.width, Unit::Mm));
        }
    }
    out
}

/// Mesures relues dans le DXF : chaque morceau attendu est rapproché de la hachure de son
/// calque dont le centre est le plus proche (à moins de 500 mm) ; une hachure restée seule est
/// rapportée comme élément en trop. Chaque ouverture est mesurée sur les traits du calque des
/// ouvertures relus par le lecteur DXF de PlanCraft, dans l'épaisseur de son mur.
pub fn dxf_got(
    b: &mut Bench,
    level: &str,
    text: &str,
    content: &plancraft_io::dxf::Content,
) -> Vec<Measure> {
    let mut hatches: Vec<(String, Vec<[f64; 2]>, bool)> = dxf_hatches(text)
        .into_iter()
        .filter(|(l, _)| l == "Murs" || l == "Pièces")
        .map(|(l, r)| (l, r, false))
        .collect();
    let mut out = Vec::new();
    for p in dxf_pieces(b, level) {
        let c = centroid(&p.ring);
        let best = hatches
            .iter_mut()
            .filter(|(l, _, used)| l == p.layer && !used)
            .map(|h| {
                let d = centroid(&h.1);
                ((d[0] - c[0]).hypot(d[1] - c[1]), h)
            })
            .filter(|(d, _)| *d < 500.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, h)) = best {
            h.2 = true;
            out.extend(shape_measures(p.kind, &p.id, &h.1, p.axis));
        }
    }
    for (i, (layer, ring, used)) in hatches.iter().enumerate() {
        if !used {
            let kind = if layer == "Murs" { "wall" } else { "room" };
            out.extend(shape_measures(
                kind,
                &format!("hachure DXF {}", i + 1),
                ring,
                None,
            ));
        }
    }
    let lid: plancraft_model::ProjectId = level.parse().unwrap();
    let l = b
        .project()
        .levels
        .iter()
        .find(|l| l.id == lid)
        .unwrap()
        .clone();
    let layer = content.layers.iter().position(|l| l.name == "Ouvertures");
    for w in &l.walls {
        let (o, u) = axis(w.start, w.end);
        for op in &w.openings {
            let mut lo = f64::MAX;
            let mut hi = f64::MIN;
            for path in content.paths.iter().filter(|q| Some(q.layer) == layer) {
                for pt in &path.points {
                    let (a, n) = along(o, u, *pt);
                    if n.abs() <= w.thickness / 2.0 + 0.5
                        && a >= op.offset - 150.0
                        && a <= op.offset + op.width + 150.0
                    {
                        lo = lo.min(a);
                        hi = hi.max(a);
                    }
                }
            }
            if lo <= hi {
                out.push(Measure::new("opening", op.id, "start", lo, Unit::Mm));
                out.push(Measure::new("opening", op.id, "width", hi - lo, Unit::Mm));
            }
        }
    }
    out
}

// --- Maillages ---------------------------------------------------------------------------------

/// Mesures d'un maillage, par nom de nœud portant des triangles (les lecteurs mettent l'arbre à
/// plat : les nœuds de même nom, d'un niveau à l'autre, sont cumulés) : triangles et boîte
/// englobante (mm).
pub fn mesh_measures(m: &plancraft_io::mesh::Model3) -> Vec<Measure> {
    use plancraft_io::mesh::Node;
    let mut acc: BTreeMap<String, (usize, [f64; 6])> = BTreeMap::new();
    fn walk(n: &Node, acc: &mut BTreeMap<String, (usize, [f64; 6])>) {
        // L'OBJ nomme ses groupes « niveau/catégorie » : on garde la catégorie.
        let name = n.name.rsplit('/').next().unwrap_or_default().to_owned();
        for p in &n.primitives {
            let e = acc.entry(name.clone()).or_insert((
                0,
                [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN],
            ));
            e.0 += p.indices.len() / 3;
            for q in &p.positions {
                for (k, c) in q.iter().enumerate() {
                    let v = f64::from(*c) * 1000.0;
                    e.1[k] = e.1[k].min(v);
                    e.1[k + 3] = e.1[k + 3].max(v);
                }
            }
        }
        for c in &n.children {
            walk(c, acc);
        }
    }
    for n in &m.nodes {
        walk(n, &mut acc);
    }
    let mut out = Vec::new();
    for (name, (tri, b)) in acc {
        out.push(Measure::new(
            "mesh",
            &name,
            "triangles",
            tri as f64,
            Unit::Count,
        ));
        for (k, f) in ["xmin", "ymin", "zmin", "xmax", "ymax", "zmax"]
            .iter()
            .enumerate()
        {
            out.push(Measure::new("mesh", &name, f, b[k], Unit::Mm));
        }
    }
    out
}
