//! Dessin vectoriel d'une feuille de mise en page (S11.1).
//!
//! [`sheet_scene`] traduit une feuille en une [`Scene`] en millimètres papier : cadre, puis
//! chaque fenêtre de vue, dont le dessin (plan d'une vue enregistrée, élévation, coupe) est
//! recalculé depuis le modèle, ramené à l'échelle de la fenêtre et rogné à son cadre. C'est la
//! même scène pour l'écran ([`render_sheet`], `view.render`) et pour l'export PDF (S11.3) : le
//! papier et l'écran ne peuvent pas diverger.
//!
//! La scène se dessine à l'échelle 1:1 : traits, hachures et textes, définis en mm papier dans
//! les styles, gardent l'épaisseur qu'ils ont sur le papier.

use plancraft_commands::sheet::{placement, plan_level, PlacedView, Placement, TRADE_STYLES};
use plancraft_commands::CommandError;
use plancraft_model::{Project, ProjectId, Sheet, ViewNetwork, Viewport};

use crate::scene::{Item, Layer, Point, Scene, Shape};

/// Catégorie du cadre de la feuille (style : trait par défaut).
pub const FRAME_CATEGORY: &str = "sheet_frame";
/// Retrait de la légende des phases dans le coin haut gauche de sa fenêtre, en mm papier.
const LEGEND_INSET: f64 = 3.0;

/// Catégorie des titres de vue (style et calque des textes et légendes).
const TITLE_CATEGORY: &str = crate::annotation::CATEGORY;
/// Hauteur des capitales du titre et de l'échelle d'une vue, en mm papier.
const TITLE_MM: f64 = 5.0;
const TITLE_SCALE_MM: f64 = 3.0;
/// Lignes de base du titre et de l'échelle, depuis le bas du cadre de la fenêtre.
const TITLE_BASE_MM: f64 = 6.5;
const TITLE_SCALE_BASE_MM: f64 = 1.5;
/// Écart entre le cadre d'une vue et son titre posé dessous, en mm.
const TITLE_GAP_MM: f64 = 2.0;
/// Écart entre le bord haut du cadre d'une vue et son titre posé dedans, en mm.
const TITLE_INSET_MM: f64 = 1.5;
/// Largeur en dessous de laquelle un titre ne passe pas à la ligne, en mm.
const TITLE_MIN_WIDTH_MM: f64 = 60.0;
/// Interligne d'un titre sur plusieurs lignes.
const TITLE_PITCH_MM: f64 = 7.5;
/// Interligne des mentions sous l'échelle.
const TITLE_NOTE_PITCH_MM: f64 = 4.0;

/// Dessin d'une vue posée, dans le repère de la vue, et niveau de scène à retenir.
fn view_scene(
    p: &Project,
    v: PlacedView<'_>,
    pl: &Placement,
) -> Result<(Scene, Option<ProjectId>), CommandError> {
    let scale = pl.scale;
    match v {
        PlacedView::Plan(saved) => {
            // Mêmes étapes que `view.render` d'une vue enregistrée (S06.6/REQ-06).
            let hidden: Vec<ProjectId> = match &saved.layers {
                None => Vec::new(),
                Some(visible) => p
                    .layers
                    .iter()
                    .map(|l| l.id)
                    .filter(|id| !visible.contains(id))
                    .collect(),
            };
            let phased = plancraft_commands::phase::visible_project(p, saved.phase);
            let shown = plancraft_commands::layer::visible_project(&phased, &hidden);
            let mut scene = crate::plan_scene(&shown);
            let level = plan_level(p, saved);
            crate::marker_name::take(&shown, &mut scene.items);
            if let Some(phase) = saved.phase {
                crate::phase::apply(&mut scene, &shown, phase);
            }
            if saved.style_id == crate::lot::STYLE {
                crate::lot::apply(&mut scene, &shown);
            }
            if saved.style_id == crate::takeoff::STYLE {
                crate::takeoff::apply(&mut scene, &shown, scale);
            }
            if saved.style_id == crate::model::ROOF_STYLE {
                scene.items.extend(crate::model::roof_slopes(&shown));
            }
            scene
                .items
                .extend(crate::dimension::plan_items(p, scale, &hidden)?);
            // Textes, repères et légendes (S07.3) à l'échelle de la fenêtre.
            scene
                .items
                .extend(crate::annotation::plan_items(p, scale, &hidden));
            // Désordres de visite (S21.3).
            scene.items.extend(crate::defect::plan_items(p, scale));
            // Repères des objets numérotés (S17.3/REQ-06).
            let marks = crate::schedule::plan_items(&shown, scale, &hidden, &scene.items);
            scene.items.extend(marks);
            // Noms des repères de coupe et d'élévation, entiers dans la fenêtre.
            if let Some(level) = level {
                crate::marker_name::place(&shown, level, scale, pl.window(), &mut scene.items);
            }
            // Étiquettes des pièces visibles (S05.3), en mm papier à l'échelle de la fenêtre, là où
            // elles ne croisent rien de ce qui précède.
            let only = level.as_ref().map(std::slice::from_ref);
            let labels = crate::room_label::plan_items_on(&shown, scale, &scene.items, only);
            scene.items.extend(labels);
            Ok((scene, level))
        }
        PlacedView::Elevation(e) => {
            let e = plancraft_model::Elevation { scale, ..e.clone() };
            let (scene, _) = crate::elevation::elevation_scene(p, &e)?;
            Ok((scene, Some(e.id)))
        }
        PlacedView::Section(s) => {
            let s = plancraft_model::Section { scale, ..s.clone() };
            let (scene, _) = crate::section::section_scene(p, &s)?;
            Ok((scene, Some(s.id)))
        }
        PlacedView::SitePlan(sp) => {
            let sp = plancraft_model::SitePlan {
                scale,
                ..sp.clone()
            };
            let (scene, _) = crate::siteplan::siteplan_scene(p, &sp)?;
            Ok((scene, Some(sp.id)))
        }
        PlacedView::Diagram(x) => {
            let (scene, _) = crate::elec::diagram_scene(p, x, Some(pl.rect[2] * f64::from(scale)));
            Ok((scene, Some(x.id)))
        }
    }
}

/// Polygone rogné à un rectangle `[xmin, ymin, xmax, ymax]` (Sutherland-Hodgman).
pub fn clip_polygon(poly: &[Point], r: [f64; 4]) -> Vec<Point> {
    let mut out: Vec<Point> = poly.to_vec();
    // Chaque bord : (axe, limite, garder au-dessus).
    for (axis, limit, above) in [
        (0, r[0], true),
        (0, r[2], false),
        (1, r[1], true),
        (1, r[3], false),
    ] {
        if out.is_empty() {
            break;
        }
        let inside = |p: &Point| {
            if above {
                p[axis] >= limit
            } else {
                p[axis] <= limit
            }
        };
        let input = std::mem::take(&mut out);
        for i in 0..input.len() {
            let cur = input[i];
            let prev = input[(i + input.len() - 1) % input.len()];
            let cross = |a: Point, b: Point| {
                let t = (limit - a[axis]) / (b[axis] - a[axis]);
                [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
            };
            match (inside(&prev), inside(&cur)) {
                (true, true) => out.push(cur),
                (true, false) => out.push(cross(prev, cur)),
                (false, true) => {
                    out.push(cross(prev, cur));
                    out.push(cur);
                }
                (false, false) => {}
            }
        }
    }
    out
}

/// Ligne brisée rognée à un rectangle : morceaux restés dedans (Liang-Barsky par segment).
pub fn clip_polyline(line: &[Point], r: [f64; 4]) -> Vec<Vec<Point>> {
    let mut runs: Vec<Vec<Point>> = Vec::new();
    let mut cur: Vec<Point> = Vec::new();
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let mut visible = true;
        for (p, q) in [
            (-d[0], a[0] - r[0]),
            (d[0], r[2] - a[0]),
            (-d[1], a[1] - r[1]),
            (d[1], r[3] - a[1]),
        ] {
            if p == 0.0 {
                if q < 0.0 {
                    visible = false;
                    break;
                }
            } else {
                let t = q / p;
                if p < 0.0 {
                    t0 = t0.max(t);
                } else {
                    t1 = t1.min(t);
                }
            }
        }
        if !visible || t0 > t1 {
            if cur.len() >= 2 {
                runs.push(std::mem::take(&mut cur));
            }
            cur.clear();
            continue;
        }
        let pa = [a[0] + t0 * d[0], a[1] + t0 * d[1]];
        let pb = [a[0] + t1 * d[0], a[1] + t1 * d[1]];
        if cur.last() != Some(&pa) {
            if cur.len() >= 2 {
                runs.push(std::mem::take(&mut cur));
            }
            cur = vec![pa];
        }
        cur.push(pb);
        if t1 < 1.0 {
            runs.push(std::mem::take(&mut cur));
        }
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    runs
}

/// Éléments d'une vue ramenés sur la feuille : points passés au repère papier, formes rognées
/// au cadre de la fenêtre.
fn place_items(items: &[&Item], pl: &Placement, sheet: ProjectId, out: &mut Vec<Item>) {
    let clip = pl.clip();
    let map = |pts: &[Point]| -> Vec<Point> { pts.iter().map(|p| pl.to_paper(*p)).collect() };
    for it in items {
        // Repère de texte (S11.3) : déplacé entier, gardé s'il tient dans le cadre.
        if it.text.is_some() {
            let pts = map(it.shape.points());
            let inside = pts
                .iter()
                .all(|p| p[0] >= clip[0] && p[0] <= clip[2] && p[1] >= clip[1] && p[1] <= clip[3]);
            if inside {
                out.push(Item {
                    level_id: sheet,
                    version: it.version ^ crate::model::fingerprint(&pts),
                    shape: Shape::Polyline(pts),
                    ..(*it).clone()
                });
            }
            continue;
        }
        let layers: Vec<Layer> = it
            .layers
            .iter()
            .filter_map(|l| {
                let polygon = clip_polygon(&map(&l.polygon), clip);
                (polygon.len() >= 3).then(|| Layer {
                    polygon,
                    material: l.material.clone(),
                })
            })
            .collect();
        let shapes: Vec<Shape> = match &it.shape {
            Shape::Polygon(poly) => {
                let c = clip_polygon(&map(poly), clip);
                if c.len() >= 3 {
                    vec![Shape::Polygon(c)]
                } else {
                    Vec::new()
                }
            }
            Shape::Polyline(line) => clip_polyline(&map(line), clip)
                .into_iter()
                .map(Shape::Polyline)
                .collect(),
        };
        for (k, shape) in shapes.into_iter().enumerate() {
            out.push(Item {
                text: None,
                object_id: it.object_id,
                level_id: sheet,
                category: it.category.clone(),
                version: it.version
                    ^ crate::model::fingerprint(shape.points()).rotate_left(k as u32 + 1),
                shape,
                // Les couches suivent le premier morceau de leur forme.
                layers: if k == 0 { layers.clone() } else { Vec::new() },
                stroke: it.stroke,
            });
        }
    }
}

/// Cadre de la feuille (REQ-03).
fn frame_item(sheet: &Sheet) -> Item {
    let f = sheet.frame();
    let ring = vec![
        [f[0], f[1]],
        [f[2], f[1]],
        [f[2], f[3]],
        [f[0], f[3]],
        [f[0], f[1]],
    ];
    Item {
        text: None,
        object_id: ProjectId::nil(),
        level_id: sheet.id,
        category: FRAME_CATEGORY.into(),
        version: crate::model::fingerprint(&ring),
        shape: Shape::Polyline(ring),
        layers: Vec::new(),
        stroke: true,
    }
}

/// Bords gauche et droit entre lesquels tient le titre d'une vue, en mm : une fenêtre étroite
/// laisse son titre dépasser, sans atteindre ses voisines ni le bord de la feuille.
fn title_span(sheet: &Sheet, vp: &Viewport) -> [f64; 2] {
    let r = vp.rect_mm;
    let (left, right) = (r[0], r[0] + r[2]);
    let f = sheet.frame();
    let mut span = [f[0], f[2]];
    let beside = |q: &[f64; 4]| q[1] < r[1] + r[3] && q[1] + q[3] > r[1];
    for q in sheet.viewports.iter().map(|o| o.rect_mm).filter(beside) {
        if q[0] + q[2] <= left {
            span[0] = span[0].max(q[0] + q[2]);
        }
        if q[0] >= right {
            span[1] = span[1].min(q[0]);
        }
    }
    [
        left.min(span[0] + TITLE_GAP_MM),
        right.max(span[1] - TITLE_GAP_MM),
    ]
}

/// Milieu d'un texte de demi-largeur `half`, au plus près de `x` entre les bords `span` ; `None`
/// s'il n'y tient pas.
fn centered(x: f64, half: f64, span: [f64; 2]) -> Option<f64> {
    let (a, b) = (span[0] + half, span[1] - half);
    (a <= b).then(|| x.clamp(a, b))
}

/// Titre de la vue, son échelle et ses mentions, centrés sous le cadre de la fenêtre. Sans place
/// libre à cet endroit, ils vont en bas du cadre, au-dessus de lui, puis en haut du cadre.
/// `drawn` : tout ce que porte déjà la feuille.
fn title_items(p: &Project, sheet: &Sheet, vp: &Viewport, drawn: &[Item]) -> Vec<Item> {
    let Some((pl, v, _)) = placement(p, vp) else {
        return Vec::new();
    };
    let scale = pl.scale;
    let tr = |key: &str, name: &str, value: String| {
        let params = serde_json::Map::from_iter([(name.to_owned(), value.into())]);
        plancraft_commands::i18n::translate(&plancraft_commands::notes::language(p), key, &params)
    };
    let title = match v {
        // Une coupe ou une élévation intérieure porte d'ordinaire une seule lettre.
        PlacedView::Section(s) if s.name.chars().count() <= 2 => {
            tr("sheet-title-section", "name", s.name.clone())
        }
        PlacedView::Elevation(e) if e.name.chars().count() <= 2 => {
            let title = tr("sheet-title-elevation", "name", e.name.clone());
            // La pièce regardée se lit dans le titre : « Élévation intérieure C, Cuisine ».
            let room = plancraft_geom::elevation::interior_view(p, e)
                .ok()
                .and_then(|v| v.room_id)
                .and_then(|id| p.levels.iter().flat_map(|l| &l.rooms).find(|r| r.id == id))
                .map(|r| r.name.clone());
            match room {
                Some(room) => format!("{title}, {room}"),
                None => title,
            }
        }
        PlacedView::Diagram(x) => tr("sheet-title-diagram", "name", x.name.clone()),
        _ => v.name().to_owned(),
    };
    let r = vp.rect_mm;
    let span = title_span(sheet, vp);
    let width = r[2].max(TITLE_MIN_WIDTH_MM.min(span[1] - span[0]));
    let wrap = |t: &str, size: f64| plancraft_geom::dimension::wrap_text(t, size, width);
    // Sous le titre : l'échelle, puis les réseaux ajoutés à la vue (le cheminement électrique est
    // de principe).
    let mut small = Vec::new();
    if !matches!(v, PlacedView::Diagram(_)) {
        let s = tr("sheet-title-scale", "scale", scale.to_string());
        small.extend(wrap(&s, TITLE_SCALE_MM));
    }
    let scale_lines = small.len().min(1);
    for n in &vp.networks {
        let key = match n {
            ViewNetwork::Electrical => "sheet-title-networks-electrical",
            ViewNetwork::Plumbing => "sheet-title-networks-plumbing",
        };
        small.extend(wrap(&tr(key, "", String::new()), TITLE_SCALE_MM));
    }
    // Lignes de bas en haut : la dernière reste à sa place, chacune relève celles du dessus.
    let raised = (small.len() - scale_lines) as f64 * TITLE_NOTE_PITCH_MM;
    let title = wrap(&title, TITLE_MM);
    let (lines, notes) = (title.len(), small.len());
    let rows: Vec<(String, f64, f64)> = title
        .into_iter()
        .enumerate()
        .map(|(k, t)| {
            let above = (lines - 1 - k) as f64 * TITLE_PITCH_MM;
            (t, TITLE_MM, TITLE_BASE_MM + raised + above)
        })
        .chain(small.into_iter().enumerate().map(|(k, t)| {
            let above = (notes - 1 - k) as f64 * TITLE_NOTE_PITCH_MM;
            (t, TITLE_SCALE_MM, TITLE_SCALE_BASE_MM + above)
        }))
        .collect();
    let last = rows.iter().map(|r| r.2).fold(f64::INFINITY, f64::min);
    let top = TITLE_MM + rows.first().map_or(TITLE_BASE_MM, |r| r.2);
    let half = [
        rows.iter()
            .map(|(t, size, _)| crate::text::width(t, *size))
            .fold(0.0, f64::max)
            / 2.0,
        (top - last) / 2.0,
    ];
    // Titre `dy` plus bas que sa place dans le cadre : traits croisés, autre fenêtre touchée.
    let f = sheet.frame();
    let middle = r[0] + r[2] / 2.0;
    let x = centered(middle, half[0], span).unwrap_or(middle.max(f[0]).min(f[2]));
    let look = |dy: f64| {
        let c = [x, r[1] + (top + last) / 2.0 - dy];
        let box_ = [
            c[0] - half[0],
            c[1] - half[1],
            c[0] + half[0],
            c[1] + half[1],
        ];
        let on_paper = box_[1] >= f[1] + TITLE_GAP_MM && box_[3] <= f[3] - TITLE_GAP_MM;
        let shared = sheet.viewports.iter().any(|o| {
            let q = o.rect_mm;
            o.id != vp.id
                && box_[0] < q[0] + q[2]
                && box_[2] > q[0]
                && box_[1] < q[1] + q[3]
                && box_[3] > q[1]
        });
        let free = !crate::room_label::crosses(c, half, sheet.id, drawn);
        (on_paper, shared, free)
    };
    let below = top + TITLE_GAP_MM;
    let above = last - r[3] - TITLE_GAP_MM;
    let inside_top = top - r[3] + TITLE_INSET_MM;
    let clear = |dy: f64, may_share: bool| {
        let (on_paper, shared, free) = look(dy);
        on_paper && free && (may_share || !shared)
    };
    let dy = if clear(below, false) {
        below
    } else if look(0.0).2 {
        0.0
    } else if clear(above, false) {
        above
    } else if look(inside_top).2 {
        inside_top
    } else if clear(below, true) {
        below
    } else {
        0.0
    };
    let mut out = Vec::new();
    for (text, size, base) in rows {
        let at = [x, r[1] + base - dy];
        for s in crate::text::strokes(&text, at, size, crate::text::Align::Center) {
            out.push(Item {
                text: None,
                object_id: vp.id,
                level_id: sheet.id,
                category: TITLE_CATEGORY.into(),
                version: crate::model::fingerprint(&s),
                shape: Shape::Polyline(s),
                layers: Vec::new(),
                stroke: true,
            });
        }
        let anchor = crate::text::anchor_points(&text, at, size, crate::text::Align::Center);
        out.push(crate::text::anchor_item(sheet.id, vp.id, &text, anchor));
    }
    out
}

/// Dessin d'une fenêtre de vue sur la feuille ; rien si la vue posée n'existe plus.
fn viewport_items(
    p: &Project,
    sheet: &Sheet,
    vp: &Viewport,
    scene: &mut Scene,
) -> Result<(), CommandError> {
    let Some((pl, v, _)) = placement(p, vp) else {
        return Ok(());
    };
    let (view, level) = view_scene(p, v, &pl)?;
    // Un plan de métier ne porte pas les repères de coupe et d'élévation du plan d'architecte.
    let trade = matches!(v, PlacedView::Plan(s) if TRADE_STYLES.contains(&s.style_id.as_str()));
    let marker = |id: ProjectId| {
        p.sections.iter().any(|s| s.id == id) || p.elevations.iter().any(|e| e.id == id)
    };
    let items: Vec<&Item> = view
        .items
        .iter()
        .filter(|it| Some(it.level_id) == level && !(trade && marker(it.object_id)))
        .collect();
    let first = scene.items.len();
    place_items(&items, &pl, sheet.id, &mut scene.items);
    // La vue garde son style : ses catégories le nomment (`plomberie/pipe_cold`). Une vue
    // verticale qui montre des réseaux prend le style de leur métier.
    let style = match v {
        PlacedView::Plan(saved) => Some(saved.style_id.as_str()),
        PlacedView::Elevation(_) | PlacedView::Section(_) => crate::network::style(&vp.networks),
        PlacedView::SitePlan(_) | PlacedView::Diagram(_) => None,
    };
    if let Some(id) = style.filter(|id| {
        *id != plancraft_commands::view::PlanView::default().style_id
            && plancraft_commands::view::style(id).is_some()
    }) {
        for it in &mut scene.items[first..] {
            if it.text.is_none() {
                it.category = format!("{id}/{}", it.category);
            }
        }
    }
    if let Some(level) = level {
        let networks = crate::network::items(p, v, &vp.networks, level, pl.scale);
        let networks: Vec<&Item> = networks.iter().collect();
        place_items(&networks, &pl, sheet.id, &mut scene.items);
    }
    for (k, look) in view.phase_looks {
        scene.phase_looks.entry(k).or_insert(look);
    }
    // Légende des phases d'une vue de phase (S16.1/REQ-08), dans le coin haut gauche du cadre.
    if let PlacedView::Plan(saved) = v {
        if let Some(phase) = saved
            .phase
            .filter(|ph| !crate::phase::legend_states(*ph).is_empty())
        {
            let r = vp.rect_mm;
            let at = [r[0] + LEGEND_INSET, r[1] + r[3] - LEGEND_INSET];
            let legend = crate::phase::legend(p, phase, at, 1.0, sheet.id);
            scene.items.extend(legend.items);
            for (k, look) in legend.phase_looks {
                scene.phase_looks.entry(k).or_insert(look);
            }
        }
    }
    Ok(())
}

/// Scène vectorielle d'une feuille, en mm papier, tous ses éléments au « niveau » de la feuille
/// (`sheet.id`) : cadre, puis fenêtres de vue dans leur ordre.
pub fn sheet_scene(p: &Project, sheet: &Sheet) -> Result<Scene, CommandError> {
    let mut scene = Scene {
        items: vec![frame_item(sheet)],
        ..Scene::default()
    };
    for vp in &sheet.viewports {
        viewport_items(p, sheet, vp, &mut scene)?;
    }
    // Nomenclatures posées (S17.3/REQ-08), recalculées depuis le modèle.
    scene.items.extend(crate::schedule::sheet_items(p, sheet));
    // Textes et légendes posés sur la feuille elle-même, en mm papier.
    scene.items.extend(crate::annotation::items(p, sheet.id, 1));
    // Cartouche et tableau des indices (S11.2).
    if let Some(i) = p.sheets.iter().position(|s| s.id == sheet.id) {
        scene.items.extend(crate::titleblock::items(p, i));
    }
    // Titres en dernier : ils prennent la place que le reste de la feuille laisse libre.
    for vp in &sheet.viewports {
        let title = title_items(p, sheet, vp, &scene.items);
        scene.items.extend(title);
    }
    Ok(scene)
}

/// Taille d'image d'une feuille : celle demandée, l'autre côté (ou les deux, grand côté
/// `long_side`) dans les proportions du papier.
pub fn image_size(
    sheet: &Sheet,
    width: Option<u32>,
    height: Option<u32>,
    long_side: u32,
) -> [u32; 2] {
    let [w, h] = sheet.size();
    let ratio = h / w;
    match (width, height) {
        (Some(a), Some(b)) => [a, b],
        (Some(a), None) => [a, (f64::from(a) * ratio).round().max(1.0) as u32],
        (None, Some(b)) => [(f64::from(b) / ratio).round().max(1.0) as u32, b],
        (None, None) if w >= h => [
            long_side,
            (f64::from(long_side) * ratio).round().max(1.0) as u32,
        ],
        (None, None) => [
            (f64::from(long_side) / ratio).round().max(1.0) as u32,
            long_side,
        ],
    }
}

/// Vue 1:1 qui montre toute la feuille dans une image de `size` pixels.
pub fn sheet_view(sheet: &Sheet, size: [u32; 2]) -> plancraft_commands::view::PlanView {
    let [w, h] = sheet.size();
    let k = (f64::from(size[0]) / w).min(f64::from(size[1]) / h);
    plancraft_commands::view::PlanView {
        level_id: Some(sheet.id),
        scale: 1,
        grid: false,
        center: [w / 2.0, h / 2.0],
        zoom: k / plancraft_commands::view::PX_PER_MM,
        viewport: [size[0].max(1), size[1].max(1)],
        ..Default::default()
    }
}

/// Image d'une feuille entière, de `size` pixels.
pub fn render_sheet(
    renderer: &mut impl crate::Raster2d,
    p: &Project,
    sheet: &Sheet,
    size: [u32; 2],
) -> Result<crate::Image, CommandError> {
    render_sheet_with_logo(renderer, p, sheet, size, None)
}

/// Image d'une feuille entière, avec le logo du cartouche (octets de l'image de la ressource
/// `designer.logo_asset_id`) posé dans sa zone (S11.2/REQ-03) ; sans logo, zone vide (REQ-08).
pub fn render_sheet_with_logo(
    renderer: &mut impl crate::Raster2d,
    p: &Project,
    sheet: &Sheet,
    size: [u32; 2],
    logo: Option<&[u8]>,
) -> Result<crate::Image, CommandError> {
    let scene = sheet_scene(p, sheet)?;
    let view = sheet_view(sheet, size);
    let index = p.sheets.iter().position(|s| s.id == sheet.id);
    let logo = logo.and_then(|b| plancraft_io::underlay::upright(b).ok());
    let underlay = match (
        logo.as_deref(),
        index.and_then(|i| crate::titleblock::logo_rect(p, i)),
    ) {
        (Some(bytes), Some((asset, rect))) => {
            plancraft_io::underlay::decode_image(bytes).ok().map(|r| {
                (
                    crate::titleblock::logo_underlay(&asset, [r.width, r.height], rect),
                    bytes,
                )
            })
        }
        _ => None,
    };
    let layers: Vec<crate::UnderlayLayer<'_>> = underlay
        .as_ref()
        .map(|(u, bytes)| crate::UnderlayLayer { underlay: u, bytes })
        .into_iter()
        .collect();
    Ok(renderer.render_full(&scene, &view, Some(sheet.id), None, &layers))
}
