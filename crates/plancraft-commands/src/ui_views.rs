//! Onglets de vues de la zone de dessin (S24.3) : `ui.views.open`, `ui.views.close`,
//! `ui.views.list`, `ui.views.split`.
//!
//! Un document ouvert a toujours l'onglet du plan (niveau actif), en premier et sans croix
//! (REQ-01, REQ-05) ; on y ajoute la 3D, des coupes, des élévations et des feuilles (REQ-02),
//! au plus une fois chacune (REQ-03). La zone de dessin peut être partagée en deux moitiés
//! (REQ-07). Ces commandes sont de session : aucune opération d'historique, rien dans le
//! projet (INV-3) ; les onglets d'un projet enregistré sont gardés hors du projet, dans le
//! stockage de l'application (`ui/tabs/<empreinte du chemin>.json`, REQ-13), sans leurs titres
//! et avec l'identifiant du projet : un autre projet enregistré au même endroit ne les reprend
//! pas. Un onglet dont la vue a été supprimée du projet disparaît (REQ-12).

use plancraft_model::Project;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Identifiant de l'onglet du plan.
pub const PLAN_TAB: &str = "plan";
/// Bornes du partage de la zone de dessin (REQ-07).
pub const MIN_RATIO: f64 = 0.2;
pub const MAX_RATIO: f64 = 0.8;

/// Type de vue d'un onglet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    Plan,
    #[serde(rename = "3d")]
    View3d,
    Section,
    Elevation,
    Sheet,
    /// Plan de masse (S20.3).
    SitePlan,
}

/// Moitié de la zone de dessin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Pane {
    #[default]
    Left,
    Right,
}

/// Onglet ouvert.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Tab {
    pub tab_id: String,
    pub kind: ViewKind,
    /// Vue du projet (coupe, élévation, feuille, plan de masse) ; la vue 3D `3d` ; absent pour le plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Titre traduit.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub pane: Pane,
}

/// Onglet actif de chaque moitié.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Active {
    pub left: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<String>,
}

/// Onglets d'un document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ViewTabs {
    pub tabs: Vec<Tab>,
    pub split: bool,
    pub ratio: f64,
    pub active: Active,
    /// Métiers masqués à l'écran, par vue plan (S24.21) ; identifiants de
    /// [`crate::visibility::Trade`], un inconnu est ignoré.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub hidden_trades: std::collections::BTreeMap<String, Vec<String>>,
    /// Objets masqués un à un à l'écran, par vue plan (S24.22).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub hidden_objects: std::collections::BTreeMap<String, Vec<plancraft_model::ProjectId>>,
    /// Objets montrés malgré leur métier masqué, par vue plan.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub shown_objects: std::collections::BTreeMap<String, Vec<plancraft_model::ProjectId>>,
    /// Sélection mise de côté par un métier masqué ; propre à la session.
    #[serde(skip)]
    pub set_aside: crate::visibility::SetAside,
}

fn plan_tab(p: &Project) -> Tab {
    Tab {
        tab_id: PLAN_TAB.into(),
        kind: ViewKind::Plan,
        id: None,
        title: crate::i18n::translate(&p.language, "views-tab-plan", &Default::default()),
        pane: Pane::Left,
    }
}

impl ViewTabs {
    fn new(p: &Project) -> Self {
        Self {
            tabs: vec![plan_tab(p)],
            split: false,
            ratio: 0.5,
            active: Active {
                left: PLAN_TAB.into(),
                right: None,
            },
            hidden_trades: Default::default(),
            hidden_objects: Default::default(),
            shown_objects: Default::default(),
            set_aside: Default::default(),
        }
    }

    /// Retire les onglets dont la vue n'existe plus, retitre les autres, répare les onglets
    /// actifs (REQ-12).
    fn clean(mut self, p: &Project) -> Self {
        self.tabs.retain(|t| t.tab_id != PLAN_TAB);
        self.tabs
            .retain_mut(|t| match title(p, t.kind, t.id.as_deref()) {
                Some(title) => {
                    t.title = title;
                    true
                }
                None => false,
            });
        self.tabs.insert(0, plan_tab(p));
        if !self.split {
            for t in &mut self.tabs {
                t.pane = Pane::Left;
            }
        }
        let has = |id: &str, pane: Pane| self.tabs.iter().any(|t| t.tab_id == id && t.pane == pane);
        if !has(&self.active.left, Pane::Left) {
            self.active.left = PLAN_TAB.into();
        }
        if self.split {
            let right_ok = self
                .active
                .right
                .as_deref()
                .is_some_and(|r| has(r, Pane::Right));
            if !right_ok {
                self.active.right = self
                    .tabs
                    .iter()
                    .rev()
                    .find(|t| t.pane == Pane::Right)
                    .map(|t| t.tab_id.clone());
            }
            if self.active.right.is_none() {
                self.split = false;
                self.active.right = None;
            }
        } else {
            self.active.right = None;
        }
        self.ratio = self.ratio.clamp(MIN_RATIO, MAX_RATIO);
        self
    }
}

/// Titre traduit de la vue, `None` si elle n'existe pas dans le projet.
fn title(p: &Project, kind: ViewKind, id: Option<&str>) -> Option<String> {
    let parsed = id.and_then(|i| i.parse::<plancraft_model::ProjectId>().ok());
    match kind {
        ViewKind::Plan => Some(crate::i18n::translate(
            &p.language,
            "views-tab-plan",
            &Default::default(),
        )),
        ViewKind::View3d => Some(crate::i18n::translate(
            &p.language,
            "views-tab-3d",
            &Default::default(),
        )),
        ViewKind::Section => p
            .sections
            .iter()
            .find(|s| Some(s.id) == parsed)
            .map(|s| s.name.clone()),
        ViewKind::Elevation => p
            .elevations
            .iter()
            .find(|e| Some(e.id) == parsed)
            .map(|e| e.name.clone()),
        ViewKind::Sheet => p
            .sheets
            .iter()
            .find(|s| Some(s.id) == parsed)
            .map(|s| s.name.clone()),
        ViewKind::SitePlan => crate::siteplan::by_view(p, id?).map(|s| s.name.clone()),
    }
}

/// Empreinte (FNV-1a 64 bits) du chemin du projet, nom du fichier de ses onglets.
fn fingerprint(path: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in path.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn storage_key(path: &str) -> String {
    format!("ui/tabs/{}.json", fingerprint(path))
}

/// Onglets gardés hors du projet.
#[derive(Serialize, Deserialize)]
struct Stored {
    /// Projet de ces onglets ; absent des fichiers d'avant S24.21.
    #[serde(default)]
    project_id: Option<plancraft_model::ProjectId>,
    #[serde(flatten)]
    tabs: ViewTabs,
}

fn stored(ws: &Workspace, doc: &str) -> Option<ViewTabs> {
    let d = ws.docs.get(doc)?;
    let bytes = ws.env().data_read(&storage_key(d.path.as_ref()?)).ok()?;
    let s: Stored = serde_json::from_slice(&bytes).ok()?;
    let same = s.project_id.is_none_or(|id| id == d.project.id);
    same.then_some(s.tabs)
}

/// Oublie les onglets gardés pour le fichier `path` (`recent.forget`).
pub(crate) fn forget(ws: &Workspace, path: &str) {
    let _ = ws.env().data_delete(&storage_key(path));
}

/// Onglets du document : ceux de la session, sinon ceux gardés pour ce projet, sinon le plan
/// seul (REQ-01, REQ-13).
pub fn tabs(ws: &Workspace, doc: &str) -> Result<ViewTabs, CommandError> {
    let p = &ws.doc(doc)?.project;
    let base = ws.ui_views.get(doc).cloned().or_else(|| stored(ws, doc));
    Ok(base.unwrap_or_else(|| ViewTabs::new(p)).clean(p))
}

pub(crate) fn store(ws: &mut Workspace, doc: &str, tabs: ViewTabs) {
    let file = ws
        .docs
        .get(doc)
        .and_then(|d| Some((storage_key(d.path.as_ref()?), d.project.id)));
    if let Some((key, id)) = file {
        let mut kept = Stored {
            project_id: Some(id),
            tabs: tabs.clone(),
        };
        // Les titres viennent du projet : ils n'ont pas à en sortir.
        kept.tabs.tabs.iter_mut().for_each(|t| t.title.clear());
        let bytes = serde_json::to_vec(&kept).expect("onglets sérialisables");
        // Hôte sans stockage : les onglets restent ceux de la session.
        let _ = ws.env().data_write(&key, &bytes);
    }
    ws.ui_views.insert(doc.to_owned(), tabs);
}

// --- ui.views.list ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocInput {
    /// Document visé.
    pub doc: String,
}

/// `ui.views.list` : onglets ouverts, partage, onglets actifs.
pub struct UiViewsList;
impl CommandInfo for UiViewsList {
    type Input = DocInput;
    type Output = ViewTabs;
    const NAME: &'static str = "ui.views.list";
    const SUMMARY_KEY: &'static str = "ui-views-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"tabs": [{"tab_id": "plan", "kind": "plan", "title": "Plan", "pane": "left"}], "split": false, "ratio": 0.5, "active": {"left": "plan"}}"#,
    }];
}
impl Query<Workspace> for UiViewsList {
    fn run(&self, input: DocInput, ws: &Workspace) -> Result<ViewTabs, CommandError> {
        tabs(ws, &input.doc)
    }
}

// --- ui.views.open ------------------------------------------------------------------------------

/// Vue à ouvrir.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewRef {
    pub kind: ViewKind,
    /// Identifiant de la coupe, de l'élévation, de la feuille ou du plan de masse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenInput {
    /// Document visé.
    pub doc: String,
    pub view: ViewRef,
    /// Moitié où ouvrir l'onglet ; `right` partage la zone de dessin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<Pane>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct OpenOutput {
    pub tab_id: String,
    pub title: String,
}

/// `ui.views.open` (REQ-02 à REQ-04).
pub struct UiViewsOpen;
impl CommandInfo for UiViewsOpen {
    type Input = OpenInput;
    type Output = OpenOutput;
    const NAME: &'static str = "ui.views.open";
    const SUMMARY_KEY: &'static str = "ui-views-open-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "view": {"kind": "3d"}}"#,
        output: r#"{"tab_id": "3d", "title": "3D"}"#,
    }];
}
impl Session<Workspace> for UiViewsOpen {
    fn run(&self, input: OpenInput, ws: &mut Workspace) -> Result<OpenOutput, CommandError> {
        let mut t = tabs(ws, &input.doc)?;
        let p = &ws.doc(&input.doc)?.project;
        let (tab_id, id) = match input.view.kind {
            ViewKind::Plan => (PLAN_TAB.to_owned(), None),
            ViewKind::View3d => {
                let id = input
                    .view
                    .id
                    .clone()
                    .unwrap_or_else(|| crate::view3d::DEFAULT_VIEW_3D.into());
                (id.clone(), Some(id))
            }
            _ => {
                let Some(id) = input.view.id.clone() else {
                    return Err(CommandError::new(crate::codes::INVALID_INPUT)
                        .param("command", Self::NAME)
                        .param("field", "view.id")
                        .at("/view/id"));
                };
                (id.clone(), Some(id))
            }
        };
        let title = title(p, input.view.kind, id.as_deref())
            .ok_or_else(|| crate::view::view_not_found(id.as_deref().unwrap_or_default()))?;
        let pane = match input.pane {
            Some(pane) => pane,
            None => t
                .tabs
                .iter()
                .find(|x| x.tab_id == tab_id)
                .map(|x| x.pane)
                .unwrap_or(Pane::Left),
        };
        if tab_id != PLAN_TAB {
            match t.tabs.iter_mut().find(|x| x.tab_id == tab_id) {
                Some(x) => x.pane = pane,
                None => t.tabs.push(Tab {
                    tab_id: tab_id.clone(),
                    kind: input.view.kind,
                    id,
                    title: title.clone(),
                    pane,
                }),
            }
        }
        match pane {
            Pane::Left => t.active.left = tab_id.clone(),
            Pane::Right => {
                t.split = true;
                t.active.right = Some(tab_id.clone());
            }
        }
        let p = &ws.doc(&input.doc)?.project;
        let t = t.clean(p);
        store(ws, &input.doc, t);
        Ok(OpenOutput { tab_id, title })
    }
}

// --- ui.views.close -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CloseInput {
    /// Document visé.
    pub doc: String,
    pub tab_id: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CloseOutput {
    /// Onglets restants.
    pub tabs: Vec<String>,
}

/// `ui.views.close` (REQ-05) : l'onglet du plan ne se ferme pas.
pub struct UiViewsClose;
impl CommandInfo for UiViewsClose {
    type Input = CloseInput;
    type Output = CloseOutput;
    const NAME: &'static str = "ui.views.close";
    const SUMMARY_KEY: &'static str = "ui-views-close-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "tab_not_found", "tab_not_closable"];
}
impl Session<Workspace> for UiViewsClose {
    fn run(&self, input: CloseInput, ws: &mut Workspace) -> Result<CloseOutput, CommandError> {
        let mut t = tabs(ws, &input.doc)?;
        if input.tab_id == PLAN_TAB {
            return Err(CommandError::new("tab_not_closable")
                .param("tab_id", input.tab_id)
                .at("/tab_id"));
        }
        let before = t.tabs.len();
        t.tabs.retain(|x| x.tab_id != input.tab_id);
        if t.tabs.len() == before {
            return Err(CommandError::new("tab_not_found")
                .param("tab_id", input.tab_id)
                .at("/tab_id"));
        }
        let p = &ws.doc(&input.doc)?.project;
        let t = t.clean(p);
        let out = CloseOutput {
            tabs: t.tabs.iter().map(|x| x.tab_id.clone()).collect(),
        };
        store(ws, &input.doc, t);
        Ok(out)
    }
}

// --- ui.views.split -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SplitInput {
    /// Document visé.
    pub doc: String,
    pub split: bool,
    /// Part de la moitié gauche, ramenée entre 0,2 et 0,8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SplitOutput {
    pub split: bool,
    pub ratio: f64,
}

/// `ui.views.split` (REQ-07) : partage la zone de dessin, le plan à gauche ; la moitié droite
/// montre la vue qui était active, sinon le dernier onglet ouvert, sinon la 3D.
pub struct UiViewsSplit;
impl CommandInfo for UiViewsSplit {
    type Input = SplitInput;
    type Output = SplitOutput;
    const NAME: &'static str = "ui.views.split";
    const SUMMARY_KEY: &'static str = "ui-views-split-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "split": true}"#,
        output: r#"{"split": true, "ratio": 0.5}"#,
    }];
}
impl Session<Workspace> for UiViewsSplit {
    fn run(&self, input: SplitInput, ws: &mut Workspace) -> Result<SplitOutput, CommandError> {
        let mut t = tabs(ws, &input.doc)?;
        if let Some(r) = input.ratio {
            if !r.is_finite() {
                return Err(CommandError::new(crate::codes::INVALID_INPUT)
                    .param("command", Self::NAME)
                    .param("field", "ratio")
                    .at("/ratio"));
            }
            t.ratio = r.clamp(MIN_RATIO, MAX_RATIO);
        }
        if input.split && !t.split {
            let left = t.active.left.clone();
            // Une autre vue à gauche : elle passe à droite, le plan à gauche ; le plan à gauche :
            // le dernier onglet ouvert à droite.
            let pick = if left != PLAN_TAB {
                t.active.left = PLAN_TAB.into();
                Some(left.clone())
            } else {
                t.tabs
                    .iter()
                    .rev()
                    .find(|x| x.tab_id != left)
                    .map(|x| x.tab_id.clone())
            };
            match pick {
                Some(id) => {
                    if let Some(x) = t.tabs.iter_mut().find(|x| x.tab_id == id) {
                        x.pane = Pane::Right;
                    }
                    t.active.right = Some(id);
                    t.split = true;
                }
                // Rien d'autre à montrer : la 3D à droite.
                None => {
                    t.tabs.push(Tab {
                        tab_id: crate::view3d::DEFAULT_VIEW_3D.into(),
                        kind: ViewKind::View3d,
                        id: Some(crate::view3d::DEFAULT_VIEW_3D.into()),
                        title: String::new(),
                        pane: Pane::Right,
                    });
                    t.active.right = Some(crate::view3d::DEFAULT_VIEW_3D.into());
                    t.split = true;
                }
            }
        } else if !input.split {
            t.split = false;
        }
        let p = &ws.doc(&input.doc)?.project;
        let t = t.clean(p);
        let out = SplitOutput {
            split: t.split,
            ratio: t.ratio,
        };
        store(ws, &input.doc, t);
        Ok(out)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(UiViewsList)?;
    reg.register_session(UiViewsOpen)?;
    reg.register_session(UiViewsClose)?;
    reg.register_session(UiViewsSplit)
}
