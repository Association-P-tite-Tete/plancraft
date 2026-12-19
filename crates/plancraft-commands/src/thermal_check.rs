//! Contrôle thermique des éléments travaillés (S19.4) : `thermal.check`.
//!
//! La zone climatique vient du département de l'adresse du chantier (`info.site_address`, code
//! postal ; 20xxx : Corse-du-Sud jusqu'à 201, Haute-Corse ensuite) et de la règle
//! `fr.thermal.climate_zone` ; en H3 au-dessus de l'altitude de la règle (terrain naturel,
//! `site.ground_ngf`), les exigences de H2 s'appliquent.
//!
//! Seuls les éléments neufs de la phase projetée sont contrôlés (REQ-02) : un mur neuf, ou un mur
//! existant qui reçoit un doublage neuf ; une ouverture neuve. Les parois sont celles du rapport
//! thermique (S19.3) : le R des couches (paroi + isolant, sans résistances superficielles) est
//! comparé au minimum de `fr.thermal.opaque_min_r` pour un mur extérieur ou un mur sur local non
//! chauffé. Les menuiseries : Uw d'une fenêtre ou porte-fenêtre de plus de la petite surface de la
//! règle, Ud d'une porte (donné comme Uw par `opening.set_thermal`), et Sw d'une fenêtre neuve
//! munie d'un volet (protection solaire), avec le seuil nord pour une baie orientée au nord
//! (azimut à 45° ou moins du nord). Planchers et toitures pas encore traités (le rapport thermique
//! ne les donne pas).

use plancraft_model::{OpeningKind, PhaseState, Project, ProjectId};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::thermal::{report, Boundary};
use crate::{CommandError, CommandInfo, Query, Registry};

fn rule<'a>(p: &Project, name: &str) -> Option<Resolved<'a>> {
    Referential::builtin()
        .find(&p.locale.jurisdiction, "thermal", name, p.reference_date())
        .ok()
}

fn push_warning(w: &mut Vec<RuleWarning>, r: &Resolved<'_>) {
    if let Some(x) = r.warning() {
        if !w.contains(&x) {
            w.push(x);
        }
    }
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
}

/// Écart d'un élément travaillé.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    pub rule_id: String,
    /// Mur ou ouverture.
    pub object_id: ProjectId,
    /// `wall_r` (R trop faible), `window_uw`, `door_ud` (U trop fort), `window_sw` (Sw trop fort).
    pub key: String,
    pub found: f64,
    pub required: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    /// Zone climatique du département (`H1a`…`H3`).
    pub zone: String,
    /// Colonne d'exigences appliquée : `h1`, `h2` ou `h3`.
    pub column: String,
    pub department: String,
    pub rule_ids: Vec<String>,
    pub findings: Vec<Finding>,
    /// `rule_unverified` pour chaque règle appliquée non vérifiée.
    pub warnings: Vec<RuleWarning>,
    /// Éléments travaillés qu'on n'a pas pu contrôler faute de λ, R ou Uw (S19.3).
    pub data_missing: Vec<ProjectId>,
}

pub struct ThermalCheck;
impl CommandInfo for ThermalCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "thermal.check";
    const SUMMARY_KEY: &'static str = "thermal-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "climate_zone_unknown"];
}

fn zone_unknown(department: Option<&str>) -> CommandError {
    let e = CommandError::new("climate_zone_unknown").at("/doc");
    match department {
        Some(d) => e.param("department", d.to_owned()),
        None => e,
    }
}

fn is_new(p: &Project, id: ProjectId) -> bool {
    p.phase_of(id).state() == PhaseState::New
}

/// Baie orientée au nord : azimut de sa face extérieure à 45° ou moins du nord.
fn faces_north(azimuth: f64) -> bool {
    azimuth <= 45.0 || azimuth >= 315.0
}

/// Contrôle thermique d'un projet (REQ-01 à REQ-07).
pub fn check(p: &Project) -> Result<CheckOutput, CommandError> {
    let dept = p
        .info
        .site_address
        .as_ref()
        .and_then(|a| a.postal_code.as_deref())
        .and_then(department);
    let zones = rule(p, "climate_zone").ok_or_else(|| zone_unknown(dept.as_deref()))?;
    let dept = dept.ok_or_else(|| zone_unknown(None))?;
    let zone = zones
        .version
        .parameters
        .get(&format!("dept_{dept}"))
        .and_then(|v| v.value.as_str())
        .ok_or_else(|| zone_unknown(Some(&dept)))?
        .to_owned();
    let mut rule_ids = vec![zones.rule.id.clone()];
    let mut warnings = Vec::new();
    push_warning(&mut warnings, &zones);
    let mut findings = Vec::new();
    let mut data_missing = Vec::new();

    let opaque = rule(p, "opaque_min_r");
    let glazing = rule(p, "glazing");
    let h3_altitude = opaque
        .as_ref()
        .and_then(|r| r.number("h3_altitude_m"))
        .unwrap_or(800.0);
    let column = match zone.get(..2) {
        Some("H1") => "h1",
        Some("H2") => "h2",
        _ if p.site.ground_ngf.is_some_and(|z| z / 1000.0 > h3_altitude) => "h2",
        _ => "h3",
    };
    let thermal = report(p, None);

    if let Some(r) = &opaque {
        rule_ids.push(r.rule.id.clone());
        push_warning(&mut warnings, r);
        for w in &thermal.walls {
            let wall = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .find(|x| x.id == w.wall_id);
            let worked = is_new(p, w.wall_id)
                || wall.is_some_and(|x| {
                    x.linings.iter().any(|l| {
                        is_new(p, l.id)
                            && l.from.unwrap_or(0.0) < w.to
                            && l.to.unwrap_or(x.length()) > w.from
                    })
                });
            if !worked {
                continue;
            }
            let element = match w.boundary {
                Boundary::Exterior => "wall_ext",
                Boundary::Unheated => "wall_unheated",
            };
            let Some(required) = r.number(&format!("{element}_{column}")) else {
                continue;
            };
            match w.r_layers_m2k_w {
                None => {
                    if !data_missing.contains(&w.wall_id) {
                        data_missing.push(w.wall_id);
                    }
                }
                Some(found) if found + 1e-9 < required => {
                    let f = Finding {
                        rule_id: r.rule.id.clone(),
                        object_id: w.wall_id,
                        key: "wall_r".into(),
                        found,
                        required,
                    };
                    if !findings.contains(&f) {
                        findings.push(f);
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(r) = &glazing {
        rule_ids.push(r.rule.id.clone());
        push_warning(&mut warnings, r);
        let small = r.number("small_window_area_max").unwrap_or(0.5) * 1e6;
        for win in &thermal.windows {
            if !is_new(p, win.opening_id) || win.boundary != Boundary::Exterior {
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
                if win.area_mm2 <= small {
                    // Petite fenêtre : seul le vitrage est visé (Ug), donnée absente du modèle.
                    continue;
                }
                ("window_uw", r.number("window_uw_max"))
            } else {
                ("door_ud", r.number("entrance_door_ud_max"))
            };
            let Some(required) = limit else { continue };
            match win.uw {
                None => data_missing.push(win.opening_id),
                Some(found) if found > required + 1e-9 => findings.push(Finding {
                    rule_id: r.rule.id.clone(),
                    object_id: win.opening_id,
                    key: key.into(),
                    found,
                    required,
                }),
                _ => {}
            }
            if glazed && o.shutter.is_some() {
                let north = faces_north(win.orientation_deg);
                let limit = if north {
                    r.number("solar_sw_max_north")
                        .or_else(|| r.number("solar_sw_max"))
                } else {
                    r.number("solar_sw_max")
                };
                if let (Some(required), Some(found)) = (limit, win.sw) {
                    if found > required + 1e-9 {
                        findings.push(Finding {
                            rule_id: r.rule.id.clone(),
                            object_id: win.opening_id,
                            key: "window_sw".into(),
                            found,
                            required,
                        });
                    }
                }
            }
        }
    }

    Ok(CheckOutput {
        zone,
        column: column.into(),
        department: dept,
        rule_ids,
        findings,
        warnings,
        data_missing,
    })
}

impl Query<Workspace> for ThermalCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        check(&ws.doc(&input.doc)?.project)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ThermalCheck)
}
