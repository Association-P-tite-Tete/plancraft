//! Spike S00.9 : plan A0 vectoriel d'un logement de 90 m² au 1/50 avec krilla.
//!
//! Modèle en millimètres, axe Y vers le haut. Page en points PDF, axe Y vers le bas (krilla).

use krilla::color::rgb;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::geom::{Path, PathBuilder, Point, Rect};
use krilla::metadata::{DateTime, Metadata};
use krilla::page::PageSettings;
use krilla::paint::{Fill, LineCap, Pattern, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use krilla::{Document, SerializeSettings};

/// A0 paysage, en millimètres.
pub const PAGE_MM: (f32, f32) = (1189.0, 841.0);
pub const ECHELLE: f32 = 50.0;
const PT_PAR_MM: f32 = 72.0 / 25.4;

/// Vue au 1/50 (celle des critères) et vue au 1/20.
pub const VUE_50: Vue = Vue {
    origine_mm: (120.0, 600.0),
    echelle: ECHELLE,
};
pub const VUE_20: Vue = Vue {
    origine_mm: (450.0, 600.0),
    echelle: 20.0,
};
/// Échelle graphique de 5 m : coin gauche (mm) et longueur papier attendue.
pub const BARRE_MM: (f32, f32) = (120.0, 720.0);
pub const BARRE_LONGUEUR_MM: f32 = 5000.0 / ECHELLE;

/// Rectangle de modèle (mm) : x0, y0, x1, y1.
#[derive(Clone, Copy, Debug)]
pub struct R(pub f32, pub f32, pub f32, pub f32);

/// Le logement : murs (déjà découpés autour des baies), baies et pièces.
pub struct Plan {
    pub murs_ext: Vec<R>,
    pub cloisons: Vec<R>,
    /// Portes : point de pivot, largeur, angle de départ (degrés), sens (+1 / -1).
    pub portes: Vec<(f32, f32, f32, f32, f32)>,
    /// Fenêtres : rectangle de la baie dans le mur.
    pub fenetres: Vec<R>,
    /// Pièces : nom, rectangle intérieur.
    pub pieces: Vec<(&'static str, Vec<R>)>,
}

/// Découpe un mur horizontal (`h`) ou vertical selon des intervalles de baies [a, b].
fn decoupe(m: R, horizontal: bool, baies: &[(f32, f32)]) -> Vec<R> {
    let (deb, fin) = if horizontal { (m.0, m.2) } else { (m.1, m.3) };
    let mut out = Vec::new();
    let mut c = deb;
    for &(a, b) in baies {
        if a > c {
            out.push(if horizontal {
                R(c, m.1, a, m.3)
            } else {
                R(m.0, c, m.2, a)
            });
        }
        c = b;
    }
    if fin > c {
        out.push(if horizontal {
            R(c, m.1, fin, m.3)
        } else {
            R(m.0, c, m.2, fin)
        });
    }
    out
}

/// Plan de test codé en dur : 10,00 × 9,00 m hors tout (90 m²).
pub fn plan_de_test() -> Plan {
    let (l, h, e) = (10000.0, 9000.0, 200.0);
    let mut murs_ext = Vec::new();
    // Sud : baie du séjour + porte d'entrée ; nord : fenêtres des chambres.
    murs_ext.extend(decoupe(
        R(0.0, 0.0, l, e),
        true,
        &[(1500.0, 3900.0), (7000.0, 7900.0)],
    ));
    murs_ext.extend(decoupe(
        R(0.0, h - e, l, h),
        true,
        &[(2000.0, 3400.0), (7300.0, 8500.0)],
    ));
    murs_ext.extend(decoupe(R(0.0, e, e, h - e), false, &[(2500.0, 3700.0)]));
    murs_ext.extend(decoupe(R(l - e, e, l, h - e), false, &[(4500.0, 5100.0)]));
    let mut cloisons = Vec::new();
    cloisons.extend(decoupe(
        R(5950.0, e, 6050.0, h - e),
        false,
        &[(1200.0, 2030.0), (5150.0, 5980.0)],
    ));
    cloisons.extend(decoupe(R(e, 5000.0, 5950.0, 5100.0), true, &[]));
    cloisons.extend(decoupe(
        R(6050.0, 3400.0, l - e, 3500.0),
        true,
        &[(6100.0, 7450.0)],
    ));
    cloisons.extend(decoupe(
        R(7550.0, 3500.0, 7650.0, 6000.0),
        false,
        &[(4000.0, 4730.0)],
    ));
    cloisons.extend(decoupe(
        R(6050.0, 6000.0, l - e, 6100.0),
        true,
        &[(6200.0, 7030.0)],
    ));
    Plan {
        murs_ext,
        cloisons,
        portes: vec![
            (7000.0, 100.0, 900.0, 0.0, 1.0),     // entrée
            (6000.0, 1200.0, 830.0, 90.0, 1.0),   // séjour
            (6000.0, 5980.0, 830.0, 270.0, -1.0), // chambre 1
            (7600.0, 4000.0, 730.0, 90.0, -1.0),  // salle d'eau
            (6200.0, 6050.0, 830.0, 0.0, 1.0),    // chambre 2
        ],
        fenetres: vec![
            R(1500.0, 0.0, 3900.0, e),
            R(2000.0, h - e, 3400.0, h),
            R(7300.0, h - e, 8500.0, h),
            R(0.0, 2500.0, e, 3700.0),
            R(l - e, 4500.0, l, 5100.0),
        ],
        pieces: vec![
            ("Séjour - cuisine", vec![R(e, e, 5950.0, 5000.0)]),
            ("Chambre 1", vec![R(e, 5100.0, 5950.0, h - e)]),
            ("Chambre 2", vec![R(6050.0, 6100.0, l - e, h - e)]),
            ("Salle d'eau", vec![R(7650.0, 3500.0, l - e, 6000.0)]),
            (
                "Entrée - dégagement",
                vec![
                    R(6050.0, e, l - e, 3400.0),
                    R(6050.0, 3400.0, 7550.0, 6000.0),
                ],
            ),
        ],
    }
}

/// Une vue du plan sur la feuille : origine (mm depuis le coin haut gauche, coin bas gauche du
/// logement) et échelle (50 pour 1/50).
#[derive(Clone, Copy, Debug)]
pub struct Vue {
    pub origine_mm: (f32, f32),
    pub echelle: f32,
}

impl Vue {
    /// Convertit un point du modèle (mm, Y haut) en point de page (pt, Y bas).
    fn pt(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (self.origine_mm.0 + x / self.echelle) * PT_PAR_MM,
            (self.origine_mm.1 - y / self.echelle) * PT_PAR_MM,
        )
    }
}

fn mm(v: f32) -> f32 {
    v * PT_PAR_MM
}

fn rect_modele(v: &Vue, r: R) -> Path {
    let (x0, y1) = v.pt(r.0, r.1);
    let (x1, y0) = v.pt(r.2, r.3);
    let mut pb = PathBuilder::new();
    pb.push_rect(Rect::from_ltrb(x0, y0, x1, y1).unwrap());
    pb.finish().unwrap()
}

fn ligne(pts: &[(f32, f32)]) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.finish().unwrap()
}

fn trait_noir(largeur_mm: f32) -> Stroke {
    Stroke {
        paint: rgb::Color::black().into(),
        width: mm(largeur_mm),
        line_cap: LineCap::Butt,
        ..Default::default()
    }
}

fn plein(c: rgb::Color) -> Fill {
    Fill {
        paint: c.into(),
        ..Default::default()
    }
}

/// Motif de hachures à 45°, pas de 1,5 mm papier, trait de 0,18 mm.
fn hachures(surface: &mut Surface) -> Pattern {
    let pas = mm(1.5);
    let mut sb = surface.stream_builder();
    let mut s = sb.surface();
    s.set_fill(None);
    s.set_stroke(Some(trait_noir(0.18)));
    // Diagonale prolongée au-delà de la cellule + les deux voisines : la cellule (rognée) se
    // raccorde sans couture quel que soit le lecteur.
    for k in [-1.0, 0.0, 1.0] {
        s.draw_path(&ligne(&[
            (-pas + k * pas, 2.0 * pas),
            (2.0 * pas + k * pas, -pas),
        ]));
    }
    s.finish();
    Pattern {
        stream: sb.finish(),
        transform: Default::default(),
        width: pas,
        height: pas,
    }
}

fn texte(s: &mut Surface, police: &Font, x: f32, y: f32, taille_mm: f32, t: &str, centre: bool) {
    let taille = mm(taille_mm);
    // Largeur approchée (0,55 em par caractère) : suffisant pour centrer dans un spike.
    let dx = if centre {
        taille * 0.55 * t.chars().count() as f32 / 2.0
    } else {
        0.0
    };
    s.set_stroke(None);
    s.set_fill(Some(plein(rgb::Color::black())));
    s.draw_text(
        Point::from_xy(x - dx, y),
        police.clone(),
        taille,
        t,
        false,
        TextDirection::Auto,
    );
}

fn cote_fr(v_mm: f32) -> String {
    format!("{:.2}", v_mm / 1000.0).replace('.', ",")
}

/// Cote horizontale entre x0 et x1 (modèle), à la hauteur y (modèle) : ligne, traits obliques, texte.
fn cote_h(s: &mut Surface, v: &Vue, police: &Font, x0: f32, x1: f32, y: f32) {
    let (a, ya) = v.pt(x0, y);
    let (b, _) = v.pt(x1, y);
    s.set_fill(None);
    s.set_stroke(Some(trait_noir(0.18)));
    s.draw_path(&ligne(&[(a - mm(2.0), ya), (b + mm(2.0), ya)]));
    for x in [a, b] {
        s.draw_path(&ligne(&[
            (x - mm(1.2), ya + mm(1.2)),
            (x + mm(1.2), ya - mm(1.2)),
        ]));
        s.draw_path(&ligne(&[(x, ya - mm(3.0)), (x, ya + mm(3.0))]));
    }
    texte(
        s,
        police,
        (a + b) / 2.0,
        ya - mm(1.2),
        3.0,
        &cote_fr(x1 - x0),
        true,
    );
}

/// Cote verticale entre y0 et y1 (modèle), à l'abscisse x (modèle).
fn cote_v(s: &mut Surface, v: &Vue, police: &Font, y0: f32, y1: f32, x: f32) {
    let (xa, a) = v.pt(x, y0);
    let (_, b) = v.pt(x, y1);
    s.set_fill(None);
    s.set_stroke(Some(trait_noir(0.18)));
    s.draw_path(&ligne(&[(xa, a + mm(2.0)), (xa, b - mm(2.0))]));
    for y in [a, b] {
        s.draw_path(&ligne(&[
            (xa - mm(1.2), y + mm(1.2)),
            (xa + mm(1.2), y - mm(1.2)),
        ]));
        s.draw_path(&ligne(&[(xa - mm(3.0), y), (xa + mm(3.0), y)]));
    }
    let t = cote_fr(y1 - y0);
    let m = (a + b) / 2.0;
    texte(
        s,
        police,
        xa - mm(2.0) - mm(3.0) * 0.55 * t.chars().count() as f32,
        m + mm(1.0),
        3.0,
        &t,
        false,
    );
}

/// Arc de porte (quart de cercle approché par une cubique) et vantail.
fn porte(s: &mut Surface, v: &Vue, p: (f32, f32, f32, f32, f32)) {
    let (cx, cy, r, a0, sens) = p;
    let a1 = a0 + 90.0 * sens;
    let pos = |a: f32| (cx + r * a.to_radians().cos(), cy + r * a.to_radians().sin());
    let k = 0.552_284_8 * r;
    let (p0, p1) = (pos(a0), pos(a1));
    let t0 = (
        (a0 + 90.0 * sens).to_radians().cos(),
        (a0 + 90.0 * sens).to_radians().sin(),
    );
    let t1 = (
        (a1 - 90.0 * sens).to_radians().cos(),
        (a1 - 90.0 * sens).to_radians().sin(),
    );
    let c1 = (p0.0 + k * t0.0, p0.1 + k * t0.1);
    let c2 = (p1.0 + k * t1.0, p1.1 + k * t1.1);
    let q = |m: (f32, f32)| v.pt(m.0, m.1);
    let (p0, c1, c2, p1, c) = (q(p0), q(c1), q(c2), q(p1), q((cx, cy)));
    let mut pb = PathBuilder::new();
    pb.move_to(p0.0, p0.1);
    pb.cubic_to(c1.0, c1.1, c2.0, c2.1, p1.0, p1.1);
    let arc = pb.finish().unwrap();
    s.set_fill(None);
    s.set_stroke(Some(Stroke {
        dash: Some(StrokeDash {
            array: vec![mm(1.0), mm(0.6)],
            offset: 0.0,
        }),
        ..trait_noir(0.13)
    }));
    s.draw_path(&arc);
    s.set_stroke(Some(trait_noir(0.25)));
    s.draw_path(&ligne(&[c, p1]));
}

/// Hachures en traits réels rognés par le contour du mur (pas de 1,5 mm papier, 45°).
fn hachures_lignes(s: &mut Surface, v: &Vue, r: R, contour: &Path) {
    let (x0, y1) = v.pt(r.0, r.1);
    let (x1, y0) = v.pt(r.2, r.3);
    let pas = mm(1.5) * std::f32::consts::SQRT_2; // pas horizontal pour un pas normal de 1,5 mm
    s.push_clip_path(contour, &krilla::paint::FillRule::NonZero);
    s.set_fill(None);
    s.set_stroke(Some(trait_noir(0.18)));
    let h = y1 - y0;
    // Alignées sur une grille fixe de la page : les hachures de murs voisins se raccordent.
    let mut x = ((x0 - h) / pas).floor() * pas;
    let mut pb = PathBuilder::new();
    while x <= x1 {
        pb.move_to(x, y1);
        pb.line_to(x + h, y0);
        x += pas;
    }
    if let Some(p) = pb.finish() {
        s.draw_path(&p);
    }
    s.pop();
}

/// Dessine le plan dans une vue : murs hachurés, cloisons, baies, portes, pièces et cotes.
fn dessiner_plan(s: &mut Surface, plan: &Plan, police: &Font, motif: Option<&Pattern>, v: &Vue) {
    // Murs : hachures + contour épais (extérieurs), cloisons en gris plein.
    for m in &plan.murs_ext {
        let p = rect_modele(v, *m);
        match motif {
            Some(motif) => {
                s.set_stroke(None);
                s.set_fill(Some(Fill {
                    paint: motif.clone().into(),
                    ..Default::default()
                }));
                s.draw_path(&p);
            }
            None => hachures_lignes(s, v, *m, &p),
        }
        s.set_fill(None);
        s.set_stroke(Some(trait_noir(0.5)));
        s.draw_path(&p);
    }
    for m in &plan.cloisons {
        let p = rect_modele(v, *m);
        s.set_fill(Some(plein(rgb::Color::new(150, 150, 150))));
        s.set_stroke(Some(trait_noir(0.35)));
        s.draw_path(&p);
    }
    // Fenêtres : deux traits fins dans la baie.
    for f in &plan.fenetres {
        s.set_fill(None);
        s.set_stroke(Some(trait_noir(0.18)));
        s.draw_path(&rect_modele(v, *f));
        let (h, (x0, y0, x1, y1)) = (f.2 - f.0 > f.3 - f.1, (f.0, f.1, f.2, f.3));
        let ym = (y0 + y1) / 2.0;
        let xm = (x0 + x1) / 2.0;
        let l = if h {
            [v.pt(x0, ym), v.pt(x1, ym)]
        } else {
            [v.pt(xm, y0), v.pt(xm, y1)]
        };
        s.draw_path(&ligne(&l));
    }
    for p in &plan.portes {
        porte(s, v, *p);
    }
    // Pièces : nom et surface.
    for (nom, rs) in &plan.pieces {
        let r = rs[0];
        let (cx, cy) = v.pt((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
        let surf: f32 = rs.iter().map(|r| (r.2 - r.0) * (r.3 - r.1) / 1e6).sum();
        texte(s, police, cx, cy, 5.0, nom, true);
        texte(
            s,
            police,
            cx,
            cy + mm(7.0),
            4.0,
            &format!("{} m²", format!("{surf:.2}").replace('.', ",")),
            true,
        );
    }
    // Cotes extérieures et intérieures, à distance constante sur le papier.
    let d = |papier_mm: f32| papier_mm * v.echelle;
    cote_h(s, v, police, 0.0, 10000.0, 9000.0 + d(30.0));
    for w in [0.0, 1500.0, 3900.0, 7000.0, 7900.0, 10000.0].windows(2) {
        cote_h(s, v, police, w[0], w[1], -d(18.0));
    }
    cote_v(s, v, police, 0.0, 9000.0, -d(30.0));
    for w in [0.0, 3400.0, 6100.0, 9000.0].windows(2) {
        cote_v(s, v, police, w[0], w[1], 10000.0 + d(20.0));
    }
    cote_h(s, v, police, 200.0, 5950.0, 4500.0);
}

/// Manière de hachurer les murs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hachure {
    /// Traits réels rognés par le contour (retenu : rendu identique dans tous les lecteurs).
    Lignes,
    /// Motif de remplissage PDF (tiling pattern) : plus léger, mais coutures visibles à l'écran
    /// dans certains lecteurs.
    Motif,
}

/// Variante du document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Variante {
    Pdf17,
    PdfA2b,
}

/// Écrit le plan A0 et renvoie les octets du PDF.
pub fn ecrire(
    plan: &Plan,
    police_ttf: Vec<u8>,
    variante: Variante,
    hachure: Hachure,
) -> Result<Vec<u8>, String> {
    let mut reglages = SerializeSettings::default();
    if variante == Variante::PdfA2b {
        reglages.configuration = ConfigurationBuilder::new()
            .with_archival_validator(Archival::A2_B)
            .finish()
            .map_err(|e| format!("{e:?}"))?;
    }
    let mut doc = Document::new_with(reglages);
    doc.set_metadata(
        Metadata::new()
            .title("PlanCraft, spike S00.9 : plan A0 au 1/50".into())
            .creator("PlanCraft spike krilla-a0".into())
            .language("fr-FR".into())
            .creation_date(DateTime::new(2026).month(12).day(6)),
    );
    let police = Font::new(police_ttf.into(), 0).ok_or("police illisible")?;
    let mut page = doc.start_page_with(
        PageSettings::from_wh(mm(PAGE_MM.0), mm(PAGE_MM.1)).ok_or("format de page")?,
    );
    let mut s = page.surface();

    // Cadre de la feuille (marge 10 mm).
    s.set_fill(None);
    s.set_stroke(Some(trait_noir(0.5)));
    let mut pb = PathBuilder::new();
    pb.push_rect(
        Rect::from_xywh(
            mm(10.0),
            mm(10.0),
            mm(PAGE_MM.0 - 20.0),
            mm(PAGE_MM.1 - 20.0),
        )
        .unwrap(),
    );
    s.draw_path(&pb.finish().unwrap());

    let motif = (hachure == Hachure::Motif).then(|| hachures(&mut s));
    // Vue principale au 1/50 et agrandissement au 1/20 du même plan.
    dessiner_plan(&mut s, plan, &police, motif.as_ref(), &VUE_50);
    dessiner_plan(&mut s, plan, &police, motif.as_ref(), &VUE_20);
    for (v, titre) in [
        (VUE_50, "Plan du rez-de-chaussée · 1/50"),
        (VUE_20, "Même plan · 1/20"),
    ] {
        let (x, y) = (mm(v.origine_mm.0), mm(v.origine_mm.1 + 35.0));
        texte(&mut s, &police, x, y, 7.0, titre, false);
    }

    // Échelle graphique : 5 m en cinq cases alternées, mesurée par le test REQ-02.
    let (bx, by) = (mm(BARRE_MM.0), mm(BARRE_MM.1));
    for i in 0..5 {
        let mut pb = PathBuilder::new();
        pb.push_rect(Rect::from_xywh(bx + mm(i as f32 * 20.0), by, mm(20.0), mm(3.0)).unwrap());
        let p = pb.finish().unwrap();
        s.set_fill(Some(plein(if i % 2 == 0 {
            rgb::Color::black()
        } else {
            rgb::Color::white()
        })));
        s.set_stroke(None);
        s.draw_path(&p);
    }
    s.set_fill(None);
    s.set_stroke(Some(trait_noir(0.1)));
    // Bords haut et bas seulement (bouts carrés) : la longueur mesurée reste celle des cases.
    for y in [by, by + mm(3.0)] {
        s.draw_path(&ligne(&[(bx, y), (bx + mm(BARRE_LONGUEUR_MM), y)]));
    }
    for i in 0..=5 {
        texte(
            &mut s,
            &police,
            bx + mm(i as f32 * 20.0),
            by + mm(8.0),
            3.0,
            &format!("{i}"),
            true,
        );
    }
    texte(
        &mut s,
        &police,
        bx + mm(105.0),
        by + mm(3.0),
        3.0,
        "m",
        false,
    );

    // Cartouche avec accents et symboles (REQ-06).
    let (cx, cy) = (mm(PAGE_MM.0 - 340.0), mm(PAGE_MM.1 - 140.0));
    let mut pb = PathBuilder::new();
    pb.push_rect(Rect::from_xywh(cx, cy, mm(320.0), mm(120.0)).unwrap());
    s.set_fill(None);
    s.set_stroke(Some(trait_noir(0.5)));
    s.draw_path(&pb.finish().unwrap());
    let lignes = [
        (9.0, "Maison de démonstration : rez-de-chaussée"),
        (5.0, "Plan au 1/50 · format A0 · surface hors tout 90,00 m²"),
        (5.0, "Évacuation ⌀ 100 mm · pente 2 % · toiture à 35°"),
        (5.0, "Hauteur sous plafond 2,50 m · cloisons 7 cm + enduit"),
        (
            4.0,
            "Caractères : é è ê ë à â ç ô û ù ï Œ œ « » ’ ⌀ ² ³ ° ± × µ",
        ),
        (
            4.0,
            "Spike S00.9 · krilla 0.8 · document de test, sans valeur contractuelle",
        ),
    ];
    let mut y = cy + mm(18.0);
    for (t, l) in lignes {
        texte(&mut s, &police, cx + mm(10.0), y, t, l, false);
        y += mm(t * 2.0);
    }
    s.finish();
    page.finish();
    doc.finish().map_err(|e| format!("{e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn police() -> Vec<u8> {
        let chemin = std::env::var("POLICE_TTF")
            .unwrap_or_else(|_| "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into());
        std::fs::read(&chemin).unwrap_or_else(|_| panic!("police introuvable : {chemin}"))
    }

    #[test]
    fn req01_pdf_a0_vectoriel() {
        let pdf = ecrire(&plan_de_test(), police(), Variante::Pdf17, Hachure::Lignes).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.7"));
        // Format A0 et absence d'image matricielle : contrôlés sur le fichier par
        // outils/verifier.py (pdfinfo, pdfimages), les objets étant compressés.
        assert!(pdf.len() > 10_000);
    }

    #[test]
    fn req03_temps_sous_deux_secondes() {
        let t = std::time::Instant::now();
        ecrire(&plan_de_test(), police(), Variante::Pdf17, Hachure::Lignes).unwrap();
        assert!(t.elapsed().as_secs_f64() < 2.0);
    }

    #[test]
    fn req05_variante_pdfa2b_validee_par_krilla() {
        // krilla refuse d'écrire un PDF/A non conforme : un Ok suffit ici, veraPDF confirme en CI.
        let pdf = ecrire(&plan_de_test(), police(), Variante::PdfA2b, Hachure::Lignes).unwrap();
        let texte = String::from_utf8_lossy(&pdf);
        assert!(texte.contains("pdfaid:part") || texte.contains("<pdfaid:part>2"));
    }

    #[test]
    fn surface_hors_tout_90_m2() {
        let p = plan_de_test();
        let surf: f32 = p
            .pieces
            .iter()
            .flat_map(|(_, rs)| rs)
            .map(|r| (r.2 - r.0) * (r.3 - r.1))
            .sum();
        assert!(surf / 1e6 > 70.0 && surf / 1e6 < 90.0, "{}", surf / 1e6);
    }
}
