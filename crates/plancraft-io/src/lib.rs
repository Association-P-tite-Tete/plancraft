//! Échanges de PlanCraft (E12).
//!
//! Pour l'instant, le registre des formats ([`registry`], S12.8) : chaque format lu ou écrit, sa
//! version, son niveau de prise en charge, ce qui manque, l'extension, la bibliothèque ou l'outil
//! externe utilisé et sa licence. La table `docs/formats.md` en est générée
//! (`plancraft-cli docs formats`). Les lecteurs et écrivains arrivent avec leurs stories : [`underlay`] lit les fonds de plan
//! (images et pages de PDF, S12.1), [`dxf`] écrit et lit le DXF (S12.4), [`ifc`] écrit l'IFC4 (S12.2) et lit
//! l'IFC4 et l'IFC 4.3 (S12.3), [`print3d`] la maquette imprimable STL et 3MF (S12.17, natif seulement),
//! [`usdz`] écrit la scène 3D en USDZ (S12.14).

pub mod bcf;
pub mod dxf;
pub mod ids;
pub mod ifc;
pub mod mesh;
pub mod metadata;
pub mod photo;
#[cfg(not(target_arch = "wasm32"))]
pub mod print3d;
pub mod registry;
pub mod sh3d;
pub mod underlay;
pub mod usdz;

pub use registry::{filtered, formats, markdown, Direction, Format, Level};
