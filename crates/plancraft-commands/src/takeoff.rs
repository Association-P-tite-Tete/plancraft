//! Moteur de métrés (S17.1) : `takeoff.compute` et `takeoff.rules`.
//!
//! Le modèle est seulement lu (INV-2). Un extracteur par sorte d'objet produit des lignes de
//! métré (catégorie d'ouvrage, quantité, unité, objets d'origine) : couches de murs et de
//! cloisons, doublages, ouvertures, sols, plafonds et plinthes des pièces, planchers, escaliers,
//! appareils électriques, surfaces de finition (S06.7), formes de métré dessinées (S17.2). Les
//! règles de calcul (unité, seuil de déduction des vides, lot de travaux) viennent de
//! `data/takeoff/rules.fr.json`, que la copie du stockage de l'application (`takeoff/rules.json`)
//! puis l'entrée `rules` complètent catégorie par catégorie (REQ-08).
//!
//! Les lignes de chaque objet sont gardées en cache avec l'empreinte de ce dont elles dépendent :
//! un nouvel appel ne recalcule que les objets touchés (REQ-10).

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};

use plancraft_geom::roof::RoofGeometry;
use plancraft_model::{
    Level, Project, ProjectId, Room, TakeoffShape, Wall, WallCategory, WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::material::{self, Holder};
use crate::phase::WorkKind;
use crate::project::Workspace;
use crate::takeoff_name::{Item, Namer};
use crate::{CommandError, CommandInfo, Query, Registry};

/// Clé du stockage de l'application où l'utilisateur peut poser ses règles de métré.
pub const USER_RULES_KEY: &str = "takeoff/rules.json";

/// Règle de métré d'une catégorie d'ouvrage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub category: String,
    /// `m2`, `ml`, `m3` ou `u`.
    pub unit: String,
    /// Lot de travaux (`structure`, `drywall`, `joinery`, `flooring`, `electrical`,
    /// `finishes`…).
    pub trade: String,
    /// Un vide n'est déduit que si sa surface dépasse ce seuil, en m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduct_openings_over_m2: Option<f64>,
    /// Plinthes : largeur des portes retirée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduct_door_widths: Option<bool>,
    /// Zinguerie (S15.3) : une descente d'eaux pluviales par tranche commencée de cette longueur
    /// d'égout, en m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downpipe_every_m: Option<f64>,
    /// Couverture (S15.3) : éléments (tuiles, ardoises) par m² du produit choisi ; absent : pas
    /// de conversion en nombre d'éléments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units_per_m2: Option<f64>,
}

/// Modification d'une règle : seuls les champs donnés changent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleOverride {
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduct_openings_over_m2: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduct_door_widths: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downpipe_every_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units_per_m2: Option<f64>,
}

#[derive(Deserialize)]
struct RulesFile<T> {
    rules: Vec<T>,
}

/// Unités admises.
pub const UNITS: [&str; 4] = ["m2", "ml", "m3", "u"];

/// Règles fournies (`data/takeoff/rules.fr.json`).
pub fn builtin_rules() -> Vec<Rule> {
    let f: RulesFile<Rule> =
        serde_json::from_str(include_str!("../../../data/takeoff/rules.fr.json"))
            .expect("data/takeoff/rules.fr.json valide");
    f.rules
}

fn apply_overrides(rules: &mut Vec<Rule>, overrides: &[RuleOverride]) {
    for o in overrides {
        let r = match rules.iter_mut().find(|r| r.category == o.category) {
            Some(r) => r,
            None => {
                rules.push(Rule {
                    category: o.category.clone(),
                    unit: "u".into(),
                    trade: "other".into(),
                    deduct_openings_over_m2: None,
                    deduct_door_widths: None,
                    downpipe_every_m: None,
                    units_per_m2: None,
                });
                rules.last_mut().expect("règle ajoutée")
            }
        };
        if let Some(v) = &o.unit {
            r.unit = v.clone();
        }
        if let Some(v) = &o.trade {
            r.trade = v.clone();
        }
        if o.deduct_openings_over_m2.is_some() {
            r.deduct_openings_over_m2 = o.deduct_openings_over_m2;
        }
        if o.deduct_door_widths.is_some() {
            r.deduct_door_widths = o.deduct_door_widths;
        }
        if o.downpipe_every_m.is_some() {
            r.downpipe_every_m = o.downpipe_every_m;
        }
        if o.units_per_m2.is_some() {
            r.units_per_m2 = o.units_per_m2;
        }
    }
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn check_overrides(command: &str, overrides: &[RuleOverride]) -> Result<(), CommandError> {
    for (i, o) in overrides.iter().enumerate() {
        if let Some(u) = &o.unit {
            if !UNITS.contains(&u.as_str()) {
                return Err(invalid(
                    command,
                    &format!("/rules/{i}/unit"),
                    "m2, ml, m3 ou u",
                ));
            }
        }
        if o.deduct_openings_over_m2
            .is_some_and(|v| v < 0.0 || !v.is_finite())
        {
            return Err(invalid(
                command,
                &format!("/rules/{i}/deduct_openings_over_m2"),
                "seuil positif attendu",
            ));
        }
        for (v, name) in [
            (o.downpipe_every_m, "downpipe_every_m"),
            (o.units_per_m2, "units_per_m2"),
        ] {
            if v.is_some_and(|v| v <= 0.0 || !v.is_finite()) {
                return Err(invalid(
                    command,
                    &format!("/rules/{i}/{name}"),
                    "seuil positif attendu",
                ));
            }
        }
    }
    Ok(())
}

/// Règles en vigueur : fournies, puis celles du stockage de l'application, puis `overrides`.
pub fn rules(ws: &Workspace, overrides: &[RuleOverride]) -> Vec<Rule> {
    let mut r = builtin_rules();
    if let Ok(bytes) = ws.env().data_read(USER_RULES_KEY) {
        if let Ok(f) = serde_json::from_slice::<RulesFile<RuleOverride>>(&bytes) {
            if check_overrides("takeoff.rules", &f.rules).is_ok() {
                apply_overrides(&mut r, &f.rules);
            }
        }
    }
    apply_overrides(&mut r, overrides);
    r
}

/// Ligne de métré.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Line {
    /// Identifiant stable : catégorie, objet et partie.
    pub line_id: String,
    pub category: String,
    pub trade: String,
    /// Clé de traduction du libellé de la catégorie.
    pub description_key: String,
    /// Nom lisible de l'ouvrage dans la langue demandée ; `kind` garde le code.
    pub name: String,
    /// Nom saisi de l'ouvrage (forme de métré, S17.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Sorte précise : type d'ouverture, d'appareil…
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Matériau de la couche ou de la finition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Quantité, arrondie au centième (m², ml), au millième (m³) ou entière (u).
    pub quantity: f64,
    pub unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    pub level_id: ProjectId,
    /// État de phase de l'objet (`kept`, `demolished`, `new`, ou `temporary` pour un objet
    /// provisoire, S16.3) s'il en a une.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// Objets qui produisent la ligne (REQ-09).
    pub object_ids: Vec<ProjectId>,
}

impl Line {
    /// Ce qui nomme la ligne.
    pub fn item(&self) -> Item<'_> {
        Item {
            category: &self.category,
            label: self.label.as_deref(),
            kind: self.kind.as_deref(),
            material_id: self.material_id.as_deref(),
            unit: &self.unit,
        }
    }
}

/// Cache des lignes par objet (REQ-10).
#[derive(Debug, Default)]
pub struct Cache {
    entries: HashMap<ProjectId, (u64, Vec<Line>)>,
    /// Objets recalculés au dernier appel.
    pub recomputed: usize,
}

/// Cache partagé d'un document : sans incidence sur l'égalité des documents (les lignes ne
/// dépendent que du modèle, retrouvé par empreinte).
#[derive(Debug, Clone, Default)]
pub struct CacheCell(pub std::sync::Arc<std::sync::Mutex<Cache>>);

impl PartialEq for CacheCell {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

fn hash_of<T: Serialize + ?Sized>(v: &T, h: &mut DefaultHasher) {
    serde_json::to_vec(v).unwrap_or_default().hash(h);
}

fn round(q: f64, unit: &str) -> f64 {
    match unit {
        "u" => q.round(),
        // Volumes au millième (S16.3 : 0,339 m³ de démolition partielle).
        "m3" => (q * 1000.0).round() / 1000.0,
        _ => (q * 100.0).round() / 100.0,
    }
}

/// Contexte commun à toutes les lignes.
struct Ctx<'a> {
    p: &'a Project,
    rules: &'a [Rule],
}

impl Ctx<'_> {
    fn rule(&self, category: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.category == category)
    }

    fn phase(&self, id: ProjectId) -> Option<String> {
        let state = crate::phase::state_of(self.p, id)?;
        // Provisoires (étaiement, protection) comptés à part (S16.3/REQ-07).
        if self.p.phase_of(id).temporary {
            return Some(LinePhase::Temporary.as_str().to_owned());
        }
        snake(&state)
    }

    fn lot(&self, level: &Level, room: Option<ProjectId>) -> Option<ProjectId> {
        let id = room?;
        level.rooms.iter().find(|r| r.id == id)?.lot_id
    }

    #[allow(clippy::too_many_arguments)]
    fn line(
        &self,
        level: &Level,
        category: &str,
        part: &str,
        kind: Option<String>,
        material_id: Option<String>,
        quantity: f64,
        room_id: Option<ProjectId>,
        object: ProjectId,
    ) -> Option<Line> {
        let rule = self.rule(category)?;
        let quantity = match rule.unit.as_str() {
            // Une règle passée en unités compte les objets.
            "u" if !matches!(category, "electrical" | "plumbing_fitting") => 1.0,
            _ => quantity,
        };
        Some(Line {
            line_id: format!("{category}:{object}{part}"),
            category: category.to_owned(),
            trade: rule.trade.clone(),
            description_key: format!("takeoff-category-{}", category.replace('_', "-")),
            name: String::new(),
            label: None,
            kind,
            material_id,
            quantity: round(quantity, &rule.unit),
            unit: rule.unit.clone(),
            room_id,
            lot_id: self.lot(level, room_id),
            level_id: level.id,
            phase: self.phase(object),
            object_ids: vec![object],
        })
    }
}

fn snake<T: Serialize>(v: &T) -> Option<String> {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
}

/// Sortes de lignes de la toiture dont le nom vient des textes `takeoff-kind-…` : toute sorte
/// comptée y figure, et l'essai des noms la parcourt.
pub const ROOF_KINDS: [(&str, &[&str]); 3] = [
    (
        "roofing",
        &["pan", "element", "ridge", "hip", "valley", "rake", "eave"],
    ),
    ("roof_terrace", &["floor", "cheek"]),
    (
        "flashing",
        &["gutter", "downpipe", "wall_flashing", "box_gutter"],
    ),
];

/// Ligne d'une toiture dans l'unité donnée (une catégorie de toiture mêle surfaces, longueurs,
/// volumes et nombres) ; `None` sans règle pour la catégorie.
#[allow(clippy::too_many_arguments)]
fn roof_line(
    c: &Ctx<'_>,
    level: &Level,
    category: &str,
    part: &str,
    kind: String,
    quantity: f64,
    unit: &str,
    object: ProjectId,
) -> Option<Line> {
    debug_assert!(
        ROOF_KINDS
            .iter()
            .all(|(c, kinds)| *c != category || kinds.contains(&kind.as_str())),
        "ROOF_KINDS: {category}/{kind}"
    );
    let rule = c.rule(category)?;
    Some(Line {
        line_id: format!("{category}:{object}:{part}"),
        category: category.to_owned(),
        trade: rule.trade.clone(),
        description_key: format!("takeoff-category-{category}"),
        name: String::new(),
        label: None,
        kind: Some(kind),
        material_id: None,
        quantity: round(quantity, unit),
        unit: unit.to_owned(),
        room_id: None,
        lot_id: None,
        level_id: level.id,
        phase: c.phase(object),
        object_ids: vec![object],
    })
}

fn ring_area(r: &[[f64; 2]]) -> f64 {
    plancraft_geom::signed_area(r).abs()
}

/// Aire d'une face plane dans l'espace, en mm².
fn face_area(f: &[[f64; 3]]) -> f64 {
    let mut n = [0.0; 3];
    for k in 0..f.len() {
        let (a, b) = (f[k], f[(k + 1) % f.len()]);
        n[0] += a[1] * b[2] - a[2] * b[1];
        n[1] += a[2] * b[0] - a[0] * b[2];
        n[2] += a[0] * b[1] - a[1] * b[0];
    }
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
}

fn fmt_mm(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

/// Longueur en dessous de laquelle, en mm, un tronçon de gouttière coupé par une lucarne n'a pas
/// sa propre descente : il se raccorde au tronçon voisin.
const MIN_DRAINED_RUN: f64 = 3000.0;

/// Gouttière d'un toit d'annexe sous laquelle elle n'a pas de descente à elle, en mm.
const MIN_ANNEX_RUN: f64 = 500.0;

/// Longueurs de gouttière qui partagent leurs descentes, le long d'un même égout.
fn drained_runs(runs: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for &run in runs {
        match out.last_mut() {
            Some(last) if *last < MIN_DRAINED_RUN || run < MIN_DRAINED_RUN => *last += run,
            _ => out.push(run),
        }
    }
    out
}

/// Lignes d'une toiture (S15.3) : surface rampante de chaque pan, ouvertures déduites, et
/// nombre d'éléments de couverture (`roofing`) ; longueurs de faîtage, arêtiers, noues, rives et
/// égouts (`roofing`, ml) ; gouttières et descentes (`flashing`) ; bois de charpente en ml par
/// section et en m³ (`framing`).
fn roof_lines(c: &Ctx<'_>, level: &Level, r: &plancraft_model::Roof) -> Vec<Line> {
    let Ok(g) = plancraft_geom::roof::compute(c.p, level, r) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let id = r.id;
    // Couverture : surface rampante nette de chaque pan.
    let threshold = c.rule("roofing").and_then(|x| x.deduct_openings_over_m2);
    let deducted = |a: f64| threshold.is_none_or(|t| a > t);
    let mut net_total = 0.0;
    let mut pierced = Vec::new();
    for pan in &g.pans {
        let cos = pan.slope_deg.to_radians().cos();
        let pieces = pan.pieces.iter().map(|x| ring_area(x)).sum::<f64>();
        // Bande qui continue sous le débord d'un corps plus haut, jusqu'à son mur (#748).
        let tucked = g.tucked.iter().filter(|f| f.edge == pan.edge);
        let tucked = tucked.map(|f| ring_area(&f.plan())).sum::<f64>();
        let gross = (pieces + tucked) / cos / 1e6;
        let mut net = gross;
        for d in g.dormers.iter().filter(|d| d.plane == pan.edge) {
            let a = d.openings().map(|x| pan.covered_area(x)).sum::<f64>() / cos / 1e6;
            if deducted(a) {
                net -= a;
                pierced.push(d.id);
            }
        }
        for w in g.windows.iter().filter(|w| w.plane == pan.edge) {
            let a = pan.covered_area(&w.footprint) / cos / 1e6;
            if deducted(a) {
                net -= a;
            }
        }
        net_total += net;
        out.extend(roof_line(
            c,
            level,
            "roofing",
            &format!("pan{}", pan.edge),
            "pan".into(),
            net,
            "m2",
            id,
        ));
    }
    // Toit des lucarnes (S15.7/REQ-06, S15.11/REQ-06, S15.12/REQ-06) : surface développée
    // de ses pans, sauf si le percement, sous le seuil, reste compté dans le pan.
    let roofed = || {
        r.dormers
            .iter()
            .filter(|d| d.recess.is_none())
            .filter_map(|d| g.dormers.iter().find(|x| x.id == d.id))
    };
    for d in roofed().filter(|d| pierced.contains(&d.id)) {
        let area: f64 = d
            .faces
            .iter()
            .filter(|(k, _)| *k == plancraft_geom::roof::DormerPart::Roof)
            .map(|(_, f)| face_area(f))
            .sum::<f64>()
            / 1e6;
        net_total += area;
        out.extend(roof_line(
            c,
            level,
            "roofing",
            &format!("dormer{}", d.id),
            "pan".into(),
            area,
            "m2",
            id,
        ));
    }
    // Éléments de couverture : surface nette × éléments par m², arrondi à l'unité supérieure.
    if let Some(per) = c.rule("roofing").and_then(|x| x.units_per_m2) {
        let n = (net_total * per - 1e-9).ceil();
        out.extend(roof_line(
            c,
            level,
            "roofing",
            "elements",
            "element".into(),
            n,
            "u",
            id,
        ));
    }
    // Linéaires, sur la pente.
    let len3 = |a: &[f64; 3], b: &[f64; 3]| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    use plancraft_geom::roof_skeleton::ArcKind;
    // Lignes du toit des lucarnes, bords compris (#728).
    let own: Vec<(ArcKind, f64)> = roofed()
        .flat_map(|d| d.lines.iter().cloned().chain(g.dormer_borders(d)))
        .map(|(k, [a, b])| (k, len3(&a, &b)))
        .collect();
    for (kind, name) in [
        (ArcKind::Ridge, "ridge"),
        (ArcKind::Hip, "hip"),
        (ArcKind::Valley, "valley"),
        (ArcKind::Rake, "rake"),
        (ArcKind::Eave, "eave"),
    ] {
        // Un égout s'arrête aux lucarnes qui l'interrompent.
        let main = if kind == ArcKind::Eave {
            g.eave_runs().iter().flatten().sum::<f64>()
        } else {
            let lines = g.lines.iter().filter(|a| a.kind == kind);
            lines.map(|a| len3(&a.a, &a.b)).sum()
        };
        let dormers = own.iter().filter(|(k, _)| *k == kind);
        let l = (main + dormers.map(|(_, l)| l).sum::<f64>()) / 1000.0;
        if l > 0.0 {
            out.extend(roof_line(
                c,
                level,
                "roofing",
                name,
                name.into(),
                l,
                "ml",
                id,
            ));
        }
    }
    // Parois de lucarne dont l'épaisseur est réglée (#761) : volume dessiné, baies et murs déduits,
    // et surface moyenne qui lui correspond.
    use plancraft_geom::roof::DormerPanel;
    for d in &g.dormers {
        for (panel, kind) in [
            (DormerPanel::Cheek, "cheek"),
            (DormerPanel::Front, "front"),
            (DormerPanel::Roof, "roof"),
        ] {
            let solids = || d.solids.iter().filter(|s| s.panel == panel);
            let Some(thickness) = solids().map(|s| s.thickness).next() else {
                continue;
            };
            let mm3: f64 = solids().map(|s| s.volume()).sum();
            for (quantity, unit) in [(mm3 / thickness / 1e6, "m2"), (mm3 / 1e9, "m3")] {
                let part = format!("{kind}-{unit}");
                let kind = kind.to_owned();
                let line = roof_line(c, level, "dormer_panel", &part, kind, quantity, unit, d.id);
                out.extend(line.map(|l| Line {
                    label: Some(format!("{} mm", fmt_mm(thickness))),
                    ..l
                }));
            }
        }
    }
    // Terrasses creusées dans le toit (S15.13/REQ-07) : sol, deux joues et garde-corps.
    for d in g.dormers.iter() {
        let Some(x) = r.dormers.iter().find(|x| x.id == d.id) else {
            continue;
        };
        let Some(terrace) = &x.recess else {
            continue;
        };
        let floor = d
            .faces
            .iter()
            .find(|(k, _)| *k == plancraft_geom::roof::DormerPart::Floor);
        let pan = g.pans.iter().find(|pan| pan.edge == d.plane);
        let (Some((_, floor)), Some(pan)) = (floor, pan) else {
            continue;
        };
        // Les joues montent du sol à la sous-face du pan, sur toute la profondeur.
        let rises = floor.iter().map(|q| pan.top([q[0], q[1]]) - pan.vt - q[2]);
        let cheeks = rises.sum::<f64>() / 2.0 * terrace.depth;
        for (kind, mm2) in [("floor", face_area(floor)), ("cheek", cheeks)] {
            out.extend(roof_line(
                c,
                level,
                "roof_terrace",
                kind,
                kind.to_owned(),
                mm2 / 1e6,
                "m2",
                d.id,
            ));
        }
        if terrace.guard_height.is_some() {
            let ml = x.width / 1000.0;
            let kind = "terrace".to_owned();
            out.extend(roof_line(c, level, "railing", "", kind, ml, "ml", d.id));
        }
    }
    // Fenêtres de toit (S15.8/REQ-08), par type et par dimensions ; chaque fenêtre d'un groupe
    // compte (S15.9/REQ-06).
    for w in &r.windows {
        let count = g.windows.iter().filter(|x| x.id == w.id).count();
        if count == 0 {
            continue;
        }
        let line = roof_line(
            c,
            level,
            "roof_window",
            "",
            snake(&w.operation).unwrap_or_default(),
            count as f64,
            "u",
            w.id,
        );
        out.extend(line.map(|l| Line {
            label: Some(format!("{} × {}", fmt_mm(w.width), fmt_mm(w.height))),
            ..l
        }));
    }
    // Zinguerie : gouttières le long des égouts, interrompues par les lucarnes à cheval ;
    // descentes par tranche de gouttière, un petit tronçon s'écoulant par son voisin.
    let eaves: Vec<f64> = g
        .eave_runs()
        .iter()
        .flat_map(|runs| drained_runs(runs))
        .map(|l| l / 1000.0)
        .collect();
    // Toit d'annexe (S15.15) : solin le long de la maison ou du toit voisin plus haut, et chéneau là où
    // l'eau du pan y arrive.
    let joints = |kinds: &[ArcKind]| -> Vec<f64> {
        let lines = g.lines.iter().filter(|l| kinds.contains(&l.kind));
        lines.map(|l| len3(&l.a, &l.b) / 1000.0).collect()
    };
    let valleys = joints(&[ArcKind::AbutmentEave, ArcKind::PartyEave]);
    for (kind, ml) in [
        ("gutter", eaves.iter().sum::<f64>()),
        (
            "wall_flashing",
            joints(&[ArcKind::Abutment, ArcKind::AbutmentEave])
                .iter()
                .sum(),
        ),
        ("box_gutter", valleys.iter().sum()),
    ] {
        if ml > 0.0 {
            out.extend(roof_line(
                c,
                level,
                "flashing",
                kind,
                kind.into(),
                ml,
                "ml",
                id,
            ));
        }
    }
    let mut drained: Vec<f64> = eaves.into_iter().chain(valleys).collect();
    // Toit d'annexe : un bout de gouttière à l'angle d'un mur commun s'écoule par la gouttière voisine.
    if !r.rooms.is_empty() && drained.iter().any(|l| *l * 1000.0 >= MIN_ANNEX_RUN) {
        drained.retain(|l| *l * 1000.0 >= MIN_ANNEX_RUN);
    }
    if !drained.is_empty() {
        let every = c
            .rule("flashing")
            .and_then(|x| x.downpipe_every_m)
            .unwrap_or(12.0);
        let n: f64 = drained
            .iter()
            .map(|l| (l / every - 1e-9).ceil().max(1.0))
            .sum();
        out.extend(roof_line(
            c,
            level,
            "flashing",
            "downpipe",
            "downpipe".into(),
            n,
            "u",
            id,
        ));
    }
    // Bois de charpente : ml par type et section, et m³.
    if let Some(f) = &r.framing {
        let fg = plancraft_geom::framing::compute(&g, f);
        let mut groups: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
        for m in &fg.members {
            let kind = snake(&m.kind).unwrap_or_default();
            let sec = format!("{}x{}", fmt_mm(m.section.width), fmt_mm(m.section.height));
            let e = groups.entry((kind, sec)).or_default();
            e.0 += m.length() / 1000.0;
            e.1 += m.volume() / 1e9;
        }
        for ((kind, sec), (ml, m3)) in groups {
            let k = format!("{kind}:{sec}");
            out.extend(roof_line(
                c,
                level,
                "framing",
                &format!("{k}:ml"),
                k.clone(),
                ml,
                "ml",
                f.id,
            ));
            out.extend(roof_line(
                c,
                level,
                "framing",
                &format!("{k}:m3"),
                k,
                m3,
                "m3",
                f.id,
            ));
        }
    }
    out
}

/// Surface d'une ouverture dans la hauteur `height` du mur à son droit, en m².
pub(crate) fn opening_area(o: &plancraft_model::Opening, height: f64) -> f64 {
    if o.arch.is_some() {
        // Haut cintré (S03.6) : rectangle sous les naissances plus le segment de l'arc.
        return o.face_area() / 1e6;
    }
    let h = (o.head_height().min(height) - o.sill.max(0.0)).max(0.0);
    o.width * h / 1e6
}

/// Surface des vides à déduire sur `[t1, t2]` le long du mur (vides au-delà du seuil), `height`
/// donnant la hauteur du mur au droit d'une baie.
fn deducted(
    w: &Wall,
    span: [f64; 2],
    threshold: Option<f64>,
    height: &dyn Fn(&plancraft_model::Opening) -> f64,
) -> f64 {
    let Some(min) = threshold else {
        return 0.0;
    };
    w.openings
        .iter()
        .filter(|o| opening_area(o, height(o)) > min + 1e-9)
        .map(|o| {
            let [s, e] = o.span();
            let overlap = (e.min(span[1]) - s.max(span[0])).max(0.0);
            opening_area(o, height(o)) * overlap / o.width.max(f64::MIN_POSITIVE)
        })
        .sum()
}

/// Lignes d'un mur : couches (REQ-03), doublages, ouvertures (REQ-05).
fn wall_lines(c: &Ctx<'_>, level: &Level, w: &Wall, roofs: &[RoofGeometry]) -> Vec<Line> {
    let p = c.p;
    let mut out = Vec::new();
    let len = w.length();
    let category = match w.category {
        WallCategory::Partition => "partition",
        _ => "wall_layer",
    };
    let threshold = c.rule(category).and_then(|r| r.deduct_openings_over_m2);
    // Contour découpé ou élevé par la toiture pour un mur attaché (S03.10/REQ-05).
    // S'y ajoute ce que la toiture prolonge : pignon, et suite du mur au-dessus d'un pan plus bas.
    let more = crate::wall_roof::prolonged(p, level, w, roofs);
    let gross = (crate::wall_roof::face_area(p, level, w) + more.area) / 1e6;
    // Une baie qui monte dans une lucarne pendante perce aussi le mur prolongé (S15.6/REQ-05).
    let rises = crate::wall_roof::rises(p, level, w.id);
    let raised = |o: &plancraft_model::Opening| {
        crate::wall_roof::height_over(level.elevation, w, &rises, o.span())
    };
    let face = (gross - deducted(w, [0.0, len], threshold, &raised)).max(0.0);
    for (i, b) in w.bands(&p.wall_types).iter().enumerate() {
        out.extend(c.line(
            level,
            category,
            &format!(":{i}"),
            None,
            b.material_id.clone(),
            face,
            None,
            w.id,
        ));
    }
    // Doublages : chaque couche (hors lame d'air) en m² sur sa portée, dans la pièce bordée.
    let lthreshold = c.rule("lining").and_then(|r| r.deduct_openings_over_m2);
    for l in &w.linings {
        let span = [l.from.unwrap_or(0.0).max(0.0), l.to.unwrap_or(len).min(len)];
        let area = ((span[1] - span[0]).max(0.0) * w.height / 1e6
            - deducted(w, span, lthreshold, &|_| w.height))
        .max(0.0);
        let room = material::room_facing(p, level, w, l.side);
        for (k, (m, _)) in l.layers().iter().enumerate() {
            if *m == "air" {
                continue;
            }
            out.extend(c.line(
                level,
                "lining",
                &format!(":{k}"),
                None,
                Some((*m).to_owned()),
                area,
                room,
                l.id,
            ));
        }
    }
    for o in &w.openings {
        let category = if o.kind.is_window() {
            "window"
        } else if o.kind.is_free() {
            "free_opening"
        } else {
            "door"
        };
        let room = material::room_facing(p, level, w, o.opens_to).or_else(|| {
            let other = match o.opens_to {
                WallSide::Left => WallSide::Right,
                WallSide::Right => WallSide::Left,
            };
            material::room_facing(p, level, w, other)
        });
        out.extend(c.line(level, category, "", snake(&o.kind), None, 1.0, room, o.id));
        // Linteau (S03.6/REQ-05) : compté à l'unité.
        if o.lintel.is_some() {
            out.extend(c.line(level, "lintel", "", None, None, 1.0, None, o.id));
        }
    }
    // Niches (S03.6/REQ-05) : comptées à l'unité, dans la pièce de leur face.
    for n in &w.niches {
        let room = material::room_facing(p, level, w, n.side);
        out.extend(c.line(level, "niche", "", None, None, 1.0, room, n.id));
    }
    // Ouvrages induits par les ouvertures d'un mur conservé (S16.3/REQ-02, REQ-03) : volume de
    // mur démoli pour une baie neuve, rebouchage neuf pour une baie existante démolie.
    for work in crate::phase::wall_works(p, w) {
        let (category, phase) = match work.kind {
            WorkKind::PartialDemolition => ("partial_demolition", LinePhase::Demolished),
            WorkKind::Infill => ("infill", LinePhase::New),
        };
        if let Some(mut l) = c.line(
            level,
            category,
            "",
            None,
            None,
            work.volume_mm3 / 1e9,
            None,
            work.opening_id,
        ) {
            l.phase = Some(phase.as_str().to_owned());
            l.object_ids = vec![work.opening_id, work.wall_id];
            out.push(l);
        }
    }
    out
}

/// Périmètre d'une région (tous ses anneaux), en mm.
fn perimeter(r: &plancraft_geom::rooms::Region) -> f64 {
    r.iter()
        .map(|ring| {
            (0..ring.len())
                .map(|i| {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    (b[0] - a[0]).hypot(b[1] - a[1])
                })
                .sum::<f64>()
        })
        .sum()
}

/// Lignes d'une pièce : sol, plafond (REQ-04, matériau de finition s'il y en a un), plinthes.
fn room_lines(c: &Ctx<'_>, level: &Level, room: &Room) -> Vec<Line> {
    let p = c.p;
    let mut out = Vec::new();
    let area = plancraft_geom::slabs::area(&room.polygon) / 1e6;
    let h = Holder::Room(level, room.id);
    out.extend(c.line(
        level,
        "floor_covering",
        "",
        None,
        material::finish(p, h, "floor"),
        area,
        Some(room.id),
        room.id,
    ));
    out.extend(c.line(
        level,
        "ceiling",
        "",
        None,
        material::finish(p, h, "ceiling"),
        area,
        Some(room.id),
        room.id,
    ));
    // Plinthes : périmètre moins les portes qui donnent dans la pièce.
    let mut length = perimeter(&room.polygon);
    let mut doors = Vec::new();
    if c.rule("skirting").and_then(|r| r.deduct_door_widths) == Some(true) {
        for w in &level.walls {
            for o in w.openings.iter().filter(|o| !o.kind.is_window()) {
                let touches = [WallSide::Left, WallSide::Right]
                    .into_iter()
                    .any(|s| material::room_facing(p, level, w, s) == Some(room.id));
                if touches {
                    length -= o.width;
                    doors.push(o.id);
                }
            }
        }
    }
    if let Some(mut l) = c.line(
        level,
        "skirting",
        "",
        None,
        None,
        length.max(0.0) / 1000.0,
        Some(room.id),
        room.id,
    ) {
        l.object_ids.extend(doors);
        out.push(l);
    }
    out
}

/// Pièce du niveau qui contient le point.
fn room_at(level: &Level, at: [f64; 2]) -> Option<ProjectId> {
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, at))
        .map(|r| r.id)
}

/// Lignes des surfaces de finition (REQ-06) : une par face finie, dans sa pièce.
fn finish_lines(c: &Ctx<'_>, roofs: &HashMap<ProjectId, Vec<RoofGeometry>>) -> Vec<Line> {
    let p = c.p;
    let mut out = Vec::new();
    for f in material::faces(p) {
        let Some(m) = material::finish(p, f.holder, f.face) else {
            continue;
        };
        let (level, room) = match f.holder {
            Holder::Wall(l, w) => (
                l,
                material::side(f.face).and_then(|s| material::room_facing(p, l, w, s)),
            ),
            Holder::Room(l, id) => (l, Some(id)),
            Holder::Slab(l, _) => (l, None),
            Holder::Other(..) => continue,
        };
        out.extend(c.line(
            level,
            "finish",
            &format!(":{}", f.face),
            None,
            Some(m),
            material::face_area(p, &f, roofs),
            room,
            f.holder.id(),
        ));
    }
    out
}

/// Lignes d'une forme de métré (S17.2/REQ-07) : sa quantité, et la surface verticale d'une
/// longueur qui a une hauteur (REQ-06). L'unité vient de la forme, pas de la règle.
fn shape_lines(c: &Ctx<'_>, level: &Level, sh: &TakeoffShape) -> Vec<Line> {
    let q = crate::takeoff_shape::quantity(sh);
    let room_id = crate::takeoff_shape::room_of(level, sh);
    let trade = sh
        .trade
        .clone()
        .or_else(|| c.rule(&sh.category).map(|r| r.trade.clone()))
        .unwrap_or_else(|| "other".into());
    let line = |part: &str, quantity: f64, unit: &str| Line {
        line_id: format!("{}:{}{part}", sh.category, sh.id),
        category: sh.category.clone(),
        trade: trade.clone(),
        description_key: format!("takeoff-category-{}", sh.category.replace('_', "-")),
        name: String::new(),
        label: Some(sh.name.clone()),
        kind: None,
        material_id: None,
        quantity: round(quantity, unit),
        unit: unit.to_owned(),
        room_id,
        lot_id: sh.lot_id.or_else(|| c.lot(level, room_id)),
        level_id: level.id,
        phase: sh.phase.map(|p| p.as_str().to_owned()),
        object_ids: vec![sh.id],
    };
    let mut out = vec![line("", q.quantity, q.unit)];
    if let Some(v) = q.vertical_area {
        out.push(line(":vertical", v, "m2"));
    }
    out
}

/// Empreinte de la géométrie des murs d'un niveau qui compte pour les pièces (tracés,
/// épaisseurs, types, doublages, ouvertures ; pas les hauteurs).
fn walls_plan_hash(level: &Level) -> u64 {
    let mut h = DefaultHasher::new();
    for w in &level.walls {
        hash_of(
            &(
                w.id,
                w.start,
                w.end,
                w.thickness,
                &w.alignment,
                w.walltype_id,
            ),
            &mut h,
        );
        hash_of(&w.reference, &mut h);
        hash_of(&w.linings, &mut h);
        hash_of(&w.openings, &mut h);
        hash_of(&w.niches, &mut h);
    }
    h.finish()
}

fn rooms_hash(level: &Level) -> u64 {
    let mut h = DefaultHasher::new();
    hash_of(&level.rooms, &mut h);
    h.finish()
}

/// Toitures dont dépendent des murs du niveau, avec les murs qui les portent : celles que suivent
/// des murs attachés (S03.10), où qu'elles soient, et celles qui ont une lucarne pendante (S15.6).
/// `None` si aucun mur n'en dépend.
fn wall_roofs_hash(p: &Project, level: &Level) -> Option<u64> {
    let mut h = DefaultHasher::new();
    let mut any = false;
    for l in &p.levels {
        let used = |r: &&plancraft_model::Roof| {
            level.roof_attachments.iter().any(|a| a.roof_id == r.id)
                || (l.id == level.id
                    && r.dormers
                        .iter()
                        .any(|d| d.placement == plancraft_model::DormerPlacement::Hanging))
        };
        let roofs: Vec<_> = l.roofs.iter().filter(used).collect();
        if !roofs.is_empty() {
            any = true;
            hash_of(&(l.elevation, roofs, &l.walls), &mut h);
        }
    }
    hash_of(&level.roof_attachments, &mut h);
    any.then(|| h.finish())
}

/// Empreinte de ce que les toitures du niveau prolongent du mur : seuls les murs dont le pignon
/// change sont recalculés.
fn prolonged_hash(w: &Wall, roofs: &[RoofGeometry], h: &mut DefaultHasher) {
    for g in roofs {
        for x in g.gables.iter().filter(|x| x.wall_id == w.id) {
            hash_of(&x.outline, h);
        }
        for x in g.flanks.iter().filter(|x| x.piece.wall_id == w.id) {
            hash_of(&(&x.piece.outline, x.foot, x.taken), h);
        }
    }
}

/// Empreinte d'un toit d'annexe calculé : ses bords changent avec les pièces, la maison et les toits
/// d'à côté (#533).
fn beside_hash(id: ProjectId, roofs: &[RoofGeometry], h: &mut DefaultHasher) {
    for g in roofs.iter().filter(|g| g.roof_id == id) {
        for l in &g.lines {
            hash_of(&(l.a, l.b, l.kind as u8), h);
        }
        for pan in &g.pans {
            hash_of(&(pan.edge, pan.plane, &pan.pieces), h);
        }
    }
}

/// Toutes les lignes du projet, par le cache.
pub fn compute(p: &Project, rules: &[Rule], cache: &mut Cache) -> Vec<Line> {
    let c = Ctx { p, rules };
    let roofs = material::roofs(p);
    // Ce dont dépendent toutes les lignes, hors géométrie.
    let mut g = DefaultHasher::new();
    hash_of(rules, &mut g);
    hash_of(&p.wall_types, &mut g);
    hash_of(&p.floor_types, &mut g);
    hash_of(&p.finishes, &mut g);
    hash_of(&p.phases, &mut g);
    let global = g.finish();
    let mut recomputed = 0;
    let mut seen: Vec<ProjectId> = Vec::new();
    let mut out = Vec::new();
    let mut cached =
        |id: ProjectId, key: u64, make: &dyn Fn() -> Vec<Line>, out: &mut Vec<Line>| {
            seen.push(id);
            match cache.entries.get(&id) {
                Some((k, lines)) if *k == key => out.extend(lines.iter().cloned()),
                _ => {
                    let lines = make();
                    recomputed += 1;
                    out.extend(lines.iter().cloned());
                    cache.entries.insert(id, (key, lines));
                }
            }
        };
    let key = |parts: &dyn Fn(&mut DefaultHasher)| {
        let mut h = DefaultHasher::new();
        global.hash(&mut h);
        parts(&mut h);
        h.finish()
    };
    for level in &p.levels {
        let rooms = rooms_hash(level);
        let plan = walls_plan_hash(level);
        let wall_roofs = wall_roofs_hash(p, level);
        let roofs = roofs.get(&level.id).map_or(&[][..], Vec::as_slice);
        let lvl = |h: &mut DefaultHasher| hash_of(&(level.id, level.elevation), h);
        for w in &level.walls {
            let k = key(&|h| {
                lvl(h);
                hash_of(w, h);
                rooms.hash(h);
                wall_roofs.hash(h);
                prolonged_hash(w, roofs, h);
                hash_of(&p.lots, h);
            });
            cached(w.id, k, &|| wall_lines(&c, level, w, roofs), &mut out);
        }
        for r in &level.rooms {
            let k = key(&|h| {
                lvl(h);
                hash_of(r, h);
                plan.hash(h);
                hash_of(&p.lots, h);
            });
            cached(r.id, k, &|| room_lines(&c, level, r), &mut out);
        }
        for s in &level.slabs {
            let k = key(&|h| {
                lvl(h);
                hash_of(s, h);
                hash_of(&level.slab_openings, h);
            });
            cached(
                s.id,
                k,
                &|| {
                    let region = crate::slab_opening::net_polygon(level, s);
                    let v = plancraft_geom::slabs::area(&region)
                        * s.thickness(level, &p.floor_types)
                        / 1e9;
                    c.line(level, "slab", "", None, None, v, None, s.id)
                        .into_iter()
                        .collect()
                },
                &mut out,
            );
        }
        for st in &level.stairs {
            let k = key(&|h| {
                lvl(h);
                hash_of(st, h);
            });
            cached(
                st.id,
                k,
                &|| {
                    c.line(level, "stair", "", snake(&st.shape), None, 1.0, None, st.id)
                        .into_iter()
                        .collect()
                },
                &mut out,
            );
        }
        for d in &level.electrical_devices {
            let k = key(&|h| {
                lvl(h);
                hash_of(d, h);
                rooms.hash(h);
                hash_of(&p.lots, h);
            });
            cached(
                d.id,
                k,
                &|| {
                    c.line(
                        level,
                        "electrical",
                        "",
                        snake(&d.kind),
                        None,
                        f64::from(d.quantity.max(1)),
                        room_at(level, d.point),
                        d.id,
                    )
                    .into_iter()
                    .collect()
                },
                &mut out,
            );
        }
        // Toitures (S15.3) : couverture, zinguerie, bois de charpente.
        for r in &level.roofs {
            let k = key(&|h| {
                lvl(h);
                hash_of(r, h);
                hash_of(&level.walls, h);
                if !r.rooms.is_empty() {
                    beside_hash(r.id, roofs, h);
                }
            });
            cached(r.id, k, &|| roof_lines(&c, level, r), &mut out);
        }
        // Faux plafonds en m², coffrages en ml et m² de faces vues (S04.6/REQ-06).
        for d in &level.drop_ceilings {
            let k = key(&|h| {
                lvl(h);
                hash_of(d, h);
                rooms.hash(h);
                hash_of(&p.lots, h);
            });
            cached(
                d.id,
                k,
                &|| {
                    let region = plancraft_geom::dropceiling::polygon_of(level, d);
                    let area = plancraft_geom::slabs::area(region) / 1e6;
                    let material = d
                        .type_id
                        .clone()
                        .or_else(|| Some(crate::dropceiling::DEFAULT_CEILING_MATERIAL.to_owned()));
                    let wool = (d.insulation > 0.0).then(|| "mineral_wool".to_owned());
                    let line = |key: &str, m: Option<String>| {
                        c.line(level, "drop_ceiling", key, None, m, area, d.room_id, d.id)
                    };
                    // Son isolant (#696) à part, comme la couche d'un doublage.
                    let mut insulation = wool.and_then(|m| line(":insulation", Some(m)));
                    if let Some(l) = &mut insulation {
                        l.label = Some(format!("{} mm", fmt_mm(d.insulation)));
                    }
                    line("", material).into_iter().chain(insulation).collect()
                },
                &mut out,
            );
        }
        for b in &level.boxings {
            let k = key(&|h| {
                lvl(h);
                hash_of(b, h);
                rooms.hash(h);
                hash_of(&p.lots, h);
            });
            cached(
                b.id,
                k,
                &|| {
                    let room = b.points.first().and_then(|q| room_at(level, *q));
                    let len = b.length();
                    let mut v: Vec<Line> = c
                        .line(
                            level,
                            "boxing",
                            "",
                            snake(&b.against),
                            None,
                            len / 1000.0,
                            room,
                            b.id,
                        )
                        .into_iter()
                        .collect();
                    v.extend(c.line(
                        level,
                        "boxing_face",
                        "",
                        snake(&b.against),
                        None,
                        len * b.face_width() / 1e6,
                        room,
                        b.id,
                    ));
                    v
                },
                &mut out,
            );
        }
        // Équipements de chauffage et de ventilation (S19.1/REQ-06) : un par type dans la
        // catégorie `hvac`, la zone d'un plancher chauffant en m².
        for e in &level.hvac {
            let k = key(&|h| {
                lvl(h);
                hash_of(e, h);
                hash_of(&level.walls, h);
                rooms.hash(h);
                hash_of(&p.lots, h);
            });
            cached(
                e.id,
                k,
                &|| {
                    let room = crate::hvac::room_of(level, &p.wall_types, e);
                    let (category, qty) = if e.zone.is_empty() {
                        ("hvac", 1.0)
                    } else {
                        ("underfloor_heating", crate::hvac::area(&e.zone) / 1e6)
                    };
                    c.line(level, category, "", snake(&e.kind), None, qty, room, e.id)
                        .into_iter()
                        .collect()
                },
                &mut out,
            );
        }
        for sh in &level.takeoff_shapes {
            let k = key(&|h| {
                lvl(h);
                hash_of(sh, h);
                rooms.hash(h);
                hash_of(&p.lots, h);
            });
            cached(sh.id, k, &|| shape_lines(&c, level, sh), &mut out);
        }
    }
    cache.entries.retain(|id, _| seen.contains(id));
    cache.recomputed = recomputed;
    // Finitions : rapides, recalculées à chaque appel.
    out.extend(finish_lines(&c, &roofs));
    // Plomberie (S09.3/REQ-05) : tubes par tronçon et par pièce (chute par défaut), raccords
    // par tronçon, appareils sanitaires ; recalculés à chaque appel.
    out.extend(plumbing_lines(&c));
    // Câbles et protections des tableaux électriques (S08.5/REQ-05), recalculés à chaque appel.
    for l in crate::elec_bom::circuit_lines(p) {
        let Some(level) = p.levels.iter().find(|x| x.id == l.level_id) else {
            continue;
        };
        out.extend(c.line(
            level,
            l.category,
            "",
            Some(l.kind),
            None,
            l.quantity,
            None,
            l.object,
        ));
    }
    out.extend(finish_zone_lines(&c));
    out.extend(floor_layout_lines(&c));
    out.extend(railing_lines(&c));
    out
}

fn plumbing_lines(c: &Ctx<'_>) -> Vec<Line> {
    use crate::plumb_bom::{analyse, fitting_kind, pipe_kind, DEFAULT_WASTE_PCT};
    let a = analyse(c.p);
    let level = |id: ProjectId| c.p.levels.iter().find(|l| l.id == id);
    let mut out = Vec::new();
    let mut runs: BTreeMap<(ProjectId, Option<ProjectId>), (ProjectId, String, f64)> =
        BTreeMap::new();
    for r in &a.runs {
        runs.entry((r.pipe_id, r.room_id))
            .or_insert((
                r.level_id,
                pipe_kind(r.network, r.material.as_deref(), r.dn),
                0.0,
            ))
            .2 += r.length_mm;
    }
    for ((pipe, room), (lvl, kind, mm)) in runs {
        let Some(l) = level(lvl) else { continue };
        let part = format!(":{}", room.map(|r| r.to_string()).unwrap_or_default());
        let m = mm * (1.0 + DEFAULT_WASTE_PCT / 100.0) / 1000.0;
        out.extend(c.line(l, "plumbing_pipe", &part, Some(kind), None, m, room, pipe));
    }
    let mut fittings: BTreeMap<(ProjectId, String, Option<ProjectId>), (ProjectId, f64)> =
        BTreeMap::new();
    for f in &a.fittings {
        fittings
            .entry((f.pipe_id, fitting_kind(f), f.room_id))
            .or_insert((f.level_id, 0.0))
            .1 += 1.0;
    }
    for ((pipe, kind, room), (lvl, n)) in fittings {
        let Some(l) = level(lvl) else { continue };
        let part = format!(
            ":{kind}:{}",
            room.map(|r| r.to_string()).unwrap_or_default()
        );
        out.extend(c.line(
            l,
            "plumbing_fitting",
            &part,
            Some(kind),
            None,
            n,
            room,
            pipe,
        ));
    }
    for f in &a.fixtures {
        let Some(l) = level(f.level_id) else { continue };
        out.extend(c.line(
            l,
            "plumbing_fixture",
            "",
            snake(&f.kind),
            None,
            1.0,
            f.room_id,
            f.fixture_id,
        ));
    }
    out
}

/// Lignes des zones de revêtement mural (S03.9/REQ-05) : surface nette, ouvertures plus grandes
/// que le seuil de la règle déduites, rangée dans la pièce que regarde le premier morceau.
fn finish_zone_lines(c: &Ctx<'_>) -> Vec<Line> {
    let p = c.p;
    let Some(rule) = c.rule(crate::finish_zone::CATEGORY) else {
        return Vec::new();
    };
    let t = rule.deduct_openings_over_m2;
    let mut out = Vec::new();
    for level in &p.levels {
        for z in &level.wall_finish_zones {
            let (_, net) = crate::finish_zone::area(level, z, t);
            let room = z.segments.iter().find_map(|s| {
                level
                    .walls
                    .iter()
                    .find(|w| w.id == s.wall_id)
                    .and_then(|w| material::room_facing(p, level, w, s.side))
            });
            out.extend(c.line(
                level,
                crate::finish_zone::CATEGORY,
                "",
                None,
                Some(z.material_id.clone()),
                net / 1e6,
                room,
                z.id,
            ));
        }
    }
    out
}

/// Lignes des garde-corps (S03.8/REQ-08) : longueur développée en ml et poteaux en unités.
fn railing_lines(c: &Ctx<'_>) -> Vec<Line> {
    use crate::railing::CATEGORY;
    let Some(rule) = c.rule(CATEGORY) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for level in &c.p.levels {
        for r in &level.railings {
            let l = crate::railing::layout(c.p, level, r);
            let kind = serde_json::to_value(r.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned));
            let line = |part: &str, quantity: f64, unit: &str| Line {
                line_id: format!("{CATEGORY}:{}{part}", r.id),
                category: CATEGORY.to_owned(),
                trade: rule.trade.clone(),
                description_key: format!("takeoff-category-railing{}", part.replace(':', "-")),
                name: String::new(),
                label: None,
                kind: kind.clone(),
                material_id: None,
                quantity: round(quantity, unit),
                unit: unit.to_owned(),
                room_id: None,
                lot_id: c.lot(level, None),
                level_id: level.id,
                phase: c.phase(r.id),
                object_ids: vec![r.id],
            };
            out.push(line("", l.length / 1000.0, "ml"));
            out.push(line(":posts", l.posts.len() as f64, "u"));
        }
    }
    out
}

/// Lignes des calepinages (S04.5/REQ-07) : quantité à commander, chutes comprises, en m² et en
/// éléments, rangée dans la pièce calepinée.
fn floor_layout_lines(c: &Ctx<'_>) -> Vec<Line> {
    const CATEGORY: &str = "floor_layout";
    let Some(rule) = c.rule(CATEGORY) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for level in &c.p.levels {
        for l in &level.floor_layouts {
            let Some((l, room)) = crate::floor_layout::of_room(level, l.room_id) else {
                continue;
            };
            let r = crate::floor_layout::report(l, room);
            let line = |part: &str, quantity: f64, unit: &str| Line {
                line_id: format!("{CATEGORY}:{}{part}", l.id),
                category: CATEGORY.to_owned(),
                trade: rule.trade.clone(),
                description_key: "takeoff-category-floor-layout".to_owned(),
                name: String::new(),
                label: None,
                kind: Some(format!("{}x{}", l.tile[0], l.tile[1])),
                material_id: Some(l.material_id.clone()),
                quantity: round(quantity, unit),
                unit: unit.to_owned(),
                room_id: Some(room.id),
                lot_id: c.lot(level, Some(room.id)),
                level_id: level.id,
                phase: c.phase(l.id),
                object_ids: vec![l.id],
            };
            out.push(line("", r.order_mm2 / 1e6, "m2"));
            out.push(line(":count", r.order_count as f64, "u"));
        }
    }
    out
}

/// Clés de regroupement.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    Level,
    Room,
    Lot,
    Phase,
    Trade,
}

/// Groupe d'un total.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub struct Group {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
}

/// Total d'un ouvrage (catégorie, sorte, matériau, unité) dans un groupe.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Total {
    pub group: Group,
    pub category: String,
    /// Nom lisible de l'ouvrage dans la langue demandée ; `kind` garde le code.
    pub name: String,
    /// Nom de l'ouvrage (formes de métré).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    pub quantity: f64,
    pub unit: String,
    pub object_ids: Vec<ProjectId>,
}

/// Totaux des lignes par groupe (REQ-07) ; sans clé, sur tout le projet.
pub fn totals(lines: &[Line], by: &[GroupBy]) -> Vec<Total> {
    type Key = (
        Group,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    );
    let mut acc: BTreeMap<Key, (f64, Vec<ProjectId>)> = BTreeMap::new();
    for l in lines {
        let mut g = Group::default();
        for b in by {
            match b {
                GroupBy::Level => g.level_id = Some(l.level_id),
                GroupBy::Room => g.room_id = l.room_id,
                GroupBy::Lot => g.lot_id = l.lot_id,
                GroupBy::Phase => g.phase = l.phase.clone(),
                GroupBy::Trade => g.trade = Some(l.trade.clone()),
            }
        }
        let e = acc
            .entry((
                g,
                l.category.clone(),
                l.label.clone(),
                l.kind.clone(),
                l.material_id.clone(),
                l.unit.clone(),
            ))
            .or_default();
        e.0 += l.quantity;
        for id in &l.object_ids {
            if !e.1.contains(id) {
                e.1.push(*id);
            }
        }
    }
    acc.into_iter()
        .map(
            |((group, category, label, kind, material_id, unit), (q, object_ids))| Total {
                quantity: round(q, &unit),
                name: String::new(),
                group,
                category,
                label,
                kind,
                material_id,
                unit,
                object_ids,
            },
        )
        .collect()
}

/// État de phase d'une ligne, pour le filtre de `takeoff.compute` (S16.3/REQ-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinePhase {
    Kept,
    Demolished,
    New,
    Temporary,
}

impl LinePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Kept => "kept",
            Self::Demolished => "demolished",
            Self::New => "new",
            Self::Temporary => "temporary",
        }
    }
}

// --- takeoff.compute -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComputeInput {
    /// Document visé.
    pub doc: String,
    /// Regroupements des totaux ; absents : totaux du projet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_by: Vec<GroupBy>,
    /// Catégories retenues ; absentes : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<String>>,
    /// Niveaux retenus ; absents : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_ids: Option<Vec<ProjectId>>,
    /// Règles modifiées pour ce calcul, catégorie par catégorie.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleOverride>,
    /// États de phase retenus (S16.3) ; absents : toutes les lignes. Une ligne sans phase
    /// (pièce, finition) est écartée dès qu'un filtre est donné.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_filter: Option<Vec<LinePhase>>,
    /// Langue des noms (`fr`, `en`…) ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ComputeOutput {
    pub lines: Vec<Line>,
    pub totals: Vec<Total>,
    /// Objets dont les lignes ont été recalculées (les autres viennent du cache).
    pub recomputed: usize,
}

pub struct TakeoffCompute;
impl CommandInfo for TakeoffCompute {
    type Input = ComputeInput;
    type Output = ComputeOutput;
    const NAME: &'static str = "takeoff.compute";
    const SUMMARY_KEY: &'static str = "takeoff-compute-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}
impl Query<Workspace> for TakeoffCompute {
    fn run(&self, input: ComputeInput, ws: &Workspace) -> Result<ComputeOutput, CommandError> {
        check_overrides(Self::NAME, &input.rules)?;
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        for (i, l) in input.level_ids.iter().flatten().enumerate() {
            if !p.levels.iter().any(|x| x.id == *l) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", l.to_string())
                    .at(format!("/level_ids/{i}")));
            }
        }
        let rules = rules(ws, &input.rules);
        let mut cache = d
            .takeoff
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut lines = compute(p, &rules, &mut cache);
        let recomputed = cache.recomputed;
        drop(cache);
        lines.retain(|l| {
            input
                .categories
                .as_ref()
                .is_none_or(|cs| cs.contains(&l.category))
                && input
                    .level_ids
                    .as_ref()
                    .is_none_or(|ls| ls.contains(&l.level_id))
                && input
                    .phase_filter
                    .as_ref()
                    .is_none_or(|ps| ps.iter().any(|p| l.phase.as_deref() == Some(p.as_str())))
        });
        let mut totals = totals(&lines, &input.group_by);
        let lang = crate::table_export::language(p, input.locale.as_deref());
        let namer = Namer::new(p, &lang);
        for l in &mut lines {
            l.name = namer.name(l.item());
        }
        for t in &mut totals {
            t.name = namer.name(Item {
                category: &t.category,
                label: t.label.as_deref(),
                kind: t.kind.as_deref(),
                material_id: t.material_id.as_deref(),
                unit: &t.unit,
            });
        }
        Ok(ComputeOutput {
            lines,
            totals,
            recomputed,
        })
    }
}

// --- takeoff.rules ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RulesInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RulesOutput {
    pub rules: Vec<Rule>,
}

pub struct TakeoffRules;
impl CommandInfo for TakeoffRules {
    type Input = RulesInput;
    type Output = RulesOutput;
    const NAME: &'static str = "takeoff.rules";
    const SUMMARY_KEY: &'static str = "takeoff-rules-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for TakeoffRules {
    fn run(&self, input: RulesInput, ws: &Workspace) -> Result<RulesOutput, CommandError> {
        ws.doc(&input.doc)?;
        Ok(RulesOutput {
            rules: rules(ws, &[]),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(TakeoffCompute)?;
    reg.register_query(TakeoffRules)
}

#[cfg(test)]
mod tests {
    use super::drained_runs;

    /// Un petit tronçon de gouttière coupé par une lucarne se raccorde à son voisin.
    #[test]
    fn descentes_des_petits_troncons() {
        assert_eq!(drained_runs(&[4400.0, 4400.0]), [4400.0, 4400.0]);
        assert_eq!(drained_runs(&[5000.0, 900.0, 1200.0]), [7100.0]);
        assert_eq!(drained_runs(&[700.0, 5000.0, 6000.0]), [5700.0, 6000.0]);
        assert_eq!(drained_runs(&[700.0, 800.0]), [1500.0]);
        assert!(drained_runs(&[]).is_empty());
    }
}
