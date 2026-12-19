//! Outils de l'interface déclarés au registre (S14.9) : métier, icône, rang, niveau simple ou
//! avancé, raccourci et valeurs par défaut de chaque outil, rattachés à sa commande.
//!
//! Le rail des métiers et les palettes d'outils sont générés depuis ces déclarations : un outil
//! existe parce qu'une commande le déclare, jamais parce que l'interface le code (INV-2). Une
//! commande peut servir plusieurs outils (prises, interrupteurs et points lumineux appellent
//! `elec.place` avec une sorte différente).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::mode::Mode;
use crate::CommandError;

/// Métiers, dans l'ordre des jetons de design (`trade.*` de `design/tokens.json`) : ordre du
/// rail.
pub const TRADES: &[&str] = &[
    "structure",
    "openings",
    "rooms",
    "electricity",
    "water",
    "kitchen_bath",
    "dimensions",
    "layout",
];

/// Pastille du métier `trade` dans le rail : icône du manifeste (style pastille).
pub fn trade_icon(trade: &str) -> Option<&'static str> {
    Some(match trade {
        "structure" => "metier-structure",
        "openings" => "metier-door",
        "rooms" => "metier-rooms",
        "electricity" => "metier-outlet",
        "water" => "metier-drop",
        "kitchen_bath" => "metier-kitchen",
        "dimensions" => "metier-dims",
        "layout" => "metier-sheet",
        _ => return None,
    })
}

/// Déclaration d'un outil, en code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    /// Identifiant de l'outil (unique) ; nom traduit : clé `tool-<id>`.
    pub id: &'static str,
    /// Commande exécutée par l'outil.
    pub command: &'static str,
    /// Métier : un identifiant de [`TRADES`].
    pub trade: &'static str,
    /// Icône : identifiant du manifeste `assets/icons/manifest.json`.
    pub icon: &'static str,
    /// Rang dans la palette du métier (croissant).
    pub rank: u32,
    pub level: Mode,
    /// Raccourci clavier.
    pub shortcut: Option<&'static str>,
    /// Valeurs passées à la commande par l'outil (objet JSON, vide : aucune).
    pub defaults: &'static str,
}

const fn tool(
    id: &'static str,
    command: &'static str,
    trade: &'static str,
    icon: &'static str,
    rank: u32,
    level: Mode,
) -> ToolSpec {
    ToolSpec {
        id,
        command,
        trade,
        icon,
        rank,
        level,
        shortcut: None,
        defaults: "",
    }
}

const fn key(mut t: ToolSpec, shortcut: &'static str) -> ToolSpec {
    t.shortcut = Some(shortcut);
    t
}

const fn with(mut t: ToolSpec, defaults: &'static str) -> ToolSpec {
    t.defaults = defaults;
    t
}

use Mode::{Advanced, Simple};

/// Outils déclarés (REQ-01).
pub const TOOLS: &[ToolSpec] = &[
    // Structure
    key(
        tool("wall", "wall.create", "structure", "wall", 10, Simple),
        "M",
    ),
    key(
        tool(
            "partition",
            "partition.create",
            "structure",
            "partition",
            20,
            Simple,
        ),
        "C",
    ),
    tool(
        "lining",
        "lining.create",
        "structure",
        "lining",
        30,
        Advanced,
    ),
    tool("slab", "slab.create", "structure", "slab", 40, Advanced),
    tool(
        "shaft",
        "slab_opening.create",
        "structure",
        "shaft",
        50,
        Advanced,
    ),
    tool("stair", "stair.create", "structure", "stair", 60, Simple),
    with(
        tool("roof", "roof.generate", "structure", "roof", 70, Simple),
        r#"{"shape": "gable"}"#,
    ),
    // Ouvertures
    key(
        tool("door", "door.place", "openings", "door", 10, Simple),
        "P",
    ),
    key(
        with(
            tool("window", "window.place", "openings", "window", 20, Simple),
            r#"{"kind": "double"}"#,
        ),
        "F",
    ),
    with(
        tool(
            "frenchdoor",
            "window.place",
            "openings",
            "frenchdoor",
            30,
            Simple,
        ),
        r#"{"kind": "french_door"}"#,
    ),
    // Pièces et surfaces
    tool("rooms", "room.detect", "rooms", "rooms", 10, Simple),
    tool("text", "annotation.text", "rooms", "text", 20, Simple),
    tool("table", "schedule.create", "rooms", "table", 30, Advanced),
    // Électricité
    with(
        tool("outlet", "elec.place", "electricity", "outlet", 10, Simple),
        r#"{"kind": "socket"}"#,
    ),
    with(
        tool("switch", "elec.place", "electricity", "switch", 20, Simple),
        r#"{"kind": "switch"}"#,
    ),
    with(
        tool("light", "elec.place", "electricity", "light", 30, Simple),
        r#"{"kind": "ceiling_light"}"#,
    ),
    tool(
        "panel",
        "elec.panel.create",
        "electricity",
        "panel",
        40,
        Advanced,
    ),
    tool(
        "circuit",
        "elec.circuit.create",
        "electricity",
        "circuit",
        50,
        Advanced,
    ),
    // Eau
    with(
        tool("drop", "plumb.pipe.create", "water", "drop", 10, Advanced),
        r#"{"network": "cold"}"#,
    ),
    with(
        tool("drain", "plumb.pipe.create", "water", "drain", 20, Advanced),
        r#"{"network": "waste"}"#,
    ),
    with(
        tool("sink", "plumb.fixture.place", "water", "sink", 30, Simple),
        r#"{"kind": "washbasin"}"#,
    ),
    with(
        tool("wc", "plumb.fixture.place", "water", "wc", 40, Simple),
        r#"{"kind": "wc"}"#,
    ),
    with(
        tool(
            "shower",
            "plumb.fixture.place",
            "water",
            "shower",
            50,
            Simple,
        ),
        r#"{"kind": "shower"}"#,
    ),
    // Cuisine et bains
    tool(
        "cabinet",
        "kitchen.cabinet.place",
        "kitchen_bath",
        "cabinet",
        10,
        Simple,
    ),
    tool(
        "worktop",
        "kitchen.worktop.create",
        "kitchen_bath",
        "worktop",
        20,
        Simple,
    ),
    with(
        tool(
            "cutout",
            "kitchen.cutout.add",
            "kitchen_bath",
            "cutout",
            24,
            Simple,
        ),
        r#"{"kind": "sink", "width": 800.0, "depth": 450.0}"#,
    ),
    tool(
        "backsplash",
        "kitchen.backsplash.create",
        "kitchen_bath",
        "backsplash",
        26,
        Simple,
    ),
    tool(
        "kitchen",
        "kitchen.appliance.place",
        "kitchen_bath",
        "kitchen",
        30,
        Simple,
    ),
    // Cotation et vues
    key(
        tool(
            "dimension",
            "dimension.create",
            "dimensions",
            "dims",
            10,
            Advanced,
        ),
        "D",
    ),
    tool(
        "measure",
        "dimension.temporary",
        "dimensions",
        "measure",
        20,
        Simple,
    ),
    tool(
        "section",
        "section.create",
        "dimensions",
        "section",
        30,
        Advanced,
    ),
    tool(
        "elevation",
        "elevation.create",
        "dimensions",
        "elevation",
        40,
        Advanced,
    ),
    // Mise en page
    tool("sheet", "sheet.create", "layout", "sheet", 10, Advanced),
];

/// Bloc `tool` d'une commande, tel que `command.list` le rend (REQ-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Tool {
    pub id: String,
    pub trade: String,
    pub icon: String,
    pub rank: u32,
    /// `simple` ou `advanced` : le mode simple masque les outils avancés (REQ-05).
    pub level: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// Valeurs passées à la commande par l'outil.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub defaults: Map<String, Value>,
}

impl ToolSpec {
    pub fn to_tool(&self) -> Tool {
        Tool {
            id: self.id.to_owned(),
            trade: self.trade.to_owned(),
            icon: self.icon.to_owned(),
            rank: self.rank,
            level: self.level,
            shortcut: self.shortcut.map(str::to_owned),
            defaults: if self.defaults.is_empty() {
                Map::new()
            } else {
                serde_json::from_str(self.defaults)
                    .unwrap_or_else(|e| panic!("valeurs de l'outil {} invalides : {e}", self.id))
            },
        }
    }
}

/// Contrôle d'une déclaration d'outil (REQ-07) : métier connu, icône du manifeste, identifiant
/// unique ; l'erreur nomme la commande.
pub fn check(specs: &[ToolSpec]) -> Result<(), CommandError> {
    let icons = crate::icon::icons();
    let mut seen = std::collections::BTreeSet::new();
    for t in specs {
        let fail = |code: &str, field: &str, value: &str| {
            Err(CommandError::new(code)
                .param("command", t.command)
                .param("tool", t.id)
                .param(field, value.to_owned()))
        };
        if !TRADES.contains(&t.trade) {
            return fail("unknown_trade", "trade", t.trade);
        }
        if !icons.iter().any(|i| i.id == t.icon) {
            return fail("unknown_icon", "icon", t.icon);
        }
        if !seen.insert(t.id) {
            return fail("tool_duplicate", "id", t.id);
        }
    }
    Ok(())
}
