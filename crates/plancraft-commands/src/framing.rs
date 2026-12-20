//! Charpente des toitures (S15.2) : `framing.generate`, `framing.update`, `framing.delete`,
//! `framing.bom`.
//!
//! Une charpente par toiture, rangée dans la toiture (`Roof.framing`) : système, entraxe,
//! portée des chevrons entre appuis et sections saisies. Les pièces sont recalculées à chaque
//! lecture depuis la toiture ([`plancraft_geom::framing`]) : elles suivent les pentes, les murs,
//! les lucarnes et les fenêtres de toit. Aucune section n'est dimensionnée : chaque sortie porte
//! l'avertissement `framing_not_sized` (REQ-07). Annulation commune : `roof.restore`.

use std::collections::BTreeMap;

use plancraft_geom::framing::{compute, FramingGeometry, Member, MemberKind};
use plancraft_model::{Framing, FramingSections, FramingSystem, Project, ProjectId, TimberSection};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::roof::{find, geometry, id_taken, restore_inverse, roof_not_found};
use crate::wall::invalid;
use crate::{CommandError, CommandInfo, Done, Mutation, Query, Registry};

/// Entraxe admis, en mm.
const SPACING: std::ops::RangeInclusive<f64> = 200.0..=1500.0;
/// Avertissement permanent : sections non dimensionnées.
pub const NOT_SIZED: &str = "framing_not_sized";

fn framing_not_found(id: ProjectId) -> CommandError {
    CommandError::new("framing_not_found")
        .param("framing_id", id.to_string())
        .at("/framing_id")
}

pub(crate) fn find_framing(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.roofs
            .iter()
            .position(|r| r.framing.as_ref().is_some_and(|f| f.id == id))
            .map(|ri| (li, ri))
    })
}

/// Section saisie `{w_mm, h_mm}`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SectionInput {
    pub w_mm: f64,
    pub h_mm: f64,
}

/// Sections saisies par type de pièce ; un type absent garde sa section.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SectionsInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_plate: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purlin: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rafter: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hip: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valley: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trimmer: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_chord: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom_chord: Option<SectionInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<SectionInput>,
}

/// Applique les sections saisies ; refus si une dimension n'est pas positive.
fn apply_sections(
    command: &str,
    s: &SectionsInput,
    to: &mut FramingSections,
) -> Result<(), CommandError> {
    let pairs: [(&str, Option<SectionInput>, &mut Option<TimberSection>); 10] = [
        ("wall_plate", s.wall_plate, &mut to.wall_plate),
        ("ridge", s.ridge, &mut to.ridge),
        ("purlin", s.purlin, &mut to.purlin),
        ("rafter", s.rafter, &mut to.rafter),
        ("hip", s.hip, &mut to.hip),
        ("valley", s.valley, &mut to.valley),
        ("trimmer", s.trimmer, &mut to.trimmer),
        ("top_chord", s.top_chord, &mut to.top_chord),
        ("bottom_chord", s.bottom_chord, &mut to.bottom_chord),
        ("web", s.web, &mut to.web),
    ];
    for (name, given, slot) in pairs {
        if let Some(x) = given {
            let ok = |v: f64| v > 0.0 && v.is_finite();
            if !(ok(x.w_mm) && ok(x.h_mm)) {
                return Err(invalid(command, &format!("/sections/{name}")));
            }
            *slot = Some(TimberSection {
                width: x.w_mm,
                height: x.h_mm,
            });
        }
    }
    Ok(())
}

fn check(command: &str, f: &Framing) -> Result<(), CommandError> {
    if !SPACING.contains(&f.spacing) {
        return Err(invalid(command, "/spacing_mm"));
    }
    if f.purlin_span
        .is_some_and(|s| !(s >= 500.0 && s.is_finite()))
    {
        return Err(invalid(command, "/purlin_span_mm"));
    }
    Ok(())
}

/// Avertissements d'une charpente calculée.
fn warnings(g: &FramingGeometry) -> Vec<String> {
    let mut w = vec![NOT_SIZED.to_owned()];
    if g.partial {
        w.push("framing_partial".into());
    }
    w
}

/// Charpente calculée de la toiture `(li, ri)`.
fn members_of(p: &Project, li: usize, ri: usize) -> Result<FramingGeometry, CommandError> {
    let level = &p.levels[li];
    let r = &level.roofs[ri];
    let g = geometry(p, level, r)?;
    Ok(r.framing
        .as_ref()
        .map(|f| compute(&g, f))
        .unwrap_or(FramingGeometry {
            members: Vec::new(),
            partial: false,
        }))
}

/// Résultat de création et de modification.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FramingOutput {
    pub framing_id: ProjectId,
    /// Nombre de pièces calculées.
    pub members: usize,
    /// `framing_not_sized` toujours (sections à faire valider par un professionnel) ;
    /// `framing_partial` si des travées n'ont pas reçu de fermette.
    pub warnings: Vec<String>,
}

/// Remplace la charpente de la toiture `(li, ri)` après calcul.
fn put(
    p: &mut Project,
    doc: String,
    li: usize,
    ri: usize,
    f: Framing,
) -> Result<Done<FramingOutput>, CommandError> {
    let id = f.id;
    let inverse = restore_inverse(doc, &p.levels[li]);
    let before = p.levels[li].roofs[ri].framing.replace(f);
    match members_of(p, li, ri) {
        Ok(g) => Ok(Done {
            output: FramingOutput {
                framing_id: id,
                members: g.members.len(),
                warnings: warnings(&g),
            },
            inverse,
        }),
        Err(e) => {
            p.levels[li].roofs[ri].framing = before;
            Err(e)
        }
    }
}

// --- framing.generate ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenerateInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
    /// `traditional` (pannes et chevrons) ou `trusses` (fermettes en W).
    pub system: FramingSystem,
    /// Entraxe des chevrons ou des fermettes, en mm (200 à 1 500).
    pub spacing_mm: f64,
    /// Sections par type de pièce ; absentes : sections par défaut (non dimensionnées).
    #[serde(default)]
    pub sections: SectionsInput,
    /// Portée horizontale maximale des chevrons entre appuis, en mm (3 000 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purlin_span_mm: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framing_id: Option<ProjectId>,
}

pub struct FramingGenerate;
impl CommandInfo for FramingGenerate {
    type Input = GenerateInput;
    type Output = FramingOutput;
    const NAME: &'static str = "framing.generate";
    const SUMMARY_KEY: &'static str = "framing-generate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "roof_not_found",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for FramingGenerate {
    fn run(
        &self,
        input: GenerateInput,
        ws: &mut Workspace,
    ) -> Result<Done<FramingOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let id = input.framing_id.unwrap_or(fresh);
        if id_taken(p, id) {
            return Err(invalid(Self::NAME, "/framing_id"));
        }
        let mut f = Framing {
            id,
            system: input.system,
            spacing: input.spacing_mm,
            purlin_span: input.purlin_span_mm,
            sections: FramingSections::default(),
        };
        apply_sections(Self::NAME, &input.sections, &mut f.sections)?;
        check(Self::NAME, &f)?;
        put(p, input.doc, li, ri, f)
    }

    fn recorded_input(&self, input: &Value, output: &FramingOutput) -> Value {
        let mut v = input.clone();
        v["framing_id"] = Value::String(output.framing_id.to_string());
        v
    }
}

// --- framing.update --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub framing_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<FramingSystem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing_mm: Option<f64>,
    /// Sections à changer ; les autres sont gardées.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<SectionsInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purlin_span_mm: Option<f64>,
}

pub struct FramingUpdate;
impl CommandInfo for FramingUpdate {
    type Input = UpdateInput;
    type Output = FramingOutput;
    const NAME: &'static str = "framing.update";
    const SUMMARY_KEY: &'static str = "framing-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "framing_not_found",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for FramingUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<FramingOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) =
            find_framing(p, input.framing_id).ok_or_else(|| framing_not_found(input.framing_id))?;
        let Some(mut f) = p.levels[li].roofs[ri].framing.clone() else {
            return Err(framing_not_found(input.framing_id));
        };
        f.system = input.system.unwrap_or(f.system);
        f.spacing = input.spacing_mm.unwrap_or(f.spacing);
        f.purlin_span = input.purlin_span_mm.or(f.purlin_span);
        if let Some(s) = &input.sections {
            apply_sections(Self::NAME, s, &mut f.sections)?;
        }
        check(Self::NAME, &f)?;
        put(p, input.doc, li, ri, f)
    }
}

// --- framing.delete --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub framing_id: ProjectId,
}

pub struct FramingDelete;
impl CommandInfo for FramingDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "framing.delete";
    const SUMMARY_KEY: &'static str = "framing-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "framing_not_found"];
}

impl Mutation<Workspace> for FramingDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) =
            find_framing(p, input.framing_id).ok_or_else(|| framing_not_found(input.framing_id))?;
        let inverse = restore_inverse(input.doc, &p.levels[li]);
        p.levels[li].roofs[ri].framing = None;
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- framing.bom -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomInput {
    /// Document visé.
    pub doc: String,
    /// Charpente ; par défaut toutes celles du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framing_id: Option<ProjectId>,
}

/// Ligne de nomenclature : pièces de même type, section et longueur (au mm).
#[derive(Debug, Serialize, JsonSchema)]
pub struct BomLine {
    #[serde(rename = "type")]
    pub kind: MemberKind,
    /// Nom du type de pièce dans la langue du projet.
    pub label: String,
    /// Section `largeur x hauteur`, en mm (`63x175`).
    pub section: String,
    pub w_mm: f64,
    pub h_mm: f64,
    /// Longueur de l'axe, arrondie au mm.
    pub length_mm: f64,
    pub qty: usize,
    /// Volume de bois de la ligne, en mm³.
    pub volume_mm3: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BomOutput {
    pub members: Vec<BomLine>,
    /// Volume de bois total, en mm³ (somme des lignes).
    pub volume_mm3: f64,
    /// `framing_not_sized` (toujours) et `framing_partial`.
    pub warnings: Vec<String>,
}

fn fmt_mm(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

/// Clé du nom d'un type de pièce.
fn label_key(kind: MemberKind) -> &'static str {
    match kind {
        MemberKind::WallPlate => "framing-member-wall_plate",
        MemberKind::Ridge => "framing-member-ridge",
        MemberKind::Purlin => "framing-member-purlin",
        MemberKind::Rafter => "framing-member-rafter",
        MemberKind::Hip => "framing-member-hip",
        MemberKind::Valley => "framing-member-valley",
        MemberKind::Trimmer => "framing-member-trimmer",
        MemberKind::TopChord => "framing-member-top_chord",
        MemberKind::BottomChord => "framing-member-bottom_chord",
        MemberKind::Web => "framing-member-web",
    }
}

/// Nomenclature des pièces, triée par type, section puis longueur décroissante ; noms dans la
/// langue `lang`.
pub fn bom(members: &[Member], lang: &str) -> Vec<BomLine> {
    let mut groups: BTreeMap<(MemberKind, i64, i64, i64), usize> = BTreeMap::new();
    let key = |v: f64| (v * 1000.0).round() as i64;
    for m in members {
        *groups
            .entry((
                m.kind,
                key(m.section.width),
                key(m.section.height),
                -(m.length().round() as i64),
            ))
            .or_default() += 1;
    }
    groups
        .into_iter()
        .map(|((kind, w, h, l), qty)| {
            let (w, h, len) = (w as f64 / 1000.0, h as f64 / 1000.0, -l as f64);
            BomLine {
                kind,
                label: crate::i18n::translate(lang, label_key(kind), &serde_json::Map::new()),
                section: format!("{}x{}", fmt_mm(w), fmt_mm(h)),
                w_mm: w,
                h_mm: h,
                length_mm: len,
                qty,
                volume_mm3: w * h * len * qty as f64,
            }
        })
        .collect()
}

pub struct FramingBom;
impl CommandInfo for FramingBom {
    type Input = BomInput;
    type Output = BomOutput;
    const NAME: &'static str = "framing.bom";
    const SUMMARY_KEY: &'static str = "framing-bom-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "framing_not_found"];
}

impl Query<Workspace> for FramingBom {
    fn run(&self, input: BomInput, ws: &Workspace) -> Result<BomOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let targets: Vec<(usize, usize)> = match input.framing_id {
            Some(id) => vec![find_framing(p, id).ok_or_else(|| framing_not_found(id))?],
            None => p
                .levels
                .iter()
                .enumerate()
                .flat_map(|(li, l)| {
                    l.roofs
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| r.framing.is_some())
                        .map(move |(ri, _)| (li, ri))
                })
                .collect(),
        };
        let mut members = Vec::new();
        let mut partial = false;
        for (li, ri) in targets {
            // Une toiture qui ne se calcule plus (murs supprimés) n'a plus de pièces.
            if let Ok(g) = members_of(p, li, ri) {
                partial |= g.partial;
                members.extend(g.members);
            }
        }
        let lines = bom(&members, &crate::notes::language(p));
        let volume_mm3 = lines.iter().map(|l| l.volume_mm3).sum();
        Ok(BomOutput {
            members: lines,
            volume_mm3,
            warnings: warnings(&FramingGeometry {
                members: Vec::new(),
                partial,
            }),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(FramingGenerate)?;
    reg.register_mutation(FramingUpdate)?;
    reg.register_mutation(FramingDelete)?;
    reg.register_query(FramingBom)
}
