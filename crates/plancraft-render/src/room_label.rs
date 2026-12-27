//! Étiquettes de pièces dans le rendu (S05.3) : lignes de texte à la police à traits, centrées
//! sur le point de l'étiquette, cadre facultatif.
//!
//! La taille est donnée en mm papier : multipliée par le dénominateur de l'échelle de la vue,
//! elle donne la même hauteur imprimée au 1:50 comme au 1:100 (REQ-09).

use plancraft_commands::room_label::{labels, style, RoomLabel};
use plancraft_model::{Project, ProjectId, RoomLabelFont, RoomLabelStyle};

use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Interligne, en hauteurs de capitale.
pub const LINE_PITCH: f64 = plancraft_geom::marker::LINE_PITCH;
/// Marge entre le texte et le cadre, en hauteurs de capitale.
const FRAME_MARGIN: f64 = 0.6;
/// Décalage du second tracé de la police grasse, en hauteurs de capitale.
const BOLD_OFFSET: f64 = 0.08;
/// Marge libre autour d'une étiquette sans cadre, en hauteurs de capitale.
const CLEARANCE: f64 = 0.4;
/// Pas de recherche d'une place libre, en mm, et nombre de pas par côté.
const STEP: f64 = 100.0;
const MAX_STEPS: f64 = 80.0;
/// Catégorie de style des étiquettes.
pub const CATEGORY: &str = "text";

fn item(level: ProjectId, room: ProjectId, shape: Shape) -> Item {
    Item {
        text: None,
        object_id: room,
        level_id: level,
        category: CATEGORY.into(),
        version: crate::model::fingerprint(shape.points()),
        shape,
        layers: Vec::new(),
        stroke: true,
    }
}

/// Demi-largeur et demi-hauteur d'une étiquette, en mm du projet.
fn half_size(label: &RoomLabel, style: &RoomLabelStyle, scale: u32) -> Point {
    let h = style.size_mm * f64::from(scale.max(1));
    let w = label
        .lines
        .iter()
        .map(|l| text::width(l, h))
        .fold(0.0, f64::max);
    let total = h + label.lines.len().saturating_sub(1) as f64 * LINE_PITCH * h;
    let m = if style.frame {
        FRAME_MARGIN * h
    } else {
        CLEARANCE * h
    };
    [w / 2.0 + m, total / 2.0 + m]
}

/// Éléments de fond : une étiquette peut les croiser.
pub(crate) fn background(category: &str) -> bool {
    matches!(
        crate::scene::plain_category(category),
        "wall"
            | "room"
            | "room_not_closed"
            | "slab"
            | "roof"
            | "floor_layout"
            | "height_threshold"
            | "drop_ceiling"
            | "takeoff_area"
            | "parcel"
    )
}

/// Vrai si le segment `a b` touche le rectangle de centre `c` et de demi-côtés `h`.
fn touches(a: Point, b: Point, c: Point, h: Point) -> bool {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for k in 0..2 {
        let (o, d) = (a[k] - c[k], b[k] - a[k]);
        if d.abs() < 1e-9 {
            if o.abs() > h[k] {
                return false;
            }
            continue;
        }
        let (x, y) = ((-h[k] - o) / d, (h[k] - o) / d);
        t0 = t0.max(x.min(y));
        t1 = t1.min(x.max(y));
    }
    t0 <= t1
}

/// Nombre de `segments` qui touchent le rectangle, compté jusqu'à `limit` : au-delà, la place est
/// déjà moins bonne que celle qu'on garde.
fn crossings(segments: &[[Point; 2]], c: Point, half: Point, limit: usize) -> usize {
    segments
        .iter()
        .filter(|[a, b]| touches(*a, *b, c, half))
        .take(limit)
        .count()
}

/// Segments des éléments `drawn` du niveau `level` qui approchent la zone `area` ; les catégories
/// que `skip` retient ne comptent pas.
fn segments(
    drawn: &[Item],
    level: ProjectId,
    area: [f64; 4],
    skip: impl Fn(&str) -> bool,
) -> Vec<[Point; 2]> {
    let near =
        |b: [f64; 4]| b[0] <= area[2] && b[2] >= area[0] && b[1] <= area[3] && b[3] >= area[1];
    let mut out: Vec<[Point; 2]> = Vec::new();
    for it in drawn {
        if it.level_id != level || it.text.is_some() || skip(&it.category) || !near(it.bbox()) {
            continue;
        }
        let pts = it.shape.points();
        out.extend(pts.windows(2).map(|w| [w[0], w[1]]));
        if let (Shape::Polygon(_), Some(a), Some(b)) = (&it.shape, pts.last(), pts.first()) {
            out.push([*a, *b]);
        }
    }
    out
}

/// Centre d'un petit texte de demi-côtés `half` prévu en `at` : `at` s'il n'y croise rien, sinon
/// le point le plus proche, à `reach` au plus, où il croise le moins de traits.
pub(crate) fn clear_near(
    at: Point,
    half: Point,
    reach: f64,
    level: ProjectId,
    drawn: &[Item],
) -> Point {
    clear_within(at, half, [reach, STEP], level, drawn, |_| true).1
}

/// Comme [`clear_near`], par pas de `search[1]` jusqu'à `search[0]`, parmi les centres
/// `allowed` ; avec le nombre de traits croisés, `usize::MAX` si aucun centre ne convient.
pub(crate) fn clear_within(
    at: Point,
    half: Point,
    search: [f64; 2],
    level: ProjectId,
    drawn: &[Item],
    allowed: impl Fn(Point) -> bool,
) -> (usize, Point) {
    let [reach, step] = search;
    let area = [
        at[0] - reach - half[0],
        at[1] - reach - half[1],
        at[0] + reach + half[0],
        at[1] + reach + half[1],
    ];
    let lines = segments(drawn, level, area, |c| {
        background(c) && crate::scene::plain_category(c) != "wall"
    });
    let first = if allowed(at) {
        crossings(&lines, at, half, usize::MAX)
    } else {
        usize::MAX
    };
    let mut best = (first, 0.0, at);
    let n = (reach / step) as i32;
    for i in -n..=n {
        for j in -n..=n {
            let d = [f64::from(i) * step, f64::from(j) * step];
            let far = d[0].hypot(d[1]);
            if best.0 == 0 && far >= best.1 || far > reach {
                continue;
            }
            let c = [at[0] + d[0], at[1] + d[1]];
            if !allowed(c) {
                continue;
            }
            let k = crossings(&lines, c, half, best.0.saturating_add(1));
            if k < best.0 || k == best.0 && far < best.1 {
                best = (k, far, c);
            }
        }
    }
    (best.0, best.2)
}

/// Vrai si un texte de centre `c` et de demi-côtés `half` croise un trait des éléments `drawn`.
pub(crate) fn crosses(c: Point, half: Point, level: ProjectId, drawn: &[Item]) -> bool {
    let area = [
        c[0] - half[0],
        c[1] - half[1],
        c[0] + half[0],
        c[1] + half[1],
    ];
    segments(drawn, level, area, |_| false)
        .iter()
        .any(|[a, b]| touches(*a, *b, c, half))
}

/// Point d'une étiquette automatique : le point habituel s'il ne croise rien, sinon le point de
/// la pièce le plus proche où elle tient sans rien croiser, à défaut celui qui croise le moins de
/// traits (`openings_first` : d'abord le moins de traits d'ouverture, #643). Avec le nombre de
/// traits d'ouverture croisés.
fn clear_point(
    label: &RoomLabel,
    style: &RoomLabelStyle,
    scale: u32,
    room: &plancraft_geom::rooms::Region,
    drawn: &[Item],
    openings_first: bool,
) -> (usize, Point) {
    let half = half_size(label, style, scale);
    let area = crate::scene::bbox(room.iter().flatten());
    let opening = |c: &str| crate::scene::plain_category(c) == "opening";
    let openings = segments(drawn, label.level_id, area, |c| !opening(c));
    let all = segments(drawn, label.level_id, area, background);
    // Traits d'ouverture (ou aucun : tous les traits se valent), puis traits en tout.
    let count = |c: Point, best: [usize; 2]| {
        let n = if openings_first {
            crossings(&openings, c, half, best[0].saturating_add(1))
        } else {
            0
        };
        let rest = if n < best[0] {
            usize::MAX
        } else {
            best[1].max(1)
        };
        [n, crossings(&all, c, half, rest)]
    };
    let start = label.point;
    let mut best = (count(start, [usize::MAX; 2]), 0.0, start);
    if best.0 == [0, 0] {
        return (0, start);
    }
    // Contour de la pièce : l'étiquette entière doit y tenir.
    let walls: Vec<[Point; 2]> = room
        .iter()
        .flat_map(|r| (0..r.len()).map(move |i| [r[i], r[(i + 1) % r.len()]]))
        .collect();
    let fits = |c: Point| {
        plancraft_geom::label::signed_distance(room, c) > 0.0
            && !walls.iter().any(|[a, b]| touches(*a, *b, c, half))
    };
    let (nx, ny) = (
        ((area[2] - area[0]) / STEP).min(MAX_STEPS) as i32,
        ((area[3] - area[1]) / STEP).min(MAX_STEPS) as i32,
    );
    for i in 0..=nx {
        for j in 0..=ny {
            let c = [
                area[0] + (area[2] - area[0]) * f64::from(i) / f64::from(nx.max(1)),
                area[1] + (area[3] - area[1]) * f64::from(j) / f64::from(ny.max(1)),
            ];
            let far = (c[0] - start[0]).hypot(c[1] - start[1]);
            // Une place libre plus proche est déjà trouvée.
            if best.0 == [0, 0] && far >= best.1 {
                continue;
            }
            // Le compte d'abord : il s'arrête tôt, tenir dans la pièce coûte plus cher.
            let n = count(c, best.0);
            if (n < best.0 || n == [0, 0]) && fits(c) {
                best = (n, far, c);
            }
        }
    }
    (crossings(&openings, best.2, half, usize::MAX), best.2)
}

/// Tailles essayées pour une étiquette coupée par une ouverture ; en dessous, elle ne se lit plus.
const SHRINK: [f64; 4] = [1.0, 0.85, 0.7, 0.55];

/// Point et taille d'une étiquette automatique : la plus grande taille où la place la plus libre
/// ne croise aucune ouverture ; à défaut, la plus grande qui en évite toutes au prix d'autres
/// traits ; à défaut, la taille normale.
fn place(
    label: &RoomLabel,
    style: &RoomLabelStyle,
    scale: u32,
    room: &plancraft_geom::rooms::Region,
    drawn: &[Item],
) -> (Point, f64) {
    let mut first = None;
    let tries = [false, true]
        .into_iter()
        .flat_map(|o| SHRINK.into_iter().map(move |size| (o, size)));
    for (openings_first, size) in tries {
        let style = RoomLabelStyle {
            size_mm: style.size_mm * size,
            ..style.clone()
        };
        let (cut, at) = clear_point(label, &style, scale, room, drawn, openings_first);
        if cut == 0 {
            return (at, size);
        }
        first.get_or_insert(at);
    }
    (first.unwrap_or(label.point), 1.0)
}

/// Éléments de scène d'une étiquette, à l'échelle `1:scale`.
pub fn label_items(label: &RoomLabel, style: &RoomLabelStyle, scale: u32) -> Vec<Item> {
    let h = style.size_mm * f64::from(scale.max(1));
    let pitch = LINE_PITCH * h;
    let n = label.lines.len();
    if n == 0 {
        return Vec::new();
    }
    let [cx, cy] = label.point;
    // Bloc centré : du haut de la première capitale au pied de la dernière ligne.
    let total = h + (n - 1) as f64 * pitch;
    let top = cy + total / 2.0;
    let mut out = Vec::new();
    let mut width: f64 = 0.0;
    for (i, line) in label.lines.iter().enumerate() {
        let base = top - h - i as f64 * pitch;
        width = width.max(text::width(line, h));
        let offsets: &[f64] = match style.font {
            RoomLabelFont::Regular => &[0.0],
            RoomLabelFont::Bold => &[0.0, BOLD_OFFSET],
        };
        for dx in offsets {
            for stroke in text::strokes(line, [cx + dx * h, base], h, Align::Center) {
                out.push(item(label.level_id, label.room_id, Shape::Polyline(stroke)));
            }
        }
        out.push(text::anchor_item(
            label.level_id,
            label.room_id,
            line,
            text::anchor_points(line, [cx, base], h, Align::Center),
        ));
    }
    if style.frame {
        let m = FRAME_MARGIN * h;
        let (x0, x1) = (cx - width / 2.0 - m, cx + width / 2.0 + m);
        let (y0, y1) = (top - total - m, top + m);
        let frame: Vec<Point> = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]];
        out.push(item(label.level_id, label.room_id, Shape::Polyline(frame)));
    }
    out
}

/// Étiquettes des pièces de tous les niveaux du projet `p` (déjà réduit aux calques et à la
/// phase de la vue), à l'échelle `1:scale`. Une étiquette que l'utilisateur n'a pas déplacée se
/// pose là où elle croise le moins les éléments `drawn` déjà dessinés.
pub fn plan_items(p: &Project, scale: u32, drawn: &[Item]) -> Vec<Item> {
    plan_items_on(p, scale, drawn, None)
}

/// Comme [`plan_items`], pour les seuls niveaux `only` s'ils sont donnés : placer les étiquettes d'un
/// niveau qui n'est pas montré ne sert à rien, et c'est ce qui coûte le plus dans un plan (#674).
pub(crate) fn plan_items_on(
    p: &Project,
    scale: u32,
    drawn: &[Item],
    only: Option<&[ProjectId]>,
) -> Vec<Item> {
    let mut out = Vec::new();
    for level in &p.levels {
        if level.rooms.is_empty() || only.is_some_and(|ids| !ids.contains(&level.id)) {
            continue;
        }
        let st = style(p, level.id);
        for mut l in labels(p, level, &st) {
            let mut st = st.clone();
            if !l.moved {
                if let Some(room) = level.rooms.iter().find(|r| r.id == l.room_id) {
                    let (point, size) = place(&l, &st, scale, &room.polygon, drawn);
                    l.point = point;
                    st.size_mm *= size;
                }
            }
            out.extend(label_items(&l, &st, scale));
        }
    }
    out
}
