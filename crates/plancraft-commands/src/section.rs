//! Coupes (S06.4) : ligne de coupe tracée en plan, vue verticale des parties coupées
//! hachurées et des objets vus au-delà.
//!
//! Le projet ne garde que la définition de chaque coupe (ligne, sens de vue, profondeur,
//! échelle) ; le dessin est calculé à la lecture par `plancraft_geom::section`, toujours à jour
//! du modèle (REQ-08). L'identifiant d'une coupe sert d'identifiant de vue (`view.render`).

use plancraft_geom::section::{self, SectionDrawing, SectionError, StairSolid, Step};
use plancraft_model::{Project, ProjectId, Section, WallSide};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Échelle par défaut des coupes (1:50).
pub const DEFAULT_SCALE: u32 = 50;

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn invalid_line() -> CommandError {
    CommandError::new("invalid_section_line")
        .param("min_distance", section::MIN_SEGMENT)
        .at("/line")
}

fn view_not_found(id: ProjectId) -> CommandError {
    crate::view::view_not_found(&id.to_string())
}

/// Coupe `id` du projet.
pub fn find(p: &Project, id: ProjectId) -> Result<&Section, CommandError> {
    p.sections
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| view_not_found(id))
}

/// Coupe désignée par un identifiant de vue (texte), s'il en est une.
pub fn by_view<'a>(p: &'a Project, view: &str) -> Option<&'a Section> {
    let id: ProjectId = view.parse().ok()?;
    p.sections.iter().find(|s| s.id == id)
}

/// Nom automatique : `A`, `B`… `Z`, puis `A2`, `B2`…, premier libre.
fn free_name(p: &Project) -> String {
    (0..)
        .map(|k: u32| {
            let letter = char::from(b'A' + (k % 26) as u8);
            match k / 26 {
                0 => letter.to_string(),
                n => format!("{letter}{}", n + 1),
            }
        })
        .find(|n| !p.sections.iter().any(|s| &s.name == n))
        .expect("nom libre")
}

/// Marches des escaliers du projet, solides pour la coupe : chaque marche va de son nez au
/// suivant, épaisse de deux hauteurs de marche (paillasse), sans descendre sous le plancher de
/// départ. Un escalier qui ne se calcule plus est ignoré.
pub fn stair_solids(p: &Project) -> Vec<StairSolid> {
    let mut out = Vec::new();
    for level in &p.levels {
        for st in &level.stairs {
            let Ok(c) = crate::stair::compute(p, level, st) else {
                continue;
            };
            let h = c.riser_height;
            let n = &c.layout.nosings;
            let steps = n
                .windows(2)
                .enumerate()
                .map(|(k, w)| {
                    let top = level.elevation + (k as f64 + 1.0) * h;
                    Step {
                        polygon: vec![w[0][0], w[0][1], w[1][1], w[1][0]],
                        bottom: (top - 2.0 * h).max(level.elevation),
                        top,
                    }
                })
                .collect();
            out.push(StairSolid { id: st.id, steps });
        }
    }
    out
}

/// Dessin d'une coupe, erreurs du registre.
pub fn drawing(p: &Project, s: &Section) -> Result<SectionDrawing, CommandError> {
    let mut d = section::drawing_with(p, s, &stair_solids(p), &furniture_solids(p), &p.language)
        .map_err(|err| match err {
            SectionError::InvalidLine => CommandError::new("invalid_project")
                .param("field", "/sections")
                .param("section_id", s.id.to_string()),
        })?;
    // Hachure de la famille du matériau ; un meuble coupé n'est jamais hachuré (S06.10/REQ-07).
    for c in &mut d.cuts {
        if c.category != "furniture" {
            c.hatch = c.material_id.as_deref().and_then(|m| hatch_family(p, m));
        }
    }
    Ok(d)
}

/// Famille de hachure d'un matériau du projet ou de la bibliothèque.
pub fn hatch_family(p: &Project, material_id: &str) -> Option<String> {
    match p.materials.iter().find(|m| m.id == material_id) {
        Some(m) => m.hatch.clone(),
        None => crate::walltype::material(material_id)?.hatch.clone(),
    }
}

/// Volumes posés de tous les niveaux (S06.10/REQ-05) : objets de bibliothèque (meubles,
/// sanitaires), meubles de cuisine, plans de travail et électroménager, chacun entre son
/// dessous et son dessus.
pub fn furniture_solids(p: &Project) -> Vec<plancraft_geom::elevation::Solid> {
    use plancraft_geom::elevation::Solid;
    let mut out = Vec::new();
    for level in &p.levels {
        let z = level.elevation;
        for o in &level.objects {
            out.push(Solid {
                object_id: Some(o.id),
                ring: crate::object::footprint(o).to_vec(),
                z0: z + o.elevation,
                z1: z + o.elevation + o.size[2],
            });
        }
        for c in &level.cabinets {
            out.push(Solid {
                object_id: Some(c.id),
                ring: crate::kitchen::footprint(c).to_vec(),
                z0: z + c.elevation,
                z1: z + c.elevation + c.height,
            });
        }
        for w in &level.worktops {
            let g = crate::worktop::geometry(level, &p.wall_types, w);
            for ring in &g.outline {
                out.push(Solid {
                    object_id: Some(w.id),
                    ring: ring.clone(),
                    z0: z + g.bottom,
                    z1: z + g.top,
                });
            }
        }
        for a in &level.appliances {
            out.push(Solid {
                object_id: Some(a.id),
                ring: crate::appliance::footprint(a).to_vec(),
                z0: z + a.elevation,
                z1: z + a.elevation + a.height,
            });
        }
    }
    out
}

// --- section.restore (inverse commun) ----------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Coupes du projet à remettre.
    pub sections: Vec<Section>,
}

/// `section.restore` : remet la liste des coupes (annulation des commandes `section.*`).
pub struct SectionRestore;
impl CommandInfo for SectionRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "section.restore";
    const SUMMARY_KEY: &'static str = "section-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for SectionRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.sections, input.sections);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

fn restore(doc: &str, sections: Vec<Section>) -> Inverse {
    Inverse::new(
        SectionRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            sections,
        },
    )
}

// --- section.create ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Niveau sur lequel la ligne est tracée ; la coupe traverse tous les niveaux.
    pub level_id: ProjectId,
    /// Ligne de coupe `[[x, y]…]` en mm, au moins deux points distincts ; plus de deux :
    /// coupe brisée, les segments parallèles au premier coupent, les autres sont des
    /// décrochements (REQ-02).
    pub line: Vec<[f64; 2]>,
    /// Sens de vue : côté de la ligne regardé (`left`, `right`, dans le sens du premier
    /// segment).
    pub look: WallSide,
    /// Profondeur de vue en mm au-delà du plan de coupe ; absente : sans limite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
    /// Nom ; par défaut la première lettre libre (`A`, `B`, `C`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Dénominateur de l'échelle (50 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 100000))]
    pub scale: Option<u32>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ViewOutput {
    /// Vue de la coupe : identifiant de la coupe.
    pub view_id: ProjectId,
}

pub struct SectionCreate;
impl CommandInfo for SectionCreate {
    type Input = CreateInput;
    type Output = ViewOutput;
    const NAME: &'static str = "section.create";
    const SUMMARY_KEY: &'static str = "section-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_section_line",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for SectionCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ViewOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if !p.levels.iter().any(|l| l.id == input.level_id) {
            return Err(crate::wall::level_not_found(input.level_id));
        }
        let line = section::clean_line(&input.line).ok_or_else(invalid_line)?;
        if let Some(n) = &input.name {
            if p.sections.iter().any(|s| &s.name == n) {
                return Err(invalid(Self::NAME, "/name", "nom déjà pris"));
            }
        }
        let name = input.name.clone().unwrap_or_else(|| free_name(p));
        let id = match input.view_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if p.sections.iter().any(|s| s.id == id) {
            return Err(invalid(Self::NAME, "/view_id", "identifiant déjà pris"));
        }
        let before = p.sections.clone();
        p.sections.push(Section {
            id,
            name,
            level_id: input.level_id,
            line,
            look: input.look,
            depth: input.depth,
            scale: input.scale.unwrap_or(DEFAULT_SCALE),
        });
        Ok(Done {
            output: ViewOutput { view_id: id },
            inverse: restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &ViewOutput) -> Value {
        let mut v = input.clone();
        v["view_id"] = output.view_id.to_string().into();
        v
    }
}

// --- section.update ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Coupe visée.
    pub view_id: ProjectId,
    /// Nouvelle ligne de coupe `[[x, y]…]` en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Vec<[f64; 2]>>,
    /// Sens de vue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<WallSide>,
    /// Profondeur de vue en mm ; `null` : sans limite.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>")]
    pub depth: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Dénominateur de l'échelle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 100000))]
    pub scale: Option<u32>,
}

pub struct SectionUpdate;
impl CommandInfo for SectionUpdate {
    type Input = UpdateInput;
    type Output = ViewOutput;
    const NAME: &'static str = "section.update";
    const SUMMARY_KEY: &'static str = "section-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "invalid_section_line",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for SectionUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ViewOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.view_id)?;
        let line = match &input.line {
            Some(l) => Some(section::clean_line(l).ok_or_else(invalid_line)?),
            None => None,
        };
        if let Some(n) = &input.name {
            if p.sections
                .iter()
                .any(|s| &s.name == n && s.id != input.view_id)
            {
                return Err(invalid(Self::NAME, "/name", "nom déjà pris"));
            }
        }
        if let Some(Some(d)) = input.depth {
            if d <= 0.0 {
                return Err(invalid(
                    Self::NAME,
                    "/depth",
                    "profondeur positive attendue",
                ));
            }
        }
        let before = p.sections.clone();
        let s = p
            .sections
            .iter_mut()
            .find(|s| s.id == input.view_id)
            .expect("coupe trouvée");
        if let Some(l) = line {
            s.line = l;
        }
        if let Some(look) = input.look {
            s.look = look;
        }
        if let Some(d) = input.depth {
            s.depth = d;
        }
        if let Some(n) = input.name {
            s.name = n;
        }
        if let Some(k) = input.scale {
            s.scale = k;
        }
        Ok(Done {
            output: ViewOutput {
                view_id: input.view_id,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- section.delete ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Coupe visée.
    pub view_id: ProjectId,
}

pub struct SectionDelete;
impl CommandInfo for SectionDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "section.delete";
    const SUMMARY_KEY: &'static str = "section-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}

impl Mutation<Workspace> for SectionDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.view_id)?;
        let before = p.sections.clone();
        p.sections.retain(|s| s.id != input.view_id);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

// --- section.list --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub sections: Vec<Section>,
}

pub struct SectionList;
impl CommandInfo for SectionList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "section.list";
    const SUMMARY_KEY: &'static str = "section-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for SectionList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        Ok(ListOutput {
            sections: ws.doc(&input.doc)?.project.sections.clone(),
        })
    }
}

// --- section.drawing -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawingInput {
    /// Document visé.
    pub doc: String,
    /// Coupe visée.
    pub view_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DrawingOutput {
    pub view_id: ProjectId,
    pub name: String,
    /// Échelle `1:50`.
    pub scale: String,
    /// Taille du dessin sur le papier `[largeur, hauteur]` en mm, à l'échelle.
    pub paper_mm: [f64; 2],
    /// Dessin vectoriel : parties coupées `[u, z]` avec leur matériau, traits (coupés, vus,
    /// niveaux), textes.
    pub drawing: SectionDrawing,
}

pub struct SectionDrawingCmd;
impl CommandInfo for SectionDrawingCmd {
    type Input = DrawingInput;
    type Output = DrawingOutput;
    const NAME: &'static str = "section.drawing";
    const SUMMARY_KEY: &'static str = "section-drawing-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}

impl Query<Workspace> for SectionDrawingCmd {
    fn run(&self, input: DrawingInput, ws: &Workspace) -> Result<DrawingOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let s = find(p, input.view_id)?;
        let d = drawing(p, s)?;
        let [u0, z0, u1, z1] = d.bbox;
        Ok(DrawingOutput {
            view_id: s.id,
            name: s.name.clone(),
            scale: format!("1:{}", s.scale),
            paper_mm: [
                plancraft_geom::elevation::paper_mm(u1 - u0, s.scale),
                plancraft_geom::elevation::paper_mm(z1 - z0, s.scale),
            ],
            drawing: d,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(SectionCreate)?;
    reg.register_mutation(SectionUpdate)?;
    reg.register_mutation(SectionDelete)?;
    reg.register_mutation(SectionRestore)?;
    reg.register_query(SectionList)?;
    reg.register_query(SectionDrawingCmd)
}
