//! Gabarits de projet et fiche du projet (S01.6) : `template.list`, `template.save`,
//! `project.set_info`, et la création d'un projet depuis un gabarit (`project.new`).
//!
//! Gabarits fournis : construits par le code (`maison-individuelle`). Gabarits de l'utilisateur :
//! archives `.plancraft` du stockage de l'application, sous `templates/<id>.plancraft` ; le nom
//! du gabarit est le nom de son projet.

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_model::{
    derived_id, read_archive, write_archive, Address, Client, Designer, Level, LevelKind, Project,
    ProjectId, Slab, DEFAULT_FLOOR_THICKNESS,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::{Nothing, APPLICATION};
use crate::project::{Document, Workspace};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry, Session};

/// Dossier des gabarits de l'utilisateur dans le stockage de l'application.
pub const TEMPLATES_DIR: &str = "templates";

/// Gabarit fourni « Maison individuelle » (identifiant stable).
pub const HOUSE: &str = "maison-individuelle";

/// Gabarits fournis : identifiant et nom affiché selon la langue.
fn builtin_templates(language: &str) -> Vec<(&'static str, &'static str)> {
    let fr = language.starts_with("fr");
    vec![(
        HOUSE,
        if fr {
            "Maison individuelle"
        } else {
            "Detached house"
        },
    )]
}

/// Projet du gabarit fourni « Maison individuelle » : rez-de-chaussée et étage, calques par
/// défaut, bibliothèques du pays.
fn house(base: Project) -> Project {
    let mut p = base;
    let rdc = &p.levels[0];
    let id = derived_id(p.id, 1, b"template-level");
    let level = Level {
        id,
        name: "R+1".to_owned(),
        kind: LevelKind::Storey,
        elevation: rdc.elevation + rdc.storey_height,
        storey_height: rdc.storey_height,
        floor_thickness: DEFAULT_FLOOR_THICKNESS,
        walls: Vec::new(),
        rooms: Vec::new(),
        room_counter: 0,
        slabs: vec![Slab::for_level(id)],
        slab_openings: Vec::new(),
        stairs: Vec::new(),
        electrical_devices: Vec::new(),
        objects: Vec::new(),
        underlays: Vec::new(),
        guides: Vec::new(),
        takeoff_shapes: Vec::new(),
        pipes: Vec::new(),
        cabinets: Vec::new(),
        roofs: Vec::new(),
        railings: Vec::new(),
        roof_attachments: Vec::new(),
        sketch_blocks: Vec::new(),
        worktops: Vec::new(),
        appliances: Vec::new(),
        floor_layouts: Vec::new(),
        wall_finish_zones: Vec::new(),
        drop_ceilings: Vec::new(),
        boxings: Vec::new(),
        hvac: Vec::new(),
    };
    p.levels.push(level);
    p
}

fn template_key(id: &str) -> String {
    format!("{TEMPLATES_DIR}/{id}.plancraft")
}

pub fn template_not_found(id: &str) -> CommandError {
    CommandError::new("template_not_found")
        .param("template_id", id.to_owned())
        .at("/template_id")
}

/// Gabarits de l'utilisateur : (identifiant, nom). Un stockage absent ou illisible n'en donne
/// aucun.
fn user_templates(ws: &Workspace) -> Vec<(String, String)> {
    let Ok(entries) = ws.env().data_list(TEMPLATES_DIR) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter_map(|(key, _)| {
            let id = key
                .rsplit('/')
                .next()?
                .strip_suffix(".plancraft")?
                .to_owned();
            let bytes = ws.env().data_read(&key).ok()?;
            let opened = read_archive(&bytes).ok()?;
            Some((id, opened.project.name))
        })
        .collect()
}

/// Octets des ressources, par empreinte.
pub type Assets = BTreeMap<String, Arc<Vec<u8>>>;

/// Projet de départ d'un gabarit, avec ses ressources, pour `project.new`.
pub(crate) fn instantiate(
    ws: &Workspace,
    template_id: &str,
    base: Project,
) -> Result<(Project, Assets), CommandError> {
    if template_id == HOUSE {
        return Ok((house(base), BTreeMap::new()));
    }
    let valid = ProjectId::parse_str(template_id).is_ok();
    let bytes = valid
        .then(|| ws.env().data_read(&template_key(template_id)).ok())
        .flatten()
        .ok_or_else(|| template_not_found(template_id))?;
    let opened = read_archive(&bytes).map_err(|_| template_not_found(template_id))?;
    let t = opened.project;
    let p = Project {
        schema_version: base.schema_version,
        id: base.id,
        name: base.name,
        country: t.country,
        language: t.language,
        created_at: base.created_at,
        modified_at: base.modified_at,
        // Copiés du gabarit (REQ-02) : niveaux, calques, préférences, fiche concepteur.
        display_units: t.display_units,
        locale: t.locale,
        preferences: t.preferences,
        wall_types: t.wall_types,
        floor_types: t.floor_types,
        levels: t.levels,
        // Fiche du gabarit ; la date de référence réglementaire repart du jour de création
        // (S18.9/REQ-02), le profil est gardé.
        info: plancraft_model::ProjectInfo {
            regulatory: plancraft_model::Regulatory {
                reference_date: None,
                ..t.info.regulatory.clone()
            },
            ..t.info
        },
        // Terrain : propre au chantier, jamais repris d'un gabarit.
        site: Default::default(),
        layers: t.layers,
        object_layers: t.object_layers,
        // Élévations : définies par rapport aux murs du gabarit, elles suivent ses niveaux.
        elevations: t.elevations,
        // Coupes : lignes tracées sur les niveaux du gabarit, à travers ses objets.
        sections: t.sections,
        // Cotation : options et styles par niveau ou élévation du gabarit.
        dimensions: t.dimensions,
        // Textes, repères et légendes du gabarit (S07.3), rangés par niveau ou vue.
        annotations: t.annotations,
        // Matériaux et finitions du gabarit (S06.7) ; leurs textures restent dans ses ressources.
        materials: t.materials,
        finishes: t.finishes,
        // Styles d'étiquettes de pièces par niveau du gabarit (S05.3).
        room_labels: t.room_labels,
        // Vues enregistrées du gabarit (S06.6) : elles visent ses niveaux et ses calques.
        views: t.views,
        // Feuilles du gabarit (S11.1) : elles posent ses vues.
        sheets: t.sheets,
        // Phases des objets du gabarit.
        phases: t.phases,
        // Styles de phase du gabarit (S16.1) : réglage graphique du bureau.
        phase_styles: t.phase_styles,
        // Lots du gabarit (S05.5) : ses pièces y restent rattachées.
        lots: t.lots,
        weighting: t.weighting,
        // Diagnostics (S21.1) : propres au bien, jamais repris dans un gabarit.
        diagnostics: Vec::new(),
        // Données thermiques du gabarit (S19.3) : matériaux, menuiseries, pièces chauffées.
        thermal: t.thermal,
        ventilation: t.ventilation,
        electrical_links: t.electrical_links,
        // Tableaux du gabarit (S08.3) : leurs circuits visent ses appareils.
        electrical_panels: t.electrical_panels,
        // Nomenclatures et repères du gabarit (S17.3) : ils suivent ses objets.
        schedules: t.schedules,
        marks: t.marks,
        // Prix copiés dans le gabarit (S17.4) : bordereau du bureau.
        prices: t.prices,
        imported_items: t.imported_items,
        // Variantes (S13.3) : le nouveau projet part de la variante courante du gabarit.
        variants: Default::default(),
        // Désordres (S21.3) : constatés sur un bien, jamais repris dans un gabarit.
        defects: Vec::new(),
        // Relevés en cours (S14.19) : propres au chantier.
        surveys: Vec::new(),
        // Descriptif (S11.5) : propre à chaque projet.
        description: None,
        snap: Default::default(),
        issues: Vec::new(),
        assets: t.assets,
        extensions: t.extensions,
    };
    Ok((p, opened.assets))
}

// --- template.list ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Langue des noms des gabarits fournis (défaut `fr`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

/// Origine d'un gabarit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Builtin,
    User,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListedTemplate {
    pub template_id: String,
    pub name: String,
    pub source: Source,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListOutput {
    pub templates: Vec<ListedTemplate>,
}

pub struct TemplateList;
impl CommandInfo for TemplateList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "template.list";
    const SUMMARY_KEY: &'static str = "template-list-summary";
    const ERRORS: &'static [&'static str] = &[];
}
impl Query<Workspace> for TemplateList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let language = input.language.as_deref().unwrap_or("fr");
        let mut templates: Vec<ListedTemplate> = builtin_templates(language)
            .into_iter()
            .map(|(id, name)| ListedTemplate {
                template_id: id.to_owned(),
                name: name.to_owned(),
                source: Source::Builtin,
            })
            .collect();
        templates.extend(
            user_templates(ws)
                .into_iter()
                .map(|(id, name)| ListedTemplate {
                    template_id: id,
                    name,
                    source: Source::User,
                }),
        );
        Ok(ListOutput { templates })
    }
}

// --- template.save ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveInput {
    /// Document visé.
    pub doc: String,
    /// Nom du gabarit, unique.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Garder aussi les objets dessinés (REQ-04) ; par défaut : niveaux, calques, préférences
    /// et fiche concepteur seulement.
    #[serde(default)]
    pub include_objects: bool,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SaveOutput {
    pub template_id: String,
}

/// Projet réduit à ce qu'un gabarit garde : jamais la fiche client ni l'adresse du chantier
/// (REQ-10) ; sans `include_objects`, aucun objet dessiné (REQ-03).
pub fn as_template(p: &Project, include_objects: bool) -> Project {
    let mut t = p.clone();
    t.info.client = None;
    t.info.site_address = None;
    t.info.cadastral_refs.clear();
    t.site = Default::default();
    // Relevés et photos des murs (S14.19) : pris sur un chantier.
    t.surveys.clear();
    let walls = t.levels.iter_mut().flat_map(|l| &mut l.walls);
    let photos: Vec<String> = walls.flat_map(|w| std::mem::take(&mut w.photos)).collect();
    for id in photos {
        if !crate::file::asset_used(&t, &id) {
            t.assets.remove(&id);
        }
    }
    if !include_objects {
        for level in &mut t.levels {
            level.walls.clear();
            level.rooms.clear();
            level.room_counter = 0;
            level.slabs = vec![Slab::for_level(level.id)];
            level.slab_openings.clear();
            level.stairs.clear();
        }
        t.object_layers.clear();
        t.phases.clear();
        // Élévations intérieures : leur mur n'est plus là ; les façades restent.
        t.elevations
            .retain(|e| e.kind == plancraft_model::ElevationKind::Facade);
        // Coupes : leur ligne traverse les objets retirés, elles n'ont plus rien à couper.
        t.sections.clear();
        let views: Vec<ProjectId> = t
            .levels
            .iter()
            .map(|l| l.id)
            .chain(t.elevations.iter().map(|e| e.id))
            .collect();
        t.dimensions.retain(|id, _| views.contains(id));
        // Fenêtres de vue dont la vue (coupe, élévation intérieure) n'est plus là.
        let placed: Vec<ProjectId> = views
            .iter()
            .copied()
            .chain(t.views.iter().map(|v| v.id))
            .collect();
        for sheet in &mut t.sheets {
            sheet.viewports.retain(|vp| placed.contains(&vp.view_id));
        }
        let logo = t
            .info
            .designer
            .as_ref()
            .and_then(|d| d.logo_asset_id.clone());
        t.assets.retain(|id, _| Some(id) == logo.as_ref());
    }
    t
}

pub struct TemplateSave;
impl CommandInfo for TemplateSave {
    type Input = SaveInput;
    type Output = SaveOutput;
    const NAME: &'static str = "template.save";
    const SUMMARY_KEY: &'static str = "template-save-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "template_name_taken", "io_error"];
}
impl Session<Workspace> for TemplateSave {
    fn run(&self, input: SaveInput, ws: &mut Workspace) -> Result<SaveOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let language = d.project.language.clone();
        let lower = input.name.to_lowercase();
        let taken = builtin_templates(&language)
            .into_iter()
            .map(|(_, n)| n.to_owned())
            .chain(user_templates(ws).into_iter().map(|(_, n)| n))
            .any(|n| n.to_lowercase() == lower);
        if taken {
            return Err(CommandError::new("template_name_taken")
                .param("name", input.name)
                .at("/name"));
        }
        let mut t = as_template(&d.project, input.include_objects);
        let id = ws.new_id();
        t.id = id;
        t.name = input.name;
        let assets: BTreeMap<String, Arc<Vec<u8>>> = d
            .assets
            .iter()
            .filter(|(k, _)| t.assets.contains_key(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let archive = write_archive(&t, &assets, &BTreeMap::new(), APPLICATION, ws.now());
        let id = id.to_string();
        ws.env()
            .data_write(&template_key(&id), &archive)
            .map_err(|e| e.into_command_error())?;
        Ok(SaveOutput { template_id: id })
    }
}

// --- project.set_info ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInfoInput {
    /// Document visé.
    pub doc: String,
    /// Fiche client (REQ-05) ; `null` l'efface ; absente : inchangée.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub client: Option<Option<Client>>,
    /// Fiche concepteur (REQ-06) ; `null` l'efface ; absente : inchangée.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub designer: Option<Option<Designer>>,
    /// Adresse du chantier (REQ-07) ; `null` l'efface ; absente : inchangée.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub site_address: Option<Option<Address>>,
    /// Phase donnée aux objets créés (S16.2/REQ-02) : `existing` ou `new` ; `null` : neuf.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<plancraft_model::CreatedPhase>")]
    pub active_phase: Option<Option<plancraft_model::CreatedPhase>>,
    /// Références cadastrales (S11.9) ; liste vide : effacées ; absentes : inchangées.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cadastral_refs: Option<Vec<String>>,
}

/// Champ présent, même `null` : `Some(None)` (efface) ; absent : `None` (inchangé).
pub(crate) fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// SIRET : 14 chiffres, clé de Luhn (décision du 2026-12-05 : identifiant typé par pays).
pub fn valid_siret(s: &str) -> bool {
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() != 14 || s.chars().count() != 14 {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            if i % 2 == 1 {
                let x = d * 2;
                if x > 9 {
                    x - 9
                } else {
                    x
                }
            } else {
                *d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn invalid(path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", ProjectSetInfo::NAME)
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn check_email(path: &str, email: Option<&String>) -> Result<(), CommandError> {
    match email {
        Some(e) if !(e.contains('@') && !e.starts_with('@') && !e.ends_with('@')) => {
            Err(invalid(path, "adresse de courriel attendue"))
        }
        _ => Ok(()),
    }
}

pub struct ProjectSetInfo;
impl CommandInfo for ProjectSetInfo {
    type Input = SetInfoInput;
    type Output = Nothing;
    const NAME: &'static str = "project.set_info";
    const SUMMARY_KEY: &'static str = "project-set-info-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input", "asset_not_found"];
}
impl Mutation<Workspace> for ProjectSetInfo {
    fn run(&self, input: SetInfoInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if let Some(Some(c)) = &input.client {
            check_email("/client/email", c.email.as_ref())?;
        }
        if let Some(Some(d)) = &input.designer {
            check_email("/designer/email", d.email.as_ref())?;
            if let Some(id) = &d.company_id {
                if p.country == "FR" && !valid_siret(id) {
                    return Err(invalid(
                        "/designer/company_id",
                        "SIRET attendu : 14 chiffres, clé valide",
                    ));
                }
            }
            if let Some(logo) = &d.logo_asset_id {
                if !p.assets.contains_key(logo) {
                    return Err(CommandError::new("asset_not_found")
                        .param("asset_id", logo.clone())
                        .at("/designer/logo_asset_id"));
                }
            }
        }
        let before = p.info.clone();
        if let Some(c) = input.client {
            p.info.client = c;
        }
        if let Some(d) = input.designer {
            p.info.designer = d;
        }
        if let Some(a) = input.site_address {
            p.info.site_address = a;
        }
        if let Some(a) = input.active_phase {
            p.info.active_phase = a;
        }
        if let Some(r) = input.cadastral_refs {
            p.info.cadastral_refs = r
                .into_iter()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
        }
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                SetInfoInput {
                    doc: input.doc,
                    client: Some(before.client),
                    designer: Some(before.designer),
                    site_address: Some(before.site_address),
                    active_phase: Some(before.active_phase),
                    cadastral_refs: Some(before.cadastral_refs),
                },
            ),
        })
    }
}

/// Document créé depuis un gabarit : projet et ressources.
pub(crate) fn document(project: Project, assets: BTreeMap<String, Arc<Vec<u8>>>) -> Document {
    let mut d = Document::new(project);
    d.assets = assets;
    crate::imported::cache(&d);
    d
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(TemplateList)?;
    reg.register_session(TemplateSave)?;
    reg.register_mutation(ProjectSetInfo)
}
