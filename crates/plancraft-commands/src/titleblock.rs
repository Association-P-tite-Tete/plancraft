//! Cartouches des feuilles (S11.2) : modèles fournis, champs remplis depuis le projet, champs
//! libres et tableau des indices.
//!
//! Un modèle est une donnée (`data/titleblocks/<id>.json`) : sa taille en mm papier et ses
//! zones, chacune liée à un champ. Les champs automatiques (société, logo, client, adresse du
//! chantier, projet, titre et numéro de feuille, échelle, date, indice) sont lus dans le projet
//! à chaque lecture (REQ-07) ; seuls le choix du modèle et les champs libres sont stockés sur la
//! feuille. Les libellés sont traduits dans la langue du projet (REQ-09).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use plancraft_model::{
    Project, ProjectId, Revision, RevisionScheme, RevisionTable, Sheet, SheetTitleblock,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Workspace;
use crate::sheet::{find, placement, restore, sheet_not_found};
use crate::{CommandError, CommandInfo, Done, Mutation, Query, Registry};

/// Champs remplis depuis le projet (REQ-03).
pub const AUTO_FIELDS: [&str; 10] = [
    "company",
    "logo",
    "client",
    "site_address",
    "project",
    "sheet_title",
    "sheet_number",
    "scale",
    "date",
    "revision",
];

/// Au-delà de ce nombre d'échelles, le cartouche écrit « Échelles multiples » (REQ-04).
pub const MAX_LISTED_SCALES: usize = 3;

const BUILTIN: &[&str] = &[
    include_str!("../../../data/titleblocks/compact.json"),
    include_str!("../../../data/titleblocks/column.json"),
];

fn default_text() -> f64 {
    3.0
}

/// Zone d'un modèle : un champ dans un rectangle.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    /// Champ affiché (automatique ou libre).
    pub field: String,
    /// Rectangle `[x, y, largeur, hauteur]` en mm, depuis le coin bas gauche du cartouche.
    pub rect: [f64; 4],
    /// Hauteur du texte de la valeur, en mm papier.
    #[serde(default = "default_text")]
    pub text_mm: f64,
}

/// Modèle de cartouche.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub id: String,
    /// Taille `[largeur, hauteur]` en mm papier.
    pub size_mm: [f64; 2],
    pub zones: Vec<Zone>,
    /// Champs libres, remplis par `titleblock.set_fields`.
    #[serde(default)]
    pub free_fields: Vec<String>,
}

impl Template {
    /// Noms des champs du modèle, dans l'ordre des zones.
    pub fn fields(&self) -> Vec<String> {
        self.zones.iter().map(|z| z.field.clone()).collect()
    }

    pub fn is_free(&self, field: &str) -> bool {
        self.free_fields.iter().any(|f| f == field)
    }
}

/// Modèles fournis (REQ-01).
pub fn templates() -> &'static [Template] {
    static T: OnceLock<Vec<Template>> = OnceLock::new();
    T.get_or_init(|| {
        BUILTIN
            .iter()
            .map(|s| serde_json::from_str(s).expect("modèle de cartouche valide"))
            .collect()
    })
}

pub fn template(id: &str) -> Option<&'static Template> {
    templates().iter().find(|t| t.id == id)
}

fn tr(lang: &str, key: &str) -> String {
    crate::i18n::translate(lang, key, &Map::new())
}

/// Libellé d'un champ dans la langue du projet (REQ-09).
pub fn field_label(lang: &str, field: &str) -> String {
    tr(
        lang,
        &format!("titleblock-field-{}", field.replace('_', "-")),
    )
}

/// Nom d'un modèle dans la langue du projet.
pub fn template_name(lang: &str, id: &str) -> String {
    tr(lang, &format!("titleblock-builtin-{id}"))
}

/// Indice de rang `n` (à partir de 0) : `A`… `Z`, `AA`, `AB`…
pub fn revision_index(n: usize) -> String {
    RevisionScheme::Letters.index(n)
}

/// Échelles des fenêtres de la feuille, dénominateurs croissants sans doublon.
pub fn scales(p: &Project, sheet: &Sheet) -> Vec<u32> {
    let mut s: Vec<u32> = sheet
        .viewports
        .iter()
        .filter_map(|vp| placement(p, vp).map(|(pl, _, _)| pl.scale))
        .collect();
    s.sort_unstable();
    s.dedup();
    s
}

fn scale_text(p: &Project, sheet: &Sheet) -> String {
    let s = scales(p, sheet);
    if s.len() > MAX_LISTED_SCALES {
        return tr(&p.language, "titleblock-scales-multiple");
    }
    s.iter()
        .map(|d| format!("1:{d}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn address_text(a: &plancraft_model::Address) -> String {
    let town = [a.postal_code.as_deref(), a.city.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    a.lines
        .iter()
        .map(String::as_str)
        .chain((!town.is_empty()).then_some(town.as_str()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Valeur d'un champ automatique de la feuille de rang `index` (REQ-03, REQ-07, REQ-08).
fn auto_value(p: &Project, index: usize, field: &str) -> String {
    let sheet = &p.sheets[index];
    let designer = p.info.designer.as_ref();
    match field {
        "company" => designer
            .and_then(|d| d.company_name.clone())
            .unwrap_or_default(),
        "logo" => designer
            .and_then(|d| d.logo_asset_id.clone())
            .filter(|id| p.assets.contains_key(id))
            .unwrap_or_default(),
        "client" => p
            .info
            .client
            .as_ref()
            .and_then(|c| c.name.clone())
            .unwrap_or_default(),
        "site_address" => p
            .info
            .site_address
            .as_ref()
            .map(address_text)
            .unwrap_or_default(),
        "project" => p.name.clone(),
        "sheet_title" => sheet.name.clone(),
        "sheet_number" => format!("{}/{}", index + 1, p.sheets.len()),
        "scale" => scale_text(p, sheet),
        // Date de l'indice en cours, sinon jour de la dernière modification du projet.
        "date" => sheet.revisions.last().map_or_else(
            || p.modified_at.0.chars().take(10).collect(),
            |r| r.date.clone(),
        ),
        "revision" => sheet
            .revisions
            .last()
            .map(|r| r.index.clone())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// Champ résolu d'un cartouche.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct FieldValue {
    pub name: String,
    /// Libellé dans la langue du projet.
    pub label: String,
    /// Valeur affichée ; pour `logo`, identifiant de la ressource image (vide : zone vide).
    pub value: String,
    /// Champ libre (rempli par `titleblock.set_fields`).
    pub free: bool,
}

/// Cartouche d'une feuille tel qu'il est dessiné.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ResolvedTitleblock {
    pub titleblock_id: String,
    pub fields: Vec<FieldValue>,
    /// Mention portée par le cartouche dans la langue du projet : « aucune conformité
    /// réglementaire vérifiée » pour un projet sans pays (S23.3/REQ-04).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
}

/// Mention des documents d'un projet sans pays (S23.3/REQ-04), dans la langue du projet.
pub fn regulatory_notice(p: &Project) -> Option<String> {
    plancraft_rules::is_no_jurisdiction(&p.locale.jurisdiction)
        .then(|| tr(&p.language, "titleblock-no-regulatory-check"))
}

/// Cartouche de la feuille de rang `index`, champs lus dans le projet ; aucun si la feuille n'a
/// pas de cartouche ou si son modèle n'existe plus.
pub fn resolve(p: &Project, index: usize) -> Option<(&'static Template, ResolvedTitleblock)> {
    let tb = p.sheets.get(index)?.titleblock.as_ref()?;
    let t = template(&tb.template_id)?;
    let fields = t
        .zones
        .iter()
        .map(|z| {
            let free = t.is_free(&z.field);
            FieldValue {
                name: z.field.clone(),
                label: field_label(&p.language, &z.field),
                value: if free {
                    tb.fields.get(&z.field).cloned().unwrap_or_default()
                } else {
                    auto_value(p, index, &z.field)
                },
                free,
            }
        })
        .collect();
    Some((
        t,
        ResolvedTitleblock {
            titleblock_id: t.id.clone(),
            fields,
            notice: regulatory_notice(p),
        },
    ))
}

fn titleblock_not_found(id: &str) -> CommandError {
    CommandError::new("titleblock_not_found")
        .param("titleblock_id", id.to_owned())
        .at("/titleblock_id")
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

// --- titleblock.list -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedTemplate {
    pub titleblock_id: String,
    /// Nom dans la langue du projet.
    pub name: String,
    /// Champs du modèle, dans l'ordre des zones.
    pub fields: Vec<String>,
    /// Champs libres parmi eux.
    pub free_fields: Vec<String>,
    /// Taille `[largeur, hauteur]` en mm papier.
    pub size_mm: [f64; 2],
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub titleblocks: Vec<ListedTemplate>,
}

/// `titleblock.list` : modèles de cartouche fournis.
pub struct TitleblockList;
impl CommandInfo for TitleblockList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "titleblock.list";
    const SUMMARY_KEY: &'static str = "titleblock-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for TitleblockList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(ListOutput {
            titleblocks: templates()
                .iter()
                .map(|t| ListedTemplate {
                    titleblock_id: t.id.clone(),
                    name: template_name(&p.language, &t.id),
                    fields: t.fields(),
                    free_fields: t.free_fields.clone(),
                    size_mm: t.size_mm,
                })
                .collect(),
        })
    }
}

// --- titleblock.apply ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyInput {
    /// Document visé.
    pub doc: String,
    /// Modèle de cartouche (`titleblock.list`).
    pub titleblock_id: String,
    /// Feuilles qui reçoivent le cartouche.
    #[schemars(length(min = 1))]
    pub sheet_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ApplyOutput {
    /// Nombre de feuilles qui portent le cartouche.
    pub count: usize,
}

/// `titleblock.apply` : pose un modèle de cartouche sur des feuilles (REQ-02). Les champs libres
/// déjà remplis que le modèle connaît sont gardés.
pub struct TitleblockApply;
impl CommandInfo for TitleblockApply {
    type Input = ApplyInput;
    type Output = ApplyOutput;
    const NAME: &'static str = "titleblock.apply";
    const SUMMARY_KEY: &'static str = "titleblock-apply-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "titleblock_not_found", "sheet_not_found"];
}
impl Mutation<Workspace> for TitleblockApply {
    fn run(
        &self,
        input: ApplyInput,
        ws: &mut Workspace,
    ) -> Result<Done<ApplyOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let t = template(&input.titleblock_id)
            .ok_or_else(|| titleblock_not_found(&input.titleblock_id))?;
        for (i, id) in input.sheet_ids.iter().enumerate() {
            find(p, *id).map_err(|_| sheet_not_found(*id).at(format!("/sheet_ids/{i}")))?;
        }
        let before = p.sheets.clone();
        let mut count = 0;
        for s in p
            .sheets
            .iter_mut()
            .filter(|s| input.sheet_ids.contains(&s.id))
        {
            let fields: BTreeMap<String, String> = s
                .titleblock
                .take()
                .map(|tb| tb.fields)
                .unwrap_or_default()
                .into_iter()
                .filter(|(k, _)| t.is_free(k))
                .collect();
            s.titleblock = Some(SheetTitleblock {
                template_id: t.id.clone(),
                fields,
            });
            count += 1;
        }
        Ok(Done {
            output: ApplyOutput { count },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- titleblock.set_fields -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetFieldsInput {
    /// Document visé.
    pub doc: String,
    /// Feuille visée (elle doit porter un cartouche).
    pub sheet_id: ProjectId,
    /// Valeurs des champs libres, par nom ; une valeur vide efface le champ.
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SheetOutput {
    pub sheet_id: ProjectId,
}

/// `titleblock.set_fields` : remplit les champs libres du cartouche d'une feuille (REQ-05).
pub struct TitleblockSetFields;
impl CommandInfo for TitleblockSetFields {
    type Input = SetFieldsInput;
    type Output = SheetOutput;
    const NAME: &'static str = "titleblock.set_fields";
    const SUMMARY_KEY: &'static str = "titleblock-set-fields-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "sheet_not_found", "unknown_field"];
}
impl Mutation<Workspace> for TitleblockSetFields {
    fn run(
        &self,
        input: SetFieldsInput,
        ws: &mut Workspace,
    ) -> Result<Done<SheetOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let sheet = find(p, input.sheet_id)?;
        let t = sheet
            .titleblock
            .as_ref()
            .and_then(|tb| template(&tb.template_id));
        for name in input.fields.keys() {
            if !t.is_some_and(|t| t.is_free(name)) {
                return Err(CommandError::new("unknown_field")
                    .param("field", name.clone())
                    .at(format!("/fields/{name}")));
            }
        }
        let before = p.sheets.clone();
        let s = p
            .sheets
            .iter_mut()
            .find(|s| s.id == input.sheet_id)
            .expect("feuille trouvée");
        let tb = s.titleblock.as_mut().expect("cartouche vérifié");
        for (k, v) in input.fields {
            let v = v.trim().to_owned();
            if v.is_empty() {
                tb.fields.remove(&k);
            } else {
                tb.fields.insert(k, v);
            }
        }
        Ok(Done {
            output: SheetOutput {
                sheet_id: input.sheet_id,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- sheet.revision.add ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RevisionAddInput {
    /// Document visé.
    pub doc: String,
    /// Feuilles qui reçoivent l'indice (S11.8/REQ-05).
    #[schemars(length(min = 1))]
    pub sheet_ids: Vec<ProjectId>,
    /// Objet de la modification ; vide : `revision_description_required`.
    pub description: String,
    /// Auteur de la modification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Date `AAAA-MM-JJ` ; par défaut aujourd'hui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Suite des indices (`letters` : A, B… ; `numbers` : 01, 02…), retenue pour les feuilles
    /// qui n'ont encore aucun indice (S11.8/REQ-02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<RevisionScheme>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AddedRevision {
    pub sheet_id: ProjectId,
    /// Indice ajouté (`A`, `B`… ou `01`, `02`…).
    pub index: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RevisionAddOutput {
    /// Indice ajouté à chaque feuille, dans l'ordre de `sheet_ids`.
    pub revisions: Vec<AddedRevision>,
    /// Date des indices.
    pub date: String,
}

fn valid_date(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && matches!(d[5..7].parse::<u8>(), Ok(1..=12))
        && matches!(d[8..10].parse::<u8>(), Ok(1..=31))
}

/// `sheet.revision.add` : ajoute un indice daté à une ou plusieurs feuilles (S11.2/REQ-06,
/// S11.8/REQ-01, REQ-02, REQ-05). Chaque feuille suit sa propre suite.
pub struct SheetRevisionAdd;
impl CommandInfo for SheetRevisionAdd {
    type Input = RevisionAddInput;
    type Output = RevisionAddOutput;
    const NAME: &'static str = "sheet.revision.add";
    const SUMMARY_KEY: &'static str = "sheet-revision-add-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "sheet_not_found",
        "revision_description_required",
        "revision_scheme_locked",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for SheetRevisionAdd {
    fn run(
        &self,
        input: RevisionAddInput,
        ws: &mut Workspace,
    ) -> Result<Done<RevisionAddOutput>, CommandError> {
        let description = input.description.trim().to_owned();
        if description.is_empty() {
            return Err(CommandError::new("revision_description_required").at("/description"));
        }
        let today: String = ws.now().0.chars().take(10).collect();
        let date = input.date.clone().unwrap_or(today);
        if !valid_date(&date) {
            return Err(invalid(Self::NAME, "/date", "date AAAA-MM-JJ attendue"));
        }
        let author = input
            .author
            .as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .map(str::to_owned);
        let p = &mut ws.doc_mut(&input.doc)?.project;
        for (i, id) in input.sheet_ids.iter().enumerate() {
            let s = find(p, *id).map_err(|_| sheet_not_found(*id).at(format!("/sheet_ids/{i}")))?;
            if let Some(scheme) = input.scheme {
                if !s.revisions.is_empty() && s.revision_scheme != scheme {
                    return Err(CommandError::new("revision_scheme_locked")
                        .param("sheet_id", id.to_string())
                        .at("/scheme"));
                }
            }
        }
        let before = p.sheets.clone();
        let mut revisions = Vec::new();
        for id in &input.sheet_ids {
            let s = p
                .sheets
                .iter_mut()
                .find(|s| s.id == *id)
                .expect("feuille trouvée");
            if s.revisions.is_empty() {
                if let Some(scheme) = input.scheme {
                    s.revision_scheme = scheme;
                }
            }
            if revisions.iter().any(|r: &AddedRevision| r.sheet_id == *id) {
                continue;
            }
            let index = s.revision_scheme.index(s.revisions.len());
            s.revisions.push(Revision {
                index: index.clone(),
                date: date.clone(),
                description: description.clone(),
                author: author.clone(),
            });
            revisions.push(AddedRevision {
                sheet_id: *id,
                index,
            });
        }
        Ok(Done {
            output: RevisionAddOutput { revisions, date },
            inverse: restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &RevisionAddOutput) -> Value {
        // Rejeu : la date du jour est figée.
        let mut v = input.clone();
        v["date"] = output.date.clone().into();
        v
    }
}

// --- sheet.revision.list ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RevisionListInput {
    /// Document visé.
    pub doc: String,
    /// Feuille visée.
    pub sheet_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RevisionListOutput {
    /// Indices du plus ancien au plus récent.
    pub revisions: Vec<Revision>,
    /// Suite des indices de la feuille.
    pub scheme: RevisionScheme,
    /// Dernier indice, affiché par le cartouche ; aucun sans révision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
}

/// `sheet.revision.list` : historique des indices d'une feuille (S11.8/REQ-06).
pub struct SheetRevisionList;
impl CommandInfo for SheetRevisionList {
    type Input = RevisionListInput;
    type Output = RevisionListOutput;
    const NAME: &'static str = "sheet.revision.list";
    const SUMMARY_KEY: &'static str = "sheet-revision-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "sheet_not_found"];
}
impl Query<Workspace> for SheetRevisionList {
    fn run(
        &self,
        input: RevisionListInput,
        ws: &Workspace,
    ) -> Result<RevisionListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let s = find(p, input.sheet_id)?;
        Ok(RevisionListOutput {
            revisions: s.revisions.clone(),
            scheme: s.revision_scheme,
            current: s.revisions.last().map(|r| r.index.clone()),
        })
    }
}

// --- revision_table.place --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TablePlaceInput {
    /// Document visé.
    pub doc: String,
    /// Feuille visée.
    pub sheet_id: ProjectId,
    /// Coin haut gauche de la table sur la feuille, en mm.
    pub position: [f64; 2],
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TablePlaceOutput {
    pub table_id: ProjectId,
}

/// `revision_table.place` : pose sur la feuille la table des indices, du plus récent au plus
/// ancien (S11.8/REQ-04). Une feuille qui porte une table posée ne dessine plus le tableau au-dessus
/// du cartouche.
pub struct RevisionTablePlace;
impl CommandInfo for RevisionTablePlace {
    type Input = TablePlaceInput;
    type Output = TablePlaceOutput;
    const NAME: &'static str = "revision_table.place";
    const SUMMARY_KEY: &'static str = "revision-table-place-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "sheet_not_found", "invalid_input"];
}
impl Mutation<Workspace> for RevisionTablePlace {
    fn run(
        &self,
        input: TablePlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<TablePlaceOutput>, CommandError> {
        ws.doc(&input.doc)?;
        let id = input.table_id.unwrap_or_else(|| ws.new_id());
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.sheet_id)?;
        if p.sheets
            .iter()
            .any(|s| s.revision_tables.iter().any(|t| t.id == id))
        {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("reason", "id_taken")
                .at("/table_id"));
        }
        let before = p.sheets.clone();
        p.sheets
            .iter_mut()
            .find(|s| s.id == input.sheet_id)
            .expect("feuille trouvée")
            .revision_tables
            .push(RevisionTable {
                id,
                position_mm: input.position,
            });
        Ok(Done {
            output: TablePlaceOutput { table_id: id },
            inverse: restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &TablePlaceOutput) -> Value {
        let mut v = input.clone();
        v["table_id"] = output.table_id.to_string().into();
        v
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(TitleblockList)?;
    reg.register_mutation(TitleblockApply)?;
    reg.register_mutation(TitleblockSetFields)?;
    reg.register_mutation(SheetRevisionAdd)?;
    reg.register_query(SheetRevisionList)?;
    reg.register_mutation(RevisionTablePlace)
}
