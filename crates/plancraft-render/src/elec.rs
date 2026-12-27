//! Symboles électriques en plan (S08.1/REQ-07) : chaque appareil devient les traits de son
//! symbole, pris dans le jeu du pays du projet (REQ-12), posés au point de pose et tournés vers
//! la pièce ; un bloc de plusieurs postes porte « ×N » (REQ-06). Les liaisons de commande
//! (S08.2/REQ-02) sont des traits courbes de la commande vers chaque point commandé.

use plancraft_commands::elec::{placement, symbol, Primitive};
use plancraft_model::{ElecDevice, ElecKind, Level, Project, ProjectId};

use crate::model::fingerprint;
use crate::scene::{Item, Point, Scene, Shape};
use crate::text::{self, Align};

/// Pas angulaire des cercles et arcs dessinés, en degrés.
const ARC_STEP_DEG: f64 = 10.0;
/// Hauteur du repère de quantité « ×N », en mm.
pub const QUANTITY_TEXT_MM: f64 = 120.0;
/// Écart entre le symbole et le repère de quantité, en mm.
const QUANTITY_GAP_MM: f64 = 60.0;

/// Flèche de la courbe d'une liaison, en part de la distance entre les deux appareils.
pub const LINK_BOW: f64 = 0.2;
/// Nombre de segments du trait d'une liaison.
const LINK_SEGMENTS: usize = 24;

/// Trait courbe d'une liaison de commande (S08.2/REQ-02) : arc de Bézier quadratique de `from`
/// (commande) à `to` (point commandé), bombé à gauche du sens commande → point.
pub fn link_curve(from: Point, to: Point) -> Vec<Point> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let c = [
        (from[0] + to[0]) / 2.0 - dy * LINK_BOW,
        (from[1] + to[1]) / 2.0 + dx * LINK_BOW,
    ];
    (0..=LINK_SEGMENTS)
        .map(|i| {
            let t = i as f64 / LINK_SEGMENTS as f64;
            let (a, b, d) = ((1.0 - t) * (1.0 - t), 2.0 * (1.0 - t) * t, t * t);
            [
                a * from[0] + b * c[0] + d * to[0],
                a * from[1] + b * c[1] + d * to[1],
            ]
        })
        .collect()
}

/// Catégorie de dessin d'un appareil : sa famille, que le style électricité met en couleur (les
/// autres styles la dessinent comme `electrical`).
pub fn family(kind: ElecKind) -> &'static str {
    use ElecKind as K;
    match kind {
        K::Switch
        | K::TwoWaySwitch
        | K::DoubleSwitch
        | K::IntermediateSwitch
        | K::PilotLightSwitch
        | K::PushButton
        | K::Dimmer
        | K::ShutterControl
        | K::CeilingLight
        | K::WallLight
        | K::Spotlight
        | K::BattenLight
        | K::WaterproofLight => "electrical_light",
        K::Socket | K::SwitchedSocket | K::WaterproofSocket | K::UsbSocket => "electrical_socket",
        K::Rj45 | K::TvSocket | K::CommunicationBox => "electrical_network",
        K::DistributionBoard | K::JunctionBox | K::EarthElectrode | K::SmokeDetector => {
            "electrical_board"
        }
        K::Socket32a
        | K::CableOutlet
        | K::Hob
        | K::Oven
        | K::WashingMachine
        | K::Dishwasher
        | K::Dryer
        | K::WaterHeater
        | K::EvCharger
        | K::HeatingOutlet
        | K::Ventilation => "electrical_special",
    }
}

/// Éléments de scène des appareils électriques d'un niveau et de leurs liaisons, catégorie
/// de leur famille ([`family`]). Une liaison n'est dessinée que si ses deux appareils sont sur ce niveau.
pub fn items(p: &Project, level: &Level) -> Vec<Item> {
    let mut out = Vec::new();
    let on_level = |id| level.electrical_devices.iter().find(|d| d.id == id);
    for k in &p.electrical_links {
        let (Some(c), Some(t)) = (on_level(k.control_id), on_level(k.target_id)) else {
            continue;
        };
        let (from, _) = placement(level, &p.wall_types, c);
        let (to, _) = placement(level, &p.wall_types, t);
        let curve = link_curve(from, to);
        out.push(Item {
            text: None,
            object_id: k.id,
            level_id: level.id,
            category: "electrical_light".into(),
            version: fingerprint(&curve),
            shape: Shape::Polyline(curve),
            layers: Vec::new(),
            stroke: true,
        });
    }
    for d in &level.electrical_devices {
        for stroke in strokes(p, level, d) {
            out.push(Item {
                text: None,
                object_id: d.id,
                level_id: level.id,
                category: family(d.kind).into(),
                version: fingerprint(&stroke),
                shape: Shape::Polyline(stroke),
                layers: Vec::new(),
                stroke: true,
            });
        }
    }
    out
}

/// Traits du symbole d'un appareil, en mm du niveau.
pub fn strokes(p: &Project, level: &Level, d: &ElecDevice) -> Vec<Vec<Point>> {
    let (origin, up) = placement(level, &p.wall_types, d);
    // Repère local : +y = regard vers la pièce, +x = à droite du regard.
    let right = [up[1], -up[0]];
    let world = |q: [f64; 2]| {
        [
            origin[0] + right[0] * q[0] + up[0] * q[1],
            origin[1] + right[1] * q[0] + up[1] * q[1],
        ]
    };
    let (mut out, top) = primitive_strokes(
        symbol(&plancraft_commands::elec::convention(p), d.kind),
        world,
    );
    if d.quantity > 1 {
        let c = world([0.0, top + QUANTITY_GAP_MM + QUANTITY_TEXT_MM / 2.0]);
        out.extend(text::strokes(
            &format!("×{}", d.quantity),
            [c[0], c[1] - QUANTITY_TEXT_MM / 2.0],
            QUANTITY_TEXT_MM,
            Align::Center,
        ));
    }
    out
}

/// Traits des primitives d'un symbole passées au repère du dessin par `world` (repère local en
/// mm : +y = regard), et le haut du symbole dans le repère local. Les textes restent à
/// l'endroit, à leur hauteur locale.
pub fn primitive_strokes(
    prims: &[Primitive],
    world: impl Fn([f64; 2]) -> Point,
) -> (Vec<Vec<Point>>, f64) {
    let mut out = Vec::new();
    let mut top = 0.0f64;
    let arc = |c: [f64; 2], r: f64, from: f64, to: f64| -> Vec<Point> {
        let n = (((to - from).abs() / ARC_STEP_DEG).ceil() as usize).max(2);
        (0..=n)
            .map(|i| {
                let a = (from + (to - from) * i as f64 / n as f64).to_radians();
                world([c[0] + r * a.cos(), c[1] + r * a.sin()])
            })
            .collect()
    };
    for prim in prims {
        match prim {
            Primitive::Line(pts) => {
                top = pts.iter().fold(top, |t, q| t.max(q[1]));
                out.push(pts.iter().map(|q| world(*q)).collect());
            }
            Primitive::Circle { center, r } => {
                top = top.max(center[1] + r);
                out.push(arc(*center, *r, 0.0, 360.0));
            }
            Primitive::Arc {
                center,
                r,
                from,
                to,
            } => {
                top = top.max(center[1] + r);
                out.push(arc(*center, *r, *from, *to));
            }
            Primitive::Text { at, h, s } => {
                top = top.max(at[1] + h);
                // Texte à l'endroit, centré sur le point transformé.
                let c = world([at[0], at[1] + h / 2.0]);
                out.extend(text::strokes(s, [c[0], c[1] - h / 2.0], *h, Align::Center));
            }
        }
    }
    (out, top)
}

/// Scène du schéma unifilaire d'un tableau (S08.3/REQ-07), en mm papier, au « niveau » de
/// l'identifiant du tableau ; et l'emprise à cadrer. `width_mm` : largeur de la fenêtre où il est
/// posé.
pub fn diagram_scene(
    p: &Project,
    panel: &plancraft_model::ElecPanel,
    width_mm: Option<f64>,
) -> (Scene, [f64; 4]) {
    use plancraft_commands::elec_circuit::{diagram, diagram_within};
    let d = match width_mm {
        Some(w) => diagram_within(p, panel, w),
        None => diagram(p, panel, None),
    };
    let mut items = Vec::new();
    for l in &d.lines {
        let line = vec![l.a, l.b];
        items.push(Item {
            text: None,
            object_id: l.object_id.unwrap_or(panel.id),
            level_id: panel.id,
            category: "diagram".into(),
            version: fingerprint(&line),
            shape: Shape::Polyline(line),
            layers: Vec::new(),
            stroke: true,
        });
    }
    for t in &d.texts {
        for s in text::strokes(&t.text, t.at, t.height_mm, Align::Left) {
            items.push(Item {
                text: None,
                object_id: ProjectId::nil(),
                level_id: panel.id,
                category: "text".into(),
                version: fingerprint(&s),
                shape: Shape::Polyline(s),
                layers: Vec::new(),
                stroke: true,
            });
        }
        items.push(text::anchor_item(
            panel.id,
            ProjectId::nil(),
            &t.text,
            text::anchor_points(&t.text, t.at, t.height_mm, Align::Left),
        ));
    }
    (
        Scene {
            items,
            ..Default::default()
        },
        d.bbox,
    )
}

/// Hauteur du numéro de circuit près d'un appareil, en mm (S08.3/REQ-08).
pub const CIRCUIT_TEXT_MM: f64 = 110.0;
/// Décalage du numéro de circuit depuis le point de l'appareil, en mm.
const CIRCUIT_TEXT_OFFSET: f64 = 140.0;

/// Numéros de circuit près des appareils rattachés d'un niveau (S08.3/REQ-08) : `C<n>`, préfixé
/// du rang du tableau quand le projet en a plusieurs.
pub fn circuit_marks(p: &Project, level: &Level) -> Vec<Item> {
    let mut out = Vec::new();
    let many = p.electrical_panels.len() > 1;
    for d in &level.electrical_devices {
        let Some((panel, c)) = plancraft_commands::elec_circuit::circuit_of(p, d.id) else {
            continue;
        };
        let label = if many {
            let rank = p
                .electrical_panels
                .iter()
                .position(|x| x.id == panel.id)
                .unwrap_or(0)
                + 1;
            format!("{rank}.C{}", c.number)
        } else {
            format!("C{}", c.number)
        };
        let (at, _) = placement(level, &p.wall_types, d);
        let at = [at[0] + CIRCUIT_TEXT_OFFSET, at[1] + CIRCUIT_TEXT_OFFSET];
        for s in text::strokes(&label, at, CIRCUIT_TEXT_MM, Align::Left) {
            out.push(Item {
                text: None,
                object_id: c.id,
                level_id: level.id,
                category: "circuit_mark".into(),
                version: fingerprint(&s),
                shape: Shape::Polyline(s),
                layers: Vec::new(),
                stroke: true,
            });
        }
        out.push(text::anchor_item(
            level.id,
            c.id,
            &label,
            text::anchor_points(&label, at, CIRCUIT_TEXT_MM, Align::Left),
        ));
    }
    out
}
