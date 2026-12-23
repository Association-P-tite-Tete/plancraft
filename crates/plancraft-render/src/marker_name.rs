//! Noms des repères de coupe et d'élévation en plan : à leur place habituelle à l'écran ; sur une
//! feuille, de taille constante sur le papier, entiers dans le cadre de la vue et à l'écart des
//! cotes et des symboles.

use plancraft_model::{Project, ProjectId};

use crate::elevation::item;
use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Échelle à laquelle la taille d'un nom en mm du projet est celle du papier.
const PAPER_SCALE: f64 = 50.0;
/// Marge libre autour d'un nom, en hauteurs de capitale.
const CLEARANCE: f64 = 0.3;
/// Éloignement le plus grand d'un nom de sa place habituelle, en mm papier.
const REACH_MM: f64 = 25.0;
/// Pas de recherche d'une place libre, en mm papier.
const STEP_MM: f64 = 1.0;

/// Nom d'un repère : posé à `gap` hauteurs de texte de `base`, dans le sens `away`.
#[derive(Debug, Clone)]
pub(crate) struct MarkerName {
    pub object: ProjectId,
    pub level: ProjectId,
    pub text: String,
    /// Centre du repère : hors du cadre d'une fenêtre, son nom ne s'y écrit pas.
    pub marker: Point,
    pub base: Point,
    pub away: Point,
    pub gap: f64,
    pub align: Align,
    /// Hauteur de capitale en plan, en mm.
    pub height: f64,
}

impl MarkerName {
    /// Milieu du bord d'appui du texte de hauteur `h`, à sa place habituelle.
    fn place(&self, h: f64) -> Point {
        [
            self.base[0] + self.away[0] * self.gap * h,
            self.base[1] + self.away[1] * self.gap * h,
        ]
    }

    /// Éléments du nom à sa place habituelle.
    pub fn items(&self) -> Vec<Item> {
        let c = self.place(self.height);
        let rows = [self.text.as_str()];
        self.rows(&rows, c, self.height, self.align)
    }

    /// Lignes `rows` de hauteur `h`, centrées en hauteur sur `c`.
    fn rows(&self, rows: &[&str], c: Point, h: f64, align: Align) -> Vec<Item> {
        let pitch = crate::room_label::LINE_PITCH * h;
        let top = c[1] - h / 2.0 + (rows.len() - 1) as f64 * pitch / 2.0;
        let mut out = Vec::new();
        for (k, row) in rows.iter().enumerate() {
            let at = [c[0], top - k as f64 * pitch];
            for s in text::strokes(row, at, h, align) {
                out.push(item(self.object, self.level, "text", Shape::Polyline(s)));
            }
            out.push(text::anchor_item(
                self.level,
                self.object,
                row,
                text::anchor_points(row, at, h, align),
            ));
        }
        out
    }

    /// Éléments du nom sur une feuille au `1:scale`, dans la partie `window` du dessin que montre
    /// la fenêtre, là où ils croisent le moins les éléments `drawn`. Le nom reste du même côté des
    /// murs que son repère et hors des noms déjà posés, `taken`, tant que la place le permet ; son
    /// cadre s'ajoute à `taken`. Rend aussi le nombre de traits croisés.
    fn placed(
        &self,
        scale: f64,
        window: [f64; 4],
        drawn: &[Item],
        taken: &mut Vec<[f64; 4]>,
    ) -> (usize, Vec<Item>) {
        let within = |p: Point| {
            p[0] >= window[0] && p[0] <= window[2] && p[1] >= window[1] && p[1] <= window[3]
        };
        if !within(self.marker) {
            return (0, Vec::new());
        }
        let h = self.height / PAPER_SCALE * scale;
        let place = self.place(h);
        let walls = walls(drawn, self.level);
        let same_side = |c: Point| !walls.iter().any(|w| cross([self.marker, c], *w));
        for (keep_side, keep_clear) in [(true, true), (false, true), (false, false)] {
            let mut best: Option<(usize, f64, Vec<&str>, Point, Point)> = None;
            for rows in wraps(&self.text) {
                let w = rows.iter().map(|r| text::width(r, h)).fold(0.0, f64::max);
                let tall = h * (1.0 + (rows.len() - 1) as f64 * crate::room_label::LINE_PITCH);
                let half = [w / 2.0 + CLEARANCE * h, tall / 2.0 + CLEARANCE * h];
                // Centre habituel du texte, ramené dans la fenêtre.
                let shift = match self.align {
                    Align::Left => w / 2.0,
                    Align::Center => 0.0,
                    Align::Right => -w / 2.0,
                };
                let bounds = [
                    window[0] + half[0],
                    window[1] + half[1],
                    window[2] - half[0],
                    window[3] - half[1],
                ];
                if bounds[0] > bounds[2] || bounds[1] > bounds[3] {
                    continue;
                }
                // Plusieurs lignes : le bloc s'éloigne d'autant du repère.
                let extra = (tall - h) / 2.0;
                let usual = [place[0] + shift, place[1] + self.away[1] * extra];
                let at = [
                    usual[0].clamp(bounds[0], bounds[2]),
                    usual[1].clamp(bounds[1], bounds[3]),
                ];
                let free = |c: Point| {
                    let b = frame(c, half);
                    !taken
                        .iter()
                        .any(|t| b[0] < t[2] && b[2] > t[0] && b[1] < t[3] && b[3] > t[1])
                };
                let (crossed, c) = crate::room_label::clear_within(
                    at,
                    half,
                    [REACH_MM * scale, STEP_MM * scale],
                    self.level,
                    drawn,
                    |c| {
                        c[0] >= bounds[0]
                            && c[1] >= bounds[1]
                            && c[0] <= bounds[2]
                            && c[1] <= bounds[3]
                            && (!keep_clear || free(c))
                            && (!keep_side || same_side(c))
                    },
                );
                if crossed == usize::MAX {
                    continue;
                }
                let far = (c[0] - usual[0]).hypot(c[1] - usual[1]);
                if best
                    .as_ref()
                    .is_none_or(|b| crossed < b.0 || (crossed == b.0 && far + h < b.1))
                {
                    best = Some((crossed, far, rows, c, half));
                }
            }
            if let Some((crossed, _, rows, c, half)) = best {
                taken.push(frame(c, half));
                return (crossed, self.rows(&rows, c, h, Align::Center));
            }
        }
        (0, Vec::new())
    }
}

/// Rectangle de centre `c` et de demi-côtés `half`.
fn frame(c: Point, half: Point) -> [f64; 4] {
    [
        c[0] - half[0],
        c[1] - half[1],
        c[0] + half[0],
        c[1] + half[1],
    ]
}

/// Côtés des murs du niveau.
fn walls(drawn: &[Item], level: ProjectId) -> Vec<[Point; 2]> {
    let mut out = Vec::new();
    for it in drawn {
        if it.level_id != level || crate::scene::plain_category(&it.category) != "wall" {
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

/// Vrai si les segments `s` et `t` se coupent.
fn cross(s: [Point; 2], t: [Point; 2]) -> bool {
    let side = |[a, b]: [Point; 2], p: Point| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    side(s, t[0]) * side(s, t[1]) < 0.0 && side(t, s[0]) * side(t, s[1]) < 0.0
}

/// Vue plan `scene` d'une feuille : ses noms de repères sont retirés, à reposer par [`place`]
/// quand le reste du dessin est connu.
pub(crate) fn take(p: &Project, items: &mut Vec<Item>) {
    let marker = |id: ProjectId| {
        p.sections.iter().any(|s| s.id == id) || p.elevations.iter().any(|e| e.id == id)
    };
    items.retain(|it| !(marker(it.object_id) && (it.text.is_some() || it.category == "text")));
}

/// Pose les noms des repères du niveau `level` parmi les éléments `items` d'une vue au
/// `1:scale` dont la fenêtre montre la partie `window`.
pub(crate) fn place(
    p: &Project,
    level: ProjectId,
    scale: u32,
    window: [f64; 4],
    items: &mut Vec<Item>,
) {
    let Some(level) = p.levels.iter().find(|l| l.id == level) else {
        return;
    };
    let elevations = crate::elevation::names(p, level);
    let sections = crate::section::names(p, level);
    // Le premier nom posé prend la meilleure place : on garde l'ordre qui croise le moins de
    // traits.
    let try_order = |order: [&[MarkerName]; 2]| {
        let mut taken = Vec::new();
        let mut out = Vec::new();
        let mut crossed = 0;
        for n in order.into_iter().flatten() {
            let (k, name) = n.placed(f64::from(scale.max(1)), window, items, &mut taken);
            crossed += k;
            out.extend(name);
        }
        (crossed, out)
    };
    let mut best = try_order([&elevations, &sections]);
    if best.0 > 0 && !sections.is_empty() && !elevations.is_empty() {
        let other = try_order([&sections, &elevations]);
        if other.0 < best.0 {
            best = other;
        }
    }
    items.extend(best.1);
}

/// Découpes d'un nom entre ses mots : sur une ligne, puis sur deux et plus, la plus étroite de
/// chaque nombre de lignes.
fn wraps(name: &str) -> Vec<Vec<&str>> {
    let cuts: Vec<usize> = name
        .char_indices()
        .filter(|(i, c)| *c == ' ' && *i > 0)
        .map(|(i, _)| i)
        .collect();
    let mut out = vec![vec![name]];
    for lines in 2..=(cuts.len() + 1).min(3) {
        let mut best: Option<(usize, Vec<&str>)> = None;
        let mut pick = |at: &[usize]| {
            let mut rows = Vec::new();
            let mut from = 0;
            for c in at {
                rows.push(name[from..*c].trim());
                from = *c;
            }
            rows.push(name[from..].trim());
            let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
            if best.as_ref().is_none_or(|b| w < b.0) {
                best = Some((w, rows));
            }
        };
        for (i, a) in cuts.iter().enumerate() {
            if lines == 2 {
                pick(&[*a]);
            } else {
                for b in &cuts[i + 1..] {
                    pick(&[*a, *b]);
                }
            }
        }
        out.extend(best.map(|b| b.1));
    }
    out
}
