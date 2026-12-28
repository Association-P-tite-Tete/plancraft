//! Contrôle thermique des éléments travaillés (S19.4) : `thermal.check`.
//!
//! La zone climatique vient du département de l'adresse du chantier (`info.site_address`, code
//! postal ; 20xxx : Corse-du-Sud jusqu'à 201, Haute-Corse ensuite) et de la règle
//! `fr.thermal.climate_zone` ; en H3 au-dessus de l'altitude de la règle (terrain naturel,
//! `site.ground_ngf`), les exigences de H2 s'appliquent.
//!
//! Seuls les éléments neufs de la phase projetée sont contrôlés (REQ-02) : un mur isolé neuf, ou un mur
//! existant qui reçoit un doublage isolant neuf ou un mur isolé neuf accolé ; un plancher neuf ; une ouverture neuve. Les parois sont
//! celles du rapport thermique (S19.3) : le R des couches (paroi + isolant, sans résistances
//! superficielles) est comparé au minimum de `fr.thermal.opaque_min_r` pour un mur extérieur, un mur
//! sur local non chauffé, un plancher bas, un plancher de combles ou une toiture-terrasse. Les
//! menuiseries : Uw d'une fenêtre de plus de la petite surface de la règle ou d'une porte-fenêtre,
//! Ud de la porte d'entrée d'une maison (porte d'une pièce Entrée ; donné comme Uw par `opening.set_thermal`), et Sw d'une baie neuve munie d'un
//! volet (protection déployée).
//!
//! Ce que le modèle ou la règle ne permet pas de trancher n'est jamais passé sous silence : il sort
//! dans `data_missing` ou, avec son motif, dans `not_checked`.

use std::cell::RefCell;

use plancraft_model::{
    Layer as TypeLayer, LayerFunction, Level, LevelKind, LotKind, OpeningKind, PhaseState, Project,
    ProjectId, RegulatoryProfile, Room, RoomUsage, Wall,
};
use plancraft_rules::{country_of, Referential, Resolved, RuleError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Warning;
use crate::project::Workspace;
use crate::thermal::{layers_r, report, warning, Boundary, Layer};
use crate::thermal_floor::FloorKind;
use crate::ventilation::{apply, rule_missing};
use crate::{CommandError, CommandInfo, Query, Registry};

/// Avertissement d'un contrôle fait sur un projet neuf : ces règles visent les travaux sur un
/// bâtiment existant.
pub const EXISTING_BUILDING_ONLY: &str = "existing_building_only";

/// Avertissement d'un chantier en H3 sans altitude : les exigences y dépendent de l'altitude.
pub const ALTITUDE_UNKNOWN: &str = "thermal_altitude_unknown";

/// Avertissement de parois existantes isolées sous le minimum : un isolant ajouté en changeant le
/// type d'une paroi existante ne se distingue pas d'un isolant déjà là.
pub const EXISTING_INSULATION: &str = "thermal_existing_insulation";

fn find<'a>(p: &Project, refs: &'a Referential, name: &str) -> Result<Resolved<'a>, RuleError> {
    refs.find(&p.locale.jurisdiction, "thermal", name, p.reference_date())
}

fn rule<'a>(p: &Project, refs: &'a Referential, name: &str) -> Option<Resolved<'a>> {
    find(p, refs, name).ok()
}

/// Département d'un code postal français (`21000` → `21`, `20000` → `2A`, `20200` → `2B`).
pub fn department(postal_code: &str) -> Option<String> {
    let c: String = postal_code.chars().filter(|c| !c.is_whitespace()).collect();
    if c.len() != 5 || !c.chars().all(|x| x.is_ascii_digit()) {
        return None;
    }
    if let Some(rest) = c.strip_prefix("20") {
        let n: u32 = rest.parse().ok()?;
        return Some(if n < 200 { "2A" } else { "2B" }.into());
    }
    Some(c[..2].to_owned())
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Code postal du chantier ; par défaut, celui de l'adresse du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
}

/// Motif d'un élément travaillé laissé à l'examen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Mur dit enterré : la règle vise les murs vers l'extérieur ou un local non chauffé.
    BuriedWall,
    /// Faux plafond isolé sous un plancher existant, sous le minimum : rien ne dit s'il fait
    /// partie des travaux.
    InsulatedCeiling,
    /// Petite fenêtre : la règle vise le vitrage (Ug), que le modèle ne connaît pas.
    SmallWindow,
    /// Fenêtre pile à la surface qui sépare les deux exigences.
    AreaAtThreshold,
    /// Chantier pile à l'altitude qui change les exigences en H3.
    AltitudeAtThreshold,
    /// Plancher du niveau le plus bas : terre-plein ou vide sanitaire.
    GroundFloor,
    /// Plancher sous un local non chauffé autre que des combles.
    UpperFloor,
    /// Baie à volet sans facteur solaire Sw.
    SolarProtection,
    /// Fenêtre de toit : la règle fournie ne dit pas si elle la vise.
    RoofWindow,
    /// Menuiserie vers un local non chauffé : les exigences visent celles qui donnent dehors.
    UnheatedSide,
    /// Mur ou plancher neuf sans isolant : la règle vise les travaux d'isolation.
    NoInsulation,
    /// Porte extérieure dont rien ne dit qu'elle est l'entrée d'une maison individuelle.
    Door,
    /// Baie d'un local professionnel : le Sw exigé dépend de l'exposition et des masques.
    ProfessionalSw,
}

/// Élément travaillé que le contrôle laisse à l'examen.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct NotChecked {
    pub object_id: ProjectId,
    pub reason: Reason,
}

/// Écart d'un élément travaillé.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    pub rule_id: String,
    /// Mur, plancher ou ouverture.
    pub object_id: ProjectId,
    /// `wall_r`, `low_floor_r`, `attic_floor_r`, `flat_roof_r` (R trop faible), `window_uw`, `door_ud` (U trop fort), `window_sw` (Sw trop fort, protection déployée).
    pub key: String,
    pub found: f64,
    pub required: f64,
}

/// État d'une ligne du rapport thermique au regard des exigences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineState {
    /// Au moins une valeur ne tient pas l'exigence.
    Gap,
    /// Une donnée manque pour comparer (λ, R ou Uw).
    Missing,
    /// Laissée à l'examen, voir `reasons`.
    Review,
    /// Comparée, et suffisante.
    Ok,
    /// Existante, non comparée : la règle vise les travaux.
    Existing,
    /// Aucune exigence connue pour cette ligne.
    NoRule,
}

/// Valeur d'une ligne qui ne tient pas l'exigence.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct LineGap {
    /// Comme `key` dans `findings`.
    pub key: String,
    pub found: f64,
    pub required: f64,
}

/// Résultat d'une ligne de `thermal.report` (S24.20/REQ-09) : un mur qui donne dehors et sur un
/// garage a une ligne par portion, chacune avec son exigence.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CheckedLine {
    /// Mur, plancher, toiture ou ouverture ; la pièce, pour un plancher non dessiné.
    pub object_id: ProjectId,
    pub room_id: ProjectId,
    pub state: LineState,
    /// Règle qui vise ce genre de paroi ou de menuiserie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub gaps: Vec<LineGap>,
    /// Motifs d'examen, même à côté d'un écart.
    pub reasons: Vec<Reason>,
}

/// Ligne en cours de contrôle.
struct Line {
    out: CheckedLine,
    missing: bool,
    compared: bool,
    existing: bool,
}

impl Line {
    fn new(object_id: ProjectId, room_id: ProjectId, rule: Option<&Resolved<'_>>) -> Line {
        Line {
            out: CheckedLine {
                object_id,
                room_id,
                state: LineState::NoRule,
                rule_id: rule.map(|r| r.rule.id.clone()),
                gaps: Vec::new(),
                reasons: Vec::new(),
            },
            missing: false,
            compared: false,
            existing: false,
        }
    }

    fn done(mut self) -> CheckedLine {
        self.out.state = match () {
            () if self.out.rule_id.is_none() => LineState::NoRule,
            () if !self.out.gaps.is_empty() => LineState::Gap,
            () if self.missing => LineState::Missing,
            () if !self.out.reasons.is_empty() => LineState::Review,
            () if self.compared => LineState::Ok,
            () if self.existing => LineState::Existing,
            () => LineState::NoRule,
        };
        self.out
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    /// Zone climatique du département (`H1a`…`H3`).
    pub zone: String,
    /// Colonne d'exigences appliquée : `h1`, `h2` ou `h3`.
    pub column: String,
    pub department: String,
    /// Règle qui donne la zone.
    pub zone_rule_id: String,
    pub rule_ids: Vec<String>,
    pub findings: Vec<Finding>,
    /// `rule_unverified` pour chaque règle appliquée non vérifiée ; `existing_building_only` pour un
    /// projet au profil neuf ; `thermal_altitude_unknown` en H3 sans altitude du chantier
    /// (exigences de basse altitude appliquées) ;
    /// `thermal_existing_insulation` (parois existantes isolées sous le minimum, non contrôlées) ; `rule_missing_for_country` (parois ou menuiseries non contrôlées,
    /// faute de règle) ; `thermal_room_open` et `thermal_room_unclosed` (pièces ouvertes) et
    /// `thermal_resistance_thickness`, `thermal_ceilings_overlap`, comme dans `thermal.report`.
    pub warnings: Vec<Warning>,
    /// Éléments travaillés qu'on n'a pas pu contrôler faute de λ, R ou Uw (S19.3).
    pub data_missing: Vec<ProjectId>,
    /// Éléments travaillés que la règle laisse à l'examen, avec le motif.
    pub not_checked: Vec<NotChecked>,
    /// Une entrée par ligne de `thermal.report`, dans le même ordre : murs, planchers, menuiseries.
    pub lines: Vec<CheckedLine>,
}

pub struct ThermalCheck;
impl CommandInfo for ThermalCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "thermal.check";
    const SUMMARY_KEY: &'static str = "thermal-check-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "postal_code": "21000"}"#,
        output: r#"{"zone": "H1c", "column": "h1", "department": "21", "zone_rule_id": "fr.thermal.climate_zone", "rule_ids": ["fr.thermal.climate_zone", "fr.thermal.opaque_min_r", "fr.thermal.glazing"], "findings": [], "warnings": [{"code": "rule_unverified", "message_key": "warning-rule-unverified", "params": {"rule_id": "fr.thermal.climate_zone"}}], "data_missing": [], "not_checked": [], "lines": []}"#,
    }];
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "climate_zone_unknown",
        "rule_missing_for_country",
    ];
}

fn zone_unknown(department: Option<&str>) -> CommandError {
    let mut e = CommandError::new("climate_zone_unknown").at("/doc");
    match department {
        // Code postal déjà saisi : le redemander n'aiderait pas.
        Some(d) => {
            e.message_key.push_str("-department");
            e.param("department", d.to_owned())
        }
        None => e,
    }
}

fn is_new(p: &Project, id: ProjectId) -> bool {
    p.phase_of(id).state() == PhaseState::New
}

/// Écart de calcul admis sur un R au seuil exact.
const R_SLACK: f64 = 1e-9;

/// R des couches sans l'arrondi du rapport : 3,195 ne vaut pas 3,2.
fn exact(shown: Option<f64>, layers: &[Layer]) -> Option<f64> {
    shown.and_then(|_| layers_r(layers))
}

/// Deux décimales par défaut : un R insuffisant ne s'affiche jamais égal au minimum.
fn floor2(v: f64) -> f64 {
    (v * 100.0 + 1e-6).floor() / 100.0
}

fn push_once<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if !v.contains(&x) {
        v.push(x);
    }
}

/// Contrôle thermique d'un projet (REQ-01 à REQ-07).
pub fn check(
    p: &Project,
    refs: &Referential,
    postal_code: Option<&str>,
) -> Result<CheckOutput, CommandError> {
    // Pays ou date sans table des zones : l'erreur nomme la règle, le pays et la date.
    let zones = find(p, refs, "climate_zone").map_err(|e| {
        let err = CommandError::new(e.code).at("/doc");
        e.params
            .into_iter()
            .fold(err, |err, (k, v)| err.param(&k, v))
    })?;
    let address = p.info.site_address.as_ref();
    // Un code postal à cinq chiffres d'un autre pays n'est pas un département.
    let abroad = address
        .and_then(|a| a.country.as_deref())
        .filter(|c| !c.eq_ignore_ascii_case(country_of(&p.locale.jurisdiction)));
    if let (None, Some(country)) = (postal_code, abroad) {
        let mut e = zone_unknown(None).param("country", country.to_owned());
        e.message_key.push_str("-country");
        return Err(e);
    }
    let dept = postal_code
        .or_else(|| address?.postal_code.as_deref())
        .and_then(department);
    let dept = dept.ok_or_else(|| zone_unknown(None))?;
    let zone = zones
        .version
        .parameters
        .get(&format!("dept_{dept}"))
        .and_then(|v| v.value.as_str())
        .ok_or_else(|| zone_unknown(Some(&dept)))?
        .to_owned();
    let mut rule_ids = Vec::new();
    let mut warnings = Vec::new();
    apply(&zones, &mut rule_ids, &mut warnings);
    let mut findings = Vec::new();
    let mut data_missing = Vec::new();
    let mut not_checked = Vec::new();

    let opaque = rule(p, refs, "opaque_min_r");
    let glazing = rule(p, refs, "glazing");
    let h3_altitude = opaque
        .as_ref()
        .and_then(|r| r.number("h3_altitude_m"))
        .unwrap_or(800.0);
    let altitude = p.site.ground_ngf.map(|z| z / 1000.0);
    let column = match zone.get(..2) {
        Some("H1") => "h1",
        Some("H2") => "h2",
        _ if altitude.is_some_and(|z| z > h3_altitude) => "h2",
        _ => "h3",
    };
    // Sans altitude, la colonne la moins exigeante s'applique : le dire.
    let by_altitude = opaque
        .as_ref()
        .is_some_and(|r| r.number("h3_altitude_m").is_some());
    if zone == "H3" && altitude.is_none() && by_altitude {
        let params = [("altitude", format!("{h3_altitude}"))];
        warnings.push(warning(ALTITUDE_UNKNOWN, &params));
    }
    let at_altitude = zone == "H3" && altitude.is_some_and(|z| (z - h3_altitude).abs() < 1e-6);
    let thermal = report(p, None);
    // Une ligne de contrôle par ligne du rapport.
    let (first_floor, first_window) = (
        thermal.walls.len(),
        thermal.walls.len() + thermal.floors.len(),
    );
    let lines = {
        let (o, g) = (opaque.as_ref(), glazing.as_ref());
        let walls = thermal
            .walls
            .iter()
            // Un mur mitoyen d'un bâtiment chauffé n'est pas une paroi déperditive.
            .map(|w| {
                let o = o.filter(|_| w.boundary != Boundary::HeatedBuilding);
                Line::new(w.wall_id, w.room_id, o)
            });
        let floors = thermal.floors.iter().map(|f| {
            let id = f
                .slab_id
                .or(f.roof_id)
                .or(f.ceiling_id)
                .unwrap_or(f.room_id);
            Line::new(id, f.room_id, o)
        });
        let windows = thermal
            .windows
            .iter()
            .map(|w| Line::new(w.opening_id, w.room_id, g));
        RefCell::new(walls.chain(floors).chain(windows).collect::<Vec<Line>>())
    };
    let mark = |i: usize, set: &dyn Fn(&mut Line)| set(&mut lines.borrow_mut()[i]);
    let review = |i: usize, reason: Reason| mark(i, &|l| push_once(&mut l.out.reasons, reason));

    if let Some(r) = &opaque {
        apply(r, &mut rule_ids, &mut warnings);
        if matches!(
            p.info.regulatory.profile,
            Some(RegulatoryProfile::NewSale | RegulatoryProfile::NewOwn)
        ) {
            let params = [("rule_id", r.rule.id.clone())];
            warnings.push(warning(EXISTING_BUILDING_ONLY, &params));
        }
        // Compare le R d'un élément au minimum de sa catégorie.
        let mut compare =
            |i: usize, id: ProjectId, element: &str, key: &str, found: Option<f64>| {
                let min = |column: &str| r.number(&format!("{element}_{column}"));
                let Some(required) = min(column) else {
                    return;
                };
                if at_altitude && min("h2") != min("h3") {
                    review(i, Reason::AltitudeAtThreshold);
                    push_once(
                        &mut not_checked,
                        NotChecked {
                            object_id: id,
                            reason: Reason::AltitudeAtThreshold,
                        },
                    );
                    return;
                }
                match found {
                    None => {
                        mark(i, &|l| l.missing = true);
                        push_once(&mut data_missing, id);
                    }
                    Some(found) if found + R_SLACK < required => {
                        let found = floor2(found);
                        mark(i, &|l| {
                            l.out.gaps.push(LineGap {
                                key: key.into(),
                                found,
                                required,
                            });
                        });
                        push_once(
                            &mut findings,
                            Finding {
                                rule_id: r.rule.id.clone(),
                                object_id: id,
                                key: key.into(),
                                found,
                                required,
                            },
                        );
                    }
                    Some(_) => mark(i, &|l| l.compared = true),
                }
            };
        // Parois existantes isolées sous le minimum : rien ne dit si cet isolant fait partie des
        // travaux.
        let mut existing: Vec<ProjectId> = Vec::new();
        let mut keep = |id: ProjectId, element: &str, found: Option<f64>| {
            let min = r.number(&format!("{element}_{column}"));
            if min.is_some_and(|m| found.is_none_or(|x| x + R_SLACK < m)) {
                push_once(&mut existing, id);
            }
        };
        let insulating = |layers: &[TypeLayer]| {
            layers
                .iter()
                .any(|l| l.function == LayerFunction::Insulation)
        };
        // Élément neuf sans isolant : rien ne dit s'il fallait l'isoler.
        let mut plain: Vec<(ProjectId, bool)> = Vec::new();
        let mut bare = |i: usize, id, found: Option<f64>| {
            match found {
                Some(_) => review(i, Reason::NoInsulation),
                None => mark(i, &|l| l.missing = true),
            }
            push_once(&mut plain, (id, found.is_some()));
        };
        let mut left = Vec::new();
        for (i, w) in thermal.walls.iter().enumerate() {
            // La règle vise une paroi qu'on isole : une plaque, une cloison ou un muret sans isolant
            // n'en font pas partie. Sur le mur vu de la pièce, un doublage compte là où il est.
            let new_lining = |x: &Wall| {
                x.linings.iter().any(|l| {
                    l.insulation > 0.0
                        && is_new(p, l.id)
                        && (x.id != w.wall_id
                            || l.from.unwrap_or(0.0) < w.to && l.to.unwrap_or(x.length()) > w.from)
                })
            };
            let element = match w.boundary {
                Boundary::HeatedBuilding => continue,
                Boundary::Unheated => "wall_unheated",
                Boundary::Exterior | Boundary::Ground => "wall_ext",
            };
            let found = exact(w.r_layers_m2k_w, &w.layers);
            let has_insulation = |x: &Wall| {
                x.linings.iter().any(|l| l.insulation > 0.0)
                    || p.wall_types
                        .iter()
                        .any(|t| Some(t.id) == x.walltype_id && insulating(&t.layers))
            };
            // Murs de la paroi, du côté chauffé vers le froid.
            let parts: Vec<&Wall> = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .filter(|x| x.id == w.wall_id || w.behind_wall_ids.contains(&x.id))
                .collect();
            let worked = parts
                .iter()
                .any(|x| is_new(p, x.id) && has_insulation(x) || new_lining(x));
            let all_new = parts.iter().all(|x| is_new(p, x.id));
            if w.boundary == Boundary::Ground {
                if worked || all_new {
                    review(i, Reason::BuriedWall);
                    left.push((w.wall_id, Reason::BuriedWall));
                } else {
                    mark(i, &|l| l.existing = true);
                }
            } else if worked {
                compare(i, w.wall_id, element, "wall_r", found);
            } else if all_new {
                bare(i, w.wall_id, found);
            } else {
                mark(i, &|l| l.existing = true);
                if parts.iter().any(|x| has_insulation(x)) {
                    keep(w.wall_id, element, found);
                }
            }
        }
        // Une pièce sans usage prend celui de son niveau, comme dans le rapport.
        let in_attic = |l: &Level, x: &Room| match x.usage {
            Some(u) => u == RoomUsage::Attic,
            None => l.kind == LevelKind::Attic,
        };
        let attic = |id: Option<ProjectId>| {
            id.is_none_or(|id| {
                p.levels
                    .iter()
                    .flat_map(|l| l.rooms.iter().map(move |x| (l, x)))
                    .any(|(l, x)| x.id == id && in_attic(l, x))
            })
        };
        for (i, f) in thermal.floors.iter().enumerate() {
            let i = first_floor + i;
            let Some(id) = f.slab_id.or(f.roof_id).or(f.ceiling_id) else {
                mark(i, &|l| l.missing = true);
                continue;
            };
            // Un faux plafond n'a pas de phase : seul le plancher dit si la paroi est neuve.
            let worked = f.ceiling_id != Some(id) && is_new(p, id);
            mark(i, &|l| l.existing = !worked);
            let slab = p.levels.iter().flat_map(|l| &l.slabs).find(|s| s.id == id);
            let ceiling = f.ceiling_id.is_some();
            let has_insulation = ceiling
                || slab.and_then(|s| s.floortype_id).is_some_and(|ty| {
                    p.floor_types
                        .iter()
                        .any(|t| t.id == ty && insulating(&t.layers))
                });
            if !worked && !has_insulation {
                continue;
            }
            let (element, key) = match f.kind {
                FloorKind::LowFloor => ("floor_low", "low_floor_r"),
                FloorKind::UpperFloor if attic(f.other_room_id) => ("attic_floor", "attic_floor_r"),
                FloorKind::FlatRoof => ("roof_flat", "flat_roof_r"),
                // Le modèle ne donne pas les couches d'une toiture : donnée manquante.
                FloorKind::Roof => ("roof_pitched", "roof_r"),
                FloorKind::GroundFloor | FloorKind::UpperFloor if !worked => continue,
                FloorKind::GroundFloor => {
                    review(i, Reason::GroundFloor);
                    left.push((id, Reason::GroundFloor));
                    continue;
                }
                FloorKind::UpperFloor => {
                    review(i, Reason::UpperFloor);
                    left.push((id, Reason::UpperFloor));
                    continue;
                }
            };
            let found = exact(f.r_layers_m2k_w, &f.layers);
            if worked && !has_insulation {
                bare(i, id, found);
            } else if worked {
                compare(i, id, element, key, found);
            } else if ceiling && f.kind == FloorKind::Roof {
                // Le reste de la toiture n'est pas décrit : rien à comparer.
                mark(i, &|l| l.missing = true);
            } else if ceiling {
                let min = r.number(&format!("{element}_{column}"));
                if min.is_some_and(|m| found.is_some_and(|x| x + R_SLACK >= m)) {
                    mark(i, &|l| l.compared = true);
                } else if found.is_none() {
                    mark(i, &|l| l.missing = true);
                } else {
                    review(i, Reason::InsulatedCeiling);
                    left.push((id, Reason::InsulatedCeiling));
                }
            } else {
                keep(id, element, found);
            }
        }
        for (object_id, reason) in left {
            push_once(&mut not_checked, NotChecked { object_id, reason });
        }
        for (id, known) in plain {
            if known {
                let reason = Reason::NoInsulation;
                push_once(
                    &mut not_checked,
                    NotChecked {
                        object_id: id,
                        reason,
                    },
                );
            } else {
                push_once(&mut data_missing, id);
            }
        }
        if !existing.is_empty() {
            let params = [("count", existing.len().to_string())];
            warnings.push(warning(EXISTING_INSULATION, &params));
        }
    }

    if let Some(r) = &glazing {
        apply(r, &mut rule_ids, &mut warnings);
        let small = r.number("small_window_area_max").unwrap_or(0.5) * 1e6;
        let room = |id: ProjectId| p.levels.iter().flat_map(|l| &l.rooms).find(|x| x.id == id);
        let lot = |id: ProjectId| {
            let lot = room(id)?.lot_id?;
            p.lots.iter().find(|x| x.id == lot).map(|x| x.kind)
        };
        let professional = |id: ProjectId| lot(id) == Some(LotKind::Professional);
        // Immeuble : l'exigence de porte ne vise que l'entrée d'une maison individuelle.
        let of_kind = |k: LotKind| p.lots.iter().filter(|x| x.kind == k).count();
        let collective = of_kind(LotKind::Dwelling) > 1 || of_kind(LotKind::CommonPart) > 0;
        for (i, win) in thermal.windows.iter().enumerate() {
            let i = first_window + i;
            if let Some(roof) = win.roof_id {
                if is_new(p, win.opening_id) || is_new(p, roof) {
                    let reason = Reason::RoofWindow;
                    review(i, reason);
                    push_once(
                        &mut not_checked,
                        NotChecked {
                            object_id: win.opening_id,
                            reason,
                        },
                    );
                } else {
                    mark(i, &|l| l.existing = true);
                }
                continue;
            }
            if !is_new(p, win.opening_id) {
                mark(i, &|l| l.existing = true);
                continue;
            }
            if win.boundary != Boundary::Exterior {
                review(i, Reason::UnheatedSide);
                not_checked.push(NotChecked {
                    object_id: win.opening_id,
                    reason: Reason::UnheatedSide,
                });
                continue;
            }
            let opening = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .flat_map(|w| &w.openings)
                .find(|o| o.id == win.opening_id);
            let Some(o) = opening else { continue };
            let glazed = o.kind.is_window() || o.kind == OpeningKind::FrenchDoor;
            let (key, limit) = if glazed {
                // Le seuil de surface ne vise que les fenêtres, pas les portes-fenêtres.
                if o.kind != OpeningKind::FrenchDoor && win.area_mm2 <= small + 1.0 {
                    let reason = if win.area_mm2 < small - 1.0 {
                        Reason::SmallWindow
                    } else {
                        Reason::AreaAtThreshold
                    };
                    review(i, reason);
                    not_checked.push(NotChecked {
                        object_id: o.id,
                        reason,
                    });
                    continue;
                }
                ("window_uw", r.number("window_uw_max"))
            } else {
                let hall = room(win.room_id).is_some_and(|x| x.usage == Some(RoomUsage::Entrance));
                if collective || professional(win.room_id) || !hall {
                    review(i, Reason::Door);
                    not_checked.push(NotChecked {
                        object_id: o.id,
                        reason: Reason::Door,
                    });
                    continue;
                }
                ("door_ud", r.number("entrance_door_ud_max"))
            };
            if glazed && professional(win.room_id) && r.number("nonres_window_sw_max").is_some() {
                review(i, Reason::ProfessionalSw);
                not_checked.push(NotChecked {
                    object_id: o.id,
                    reason: Reason::ProfessionalSw,
                });
            }
            let Some(required) = limit else { continue };
            // Écart d'une valeur trop forte, sur la menuiserie et sur sa ligne.
            let mut over = |key: &str, found: f64, required: f64| {
                mark(i, &|l| {
                    l.out.gaps.push(LineGap {
                        key: key.into(),
                        found,
                        required,
                    });
                });
                findings.push(Finding {
                    rule_id: r.rule.id.clone(),
                    object_id: win.opening_id,
                    key: key.into(),
                    found,
                    required,
                });
            };
            match win.uw {
                None => {
                    mark(i, &|l| l.missing = true);
                    data_missing.push(win.opening_id);
                }
                Some(found) if found > required + 1e-9 => over(key, found, required),
                Some(_) => mark(i, &|l| l.compared = true),
            }
            if glazed && o.shutter.is_some() {
                match (r.number("mobile_protection_sw_max"), win.sw) {
                    (Some(required), Some(found)) if found > required + 1e-9 => {
                        over("window_sw", found, required);
                    }
                    (Some(_), None) => {
                        review(i, Reason::SolarProtection);
                        not_checked.push(NotChecked {
                            object_id: o.id,
                            reason: Reason::SolarProtection,
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    for (missing, name) in [
        (opaque.is_none(), "opaque_min_r"),
        (glazing.is_none(), "glazing"),
    ] {
        if missing {
            warnings.push(rule_missing(p, "thermal", name));
        }
    }
    // Une pièce ouverte ou une résistance ambiguë retire ou fausse des parois du rapport : le dire.
    let kept = [
        "thermal_room_open",
        "thermal_room_unclosed",
        "thermal_resistance_thickness",
        "thermal_ceilings_overlap",
    ];
    let of_report = thermal.warnings.into_iter();
    warnings.extend(of_report.filter(|w| kept.contains(&w.code.as_str())));

    Ok(CheckOutput {
        zone,
        column: column.into(),
        department: dept,
        zone_rule_id: zones.rule.id.clone(),
        rule_ids,
        findings,
        warnings,
        data_missing,
        not_checked,
        lines: lines.into_inner().into_iter().map(Line::done).collect(),
    })
}

impl Query<Workspace> for ThermalCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        check(p, ws.referential(), input.postal_code.as_deref())
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ThermalCheck)
}
