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
                surface: None,
                pts: o.iter().map(|q| [q[0], q[1], 0.0]).collect(),
            });
        }
        let clip = Clip {
            fills: false,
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
    for level in &p.levels {
        drop_ceilings(p, level, a, b, &span, &mut cut);
    }
    cut
}

/// Faux plafonds et coffrages coupés (S04.6/REQ-05) : bandes de leur épaisseur ou de leur
/// section, en plaque de plâtre (ou matériau du faux plafond).
fn drop_ceilings(
    p: &Project,
    level: &Level,
    a: Point,
    b: Point,
    span: &dyn Fn([f64; 2]) -> [f64; 2],
    out: &mut Cut,
) {
    use crate::dropceiling::{boxing_bands, boxing_z, polygon_of};
    for d in &level.drop_ceilings {
        let z0 = level.elevation + d.height;
        let material = d
            .type_id
            .clone()
            .unwrap_or_else(|| "plasterboard".to_owned());
        for iv in inside_intervals(a, b, polygon_of(level, d)) {
            let u = span(iv);
            if u[1] - u[0] < MIN_PART {
                continue;
            }
            let z1 = z0 + d.thickness;
            let r = [u[0], z0, u[1], z1];
            rect_lines(r, d.id, &mut out.lines);
            out.part(r, Some(material.clone()), d.id);
            // Isolant posé dessus (#696).
            if d.insulation > 0.0 {
                let r = [u[0], z1, u[1], z1 + d.insulation];
                rect_lines(r, d.id, &mut out.lines);
                out.part(r, Some("mineral_wool".to_owned()), d.id);
            }
        }
    }
    for bx in &level.boxings {
        let [z0, z1] = boxing_z(p, level, bx);
        for band in boxing_bands(bx) {
            for iv in inside_intervals(a, b, std::slice::from_ref(&band)) {
                let u = span(iv);
                if u[1] - u[0] < MIN_PART {
                    continue;
                }
                let r = [u[0], level.elevation + z0, u[1], level.elevation + z1];
                rect_lines(r, bx.id, &mut out.lines);
                out.part(r, Some("plasterboard".to_owned()), bx.id);
            }
        }
    }
}

/// Toitures coupées d'un niveau (S15.4/REQ-09) : chaque pan traversé donne une bande inclinée
/// de l'épaisseur du complexe ; chaque mur pignon traversé, sa partie au-dessus du mur.
fn roofs(p: &Project, level: &Level, a: Point, b: Point, frame: &Frame, out: &mut Cut) {
    for g in crate::roof::level_roofs(p, level) {
        for f in g.facets.iter().chain(&g.tucked) {
            let vt = f.vt;
            let thickness = vt * g.outline[f.edge].slope_deg.to_radians().cos();
            let plan = f.plan();
            let pl = crate::roof_skeleton::plane_of(&f.pts);
            let top = |q: Point| pl[0] * q[0] + pl[1] * q[1] + pl[2];
            for iv in inside_intervals(a, b, std::slice::from_ref(&plan)) {
                let (mut q0, mut q1) = (lerp2(a, b, iv[0]), lerp2(a, b, iv[1]));
                let (mut u0, mut u1) = (dot(q0, frame.r), dot(q1, frame.r));
                if u1 < u0 {
                    std::mem::swap(&mut q0, &mut q1);
                    std::mem::swap(&mut u0, &mut u1);
                }
                if u1 - u0 < MIN_PART {
                    continue;
                }
                let (t0, t1) = (top(q0), top(q1));
                let poly = vec![[u0, t0 - vt], [u1, t1 - vt], [u1, t1], [u0, t0]];
                // Pas de trait au joint de deux morceaux (faîtage, arêtier, joint interne).
                let dir = [(q1[0] - q0[0]) / (u1 - u0), (q1[1] - q0[1]) / (u1 - u0)];
                let beyond = |q: Point, s: f64| [q[0] + dir[0] * s, q[1] + dir[1] * s];
                let (j0, j1) = (
                    g.continues(beyond(q0, -1.0), t0),
                    g.continues(beyond(q1, 1.0), t1),
                );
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
        // Lucarnes coupées : traces des façades, jouées et toits dans le plan de coupe.
        let ab = sub(b, a);
        let len = dot(ab, ab).sqrt();
        for d in &g.dormers {
            for (_, face) in &d.surfaces() {
                if len < 1e-9 {
                    continue;
                }
                let side = |q: &[f64; 3]| (ab[0] * (q[1] - a[1]) - ab[1] * (q[0] - a[0])) / len;
                let n = face.len();
                let mut hits: Vec<[f64; 3]> = Vec::new();
                for k in 0..n {
                    let (p0, p1) = (face[k], face[(k + 1) % n]);
                    let (s0, s1) = (side(&p0), side(&p1));
                    if (s0 > 0.0) != (s1 > 0.0) && (s0 - s1).abs() > 1e-12 {
                        let r = s0 / (s0 - s1);
                        hits.push([
                            p0[0] + (p1[0] - p0[0]) * r,
                            p0[1] + (p1[1] - p0[1]) * r,
                            p0[2] + (p1[2] - p0[2]) * r,
                        ]);
                    }
                }
                if hits.len() != 2 {
                    continue;
                }
                let along = |q: [f64; 3]| dot(sub([q[0], q[1]], a), ab) / (len * len);
                if hits.iter().any(|q| !(0.0..=1.0).contains(&along(*q))) {
                    continue;
                }
                let uz = |q: [f64; 3]| [dot([q[0], q[1]], frame.r), q[2]];
                out.lines.push(Line {
                    a: uz(hits[0]),
                    b: uz(hits[1]),
                    kind: LineKind::Cut,
                    object_id: Some(d.id),
                });
            }
        }
        // Leurs parois épaisses : coupées en plein, sans trait entre les morceaux d'une même paroi.
        for d in g.dormers.iter().filter(|d| !d.solids.is_empty()) {
            let (u0, k) = (dot(a, frame.r), dot(ab, frame.r) / len.max(1e-9));
            let mut panels: Vec<(crate::roof::DormerPanel, Vec<Vec<Point>>)> = Vec::new();
            for s in &d.solids {
                let Some(ring) = s.slice(a, b) else {
                    continue;
                };
                let ring: Vec<Point> = ring.iter().map(|q| [u0 + k * q[0], q[1]]).collect();
                out.polygon_part(ring.clone(), s.thickness, d.id);
                match panels.iter_mut().find(|(p, _)| *p == s.panel) {
                    Some((_, rings)) => rings.push(ring),
                    None => panels.push((s.panel, vec![ring])),
                }
            }
            for ring in panels.iter().flat_map(|(_, x)| union_rings(x)) {
                ring_lines(&ring, d.id, &mut out.lines);
            }
        }
        for w in &g.windows {
            roof_window(w, a, b, frame, out);
        }
        let gables = gables(&g, a, b, frame);
        // Murs prolongés jusqu'à leur lucarne (S15.6), autour de leurs baies.
        let mut raised: Vec<(ProjectId, f64, Vec<Point>)> = Vec::new();
        for piece in g.rises.iter().flat_map(|r| &r.pieces) {
            let f = &piece.frame;
            let ts = || piece.outline.iter().map(|q| q[0]);
            let (t0, t1) = (
                ts().fold(f64::INFINITY, f64::min),
                ts().fold(f64::NEG_INFINITY, f64::max),
            );
            let body = f.rect(t0, t1, f.lo, f.hi);
            for iv in inside_intervals(a, b, std::slice::from_ref(&body)) {
                let [q0, q1] = iv.map(|t| lerp2(a, b, t));
                let [u0, u1] = [q0, q1].map(|q| dot(q, frame.r));
                if (u1 - u0).abs() < MIN_PART {
                    continue;
                }
                let z = |q: Point| {
                    let q = sub(q, f.origin);
                    piece.heights_on(dot(q, f.d).clamp(t0, t1), dot(q, f.n))
                };
                let (Some([a0, a1]), Some([b0, b1])) = (z(q0), z(q1)) else {
                    continue;
                };
                let mut poly = [[u0, a0], [u1, b0], [u1, b1], [u0, a1]];
                if u1 < u0 {
                    poly.reverse();
                }
                // Le pignon d'un mur d'angle garde sa place : le prolongement s'arrête contre lui.
                let mut rest = vec![poly.iter().map(|q| [q[0], q[1], 0.0]).collect::<Vec<_>>()];
                for (_, gable) in &gables {
                    rest = rest
                        .iter()
                        .flat_map(|x| crate::roof::subtract_convex(x, gable))
                        .collect();
                }
                for ring in rest {
                    let poly: Vec<Point> = ring.iter().map(|q| [q[0], q[1]]).collect();
                    if narrowest(&poly) < MIN_PART {
                        continue;
                    }
                    raised.push((piece.wall_id, piece.base, poly.clone()));
                    out.polygon_part(poly, (u1 - u0).abs(), piece.wall_id);
                }
            }
        }
        // Un seul contour pour le mur et son prolongement : ni trait entre les morceaux, ni trait
        // au haut du mur.
        for r in &g.rises {
            let polys: Vec<Vec<Point>> = raised
                .iter()
                .filter(|(id, base, _)| *id == r.wall_id && *base == r.base)
                .map(|x| x.2.clone())
                .collect();
            let mut lines = Vec::new();
            for ring in union_rings(&polys) {
                ring_lines(&ring, r.wall_id, &mut lines);
            }
            // Contre un pignon : un seul volume plein, posé sur les deux murs de l'angle.
            let against = |ring: &[Point]| gables.iter().any(|(_, x)| touching(ring, x));
            if polys.iter().any(|x| against(x)) {
                let all: Vec<Vec<Point>> = gables.iter().map(|x| x.1.clone()).collect();
                out.lines.extend(outside(lines, &all));
                continue;
            }
            let on_base = |l: &Line| {
                l.object_id == Some(r.wall_id)
                    && l.kind == LineKind::Cut
                    && [l.a, l.b].iter().all(|q| (q[1] - r.base).abs() < 0.1)
            };
            let within = |l: &Line, m: &Line| {
                let (x0, x1) = (m.a[0].min(m.b[0]), m.a[0].max(m.b[0]));
                [l.a, l.b]
                    .iter()
                    .all(|q| q[0] >= x0 - 0.1 && q[0] <= x1 + 0.1)
            };
            let joints: Vec<Line> = lines.iter().filter(|l| on_base(l)).cloned().collect();
            let before = out.lines.len();
            out.lines
                .retain(|l| !(on_base(l) && joints.iter().any(|m| within(l, m))));
            if out.lines.len() < before {
                lines.retain(|l| !on_base(l));
            }
            out.lines.extend(lines);
        }
        // Pignons : une bande par pente, un seul contour par mur.
        let polys: Vec<Vec<Point>> = raised.into_iter().map(|x| x.2).collect();
        let mut done: Vec<ProjectId> = Vec::new();
        for (id, _) in &gables {
            if done.contains(id) {
                continue;
            }
            done.push(*id);
            let own = gables.iter().filter(|x| x.0 == *id);
            let own: Vec<Vec<Point>> = own.map(|x| x.1.clone()).collect();
            let mut lines = Vec::new();
            for ring in union_rings(&own) {
                ring_lines(&ring, *id, &mut lines);
            }
            out.lines.extend(outside(lines, &polys));
        }
        for (id, poly) in gables {
            let us = || poly.iter().map(|q| q[0]);
            let width = us().fold(f64::NEG_INFINITY, f64::max) - us().fold(f64::INFINITY, f64::min);
            out.polygon_part(poly, width, id);
        }
    }
}

/// Pignons coupés d'une toiture, murs prolongés au-dessus d'un toit plus bas compris, en bandes
/// `[u, z]` convexes et trigonométriques : une par pente du haut, pour une coupe dans l'épaisseur
/// du mur.
fn gables(
    g: &crate::roof::RoofGeometry,
    a: Point,
    b: Point,
    frame: &Frame,
) -> Vec<(ProjectId, Vec<Point>)> {
    let mut out = Vec::new();
    for gb in g.gables.iter().chain(g.flanks.iter().map(|x| &x.piece)) {
        let f = &gb.frame;
        let (s0, s1) =
            (gb.outline.iter()).fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
        let body = gb.body();
        for iv in inside_intervals(a, b, std::slice::from_ref(&body)) {
            let (q0, q1) = (lerp2(a, b, iv[0]), lerp2(a, b, iv[1]));
            let t_of = |q: Point| dot(sub(q, f.origin), f.d);
            let (t0, t1) = (t_of(q0), t_of(q1));
            let mut cuts = vec![0.0, 1.0];
            if (t1 - t0).abs() > 1e-6 {
                let at = gb.outline.iter().map(|q| (q[0] - t0) / (t1 - t0));
                cuts.extend(at.filter(|k| *k > 0.0 && *k < 1.0));
            }
            cuts.sort_by(f64::total_cmp);
            for k in cuts.windows(2) {
                // Hauteurs juste à l'intérieur de la bande : le pignon peut y faire un ressaut.
                let end = |k: f64, near: f64| {
                    let q = lerp2(q0, q1, k);
                    let t = (t0 + (t1 - t0) * (k + near)).clamp(s0, s1);
                    let [low, z] = gb.heights_at(t).unwrap_or([gb.base; 2]);
                    let z = z + gb.across * dot(sub(q, f.origin), f.n);
                    (dot(q, frame.r), low, if z - low < 0.1 { low } else { z })
                };
                let (mut x, mut y) = (end(k[0], 1e-7), end(k[1], -1e-7));
                if y.0 < x.0 {
                    std::mem::swap(&mut x, &mut y);
                }
                if y.0 - x.0 < MIN_PART || (x.2 - x.1).max(y.2 - y.1) <= MIN_PART {
                    continue;
                }
                let mut poly = vec![[x.0, x.1], [y.0, y.1], [y.0, y.2], [x.0, x.2]];
                // Pointe d'un pignon : un triangle.
                poly.dedup_by(|p, q| (p[1] - q[1]).abs() < 1e-6 && (p[0] - q[0]).abs() < 1e-6);
                if x.2 - x.1 < 1e-6 && poly.len() > 3 {
                    poly.pop();
                }
                out.push((gb.wall_id, poly));
            }
        }
    }
    out
}

/// Écart sous lequel deux parties coupées se touchent, en mm.
const TOUCH: f64 = 0.05;

/// Part `[t0, t1]` du segment `a → b` dans un polygone convexe trigonométrique, bord compris.
fn span_in(a: Point, b: Point, poly: &[Point]) -> Option<[f64; 2]> {
    let d = sub(b, a);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let n = poly.len();
    for k in 0..n {
        let e = sub(poly[(k + 1) % n], poly[k]);
        let l = e[0].hypot(e[1]);
        if l < 1e-9 {
            continue;
        }
        let f0 = cross(e, sub(a, poly[k])) / l + TOUCH;
        let df = cross(e, d) / l;
        if df.abs() < 1e-9 {
            if f0 < 0.0 {
                return None;
            }
        } else if df > 0.0 {
            t0 = t0.max(-f0 / df);
        } else {
            t1 = t1.min(-f0 / df);
        }
    }
    // Un simple contact ne compte pas.
    ((t1 - t0) * d[0].hypot(d[1]) > 4.0 * TOUCH).then_some([t0, t1])
}

/// Deux polygones convexes ont un bord commun ou se recouvrent.
fn touching(a: &[Point], b: &[Point]) -> bool {
    let n = a.len();
    (0..n).any(|k| span_in(a[k], a[(k + 1) % n], b).is_some())
}

/// Traits hors des polygones convexes `polys`, bords communs compris.
fn outside(lines: Vec<Line>, polys: &[Vec<Point>]) -> Vec<Line> {
    let mut out = Vec::new();
    for l in lines {
        let mut kept = vec![[0.0, 1.0]];
        for poly in polys {
            if let Some([t0, t1]) = span_in(l.a, l.b, poly) {
                kept = crate::framing::cut(&kept, t0, t1);
            }
        }
        let len = sub(l.b, l.a);
        let len = len[0].hypot(len[1]);
        for [t0, t1] in kept.into_iter().filter(|k| (k[1] - k[0]) * len > MIN_PART) {
            out.push(Line {
                a: lerp2(l.a, l.b, t0),
                b: lerp2(l.a, l.b, t1),
                ..l
            });
        }
    }
    out
}

/// Fenêtre de toit coupée (S15.8) : cadre et ouvrant pleins, d'un trait fort ; vitrage en trait fin,
/// comme celui d'une fenêtre de mur.
fn roof_window(w: &crate::roof::WindowGeometry, a: Point, b: Point, frame: &Frame, out: &mut Cut) {
    use crate::roof::WindowPart;
    let mut solids: Vec<(WindowPart, Vec<Point>)> = Vec::new();
    // Chaque pièce est faite de boîtes convexes : six faces à la suite.
    for faces in w.faces.chunks(6) {
        let sides: Vec<&[[f64; 3]]> = faces.iter().map(|(_, f)| f.as_slice()).collect();
        let polygon = cut_convex(&sides, a, b, frame);
        if polygon.len() >= 3 {
            solids.push((faces[0].0, polygon));
        }
    }
    for part in [WindowPart::Frame, WindowPart::Sash] {
        let polys: Vec<Vec<Point>> = solids
            .iter()
            .filter(|(k, _)| *k == part)
            .map(|x| x.1.clone())
            .collect();
        for ring in union_rings(&polys) {
            ring_lines(&ring, w.id, &mut out.lines);
        }
        // Une pièce pliée au droit du toit garde la même épaisseur de dessin partout.
        let thickness = polys.iter().map(|q| narrowest(q)).fold(0.0, f64::max);
        for polygon in polys {
            out.polygon_part(polygon, thickness, w.id);
        }
    }
    for (_, polygon) in solids.iter().filter(|(k, _)| *k == WindowPart::Glass) {
        let n = polygon.len();
        out.lines.extend((0..n).map(|k| Line {
            a: polygon[k],
            b: polygon[(k + 1) % n],
            kind: LineKind::Visible,
            object_id: Some(w.id),
        }));
    }
}

/// Coupe d'un solide convexe, donné par ses faces, entre les bouts `a` et `b` du plan de coupe :
/// polygone `[u, z]` trigonométrique, vide si le plan passe à côté.
fn cut_convex(faces: &[&[[f64; 3]]], a: Point, b: Point, frame: &Frame) -> Vec<Point> {
    let ab = sub(b, a);
    let len = ab[0].hypot(ab[1]);
    if len < 1e-9 {
        return Vec::new();
    }
    let along = |q: Point| dot(sub(q, a), ab) / len;
    let side = |q: &[f64; 3]| (ab[0] * (q[1] - a[1]) - ab[1] * (q[0] - a[0])) / len;
    // Points `[distance depuis a, z]` des arêtes traversées.
    let mut hits: Vec<Point> = Vec::new();
    for f in faces {
        for k in 0..f.len() {
            let (p0, p1) = (&f[k], &f[(k + 1) % f.len()]);
            let (s0, s1) = (side(p0), side(p1));
            if (s0 > 0.0) != (s1 > 0.0) {
                let r = s0 / (s0 - s1);
                let at = |i: usize| p0[i] + (p1[i] - p0[i]) * r;
                hits.push([along([at(0), at(1)]), at(2)]);
            }
        }
    }
    let mut ring = crate::roof::convex_hull(&hits);
    // Ligne de coupe qui s'arrête dans la fenêtre.
    for (bound, sign) in [(0.0, 1.0), (len, -1.0)] {
        let inside = |q: &Point| (q[0] - bound) * sign;
        let n = ring.len();
        let mut kept = Vec::with_capacity(n + 1);
        for k in 0..n {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            let (d0, d1) = (inside(&p), inside(&q));
            if d0 >= 0.0 {
                kept.push(p);
            }
            if (d0 >= 0.0) != (d1 >= 0.0) {
                kept.push(lerp2(p, q, d0 / (d0 - d1)));
            }
        }
        ring = kept;
    }
    if narrowest(&ring) < MIN_PART {
        return Vec::new();
    }
    let u = |t: f64| dot(lerp2(a, b, t / len), frame.r);
    let mut out: Vec<Point> = ring.iter().map(|q| [u(q[0]), q[1]]).collect();
    if crate::signed_area(&out) < 0.0 {
        out.reverse();
    }
    out
}

/// Plus petite largeur d'un polygone convexe, mesurée d'un côté au sommet opposé ; nulle sans
/// surface.
fn narrowest(ring: &[Point]) -> f64 {
    let n = ring.len();
    if n < 3 {
        return 0.0;
    }
    (0..n)
        .filter_map(|k| {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            let e = sub(q, p);
            let l = e[0].hypot(e[1]);
            let far = |x: &Point| (cross(e, sub(*x, p)) / l).abs();
            (l > 1e-6).then(|| ring.iter().map(far).fold(0.0, f64::max))
        })
        .reduce(f64::min)
        .unwrap_or(0.0)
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
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            ..w.clone()
        })
        .collect();
    let lw = level_walls_typed(&solid, &p.wall_types);
    let z0 = level.elevation;
    for (i, w) in level.walls.iter().enumerate() {
        let len = w.length().max(f64::MIN_POSITIVE);
        let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
        let s_at = |t: f64| dot(sub(lerp2(a, b, t), w.start), dir);
        let s_of = |iv: [f64; 2]| s_at((iv[0] + iv[1]) / 2.0);
        let f = crate::WallFrame::of(w, &p.wall_types);
        // Niches (S03.6) : creux en plan, actifs sur leur hauteur.
        let niches: Vec<(Vec<Point>, [f64; 2])> = w
            .niches
            .iter()
            .map(|n| {
                let [o1, o2] = crate::niche_band(&f, n);
                let [s0, s1] = n.span();
                (
                    f.rect(s0, s1, o1, o2),
                    [z0 + n.sill, z0 + n.sill + n.height],
                )
            })
            .collect();
        // Morceaux d'un intervalle coupé : bornes des baies, linteaux et niches le long du mur
        // (coupe parallèle au mur), traversées des niches (coupe en travers).
        let split = |iv: [f64; 2]| -> Vec<[f64; 2]> {
            let mut ts = vec![iv[0], iv[1]];
            let (sa, sb) = (s_at(iv[0]), s_at(iv[1]));
            if (sb - sa).abs() > MIN_PART {
                let xs = w
                    .openings
                    .iter()
                    .flat_map(|o| {
                        let [x0, x1] = o.span();
                        let l = o.lintel_span().unwrap_or([x0, x1]);
                        [x0, x1, l[0], l[1]]
                    })
                    .chain(w.niches.iter().flat_map(|n| n.span()));
                for x in xs {
                    let t = iv[0] + (x - sa) / (sb - sa) * (iv[1] - iv[0]);
                    ts.push(t);
                }
            }
            for (ring, _) in &niches {
                for niv in inside_intervals(a, b, std::slice::from_ref(ring)) {
                    ts.extend(niv);
                }
            }
            ts.retain(|t| *t >= iv[0] && *t <= iv[1]);
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
            ts.windows(2)
                .map(|w| [w[0], w[1]])
                .filter(|w| w[1] - w[0] > 1e-9)
                .collect()
        };
        // Linteau au droit de `s` : `[bas, haut]` absolus et ouverture.
        let lintel_at = |s: f64| {
            w.openings.iter().find_map(|o| {
                let l = o.lintel?;
                let [x0, x1] = o.lintel_span()?;
                (x0 <= s && s <= x1).then(|| {
                    let h = z0 + o.head_height();
                    ([h, h + l.height], o.id)
                })
            })
        };
        let heights = |iv: [f64; 2], u: [f64; 2], without_lintel: bool| {
            let s = s_of(iv);
            let m = lerp2(a, b, (iv[0] + iv[1]) / 2.0);
            let mut cuts: Vec<[f64; 2]> = w
                .openings
                .iter()
                .filter(|o| o.offset <= s && s <= o.offset + o.width)
                .map(|o| [z0 + o.sill, z0 + top_at(o, s)])
                .collect();
            cuts.extend(
                niches
                    .iter()
                    .filter(|(ring, _)| elevation::contains(ring, m))
                    .map(|(_, z)| *z),
            );
            if without_lintel {
                cuts.extend(lintel_at(s).map(|(z, _)| z));
            }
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
                if span(iv)[1] - span(iv)[0] < MIN_PART {
                    continue;
                }
                let parts = split(iv);
                let mut outline = Vec::new();
                let mut lintels: Vec<(Vec<Point>, ProjectId)> = Vec::new();
                for sub in &parts {
                    let u = span(*sub);
                    for [za, zb] in heights(*sub, u, false) {
                        // Faux aplombs (S03.7/REQ-04) : quadrilatère incliné.
                        outline.push(
                            battered(w, &p.wall_types, a, b, span, *sub, [za, zb], z0)
                                .unwrap_or_else(|| rect([u[0], za, u[1], zb])),
                        );
                    }
                    // Linteau (S03.6/REQ-04) : partie coupée en béton, contour fort.
                    if let Some(([za, zb], oid)) = lintel_at(s_of(*sub)) {
                        let r = [u[0], za.max(z0), u[1], zb.min(z0 + w.height)];
                        if r[3] > r[1] && u[1] - u[0] >= MIN_PART {
                            out.part(r, Some(LINTEL_MATERIAL.to_owned()), oid);
                            lintels.push((rect(r), oid));
                        }
                    }
                    // Fenêtre coupée : vitrage au milieu du mur, en trait fin.
                    let s = s_of(*sub);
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
                if parts.len() == 1 {
                    for r in outline {
                        ring_lines(&r, w.id, &mut out.lines);
                    }
                } else {
                    for ring in union_rings(&outline) {
                        ring_lines(&ring, w.id, &mut out.lines);
                    }
                }
                let ids: Vec<ProjectId> = lintels.iter().map(|l| l.1).collect();
                for id in ids
                    .iter()
                    .copied()
                    .collect::<std::collections::BTreeSet<_>>()
                {
                    let rs: Vec<Vec<Point>> = lintels
                        .iter()
                        .filter(|l| l.1 == id)
                        .map(|l| l.0.clone())
                        .collect();
                    for ring in union_rings(&rs) {
                        ring_lines(&ring, id, &mut out.lines);
                    }
                }
            }
        }
        for layer in &lw.layers[i] {
            for poly in &layer.polygons {
                for iv in inside_intervals(a, b, std::slice::from_ref(poly)) {
                    if span(iv)[1] - span(iv)[0] < MIN_PART {
                        continue;
                    }
                    for sub in split(iv) {
                        let u = span(sub);
                        if u[1] - u[0] < 1e-6 {
                            continue;
                        }
                        for [za, zb] in heights(sub, u, true) {
                            match battered(w, &p.wall_types, a, b, span, sub, [za, zb], z0) {
                                Some(q) => out.material_part(
                                    q,
                                    layer.material_id.clone(),
                                    (u[1] - u[0]).min(zb - za),
                                    w.id,
                                ),
                                None => {
                                    out.part([u[0], za, u[1], zb], layer.material_id.clone(), w.id)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Matériau des linteaux coupés (S03.6/REQ-04).
const LINTEL_MATERIAL: &str = "concrete";

/// Haut d'une baie au droit de `s` (depuis le plancher) : linteau, ou arc d'un haut cintré.
fn top_at(o: &plancraft_model::Opening, s: f64) -> f64 {
    let Some(arch) = o.arch else {
        return o.head_height();
    };
    let r = arch.radius(o.width);
    let x = s - (o.offset + o.width / 2.0);
    let cz = o.head_height() - r;
    (cz + (r * r - x * x).max(0.0).sqrt()).max(o.springing())
}

/// Contours de l'union de rectangles (ou polygones) `[u, z]`.
fn union_rings(polys: &[Vec<Point>]) -> Vec<Vec<Point>> {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::core::overlay_rule::OverlayRule;
    use i_overlay::float::single::SingleFloatOverlay;
    let empty: Vec<Vec<Point>> = Vec::new();
    polys
        .to_vec()
        .overlay(&empty, OverlayRule::Union, FillRule::NonZero)
        .into_iter()
        .flatten()
        .map(merge_collinear)
        .collect()
}

/// Anneau sans sommets alignés (les jointures de rectangles accolés).
fn merge_collinear(ring: Vec<Point>) -> Vec<Point> {
    let n = ring.len();
    if n < 4 {
        return ring;
    }
    (0..n)
        .filter(|&k| {
            let (p, q, r) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
            cross(sub(q, p), sub(r, q)).abs() > 1e-6
        })
        .map(|k| ring[k])
        .collect()
}

fn ring_lines(ring: &[Point], id: ProjectId, lines: &mut Vec<Line>) {
    let n = ring.len();
    for k in 0..n {
        lines.push(Line {
            a: ring[k],
            b: ring[(k + 1) % n],
            kind: LineKind::Cut,
            object_id: Some(id),
        });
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
            surface: None,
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
