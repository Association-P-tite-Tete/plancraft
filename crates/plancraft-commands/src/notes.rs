//! Textes, repères fléchés et légendes des vues (S07.3) : `annotation.text`,
//! `annotation.leader`, `annotation.update`, `annotation.delete`, `annotation.list`,
//! `legend.create`.
//!
//! Rangés par vue dans `Project::annotations` : niveau (vue plan), élévation, coupe ou feuille
//! (points en mm papier, légende des vues posées). Les
//! tailles sont en mm papier (REQ-02) : le rendu les multiplie par l'échelle de la vue. Ce qui
//! dépend du modèle est recalculé à chaque lecture : valeur des champs (REQ-09), pointe d'un
//! repère accroché à un objet (REQ-04), entrées d'une légende (REQ-06). Toutes les commandes
//! s'annulent par `annotation.restore`.

use std::collections::BTreeMap;

use plancraft_model::{
    LayerCategory, LeaderAnnotation, LeaderTarget, Legend, Level, PipeNetwork, Project, ProjectId,
    TextAlign, TextAnnotation, ViewAnnotations,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::layer::check_unlocked;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Hauteur par défaut des textes, en mm papier.
pub const DEFAULT_SIZE_MM: f64 = 2.5;
/// Catégories de symboles connues des légendes.
pub const LEGEND_CATEGORIES: [&str; 3] = ["electrical", "plumbing", "materials"];

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

pub fn annotation_not_found(id: ProjectId) -> CommandError {
    CommandError::new("annotation_not_found")
        .param("annotation_id", id.to_string())
        .at("/annotation_id")
}

/// Vue `view_id` du document : identifiant d'élévation, de coupe ou de feuille, sinon vue plan de la
/// session (son niveau actif). Rend l'identifiant sous lequel ses annotations sont rangées.
pub fn view_key(ws: &Workspace, doc: &str, view_id: &str) -> Result<ProjectId, CommandError> {
    let p = &ws.doc(doc)?.project;
    if let Some(e) = crate::elevation::by_view(p, view_id) {
        return Ok(e.id);
    }
    if let Some(s) = crate::section::by_view(p, view_id) {
        return Ok(s.id);
    }
    if let Some(s) = p.sheets.iter().find(|s| s.id.to_string() == view_id) {
        return Ok(s.id);
    }
    let v = crate::view::view(ws, doc, view_id)?;
    v.active_level(p)
        .ok_or_else(|| crate::view::view_not_found(view_id))
}

/// Nom de la vue rangée sous `key` : niveau, élévation, coupe ou feuille.
fn view_name(p: &Project, key: ProjectId) -> String {
    p.levels
        .iter()
        .find(|l| l.id == key)
        .map(|l| l.name.clone())
        .or_else(|| {
            p.elevations
                .iter()
                .find(|e| e.id == key)
                .map(|e| e.name.clone())
        })
        .or_else(|| {
            p.sections
                .iter()
                .find(|s| s.id == key)
                .map(|s| s.name.clone())
        })
        .or_else(|| {
            p.sheets
                .iter()
                .find(|s| s.id == key)
                .map(|s| s.name.clone())
        })
        .unwrap_or_default()
}

/// Texte affiché : champs `{project.name}`, `{level.name}` (nom de la vue) et `{date}` (jour
/// de la dernière modification du projet, `AAAA-MM-JJ`) remplacés par leur valeur (REQ-09).
pub fn resolve_text(p: &Project, key: ProjectId, text: &str) -> String {
    if !text.contains('{') {
        return text.to_owned();
    }
    text.replace("{project.name}", &p.name)
        .replace("{level.name}", &view_name(p, key))
        .replace(
            "{date}",
            &p.modified_at.0.chars().take(10).collect::<String>(),
        )
}

/// Pointe d'un repère : centre de l'emprise de l'objet visé plus le décalage, sinon le point
/// enregistré (REQ-04).
pub fn leader_tip(p: &Project, target: &LeaderTarget) -> [f64; 2] {
    target
        .object_id
        .and_then(|id| crate::describe::find_object(p, id))
        .map_or(target.point, |o| {
            [
                (o.bbox[0] + o.bbox[2]) / 2.0 + target.offset[0],
                (o.bbox[1] + o.bbox[3]) / 2.0 + target.offset[1],
            ]
        })
}

/// Langue des libellés : celle du projet sans la région (`en-US` → `en`).
pub fn language(p: &Project) -> String {
    p.language
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Entrée d'une légende : un type de symbole présent dans la vue.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct LegendEntry {
    /// Catégorie du symbole (`electrical`, `plumbing`, `materials` pour les parements des façades).
    pub category: String,
    /// Type du symbole (`socket`, `switch`…) ou réseau (`cold`, `hot`, `waste`).
    pub symbol: String,
    /// Libellé dans la langue du projet (REQ-08).
    pub label: String,
    /// Nombre de symboles de ce type dans la vue (REQ-07).
    pub count: usize,
    /// Couleur `#rrggbb` d'un parement de façade.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Niveaux décrits par une légende de la vue `key` : le niveau, ou ceux des plans posés sur la
/// feuille, chacun une fois.
fn legend_levels(p: &Project, key: ProjectId) -> Vec<&Level> {
    let ids: Vec<ProjectId> = match p.sheets.iter().find(|s| s.id == key) {
        None => vec![key],
        Some(s) => s
            .viewports
            .iter()
            .filter_map(|vp| match crate::sheet::placed_view(p, vp.view_id) {
                Some(crate::sheet::PlacedView::Plan(v)) => crate::sheet::plan_level(p, v),
                _ => None,
            })
            .collect(),
    };
    p.levels.iter().filter(|l| ids.contains(&l.id)).collect()
}

/// Façades décrites par une légende de la vue `key` : elle-même, ou celles posées sur la feuille.
fn facades(p: &Project, key: ProjectId) -> Vec<&plancraft_model::Elevation> {
    let placed = |id: ProjectId| {
        p.elevations
            .iter()
            .find(|e| e.id == id && e.kind == plancraft_model::ElevationKind::Facade)
    };
    match p.sheets.iter().find(|s| s.id == key) {
        Some(s) => s
            .viewports
            .iter()
            .filter_map(|vp| placed(vp.view_id))
            .collect(),
        None => placed(key).into_iter().collect(),
    }
}

/// Entrées d'une légende de la vue `key`, recalculées depuis les symboles présents (REQ-05,
/// REQ-06) : appareils électriques dans l'ordre du catalogue, puis réseaux d'eau.
pub fn legend_entries(p: &Project, key: ProjectId, legend: &Legend) -> Vec<LegendEntry> {
    let wanted = |c: &str| {
        legend
            .categories
            .as_ref()
            .is_none_or(|cs| cs.iter().any(|x| x == c))
    };
    let mut out = Vec::new();
    let levels = legend_levels(p, key);
    if wanted("electrical") {
        for entry in crate::elec::catalog() {
            let count = levels
                .iter()
                .flat_map(|l| &l.electrical_devices)
                .filter(|d| d.kind == entry.kind)
                .count();
            if count == 0 {
                continue;
            }
            let symbol = serde_json::to_value(entry.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let label = crate::i18n::translate(
                &language(p),
                &format!("elec-kind-{}", symbol.replace('_', "-")),
                &serde_json::Map::new(),
            );
            out.push(LegendEntry {
                category: "electrical".into(),
                symbol,
                label,
                count,
                color: None,
            });
        }
    }
    if wanted("materials") {
        for c in facades(p, key)
            .into_iter()
            .filter_map(|e| {
                Some(crate::elevation::claddings(
                    p,
                    &crate::elevation::drawing(p, e).ok()?,
                ))
            })
            .flatten()
        {
            match out
                .iter_mut()
                .find(|x: &&mut LegendEntry| x.category == "materials" && x.symbol == c.key)
            {
                Some(x) => x.count += 1,
                None => out.push(LegendEntry {
                    category: "materials".into(),
                    symbol: c.key,
                    label: c.label,
                    count: 1,
                    color: Some(c.color),
                }),
            }
        }
    }
    if wanted("plumbing") {
        for (network, symbol) in [
            (PipeNetwork::Cold, "cold"),
            (PipeNetwork::Hot, "hot"),
            (PipeNetwork::Waste, "waste"),
        ] {
            let count = levels
                .iter()
                .flat_map(|l| &l.pipes)
                .filter(|x| x.network == network)
                .count();
            if count > 0 {
                out.push(LegendEntry {
                    category: "plumbing".into(),
                    symbol: symbol.into(),
                    label: crate::i18n::translate(
                        &language(p),
                        &format!("legend-pipe-{symbol}"),
                        &serde_json::Map::new(),
                    ),
                    count,
                    color: None,
                });
            }
        }
    }
    out
}

/// Annotations du projet, pour l'annulation.
fn restore(ws: &Workspace, doc: &str) -> Result<Inverse, CommandError> {
    Ok(Inverse::new(
        AnnotationRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            annotations: ws.doc(doc)?.project.annotations.clone(),
        },
    ))
}

fn check_size(command: &str, size: Option<f64>) -> Result<f64, CommandError> {
    let s = size.unwrap_or(DEFAULT_SIZE_MM);
    if !(0.5..=100.0).contains(&s) {
        return Err(invalid(command, "/size_mm", "entre 0,5 et 100 mm"));
    }
    Ok(s)
}

fn check_text(command: &str, text: &str) -> Result<(), CommandError> {
    if text.trim().is_empty() {
        return Err(invalid(command, "/text", "texte vide"));
    }
    Ok(())
}

fn check_categories(command: &str, cats: &Option<Vec<String>>) -> Result<(), CommandError> {
    for (i, c) in cats.iter().flatten().enumerate() {
        if !LEGEND_CATEGORIES.contains(&c.as_str()) {
            return Err(invalid(
                command,
                &format!("/categories/{i}"),
                "catégorie inconnue",
            ));
        }
    }
    Ok(())
}

// --- annotation.restore ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Annotations des vues à remettre.
    pub annotations: BTreeMap<ProjectId, ViewAnnotations>,
}

/// `annotation.restore` : remet les annotations des vues (annulation des commandes
/// `annotation.*` et `legend.create`).
pub struct AnnotationRestore;
impl CommandInfo for AnnotationRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "annotation.restore";
    const SUMMARY_KEY: &'static str = "annotation-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for AnnotationRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        ws.doc_mut(&input.doc)?.project.annotations = input.annotations;
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

/// Sortie des commandes qui posent ou modifient une annotation.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AnnotationOutput {
    pub annotation_id: ProjectId,
}

// --- annotation.text -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif), identifiant d'élévation, de coupe ou de feuille
    /// (points en mm papier, origine en bas à gauche).
    pub view_id: String,
    /// Point d'accroche (ligne de base de la première ligne), en mm de la vue.
    pub point: [f64; 2],
    /// Texte, plusieurs lignes séparées par `\n` ; champs `{project.name}`, `{level.name}`,
    /// `{date}`.
    pub text: String,
    /// Hauteur des capitales en mm papier (2,5 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    /// Rotation en degrés, sens trigonométrique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation_id: Option<ProjectId>,
}

pub struct AnnotationText;
impl CommandInfo for AnnotationText {
    type Input = TextInput;
    type Output = AnnotationOutput;
    const NAME: &'static str = "annotation.text";
    const SUMMARY_KEY: &'static str = "annotation-text-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "layer_locked",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for AnnotationText {
    fn run(
        &self,
        input: TextInput,
        ws: &mut Workspace,
    ) -> Result<Done<AnnotationOutput>, CommandError> {
        check_text(Self::NAME, &input.text)?;
        let size_mm = check_size(Self::NAME, input.size_mm)?;
        let key = view_key(ws, &input.doc, &input.view_id)?;
        let inverse = restore(ws, &input.doc)?;
        let id = input.annotation_id.unwrap_or_else(|| ws.new_id());
        check_unlocked(ws, &input.doc, LayerCategory::Text, id)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        p.annotations
            .entry(key)
            .or_default()
            .texts
            .push(TextAnnotation {
                id,
                point: input.point,
                text: input.text,
                size_mm,
                align: input.align.unwrap_or_default(),
                rotation_deg: input.rotation_deg.unwrap_or(0.0),
            });
        Ok(Done {
            output: AnnotationOutput { annotation_id: id },
            inverse,
        })
    }

    /// Rejeu déterministe (S26.4) : l'identifiant créé est enregistré dans l'historique.
    fn recorded_input(
        &self,
        input: &serde_json::Value,
        output: &AnnotationOutput,
    ) -> serde_json::Value {
        let mut v = input.clone();
        v["annotation_id"] = serde_json::Value::String(output.annotation_id.to_string());
        v
    }
}

// --- annotation.leader -----------------------------------------------------------------------

/// Point visé par un repère : un point, ou un objet (la pointe suit l'objet).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TargetInput {
    /// Point visé, en mm de la vue ; avec `object_id`, point de l'objet où poser la pointe
    /// (par défaut le centre de son emprise).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Objet visé (vue plan) : mur, ouverture, pièce, appareil…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeaderInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif), identifiant d'élévation, de coupe ou de feuille
    /// (points en mm papier, origine en bas à gauche).
    pub view_id: String,
    pub target: TargetInput,
    /// Point du texte, en mm de la vue.
    pub text_point: [f64; 2],
    pub text: String,
    /// Hauteur des capitales en mm papier (2,5 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation_id: Option<ProjectId>,
}

/// Point visé d'un repère à partir de l'entrée.
fn leader_target(
    command: &str,
    p: &Project,
    t: &TargetInput,
    path: &str,
) -> Result<LeaderTarget, CommandError> {
    match (t.object_id, t.point) {
        (Some(id), point) => {
            let o = crate::describe::find_object(p, id).ok_or_else(|| {
                CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("{path}/object_id"))
            })?;
            let c = [(o.bbox[0] + o.bbox[2]) / 2.0, (o.bbox[1] + o.bbox[3]) / 2.0];
            let at = point.unwrap_or(c);
            Ok(LeaderTarget {
                point: at,
                object_id: Some(id),
                offset: [at[0] - c[0], at[1] - c[1]],
            })
        }
        (None, Some(point)) => Ok(LeaderTarget {
            point,
            object_id: None,
            offset: [0.0, 0.0],
        }),
        (None, None) => Err(invalid(command, path, "point ou objet visé attendu")),
    }
}

pub struct AnnotationLeader;
impl CommandInfo for AnnotationLeader {
    type Input = LeaderInput;
    type Output = AnnotationOutput;
    const NAME: &'static str = "annotation.leader";
    const SUMMARY_KEY: &'static str = "annotation-leader-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "object_not_found",
        "layer_locked",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for AnnotationLeader {
    fn run(
        &self,
        input: LeaderInput,
        ws: &mut Workspace,
    ) -> Result<Done<AnnotationOutput>, CommandError> {
        check_text(Self::NAME, &input.text)?;
        let size_mm = check_size(Self::NAME, input.size_mm)?;
        let key = view_key(ws, &input.doc, &input.view_id)?;
        let target = leader_target(
            Self::NAME,
            &ws.doc(&input.doc)?.project,
            &input.target,
            "/target",
        )?;
        let inverse = restore(ws, &input.doc)?;
        let id = input.annotation_id.unwrap_or_else(|| ws.new_id());
        check_unlocked(ws, &input.doc, LayerCategory::Text, id)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        p.annotations
            .entry(key)
            .or_default()
            .leaders
            .push(LeaderAnnotation {
                id,
                target,
                text_point: input.text_point,
                text: input.text,
                size_mm,
            });
        Ok(Done {
            output: AnnotationOutput { annotation_id: id },
            inverse,
        })
    }

    /// Rejeu déterministe (S26.4) : l'identifiant créé est enregistré dans l'historique.
    fn recorded_input(
        &self,
        input: &serde_json::Value,
        output: &AnnotationOutput,
    ) -> serde_json::Value {
        let mut v = input.clone();
        v["annotation_id"] = serde_json::Value::String(output.annotation_id.to_string());
        v
    }
}

// --- legend.create ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LegendInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif), identifiant d'élévation, de coupe ou de feuille
    /// (points en mm papier, origine en bas à gauche).
    pub view_id: String,
    /// Coin haut gauche de la légende, en mm de la vue.
    pub point: [f64; 2],
    /// Nombre d'occurrences de chaque symbole.
    #[serde(default)]
    pub count: bool,
    /// Catégories retenues (`electrical`, `plumbing`, `materials`) ; absentes : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<String>>,
    /// Hauteur des capitales en mm papier (2,5 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LegendOutput {
    pub legend_id: ProjectId,
    /// Entrées au moment de la création ; elles suivent ensuite les symboles de la vue.
    pub entries: Vec<LegendEntry>,
}

pub struct LegendCreate;
impl CommandInfo for LegendCreate {
    type Input = LegendInput;
    type Output = LegendOutput;
    const NAME: &'static str = "legend.create";
    const SUMMARY_KEY: &'static str = "legend-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "layer_locked",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for LegendCreate {
    fn run(
        &self,
        input: LegendInput,
        ws: &mut Workspace,
    ) -> Result<Done<LegendOutput>, CommandError> {
        let size_mm = check_size(Self::NAME, input.size_mm)?;
        check_categories(Self::NAME, &input.categories)?;
        let key = view_key(ws, &input.doc, &input.view_id)?;
        let inverse = restore(ws, &input.doc)?;
        let id = input.legend_id.unwrap_or_else(|| ws.new_id());
        check_unlocked(ws, &input.doc, LayerCategory::Text, id)?;
        let legend = Legend {
            id,
            point: input.point,
            count: input.count,
            categories: input.categories,
            size_mm,
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let entries = legend_entries(p, key, &legend);
        p.annotations.entry(key).or_default().legends.push(legend);
        Ok(Done {
            output: LegendOutput {
                legend_id: id,
                entries,
            },
            inverse,
        })
    }

    /// Rejeu déterministe (S26.4) : l'identifiant créé est enregistré dans l'historique.
    fn recorded_input(
        &self,
        input: &serde_json::Value,
        output: &LegendOutput,
    ) -> serde_json::Value {
        let mut v = input.clone();
        v["legend_id"] = serde_json::Value::String(output.legend_id.to_string());
        v
    }
}

// --- annotation.update -----------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Texte, repère ou légende.
    pub annotation_id: ProjectId,
    /// Point du texte ou coin de la légende.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Texte ou repère.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    /// Texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    /// Texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Repère : point du texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_point: Option<[f64; 2]>,
    /// Repère : nouveau point visé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetInput>,
    /// Légende.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<bool>,
    /// Légende ; liste vide : toutes les catégories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<String>>,
}

pub struct AnnotationUpdate;
impl CommandInfo for AnnotationUpdate {
    type Input = UpdateInput;
    type Output = AnnotationOutput;
    const NAME: &'static str = "annotation.update";
    const SUMMARY_KEY: &'static str = "annotation-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "annotation_not_found",
        "object_not_found",
        "layer_locked",
        "invalid_input",
    ];
}

/// Refus d'un champ qui ne s'applique pas à cette sorte d'annotation.
fn not_for(field: &str, kind: &str) -> CommandError {
    invalid(
        AnnotationUpdate::NAME,
        &format!("/{field}"),
        &format!("sans objet pour {kind}"),
    )
}

impl Mutation<Workspace> for AnnotationUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<AnnotationOutput>, CommandError> {
        const N: &str = AnnotationUpdate::NAME;
        if let Some(t) = &input.text {
            check_text(N, t)?;
        }
        if input.size_mm.is_some() {
            check_size(N, input.size_mm)?;
        }
        check_categories(N, &input.categories)?;
        let inverse = restore(ws, &input.doc)?;
        let id = input.annotation_id;
        let target = match &input.target {
            Some(t) => Some(leader_target(
                N,
                &ws.doc(&input.doc)?.project,
                t,
                "/target",
            )?),
            None => None,
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut found = false;
        for va in p.annotations.values_mut() {
            if let Some(t) = va.texts.iter_mut().find(|t| t.id == id) {
                for (set, field) in [
                    (input.text_point.is_some(), "text_point"),
                    (input.target.is_some(), "target"),
                    (input.count.is_some(), "count"),
                    (input.categories.is_some(), "categories"),
                ] {
                    if set {
                        return Err(not_for(field, "un texte"));
                    }
                }
                if let Some(v) = input.point {
                    t.point = v;
                }
                if let Some(v) = &input.text {
                    t.text = v.clone();
                }
                if let Some(v) = input.size_mm {
                    t.size_mm = v;
                }
                if let Some(v) = input.align {
                    t.align = v;
                }
                if let Some(v) = input.rotation_deg {
                    t.rotation_deg = v;
                }
                found = true;
            } else if let Some(l) = va.leaders.iter_mut().find(|l| l.id == id) {
                for (set, field) in [
                    (input.point.is_some(), "point"),
                    (input.align.is_some(), "align"),
                    (input.rotation_deg.is_some(), "rotation_deg"),
                    (input.count.is_some(), "count"),
                    (input.categories.is_some(), "categories"),
                ] {
                    if set {
                        return Err(not_for(field, "un repère"));
                    }
                }
                if let Some(v) = input.text_point {
                    l.text_point = v;
                }
                if let Some(v) = &input.text {
                    l.text = v.clone();
                }
                if let Some(v) = input.size_mm {
                    l.size_mm = v;
                }
                if let Some(v) = target.clone() {
                    l.target = v;
                }
                found = true;
            } else if let Some(g) = va.legends.iter_mut().find(|g| g.id == id) {
                for (set, field) in [
                    (input.text.is_some(), "text"),
                    (input.align.is_some(), "align"),
                    (input.rotation_deg.is_some(), "rotation_deg"),
                    (input.text_point.is_some(), "text_point"),
                    (input.target.is_some(), "target"),
                ] {
                    if set {
                        return Err(not_for(field, "une légende"));
                    }
                }
                if let Some(v) = input.point {
                    g.point = v;
                }
                if let Some(v) = input.size_mm {
                    g.size_mm = v;
                }
                if let Some(v) = input.count {
                    g.count = v;
                }
                if let Some(v) = &input.categories {
                    g.categories = (!v.is_empty()).then(|| v.clone());
                }
                found = true;
            }
            if found {
                break;
            }
        }
        if !found {
            return Err(annotation_not_found(id));
        }
        check_unlocked(ws, &input.doc, LayerCategory::Text, id)?;
        Ok(Done {
            output: AnnotationOutput { annotation_id: id },
            inverse,
        })
    }
}

// --- annotation.delete -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Texte, repère ou légende.
    pub annotation_id: ProjectId,
}

pub struct AnnotationDelete;
impl CommandInfo for AnnotationDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "annotation.delete";
    const SUMMARY_KEY: &'static str = "annotation-delete-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "annotation_not_found", "layer_locked"];
}
impl Mutation<Workspace> for AnnotationDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        let id = input.annotation_id;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut found = false;
        for va in p.annotations.values_mut() {
            let n = va.texts.len() + va.leaders.len() + va.legends.len();
            va.texts.retain(|t| t.id != id);
            va.leaders.retain(|l| l.id != id);
            va.legends.retain(|g| g.id != id);
            found |= va.texts.len() + va.leaders.len() + va.legends.len() != n;
        }
        if !found {
            return Err(annotation_not_found(id));
        }
        p.annotations.retain(|_, va| !va.is_empty());
        check_unlocked(ws, &input.doc, LayerCategory::Text, id)?;
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- annotation.list -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif), identifiant d'élévation ou de coupe ; absente :
    /// toutes les vues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<String>,
}

/// Annotation telle qu'affichée.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedAnnotation {
    pub annotation_id: ProjectId,
    /// `text`, `leader` ou `legend`.
    pub kind: String,
    /// Niveau, élévation ou coupe où elle est rangée.
    pub view_key: ProjectId,
    /// Point du texte, ou coin de la légende.
    pub point: [f64; 2],
    /// Texte saisi (champs non remplacés).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Texte affiché, champs remplacés.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    pub size_mm: f64,
    /// Repère : pointe de la flèche, sur l'objet visé s'il existe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tip: Option<[f64; 2]>,
    /// Repère : objet visé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
    /// Légende : entrées courantes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<LegendEntry>>,
    /// Légende : comptage affiché.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub annotations: Vec<ListedAnnotation>,
}

pub struct AnnotationList;
impl CommandInfo for AnnotationList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "annotation.list";
    const SUMMARY_KEY: &'static str = "annotation-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Query<Workspace> for AnnotationList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let only = match &input.view_id {
            Some(v) => Some(view_key(ws, &input.doc, v)?),
            None => None,
        };
        let p = &ws.doc(&input.doc)?.project;
        let mut out = Vec::new();
        for (key, va) in &p.annotations {
            if only.is_some_and(|o| o != *key) {
                continue;
            }
            let base = |id, kind: &str, point, size_mm| ListedAnnotation {
                annotation_id: id,
                kind: kind.into(),
                view_key: *key,
                point,
                text: None,
                display: None,
                size_mm,
                tip: None,
                object_id: None,
                entries: None,
                count: None,
            };
            for t in &va.texts {
                out.push(ListedAnnotation {
                    text: Some(t.text.clone()),
                    display: Some(resolve_text(p, *key, &t.text)),
                    ..base(t.id, "text", t.point, t.size_mm)
                });
            }
            for l in &va.leaders {
                out.push(ListedAnnotation {
                    text: Some(l.text.clone()),
                    display: Some(resolve_text(p, *key, &l.text)),
                    tip: Some(leader_tip(p, &l.target)),
                    object_id: l.target.object_id,
                    ..base(l.id, "leader", l.text_point, l.size_mm)
                });
            }
            for g in &va.legends {
                out.push(ListedAnnotation {
                    entries: Some(legend_entries(p, *key, g)),
                    count: Some(g.count),
                    ..base(g.id, "legend", g.point, g.size_mm)
                });
            }
        }
        Ok(ListOutput { annotations: out })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(AnnotationRestore)?;
    reg.register_mutation(AnnotationText)?;
    reg.register_mutation(AnnotationLeader)?;
    reg.register_mutation(LegendCreate)?;
    reg.register_mutation(AnnotationUpdate)?;
    reg.register_mutation(AnnotationDelete)?;
    reg.register_query(AnnotationList)
}
