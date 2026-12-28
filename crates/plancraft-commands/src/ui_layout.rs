//! Panneaux déclarés de l'interface et leur disposition (S24.2) : `ui.panels.list`,
//! `ui.layout.get`, `ui.layout.set`.
//!
//! Les panneaux sont déclarés en données (`data/ui/panels.json`) : identifiant, composant,
//! icône, emplacement, mode et commandes de lecture qui les rafraîchissent (REQ-01). La
//! disposition (panneaux ouverts par emplacement, onglet actif, tailles) est une préférence de
//! l'utilisateur, gardée dans le stockage de l'application hors du projet (REQ-09, REQ-10) ; un
//! panneau inconnu d'une disposition enregistrée est ignoré (REQ-11).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::mode::{self, Mode};
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Clé du stockage de l'application où la disposition est gardée.
pub const LAYOUT_KEY: &str = "ui/layout-2.json";

/// Disposition enregistrée avant l'arbre des objets (S24.22) : relue une fois, le panneau Objets
/// y prend la première place à droite.
const OLD_LAYOUT_KEY: &str = "ui/layout.json";
const OUTLINE: &str = "outline";

static PANELS: &str = include_str!("../../../data/ui/panels.json");

/// Emplacement d'un panneau dans la fenêtre.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    Left,
    Right,
    Bottom,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Left, Slot::Right, Slot::Bottom];
}

/// Panneau déclaré dans `data/ui/panels.json` (REQ-01).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelDecl {
    pub id: String,
    pub component: String,
    pub icon: String,
    pub slot: Slot,
    pub mode: Mode,
    #[serde(default)]
    pub open: bool,
    pub refresh: Vec<String>,
    /// Page du guide utilisateur du panneau (S25.4) : F1 l'ouvre quand le panneau a le focus.
    pub help_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PanelsFile {
    #[serde(rename = "$schema", default)]
    _schema: Option<String>,
    panels: Vec<PanelDecl>,
}

/// Panneaux déclarés, lus une fois.
pub fn declared() -> &'static [PanelDecl] {
    static P: OnceLock<Vec<PanelDecl>> = OnceLock::new();
    P.get_or_init(|| {
        serde_json::from_str::<PanelsFile>(PANELS)
            .expect("data/ui/panels.json valide")
            .panels
    })
}

fn known(id: &str) -> bool {
    declared().iter().any(|p| p.id == id)
}

// --- ui.panels.list ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Mode de l'interface ; par défaut le mode choisi (`mode.get`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// Langue des noms (`fr` par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

/// Panneau visible, tel que `ui.panels.list` le rend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Panel {
    pub id: String,
    /// Clé du composant dans `apps/shared/ui/panels/registry.js`.
    pub component: String,
    /// Nom traduit (clé `panel-<id>-name`).
    pub name: String,
    pub icon: String,
    /// Emplacement par défaut.
    pub slot: Slot,
    /// Commandes de lecture qui rafraîchissent le panneau.
    pub refresh: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListOutput {
    pub panels: Vec<Panel>,
}

/// Panneaux visibles dans le mode `mode`, noms dans la langue `lang` (REQ-02).
pub fn visible(mode: Mode, lang: &str) -> Vec<Panel> {
    declared()
        .iter()
        .filter(|p| mode::shows(mode, p.mode))
        .map(|p| Panel {
            id: p.id.clone(),
            component: p.component.clone(),
            name: crate::i18n::translate(
                lang,
                &format!("panel-{}-name", p.id.replace('_', "-")),
                &Default::default(),
            ),
            icon: p.icon.clone(),
            slot: p.slot,
            refresh: p.refresh.clone(),
        })
        .collect()
}

/// `ui.panels.list` (REQ-02) : panneaux déclarés visibles dans le mode courant.
pub struct UiPanelsList;
impl CommandInfo for UiPanelsList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "ui.panels.list";
    const SUMMARY_KEY: &'static str = "ui-panels-list-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"mode": "simple"}"#,
        output: r#"{"panels": [{"id": "outline", "component": "outline", "name": "Objets", "icon": "layers", "slot": "right", "refresh": ["project.tree", "view.visibility.get", "selection.get"]}, {"id": "inspector", "component": "inspector", "name": "Propriétés", "icon": "sliders", "slot": "right", "refresh": ["selection.get"]}, {"id": "library", "component": "library", "name": "Bibliothèque", "icon": "metier-furniture", "slot": "right", "refresh": ["library.search", "block.list"]}, {"id": "journal", "component": "journal", "name": "Journal", "icon": "history", "slot": "right", "refresh": ["history.list"]}, {"id": "levels", "component": "levels", "name": "Niveaux et calques", "icon": "levels", "slot": "right", "refresh": ["level.list", "layer.list"]}, {"id": "materials", "component": "materials", "name": "Matériaux", "icon": "brush", "slot": "right", "refresh": ["material.list", "material.areas"]}, {"id": "sheets", "component": "sheets", "name": "Feuilles", "icon": "sheet", "slot": "right", "refresh": ["sheet.list", "view.list"]}, {"id": "diagnostics", "component": "diagnostics", "name": "Diagnostics", "icon": "alert", "slot": "right", "refresh": ["diagnostic.list"]}, {"id": "defects", "component": "defects", "name": "Désordres", "icon": "defect", "slot": "right", "refresh": ["defect.list"]}, {"id": "issues", "component": "issues", "name": "Remarques", "icon": "comment", "slot": "right", "refresh": ["issue.list"]}, {"id": "dossier", "component": "dossier", "name": "Dossier acquéreur", "icon": "export", "slot": "right", "refresh": ["lot.report"]}, {"id": "rooms", "component": "rooms", "name": "Pièces", "icon": "metier-rooms", "slot": "right", "refresh": ["surface.report", "lot.report"]}, {"id": "takeoff", "component": "takeoff", "name": "Métrés", "icon": "table", "slot": "bottom", "refresh": ["takeoff.compute", "estimate.build"]}, {"id": "checks", "component": "checks", "name": "Conformité", "icon": "check", "slot": "right", "refresh": ["checks.run"]}, {"id": "help", "component": "help", "name": "Aide", "icon": "search", "slot": "right", "refresh": []}, {"id": "assistant", "component": "assistant", "name": "Assistant", "icon": "ask", "slot": "right", "refresh": ["assistant.providers"]}, {"id": "energy", "component": "energy", "name": "Énergie", "icon": "metier-hvac", "slot": "bottom", "refresh": ["thermal.report", "ventilation.check"]}, {"id": "site", "component": "site", "name": "Terrain", "icon": "metier-terrain", "slot": "right", "refresh": ["site.get"]}]}"#,
    }];
}

impl Query<Workspace> for UiPanelsList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let mode = input.mode.unwrap_or_else(|| mode::current(ws));
        Ok(ListOutput {
            panels: visible(mode, input.lang.as_deref().unwrap_or("fr")),
        })
    }
}

// --- disposition ------------------------------------------------------------------------------

/// Coin de la vue où se déploie l'éventail d'outils de la tablette (S14.15/REQ-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    #[default]
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::BottomLeft,
        Corner::BottomRight,
        Corner::TopLeft,
        Corner::TopRight,
    ];
}

/// Forme de l'interface, d'après la taille de l'écran et le pointeur (S14.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// Souris et clavier.
    #[default]
    Desktop,
    /// Stylet et doigts : rail replié en éventail.
    Tablet,
    /// Écran tactile étroit.
    Phone,
}

/// Petit côté sous lequel un écran tactile est un téléphone, en pixels de l'interface.
const PHONE_SIDE: f64 = 600.0;

impl Form {
    /// Forme d'un écran de `width` × `height` pixels de l'interface ; `coarse` : le pointeur
    /// principal est un doigt.
    pub fn of(width: f64, height: f64, coarse: bool) -> Self {
        match (coarse, width.min(height) < PHONE_SIDE) {
            (false, _) => Form::Desktop,
            (true, false) => Form::Tablet,
            (true, true) => Form::Phone,
        }
    }
}

/// Disposition des panneaux : ouverts par emplacement, onglet actif, tailles en pixels.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// Panneaux ouverts par emplacement, dans l'ordre des onglets.
    pub slots: BTreeMap<Slot, Vec<String>>,
    /// Onglet actif par emplacement.
    #[serde(default)]
    pub active: BTreeMap<Slot, String>,
    /// Taille de chaque emplacement, en pixels.
    #[serde(default)]
    pub sizes: BTreeMap<Slot, u32>,
    /// Coin de l'éventail d'outils de la tablette.
    #[serde(default)]
    pub fan_corner: Corner,
}

/// Disposition par défaut : panneaux déclarés `open` dans leur emplacement.
pub fn default_layout() -> Layout {
    let mut slots: BTreeMap<Slot, Vec<String>> = Slot::ALL.iter().map(|s| (*s, vec![])).collect();
    for p in declared().iter().filter(|p| p.open) {
        slots.entry(p.slot).or_default().push(p.id.clone());
    }
    let active = slots
        .iter()
        .filter_map(|(s, ids)| ids.first().map(|id| (*s, id.clone())))
        .collect();
    Layout {
        slots,
        active,
        sizes: BTreeMap::new(),
        fan_corner: Corner::default(),
    }
}

/// Retire les panneaux inconnus et les doublons, complète les emplacements et l'onglet actif
/// (REQ-11).
pub fn clean(mut layout: Layout) -> Layout {
    let mut seen = std::collections::BTreeSet::new();
    for slot in Slot::ALL {
        let ids = layout.slots.entry(slot).or_default();
        ids.retain(|id| known(id) && seen.insert(id.clone()));
    }
    let slots = layout.slots.clone();
    layout
        .active
        .retain(|s, id| slots.get(s).is_some_and(|ids| ids.contains(id)));
    for (s, ids) in &slots {
        if let Some(first) = ids.first() {
            layout.active.entry(*s).or_insert_with(|| first.clone());
        }
    }
    layout
}

/// Met le panneau Objets en tête des onglets de droite, sans changer l'onglet actif.
fn with_outline(mut layout: Layout) -> Layout {
    for ids in layout.slots.values_mut() {
        ids.retain(|id| id != OUTLINE);
    }
    let right = layout.slots.entry(Slot::Right).or_default();
    right.insert(0, OUTLINE.to_owned());
    layout
}

/// Disposition enregistrée, nettoyée ; la disposition par défaut si aucune (REQ-10, REQ-11).
pub fn current(ws: &Workspace) -> Layout {
    let read = |key: &str| {
        let bytes = ws.env().data_read(key).ok()?;
        let mut stored: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        // Un coin inconnu ne fait pas perdre les panneaux.
        let corner = stored.get("fan_corner").cloned();
        if corner.is_some_and(|c| serde_json::from_value::<Corner>(c).is_err()) {
            stored.as_object_mut()?.remove("fan_corner");
        }
        serde_json::from_value::<Layout>(stored).ok()
    };
    read(LAYOUT_KEY)
        .or_else(|| read(OLD_LAYOUT_KEY).map(with_outline))
        .map(clean)
        .unwrap_or_else(default_layout)
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {}

/// Disposition et forme de l'interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GetOutput {
    #[serde(flatten)]
    pub layout: Layout,
    /// Forme de l'interface, déduite par l'application ; `desktop` hors de l'application.
    pub form: Form,
}

/// `ui.layout.get` : disposition des panneaux.
pub struct UiLayoutGet;
impl CommandInfo for UiLayoutGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "ui.layout.get";
    const SUMMARY_KEY: &'static str = "ui-layout-get-summary";
}

impl Query<Workspace> for UiLayoutGet {
    fn run(&self, _: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        Ok(GetOutput {
            layout: current(ws),
            form: ws.ui_form,
        })
    }
}

/// Disposition à enregistrer : ce qui est absent, emplacement compris, garde sa valeur.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Panneaux ouverts par emplacement, dans l'ordre des onglets. Un panneau donné ici quitte
    /// l'emplacement où il était.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<BTreeMap<Slot, Vec<String>>>,
    /// Onglet actif par emplacement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<BTreeMap<Slot, String>>,
    /// Taille de chaque emplacement, en pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizes: Option<BTreeMap<Slot, u32>>,
    /// Coin de l'éventail d'outils de la tablette (S14.15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fan_corner: Option<Corner>,
    /// Forme rendue par `ui.layout.get`, acceptée pour renvoyer sa sortie telle quelle et sans
    /// effet : l'application la déduit de l'écran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<Form>,
}

/// `ui.layout.set` (REQ-09) : préférence de l'utilisateur, hors historique et hors projet.
pub struct UiLayoutSet;
impl CommandInfo for UiLayoutSet {
    type Input = SetInput;
    type Output = Layout;
    const NAME: &'static str = "ui.layout.set";
    const SUMMARY_KEY: &'static str = "ui-layout-set-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"slots": {"left": [], "right": ["inspector", "library"], "bottom": []}}"#,
        output: r#"{"slots": {"left": [], "right": ["inspector", "library"], "bottom": []}, "active": {"right": "inspector"}, "sizes": {}, "fan_corner": "bottom_left"}"#,
    }];
}

impl Session<Workspace> for UiLayoutSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<Layout, CommandError> {
        if let Some((slot, id)) = input
            .slots
            .iter()
            .flatten()
            .flat_map(|(s, ids)| ids.iter().map(move |id| (s, id)))
            .find(|(_, id)| !known(id))
        {
            let slot = serde_json::to_value(slot).unwrap_or_default();
            let slot = slot.as_str().unwrap_or_default();
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", format!("slots.{slot}: {id}"))
                .at(format!("/slots/{slot}")));
        }
        let mut layout = current(ws);
        if let Some(slots) = input.slots {
            let moved: Vec<String> = slots.values().flatten().cloned().collect();
            for ids in layout.slots.values_mut() {
                ids.retain(|id| !moved.contains(id));
            }
            layout.slots.extend(slots);
        }
        layout.active.extend(input.active.unwrap_or_default());
        layout.sizes.extend(input.sizes.unwrap_or_default());
        layout.fan_corner = input.fan_corner.unwrap_or(layout.fan_corner);
        let layout = clean(layout);
        let bytes = serde_json::to_vec(&layout).expect("disposition sérialisable");
        // Hôte sans stockage (navigateur sans persistance, tests) : rien n'est gardé.
        let _ = ws.env().data_write(LAYOUT_KEY, &bytes);
        Ok(layout)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(UiPanelsList)?;
    reg.register_query(UiLayoutGet)?;
    reg.register_session(UiLayoutSet)
}
