//! Données pour l'étude RE2020 d'une extension (S19.6).
//!
//! `re2020.applicability` compare la surface créée par la phase projetée (pièces neuves) aux
//! seuils de la règle `fr.thermal_new.extension_regime` lue à la date de référence du projet
//! (date de dépôt), et renvoie le régime : `means` (exigences de moyens), `intermediate`
//! (Bbio, Ic construction, DH), `complete` (RE2020 avec adaptations des extensions) ou `rt2012`.
//! `re2020.export` écrit surfaces, parois, menuiseries et orientations de la seule partie neuve,
//! avec la mention que ce n'est pas une étude thermique. Aucun seuil dans le code (INV-7).

use std::collections::BTreeSet;

use plancraft_model::{PhaseState, Project, ProjectId, RoomState, ViewPhase};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Map;

use crate::energy::{
    collect, workbook, ElementType, EnergyElement, EnergyOpening, EnergyRoom, EnergySystem,
};
use crate::phase::visible_project;
use crate::project::Workspace;
use crate::spreadsheet::{xlsx, Cell, Fmt};
use crate::surface::ReportPhase;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Usage du bâtiment, pour la grille des seuils.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Building {
    /// Maison individuelle.
    #[default]
    House,
    /// Logement collectif, bureaux, enseignement.
    Other,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplicabilityInput {
    /// Document visé.
    pub doc: String,
    /// Usage du bâtiment ; absent : maison individuelle.
    #[serde(default)]
    pub building: Building,
}

/// Régime applicable à la partie neuve (REQ-01).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApplicabilityOutput {
    /// Surface créée (pièces neuves), en mm² : surface habitable, à défaut surface au sol.
    pub created_mm2: f64,
    /// Surface des locaux existants avant travaux, en mm².
    pub existing_mm2: f64,
    /// Part de la surface créée par rapport à l'existant ; absente sans existant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
    /// Seuil de la règle qui décide du régime, en mm² ; absent sans règle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_mm2: Option<f64>,
    /// `means`, `intermediate`, `complete`, `rt2012`, ou `out_of_scope` sans règle à la date.
    pub regime_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub building: Building,
    /// Surélévation : toutes les pièces neuves au-dessus des niveaux existants.
    pub raised: bool,
    /// Date de référence lue (`AAAA-MM-JJ`).
    pub reference_date: String,
    pub warnings: Vec<RuleWarning>,
}

fn is_new(p: &Project, id: ProjectId) -> bool {
    p.phase_of(id).state() == PhaseState::New
}

fn no_new() -> CommandError {
    CommandError::new("no_new_construction")
}

fn s(r: &Resolved<'_>, k: &str) -> Option<String> {
    r.version
        .parameters
        .get(k)
        .and_then(|v| v.value.as_str())
        .map(str::to_owned)
}

fn flag(r: &Resolved<'_>, k: &str) -> bool {
    r.version
        .parameters
        .get(k)
        .and_then(|v| v.value.as_bool())
        .unwrap_or(true)
}

/// Régime d'une extension de `created` m² (part `share`) d'après la règle : (régime, seuil m²).
fn regime(
    r: &Resolved<'_>,
    building: Building,
    raised: bool,
    created: f64,
    share: Option<f64>,
) -> Option<(String, Option<f64>)> {
    let small = r.number("small_max_m2")?;
    let is_small = if flag(r, "small_max_inclusive") {
        created <= small
    } else {
        created < small
    };
    let low_share = |max: f64| {
        share.is_some_and(|x| {
            if flag(r, "other_light_share_inclusive") {
                x <= max
            } else {
                x < max
            }
        })
    };
    let raise_grid =
        raised && building == Building::Other && r.number("raise_light_max_m2").is_some();
    if is_small {
        let k = if raise_grid {
            "raise_regime_small"
        } else {
            "regime_small"
        };
        return Some((s(r, k)?, Some(small)));
    }
    match building {
        Building::House => {
            let mid = r.number("house_intermediate_max_m2")?;
            let k = if created < mid {
                "regime_house_mid"
            } else {
                "regime_house_large"
            };
            Some((s(r, k)?, Some(mid)))
        }
        Building::Other if raise_grid => {
            let light = r.number("raise_light_max_m2")?;
            let low = low_share(r.number("other_light_max_share")?);
            let k = match (created < light, low) {
                (true, true) => "raise_regime_mid_low_share",
                (true, false) => "raise_regime_mid_high_share",
                (false, true) => "raise_regime_large_low_share",
                (false, false) => "raise_regime_large_high_share",
            };
            Some((s(r, k)?, Some(light)))
        }
        Building::Other => {
            let light = r.number("other_light_max_m2")?;
            let k = if created < light && low_share(r.number("other_light_max_share")?) {
                "regime_other_light"
            } else {
                "regime_other_large"
            };
            Some((s(r, k)?, Some(light)))
        }
    }
}

/// Pièces de l'état projeté de `p` absentes de l'état des lieux (REQ-03) : leur point
/// intérieur n'est dans aucune pièce existante du même niveau. Les pièces n'ont pas de phase
/// propre : elles se déduisent des murs de chaque état.
pub fn new_rooms(p: &Project) -> BTreeSet<ProjectId> {
    let existing = visible_project(p, Some(ViewPhase::Existing));
    let projected = visible_project(p, Some(ViewPhase::Project));
    let mut out = BTreeSet::new();
    for l in &projected.levels {
        let before = existing.levels.iter().find(|x| x.id == l.id);
        for r in &l.rooms {
            let Some(q) = plancraft_geom::label::pole(&r.polygon, 10.0) else {
                continue;
            };
            let known = before.is_some_and(|b| {
                b.rooms.iter().any(|e| {
                    e.state == RoomState::Closed && plancraft_geom::ceiling::contains(&e.polygon, q)
                })
            });
            if !known {
                out.insert(r.id);
            }
        }
    }
    out
}

/// Applicabilité de la RE2020 à la partie neuve du projet (REQ-01 à REQ-03, REQ-06).
pub fn applicability(
    p: &Project,
    refs: &Referential,
    building: Building,
) -> Result<ApplicabilityOutput, CommandError> {
    let fresh = new_rooms(p);
    let projected = crate::surface::report(p, None, ReportPhase::Projected);
    let existing = crate::surface::report(p, None, ReportPhase::Existing);
    let room_area = |r: &crate::surface::RoomSurface| r.habitable_mm2.unwrap_or(r.floor_mm2);
    let mut created = 0.0;
    let mut new_levels = Vec::new();
    for l in &projected.levels {
        for r in l.rooms.iter().filter(|r| fresh.contains(&r.room_id)) {
            created += room_area(r);
            new_levels.push(l.level_id);
        }
    }
    if new_levels.is_empty() {
        return Err(no_new());
    }
    let existing_mm2: f64 = existing
        .levels
        .iter()
        .flat_map(|l| &l.rooms)
        .filter(|r| !r.not_closed)
        .map(room_area)
        .sum();
    let elevation = |id: ProjectId| p.levels.iter().find(|l| l.id == id).map(|l| l.elevation);
    let top_existing = existing
        .levels
        .iter()
        .filter(|l| l.rooms.iter().any(|r| !r.not_closed))
        .filter_map(|l| elevation(l.level_id))
        .fold(None, |m: Option<f64>, e| Some(m.map_or(e, |m| m.max(e))));
    let raised = top_existing.is_some_and(|top| {
        new_levels
            .iter()
            .all(|id| elevation(*id).is_some_and(|e| e > top))
    });
    let share = (existing_mm2 > 0.0).then(|| created / existing_mm2);
    let date = p.reference_date().to_owned();
    let rule = refs
        .find(
            &p.locale.jurisdiction,
            "thermal_new",
            "extension_regime",
            &date,
        )
        .ok();
    let mut warnings = Vec::new();
    let (regime_key, threshold) = match &rule {
        Some(r) => {
            if let Some(w) = r.warning() {
                warnings.push(w);
            }
            regime(r, building, raised, created / 1e6, share)
                .map(|(k, t)| (k, t.map(|x| x * 1e6)))
                .unwrap_or_else(|| ("out_of_scope".into(), None))
        }
        None => ("out_of_scope".into(), None),
    };
    Ok(ApplicabilityOutput {
        created_mm2: created.round(),
        existing_mm2: existing_mm2.round(),
        share: share.map(|x| (x * 1000.0).round() / 1000.0),
        threshold_mm2: threshold,
        regime_key,
        rule_id: rule.map(|r| r.rule.id.clone()),
        building,
        raised,
        reference_date: date,
        warnings,
    })
}

pub struct Re2020Applicability;
impl CommandInfo for Re2020Applicability {
    type Input = ApplicabilityInput;
    type Output = ApplicabilityOutput;
    const NAME: &'static str = "re2020.applicability";
    const SUMMARY_KEY: &'static str = "re2020-applicability-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "no_new_construction"];
}
impl Query<Workspace> for Re2020Applicability {
    fn run(
        &self,
        input: ApplicabilityInput,
        ws: &Workspace,
    ) -> Result<ApplicabilityOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        applicability(p, ws.referential(), input.building)
    }
}

// --- re2020.export ---------------------------------------------------------------------------

pub use crate::energy::EnergyFormat as Re2020Format;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier à écrire.
    pub path: String,
    pub format: Re2020Format,
    #[serde(default)]
    pub building: Building,
    /// Langue des libellés (`fr`, `en`) ; absente : celle des documents du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportOutput {
    pub path: String,
}

/// Contenu du fichier JSON : régime et partie neuve seule (REQ-03, REQ-04, REQ-05).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Re2020Data {
    /// Toujours `plancraft-re2020-export`.
    pub format: String,
    pub version: u32,
    /// Mention : l'export n'est pas une étude thermique (REQ-05).
    pub notice: String,
    pub project_name: String,
    pub applicability: ApplicabilityOutput,
    pub elements: Vec<EnergyElement>,
    pub openings: Vec<EnergyOpening>,
    pub rooms: Vec<EnergyRoom>,
    pub systems: Vec<EnergySystem>,
}

/// Données de la partie neuve.
pub fn new_part(
    p: &Project,
    refs: &Referential,
    lang: &str,
    building: Building,
) -> Result<(Re2020Data, crate::energy::EnergyData), CommandError> {
    let applicability = applicability(p, refs, building)?;
    let fresh = new_rooms(p);
    let (mut d, _) = collect(p, lang);
    d.elements.retain(|e| match e.element_type {
        ElementType::Wall => is_new(p, e.object_id),
        _ => fresh.contains(&e.room_id),
    });
    d.openings.retain(|o| is_new(p, o.opening_id));
    d.rooms.retain(|r| fresh.contains(&r.room_id));
    d.systems.retain(|s| is_new(p, s.equipment_id));
    d.missing.clear();
    d.rule_id = None;
    d.general.heated_volume_m3 = (d
        .rooms
        .iter()
        .filter(|r| r.heated)
        .map(|r| r.volume_m3)
        .sum::<f64>()
        * 100.0)
        .round()
        / 100.0;
    d.notice = crate::i18n::translate(lang, "export-re2020-notice", &Map::new());
    let data = Re2020Data {
        format: "plancraft-re2020-export".into(),
        version: crate::energy::FORMAT_VERSION,
        notice: d.notice.clone(),
        project_name: p.name.clone(),
        applicability,
        elements: d.elements.clone(),
        openings: d.openings.clone(),
        rooms: d.rooms.clone(),
        systems: d.systems.clone(),
    };
    Ok((data, d))
}

pub struct Re2020Export;
impl CommandInfo for Re2020Export {
    type Input = ExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "re2020.export";
    const SUMMARY_KEY: &'static str = "re2020-export-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "no_new_construction", "write_failed"];
}
impl Query<Workspace> for Re2020Export {
    fn run(&self, input: ExportInput, ws: &Workspace) -> Result<ExportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let lang = input
            .locale
            .as_deref()
            .unwrap_or(&p.language)
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let (data, energy) = new_part(p, ws.referential(), &lang, input.building)?;
        let bytes = match input.format {
            Re2020Format::Json => {
                let mut v = serde_json::to_vec_pretty(&data).unwrap_or_default();
                v.push(b'\n');
                v
            }
            Re2020Format::Xlsx => {
                let mut wb = workbook(&energy);
                let t = |k: &str| crate::i18n::translate(&lang, k, &Map::new());
                let a = &data.applicability;
                let rows = vec![
                    vec![
                        Cell::text(t("export-re2020-regime")),
                        Cell::text(t(&format!(
                            "export-re2020-regime-{}",
                            a.regime_key.replace('_', "-")
                        ))),
                    ],
                    vec![
                        Cell::text(t("export-re2020-created")),
                        Cell::Num((a.created_mm2 / 1e4).round() / 100.0, Fmt::General),
                    ],
                    vec![
                        Cell::text(t("export-re2020-rule")),
                        Cell::text(a.rule_id.clone().unwrap_or_default()),
                    ],
                ];
                if let Some(g) = wb.sheets.first_mut() {
                    // Après la mention et la ligne vide.
                    for (i, r) in rows.into_iter().enumerate() {
                        g.rows.insert(2 + i, r);
                    }
                    // Ni ligne vide ni titre de la liste des données DPE manquantes, sans objet ici.
                    let cut = g.rows.len().saturating_sub(2);
                    g.rows.truncate(cut);
                }
                xlsx(&wb)
            }
        };
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| {
                CommandError::new("write_failed")
                    .param("path", input.path.clone())
                    .param("detail", e.detail)
                    .at("/path")
            })?;
        Ok(ExportOutput { path: input.path })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(Re2020Applicability)?;
    reg.register_query(Re2020Export)
}
