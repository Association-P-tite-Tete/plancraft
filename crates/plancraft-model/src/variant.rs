//! Variantes d'aménagement (S13.3) : options A/B/C d'un même projet, sans le dupliquer.
//!
//! La variante **principale** est le projet lui-même (son identifiant est celui du projet).
//! Une autre variante ne garde que ses **différences** avec la principale (REQ-02), élément
//! par élément : un mur, une ouverture, une pièce… (tout objet à identifiant `id` rangé dans
//! une liste) est une entrée entière ; le reste du projet (nom, préférences, tables par
//! identifiant…) est découpé champ par champ. Une variante qui a modifié un élément garde sa
//! version ; tout ce qu'elle n'a pas touché suit la principale (REQ-09).
//!
//! Le corps du projet est toujours la variante **courante**, matérialisée : toutes les commandes
//! l'éditent sans rien savoir des variantes. Quand une autre variante que la principale est
//! courante, [`Variants::main_patch`] garde la version principale des entrées que la courante a
//! modifiées : la principale se retrouve en les remettant ([`main_flat`]). Le suivi se fait
//! après chaque commande ([`track`]) : une entrée modifiée pour la première fois dans la
//! variante courante y garde sa version principale.
//!
//! Le découpage ([`flatten`]) travaille sur le JSON du projet, donc sur tout le format sans
//! liste à tenir à jour. Restent partagés par toutes les variantes : ressources, dates,
//! version du format, identifiant.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::{Project, ProjectId};

/// Nombre maximal de variantes d'un projet, principale comprise (REQ-08).
pub const MAX_VARIANTS: usize = 10;

/// Champs de premier niveau communs à toutes les variantes.
const SHARED: &[&str] = &[
    "variants",
    "schema_version",
    "id",
    "created_at",
    "modified_at",
    "assets",
];

/// Repère d'une liste d'éléments dans le découpage : ses éléments sont des entrées à part.
const LIST: &str = "$plancraft:list";

/// Projet découpé : chemin → valeur. Un élément de liste a pour chemin
/// `<chemin de la liste>[<id>]` et pour valeur `{o: rang, v: élément sans ses sous-listes}`.
pub type Flat = BTreeMap<String, Value>;

/// Différence d'une entrée avec la principale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Entry {
    /// L'entrée vaut cette valeur dans la variante.
    Set(Value),
    /// L'entrée n'existe pas dans la variante (élément supprimé, champ absent).
    Removed,
}

impl Entry {
    fn of(value: Option<&Value>) -> Self {
        match value {
            Some(v) => Entry::Set(v.clone()),
            None => Entry::Removed,
        }
    }
}

/// Variante autre que la principale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub id: ProjectId,
    /// Nom affiché (« B — cuisine ouverte »).
    pub name: String,
    /// Différences avec la principale, par chemin d'entrée ; vide tant que la variante est
    /// courante (ses différences sont alors dans le corps du projet).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<String, Entry>,
}

/// Variantes du projet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Variants {
    /// Nom de la variante principale ; absent : nom par défaut dans la langue de l'interface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_name: Option<String>,
    /// Variante courante, montrée et éditée ; absente : la principale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<ProjectId>,
    /// Autres variantes, dans l'ordre de création.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<Variant>,
    /// Version principale des entrées modifiées par la variante courante (vide si la courante
    /// est la principale).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub main_patch: BTreeMap<String, Entry>,
}

impl Variants {
    pub fn is_empty(&self) -> bool {
        self == &Variants::default()
    }

    pub fn get(&self, id: ProjectId) -> Option<&Variant> {
        self.list.iter().find(|v| v.id == id)
    }
}

/// Erreur de matérialisation : le JSON obtenu n'est plus un projet valide.
#[derive(Debug)]
pub struct VariantError(pub String);

impl std::fmt::Display for VariantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for VariantError {}

/// Variante courante (principale : identifiant du projet).
pub fn active(p: &Project) -> ProjectId {
    p.variants.active.unwrap_or(p.id)
}

/// Le projet a-t-il cette variante (principale comprise) ?
pub fn exists(p: &Project, id: ProjectId) -> bool {
    id == p.id || p.variants.get(id).is_some()
}

// --- Découpage --------------------------------------------------------------------------------

fn escape(s: &str) -> String {
    s.replace('~', "~0")
        .replace('/', "~1")
        .replace('[', "~2")
        .replace(']', "~3")
}

fn unescape(s: &str) -> String {
    s.replace("~3", "]")
        .replace("~2", "[")
        .replace("~1", "/")
        .replace("~0", "~")
}

fn element_id(v: &Value) -> Option<String> {
    match v.as_object()?.get("id")? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Liste d'éléments à identifiants uniques (ou liste vide) : ses éléments sont des entrées.
fn is_list(a: &[Value]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    a.iter()
        .all(|e| element_id(e).is_some_and(|id| seen.insert(id)))
}

fn flat_object(prefix: &str, m: &Map<String, Value>, out: &mut Flat, root: bool) {
    for (k, v) in m {
        if root && SHARED.contains(&k.as_str()) {
            continue;
        }
        flat_value(format!("{prefix}/{}", escape(k)), v, out);
    }
}

fn flat_value(key: String, v: &Value, out: &mut Flat) {
    match v {
        Value::Object(m) if !m.is_empty() => flat_object(&key, m, out, false),
        Value::Array(a) if is_list(a) => {
            flat_elements(&key, a, out);
            out.insert(key, Value::String(LIST.into()));
        }
        _ => {
            out.insert(key, v.clone());
        }
    }
}

fn flat_elements(key: &str, a: &[Value], out: &mut Flat) {
    for (i, e) in a.iter().enumerate() {
        let id = element_id(e).expect("liste d'éléments");
        let ekey = format!("{key}[{}]", escape(&id));
        let mut m = e.as_object().cloned().unwrap_or_default();
        for (f, fv) in m.iter_mut() {
            if let Value::Array(sub) = fv {
                if is_list(sub) {
                    flat_elements(&format!("{ekey}/{}", escape(f)), sub, out);
                    *fv = Value::String(LIST.into());
                }
            }
        }
        out.insert(ekey, json!({ "o": i, "v": m }));
    }
}

/// Découpe le corps du projet (sans les champs partagés).
pub fn flatten(p: &Project) -> Flat {
    let value = serde_json::to_value(p).expect("projet sérialisable");
    let mut out = Flat::new();
    if let Value::Object(m) = &value {
        flat_object("", m, &mut out, true);
    }
    out
}

/// Deux valeurs d'une même entrée sont-elles égales ? (le rang d'un élément ne compte pas)
fn same(key: &str, a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) if key.ends_with(']') => a.get("v") == b.get("v"),
        (a, b) => a == b,
    }
}

/// Différences de `state` avec `main`.
pub fn diff(main: &Flat, state: &Flat) -> BTreeMap<String, Entry> {
    let mut out = BTreeMap::new();
    for (k, v) in state {
        if !same(k, main.get(k), Some(v)) {
            out.insert(k.clone(), Entry::Set(v.clone()));
        }
    }
    for k in main.keys() {
        if !state.contains_key(k) {
            out.insert(k.clone(), Entry::Removed);
        }
    }
    out
}

/// Applique des différences.
pub fn apply(flat: &mut Flat, entries: &BTreeMap<String, Entry>) {
    for (k, e) in entries {
        match e {
            Entry::Set(v) => {
                flat.insert(k.clone(), v.clone());
            }
            Entry::Removed => {
                flat.remove(k);
            }
        }
    }
}

/// Éléments directs de la liste `key`, dans l'ordre.
fn children(flat: &Flat, key: &str) -> Vec<Value> {
    let prefix = format!("{key}[");
    let mut items: Vec<(u64, &String, &Value)> = flat
        .range(prefix.clone()..)
        .take_while(|(k, _)| k.starts_with(&prefix))
        .filter(|(k, _)| {
            let rest = &k[prefix.len()..];
            rest.find(']') == Some(rest.len() - 1)
        })
        .map(|(k, v)| (v.get("o").and_then(Value::as_u64).unwrap_or(0), k, v))
        .collect();
    items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    items
        .into_iter()
        .map(|(_, k, v)| element(flat, k, v.get("v").cloned().unwrap_or(Value::Null)))
        .collect()
}

fn element(flat: &Flat, key: &str, mut v: Value) -> Value {
    if let Value::Object(m) = &mut v {
        for (f, fv) in m.iter_mut() {
            if fv.as_str() == Some(LIST) {
                *fv = Value::Array(children(flat, &format!("{key}/{}", escape(f))));
            }
        }
    }
    v
}

/// Remet un projet découpé dans le JSON `base` (dont les champs partagés sont gardés).
fn unflatten_into(flat: &Flat, base: &mut Map<String, Value>) {
    base.retain(|k, _| SHARED.contains(&k.as_str()));
    for (key, v) in flat {
        if key.contains('[') {
            continue;
        }
        let value = if v.as_str() == Some(LIST) {
            Value::Array(children(flat, key))
        } else {
            v.clone()
        };
        let segments: Vec<String> = key[1..].split('/').map(unescape).collect();
        let mut node = &mut *base;
        for s in &segments[..segments.len() - 1] {
            let next = node
                .entry(s.clone())
                .or_insert_with(|| Value::Object(Map::new()));
            if !next.is_object() {
                *next = Value::Object(Map::new());
            }
            node = next.as_object_mut().expect("objet");
        }
        node.insert(segments[segments.len() - 1].clone(), value);
    }
}

/// Projet dont le corps est `flat`, les champs partagés et les variantes pris dans `base`.
pub fn rebuild(base: &Project, flat: &Flat) -> Result<Project, VariantError> {
    let mut value = serde_json::to_value(base).expect("projet sérialisable");
    let m = value.as_object_mut().expect("objet");
    unflatten_into(flat, m);
    serde_json::from_value(value).map_err(|e| VariantError(e.to_string()))
}

// --- Variantes ----------------------------------------------------------------------------

/// Découpage de la variante principale.
pub fn main_flat(p: &Project) -> Flat {
    let mut flat = flatten(p);
    apply(&mut flat, &p.variants.main_patch);
    flat
}

/// Découpage d'une variante, ou `None` si elle n'existe pas.
pub fn variant_flat(p: &Project, id: ProjectId) -> Option<Flat> {
    if id == active(p) {
        return Some(flatten(p));
    }
    if id == p.id {
        return Some(main_flat(p));
    }
    let v = p.variants.get(id)?;
    let mut flat = main_flat(p);
    apply(&mut flat, &v.overrides);
    Some(flat)
}

/// Différences d'une variante avec la principale.
pub fn overrides(p: &Project, id: ProjectId) -> Option<BTreeMap<String, Entry>> {
    if id == p.id {
        return Some(BTreeMap::new());
    }
    if id == active(p) {
        let flat = flatten(p);
        return Some(
            p.variants
                .main_patch
                .keys()
                .map(|k| (k.clone(), Entry::of(flat.get(k))))
                .collect(),
        );
    }
    p.variants.get(id).map(|v| v.overrides.clone())
}

/// Projet tel qu'il est dans une variante (pour la comparer sans basculer).
pub fn materialize(p: &Project, id: ProjectId) -> Result<Option<Project>, VariantError> {
    let Some(flat) = variant_flat(p, id) else {
        return Ok(None);
    };
    rebuild(p, &flat).map(Some)
}

/// Bascule sur une variante existante : le corps devient cette variante (REQ-03).
pub fn switch(p: &mut Project, id: ProjectId) -> Result<(), VariantError> {
    let current = active(p);
    if id == current {
        return Ok(());
    }
    let main = main_flat(p);
    // La courante range ses différences.
    if current != p.id {
        let mine = overrides(p, current).unwrap_or_default();
        if let Some(v) = p.variants.list.iter_mut().find(|v| v.id == current) {
            v.overrides = mine;
        }
    }
    let mut body = main.clone();
    let mut patch = BTreeMap::new();
    if id != p.id {
        let v = p
            .variants
            .list
            .iter_mut()
            .find(|v| v.id == id)
            .ok_or_else(|| VariantError(format!("variante {id} inconnue")))?;
        let theirs = std::mem::take(&mut v.overrides);
        for k in theirs.keys() {
            patch.insert(k.clone(), Entry::of(main.get(k)));
        }
        apply(&mut body, &theirs);
    }
    let mut next = rebuild(p, &body)?;
    next.variants = p.variants.clone();
    next.variants.active = (id != p.id).then_some(id);
    next.variants.main_patch = patch;
    *p = next;
    Ok(())
}

/// Ce qu'il faut remettre en plus d'une bascule pour l'annuler exactement : la bascule range les
/// différences au plus court et renumérote les listes. Les variantes qu'elle ne touche pas n'y
/// sont pas.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Back {
    /// Entrées de la variante d'avant que la bascule seule ne rend pas à l'identique (rang d'un
    /// élément dans sa liste).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub body: BTreeMap<String, Entry>,
    /// Version principale des entrées modifiées par la variante d'avant (vide : la principale).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub main_patch: BTreeMap<String, Entry>,
    /// Différences rangées de la variante montrée par la bascule (vide : la principale).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overrides: BTreeMap<String, Entry>,
}

/// Prépare le retour à `before` depuis `after`, projet qui a encore toutes ses variantes.
pub fn back(before: &Project, mut after: Project) -> Result<Back, VariantError> {
    let shown = active(&after);
    switch(&mut after, active(before))?;
    let (old, now) = (flatten(before), flatten(&after));
    let changed = old
        .keys()
        .chain(now.keys())
        .filter(|k| old.get(*k) != now.get(*k));
    let shown = before.variants.get(shown);
    Ok(Back {
        body: changed
            .map(|k| (k.clone(), Entry::of(old.get(k))))
            .collect(),
        main_patch: before.variants.main_patch.clone(),
        overrides: shown.map(|v| v.overrides.clone()).unwrap_or_default(),
    })
}

/// Bascule sur `to` et y remet `back`. Rend `false`, sans rien changer, quand il ne va pas avec
/// ces deux variantes : la principale n'a pas de différences.
pub fn switch_back(p: &mut Project, to: ProjectId, back: &Back) -> Result<bool, VariantError> {
    let from = active(p);
    if (from == p.id && !back.overrides.is_empty()) || (to == p.id && !back.main_patch.is_empty()) {
        return Ok(false);
    }
    let mut next = p.clone();
    switch(&mut next, to)?;
    if !back.body.is_empty() {
        let mut flat = flatten(&next);
        apply(&mut flat, &back.body);
        next = rebuild(&next, &flat)?;
    }
    next.variants.main_patch = back.main_patch.clone();
    if from != to {
        if let Some(v) = next.variants.list.iter_mut().find(|v| v.id == from) {
            v.overrides = back.overrides.clone();
        }
    }
    *p = next;
    Ok(true)
}

/// Suivi après une commande : `before` est l'état d'avant, `after` celui d'après. Les entrées
/// modifiées pour la première fois dans la variante courante y gardent leur version
/// principale ; une entrée revenue à sa version principale (annulation) n'est plus une
/// différence.
pub fn track(before: &Project, after: &mut Project) {
    if after.variants.active.is_none() {
        return;
    }
    let old = flatten(before);
    let new = flatten(after);
    let mut patch = std::mem::take(&mut after.variants.main_patch);
    for k in old.keys().chain(new.keys()) {
        if !patch.contains_key(k) && !same(k, old.get(k), new.get(k)) {
            patch.insert(k.clone(), Entry::of(old.get(k)));
        }
    }
    patch.retain(|k, main| {
        let main = match main {
            Entry::Set(v) => Some(&*v),
            Entry::Removed => None,
        };
        !same(k, main, new.get(k))
    });
    after.variants.main_patch = patch;
}
