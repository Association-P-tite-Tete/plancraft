//! Échanges de PlanCraft (E12).
//!
//! Pour l'instant, le registre des formats ([`registry`], S12.8) : chaque format lu ou écrit, sa
//! version, son niveau de prise en charge, ce qui manque, l'extension, la bibliothèque ou l'outil
//! externe utilisé et sa licence. La table `docs/formats.md` en est générée
//! (`plancraft-cli docs formats`). Les lecteurs et écrivains arrivent avec leurs stories : [`underlay`] lit les fonds de plan
//! (images et pages de PDF, S12.1).

pub mod ifc;
pub mod registry;
pub mod underlay;

pub use registry::{filtered, formats, markdown, Direction, Format, Level};
