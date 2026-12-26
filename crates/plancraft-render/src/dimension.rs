//! Cotes dans le rendu (S07.1) : lignes d'attache, lignes de cote, extrémités du style
//! (traits obliques, flèches, points), textes à la police à traits, lignes de rappel.

use plancraft_commands::CommandError;
use plancraft_geom::dimension::{DimensionKind, Dimensions, Label};
use plancraft_model::{DimensionArrow, DimensionStyle, LayerCategory, Project, ProjectId};

use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Écart entre l'objet coté et sa ligne d'attache, en mm papier.
const EXTENSION_GAP_MM: f64 = 1.0;
/// Dépassement de la ligne d'attache au-delà de la ligne de cote, en mm papier.
const EXTENSION_OVER_MM: f64 = 1.5;
/// Longueur d'un trait oblique ou d'une flèche, en mm papier.
const MARK_MM: f64 = 2.5;
/// Diamètre d'un point, en mm papier.
const DOT_MM: f64 = 1.0;

fn item(level: ProjectId, object: ProjectId, category: &str, shape: Shape) -> Item {
    Item {
        text: None,
        object_id: object,
        level_id: level,
        category: category.into(),
        // Empreinte des points : le pavage en cache est refait quand la cote change.
        version: crate::model::fingerprint(shape.points()),
        shape,
        layers: Vec::new(),
        stroke: true,
    }
}

/// Catégorie du repère qui ouvre le dessin d'une cote linéaire : forme `[a, b, ligne0,
/// ligne1]` (points mesurés, ligne de cote).
pub const DIMENSION_START: &str = "dimension_def";
/// Catégorie du repère qui ferme le dessin d'une cote linéaire.
pub const DIMENSION_END: &str = "dimension_end";

/// Repère sans trait d'une cote : ses points mesurés et sa ligne de cote.
fn marker(
    level: ProjectId,
    object: ProjectId,
    category: &str,
    d: &plancraft_geom::dimension::Dimension,
) -> Item {
    let mut it = item(
        level,
        object,
        category,
        Shape::Polyline(vec![d.a, d.b, d.line[0], d.line[1]]),
    );
    it.stroke = false;
    it
}

fn unit(a: Point, b: Point) -> Option<Point> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    (l > 1e-9).then(|| [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
}

fn add(a: Point, d: Point, k: f64) -> Point {
    [a[0] + d[0] * k, a[1] + d[1] * k]
}

/// Traits d'un texte posé (centre, direction de lecture).
pub fn label_strokes(l: &Label) -> Vec<Vec<Point>> {
    let (c, s) = (l.angle.cos(), l.angle.sin());
    text::strokes(&l.text, [0.0, -l.height / 2.0], l.height, Align::Center)
        .into_iter()
        .map(|line| {
            line.into_iter()
                .map(|[x, y]| [l.at[0] + x * c - y * s, l.at[1] + x * s + y * c])
                .collect()
        })
        .collect()
}

/// Extrémité de cote au point `p` d'une ligne de direction `d` ; `outward` : sens qui sort de la
/// cote (pour les flèches).
fn mark(p: Point, d: Point, outward: f64, style: &DimensionStyle, k: f64) -> Shape {
    let m = MARK_MM * k;
    match style.arrow {
        DimensionArrow::Tick => {
            // Trait à 45° dans le sens horaire de la ligne (usage courant).
            let t = [
                (d[0] + d[1]) * std::f64::consts::FRAC_1_SQRT_2,
                (d[1] - d[0]) * std::f64::consts::FRAC_1_SQRT_2,
            ];
            let t = [-t[1], t[0]];
            Shape::Polyline(vec![add(p, t, -m / 2.0), add(p, t, m / 2.0)])
        }
        DimensionArrow::Arrow => {
            // Pointe sur `p`, ouverte vers l'intérieur de la cote.
            let back = [-d[0] * outward, -d[1] * outward];
            let n = [-d[1], d[0]];
            let base = add(p, back, m);
            let w = m * 0.18;
            Shape::Polygon(vec![p, add(base, n, w), add(base, n, -w)])
        }
        DimensionArrow::Dot => {
            let r = DOT_MM * k / 2.0;
            Shape::Polygon(
                (0..12)
                    .map(|i| {
                        let a = i as f64 * std::f64::consts::TAU / 12.0;
                        [p[0] + r * a.cos(), p[1] + r * a.sin()]
                    })
                    .collect(),
            )
        }
    }
}

/// Éléments de scène des cotes `dims`, à l'échelle `1:scale`, rangés au niveau (ou à
/// l'élévation) `level`.
pub fn items(dims: &Dimensions, style: &DimensionStyle, scale: u32, level: ProjectId) -> Vec<Item> {
    let k = f64::from(scale.max(1));
    let mut out = Vec::new();
    let mut extensions: Vec<[i64; 4]> = Vec::new();
    for d in &dims.dimensions {
        // Une cote posée est un objet du plan, qui se choisit ; une cote automatique renvoie au
        // premier objet qu'elle mesure.
        let object =
            d.id.or_else(|| d.objects.first().copied())
                .unwrap_or_default();
        // Lignes d'attache, une seule fois par point mesuré et position de ligne.
        for (from, to) in [(d.a, d.line[0]), (d.b, d.line[1])] {
            let Some(u) = unit(from, to) else {
                continue;
            };
            let gap = EXTENSION_GAP_MM * k;
            let len = (to[0] - from[0]).hypot(to[1] - from[1]);
            if len <= gap {
                continue;
            }
            let key = [from, to].map(|p| p.map(|v| (v * 10.0).round() as i64));
            let key = [key[0][0], key[0][1], key[1][0], key[1][1]];
            if extensions.contains(&key) {
                continue;
            }
            extensions.push(key);
            out.push(item(
                level,
                object,
                "dimension",
                Shape::Polyline(vec![add(from, u, gap), add(to, u, EXTENSION_OVER_MM * k)]),
            ));
        }
        if let Some(arc) = d.arc {
            // Cote angulaire : arc de cote, extrémités tangentes.
            let n = ((arc.sweep.abs() * arc.radius / (k * 0.5)).ceil() as usize).clamp(8, 180);
            let pts: Vec<Point> = (0..=n)
                .map(|i| {
                    let a = arc.start + arc.sweep * i as f64 / n as f64;
                    [
                        arc.center[0] + arc.radius * a.cos(),
                        arc.center[1] + arc.radius * a.sin(),
                    ]
                })
                .collect();
            out.push(item(level, object, "dimension", Shape::Polyline(pts)));
            let s = arc.sweep.signum();
            for (a, outward) in [(arc.start, -1.0), (arc.start + arc.sweep, 1.0)] {
                let p = [
                    arc.center[0] + arc.radius * a.cos(),
                    arc.center[1] + arc.radius * a.sin(),
                ];
                let tangent = [-a.sin() * s, a.cos() * s];
                out.push(item(
                    level,
                    object,
                    "dimension_mark",
                    mark(p, tangent, outward, style, k),
                ));
            }
            push_label(&d.label, level, object, &mut out);
            continue;
        }
        let Some(u) = unit(d.line[0], d.line[1]) else {
            continue;
        };
        // Cote linéaire : bornes de son dessin (ligne, extrémités, texte) pour l'export DXF, qui
        // en fait une entité cote (S12.4/REQ-04). Sans trait : rien n'est dessiné.
        let linear = d.kind != DimensionKind::Radius;
        if linear {
            out.push(marker(level, object, DIMENSION_START, d));
        }
        out.push(item(
            level,
            object,
            "dimension",
            Shape::Polyline(d.line.to_vec()),
        ));
        // Rayon : extrémité sur l'arc seulement.
        let ends: &[(Point, f64)] = if d.kind == DimensionKind::Radius {
            &[(d.line[1], 1.0)]
        } else {
            &[(d.line[0], -1.0), (d.line[1], 1.0)]
        };
        for &(p, outward) in ends {
            out.push(item(
                level,
                object,
                "dimension_mark",
                mark(p, u, outward, style, k),
            ));
        }
        push_label(&d.label, level, object, &mut out);
        if linear {
            out.push(marker(level, object, DIMENSION_END, d));
        }
    }
    for n in &dims.notes {
        push_label(&n.label, level, n.object_id, &mut out);
    }
    // Repères d'altitude : triangle pointe sur le point visé, trait d'appui, valeur.
    for m in &dims.marks {
        let h = MARK_MM * k;
        let p = m.at;
        let tri = vec![
            p,
            [p[0] - h * 0.5, p[1] + h * 0.8],
            [p[0] + h * 0.5, p[1] + h * 0.8],
            p,
        ];
        out.push(item(level, m.id, "dimension", Shape::Polyline(tri)));
        let right = m.label.at[0] + m.label.width / 2.0;
        out.push(item(
            level,
            m.id,
            "dimension",
            Shape::Polyline(vec![
                [p[0] - h * 0.5, p[1] + h * 0.8],
                [right, p[1] + h * 0.8],
            ]),
        ));
        push_label(&m.label, level, m.id, &mut out);
    }
    out
}

fn push_label(l: &Label, level: ProjectId, object: ProjectId, out: &mut Vec<Item>) {
    if let Some([a, b]) = l.leader {
        out.push(item(
            level,
            object,
            "dimension",
            Shape::Polyline(vec![a, b]),
        ));
    }
    for s in label_strokes(l) {
        out.push(item(level, object, "text", Shape::Polyline(s)));
    }
    let (c, s) = (l.angle.cos(), l.angle.sin());
    let anchor = text::anchor_points(&l.text, [0.0, -l.height / 2.0], l.height, Align::Center)
        .into_iter()
        .map(|[x, y]| [l.at[0] + x * c - y * s, l.at[1] + x * s + y * c])
        .collect();
    out.push(text::anchor_item(level, object, &l.text, anchor));
    // Texte forcé (S07.2/REQ-09) : souligné, pour le distinguer d'une valeur mesurée.
    if l.forced {
        let (c, s) = (l.angle.cos(), l.angle.sin());
        let y = -l.height / 2.0 - l.height * 0.35;
        let at = |x: f64| [l.at[0] + x * c - y * s, l.at[1] + x * s + y * c];
        out.push(item(
            level,
            object,
            "dimension",
            Shape::Polyline(vec![at(-l.width / 2.0), at(l.width / 2.0)]),
        ));
    }
}

/// Cotes automatiques de tous les niveaux en plan, à l'échelle de la vue ; rien si le calque
/// des cotes est masqué dans la vue.
pub fn plan_items(
    p: &Project,
    scale: u32,
    hidden_layers: &[ProjectId],
) -> Result<Vec<Item>, CommandError> {
    if p.default_layer(LayerCategory::Dimension)
        .is_some_and(|l| hidden_layers.contains(&l.id))
    {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for l in &p.levels {
        let t = plancraft_commands::dimension::Target::Plan { level: l.id, scale };
        let d = plancraft_commands::dimension::compute(p, t)?;
        let manual = plancraft_commands::annotation::compute(p, t, &d);
        let st = plancraft_commands::dimension::style(p, l.id);
        out.extend(items(&d, &st, scale, l.id));
        out.extend(items(&manual, &st, scale, l.id));
    }
    Ok(out)
}

/// Cotes temporaires de l'outil (S07.4/REQ-01) dans leur style distinct (catégories
/// `temporary` et `temporary_mark`) ; rien sans sélection (REQ-08).
pub fn temporary_items(
    tool: &crate::tools::TemporaryTool,
    style: &DimensionStyle,
    scale: u32,
) -> Vec<Item> {
    let Some(level) = tool.level_id() else {
        return Vec::new();
    };
    let dims = tool.drawing(style, scale);
    items(&dims, style, scale, level)
        .into_iter()
        .map(|mut it| {
            it.category = if it.category == "dimension_mark" {
                "temporary_mark".into()
            } else {
                "temporary".into()
            };
            it
        })
        .collect()
}
