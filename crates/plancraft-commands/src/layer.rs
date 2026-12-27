//! Calques et catégories d'objets (S01.5) : `layer.create`, `layer.update`, `layer.delete`,
//! `layer.list`, `layer.restore`, `object.set_layer`, et le contrôle du verrou commun à toutes
//! les commandes modifiantes ([`guard`]).
//!
//! Chaque objet a une catégorie fixe, dérivée de son type ([`category_of`]), et exactement un
//! calque : celui où il a été rangé (`Project::object_layers`), sinon le calque par défaut de sa
//! catégorie. La visibilité d'un calque dépend de la vue (`PlanView::hidden_layers`) ; le verrou
//! vaut pour tout le projet.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_model::{DrawingLayer, ElecAnchor, LayerCategory, Project, ProjectId, Wall};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::describe::{find_object, level_objects};
use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Catégorie de calque d'un type d'objet de `project.describe` (`wall`, `door`…).
pub fn category_of(kind: &str) -> Option<LayerCategory> {
    Some(match kind {
        "wall" | "partition" | "lining" => LayerCategory::Wall,
        "door" | "window" | "opening" | "niche" => LayerCategory::Opening,
        "room" => LayerCategory::Room,
        "slab" | "slab_opening" => LayerCategory::Slab,
        "stair" => LayerCategory::Stair,
        "electrical" => LayerCategory::Electrical,
        "furniture" | "cabinet" | "worktop" | "appliance" => LayerCategory::Furniture,
        // Chauffage et ventilation (S19.1) : le calque du lot plomberie et chauffage.
        "plumbing" | "pipe" | "hvac" => LayerCategory::Plumbing,
        _ => return None,
    })
}

/// Calque d'un objet de type `kind`.
pub fn layer_of<'a>(p: &'a Project, id: ProjectId, kind: &str) -> Option<&'a DrawingLayer> {
    p.layer_of(id, category_of(kind)?)
}

/// Objets d'un projet : identifiant → (type, propriétés).
fn objects(p: &Project) -> BTreeMap<ProjectId, (&'static str, Value)> {
    p.levels
        .iter()
        .flat_map(|l| level_objects(p, l))
        .map(|o| (o.id, (o.category, o.full)))
        .collect()
}

fn locked_layers(p: &Project) -> BTreeSet<ProjectId> {
    p.layers.iter().filter(|l| l.locked).map(|l| l.id).collect()
}

fn layer_locked(layer: &DrawingLayer, object: ProjectId) -> CommandError {
    CommandError::new("layer_locked")
        .param("layer", layer.name.clone())
        .param("object_id", object.to_string())
}

/// Vrai si l'objet `id` de catégorie `kind` est sur un calque verrouillé.
pub fn is_locked(p: &Project, id: ProjectId, kind: &str) -> bool {
    // Une cote n'a pas de calque à elle : elle suit celui des cotes.
    let layer = match kind {
        "dimension" | "level_mark" => p.default_layer(LayerCategory::Dimension),
        _ => layer_of(p, id, kind),
    };
    layer.is_some_and(|l| l.locked)
}

/// Première différence entre les entrées `old` et `new` d'une vue, repérée par l'identifiant de
/// l'élément, sinon par celui de la vue (options, style).
fn first_change<T: PartialEq>(
    old: &BTreeMap<ProjectId, T>,
    new: &BTreeMap<ProjectId, T>,
    known: impl Fn(ProjectId) -> bool,
    items: impl Fn(&T) -> Vec<(ProjectId, Value)>,
) -> Option<ProjectId> {
    let views: BTreeSet<ProjectId> = old.keys().chain(new.keys()).copied().collect();
    let view = views
        .into_iter()
        .find(|v| known(*v) && old.get(v) != new.get(v))?;
    let of = |m: &BTreeMap<ProjectId, T>| m.get(&view).map(&items).unwrap_or_default();
    let (a, b) = (of(old), of(new));
    let changed = a.iter().find(|x| !b.contains(x));
    let changed = changed.or_else(|| b.iter().find(|x| !a.contains(x)));
    Some(changed.map_or(view, |(id, _)| *id))
}

/// Cotes, textes et légendes : rangés par vue, sans calque à eux, ils suivent celui de leur
/// catégorie. Une cote qui part avec le mur qu'elle mesure est retirée après ce contrôle.
fn guard_annotations(old: &Project, new: &Project) -> Result<(), CommandError> {
    fn item<T: Serialize>(id: ProjectId, v: &T) -> (ProjectId, Value) {
        (id, serde_json::to_value(v).unwrap_or_default())
    }
    let locked = |c| old.default_layer(c).filter(|l| l.locked);
    if let Some(layer) = locked(LayerCategory::Dimension) {
        // La cotation d'une vue que la commande vient de créer arrive avec elle.
        let known = |v| crate::annotation::place(old, v).is_some();
        let changed = first_change(&old.dimensions, &new.dimensions, known, |d| {
            let marks = d.level_marks.iter().map(|m| item(m.id, m));
            d.manual
                .iter()
                .map(|d| item(d.id, d))
                .chain(marks)
                .collect()
        });
        if let Some(id) = changed {
            return Err(layer_locked(layer, id));
        }
    }
    if let Some(layer) = locked(LayerCategory::Text) {
        let changed = first_change(
            &old.annotations,
            &new.annotations,
            |_| true,
            |a| {
                let leaders = a.leaders.iter().map(|l| item(l.id, l));
                let legends = a.legends.iter().map(|g| item(g.id, g));
                let texts = a.texts.iter().map(|t| item(t.id, t));
                texts.chain(leaders).chain(legends).collect()
            },
        );
        if let Some(id) = changed {
            return Err(layer_locked(layer, id));
        }
    }
    Ok(())
}

/// Commandes qui coupent, réunissent, prolongent, décalent ou retournent un mur : ce qu'il porte
/// le suit. Un état remis à la main (`edit.restore`, `wall.edit_restore`…) n'en fait pas partie.
fn reshapes_walls(command: &str) -> bool {
    [
        crate::wall_edit::WallSplit::NAME,
        crate::wall_edit::WallJoin::NAME,
        crate::wall_edit::WallExtend::NAME,
        crate::wall_edit::WallOffset::NAME,
        crate::edit::EditMirror::NAME,
    ]
    .contains(&command)
}

/// Vrai si un élément accroché à un mur n'a changé que d'accroche, avec un mur qui a lui-même
/// changé : coupé, raccordé, prolongé ou retourné, il porte toujours l'élément, qui le suit comme
/// lors d'un déplacement. Un mur raccourci au-delà de l'élément, qui le ramènerait à son bout,
/// ne passe pas : l'élément y resterait, même une fois le mur rallongé.
fn follows_wall(old: &Project, new: &Project, before: &Value, after: &Value) -> bool {
    /// Écart admis par les arrondis, en mm.
    const NEAR: f64 = 0.05;
    let split = |v: &Value| {
        let mut rest = v.clone();
        let wall = rest.as_object_mut()?.remove("wall")?;
        let wall: ElecAnchor = serde_json::from_value(wall).ok()?;
        Some((wall, rest))
    };
    let (Some((a, rest_a)), Some((b, rest_b))) = (split(before), split(after)) else {
        return false;
    };
    fn wall(p: &Project, id: ProjectId) -> Option<&Wall> {
        let mut walls = p.levels.iter().flat_map(|l| &l.walls);
        walls.find(|w| w.id == id)
    }
    let ends = |w: Option<&Wall>| w.map(|w| (w.start, w.end));
    let (Some(was), Some(now)) = (wall(old, a.wall_id), wall(new, b.wall_id)) else {
        return false;
    };
    let at = |w: &Wall, offset: f64| {
        let t = offset / w.length();
        [0, 1].map(|i| w.start[i] + (w.end[i] - w.start[i]) * t)
    };
    let (p, q) = (at(was, a.offset), at(now, b.offset));
    let moved = (p[0] - q[0]).hypot(p[1] - q[1]) > NEAR;
    let resized = (was.length() - now.length()).abs() > NEAR;
    let at_end = b.offset <= NEAR || b.offset >= now.length() - NEAR;
    rest_a == rest_b
        && ends(Some(was)) != ends(wall(new, a.wall_id))
        && !(moved && resized && at_end)
}

/// Contrôle du verrou (S01.5/REQ-06), commun à toutes les commandes modifiantes : un objet d'un
/// calque verrouillé ne peut être ni modifié, ni supprimé, ni créé ; accroché à un mur, il le suit
/// ([`follows_wall`]) quand la commande change le mur ([`reshapes_walls`]). Les pièces et
/// planchers recalculés à la suite d'une commande ne comptent pas (le contrôle passe avant). Une
/// commande acceptée s'annule toujours.
pub fn guard(command: &str, before: &Workspace, after: &Workspace) -> Result<(), CommandError> {
    if after.undoing() {
        return Ok(());
    }
    for (name, doc) in &after.docs {
        let Some(old) = before.docs.get(name).map(|d| &d.project) else {
            continue;
        };
        let new = &doc.project;
        let (old_locked, new_locked) = (locked_layers(old), locked_layers(new));
        if old_locked.is_empty() && new_locked.is_empty() {
            continue;
        }
        let (old_objects, new_objects) = (objects(old), objects(new));
        for (id, (kind, full)) in &old_objects {
            let Some(layer) = layer_of(old, *id, kind).filter(|l| old_locked.contains(&l.id))
            else {
                continue;
            };
            let now = new_objects.get(id).map(|(_, f)| f);
            let follows = |n: &Value| reshapes_walls(command) && follows_wall(old, new, full, n);
            if now != Some(full) && !now.is_some_and(follows) {
                return Err(layer_locked(layer, *id));
            }
        }
        for (id, (kind, _)) in &new_objects {
            if old_objects.contains_key(id) {
                continue;
            }
            if let Some(layer) = layer_of(new, *id, kind).filter(|l| new_locked.contains(&l.id)) {
                return Err(layer_locked(layer, *id));
            }
        }
        // Rétablir ou rejouer une opération d'avant ce contrôle passe : elle a été acceptée.
        if !after.replaying() {
            guard_annotations(old, new)?;
        }
    }
    Ok(())
}

pub fn layer_not_found(id: ProjectId) -> CommandError {
    CommandError::new("layer_not_found")
        .param("layer_id", id.to_string())
        .at("/layer_id")
}

/// État complet des calques d'un document : ce que `layer.restore` remet.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub layers: Vec<DrawingLayer>,
    /// Calque des objets rangés hors de leur calque par défaut.
    #[serde(default)]
    pub object_layers: BTreeMap<ProjectId, ProjectId>,
    /// Calques masqués, par vue.
    #[serde(default)]
    pub hidden: BTreeMap<String, Vec<ProjectId>>,
}

fn snapshot(ws: &Workspace, doc: &str) -> Result<RestoreInput, CommandError> {
    let d = ws.doc(doc)?;
    Ok(RestoreInput {
        doc: doc.to_owned(),
        layers: d.project.layers.clone(),
        object_layers: d.project.object_layers.clone(),
        hidden: d
            .views
            .iter()
            .map(|(k, v)| (k.clone(), v.hidden_layers.clone()))
            .collect(),
    })
}

fn restore_inverse(state: RestoreInput) -> Inverse {
    Inverse::new(LayerRestore::NAME, state)
}

/// Étape d'annulation qui remet les calques et le rangement des objets.
pub(crate) fn restore(ws: &Workspace, doc: &str) -> Result<Inverse, CommandError> {
    Ok(restore_inverse(snapshot(ws, doc)?))
}

fn check_color(color: &Option<String>) -> Result<(), CommandError> {
    match color {
        Some(c)
            if !(c.len() == 7
                && c.starts_with('#')
                && c[1..].chars().all(|c| c.is_ascii_hexdigit())) =>
        {
            Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("field", "/color")
                .param("detail", "couleur #rrggbb attendue")
                .at("/color"))
        }
        _ => Ok(()),
    }
}

fn check_name(p: &Project, name: &str, except: Option<ProjectId>) -> Result<(), CommandError> {
    let taken = p
        .layers
        .iter()
        .any(|l| Some(l.id) != except && l.name.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(CommandError::new("layer_name_taken")
            .param("name", name.to_owned())
            .at("/name"));
    }
    Ok(())
}

// --- layer.create ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub name: String,
    /// Couleur `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LayerOutput {
    pub layer_id: ProjectId,
}

pub struct LayerCreate;
impl CommandInfo for LayerCreate {
    type Input = CreateInput;
    type Output = LayerOutput;
    const NAME: &'static str = "layer.create";
    const SUMMARY_KEY: &'static str = "layer-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "layer_name_taken"];
}
impl Mutation<Workspace> for LayerCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<LayerOutput>, CommandError> {
        check_color(&input.color)?;
        let before = snapshot(ws, &input.doc)?;
        let new_id = ws.new_id();
        let id = input.layer_id.unwrap_or(new_id);
        let p = &mut ws.doc_mut(&input.doc)?.project;
        check_name(p, &input.name, None)?;
        p.layers.push(DrawingLayer {
            id,
            name: input.name,
            color: input.color,
            locked: false,
            default_for: None,
        });
        Ok(Done {
            output: LayerOutput { layer_id: id },
            inverse: restore_inverse(before),
        })
    }

    /// Rejeu déterministe (S26.4) : l'identifiant créé est enregistré dans l'historique.
    fn recorded_input(&self, input: &serde_json::Value, output: &LayerOutput) -> serde_json::Value {
        let mut v = input.clone();
        v["layer_id"] = serde_json::Value::String(output.layer_id.to_string());
        v
    }
}

// --- layer.update ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub layer_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Couleur `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    /// Visibilité par vue : `{ "plan": false }` masque le calque dans la vue `plan`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<BTreeMap<String, bool>>,
}

pub struct LayerUpdate;
impl CommandInfo for LayerUpdate {
    type Input = UpdateInput;
    type Output = LayerOutput;
    const NAME: &'static str = "layer.update";
    const SUMMARY_KEY: &'static str = "layer-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "layer_not_found",
        "layer_name_taken",
        "view_not_found",
    ];
}
impl Mutation<Workspace> for LayerUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<LayerOutput>, CommandError> {
        check_color(&input.color)?;
        let before = snapshot(ws, &input.doc)?;
        let doc = ws.doc_mut(&input.doc)?;
        let id = input.layer_id;
        if let Some(name) = &input.name {
            check_name(&doc.project, name, Some(id))?;
        }
        let layer = doc
            .project
            .layers
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or_else(|| layer_not_found(id))?;
        if let Some(name) = input.name {
            layer.name = name;
        }
        if input.color.is_some() {
            layer.color = input.color;
        }
        if let Some(locked) = input.locked {
            layer.locked = locked;
        }
        for (view_id, visible) in input.visibility.unwrap_or_default() {
            let view = doc
                .views
                .get_mut(&view_id)
                .ok_or_else(|| crate::view::view_not_found(&view_id).at("/visibility"))?;
            view.hidden_layers.retain(|l| *l != id);
            if !visible {
                view.hidden_layers.push(id);
            }
        }
        Ok(Done {
            output: LayerOutput { layer_id: id },
            inverse: restore_inverse(before),
        })
    }
}

// --- layer.delete ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub layer_id: ProjectId,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteOutput {
    /// Objets revenus dans le calque par défaut de leur catégorie.
    pub moved: usize,
}

pub struct LayerDelete;
impl CommandInfo for LayerDelete {
    type Input = DeleteInput;
    type Output = DeleteOutput;
    const NAME: &'static str = "layer.delete";
    const SUMMARY_KEY: &'static str = "layer-delete-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "layer_not_found", "layer_protected"];
}
impl Mutation<Workspace> for LayerDelete {
    fn run(
        &self,
        input: DeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<DeleteOutput>, CommandError> {
        let before = snapshot(ws, &input.doc)?;
        let doc = ws.doc_mut(&input.doc)?;
        let id = input.layer_id;
        let layer = doc
            .project
            .layers
            .iter()
            .find(|l| l.id == id)
            .ok_or_else(|| layer_not_found(id))?;
        if layer.default_for.is_some() {
            return Err(CommandError::new("layer_protected")
                .param("layer", layer.name.clone())
                .at("/layer_id"));
        }
        let existing = objects(&doc.project);
        let p = &mut doc.project;
        let mut moved = 0;
        p.object_layers.retain(|object, layer| {
            if *layer != id {
                return true;
            }
            moved += usize::from(existing.contains_key(object));
            false
        });
        p.layers.retain(|l| l.id != id);
        for view in doc.views.values_mut() {
            view.hidden_layers.retain(|l| *l != id);
        }
        Ok(Done {
            output: DeleteOutput { moved },
            inverse: restore_inverse(before),
        })
    }
}

// --- layer.restore ---------------------------------------------------------------------------

pub struct LayerRestore;
impl CommandInfo for LayerRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "layer.restore";
    const SUMMARY_KEY: &'static str = "layer-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for LayerRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let before = snapshot(ws, &input.doc)?;
        let doc = ws.doc_mut(&input.doc)?;
        doc.project.layers = input.layers;
        doc.project.object_layers = input.object_layers;
        for (view_id, view) in doc.views.iter_mut() {
            view.hidden_layers = input.hidden.get(view_id).cloned().unwrap_or_default();
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore_inverse(before),
        })
    }
}

// --- layer.list ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListedLayer {
    pub layer_id: ProjectId,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub locked: bool,
    /// Catégorie dont c'est le calque par défaut (calque protégé).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_for: Option<LayerCategory>,
    /// Nombre d'objets du calque.
    pub object_count: usize,
    /// Vues où le calque est masqué.
    pub hidden_in: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListOutput {
    pub layers: Vec<ListedLayer>,
}

pub struct LayerList;
impl CommandInfo for LayerList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "layer.list";
    const SUMMARY_KEY: &'static str = "layer-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for LayerList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let doc = ws.doc(&input.doc)?;
        let p = &doc.project;
        let mut counts: BTreeMap<ProjectId, usize> = BTreeMap::new();
        for (id, (kind, _)) in objects(p) {
            if let Some(l) = layer_of(p, id, kind) {
                *counts.entry(l.id).or_default() += 1;
            }
        }
        Ok(ListOutput {
            layers: p
                .layers
                .iter()
                .map(|l| ListedLayer {
                    layer_id: l.id,
                    name: l.name.clone(),
                    color: l.color.clone(),
                    locked: l.locked,
                    default_for: l.default_for,
                    object_count: counts.get(&l.id).copied().unwrap_or(0),
                    hidden_in: doc
                        .views
                        .iter()
                        .filter(|(_, v)| v.hidden_layers.contains(&l.id))
                        .map(|(k, _)| k.clone())
                        .collect(),
                })
                .collect(),
        })
    }
}

// --- object.set_layer ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetLayerInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub object_ids: Vec<ProjectId>,
    pub layer_id: ProjectId,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CountOutput {
    pub count: usize,
}

pub struct ObjectSetLayer;
impl CommandInfo for ObjectSetLayer {
    type Input = SetLayerInput;
    type Output = CountOutput;
    const NAME: &'static str = "object.set_layer";
    const SUMMARY_KEY: &'static str = "object-set-layer-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "layer_not_found",
        "object_not_found",
        "layer_locked",
    ];
}
impl Mutation<Workspace> for ObjectSetLayer {
    fn run(
        &self,
        input: SetLayerInput,
        ws: &mut Workspace,
    ) -> Result<Done<CountOutput>, CommandError> {
        let before = snapshot(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let target = p
            .layers
            .iter()
            .find(|l| l.id == input.layer_id)
            .cloned()
            .ok_or_else(|| layer_not_found(input.layer_id))?;
        for (i, id) in input.object_ids.iter().enumerate() {
            let o = find_object(p, *id).ok_or_else(|| {
                CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{i}"))
            })?;
            let category = category_of(o.category).ok_or_else(|| {
                CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{i}"))
            })?;
            let current = p.layer_of(*id, category).cloned();
            for layer in current.iter().chain([&target]) {
                if layer.locked {
                    return Err(layer_locked(layer, *id));
                }
            }
            if target.default_for == Some(category) {
                p.object_layers.remove(id);
            } else {
                p.object_layers.insert(*id, target.id);
            }
        }
        Ok(Done {
            output: CountOutput {
                count: input.object_ids.iter().collect::<BTreeSet<_>>().len(),
            },
            inverse: restore_inverse(before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(LayerCreate)?;
    reg.register_mutation(LayerUpdate)?;
    reg.register_mutation(LayerDelete)?;
    reg.register_mutation(LayerRestore)?;
    reg.register_query(LayerList)?;
    reg.register_mutation(ObjectSetLayer)?;
    reg.set_guard(guard);
    reg.set_id_guard(crate::ids::guard);
    Ok(())
}

/// Projet tel qu'une vue le montre (S01.5/REQ-05) : sans les objets des calques masqués dans la
/// vue. Une ouverture ou un doublage disparaît aussi avec son mur.
pub fn visible_project<'a>(p: &'a Project, hidden: &[ProjectId]) -> std::borrow::Cow<'a, Project> {
    if hidden.is_empty() {
        return std::borrow::Cow::Borrowed(p);
    }
    let shown =
        |id: ProjectId, kind: &str| layer_of(p, id, kind).is_none_or(|l| !hidden.contains(&l.id));
    let mut v = p.clone();
    retain_objects(&mut v, shown);
    std::borrow::Cow::Owned(v)
}

/// Ne garde que les objets pour lesquels `shown(identifiant, type)` est vrai ; un mur emporte ses
/// ouvertures, ses niches et ses doublages.
pub(crate) fn retain_objects(v: &mut Project, shown: impl Fn(ProjectId, &str) -> bool) {
    for level in &mut v.levels {
        level.walls.retain(|w| {
            let kind = match w.category {
                plancraft_model::WallCategory::Partition => "partition",
                _ => "wall",
            };
            shown(w.id, kind)
        });
        for w in &mut level.walls {
            w.openings.retain(|o| shown(o.id, "door"));
            w.niches.retain(|n| shown(n.id, "niche"));
            w.linings.retain(|l| shown(l.id, "lining"));
        }
        level.rooms.retain(|r| shown(r.id, "room"));
        level.slabs.retain(|s| shown(s.id, "slab"));
        level.slab_openings.retain(|o| shown(o.id, "slab_opening"));
        level.stairs.retain(|s| shown(s.id, "stair"));
        level
            .electrical_devices
            .retain(|d| shown(d.id, "electrical"));
        level.objects.retain(|o| {
            let kind = crate::object::item_of(o).map_or("furniture", |i| i.layer.kind());
            shown(o.id, kind)
        });
        level.pipes.retain(|x| shown(x.id, "pipe"));
        level.cabinets.retain(|x| shown(x.id, "cabinet"));
        level.worktops.retain(|x| shown(x.id, "worktop"));
        level.appliances.retain(|x| shown(x.id, "appliance"));
        level.roofs.retain(|r| shown(r.id, "roof"));
        level.hvac.retain(|e| shown(e.id, "hvac"));
    }
}
