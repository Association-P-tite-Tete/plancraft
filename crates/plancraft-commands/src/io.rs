//! Formats d'échange (E12) : `io.formats.list` (S12.8), registre des formats de `plancraft-io` ;
//! `export.ifc` (S12.2) ; `import.ifc` vit dans [`crate::ifc_import`] (S12.3).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use plancraft_io::ifc::{Category, Detail};
use plancraft_io::{Direction, Format};
use plancraft_model::{Project, ProjectId, Room, ViewPhase};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FormatsInput {
    /// `read`, `write` ou `both` (formats lus et écrits) ; absent : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FormatsOutput {
    pub formats: Vec<ListedFormat>,
}

/// Format déclaré et commande qui l'écrit (S24.16/REQ-01).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedFormat {
    #[serde(flatten)]
    pub format: Format,
    /// Commande d'export qui écrit ce format, s'il y en a une (`export.pdf`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_command: Option<&'static str>,
    /// Entrée imposée à cette commande pour ce format (`{"format": "svg"}` pour `view.export`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_input: Option<serde_json::Value>,
    /// Extension du fichier écrit par l'export (`.glb` pour glTF), point compris.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_extension: Option<&'static str>,
}

/// Format écrit, commande qui l'écrit, entrée (champ, valeur) qui choisit ce format et
/// extension du fichier écrit.
pub type ExportOf = (
    &'static str,
    &'static str,
    Option<(&'static str, &'static str)>,
    &'static str,
);

/// Commande d'export de chaque format écrit et l'entrée qui choisit ce format (S24.16).
pub const EXPORTS: &[ExportOf] = &[
    ("pdf", "export.pdf", None, ".pdf"),
    ("dxf", "export.dxf", Some(("format", "dxf")), ".dxf"),
    ("dwg", "export.dxf", Some(("format", "dwg")), ".dwg"),
    ("ifc4", "export.ifc", None, ".ifc"),
    ("svg", "view.export", Some(("format", "svg")), ".svg"),
    ("png_view", "view.export", Some(("format", "png")), ".png"),
    ("gltf", "export.gltf", None, ".glb"),
    ("obj", "export.obj", None, ".obj"),
    ("usdz", "export.usdz", None, ".usdz"),
    // STL ou 3MF : `format` reste une option de l'export.
    ("print3d", "export.print3d", None, ".stl"),
    ("bcf", "bcf.export", None, ".bcf"),
];

fn listed(format: Format) -> ListedFormat {
    let export = EXPORTS
        .iter()
        .find(|(id, ..)| *id == format.id)
        .filter(|_| format.direction.covers(Direction::Write));
    ListedFormat {
        export_command: export.map(|(_, c, ..)| *c),
        export_input: export
            .and_then(|(_, _, i, _)| *i)
            .map(|(k, v)| serde_json::json!({ k: v })),
        export_extension: export.map(|(.., e)| *e),
        format,
    }
}

/// `io.formats.list` : formats lus et écrits, version, niveau, manques, bibliothèque, licence
/// (REQ-06).
pub struct IoFormatsList;
impl CommandInfo for IoFormatsList {
    type Input = FormatsInput;
    type Output = FormatsOutput;
    const NAME: &'static str = "io.formats.list";
    const SUMMARY_KEY: &'static str = "io-formats-list-summary";
    const ERRORS: &'static [&'static str] = &[];
}

impl Query<Workspace> for IoFormatsList {
    fn run(&self, input: FormatsInput, _ws: &Workspace) -> Result<FormatsOutput, CommandError> {
        Ok(FormatsOutput {
            formats: plancraft_io::filtered(input.direction)
                .into_iter()
                .map(listed)
                .collect(),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportIfcInput {
    pub doc: String,
    /// Fichier `.ifc` écrit.
    pub path: String,
    /// Schéma IFC : seul `IFC4` est écrit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// Phase exportée (S16.2) ; absente : tout le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
    /// Catégories exportées ; absent : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<Category>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportIfcOutput {
    pub path: String,
    /// Nombre d'entités STEP écrites.
    pub entities: usize,
    /// Objets du projet absents du fichier, parmi les catégories demandées : charpente,
    /// coffrages et plans de travail.
    pub proxies: Vec<ProjectId>,
    /// Objets écrits par catégorie (S12.19).
    pub counts: BTreeMap<Category, usize>,
    pub bytes: u64,
}

/// `export.ifc` : écrit le projet en IFC4 (S12.2), tâche longue par MCP (REQ-12).
pub struct ExportIfc;
impl CommandInfo for ExportIfc {
    type Input = ExportIfcInput;
    type Output = ExportIfcOutput;
    const NAME: &'static str = "export.ifc";
    const SUMMARY_KEY: &'static str = "export-ifc-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "unsupported_schema", "io_error"];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for ExportIfc {
    fn run(&self, input: ExportIfcInput, ws: &Workspace) -> Result<ExportIfcOutput, CommandError> {
        if let Some(s) = &input.schema {
            if !s.eq_ignore_ascii_case(plancraft_io::ifc::SCHEMA) {
                return Err(CommandError::new("unsupported_schema").at("/schema"));
            }
        }
        let d = ws.doc(&input.doc)?;
        let project = crate::phase::visible_project(&d.project, input.phase);
        let include: BTreeSet<Category> = match input.include {
            Some(list) => list.into_iter().collect(),
            None => Category::ALL.into_iter().collect(),
        };
        let options = ifc_options(ws, &project, include);
        ws.progress(0, "export-ifc-summary")?;
        let mut cancelled = None;
        let written = plancraft_io::ifc::write(&project, &options, &mut |done, total| {
            if cancelled.is_none() {
                let pct = (done * 90 / total.max(1)) as u8;
                if let Err(e) = ws.progress(pct, "export-ifc-summary") {
                    cancelled = Some(e);
                }
            }
        });
        if let Some(e) = cancelled {
            return Err(e);
        }
        ws.env()
            .write_file_atomic(&input.path, written.text.as_bytes())
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, "export-ifc-summary")?;
        Ok(ExportIfcOutput {
            path: input.path,
            entities: written.entities,
            proxies: written.proxies,
            counts: written.counts,
            bytes: written.text.len() as u64,
        })
    }
}

/// Réglages de l'export IFC : horodatage, et nom, pièce et pose des objets (S12.19).
pub(crate) fn ifc_options(
    ws: &Workspace,
    p: &Project,
    include: BTreeSet<Category>,
) -> plancraft_io::ifc::Options {
    let lang = crate::notes::language(p);
    let tr = |key: &str| crate::i18n::translate(&lang, key, &serde_json::Map::new());
    let kind = |prefix: &str, v: serde_json::Value| {
        tr(&format!(
            "{prefix}-{}",
            v.as_str().unwrap_or_default().replace('_', "-")
        ))
    };
    let mut details = HashMap::new();
    let mut followed = HashMap::new();
    for level in &p.levels {
        for a in &level.roof_attachments {
            if let Some(roof) = crate::wall_roof::attached_roof(p, level, a.wall_id) {
                followed.insert(a.wall_id, roof);
            }
        }
        let at = |q: [f64; 2]| {
            let inside = |r: &&Room| plancraft_geom::ceiling::contains(&r.polygon, q);
            level.rooms.iter().find(inside).map(|r| r.id)
        };
        let mut add = |id: ProjectId, name: String, room: Option<ProjectId>, more: Detail| {
            details.insert(id, Detail { name, room, ..more });
        };
        let plain = Detail::default;
        for l in level.walls.iter().flat_map(|w| &w.linings) {
            add(l.id, tr("takeoff-category-lining"), None, plain());
        }
        for r in &level.roofs {
            add(r.id, tr("inspector-category-roof"), None, plain());
            for d in &r.dormers {
                add(d.id, tr("inspector-category-dormer"), None, plain());
            }
            for w in &r.windows {
                add(w.id, tr("inspector-category-roof_window"), None, plain());
            }
        }
        for o in &level.slab_openings {
            add(o.id, tr("railing-kind-guard"), None, plain());
        }
        for r in &level.railings {
            let more = Detail {
                base: crate::railing::layout(p, level, r).base,
                ..plain()
            };
            add(r.id, kind("railing-kind", json!(r.kind)), None, more);
        }
        for c in &level.drop_ceilings {
            let ring = plancraft_geom::dropceiling::polygon_of(level, c).first();
            let room = c
                .room_id
                .or_else(|| ring.and_then(|r| at(crate::hvac::centroid(r))));
            add(c.id, tr("takeoff-category-drop-ceiling"), room, plain());
        }
        for o in &level.objects {
            let imported = p.imported_items.iter().find(|i| i.id == o.item_id);
            let name = match imported {
                Some(i) => i.name.clone(),
                None => crate::library::name(&lang, &o.item_id),
            };
            add(o.id, name, at(o.point), plain());
        }
        for c in &level.cabinets {
            let name = kind("kitchen-cabinet-kind", json!(c.kind));
            add(c.id, name, at(c.point), plain());
        }
        for a in &level.appliances {
            let name = kind("kitchen-appliance-kind", json!(a.kind));
            add(a.id, name, at(a.point), plain());
        }
        for d in &level.electrical_devices {
            let room = crate::elec::room_of(level, &p.wall_types, d);
            let more = Detail {
                pose: Some(crate::elec::placement(level, &p.wall_types, d)),
                ..plain()
            };
            add(d.id, kind("elec-kind", json!(d.kind)), room, more);
        }
        for q in &level.pipes {
            let start = q.points.first().and_then(|a| at([a[0], a[1]]));
            add(
                q.id,
                kind("tree-kind-pipes", json!(q.network)),
                start,
                plain(),
            );
        }
        for e in &level.hvac {
            let room = crate::hvac::room_of(level, &p.wall_types, e);
            let more = Detail {
                pose: Some(crate::hvac::frame(level, &p.wall_types, e)),
                ..plain()
            };
            add(e.id, kind("hvac-type", json!(e.kind)), room, more);
        }
    }
    plancraft_io::ifc::Options {
        include,
        timestamp: ws.now().0.trim_end_matches('Z').to_owned(),
        details,
        labels: [
            ("wall", "inspector-category-wall"),
            ("partition", "inspector-category-partition"),
            ("door", "inspector-category-door"),
            ("window", "inspector-category-window"),
            ("slab", "inspector-category-slab"),
            ("slab_opening", "inspector-category-slab_opening"),
            ("stair", "inspector-category-stair"),
            ("niche", "inspector-category-niche"),
            ("opening", "export-ifc-opening"),
            ("site", "trade-site"),
        ]
        .map(|(kind, key)| (kind, tr(key)))
        .into(),
        followed,
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(IoFormatsList)?;
    reg.register_query(ExportIfc)?;
    crate::ifc_import::register(reg)?;
    crate::ifc_validate::register(reg)
}
