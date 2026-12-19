//! Coupes (S06.4) : plan vertical de coupe le long d'une ligne tracée en plan, parties coupées
//! par couche (hachurées selon leur matériau au rendu), objets vus au-delà, traits de niveau.
//!
//! Repère du dessin : `u` horizontal en mm (vers la droite de l'observateur, 0 au point de la
//! ligne le plus à gauche), `z` altitude absolue en mm. Profondeur : distance au plan de coupe,
//! le long de la direction du regard.
//!
//! **Coupé** (REQ-03, REQ-04) : la ligne de coupe est intersectée avec le contour en plan de
//! chaque couche de mur (raccords compris), de chaque couche de plancher (trémies retirées) et de
//! chaque marche d'escalier ; chaque intervalle traversé, étendu sur la hauteur de l'objet, donne
//! une partie coupée rectangulaire. Les ouvertures percent les murs coupés à leur hauteur ; un
//! plancher qui passe sur un mur l'interrompt.
//!
//! **Vu** (REQ-05) : méthode des élévations (`crate::elevation`) avec le plan de coupe comme
//! plan de vue : faces et arêtes des murs, planchers et marches au-delà du plan, jusqu'à la
//! profondeur réglée ; les parties coupées cachent ce qui est derrière elles.
//!
//! **Coupe brisée** (REQ-02) : les segments de la ligne parallèles au premier sont des plans de
//! coupe, chacun pour la largeur qu'il couvre ; les autres segments sont des décrochements, qui
//! ne coupent rien. Tous les plans sont projetés dans la direction du premier.

use plancraft_model::{Level, Project, ProjectId, Section, Wall, WallSide};

use crate::elevation::{
    self, altitude, dot, edge, Clip, Edge, Face, Frame, Line, LineKind, Text, LEVEL_OVERHANG,
    TEXT_MM,
};
use crate::{level_walls_typed, Point};

/// Distance sous laquelle deux points de la ligne de coupe sont confondus, en mm (REQ-09).
pub const MIN_SEGMENT: f64 = 1.0;
/// Partie coupée la plus étroite gardée, en mm.
const MIN_PART: f64 = 0.5;

/// Partie coupée d'un objet : une couche traversée par le plan de coupe (REQ-03, REQ-04).
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct CutPart {
    /// Contour `[u, z]` en mm.
    pub polygon: Vec<Point>,
    /// Matériau de la couche (liste des matériaux) ; absent : objet sans composition (mur
    /// simple, plancher sans type, escalier).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Objet coupé (mur, plancher, escalier).
    pub object_id: ProjectId,
    /// Épaisseur coupée : plus petite dimension de la partie, en mm. Sous une épaisseur papier
    /// minimale, la partie se remplit sans hachure.
    pub thickness: f64,
}

/// Dessin d'une coupe.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, schemars::JsonSchema)]
pub struct SectionDrawing {
    /// Parties coupées, à remplir de la hachure de leur matériau.
    pub cuts: Vec<CutPart>,
    /// Traits : contours coupés (`cut`, trait fort), arêtes vues au-delà (`visible`, trait
    /// fin), traits de niveau (`level`).
    pub lines: Vec<Line>,
    /// Altitudes des niveaux.
    pub texts: Vec<Text>,
    /// Emprise des traits et des parties `[umin, zmin, umax, zmax]` en mm.
    pub bbox: [f64; 4],
}

/// Coupe impossible à dessiner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionError {
    /// Moins de deux points distincts dans la ligne de coupe.
    InvalidLine,
}

/// Marche d'escalier, solide vertical : contour en plan et altitudes `[bas, haut]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub polygon: Vec<Point>,
    pub bottom: f64,
    pub top: f64,
}

/// Escalier calculé (les marches viennent du calcul des escaliers, hors de ce module).
#[derive(Debug, Clone, PartialEq)]
pub struct StairSolid {
    pub id: ProjectId,
    pub steps: Vec<Step>,
}

/// Ligne de coupe sans points confondus ; `None` s'il reste moins de deux points distincts ou
/// si une coordonnée n'est pas finie (REQ-09).
pub fn clean_line(line: &[Point]) -> Option<Vec<Point>> {
    let mut out: Vec<Point> = Vec::new();
    for &p in line {
        if !p[0].is_finite() || !p[1].is_finite() {
            return None;
        }
        if out.last().is_none_or(|q| dist(*q, p) >= MIN_SEGMENT) {
            out.push(p);
        }
    }
    (out.len() >= 2).then_some(out)
}

/// Direction du regard d'une ligne de coupe : normale du premier segment, du côté `look`.
pub fn look_direction(line: &[Point], look: WallSide) -> Option<Point> {
    let line = clean_line(line)?;
    let d = sub(line[1], line[0]);
    let l = d[0].hypot(d[1]);
    let left = [-d[1] / l, d[0] / l];
    Some(match look {
        WallSide::Left => left,
        WallSide::Right => [-left[0], -left[1]],
    })
}

/// Plans de coupe d'une ligne : segments parallèles au premier (REQ-02).
pub fn cut_segments(line: &[Point]) -> Vec<[Point; 2]> {
    let Some(line) = clean_line(line) else {
        return Vec::new();
    };
    let d0 = sub(line[1], line[0]);
    let l0 = d0[0].hypot(d0[1]);
    line.windows(2)
        .filter(|w| {
            let d = sub(w[1], w[0]);
            (d0[0] * d[1] - d0[1] * d[0]).abs() / (l0 * d[0].hypot(d[1])) < 1e-6
        })
        .map(|w| [w[0], w[1]])
        .collect()
}

/// Dessin d'une coupe du projet (`stairs` : escaliers calculés, `lang` : format des
/// altitudes).
pub fn drawing(
    p: &Project,
    s: &Section,
    stairs: &[StairSolid],
    lang: &str,
) -> Result<SectionDrawing, SectionError> {
    let line = clean_line(&s.line).ok_or(SectionError::InvalidLine)?;
    let look = look_direction(&line, s.look).ok_or(SectionError::InvalidLine)?;
    let base = Frame::of(look);
    let mut cuts = Vec::new();
    let mut lines = Vec::new();
    for [a, b] in cut_segments(&line) {
        let mut frame = base;
        frame.front = dot(a, frame.d);
        let (ua, ub) = (dot(a, frame.r), dot(b, frame.r));
        let Cut {
            parts,
            occluders,
            lines: outline,
        } = cut_parts(p, a, b, &frame, stairs);
        // Vu au-delà : murs, planchers, marches ; les parties coupées cachent ce qui est
        // derrière elles.
        let mut faces = Vec::new();
        let mut edges = Vec::new();
        for level in &p.levels {
            elevation::walls(p, level, &frame, &mut faces, &mut edges);
            elevation::roofs(p, level, &frame, &mut faces, &mut edges);
            slabs(p, level, &frame, &mut faces, &mut edges);
        }
        for st in stairs {
            for step in &st.steps {
                let ring = ccw(step.polygon.clone());
                prism(
                    &ring,
                    step.bottom,
                    step.top,
                    &frame,
                    Some(st.id),
                    &mut faces,
                    &mut edges,
                );
            }
        }
        for o in &occluders {
            faces.push(Face {
                pts: o.iter().map(|q| [q[0], q[1], 0.0]).collect(),
            });
        }
        let clip = Clip {
            u: Some([ua.min(ub), ua.max(ub)]),
            z: None,
            depth: s.depth,
        };
        lines.extend(elevation::finish(&clip, faces, edges).lines);
        // Coupe brisée : un objet coupé par deux plans voisins reste d'un seul tenant, sans
        // trait au droit du décrochement.
        let joints: Vec<f64> = [a, b]
            .into_iter()
            .filter(|q| *q != line[0] && *q != line[line.len() - 1])
            .map(|q| dot(q, frame.r))
            .collect();
        lines.extend(outline.into_iter().filter(|l| {
            !((l.a[0] - l.b[0]).abs() < 1e-6 && joints.iter().any(|u| (l.a[0] - u).abs() < 1e-6))
        }));
        cuts.extend(parts);
    }
    let mut d = SectionDrawing {
        cuts,
        lines: elevation::merge(lines),
        texts: Vec::new(),
        bbox: [0.0; 4],
    };
    // Repère : u depuis le point de la ligne le plus à gauche.
    let u0 = line
        .iter()
        .map(|q| dot(*q, base.r))
        .fold(f64::INFINITY, f64::min);
    for l in &mut d.lines {
        l.a[0] -= u0;
        l.b[0] -= u0;
    }
    for c in &mut d.cuts {
        for q in &mut c.polygon {
            q[0] -= u0;
        }
    }
    let width: Vec<f64> = line.iter().map(|q| dot(*q, base.r) - u0).collect();
    let mut b = extent(&d);
    b[0] = b[0].min(0.0);
    b[2] = b[2].max(width.iter().copied().fold(0.0, f64::max));
    // Traits de niveau et altitudes, de part et d'autre du dessin (REQ-06).
    for l in &p.levels {
        let a = [b[0] - LEVEL_OVERHANG, l.elevation];
        d.lines.push(Line {
            a,
            b: [b[2] + LEVEL_OVERHANG, l.elevation],
            kind: LineKind::Level,
            object_id: None,
        });
        d.texts.push(Text {
            at: a,
            text: altitude(l.elevation, lang),
            height_mm: TEXT_MM,
        });
    }
    d.bbox = extent(&d);
    Ok(d)
}

/// Coupé d'un plan : parties, rectangles convexes qui cachent ce qui est derrière, contours.
#[derive(Default)]
struct Cut {
    parts: Vec<CutPart>,
    occluders: Vec<Vec<Point>>,
    lines: Vec<Line>,
}

impl Cut {
    fn part(&mut self, r: [f64; 4], material_id: Option<String>, object_id: ProjectId) {
        let polygon = rect(r);
        self.occluders.push(polygon.clone());
        self.parts.push(CutPart {
            polygon,
            material_id,
            object_id,
            thickness: (r[2] - r[0]).min(r[3] - r[1]),
        });
    }

    /// Partie coupée convexe quelconque `[u, z]` (pan de toiture, pignon).
    fn polygon_part(&mut self, polygon: Vec<Point>, thickness: f64, object_id: ProjectId) {
        self.material_part(polygon, None, thickness, object_id);
    }

    /// Partie coupée quelconque d'un matériau donné (mur à faux aplomb, S03.7).
    fn material_part(
        &mut self,
        polygon: Vec<Point>,
        material_id: Option<String>,
        thickness: f64,
        object_id: ProjectId,
    ) {
        self.occluders.push(polygon.clone());
        self.parts.push(CutPart {
            polygon,
            material_id,
            object_id,
            thickness,
        });
    }
}

/// Parties coupées le long du segment `a → b` et leurs contours en trait fort.
fn cut_parts(p: &Project, a: Point, b: Point, frame: &Frame, stairs: &[StairSolid]) -> Cut {
    let u_of = |t: f64| dot(lerp2(a, b, t), frame.r);
    let span = |iv: [f64; 2]| {
        let (u0, u1) = (u_of(iv[0]), u_of(iv[1]));
        [u0.min(u1), u0.max(u1)]
    };
    let mut cut = Cut::default();
    // Planchers d'abord : ils interrompent les murs qu'ils recouvrent.
    let mut slab_rects: Vec<[f64; 4]> = Vec::new();
    for level in &p.levels {
        let holes: Vec<[f64; 2]> = level
            .slab_openings
            .iter()
            .flat_map(|o| inside_intervals(a, b, std::slice::from_ref(&o.polygon)))
            .collect();
        for slab in &level.slabs {
            if slab.polygon.is_empty() {
                continue;
            }
            let ivs = subtract(inside_intervals(a, b, &slab.polygon), &holes);
            let top = slab.top(level);
            let layers: Vec<(Option<String>, f64)> = match slab
                .floortype_id
                .and_then(|id| p.floor_types.iter().find(|t| t.id == id))
            {
                Some(t) => t
                    .layers
                    .iter()
                    .map(|l| (Some(l.material_id.clone()), l.thickness))
                    .collect(),
                None => vec![(None, slab.thickness(level, &p.floor_types))],
            };
            let total: f64 = layers.iter().map(|l| l.1).sum();
            for iv in ivs {
                let [u0, u1] = span(iv);
                if u1 - u0 < MIN_PART {
                    continue;
                }
                let mut z = top;
                for (m, th) in &layers {
                    cut.part([u0, z - th, u1, z], m.clone(), slab.id);
                    z -= th;
                }
                rect_lines([u0, top - total, u1, top], slab.id, &mut cut.lines);
                slab_rects.push([u0, top - total, u1, top]);
            }
        }
    }
    for level in &p.levels {
        walls(p, level, a, b, &span, &slab_rects, &mut cut);
    }
    for st in stairs {
        stair(st, a, b, &span, &mut cut);
    }
    for level in &p.levels {
        roofs(p, level, a, b, frame, &mut cut);
    }
    cut
}

/// Toitures coupées d'un niveau (S15.4/REQ-09) : chaque pan traversé donne une bande inclinée
/// de l'épaisseur du complexe ; chaque mur pignon traversé, sa partie au-dessus du mur.
fn roofs(p: &Project, level: &Level, a: Point, b: Point, frame: &Frame, out: &mut Cut) {
    for g in crate::roof::level_roofs(p, level) {
        let vt = g.vertical_thickness;
        let thickness = vt * g.pitch_deg.to_radians().cos();
        for (i, pan) in g.pans.iter().enumerate() {
            for iv in inside_intervals(a, b, std::slice::from_ref(&pan.outline)) {
                let (mut q0, mut q1) = (lerp2(a, b, iv[0]), lerp2(a, b, iv[1]));
                let (mut u0, mut u1) = (dot(q0, frame.r), dot(q1, frame.r));
                if u1 < u0 {
                    std::mem::swap(&mut q0, &mut q1);
                    std::mem::swap(&mut u0, &mut u1);
                }
                if u1 - u0 < MIN_PART {
                    continue;
                }
                let (t0, t1) = (pan.top(q0), pan.top(q1));
                let poly = vec![[u0, t0 - vt], [u1, t1 - vt], [u1, t1], [u0, t0]];
                // Pas de trait au joint de deux pans (faîtage, arêtier).
                let joint = |q: Point| {
                    g.pans
                        .iter()
                        .enumerate()
                        .any(|(j, o)| j != i && crate::roof::contains(&o.outline, q))
                };
                let (j0, j1) = (joint(q0), joint(q1));
                for (k, (pa, pb)) in [(0, 1), (1, 2), (2, 3), (3, 0)].into_iter().enumerate() {
                    if (k == 1 && j1) || (k == 3 && j0) {
                        continue;
                    }
                    out.lines.push(Line {
                        a: poly[pa],
                        b: poly[pb],
                        kind: LineKind::Cut,
                        object_id: Some(g.roof_id),
                    });
                }
                out.polygon_part(poly, thickness, g.roof_id);
            }
        }
        for gb in &g.gables {
            let f = &gb.frame;
            let Some(w) = level.walls.iter().find(|w| w.id == gb.wall_id) else {
                continue;
            };
            let body = f.rect(0.0, w.length(), f.lo, f.hi);
            for iv in inside_intervals(a, b, std::slice::from_ref(&body)) {
                let (mut q0, mut q1) = (lerp2(a, b, iv[0]), lerp2(a, b, iv[1]));
                let (mut u0, mut u1) = (dot(q0, frame.r), dot(q1, frame.r));
                if u1 < u0 {
                    std::mem::swap(&mut q0, &mut q1);
                    std::mem::swap(&mut u0, &mut u1);
                }
                if u1 - u0 < MIN_PART {
                    continue;
                }
                let t_of = |q: Point| dot(sub(q, f.origin), f.d);
                let (z0, z1) = (gb.top_at(t_of(q0)), gb.top_at(t_of(q1)));
                if z0.max(z1) <= gb.base + MIN_PART {
                    continue;
                }
                let poly = vec![[u0, gb.base], [u1, gb.base], [u1, z1], [u0, z0]];
                let n = poly.len();
                for k in 0..n {
                    out.lines.push(Line {
                        a: poly[k],
                        b: poly[(k + 1) % n],
                        kind: LineKind::Cut,
                        object_id: Some(gb.wall_id),
                    });
                }
                out.polygon_part(poly, u1 - u0, gb.wall_id);
            }
        }
    }
}

/// Murs coupés d'un niveau : couches, ouvertures percées, vitrage des fenêtres.
fn walls(
    p: &Project,
    level: &Level,
    a: Point,
    b: Point,
    span: &dyn Fn([f64; 2]) -> [f64; 2],
    slab_rects: &[[f64; 4]],
    out: &mut Cut,
) {
    if level.walls.is_empty() {
        return;
    }
    // Contours raccordés sans les percements du plan : les ouvertures sont percées à leur
    // hauteur.
    let solid: Vec<Wall> = level
        .walls
        .iter()
        .map(|w| Wall {
            openings: Vec::new(),
            ..w.clone()
        })
        .collect();
    let lw = level_walls_typed(&solid, &p.wall_types);
    let z0 = level.elevation;
    for (i, w) in level.walls.iter().enumerate() {
        let len = w.length().max(f64::MIN_POSITIVE);
        let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
        let s_of = |iv: [f64; 2]| dot(sub(lerp2(a, b, (iv[0] + iv[1]) / 2.0), w.start), dir);
        let heights = |iv: [f64; 2], u: [f64; 2]| {
            let s = s_of(iv);
            let mut cuts: Vec<[f64; 2]> = w
                .openings
                .iter()
                .filter(|o| o.offset <= s && s <= o.offset + o.width)
                .map(|o| [z0 + o.sill, z0 + o.sill + o.height])
                .collect();
            cuts.extend(
                slab_rects
                    .iter()
                    .filter(|r| r[0] <= u[0] + MIN_PART && r[2] >= u[1] - MIN_PART)
                    .map(|r| [r[1], r[3]]),
            );
            subtract(vec![[z0, z0 + w.height]], &cuts)
        };
        for poly in &lw.pieces[i] {
            for iv in inside_intervals(a, b, std::slice::from_ref(poly)) {
                let u = span(iv);
                if u[1] - u[0] < MIN_PART {
                    continue;
                }
                for [za, zb] in heights(iv, u) {
                    match battered(w, &p.wall_types, a, b, span, iv, [za, zb], z0) {
                        Some(q) => poly_lines(&q, w.id, &mut out.lines),
                        None => rect_lines([u[0], za, u[1], zb], w.id, &mut out.lines),
                    }
                }
                // Fenêtre coupée : vitrage au milieu du mur, en trait fin.
                let s = s_of(iv);
                for o in w
                    .openings
                    .iter()
                    .filter(|o| o.kind.is_window() && o.offset <= s && s <= o.offset + o.width)
                {
                    let um = (u[0] + u[1]) / 2.0;
                    out.lines.push(Line {
                        a: [um, z0 + o.sill],
                        b: [um, z0 + o.sill + o.height],
                        kind: LineKind::Visible,
                        object_id: Some(o.id),
                    });
                }
            }
        }
        for layer in &lw.layers[i] {
            for poly in &layer.polygons {
                for iv in inside_intervals(a, b, std::slice::from_ref(poly)) {
                    let u = span(iv);
                    if u[1] - u[0] < MIN_PART {
                        continue;
                    }
                    for [za, zb] in heights(iv, u) {
                        match battered(w, &p.wall_types, a, b, span, iv, [za, zb], z0) {
                            Some(q) => out.material_part(
                                q,
                                layer.material_id.clone(),
                                (u[1] - u[0]).min(zb - za),
                                w.id,
                            ),
                            None => out.part([u[0], za, u[1], zb], layer.material_id.clone(), w.id),
                        }
                    }
                }
            }
        }
    }
}

/// Escalier coupé : profil en marches d'un seul tenant par suite de marches contiguës.
fn stair(st: &StairSolid, a: Point, b: Point, span: &dyn Fn([f64; 2]) -> [f64; 2], out: &mut Cut) {
    // (u0, u1, bas, haut) de chaque marche traversée.
    let mut cut: Vec<[f64; 4]> = Vec::new();
    for step in &st.steps {
        for iv in inside_intervals(a, b, std::slice::from_ref(&step.polygon)) {
            let [u0, u1] = span(iv);
            if u1 - u0 >= MIN_PART {
                cut.push([u0, u1, step.bottom, step.top]);
            }
        }
    }
    cut.sort_by(|x, y| x[0].total_cmp(&y[0]));
    let mut groups: Vec<Vec<[f64; 4]>> = Vec::new();
    for c in cut {
        match groups.last_mut() {
            Some(g) if (c[0] - g[g.len() - 1][1]).abs() < 1.0 => g.push(c),
            _ => groups.push(vec![c]),
        }
    }
    for g in groups {
        // Dessus de gauche à droite, puis dessous de droite à gauche.
        let mut ring: Vec<Point> = Vec::new();
        for c in &g {
            ring.push([c[0], c[3]]);
            ring.push([c[1], c[3]]);
        }
        for c in g.iter().rev() {
            ring.push([c[1], c[2]]);
            ring.push([c[0], c[2]]);
        }
        ring.dedup_by(|x, y| dist(*x, *y) < 1e-6);
        let n = ring.len();
        for k in 0..n {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            if dist(p, q) >= MIN_PART {
                out.lines.push(Line {
                    a: p,
                    b: q,
                    kind: LineKind::Cut,
                    object_id: Some(st.id),
                });
            }
        }
        let thickness = g
            .iter()
            .map(|c| (c[1] - c[0]).min(c[3] - c[2]))
            .fold(f64::INFINITY, f64::min);
        // Une partie pour le remplissage (contour en marches), un rectangle par marche pour
        // le masquage (faces convexes).
        out.occluders
            .extend(g.iter().map(|c| rect([c[0], c[2], c[1], c[3]])));
        out.parts.push(CutPart {
            polygon: ring,
            material_id: None,
            object_id: st.id,
            thickness,
        });
    }
}

/// Faces et arêtes vues des planchers d'un niveau (contours extérieurs, trous et trémies).
fn slabs(p: &Project, level: &Level, frame: &Frame, faces: &mut Vec<Face>, edges: &mut Vec<Edge>) {
    for slab in &level.slabs {
        let top = slab.top(level);
        let bottom = top - slab.thickness(level, &p.floor_types);
        let rings = &slab.polygon;
        for (k, ring) in rings.iter().enumerate() {
            if ring.len() < 3 {
                continue;
            }
            // Trou : anneau contenu dans un autre ; matière à gauche de chaque côté.
            let hole = rings
                .iter()
                .enumerate()
                .any(|(j, other)| j != k && elevation::contains(other, ring[0]));
            let mut r = ccw(ring.clone());
            if hole {
                r.reverse();
            }
            prism(&r, bottom, top, frame, Some(slab.id), faces, edges);
        }
        for o in &level.slab_openings {
            if o.polygon.len() < 3 || !rings.iter().any(|r| elevation::contains(r, o.polygon[0])) {
                continue;
            }
            let mut r = ccw(o.polygon.clone());
            r.reverse();
            prism(&r, bottom, top, frame, Some(o.id), faces, edges);
        }
    }
}

/// Prisme vertical d'un contour (matière à gauche de chaque côté) : arêtes, faces tournées vers
/// l'observateur.
fn prism(
    ring: &[Point],
    z0: f64,
    z1: f64,
    frame: &Frame,
    id: Option<ProjectId>,
    faces: &mut Vec<Face>,
    edges: &mut Vec<Edge>,
) {
    let n = ring.len();
    for k in 0..n {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        edges.push(edge(frame, a, z0, a, z1, LineKind::Visible, id));
        edges.push(edge(frame, a, z0, b, z0, LineKind::Visible, id));
        edges.push(edge(frame, a, z1, b, z1, LineKind::Visible, id));
        let e = sub(b, a);
        let el = e[0].hypot(e[1]);
        if el < 1e-9 {
            continue;
        }
        let out = [e[1] / el, -e[0] / el];
        if dot(out, frame.d) >= -1e-9 {
            continue;
        }
        faces.push(Face {
            pts: vec![
                frame.p3(a, z0),
                frame.p3(b, z0),
                frame.p3(b, z1),
                frame.p3(a, z1),
            ],
        });
    }
}

/// Intervalles de `t ∈ [0, 1]` où le segment `a → b` est dans les anneaux (pair-impair).
pub fn inside_intervals(a: Point, b: Point, rings: &[Vec<Point>]) -> Vec<[f64; 2]> {
    let d = sub(b, a);
    let mut ts = vec![0.0, 1.0];
    for ring in rings {
        let n = ring.len();
        for k in 0..n {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            let e = sub(q, p);
            let den = cross(d, e);
            if den.abs() < 1e-12 {
                continue;
            }
            let w = sub(p, a);
            let t = cross(w, e) / den;
            let s = cross(w, d) / den;
            if (-1e-12..=1.0 + 1e-12).contains(&s) && t > 0.0 && t < 1.0 {
                ts.push(t);
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    let mut out: Vec<[f64; 2]> = Vec::new();
    for w in ts.windows(2) {
        let m = lerp2(a, b, (w[0] + w[1]) / 2.0);
        let inside = rings
            .iter()
            .filter(|r| r.len() >= 3 && elevation::contains(r, m))
            .count()
            % 2
            == 1;
        if !inside {
            continue;
        }
        match out.last_mut() {
            Some(last) if (last[1] - w[0]).abs() < 1e-12 => last[1] = w[1],
            _ => out.push([w[0], w[1]]),
        }
    }
    out
}

/// Intervalles `ivs` moins les intervalles `cuts`.
fn subtract(ivs: Vec<[f64; 2]>, cuts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut cur = ivs;
    for c in cuts {
        let mut next = Vec::new();
        for iv in cur {
            if c[1] <= iv[0] || c[0] >= iv[1] {
                next.push(iv);
                continue;
            }
            if c[0] > iv[0] {
                next.push([iv[0], c[0]]);
            }
            if c[1] < iv[1] {
                next.push([c[1], iv[1]]);
            }
        }
        cur = next;
    }
    cur.retain(|iv| iv[1] - iv[0] > 1e-9);
    cur
}

/// Rectangle `[u0, z0, u1, z1]`, sens trigonométrique.
fn rect(r: [f64; 4]) -> Vec<Point> {
    vec![[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]
}

/// Contour coupé d'un morceau de mur à faux aplomb (S03.7/REQ-04) : les coins du rectangle
/// `iv × z` glissent le long de la coupe du déplacement de la matière à leur hauteur ; `None`
/// pour un mur d'aplomb ou une coupe presque parallèle au mur.
#[allow(clippy::too_many_arguments)]
fn battered(
    w: &Wall,
    types: &[plancraft_model::WallType],
    a: Point,
    b: Point,
    span: &dyn Fn([f64; 2]) -> [f64; 2],
    iv: [f64; 2],
    z: [f64; 2],
    z0: f64,
) -> Option<Vec<Point>> {
    if !crate::batter::has_batter(w) {
        return None;
    }
    let ab = sub(b, a);
    let len = ab[0].hypot(ab[1]);
    let n = crate::batter::normal(w);
    let c = dot([ab[0] / len, ab[1] / len], n);
    if len < 1e-9 || c.abs() < 0.2 {
        return None;
    }
    let corner = |t: f64, zz: f64| {
        let d = crate::batter::shift(w, types, lerp2(a, b, t), zz - z0);
        let t2 = t + d / (c * len);
        [span([t2, t2])[0], zz]
    };
    let mut q = vec![
        corner(iv[0], z[0]),
        corner(iv[1], z[0]),
        corner(iv[1], z[1]),
        corner(iv[0], z[1]),
    ];
    if crate::signed_area(&q) < 0.0 {
        q.reverse();
    }
    Some(q)
}

fn poly_lines(q: &[Point], id: ProjectId, lines: &mut Vec<Line>) {
    for k in 0..q.len() {
        lines.push(Line {
            a: q[k],
            b: q[(k + 1) % q.len()],
            kind: LineKind::Cut,
            object_id: Some(id),
        });
    }
}

fn rect_lines(r: [f64; 4], id: ProjectId, lines: &mut Vec<Line>) {
    let q = rect(r);
    for k in 0..4 {
        lines.push(Line {
            a: q[k],
            b: q[(k + 1) % 4],
            kind: LineKind::Cut,
            object_id: Some(id),
        });
    }
}

fn extent(d: &SectionDrawing) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let pts = d
        .lines
        .iter()
        .flat_map(|l| [l.a, l.b])
        .chain(d.cuts.iter().flat_map(|c| c.polygon.iter().copied()));
    for q in pts {
        b[0] = b[0].min(q[0]);
        b[1] = b[1].min(q[1]);
        b[2] = b[2].max(q[0]);
        b[3] = b[3].max(q[1]);
    }
    if b[0].is_finite() {
        b
    } else {
        [0.0; 4]
    }
}

fn ccw(mut ring: Vec<Point>) -> Vec<Point> {
    if elevation::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn lerp2(a: Point, b: Point, t: f64) -> Point {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}
