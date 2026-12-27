//! Traduction du modèle en scène de vue plan : pièces (S05.1), murs (S03.1), doublages (S03.3),
//! portes et fenêtres (S03.4, S03.5), trémies (S04.2), escaliers (S04.3), repères d'élévations
//! (S06.3) et de coupes (S06.4), terrain (S20.1), appareils électriques (S08.1), toitures
//! (S15.1).

use plancraft_geom::WallFrame;
use plancraft_model::{
    HingeSide, Opening, OpeningKind, PipeNetwork, Project, ProjectId, RoomState, ShutterBox,
    WallSide,
};

use crate::scene::{Item, Layer, Point, Scene, Shape};

/// Scène de tous les niveaux du projet : pour chaque niveau, les morceaux de murs (remplis, sans
/// contour), les doublages (contour tracé), puis le contour d'ensemble des murs raccordés (identifiant nul, non sélectionnable).
pub fn plan_scene(p: &Project) -> Scene {
    let mut items = Vec::new();
    // Seuil de hauteur des surfaces (S04.4/REQ-08), pris dans le référentiel de règles ; sans
    // règle pour le pays, pas de ligne.
    let threshold = plancraft_commands::ceiling::threshold(p).ok().map(|t| t.0);
    for level in &p.levels {
        // Pièces (S05.1) en premier, sous les murs : fond clair, alerte si non fermée.
        for room in &level.rooms {
            let Some(outer) = room.polygon.first() else {
                continue;
            };
            items.push(Item {
                text: None,
                object_id: room.id,
                level_id: level.id,
                category: match room.state {
                    RoomState::Closed => "room",
                    RoomState::NotClosed => "room_not_closed",
                }
                .into(),
                version: fingerprint(outer),
                shape: Shape::Polygon(outer.clone()),
                layers: Vec::new(),
                stroke: false,
            });
        }
        // Ligne de seuil des plafonds rampants (S04.4/REQ-08), au-dessus du fond des pièces.
        if let Some(t) = threshold {
            let flat = plancraft_model::clear_height(level, &p.levels);
            for room in level.rooms.iter().filter(|r| r.ceiling.is_some()) {
                for seg in plancraft_geom::ceiling::threshold_lines(
                    &room.polygon,
                    room.ceiling.as_ref(),
                    flat,
                    t,
                ) {
                    items.push(Item {
                        text: None,
                        object_id: room.id,
                        level_id: level.id,
                        category: "height_threshold".into(),
                        version: fingerprint(&seg),
                        shape: Shape::Polyline(seg.to_vec()),
                        layers: Vec::new(),
                        stroke: true,
                    });
                }
            }
        }
        let geom = plancraft_geom::level_walls_typed(&level.walls, &p.wall_types);
        for ((wall, pieces), layers) in level.walls.iter().zip(&geom.pieces).zip(&geom.layers) {
            // Couches hachurées selon leur matériau (S03.2) ; un mur simple n'a pas de hachure.
            let hatched = hatched_layers(layers);
            // Empreinte des couches : un type modifié refait le pavage même à contour égal.
            let layers_fp = layers_fingerprint(&hatched);
            let last = pieces.len().saturating_sub(1);
            for (k, piece) in pieces.iter().enumerate() {
                items.push(Item {
                    text: None,
                    object_id: wall.id,
                    level_id: level.id,
                    category: "wall".into(),
                    version: fingerprint(piece) ^ layers_fp,
                    shape: Shape::Polygon(piece.clone()),
                    // Les couches (elles couvrent tous les morceaux) vont avec le dernier : le fond des suivants couvrirait les hachures.
                    layers: if k == last {
                        hatched.clone()
                    } else {
                        Vec::new()
                    },
                    stroke: false,
                });
            }
        }
        // Doublages (S03.3) : contour tracé, isolant hachuré ; ils suivent leur mur hôte.
        if level.walls.iter().any(|w| !w.linings.is_empty()) {
            for s in plancraft_geom::level_linings(&level.walls, &p.wall_types, &geom, &[]) {
                let lining = &level.walls[s.wall].linings[s.lining];
                let hatched = hatched_layers(&s.layers);
                let layers_fp = layers_fingerprint(&hatched);
                let last = s.polygons.len().saturating_sub(1);
                for (k, piece) in s.polygons.iter().enumerate() {
                    items.push(Item {
                        text: None,
                        object_id: lining.id,
                        level_id: level.id,
                        category: "lining".into(),
                        version: fingerprint(piece) ^ layers_fp,
                        shape: Shape::Polygon(piece.clone()),
                        // Avec le dernier morceau : le fond des suivants couvrirait les hachures.
                        layers: if k == last {
                            hatched.clone()
                        } else {
                            Vec::new()
                        },
                        stroke: true,
                    });
                }
            }
        }
        // Portes (S03.4) : vantail et débattement, panneau coulissant, logement de galandage.
        for w in &level.walls {
            if w.openings.is_empty() {
                continue;
            }
            let f = WallFrame::of(w, &p.wall_types);
            for o in &w.openings {
                for (shape, category) in door_symbol(&f, o) {
                    items.push(Item {
                        text: None,
                        object_id: o.id,
                        level_id: level.id,
                        category: category.into(),
                        version: fingerprint(shape.points()),
                        shape,
                        layers: Vec::new(),
                        stroke: true,
                    });
                }
            }
        }
        // Calepinages (S04.5/REQ-04) : contour de chaque élément posé, joints compris.
        for l in &level.floor_layouts {
            let Some((l, room)) = plancraft_commands::floor_layout::of_room(level, l.room_id)
            else {
                continue;
            };
            for piece in plancraft_commands::floor_layout::pieces(l, room) {
                for ring in piece.region {
                    items.push(Item {
                        text: None,
                        object_id: l.id,
                        level_id: level.id,
                        category: "floor_layout".into(),
                        version: fingerprint(&ring),
                        shape: Shape::Polygon(ring),
                        layers: Vec::new(),
                        stroke: true,
                    });
                }
            }
        }
        // Trémies (S04.2) : contour fermé et croix sur leur niveau, garde-corps sur les côtés
        // protégés ; en pointillé sur le niveau juste en dessous (REQ-06).
        for o in &level.slab_openings {
            for (shape, category) in opening_symbol(&o.polygon) {
                items.push(Item {
                    text: None,
                    object_id: o.id,
                    level_id: level.id,
                    category: category.into(),
                    version: fingerprint(shape.points()),
                    shape,
                    layers: Vec::new(),
                    stroke: true,
                });
            }
            if let Some(g) = &o.guard {
                let n = o.polygon.len();
                for &s in g.sides.iter().filter(|s| **s < n) {
                    let seg = vec![o.polygon[s], o.polygon[(s + 1) % n]];
                    items.push(Item {
                        text: None,
                        object_id: o.id,
                        level_id: level.id,
                        category: "guardrail".into(),
                        version: fingerprint(&seg),
                        shape: Shape::Polyline(seg),
                        layers: Vec::new(),
                        stroke: true,
                    });
                }
            }
        }
        // Faux plafonds et coffrages (S04.6/REQ-05) : au-dessus du plan de coupe, en trait
        // interrompu.
        for d in &level.drop_ceilings {
            for ring in plancraft_geom::dropceiling::polygon_of(level, d) {
                let shape = Shape::Polygon(ring.clone());
                items.push(Item {
                    text: None,
                    object_id: d.id,
                    level_id: level.id,
                    category: "hidden".into(),
                    version: fingerprint(shape.points()),
                    shape,
                    layers: Vec::new(),
                    stroke: true,
                });
            }
        }
        for b in &level.boxings {
            for band in plancraft_geom::dropceiling::boxing_bands(b) {
                let shape = Shape::Polygon(band);
                items.push(Item {
                    text: None,
                    object_id: b.id,
                    level_id: level.id,
                    category: "hidden".into(),
                    version: fingerprint(shape.points()),
                    shape,
                    layers: Vec::new(),
                    stroke: true,
                });
            }
        }
        // Garde-corps, rampes et clôtures (S03.8) : tracé en trait de garde-corps.
        for r in &level.railings {
            items.push(Item {
                text: None,
                object_id: r.id,
                level_id: level.id,
                category: "guardrail".into(),
                version: fingerprint(&r.points),
                shape: Shape::Polyline(r.points.clone()),
                layers: Vec::new(),
                stroke: true,
            });
        }
        // Escaliers (S04.3/REQ-11) : emprise, nez de marche (en pointillé au-delà de la ligne de
        // coupe), ligne de foulée et flèche de montée.
        for st in &level.stairs {
            let Ok(c) = plancraft_commands::stair::compute(p, level, st) else {
                continue;
            };
            for (shape, category) in stair_symbol(&c) {
                items.push(Item {
                    text: None,
                    object_id: st.id,
                    level_id: level.id,
                    category: category.into(),
                    version: fingerprint(shape.points()),
                    shape,
                    layers: Vec::new(),
                    stroke: true,
                });
            }
        }
        // Objets de bibliothèque (S14.4/REQ-04), sous les symboles électriques.
        items.extend(crate::object::items(level));
        // Meubles de cuisine (S10.1).
        items.extend(crate::kitchen::items(level));
        // Plans de travail, découpes et crédences (S10.2), par-dessus les meubles bas.
        items.extend(crate::kitchen::worktop_items(level, &p.wall_types));
        // Électroménager (S10.3).
        items.extend(crate::kitchen::appliance_items(level));
        // Réseaux de plomberie (S09.2/REQ-09) : un trait par réseau (eau froide, eau chaude,
        // évacuation), au-dessus des appareils sanitaires.
        for x in &level.pipes {
            let line: Vec<Point> = x.points.iter().map(|q| [q[0], q[1]]).collect();
            let category = match x.network {
                PipeNetwork::Cold => "pipe_cold",
                PipeNetwork::Hot => "pipe_hot",
                PipeNetwork::Waste => "pipe_waste",
            };
            items.push(Item {
                text: None,
                object_id: x.id,
                level_id: level.id,
                category: category.into(),
                version: fingerprint(&line),
                shape: Shape::Polyline(line),
                layers: Vec::new(),
                stroke: true,
            });
        }
        // Appareils électriques (S08.1/REQ-07).
        items.extend(crate::elec::items(p, level));
        // Numéros de circuit près des appareils rattachés (S08.3/REQ-08).
        items.extend(crate::elec::circuit_marks(p, level));
        // Équipements de chauffage et de ventilation (S19.1/REQ-04).
        items.extend(crate::hvac::items(p, level));
        for upper in p
            .levels
            .iter()
            .filter(|u| u.id != level.id && (u.elevation - level.top()).abs() < 1e-6)
        {
            for o in &upper.slab_openings {
                let mut closed = o.polygon.clone();
                if let Some(first) = o.polygon.first() {
                    closed.push(*first);
                }
                items.push(Item {
                    text: None,
                    object_id: o.id,
                    level_id: level.id,
                    category: "hidden".into(),
                    version: fingerprint(&closed),
                    shape: Shape::Polyline(closed),
                    layers: Vec::new(),
                    stroke: true,
                });
            }
        }
        // Toitures (S15.1/REQ-07) : égouts, rives, faîtages, arêtiers, noues, lucarnes et
        // fenêtres de toit vus de dessus (catégorie `roof` : tiretée au-dessus de la coupe dans
        // les plans, en trait plein dans le style `toiture`).
        items.extend(roof_items(p, level));
        // Repères des élévations (S06.3/REQ-07).
        items.extend(crate::elevation::markers(p, level));
        // Repères des coupes (S06.4/REQ-07).
        items.extend(crate::section::markers(p, level));
        for ring in &geom.outline {
            let mut closed = ring.clone();
            if let Some(first) = ring.first() {
                closed.push(*first);
            }
            items.push(Item {
                text: None,
                object_id: ProjectId::nil(),
                level_id: level.id,
                category: "wall".into(),
                version: fingerprint(ring),
                shape: Shape::Polyline(closed),
                layers: Vec::new(),
                stroke: true,
            });
        }
        // Terrain (S20.1) : parcelle au rez-de-chaussée, flèche nord.
        let site = crate::site::items(p, level, &items);
        items.extend(site);
    }
    Scene {
        items,
        ..Default::default()
    }
}

/// Traits de toiture d'un niveau vus de dessus.
pub(crate) fn roof_items(p: &Project, level: &plancraft_model::Level) -> Vec<Item> {
    let mut out = Vec::new();
    for g in plancraft_geom::roof::level_roofs(p, level) {
        let mut push = |line: Vec<Point>| {
            out.push(Item {
                text: None,
                object_id: g.roof_id,
                level_id: level.id,
                category: "roof".into(),
                version: fingerprint(&line),
                shape: Shape::Polyline(line),
                layers: Vec::new(),
                stroke: true,
            });
        };
        for s in g.top_segments() {
            push(vec![[s.a[0], s.a[1]], [s.b[0], s.b[1]]]);
        }
        let rings = g
            .dormers
            .iter()
            .map(|d| &d.footprint)
            .chain(g.windows.iter().map(|w| &w.footprint));
        for ring in rings {
            let mut closed = ring.clone();
            if let Some(first) = ring.first() {
                closed.push(*first);
            }
            push(closed);
        }
        for [a, b] in g.windows.iter().flat_map(|w| w.symbol()) {
            push(vec![a, b]);
        }
        // Faîtage et arêtiers des lucarnes.
        for (_, [a, b]) in g.dormers.iter().flat_map(|d| &d.lines) {
            push(vec![[a[0], a[1]], [b[0], b[1]]]);
        }
        // Débord d'une normande (S15.11), garde-corps et baie d'une terrasse (S15.13).
        for line in g.dormers.iter().flat_map(|d| &d.symbol) {
            push(line.clone());
        }
    }
    out
}

/// Couches hachurées selon leur matériau ; les matériaux sans hachure sont omis.
fn hatched_layers(layers: &[plancraft_geom::LayerShape]) -> Vec<Layer> {
    layers
        .iter()
        .filter_map(|l| {
            let hatch = l.material_id.as_deref().and_then(hatch_family)?;
            Some(l.polygons.iter().map(move |poly| Layer {
                polygon: poly.clone(),
                material: hatch.to_owned(),
            }))
        })
        .flatten()
        .collect()
}

fn layers_fingerprint(hatched: &[Layer]) -> u64 {
    hatched.iter().fold(0u64, |h, l| {
        h.rotate_left(5) ^ fingerprint(&l.polygon) ^ fingerprint_str(&l.material)
    })
}

/// Épaisseur dessinée d'un vantail coulissant, en mm.
const PANEL: f64 = 40.0;

/// Profondeur dessinée d'un coffre de volet roulant, en mm.
const SHUTTER_BOX_DEPTH: f64 = 150.0;

/// Symbole de plan d'une porte ou d'une fenêtre : formes et catégorie de style (`opening`, ou
/// Hauteur conventionnelle du plan de coupe d'une vue en plan, au-dessus du pied de l'escalier
/// (convention de dessin, pas une règle).
const CUT_HEIGHT: f64 = 1000.0;
/// Longueur des branches de la flèche de montée, en mm.
const ARROW: f64 = 150.0;

/// Symbole d'un escalier : emprise, nez de marche jusqu'à la ligne de coupe puis en pointillé,
/// ligne de coupe en biais, ligne de foulée et flèche de montée.
fn stair_symbol(c: &plancraft_commands::stair::Computed) -> Vec<(Shape, &'static str)> {
    let l = &c.layout;
    let mut out = Vec::new();
    let mut outline = l.footprint.clone();
    if let Some(f) = l.footprint.first() {
        outline.push(*f);
    }
    out.push((Shape::Polyline(outline), "stair"));
    // Nez de marche `k` à la hauteur `k · h` au-dessus du pied (k = 0 : première contremarche).
    let cut = ((CUT_HEIGHT / c.riser_height).floor() as usize).min(l.nosings.len() - 1);
    for (k, n) in l.nosings.iter().enumerate() {
        out.push((
            Shape::Polyline(n.to_vec()),
            if k <= cut { "stair" } else { "hidden" },
        ));
    }
    if cut + 1 < l.nosings.len() {
        let (a, b) = (l.nosings[cut], l.nosings[cut + 1]);
        out.push((Shape::Polyline(vec![a[0], b[1]]), "stair"));
    }
    out.push((Shape::Polyline(l.walking_line.clone()), "stair"));
    if let [.., p, q] = l.walking_line[..] {
        let ang = (q[1] - p[1]).atan2(q[0] - p[0]);
        let head = |d: f64| {
            let t = ang + std::f64::consts::PI + d;
            [q[0] + ARROW * t.cos(), q[1] + ARROW * t.sin()]
        };
        out.push((Shape::Polyline(vec![head(0.5), q, head(-0.5)]), "stair"));
    }
    out
}

/// Symbole d'une trémie : contour fermé et croix de vide (sommet 0 vers n/2, sommet 1 vers
/// n/2 + 1).
fn opening_symbol(ring: &[Point]) -> Vec<(Shape, &'static str)> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let mut closed = ring.to_vec();
    closed.push(ring[0]);
    let mut out = vec![(Shape::Polyline(closed), "slab_opening")];
    out.push((Shape::Polyline(vec![ring[0], ring[n / 2]]), "slab_opening"));
    if n >= 4 {
        out.push((
            Shape::Polyline(vec![ring[1], ring[(n / 2 + 1) % n]]),
            "slab_opening",
        ));
    }
    out
}

/// `hidden` pour ce qui est caché : logement de galandage, coffre de volet).
pub fn door_symbol(f: &WallFrame, o: &Opening) -> Vec<(Shape, &'static str)> {
    let sgn = match o.opens_to {
        WallSide::Left => 1.0,
        WallSide::Right => -1.0,
    };
    // Une fenêtre s'ouvre depuis le bord de sa menuiserie tourné vers `opens_to`.
    let band = plancraft_geom::window_band(f, o);
    let face = match (band, o.opens_to) {
        (Some([_, o2]), WallSide::Left) => o2,
        (Some([o1, _]), WallSide::Right) => o1,
        (None, side) => f.face(side),
    };
    let (a, b) = (o.offset + o.frame, o.offset + o.width - o.frame);
    let leaf = o.leaf_width();
    let mut out = Vec::new();
    // Vantail battant : trait ouvert à angle droit depuis la paumelle, arc jusqu'au tableau
    // opposé (REQ-05 : rayon = largeur du vantail).
    let mut swing = |hinge: f64, towards: f64| {
        out.push((
            Shape::Polyline(vec![f.at(hinge, face), f.at(hinge, face + sgn * leaf)]),
            "opening",
        ));
        let arc: Vec<Point> = (0..=24)
            .map(|k| {
                let th = std::f64::consts::FRAC_PI_2 * f64::from(k) / 24.0;
                f.at(
                    hinge + towards * leaf * th.sin(),
                    face + sgn * leaf * th.cos(),
                )
            })
            .collect();
        out.push((Shape::Polyline(arc), "opening"));
    };
    match o.kind {
        OpeningKind::Swing | OpeningKind::Single | OpeningKind::TiltTurn => match o.hinge_side {
            HingeSide::Start => swing(a, 1.0),
            HingeSide::End => swing(b, -1.0),
        },
        OpeningKind::DoubleSwing | OpeningKind::Double | OpeningKind::FrenchDoor => {
            swing(a, 1.0);
            swing(b, -1.0);
        }
        // Ouverture libre (S03.6) : pas de menuiserie.
        OpeningKind::Sliding | OpeningKind::Fixed | OpeningKind::Free => {}
        OpeningKind::SlidingSurface => {
            // Panneau fermé devant la baie, débordant de part et d'autre, rail le long de la face.
            let lap = 40.0;
            out.push((
                Shape::Polygon(f.rect(
                    o.offset - lap,
                    o.offset + o.width + lap,
                    face + sgn * 10.0,
                    face + sgn * (10.0 + PANEL),
                )),
                "opening",
            ));
        }
        OpeningKind::Pocket => {
            let mid = (f.lo + f.hi) / 2.0;
            out.push((
                Shape::Polygon(f.rect(a, b, mid - PANEL / 2.0, mid + PANEL / 2.0)),
                "opening",
            ));
            if let Some([c, d]) = plancraft_geom::pocket_span(o) {
                let h = plancraft_geom::POCKET_DEPTH / 2.0;
                out.push((Shape::Polygon(f.rect(c, d, mid - h, mid + h)), "hidden"));
            }
        }
    }
    if let Some([o1, o2]) = band {
        window_extras(f, o, [o1, o2], &mut out);
    }
    out
}

/// Menuiserie, châssis, lignes d'allège et coffre de volet d'une fenêtre (S03.5/REQ-10).
fn window_extras(
    f: &WallFrame,
    o: &Opening,
    [o1, o2]: [f64; 2],
    out: &mut Vec<(Shape, &'static str)>,
) {
    let [s, e] = o.span();
    out.push((Shape::Polygon(f.rect(s, e, o1, o2)), "opening"));
    let mid = (o1 + o2) / 2.0;
    match o.kind {
        // Oscillo-battante : la corde du débattement en tirets marque la bascule.
        OpeningKind::TiltTurn => {
            let leaf = o.leaf_width();
            let sgn = if o.opens_to == WallSide::Left {
                1.0
            } else {
                -1.0
            };
            let edge = if o.opens_to == WallSide::Left { o2 } else { o1 };
            let (h, t) = match o.hinge_side {
                HingeSide::Start => (s + o.frame, 1.0),
                HingeSide::End => (e - o.frame, -1.0),
            };
            out.push((
                Shape::Polyline(vec![f.at(h, edge + sgn * leaf), f.at(h + t * leaf, edge)]),
                "hidden",
            ));
        }
        // Coulissante : deux châssis décalés qui se recouvrent au milieu.
        OpeningKind::Sliding => {
            let c = (s + e) / 2.0;
            let lap = 50.0;
            out.push((Shape::Polygon(f.rect(s, c + lap, o1, mid)), "opening"));
            out.push((Shape::Polygon(f.rect(c - lap, e, mid, o2)), "opening"));
        }
        // Fixe : un vitrage au milieu de la menuiserie, sans ouvrant.
        OpeningKind::Fixed => {
            out.push((Shape::Polyline(vec![f.at(s, mid), f.at(e, mid)]), "opening"));
        }
        _ => {}
    }
    // Lignes d'allège : l'appui reste visible sous le plan de coupe, de face à face.
    if o.sill > 0.0 {
        out.push((
            Shape::Polyline(vec![f.at(s, f.lo), f.at(e, f.lo)]),
            "opening",
        ));
        out.push((
            Shape::Polyline(vec![f.at(s, f.hi), f.at(e, f.hi)]),
            "opening",
        ));
    }
    if let Some(sh) = o.shutter {
        let (a, b) = match sh.box_side {
            ShutterBox::Inside => (f.hi, f.hi + SHUTTER_BOX_DEPTH),
            ShutterBox::Outside => (f.lo - SHUTTER_BOX_DEPTH, f.lo),
        };
        out.push((Shape::Polygon(f.rect(s, e, a, b)), "hidden"));
    }
}

pub(crate) fn fingerprint_str(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Famille de hachure d'un matériau de couche ; `None` sans hachure (plâtre, enduit, air).
pub(crate) fn hatch_family(material_id: &str) -> Option<&'static str> {
    plancraft_commands::walltype::material(material_id)?
        .hatch
        .as_deref()
}

/// Empreinte d'une forme (FNV-1a des coordonnées) : le pavage en cache est refait quand la
/// géométrie change, y compris par un raccord avec un mur voisin.
pub(crate) fn fingerprint(points: &[Point]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in points {
        for v in p {
            for b in v.to_bits().to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    h
}

// --- Toiture sélectionnée en vue plan (S15.5) ------------------------------------------------

/// Unité d'affichage des pentes de toiture (préférence `roof_slope_unit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SlopeUnit {
    /// Degrés (défaut en France).
    #[default]
    Degrees,
    /// Pourcentage (tangente × 100).
    Percent,
    /// Degrés, puis pourcentage : `35° (70 %)`.
    Both,
}

/// Catégorie du contour d'égout de la toiture sélectionnée (REQ-03).
pub const ROOF_SELECTED: &str = "roof_selected";
/// Catégorie des flèches et textes de pente (REQ-04).
pub const ROOF_SLOPE: &str = "roof_slope";
/// Longueur d'une flèche de pente, en mm.
const SLOPE_ARROW: f64 = 800.0;
/// Hauteur du texte de pente, en mm.
const SLOPE_TEXT: f64 = 180.0;

/// Texte d'une pente : `35°` ou `70 %`.
pub fn slope_text(deg: f64, unit: SlopeUnit) -> String {
    match unit {
        SlopeUnit::Degrees => format!("{}°", deg.round()),
        SlopeUnit::Both => format!(
            "{} ({})",
            slope_text(deg, SlopeUnit::Degrees),
            slope_text(deg, SlopeUnit::Percent)
        ),
        SlopeUnit::Percent => format!("{} %", (deg.to_radians().tan() * 100.0).round()),
    }
}

/// Surimpression de la toiture `roof_id` sélectionnée : contour d'égout (REQ-03), et sur chaque
/// pan une flèche descendante avec sa pente (REQ-04). Vide si la toiture n'est pas calculable.
pub fn roof_overlay(
    p: &Project,
    level: &plancraft_model::Level,
    roof_id: ProjectId,
    unit: SlopeUnit,
) -> Vec<Item> {
    let Some(g) = plancraft_geom::roof::level_roofs(p, level)
        .into_iter()
        .find(|g| g.roof_id == roof_id)
    else {
        return Vec::new();
    };
    let item = |category: &str, line: Vec<Point>| Item {
        text: None,
        object_id: roof_id,
        level_id: level.id,
        category: category.into(),
        version: fingerprint(&line),
        shape: Shape::Polyline(line),
        layers: Vec::new(),
        stroke: true,
    };
    let mut out = Vec::new();
    let mut contour = g.eave_outline();
    if let Some(first) = contour.first().copied() {
        contour.push(first);
        out.push(item(ROOF_SELECTED, contour));
    }
    out.extend(slope_items(&g, level.id, unit));
    out
}

/// Pente de chaque pan d'une toiture : flèche vers l'égout et valeur.
pub(crate) fn slope_items(
    g: &plancraft_geom::roof::RoofGeometry,
    level: ProjectId,
    unit: SlopeUnit,
) -> Vec<Item> {
    let roof_id = g.roof_id;
    let item = |category: &str, line: Vec<Point>| Item {
        text: None,
        object_id: roof_id,
        level_id: level,
        category: category.into(),
        version: fingerprint(&line),
        shape: Shape::Polyline(line),
        layers: Vec::new(),
        stroke: true,
    };
    let mut out = Vec::new();
    for pan in &g.pans {
        let (Some(c), d) = (g.pan_label_point(pan), pan.downhill()) else {
            continue;
        };
        if d == [0.0, 0.0] {
            continue;
        }
        let h = SLOPE_ARROW / 2.0;
        let (a, b) = (
            [c[0] - d[0] * h, c[1] - d[1] * h],
            [c[0] + d[0] * h, c[1] + d[1] * h],
        );
        out.push(item(ROOF_SLOPE, vec![a, b]));
        // Pointe : deux traits à 30° de part et d'autre de la flèche, vers le bas du pan.
        let k = SLOPE_ARROW / 5.0;
        let (cs, sn) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        for s in [1.0, -1.0] {
            let back = [-d[0] * cs - s * -d[1] * sn, -d[1] * cs + s * -d[0] * sn];
            out.push(item(
                ROOF_SLOPE,
                vec![b, [b[0] + back[0] * k, b[1] + back[1] * k]],
            ));
        }
        // Texte à côté de la flèche, sur la normale à gauche de la descente.
        let side = [-d[1], d[0]];
        let text = slope_text(pan.slope_deg, unit);
        let half = [
            crate::text::width(&text, SLOPE_TEXT) / 2.0,
            SLOPE_TEXT / 2.0,
        ];
        let off = SLOPE_TEXT * 0.8 + side[0].abs() * half[0] + side[1].abs() * half[1];
        let at = [c[0] + side[0] * off, c[1] + side[1] * off - half[1]];
        for line in crate::text::strokes(&text, at, SLOPE_TEXT, crate::text::Align::Center) {
            out.push(item(ROOF_SLOPE, line));
        }
        out.push(crate::text::anchor_item(
            level,
            roof_id,
            &text,
            crate::text::anchor_points(&text, at, SLOPE_TEXT, crate::text::Align::Center),
        ));
    }
    out
}

/// Style du plan de toiture (S15.1/REQ-07).
pub const ROOF_STYLE: &str = "toiture";

/// Pentes et sens d'écoulement de toutes les toitures, pour un plan de toiture.
pub fn roof_slopes(p: &Project) -> Vec<Item> {
    let mut out = Vec::new();
    for level in &p.levels {
        for g in plancraft_geom::roof::level_roofs(p, level) {
            out.extend(slope_items(&g, level.id, SlopeUnit::Both));
        }
    }
    out
}
