//! Commande `export.print3d` (S12.17) : maquette imprimable de la maison en STL binaire ou en
//! 3MF, un objet fermé par niveau et un par toiture.
//!
//! Chaque niveau réunit ses murs (contours raccordés, percés de leurs baies et niches) et ses
//! planchers (trémies déduites) ; chaque toiture réunit ses pans et ses pignons. L'union et les
//! découpes passent par Manifold ([`plancraft_io::print3d`]) : les baies sont retirées avant
//! l'union, et l'union finale donne un maillage fermé et orienté (REQ-02, piège de la story).
//! Les coordonnées sont divisées par l'échelle de maquette (REQ-03) et ramenées au coin bas de
//! la maquette. Une paroi plus fine que l'épaisseur imprimable est épaissie et signalée
//! (REQ-05). Natif seulement : la voie wasm de Manifold est provisoire (spike S00.8).

use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_geom::roof::RoofFacet;
use plancraft_geom::slabs::{difference, ring_region, union};
use plancraft_geom::WallFrame;
use plancraft_io::print3d::{self, Csg, Mesh, P3};
use plancraft_model::{Level, Project, ProjectId, Wall};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map};

use crate::model3d::wall_cuts;

/// Format du fichier écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Print3dFormat {
    /// STL binaire : tous les objets dans un seul maillage de fichier.
    Stl,
    /// 3MF (spécification Core) : un objet par niveau et par toiture.
    #[serde(rename = "3mf")]
    ThreeMf,
}

/// Épaisseur imprimable par défaut, en mm de maquette.
pub const DEFAULT_MIN_WALL_MM: f64 = 1.0;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Print3dInput {
    /// Document visé.
    pub doc: String,
    /// Fichier écrit (`.stl` ou `.3mf`).
    pub path: String,
    pub format: Print3dFormat,
    /// Échelle de maquette : 100 pour le 1:100.
    pub scale: f64,
    /// Épaisseur imprimable minimale, en mm de maquette ; 1 mm par défaut. Une paroi plus fine
    /// est épaissie et signalée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_wall_mm: Option<f64>,
    /// Niveaux exportés ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<ProjectId>>,
}

/// Objet de la maquette.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Print3dObject {
    /// Nom écrit dans le fichier.
    pub name: String,
    pub level_id: ProjectId,
    /// `level` (murs et planchers) ou `roof` (toitures du niveau).
    pub kind: String,
    pub triangles: usize,
    /// Dimensions de l'objet imprimé `[x, y, z]`, en mm.
    pub size_mm: [f64; 3],
}

/// Paroi épaissie pour rester imprimable (REQ-05).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Print3dWarning {
    /// `thickened`.
    pub code: String,
    /// Mur, plancher ou lucarne en cause.
    pub object_id: ProjectId,
    /// Épaisseur imprimée d'origine et retenue, en mm de maquette.
    pub from_mm: f64,
    pub to_mm: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Print3dOutput {
    pub path: String,
    pub objects: Vec<Print3dObject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Print3dWarning>,
}

/// Arrondi au centième de mm, pour les sorties lisibles.
fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn thickened(id: ProjectId, from: f64, to: f64, scale: f64) -> Print3dWarning {
    Print3dWarning {
        code: "thickened".into(),
        object_id: id,
        from_mm: r2(from / scale),
        to_mm: r2(to / scale),
    }
}

/// Solide d'un niveau : murs percés et planchers (REQ-04, REQ-05).
fn level_solid(p: &Project, level: &Level, min: f64, scale: f64) -> (Csg, Vec<Print3dWarning>) {
    let types = &p.wall_types;
    let mut warnings = Vec::new();
    // Murs trop fins : épaisseur portée au minimum, sans couches ni doublages.
    let walls: Vec<Wall> = level
        .walls
        .iter()
        .map(|w| {
            let f = WallFrame::of(w, types);
            let t = f.hi - f.lo;
            if t + 1e-9 < min {
                warnings.push(thickened(w.id, t, min, scale));
                Wall {
                    thickness: min,
                    walltype_id: None,
                    linings: Vec::new(),
                    ..w.clone()
                }
            } else {
                w.clone()
            }
        })
        .collect();
    let solid = plancraft_geom::view3d::solid_walls(&walls);
    let pieces = plancraft_geom::level_walls_typed(&solid, types).pieces;
    let base = level.elevation;
    let mut items = Vec::new();
    for (w, rings) in walls.iter().zip(&pieces) {
        let prisms = |z0: f64, z1: f64| {
            Csg::Union(
                rings
                    .iter()
                    .map(|ring| Csg::Prism {
                        rings: vec![ring.clone()],
                        z0,
                        z1,
                    })
                    .collect(),
            )
        };
        let mut body = prisms(base, base + w.height);
        // Mur qui suit la toiture (S03.10) : élevé jusqu'à la sous-face des pans, arasé dessous.
        let roof = plancraft_commands::wall_roof::attached_roof(p, level, w.id)
            .filter(|g| plancraft_geom::wall_roof::covered(w, g));
        if let Some(g) = roof {
            let (above, top) = over(&g.surface, base + w.height);
            // Un pignon est déjà prolongé, avec la toiture.
            if top > base + w.height && !g.gables.iter().any(|gb| gb.wall_id == w.id) {
                let plans: Vec<_> = (g.surface.iter()).map(|f| ring_region(&f.plan())).collect();
                let foot: Vec<_> = rings.iter().map(|r| ring_region(r)).collect();
                let mut cuts = above.clone();
                // Hors des pans, le mur garde sa hauteur.
                cuts.push(Csg::Prism {
                    rings: difference(&union(&foot), &union(&plans)),
                    z0: base + w.height,
                    z1: top,
                });
                let more = Csg::Difference(Box::new(prisms(base + w.height, top)), cuts);
                body = Csg::Union(vec![body, more]);
            }
            body = Csg::Difference(Box::new(body), above);
        }
        let f = WallFrame::of(w, types);
        let cuts: Vec<Csg> = wall_cuts(&f, w)
            .into_iter()
            .map(|(region, a, b)| Csg::Prism {
                rings: region,
                z0: base + a.clamp(0.0, w.height),
                z1: base + b.clamp(0.0, w.height),
            })
            .collect();
        items.push(if cuts.is_empty() {
            body
        } else {
            Csg::Difference(Box::new(body), cuts)
        });
    }
    for s in &level.slabs {
        let region = plancraft_commands::slab_opening::net_polygon(level, s);
        let top = s.top(level);
        let mut t = s.thickness(level, &p.floor_types);
        if t + 1e-9 < min {
            warnings.push(thickened(s.id, t, min, scale));
            t = min;
        }
        items.push(Csg::Prism {
            rings: region,
            z0: top - t,
            z1: top,
        });
    }
    (Csg::Union(items), warnings)
}

/// Débord des volumes au-dessus des pans, en mm : sans lui, un arrondi laisserait une lame entre deux
/// pans voisins.
const OVERLAP: f64 = 0.02;

/// Volumes au-dessus de la sous-face de chaque pan, et altitude qu'aucun mur sous eux ne dépasse,
/// au moins `z`.
fn over(surface: &[RoofFacet], z: f64) -> (Vec<Csg>, f64) {
    let under =
        |f: &RoofFacet| -> Vec<P3> { (f.pts.iter()).map(|q| [q[0], q[1], q[2] - f.vt]).collect() };
    let top = (surface.iter().flat_map(under)).fold(z, |m, q| m.max(q[2]));
    let hulls = surface.iter().map(|f| {
        let [a, b, c] = plancraft_geom::roof_skeleton::plane_of(&f.pts);
        let n = f.pts.len() as f64;
        let mid = [0, 1].map(|k| f.pts.iter().map(|q| q[k]).sum::<f64>() / n);
        let mut points = Vec::new();
        for q in &f.pts {
            let d = [q[0] - mid[0], q[1] - mid[1]];
            let l = d[0].hypot(d[1]).max(1.0);
            let q = [0, 1].map(|k| mid[k] + d[k] * (1.0 + OVERLAP / l));
            let low = a * q[0] + b * q[1] + c - f.vt;
            points.extend([[q[0], q[1], low], [q[0], q[1], top.max(low) + 1000.0]]);
        }
        Csg::Hull(points)
    });
    (hulls.collect(), top)
}

/// Solide des toitures d'un niveau : chaque pan et chaque pignon est convexe, comme chaque morceau
/// des parois de lucarne dont l'épaisseur est réglée (#761) ; les autres n'ont pas de volume.
fn roof_solid(
    p: &Project,
    level: &Level,
    min: f64,
    scale: f64,
) -> (Option<Csg>, Vec<Print3dWarning>) {
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    // Parois trop fines : épaisseur portée au minimum (REQ-05).
    let mut level = level.clone();
    for d in level.roofs.iter_mut().flat_map(|r| &mut r.dormers) {
        let used = plancraft_geom::roof::thicknesses(d);
        let fields = [
            &mut d.roof_thickness,
            &mut d.front_thickness,
            &mut d.cheek_thickness,
        ];
        for (field, used) in fields.into_iter().zip(used) {
            if let Some(t) = used.filter(|t| t + 1e-9 < min) {
                warnings.push(thickened(d.id, t, min, scale));
                *field = Some(min);
            }
        }
    }
    let level = &level;
    for g in plancraft_geom::roof::level_roofs(p, level) {
        let solids = g.dormers.iter().flat_map(|d| &d.solids);
        items.extend(solids.map(|s| Csg::Hull(s.faces.concat())));
        let mut pans: Vec<Vec<P3>> = vec![Vec::new(); g.pans.len()];
        for (i, face) in g.faces() {
            if let Some(v) = pans.get_mut(i) {
                v.extend(face);
            }
        }
        items.extend(pans.into_iter().map(Csg::Hull));
        for gable in g
            .gables
            .iter()
            .chain(g.rises.iter().flat_map(|r| &r.pieces))
            .chain(g.flanks.iter().map(|x| &x.piece))
        {
            items.push(Csg::Hull(gable.faces().into_iter().flatten().collect()));
        }
    }
    ((!items.is_empty()).then_some(Csg::Union(items)), warnings)
}

fn level_name(level: &Level) -> String {
    if level.name.trim().is_empty() {
        level.id.to_string()
    } else {
        level.name.clone()
    }
}

/// Langue du projet sans région, français par défaut.
fn language(p: &Project) -> String {
    p.language
        .split(['-', '_'])
        .next()
        .filter(|l| !l.is_empty())
        .map_or_else(|| "fr".to_owned(), str::to_lowercase)
}

/// Objets de la maquette (maillage et fiche) et avertissements.
pub type Model = (Vec<(Mesh, Print3dObject)>, Vec<Print3dWarning>);

/// Maillages de la maquette, en mm d'impression (REQ-02 à REQ-05).
pub fn meshes(ws: &Workspace, input: &Print3dInput) -> Result<Model, CommandError> {
    let d = ws.doc(&input.doc)?;
    if !(input.scale.is_finite() && input.scale > 0.0) {
        return Err(CommandError::new("invalid_input")
            .param("reason", "scale")
            .at("/scale"));
    }
    let min_mm = input.min_wall_mm.unwrap_or(DEFAULT_MIN_WALL_MM);
    if !(min_mm.is_finite() && min_mm >= 0.0) {
        return Err(CommandError::new("invalid_input")
            .param("reason", "min_wall_mm")
            .at("/min_wall_mm"));
    }
    if let Some(ids) = &input.levels {
        for (i, id) in ids.iter().enumerate() {
            if !d.project.levels.iter().any(|l| l.id == *id) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at(format!("/levels/{i}")));
            }
        }
    }
    let p = &d.project;
    let lang = language(p);
    let min = min_mm * input.scale;
    let chosen: Vec<&Level> = p
        .levels
        .iter()
        .filter(|l| input.levels.as_ref().is_none_or(|ids| ids.contains(&l.id)))
        .collect();
    let mut solids = Vec::new();
    let mut warnings = Vec::new();
    let n = chosen.len().max(1);
    for (k, level) in chosen.into_iter().enumerate() {
        ws.progress((5 + 80 * k / n) as u8, Print3d::SUMMARY_KEY)?;
        let (csg, w) = level_solid(p, level, min, input.scale);
        warnings.extend(w);
        let name = level_name(level);
        solids.push((csg, name.clone(), level.id, "level"));
        let (roof, w) = roof_solid(p, level, min, input.scale);
        warnings.extend(w);
        if let Some(roof) = roof {
            let mut params = Map::new();
            params.insert("level".into(), json!(name));
            let roof_name =
                plancraft_commands::i18n::translate(&lang, "export-print3d-roof-name", &params);
            solids.push((roof, roof_name, level.id, "roof"));
        }
    }
    // Coin bas de toute la maquette : origine commune, les niveaux restent superposables.
    let raw: Vec<_> = solids
        .iter()
        .filter_map(|(csg, name, id, kind)| {
            print3d::solidify(name, csg, 1.0, [0.0; 3]).map(|m| (m, *id, *kind))
        })
        .collect();
    let origin = raw
        .iter()
        .filter_map(|(m, _, _)| m.bbox())
        .fold(None::<P3>, |acc, [lo, _]| {
            Some(match acc {
                None => lo,
                Some(a) => [a[0].min(lo[0]), a[1].min(lo[1]), a[2].min(lo[2])],
            })
        })
        .unwrap_or([0.0; 3]);
    let k = 1.0 / input.scale;
    let out = raw
        .into_iter()
        .map(|(mut m, level_id, kind)| {
            for v in &mut m.vertices {
                *v = [
                    (v[0] - origin[0]) * k,
                    (v[1] - origin[1]) * k,
                    (v[2] - origin[2]) * k,
                ];
            }
            let size = m
                .bbox()
                .map_or([0.0; 3], |[lo, hi]| [0, 1, 2].map(|i| r2(hi[i] - lo[i])));
            let o = Print3dObject {
                name: m.name.clone(),
                level_id,
                kind: kind.into(),
                triangles: m.triangles.len(),
                size_mm: size,
            };
            (m, o)
        })
        .collect();
    Ok((out, warnings))
}

/// `export.print3d` (REQ-01 à REQ-05).
pub struct Print3d;
impl CommandInfo for Print3d {
    type Input = Print3dInput;
    type Output = Print3dOutput;
    const NAME: &'static str = "export.print3d";
    const SUMMARY_KEY: &'static str = "export-print3d-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_input",
        "io_error",
    ];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for Print3d {
    fn run(&self, input: Print3dInput, ws: &Workspace) -> Result<Print3dOutput, CommandError> {
        ws.progress(0, Self::SUMMARY_KEY)?;
        let (items, warnings) = meshes(ws, &input)?;
        let (meshes, objects): (Vec<Mesh>, Vec<Print3dObject>) = items.into_iter().unzip();
        let bytes = match input.format {
            Print3dFormat::Stl => print3d::write_stl(&meshes),
            Print3dFormat::ThreeMf => print3d::write_3mf(&meshes).map_err(|e| {
                CommandError::new("io_error")
                    .param("path", input.path.clone())
                    .param("detail", e.to_string())
            })?,
        };
        ws.progress(90, Self::SUMMARY_KEY)?;
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(Print3dOutput {
            path: input.path,
            objects,
            warnings,
        })
    }
}
