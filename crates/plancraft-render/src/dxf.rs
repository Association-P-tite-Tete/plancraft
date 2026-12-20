//! Commande `export.dxf` (S12.4) : une vue (plan, vue enregistrée, élévation, coupe) en mm réels
//! ou une feuille en mm papier, écrite en DXF R2013 par [`plancraft_io::dxf`].
//!
//! La scène est celle de l'écran. Chaque calque de la vue (murs, cotes, textes…) devient un
//! calque DXF nommé dans la langue des documents du projet, avec la couleur et le type de ligne
//! du style (REQ-02, REQ-12). Les contours deviennent des lignes et polylignes, les remplissages
//! des hachures pleines, les couches de murs hachurées des hachures à lignes (REQ-05), les textes
//! posés des entités texte (leurs traits de police sont laissés de côté) et les cotes linéaires
//! des entités cote dont le dessin est le bloc anonyme (REQ-04).

use plancraft_commands::dxf::CadFormat;
use plancraft_commands::view::{style, Dash, Style};
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_io::dxf::{self as io, Drawing, Entity, Fill, Layer, Linetype};
use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{plan_drawing_scaled, RenderInput};
use crate::dimension::{DIMENSION_END, DIMENSION_START};
use crate::pdf::{layer_key, layer_name};
use crate::scene::{base_category, Item, Point, Scene, Shape};
use crate::svg::GlyphIndex;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportDxfInput {
    /// Document visé.
    pub doc: String,
    /// Vue exportée : `plan` (par défaut), vue ouverte ou enregistrée, élévation ou coupe (son
    /// identifiant), ou feuille. Exclusif avec `sheet_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<String>,
    /// Feuille exportée, en mm papier (REQ-03).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_id: Option<ProjectId>,
    /// Niveau exporté (vue plan) ; par défaut celui de la vue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Fichier écrit.
    pub path: String,
    /// `dxf` (par défaut) ou `dwg`, converti par l'outil externe (REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<CadFormat>,
    /// Version du DXF : seule `R2013` (AC1027) est écrite (REQ-11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Coordonnées projetées de la géoréférence du projet (S12.13), en mètres ; vue seulement,
    /// pas pour une feuille.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub georeferenced: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportDxfOutput {
    pub path: String,
    /// Entités écrites (blocs des cotes compris).
    pub entities: usize,
    /// Calques écrits, dans l'ordre.
    pub layers: Vec<String>,
    /// Version écrite (`AC1027`).
    pub version: String,
    /// Unités : `mm` (mm réels, vue), `paper_mm` (mm papier, feuille) ou `m` (mètres du
    /// système projeté, vue géoréférencée).
    pub units: String,
}

/// `export.dxf` (REQ-01 à REQ-05, REQ-09 à REQ-12).
pub struct ExportDxf;
impl CommandInfo for ExportDxf {
    type Input = ExportDxfInput;
    type Output = ExportDxfOutput;
    const NAME: &'static str = "export.dxf";
    const SUMMARY_KEY: &'static str = "export-dxf-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "sheet_not_found",
        "level_not_found",
        "unsupported_version",
        "dwg_converter_missing",
        "dwg_conversion_failed",
        "invalid_input",
        "no_georef",
        "io_error",
    ];
    const LONG_RUNNING: bool = true;
}

/// Scène à écrire : éléments, niveau gardé, dénominateur d'échelle (1 pour une feuille), style.
struct View {
    scene: Scene,
    level: Option<ProjectId>,
    scale: f64,
    style: Style,
    paper: bool,
}

fn standard() -> Style {
    style("standard").expect("style standard")
}

fn view(ws: &Workspace, input: &ExportDxfInput) -> Result<View, CommandError> {
    let p = &ws.doc(&input.doc)?.project;
    let sheet = match (&input.sheet_id, &input.view_id) {
        (Some(_), Some(_)) => {
            return Err(CommandError::new(plancraft_commands::codes::INVALID_INPUT)
                .param("command", ExportDxf::NAME)
                .param("field", "/sheet_id")
                .param("detail", "view_or_sheet")
                .at("/sheet_id"))
        }
        (Some(id), None) => Some(plancraft_commands::sheet::find(p, *id)?),
        (None, Some(v)) => plancraft_commands::sheet::by_view(p, v),
        (None, None) => None,
    };
    if let Some(s) = sheet {
        return Ok(View {
            scene: crate::sheet::sheet_scene(p, s)?,
            level: None,
            scale: 1.0,
            style: standard(),
            paper: true,
        });
    }
    let id = input
        .view_id
        .clone()
        .unwrap_or_else(|| plancraft_commands::view::DEFAULT_VIEW.into());
    let drawing = |scene: Scene, scale: u32| View {
        scene,
        level: None,
        scale: f64::from(scale.max(1)),
        style: standard(),
        paper: false,
    };
    if let Some(e) = plancraft_commands::elevation::by_view(p, &id) {
        let (scene, _) = crate::elevation::elevation_scene(p, e)?;
        return Ok(drawing(scene, e.scale));
    }
    if let Some(s) = plancraft_commands::section::by_view(p, &id) {
        let (scene, _) = crate::section::section_scene(p, s)?;
        return Ok(drawing(scene, s.scale));
    }
    let ri = RenderInput {
        doc: input.doc.clone(),
        view: id,
        level_id: input.level_id,
        bbox: None,
        object_ids: None,
        width: None,
        height: None,
        labels: false,
    };
    let d = plan_drawing_scaled(ws, &ri, [1000, 1000], None)?;
    Ok(View {
        scene: d.scene,
        level: d.level,
        scale: f64::from(d.view.scale.max(1)),
        style: style(&d.view.style_id).unwrap_or_else(standard),
        paper: false,
    })
}

/// Nom de calque accepté par le DXF : sans `<>/\":;?*|=` ni guillemet inversé.
fn layer_safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if "<>/\\\":;?*|=`".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if s.trim().is_empty() {
        "0".into()
    } else {
        s
    }
}

fn rgb(c: [u8; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]]
}

/// Écrit la scène en dessin DXF : calques nommés en `language`.
fn drawing(v: &View, language: &str) -> Drawing {
    let on_level = |it: &&Item| v.level.is_none_or(|l| it.level_id == l);
    let items: Vec<&Item> = v.scene.items.iter().filter(on_level).collect();
    // Traits de police des textes posés : remplacés par les textes.
    let mut glyphs = GlyphIndex::default();
    for it in &items {
        if let (Some(t), Shape::Polyline(a)) = (&it.text, &it.shape) {
            if a.len() == 3 {
                for line in crate::text::placed_strokes(t, a) {
                    glyphs.insert(line);
                }
            }
        }
    }
    let mut out = Drawing::default();
    let mut keys: Vec<String> = Vec::new();
    // Calque (nom DXF) d'une clé de calque de la vue, créé à la première rencontre.
    let mut layer = |out: &mut Drawing, key: &str, cat: &str| -> String {
        let name = layer_safe(&layer_name(language, key));
        if !keys.iter().any(|k| k == key) {
            keys.push(key.to_owned());
            let c = v.style.category(cat);
            if !out.layers.iter().any(|l| l.name == name) {
                out.layers.push(Layer {
                    name: name.clone(),
                    color: rgb(c.color),
                    linetype: if matches!(c.dash, Dash::Solid) {
                        Linetype::Continuous
                    } else {
                        Linetype::Dashed
                    },
                });
            }
        }
        name
    };
    // Cote en cours : définition et entités de son bloc.
    let mut open: Option<(String, [Point; 4], Vec<Entity>)> = None;
    let mut last_layer: Option<String> = None;
    for it in items {
        let base = base_category(&it.category);
        if base == DIMENSION_START {
            if let Shape::Polyline(p) = &it.shape {
                if p.len() == 4 {
                    let name = layer(&mut out, "dimension", "dimension");
                    open = Some((name, [p[0], p[1], p[2], p[3]], Vec::new()));
                }
            }
            continue;
        }
        if base == DIMENSION_END {
            if let Some((name, [a, b, l0, l1], block)) = open.take() {
                let text = block
                    .iter()
                    .find_map(|e| match e {
                        Entity::Text { text, .. } => Some(text.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                out.entities.push(Entity::Dimension {
                    layer: name,
                    a,
                    b,
                    line: [l0, l1],
                    text,
                    block,
                });
            }
            continue;
        }
        let mut entities = Vec::new();
        match (&it.text, &it.shape) {
            (Some(t), Shape::Polyline(a)) if a.len() == 3 => {
                let name = match &last_layer {
                    Some(n) => n.clone(),
                    None => layer(&mut out, "text", "text"),
                };
                let (w, h) = (
                    (a[1][0] - a[0][0]).hypot(a[1][1] - a[0][1]),
                    (a[2][0] - a[0][0]).hypot(a[2][1] - a[0][1]),
                );
                if w > 0.0 && h > 0.0 && !t.trim().is_empty() {
                    entities.push(Entity::Text {
                        layer: name,
                        text: t.clone(),
                        at: a[0],
                        height: h,
                        rotation_deg: (a[1][1] - a[0][1]).atan2(a[1][0] - a[0][0]).to_degrees(),
                    });
                }
            }
            (Some(_), _) => continue,
            (None, shape) => {
                let key = layer_key(&it.category);
                let name = layer(&mut out, key, base);
                last_layer = Some(name.clone());
                let cat = v.style.category(base);
                if let (Shape::Polygon(poly), Some(fill)) = (shape, cat.fill) {
                    entities.push(Entity::Hatch {
                        layer: name.clone(),
                        boundary: poly.clone(),
                        fill: Fill::Solid(rgb(fill)),
                    });
                }
                for l in &it.layers {
                    if v.style.hatching {
                        if let Some(h) = crate::hatch::pattern(&l.material) {
                            entities.push(Entity::Hatch {
                                layer: name.clone(),
                                boundary: l.polygon.clone(),
                                fill: Fill::Lines {
                                    angle_deg: h.angle_deg,
                                    spacing: h.spacing_mm * v.scale,
                                    cross: h.cross,
                                },
                            });
                        }
                    }
                    entities.push(Entity::Polyline {
                        layer: name.clone(),
                        points: l.polygon.clone(),
                        closed: true,
                    });
                }
                let pts = shape.points();
                let glyph = matches!(shape, Shape::Polyline(p) if glyphs.contains(p));
                if it.stroke && !glyph && pts.len() >= 2 {
                    let looped = matches!(shape, Shape::Polyline(_))
                        && pts.len() > 2
                        && pts.first() == pts.last();
                    let closed = matches!(shape, Shape::Polygon(_)) || looped;
                    let pts = if looped { &pts[..pts.len() - 1] } else { pts };
                    if pts.len() == 2 && !closed {
                        entities.push(Entity::Line {
                            layer: name,
                            a: pts[0],
                            b: pts[1],
                        });
                    } else {
                        entities.push(Entity::Polyline {
                            layer: name,
                            points: pts.to_vec(),
                            closed,
                        });
                    }
                }
            }
        }
        match &mut open {
            Some((_, _, block)) => block.extend(entities),
            None => out.entities.extend(entities),
        }
    }
    // Cote sans fin (scène tronquée) : son dessin reste en entités simples.
    if let Some((_, _, block)) = open {
        out.entities.extend(block);
    }
    out
}

/// Langue des noms de calques : celle des documents du projet (S22.6).
fn language(p: &Project) -> String {
    p.locale.doc_language.clone()
}

/// Nombre d'entités écrites, blocs des cotes compris.
fn count(d: &Drawing) -> usize {
    d.entities
        .iter()
        .map(|e| match e {
            Entity::Dimension { block, .. } => 1 + block.len(),
            _ => 1,
        })
        .sum()
}

/// DXF de la vue ou de la feuille demandée, son dessin, et vrai pour une feuille (mm papier).
pub fn export(
    ws: &Workspace,
    input: &ExportDxfInput,
) -> Result<(String, Drawing, bool), CommandError> {
    let v = view(ws, input)?;
    let p = &ws.doc(&input.doc)?.project;
    let mut d = drawing(&v, &language(p));
    if input.georeferenced == Some(true) {
        if v.paper {
            return Err(CommandError::new(plancraft_commands::codes::INVALID_INPUT)
                .param("command", ExportDxf::NAME)
                .param("field", "/georeferenced")
                .param("detail", "sheet")
                .at("/georeferenced"));
        }
        let Some(g) = &p.site.geo else {
            return Err(CommandError::new("no_georef").at("/georeferenced"));
        };
        d.transform(&|q| g.to_map(q), 1e-3, g.grid_north_deg.unwrap_or(0.0));
        return Ok((io::write_units(&d, io::INSUNITS_M), d, v.paper));
    }
    Ok((io::write(&d), d, v.paper))
}

impl Query<Workspace> for ExportDxf {
    fn run(&self, input: ExportDxfInput, ws: &Workspace) -> Result<ExportDxfOutput, CommandError> {
        if let Some(v) = &input.version {
            let ok =
                v.eq_ignore_ascii_case(io::VERSION_NAME) || v.eq_ignore_ascii_case(io::VERSION);
            if !ok {
                return Err(CommandError::new("unsupported_version")
                    .param("version", v.clone())
                    .param("supported", io::VERSION_NAME)
                    .at("/version"));
            }
        }
        ws.progress(0, Self::SUMMARY_KEY)?;
        let (text, d, paper) = export(ws, &input)?;
        ws.progress(70, Self::SUMMARY_KEY)?;
        let bytes = match input.format.unwrap_or(CadFormat::Dxf) {
            CadFormat::Dxf => text.into_bytes(),
            CadFormat::Dwg => ws.env().convert_dwg(text.as_bytes(), CadFormat::Dwg)?,
        };
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ExportDxfOutput {
            path: input.path,
            entities: count(&d),
            layers: d.layers.iter().map(|l| l.name.clone()).collect(),
            version: io::VERSION.into(),
            units: if paper {
                "paper_mm"
            } else if input.georeferenced == Some(true) {
                "m"
            } else {
                "mm"
            }
            .into(),
        })
    }
}
