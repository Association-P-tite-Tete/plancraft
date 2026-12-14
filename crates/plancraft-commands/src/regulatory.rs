//! Profil réglementaire et date de référence du projet (S18.9) : `project.regulatory.set`,
//! `project.regulatory.get`.
//!
//! Le profil (`new_sale`, `new_own`, `renovation`, `rental`) limite `rules.check` aux règles qui
//! le concernent ; la date de référence (date de dépôt du dossier, par défaut le jour de création
//! du projet) choisit la version des règles lues pour le projet (contrôles, seuils de surface,
//! garde-corps, escaliers).

use plancraft_model::RegulatoryProfile;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::template::present;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Codes des profils, dans l'ordre de la liste.
fn profile_codes() -> Vec<&'static str> {
    RegulatoryProfile::ALL.iter().map(|p| p.as_str()).collect()
}

/// Date `AAAA-MM-JJ` qui existe au calendrier grégorien.
pub fn valid_date(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        let s = &d[r];
        s.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse().ok())
            .flatten()
    };
    let (Some(y), Some(m), Some(day)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    let leap = (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// Profil et date de référence en vigueur pour le projet.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct RegulatoryOutput {
    /// Profil réglementaire ; absent : aucun (toutes les règles, `profile_missing`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<RegulatoryProfile>,
    /// Date de référence `AAAA-MM-JJ` : celle fixée, sinon le jour de création du projet.
    pub reference_date: String,
}

pub(crate) fn output(p: &plancraft_model::Project) -> RegulatoryOutput {
    RegulatoryOutput {
        profile: p.info.regulatory.profile,
        reference_date: p.reference_date().to_owned(),
    }
}

// --- project.regulatory.set ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    /// Profil : `new_sale` (neuf vendu), `new_own` (neuf pour soi), `renovation`, `rental`
    /// (location) ; `null` : retire le profil ; absent : inchangé.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub profile: Option<Option<String>>,
    /// Date de référence `AAAA-MM-JJ` (ISO 8601), date de dépôt du dossier ; `null` : revient au
    /// jour de création du projet ; absente : inchangée.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub reference_date: Option<Option<String>>,
}

pub struct ProjectRegulatorySet;
impl CommandInfo for ProjectRegulatorySet {
    type Input = SetInput;
    type Output = RegulatoryOutput;
    const NAME: &'static str = "project.regulatory.set";
    const SUMMARY_KEY: &'static str = "project-regulatory-set-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_profile", "invalid_date"];
}

impl Mutation<Workspace> for ProjectRegulatorySet {
    fn run(
        &self,
        input: SetInput,
        ws: &mut Workspace,
    ) -> Result<Done<RegulatoryOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let profile = match &input.profile {
            Some(Some(code)) => Some(Some(RegulatoryProfile::parse(code).ok_or_else(|| {
                CommandError::new("invalid_profile")
                    .param("profile", code.clone())
                    .param("allowed", profile_codes().join(", "))
                    .at("/profile")
            })?)),
            Some(None) => Some(None),
            None => None,
        };
        if let Some(Some(d)) = &input.reference_date {
            if !valid_date(d) {
                return Err(CommandError::new("invalid_date")
                    .param("date", d.clone())
                    .at("/reference_date"));
            }
        }
        let before = p.info.regulatory.clone();
        if let Some(profile) = profile {
            p.info.regulatory.profile = profile;
        }
        if let Some(d) = input.reference_date {
            p.info.regulatory.reference_date = d;
        }
        Ok(Done {
            output: output(p),
            inverse: Inverse::new(
                Self::NAME,
                SetInput {
                    doc: input.doc,
                    profile: Some(before.profile.map(|p| p.as_str().to_owned())),
                    reference_date: Some(before.reference_date),
                },
            ),
        })
    }
}

// --- project.regulatory.get ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
}

pub struct ProjectRegulatoryGet;
impl CommandInfo for ProjectRegulatoryGet {
    type Input = GetInput;
    type Output = RegulatoryOutput;
    const NAME: &'static str = "project.regulatory.get";
    const SUMMARY_KEY: &'static str = "project-regulatory-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for ProjectRegulatoryGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<RegulatoryOutput, CommandError> {
        Ok(output(&ws.doc(&input.doc)?.project))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ProjectRegulatorySet)?;
    reg.register_query(ProjectRegulatoryGet)
}
