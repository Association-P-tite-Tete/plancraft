//! Plan de masse dans le rendu (S20.3) : parcelle, bâti projeté (emprise en aplat) et existant
//! (contour), éléments du terrain avec leurs symboles, altitudes NGF, flèche nord, retraits
//! cotés.
//!
//! Symboles et textes ont une taille fixe sur le papier : leur taille dans le dessin suit
//! l'échelle de la vue.

use plancraft_commands::siteplan::{existing_footprint, projected_footprint, setbacks};
use plancraft_commands::CommandError;
use plancraft_model::{Project, ProjectId, SiteFeature, SiteFeatureKind, SitePlan};
use serde_json::Map;

use crate::elevation::item;
use crate::scene::{Item, Point, Scene, Shape};
use crate::text::{self, Align};

/// Hauteur des textes sur le papier, en mm.
const TEXT_PAPER_MM: f64 = 2.5;
/// Taille d'un symbole sur le papier, en mm.
const SYMBOL_PAPER_MM: f64 = 4.0;
/// Stationnement posé par un point : 2,5 × 5 m.
const PARKING: [f64; 2] = [5000.0, 2500.0];
/// Diamètre d'un arbre par défaut.
const TREE_MM: f64 = 4000.0;

fn closed(ring: &[Point]) -> Vec<Point> {
    let mut r = ring.to_vec();
    if let Some(&first) = ring.first() {
        r.push(first);
    }
    r
}

fn tr(lang: &str, key: &str, param: Option<(&str, String)>) -> String {
    let mut m = Map::new();
    if let Some((k, v)) = param {
        m.insert(k.to_owned(), v.into());
    }
    plancraft_commands::i18n::translate(lang, key, &m)
}

/// Mètres au centimètre, séparateur décimal de la langue.
fn metres(mm: f64, lang: &str) -> String {
    let s = format!("{:.2}", mm / 1000.0);
    if lang.starts_with("fr") {
        s.replace('.', ",")
    } else {
        s
    }
}

struct Out {
    view: ProjectId,
    items: Vec<Item>,
    text_h: f64,
}

impl Out {
    fn line(&mut self, object: ProjectId, category: &str, pts: Vec<Point>) {
        self.items
            .push(item(object, self.view, category, Shape::Polyline(pts)));
    }

    fn text(&mut self, object: ProjectId, s: &str, at: Point, align: Align) {
        let h = self.text_h;
        for st in text::strokes(s, at, h, align) {
            self.items
                .push(item(object, self.view, "text", Shape::Polyline(st)));
        }
        self.items.push(text::anchor_item(
            self.view,
            object,
            s,
            text::anchor_points(s, at, h, align),
        ));
    }
}

fn rotate(v: Point, deg: f64) -> Point {
    let (s, c) = deg.to_radians().sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn circle(c: Point, r: f64) -> Vec<Point> {
    (0..=32)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 32.0;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

fn mark_key(kind: SiteFeatureKind) -> Option<&'static str> {
    Some(match kind {
        SiteFeatureKind::Water => "siteplan-mark-water",
        SiteFeatureKind::Electricity => "siteplan-mark-electricity",
        SiteFeatureKind::Sewer => "siteplan-mark-sewer",
        SiteFeatureKind::Telecom => "siteplan-mark-telecom",
        SiteFeatureKind::Gas => "siteplan-mark-gas",
        SiteFeatureKind::Parking => "siteplan-mark-parking",
        _ => return None,
    })
}

fn feature(out: &mut Out, f: &SiteFeature, symbol: f64, lang: &str) {
    let p0 = f.points[0];
    let rot = f.rotation_deg.unwrap_or(0.0);
    let mut label_at = [p0[0] + symbol, p0[1] + symbol / 2.0];
    match f.kind {
        SiteFeatureKind::Access => {
            // Flèche de 3 symboles, pointe au point donné.
            let d = rotate([1.0, 0.0], rot);
            let len = 3.0 * symbol;
            let tail = [p0[0] - d[0] * len, p0[1] - d[1] * len];
            out.line(f.id, "site_feature", vec![tail, p0]);
            let n = [-d[1], d[0]];
            let b = [p0[0] - d[0] * symbol, p0[1] - d[1] * symbol];
            let h = symbol / 2.0;
            out.items.push(item(
                f.id,
                out.view,
                "site_feature",
                Shape::Polygon(vec![
                    p0,
                    [b[0] + n[0] * h, b[1] + n[1] * h],
                    [b[0] - n[0] * h, b[1] - n[1] * h],
                ]),
            ));
        }
        SiteFeatureKind::Parking => {
            let ring: Vec<Point> = if f.points.len() >= 3 {
                f.points.clone()
            } else {
                let [l, w] = PARKING;
                [[-l, -w], [l, -w], [l, w], [-l, w]]
                    .iter()
                    .map(|q| {
                        let r = rotate([q[0] / 2.0, q[1] / 2.0], rot);
                        [p0[0] + r[0], p0[1] + r[1]]
                    })
                    .collect()
            };
            out.line(f.id, "site_feature", closed(&ring));
            let c = plancraft_geom::geo::centroid(&ring);
            let m = tr(lang, "siteplan-mark-parking", None);
            out.text(f.id, &m, [c[0], c[1] - out.text_h / 2.0], Align::Center);
            label_at = [c[0], c[1] - 2.0 * out.text_h];
        }
        SiteFeatureKind::Fence => {
            out.line(f.id, "site_feature", f.points.clone());
            // Petits traits en travers tous les 2 symboles.
            for w in f.points.windows(2) {
                let (a, b) = (w[0], w[1]);
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                if len <= 0.0 {
                    continue;
                }
                let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
                let n = [-u[1] * symbol / 4.0, u[0] * symbol / 4.0];
                let step = 2.0 * symbol;
                let mut t = step / 2.0;
                while t < len {
                    let c = [a[0] + u[0] * t, a[1] + u[1] * t];
                    out.line(
                        f.id,
                        "site_feature",
                        vec![[c[0] - n[0], c[1] - n[1]], [c[0] + n[0], c[1] + n[1]]],
                    );
                    t += step;
                }
            }
        }
        SiteFeatureKind::Tree => {
            let r = f.size_mm.unwrap_or(TREE_MM) / 2.0;
            out.line(f.id, "site_feature", circle(p0, r));
            let k = r / 5.0;
            out.line(
                f.id,
                "site_feature",
                vec![[p0[0] - k, p0[1]], [p0[0] + k, p0[1]]],
            );
            out.line(
                f.id,
                "site_feature",
                vec![[p0[0], p0[1] - k], [p0[0], p0[1] + k]],
            );
            label_at = [p0[0] + r, p0[1]];
        }
        kind => {
            // Raccordement : tracé tireté depuis le réseau, symbole carré au point de
            // branchement (premier point), sigle du réseau.
            if f.points.len() >= 2 {
                out.line(f.id, "site_network", f.points.clone());
            }
            let h = symbol / 2.0;
            out.line(
                f.id,
                "site_feature",
                closed(&[
                    [p0[0] - h, p0[1] - h],
                    [p0[0] + h, p0[1] - h],
                    [p0[0] + h, p0[1] + h],
                    [p0[0] - h, p0[1] + h],
                ]),
            );
            if let Some(key) = mark_key(kind) {
                let m = tr(lang, key, None);
                out.text(
                    f.id,
                    &m,
                    [p0[0] + symbol, p0[1] - out.text_h / 2.0],
                    Align::Left,
                );
            }
            label_at = [p0[0] + symbol, p0[1] - 2.0 * out.text_h];
        }
    }
    if let Some(l) = &f.label {
        out.text(f.id, l, label_at, Align::Left);
    }
}

/// Scène d'un plan de masse, au « niveau » de son identifiant, et l'emprise à cadrer.
pub fn siteplan_scene(p: &Project, sp: &SitePlan) -> Result<(Scene, [f64; 4]), CommandError> {
    let parcel = p
        .site
        .parcel
        .as_ref()
        .ok_or_else(|| CommandError::new("parcel_missing").at("/doc"))?;
    let lang = plancraft_model::primary_language(&p.language).to_owned();
    let scale = f64::from(sp.scale.max(1));
    let mut out = Out {
        view: sp.id,
        items: Vec::new(),
        text_h: TEXT_PAPER_MM * scale,
    };
    let symbol = SYMBOL_PAPER_MM * scale;
    // Bâti projeté en aplat, puis existant en contour, puis parcelle par-dessus.
    let projected = projected_footprint(p);
    for ring in &projected {
        out.items.push(item(
            ProjectId::nil(),
            sp.id,
            "siteplan_building",
            Shape::Polygon(ring.clone()),
        ));
    }
    for ring in existing_footprint(p) {
        out.line(ProjectId::nil(), "site_building", closed(&ring));
    }
    for b in &p.site.reference_buildings {
        out.line(parcel.id, "site_building", closed(&b.polygon));
    }
    out.line(parcel.id, "parcel", closed(&parcel.polygon));
    for f in &p.site.features {
        feature(&mut out, f, symbol, &lang);
    }
    // Retraits cotés (REQ-03) : trait de la façade à la limite, traits d'extrémité, valeur en
    // mètres au milieu.
    if sp.setbacks {
        for s in setbacks(p)? {
            if s.distance_mm <= 0.0 {
                continue;
            }
            let (a, b) = (s.from, s.to);
            out.line(ProjectId::nil(), "dimension", vec![a, b]);
            let u = [(b[0] - a[0]) / s.distance_mm, (b[1] - a[1]) / s.distance_mm];
            let n = [-u[1] * symbol / 4.0, u[0] * symbol / 4.0];
            for q in [a, b] {
                out.line(
                    ProjectId::nil(),
                    "dimension_mark",
                    vec![[q[0] - n[0], q[1] - n[1]], [q[0] + n[0], q[1] + n[1]]],
                );
            }
            let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            out.text(
                ProjectId::nil(),
                &metres(s.distance_mm, &lang),
                [m[0] + symbol / 3.0, m[1] + symbol / 6.0],
                Align::Left,
            );
        }
    }
    // Emprise de la parcelle : place des altitudes et de la flèche nord.
    let pb = crate::scene::bbox(parcel.polygon.iter());
    if let Some(g) = p.site.ground_ngf {
        let s = tr(
            &lang,
            "siteplan-ground-mark",
            Some(("altitude", metres(g, &lang))),
        );
        out.text(
            ProjectId::nil(),
            &s,
            [pb[0] + symbol, pb[3] - symbol - out.text_h],
            Align::Left,
        );
    }
    if let Some(z) = p.site.level0_ngf {
        let all: Vec<Point> = projected.iter().flatten().copied().collect();
        let c = if all.is_empty() {
            plancraft_geom::geo::centroid(&parcel.polygon)
        } else {
            let b = crate::scene::bbox(all.iter());
            [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
        };
        let s = tr(
            &lang,
            "siteplan-level0-mark",
            Some(("altitude", metres(z, &lang))),
        );
        out.text(
            ProjectId::nil(),
            &s,
            [c[0], c[1] - out.text_h / 2.0],
            Align::Center,
        );
    }
    // Flèche nord à droite de la parcelle (REQ-05) ; nord en haut tant qu'il n'est pas réglé.
    let size = 3.0 * symbol;
    let a = plancraft_geom::site::north_arrow(
        [pb[2] + 1.5 * size, pb[3] - size],
        size,
        p.site.north_deg.unwrap_or(0.0),
    );
    out.items.push(item(
        ProjectId::nil(),
        sp.id,
        "north_arrow",
        Shape::Polygon(a.head.clone()),
    ));
    out.line(ProjectId::nil(), "north_arrow", a.shaft.to_vec());
    let h = 0.3 * size;
    for st in text::strokes(
        "N",
        [a.letter_at[0], a.letter_at[1] - h / 2.0],
        h,
        Align::Center,
    ) {
        out.line(ProjectId::nil(), "north_arrow", st);
    }
    let bbox = crate::scene::bbox(out.items.iter().flat_map(|i| i.shape.points().iter()));
    Ok((
        Scene {
            items: out.items,
            ..Default::default()
        },
        bbox,
    ))
}
