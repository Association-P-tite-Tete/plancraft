//! Plan par métier (S24.21) : `view.visibility.get`, `view.visibility.set`.
//!
//! Une vue plan montre ou masque à l'écran les objets d'un métier. C'est un réglage d'affichage
//! de session : ni le projet ni son historique ne changent (INV-3), les feuilles, les exports
//! et les vues enregistrées l'ignorent. Il est gardé avec les onglets de vues du projet
//! ([`crate::ui_views`]), hors du fichier. Un calque masqué (S01.5) le reste quoi qu'il arrive.
//! Un objet se masque aussi un à un (S24.22), un mur avec ce qu'il porte.
//!
//! [`Trade::of_kind`] est la seule table qui range un type d'objet dans un métier.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_model::{LayerCategory, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Métier montré ou masqué dans un plan ; mêmes identifiants que les métiers du rail
/// ([`crate::tools::TRADES`]), donc mêmes couleurs.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Trade {
    /// Murs, cloisons, doublages, portes et fenêtres, planchers, escaliers, toitures.
    Structure,
    /// Pièces, leurs étiquettes et leurs calepinages.
    Rooms,
    /// Appareils électriques, liaisons et circuits.
    Electricity,
    /// Réseaux d'eau, production d'eau chaude, chauffage et ventilation (S19.1).
    Water,
    /// Aménagement : cuisine, bains et mobilier.
    KitchenBath,
    /// Cotes, textes, repères de coupe et d'élévation.
    Dimensions,
}

impl Trade {
    /// Tous les métiers, dans l'ordre des boutons (REQ-01).
    pub const ALL: [Trade; 6] = [
        Self::Structure,
        Self::Rooms,
        Self::Electricity,
        Self::Water,
        Self::KitchenBath,
        Self::Dimensions,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Structure => "structure",
            Self::Rooms => "rooms",
            Self::Electricity => "electricity",
            Self::Water => "water",
            Self::KitchenBath => "kitchen_bath",
            Self::Dimensions => "dimensions",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    /// Métier montré pour un métier du rail : les ouvertures suivent les murs ; `None` : mise en
    /// page et terrain, que les filtres ne masquent pas.
    pub fn of_rail(trade: &str) -> Option<Self> {
        match trade {
            "openings" | "roof" => Some(Self::Structure),
            "hvac" => Some(Self::Water),
            other => Self::from_id(other),
        }
    }

    /// Métier d'un type d'objet ; `None` : jamais masqué (terrain, désordres de visite).
    pub fn of_kind(kind: &str) -> Option<Self> {
        if let Some(category) = crate::layer::category_of(kind) {
            return Some(match category {
                LayerCategory::Wall
                | LayerCategory::Opening
                | LayerCategory::Slab
                | LayerCategory::Stair => Self::Structure,
                LayerCategory::Room => Self::Rooms,
                LayerCategory::Electrical => Self::Electricity,
                LayerCategory::Plumbing => Self::Water,
                LayerCategory::Furniture => Self::KitchenBath,
                LayerCategory::Dimension | LayerCategory::Text => Self::Dimensions,
            });
        }
        match kind {
            "roof" | "railing" | "drop_ceiling" | "boxing" => Some(Self::Structure),
            "floor_layout" => Some(Self::Rooms),
            "electrical_link" | "electrical_panel" | "circuit" => Some(Self::Electricity),
            "dimension" | "annotation" | "section" | "elevation" => Some(Self::Dimensions),
            _ => None,
        }
    }

    /// Métier d'un article de la bibliothèque : un appareil sanitaire fait partie de
    /// l'aménagement, la production et la réserve d'eau du métier Eau. Un appareil sanitaire
    /// suit aussi l'eau ([`Self::all_of_item`]).
    pub fn of_item(item: &crate::library::Item) -> Self {
        let network = matches!(item.subcategory.as_str(), "heating" | "utility" | "water");
        match item.layer {
            crate::library::ObjectLayer::Plumbing if network => Self::Water,
            _ => Self::KitchenBath,
        }
    }

    /// Métiers qui montrent un article : un appareil sanitaire se voit avec l'aménagement comme
    /// avec l'eau, tout autre article avec son seul métier.
    pub fn all_of_item(item: &crate::library::Item) -> Vec<Self> {
        let trade = Self::of_item(item);
        if trade == Self::KitchenBath && item.layer == crate::library::ObjectLayer::Plumbing {
            vec![Self::Water, trade]
        } else {
            vec![trade]
        }
    }
}

/// Objets rangés dans un métier : identifiant, niveau quand l'objet en a un, métier. Un objet
/// que montrent plusieurs métiers y figure une fois par métier.
pub fn objects(p: &Project) -> Vec<(ProjectId, Option<ProjectId>, Trade)> {
    let mut out = Vec::new();
    let mut push = |level: Option<ProjectId>, kind: &str, id: ProjectId| {
        if let Some(t) = Trade::of_kind(kind) {
            out.push((id, level, t));
        }
    };
    for l in &p.levels {
        let at = Some(l.id);
        for w in &l.walls {
            push(at, "wall", w.id);
            w.openings.iter().for_each(|o| push(at, "opening", o.id));
            w.niches.iter().for_each(|n| push(at, "niche", n.id));
            w.linings.iter().for_each(|x| push(at, "lining", x.id));
        }
        l.rooms.iter().for_each(|r| push(at, "room", r.id));
        l.floor_layouts
            .iter()
            .for_each(|x| push(at, "floor_layout", x.id));
        l.slabs.iter().for_each(|s| push(at, "slab", s.id));
        l.slab_openings
            .iter()
            .for_each(|o| push(at, "slab_opening", o.id));
        l.stairs.iter().for_each(|s| push(at, "stair", s.id));
        l.roofs.iter().for_each(|r| push(at, "roof", r.id));
        l.railings.iter().for_each(|r| push(at, "railing", r.id));
        l.drop_ceilings
            .iter()
            .for_each(|d| push(at, "drop_ceiling", d.id));
        l.boxings.iter().for_each(|b| push(at, "boxing", b.id));
        l.electrical_devices
            .iter()
            .for_each(|d| push(at, "electrical", d.id));
        l.pipes.iter().for_each(|x| push(at, "pipe", x.id));
        l.hvac.iter().for_each(|x| push(at, "hvac", x.id));
        l.cabinets.iter().for_each(|x| push(at, "cabinet", x.id));
        l.worktops.iter().for_each(|x| push(at, "worktop", x.id));
        l.appliances
            .iter()
            .for_each(|x| push(at, "appliance", x.id));
    }
    p.electrical_links
        .iter()
        .for_each(|k| push(None, "electrical_link", k.id));
    for x in &p.electrical_panels {
        push(Some(x.level_id), "electrical_panel", x.id);
        x.circuits.iter().for_each(|c| push(None, "circuit", c.id));
    }
    p.sections
        .iter()
        .for_each(|s| push(Some(s.level_id), "section", s.id));
    p.elevations
        .iter()
        .for_each(|e| push(None, "elevation", e.id));
    for (view, d) in &p.dimensions {
        d.manual
            .iter()
            .for_each(|x| push(Some(*view), "dimension", x.id));
        d.level_marks
            .iter()
            .for_each(|x| push(Some(*view), "dimension", x.id));
    }
    for (view, a) in &p.annotations {
        let at = Some(*view);
        a.texts.iter().for_each(|x| push(at, "annotation", x.id));
        a.leaders.iter().for_each(|x| push(at, "annotation", x.id));
        a.legends.iter().for_each(|x| push(at, "annotation", x.id));
    }
    for l in &p.levels {
        for o in &l.objects {
            let trades = crate::object::item_of(o)
                .map_or_else(|| vec![Trade::KitchenBath], Trade::all_of_item);
            out.extend(trades.into_iter().map(|t| (o.id, Some(l.id), t)));
        }
    }
    out
}

/// Objets que masquent les métiers `hidden` : ceux dont aucun métier n'est montré.
pub fn masked(p: &Project, hidden: &BTreeSet<Trade>) -> BTreeSet<ProjectId> {
    if hidden.is_empty() {
        return BTreeSet::new();
    }
    let (off, on): (Vec<_>, Vec<_>) = objects(p)
        .into_iter()
        .partition(|(_, _, t)| hidden.contains(t));
    let on: BTreeSet<ProjectId> = on.into_iter().map(|(id, ..)| id).collect();
    let off = off.into_iter().map(|(id, ..)| id);
    off.filter(|id| !on.contains(id)).collect()
}

/// Ce qu'une vue plan masque à l'écran ; vide si tout est montré.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hidden {
    pub trades: BTreeSet<Trade>,
    /// Objets masqués un à un (S24.22/REQ-09) ; un mur emporte ce qu'il porte.
    pub objects: BTreeSet<ProjectId>,
    /// Métiers masqués sauf quelques objets : absents de `trades`, leurs autres objets sont dans
    /// `objects`. Ce qui n'est pas un objet, comme une cote automatique, reste masqué.
    pub partial: BTreeSet<Trade>,
    /// Objets montrés un à un malgré leur métier masqué.
    shown: BTreeSet<ProjectId>,
}

impl Hidden {
    pub fn is_empty(&self) -> bool {
        self.trades.is_empty() && self.objects.is_empty()
    }

    /// Même affichage sans exception : un métier dont un objet est montré quand même n'est plus
    /// masqué, ses autres objets le sont un à un.
    fn resolved(mut self, p: &Project) -> Self {
        if self.shown.is_empty() {
            return self;
        }
        let all = objects(p);
        let off = masked(p, &self.trades);
        let shown = std::mem::take(&mut self.shown);
        let split: BTreeSet<Trade> = all
            .iter()
            .filter(|(id, ..)| off.contains(id) && shown.contains(id))
            .map(|(_, _, t)| *t)
            .collect();
        self.trades.retain(|t| !split.contains(t));
        self.objects.extend(
            all.iter()
                .filter(|(id, _, t)| split.contains(t) && off.contains(id) && !shown.contains(id))
                .map(|(id, ..)| *id),
        );
        self.partial = split;
        self
    }

    /// Oublie les exceptions des métiers qui ne sont plus masqués.
    fn forget_shown(&mut self, p: &Project) {
        if !self.shown.is_empty() {
            let off = masked(p, &self.trades);
            self.shown.retain(|id| off.contains(id));
        }
    }

    /// Objets que la vue ne dessine pas : aucun de leurs métiers n'est montré, ou ils sont
    /// masqués un à un, eux ou le mur qui les porte.
    pub fn masked(&self, p: &Project) -> BTreeSet<ProjectId> {
        let mut out = masked(p, &self.trades);
        if !self.objects.is_empty() {
            let hosted = hosts(p).into_iter();
            out.extend(
                hosted
                    .filter(|(_, w)| self.objects.contains(w))
                    .map(|x| x.0),
            );
            out.extend(&self.objects);
        }
        out
    }

    /// Projet sans les objets masqués un à un ; les métiers se filtrent sur la scène.
    pub fn visible_project<'a>(&self, p: &'a Project) -> std::borrow::Cow<'a, Project> {
        if self.objects.is_empty() {
            return std::borrow::Cow::Borrowed(p);
        }
        let mut v = p.clone();
        crate::layer::retain_objects(&mut v, |id, _| !self.objects.contains(&id));
        std::borrow::Cow::Owned(v)
    }
}

/// Ce que masque la vue plan `view_id` : métiers entiers, puis objets un à un, y compris les
/// autres objets d'un métier dont un seul est montré.
pub fn hidden(ws: &Workspace, doc: &str, view_id: &str) -> Hidden {
    let h = stored(ws, doc, view_id);
    match ws.doc(doc) {
        Ok(d) => h.resolved(&d.project),
        Err(_) => h,
    }
}

/// Réglage de la vue plan `view_id`, tel que l'utilisateur l'a fait.
fn stored(ws: &Workspace, doc: &str, view_id: &str) -> Hidden {
    let of = |t: &crate::ui_views::ViewTabs| Hidden {
        trades: t
            .hidden_trades
            .get(view_id)
            .into_iter()
            .flatten()
            .filter_map(|id| Trade::from_id(id))
            .collect(),
        objects: t
            .hidden_objects
            .get(view_id)
            .into_iter()
            .flatten()
            .copied()
            .collect(),
        partial: BTreeSet::new(),
        shown: t
            .shown_objects
            .get(view_id)
            .into_iter()
            .flatten()
            .copied()
            .collect(),
    };
    match ws.ui_views.get(doc) {
        Some(t) => of(t),
        None => crate::ui_views::tabs(ws, doc).map_or_else(|_| Hidden::default(), |t| of(&t)),
    }
}

/// Sélection mise de côté quand un métier ou un objet se masque : rendue quand il se montre de
/// nouveau, si l'utilisateur n'a rien choisi d'autre ni changé de niveau entre-temps (isoler un
/// métier d'un double-clic l'éteint d'abord).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SetAside {
    level: Option<ProjectId>,
    /// Sélection d'origine.
    all: Vec<ProjectId>,
    /// Ce qu'il en est resté.
    kept: Vec<ProjectId>,
}

/// Masque exactement `hidden` ; ce qui n'est plus dessiné quitte la sélection et y revient quand
/// il se montre de nouveau.
fn hide(ws: &mut Workspace, doc: &str, view_id: &str, hidden: &Hidden) -> Result<(), CommandError> {
    let mut tabs = crate::ui_views::tabs(ws, doc)?;
    if hidden.trades.is_empty() {
        tabs.hidden_trades.remove(view_id);
    } else {
        let ids = hidden.trades.iter().map(|t| t.id().to_owned()).collect();
        tabs.hidden_trades.insert(view_id.to_owned(), ids);
    }
    if hidden.objects.is_empty() {
        tabs.hidden_objects.remove(view_id);
    } else {
        let ids = hidden.objects.iter().copied().collect();
        tabs.hidden_objects.insert(view_id.to_owned(), ids);
    }
    if hidden.shown.is_empty() {
        tabs.shown_objects.remove(view_id);
    } else {
        let ids = hidden.shown.iter().copied().collect();
        tabs.shown_objects.insert(view_id.to_owned(), ids);
    }
    let level = crate::view::view(ws, doc, view_id)?.active_level(&ws.doc(doc)?.project);
    let d = ws.doc_mut(doc)?;
    let all = match std::mem::take(&mut tabs.set_aside) {
        a if a.level == level && a.kept == d.selection => {
            crate::selection::current(&d.project, &a.all)
        }
        _ => d.selection.clone(),
    };
    let off = hidden.clone().resolved(&d.project).masked(&d.project);
    let kept: Vec<ProjectId> = all.iter().copied().filter(|id| !off.contains(id)).collect();
    d.selection.clone_from(&kept);
    if kept != all {
        tabs.set_aside = SetAside { level, all, kept };
    }
    crate::ui_views::store(ws, doc, tabs);
    Ok(())
}

/// Mur de chaque ouverture, niche et doublage.
fn hosts(p: &Project) -> BTreeMap<ProjectId, ProjectId> {
    let walls = p.levels.iter().flat_map(|l| &l.walls);
    walls
        .flat_map(|w| {
            let openings = w.openings.iter().map(|o| o.id);
            let niches = w.niches.iter().map(|n| n.id);
            let linings = w.linings.iter().map(|x| x.id);
            openings
                .chain(niches)
                .chain(linings)
                .map(|id| (id, w.id))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Métiers où tombent les objets que pose l'outil du rail `trade` qui exécute `command`. Un
/// texte suit les cotes d'où qu'il soit posé.
pub fn of_tool(trade: &str, command: &str) -> Vec<Trade> {
    match command {
        "annotation.text" | "annotation.leader" => vec![Trade::Dimensions],
        _ => Trade::of_rail(trade).into_iter().collect(),
    }
}

/// Montre de nouveau les métiers `trades` dans la vue plan (REQ-06). Rend vrai si l'affichage a
/// changé.
pub fn reveal(
    ws: &mut Workspace,
    doc: &str,
    view_id: &str,
    trades: &[Trade],
) -> Result<bool, CommandError> {
    let before = stored(ws, doc, view_id);
    let mut after = before.clone();
    after.trades.retain(|t| !trades.contains(t));
    after.forget_shown(&ws.doc(doc)?.project);
    if after == before {
        return Ok(false);
    }
    hide(ws, doc, view_id, &after)?;
    Ok(true)
}

// --- view.visibility.get --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
    /// Vue plan visée (`plan`).
    pub view_id: String,
}

/// État d'un métier dans la vue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TradeState {
    pub id: Trade,
    /// Dessiné dans la vue.
    pub visible: bool,
    /// Métier masqué dont un objet au moins est montré quand même.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    /// Nombre d'objets de ce métier au niveau affiché.
    pub count: usize,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GetOutput {
    /// Un état par métier, dans l'ordre des boutons.
    pub trades: Vec<TradeState>,
    /// Objets masqués un à un.
    pub hidden: Vec<ProjectId>,
    /// Objets montrés un à un malgré leur métier masqué.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<ProjectId>,
}

/// `view.visibility.get` : métiers montrés et masqués d'une vue plan.
pub struct ViewVisibilityGet;
impl CommandInfo for ViewVisibilityGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "view.visibility.get";
    const SUMMARY_KEY: &'static str = "view-visibility-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "view_id": "plan"}"#,
        output: r#"{"trades": [{"id": "structure", "visible": true, "count": 1}, {"id": "rooms", "visible": true, "count": 0}, {"id": "electricity", "visible": true, "count": 0}, {"id": "water", "visible": true, "count": 0}, {"id": "kitchen_bath", "visible": true, "count": 0}, {"id": "dimensions", "visible": true, "count": 0}], "hidden": []}"#,
    }];
}
impl Query<Workspace> for ViewVisibilityGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        let v = crate::view::view(ws, &input.doc, &input.view_id)?;
        let p = &ws.doc(&input.doc)?.project;
        let level = v.active_level(p);
        let hidden = stored(ws, &input.doc, &input.view_id);
        let whole = hidden.clone().resolved(p).trades;
        let mut counts: BTreeMap<Trade, usize> = BTreeMap::new();
        for (_, at, t) in objects(p) {
            if at.is_some() && at == level {
                *counts.entry(t).or_default() += 1;
            }
        }
        let trades = Trade::ALL
            .into_iter()
            .map(|id| TradeState {
                id,
                visible: !hidden.trades.contains(&id),
                partial: hidden.trades.contains(&id) && !whole.contains(&id),
                count: counts.get(&id).copied().unwrap_or(0),
            })
            .collect();
        Ok(GetOutput {
            trades,
            hidden: existing(p, &hidden.objects),
            shown: existing(p, &hidden.shown),
        })
    }
}

// --- view.visibility.set --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    /// Vue plan visée (`plan`).
    pub view_id: String,
    /// Métiers dessinés, les autres sont masqués ; absent : inchangés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trades: Option<Vec<Trade>>,
    /// Objets à masquer un à un ; un mur emporte ses ouvertures, ses niches et ses doublages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide: Option<Vec<ProjectId>>,
    /// Objets à montrer de nouveau, avec le mur qui les porte ; le reste d'un métier masqué le
    /// reste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetOutput {
    /// Métiers dessinés, dans l'ordre des boutons.
    pub trades: Vec<Trade>,
    /// Objets masqués un à un.
    pub hidden: Vec<ProjectId>,
}

/// Objets de `ids` qui existent encore : un objet supprimé puis rétabli garde son réglage.
fn existing(p: &Project, ids: &BTreeSet<ProjectId>) -> Vec<ProjectId> {
    if ids.is_empty() {
        return Vec::new();
    }
    let known: BTreeSet<ProjectId> = objects(p).into_iter().map(|(id, _, _)| id).collect();
    ids.intersection(&known).copied().collect()
}

/// `view.visibility.set` : choisit les métiers dessinés dans une vue plan (REQ-02, REQ-03).
pub struct ViewVisibilitySet;
impl CommandInfo for ViewVisibilitySet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "view.visibility.set";
    const SUMMARY_KEY: &'static str = "view-visibility-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "object_not_found",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "view_id": "plan", "trades": ["structure", "rooms", "water"]}"#,
        output: r#"{"trades": ["structure", "rooms", "water"], "hidden": []}"#,
    }];
}
impl Session<Workspace> for ViewVisibilitySet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<SetOutput, CommandError> {
        crate::view::view(ws, &input.doc, &input.view_id)?;
        let mut h = stored(ws, &input.doc, &input.view_id);
        if let Some(shown) = &input.trades {
            h.trades = Trade::ALL
                .into_iter()
                .filter(|t| !shown.contains(t))
                .collect();
            h.forget_shown(&ws.doc(&input.doc)?.project);
        }
        if input.hide.is_some() || input.show.is_some() {
            let p = &ws.doc(&input.doc)?.project;
            let trades: BTreeMap<ProjectId, Trade> =
                objects(p).into_iter().map(|(id, _, t)| (id, t)).collect();
            let hosts = hosts(p);
            let check = |ids: &[ProjectId], field: &str| match ids
                .iter()
                .position(|id| !trades.contains_key(id))
            {
                Some(i) => Err(CommandError::new("object_not_found")
                    .param("object_id", ids[i].to_string())
                    .at(format!("/{field}/{i}"))),
                None => Ok(()),
            };
            let hide = input.hide.unwrap_or_default();
            let show = input.show.unwrap_or_default();
            check(&hide, "hide")?;
            check(&show, "show")?;
            for id in hide {
                // Montré malgré son métier masqué : il le rejoint, sans être masqué en plus.
                if !h.shown.remove(&id) {
                    h.objects.insert(id);
                }
                h.shown.retain(|x| hosts.get(x) != Some(&id));
            }
            let by_trade = masked(p, &h.trades);
            for id in &show {
                h.objects.remove(id);
                if let Some(w) = hosts.get(id) {
                    h.objects.remove(w);
                }
                if by_trade.contains(id) {
                    // Un mur revient avec ce qu'il porte, une ouverture avec son mur.
                    h.shown.insert(*id);
                    h.shown.extend(hosts.get(id));
                    let held = hosts.iter().filter(|(_, w)| *w == id);
                    h.shown.extend(held.map(|(x, _)| *x));
                }
            }
        }
        hide(ws, &input.doc, &input.view_id, &h)?;
        Ok(SetOutput {
            trades: Trade::ALL
                .into_iter()
                .filter(|t| !h.trades.contains(t))
                .collect(),
            hidden: existing(&ws.doc(&input.doc)?.project, &h.objects),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ViewVisibilityGet)?;
    reg.register_session(ViewVisibilitySet)
}
