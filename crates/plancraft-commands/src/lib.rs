//! Registre de commandes de PlanCraft (S02.1).
//!
//! Toute fonction du logiciel est une commande de ce registre (INV-1) : l'interface, la CLI et le
//! serveur MCP l'appellent par son nom avec une entrée JSON validée par son schéma (INV-2).
//! Une commande modifiante rend son inverse pour l'annulation (INV-3) ; les erreurs portent une
//! clé de traduction (INV-6).
//!
//! ```
//! use plancraft_commands::{CommandInfo, Query, Registry, CommandError};
//! use schemars::JsonSchema;
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Deserialize, JsonSchema)]
//! struct In { text: String }
//! #[derive(Serialize, JsonSchema)]
//! struct Out { text: String }
//!
//! struct Echo;
//! impl CommandInfo for Echo {
//!     type Input = In;
//!     type Output = Out;
//!     const NAME: &'static str = "demo.echo";
//!     const SUMMARY_KEY: &'static str = "demo-echo-summary";
//! }
//! impl Query<()> for Echo {
//!     fn run(&self, input: In, _: &()) -> Result<Out, CommandError> {
//!         Ok(Out { text: input.text })
//!     }
//! }
//!
//! let mut reg = Registry::<()>::new();
//! reg.register_query(Echo).unwrap();
//! let out = reg.execute("demo.echo", serde_json::json!({"text": "salut"}), &mut ()).unwrap();
//! assert_eq!(out.output["text"], "salut");
//! ```

pub mod about;
pub mod active_tool;
pub mod annotation;
pub mod anonymize;
pub mod appliance;
pub mod asset_thumbnail;
pub mod assistant;
pub mod audit;
pub mod autosave;
pub mod block;
mod builtin;
pub mod cadastre;
pub mod carrez;
pub mod ceiling;
pub mod checks;
mod command;
mod confined;
pub mod confirm;
pub mod decency;
pub mod defect;
pub mod describe;
pub mod description;
pub mod diagnostic;
pub mod dimension;
pub mod dimension_pick;
pub mod dropceiling;
pub mod dxf;
pub mod edit;
pub mod edit_move;
pub mod elec;
pub mod elec_autoplace;
pub mod elec_bom;
pub mod elec_check;
pub mod elec_circuit;
pub mod elec_link;
pub mod elec_route;
pub mod elevation;
mod error;
pub mod estimate;
pub mod file;
pub mod finish_zone;
pub mod floor_layout;
pub mod framing;
#[cfg(not(target_arch = "wasm32"))]
pub mod fs;
pub mod help;
pub mod history;
#[cfg(not(target_arch = "wasm32"))]
mod http;
pub mod hvac;
pub mod i18n;
pub mod i18n_catalog;
pub mod icon;
mod ids;
pub mod ifc_import;
pub mod ifc_validate;
pub mod imported;
pub mod io;
pub mod issue;
pub mod kept;
#[cfg(not(target_arch = "wasm32"))]
mod keychain;
pub mod keymap;
pub mod kitchen;
pub mod kitchen_services;
pub mod language;
pub mod layer;
pub mod level;
pub mod library;
pub mod lining;
pub mod lining_pose;
pub mod locale;
pub mod lot;
pub mod material;
pub mod mode;
pub mod niche;
pub mod notes;
pub mod object;
pub mod open_any;
pub mod opening;
pub mod opening_handles;
pub mod partition;
pub mod phase;
pub mod pipe;
pub mod planning_area;
pub mod plumb_bom;
pub mod plumbing;
pub mod prefs;
pub mod preview;
pub mod pricebook;
pub mod progress;
pub mod project;
pub mod proposal;
pub mod railing;
pub mod raster;
pub mod recent;
pub mod recovery;
mod registry;
pub mod regulatory;
pub mod replace;
pub mod roof;
pub mod roof_check;
pub mod roof_opening;
pub mod room;
pub mod room_label;
mod rule_measure;
pub mod rules;
pub mod sample;
pub mod saved_view;
pub mod schedule;
pub mod section;
pub mod selection;
pub mod sh3d;
pub mod shares;
pub mod sheet;
pub mod site;
pub mod siteplan;
pub mod sketch;
pub mod slab;
pub mod slab_opening;
pub mod snap;
pub mod spreadsheet;
pub mod stair;
pub mod structure_ui;
pub mod sun;
pub mod surface;
pub mod survey;
pub mod table_export;
pub mod takeoff;
pub mod takeoff_name;
pub mod takeoff_shape;
pub mod template;
pub mod testing;
pub mod text_document;
pub mod theme;
pub mod thermal;
pub mod thermal_check;
pub mod thermal_floor;
pub mod thumbnail;
pub mod titleblock;
pub mod tools;
pub mod trace;
pub mod tree;
pub mod ui_layout;
pub mod ui_views;
pub mod underlay;
pub mod variant;
pub mod ventilation;
pub mod view;
pub mod view3d;
pub mod visibility;
pub mod wall;
pub mod wall_edit;
pub mod wall_roof;
pub mod walltype;
pub mod worktop;

pub use builtin::{DescribeOutput, DescribedExample, ListOutput, ListedCommand};
pub use command::{
    is_valid_name, CommandInfo, Done, Example, Inverse, Kind, Mutation, Origin, Query, Record,
    Session,
};
pub use error::{codes, message_key, CommandError};
pub use progress::Progress;
#[cfg(not(target_arch = "wasm32"))]
pub use project::SystemEnv;
pub use project::{
    registry, Document, Env, HttpRequest, HttpResponse, IoError, Reservation, SaveState, Workspace,
};
pub use registry::{schema, AfterMutation, Guard, MetaFn, MetaFromFn, Outcome, Recorder, Registry};

/// Vrai pour une commande réservée à l'interface et à la CLI : ni agent MCP, ni suite, ni historique
/// ne la lance. Récupération (S25.10), réglages du poste (S25.2, S25.3) et clé de l'assistant
/// intégré (S14.13).
pub fn interface_only(name: &str) -> bool {
    [
        recovery::INTERFACE_ONLY,
        kept::INTERFACE_ONLY,
        prefs::INTERFACE_ONLY,
        keymap::INTERFACE_ONLY,
        assistant::INTERFACE_ONLY,
    ]
    .iter()
    .any(|list| list.contains(&name))
}
