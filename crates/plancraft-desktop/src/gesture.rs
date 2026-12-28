//! Moteur de gestes des outils (S24.1) : un seul moteur pour le bureau et le navigateur,
//! piloté par le geste que chaque outil déclare au registre (`ToolSpec.gesture`).
//!
//! Le moteur ne connaît aucun outil : il reçoit pointeur et clavier en millimètres du projet,
//! garde les points saisis et rend, quand le geste aboutit, les champs d'entrée de la commande
//! que le geste remplit (`fills`, lus dans le schéma de la commande). L'application complète
//! l'entrée (document, niveau, objets visés), appelle la commande une fois (INV-3) et confirme
//! par [`GestureTool::done`] ; si la commande échoue, le geste reste en cours (REQ-16).

use plancraft_commands::tools::Gesture;
use plancraft_model::snap::SnapSettings;
use plancraft_model::{LengthUnit, ProjectId, Wall, WallSide, WallType};
use plancraft_render::scene::Point;
use plancraft_render::snap::{GuideLine, SnapInput, SnapKind};
use plancraft_render::tools::{parse_length, snap, SnapTarget};
use serde_json::{json, Map, Value};

/// Objet hôte visé par un clic (geste `host`) : identifiant et position le long de l'hôte, en
/// mm depuis son départ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostHit {
    pub id: ProjectId,
    pub offset: f64,
    /// Face nommée de l'hôte `face` (S24.14) : `left`, `right`, `floor`… ; absente : l'objet
    /// entier.
    pub face: Option<&'static str>,
}

/// Évènement passé au moteur, en coordonnées du projet (mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Move(Point),
    /// Clic principal ; l'hôte sous le clic, de la catégorie attendue, pour le geste `host`.
    Click(Point, Option<HostHit>),
    /// Caractère d'une longueur tapée.
    Char(char),
    Backspace,
    Enter,
    Escape,
}

/// Résultat d'un évènement.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Le geste continue.
    Pending,
    /// Le geste aboutit : champs remplis, à fusionner dans l'entrée de la commande.
    Call(Map<String, Value>),
    /// Le geste est abandonné (Échap), sans appel.
    Cancelled,
    /// Refus sans appel, clé de traduction du message (`gesture-host-missing`,
    /// `gesture-polygon-invalid`, `material-brush-no-face`).
    Refused(&'static str),
}

/// Outil conduit par son geste.
#[derive(Debug, Clone)]
pub struct GestureTool {
    pub id: &'static str,
    pub command: &'static str,
    pub gesture: Gesture,
    /// Catégorie de l'hôte du geste `host`.
    pub host: Option<&'static str>,
    /// Champs remplis par le geste (bloc `tools` de `command.list`).
    pub fills: Vec<String>,
    /// Paramètres de la barre de commande (S14.10).
    pub params: Map<String, Value>,
    /// Unité des longueurs tapées sans unité.
    pub unit: LengthUnit,
    /// Coordonnées d'un point dans l'entrée de la commande : 2 (`[x, y]`) ou 3 (`[x, y, z]`,
    /// z = 0 : sur le plancher), lu dans le schéma.
    pub dims: usize,
    pub snap_targets: Vec<SnapTarget>,
    pub snap_tolerance: f64,
    /// Réglages d'accrochage du projet (S24.18) ; `None` : accrochage historique.
    pub snap_settings: Option<SnapSettings>,
    /// Point donné par le repère clavier : il tombe où on l'a mené, sans angle imposé.
    pub free_angle: bool,
    /// Repères de construction du niveau (S24.18).
    pub guides: Vec<GuideLine>,
    /// Alt maintenu : accrochages suspendus (S24.18/REQ-07).
    pub suspended: bool,
    /// Mode d'accroche du dernier point (S24.18/REQ-04).
    snapped: Option<SnapKind>,
    /// Distance (mm) sous laquelle un clic sur le premier point ferme un contour, ou un clic sur
    /// le dernier point termine une polyligne (double-clic).
    pub close_tolerance: f64,
    /// Champ rempli par une longueur tapée avant le clic d'un geste `point` (S24.8/REQ-04 :
    /// hauteur de pose d'un appareil mural, suspension au plafond).
    pub typed_field: Option<&'static str>,
    /// Longueur réelle tapée après les deux points d'un segment (`distance_mm`, mise à l'échelle
    /// d'un fond de plan) : le geste attend la valeur puis Entrée avant d'appeler la commande.
    pub measured_field: Option<&'static str>,
    /// Rotation de l'objet posé (touche R, S24.9/REQ-03), en degrés.
    pub rotation_deg: f64,
    /// Réglages propres à l'outil, hors entrée de la commande (pente et hauteur de départ de
    /// l'outil Réseau, S24.9/REQ-07).
    pub extra: Map<String, Value>,
    points: Vec<Point>,
    cursor: Point,
    typed: String,
    /// Le dernier appel rendu attend sa confirmation (`done`).
    pending: bool,
}

impl GestureTool {
    pub fn new(
        id: &'static str,
        command: &'static str,
        gesture: Gesture,
        mut fills: Vec<String>,
    ) -> Self {
        // Une façade se désigne par son mur, l'endroit cliqué n'y compte pas.
        if id == "facade" {
            fills.retain(|f| f != "wall_offset");
        }
        Self {
            id,
            command,
            gesture,
            host: None,
            fills,
            params: Map::new(),
            unit: LengthUnit::Millimeter,
            dims: 2,
            snap_targets: Vec::new(),
            snap_tolerance: 50.0,
            snap_settings: None,
            free_angle: false,
            guides: Vec::new(),
            suspended: false,
            snapped: None,
            close_tolerance: 50.0,
            typed_field: None,
            measured_field: None,
            rotation_deg: 0.0,
            extra: Map::new(),
            points: Vec::new(),
            cursor: [0.0, 0.0],
            typed: String::new(),
            pending: false,
        }
    }

    /// Points saisis du geste en cours.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Une valeur tapée avant le clic remplit [`Self::typed_field`] (geste `point`).
    pub fn takes_value(&self) -> bool {
        self.gesture == Gesture::Point && self.typed_field.is_some()
    }

    /// Longueur en cours de saisie.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Le clic choisit aussi le côté du mur (doublage, élévation).
    pub fn reads_side(&self) -> bool {
        self.gesture == Gesture::Host && self.fills.iter().any(|f| f == "side")
    }

    /// Clé de l'indication de la barre de commande : `gesture-hint-point`, `-host`, `-next`,
    /// `-close`.
    pub fn hint(&self) -> &'static str {
        if self.measured_field.is_some() {
            return match self.points.len() {
                0 => "gesture-hint-scale-start",
                1 => "gesture-hint-scale-end",
                _ => "gesture-hint-scale-length",
            };
        }
        match self.gesture {
            Gesture::Host if self.command == "lining.create" => "gesture-hint-side",
            // La façade se montre toujours de dehors : le côté cliqué ne compte pas.
            Gesture::Host if self.reads_side() && self.id != "facade" => "gesture-hint-elevation",
            Gesture::Host if self.host == Some("room") => "gesture-hint-room",
            Gesture::Host => "gesture-hint-host",
            Gesture::Point | Gesture::Apply => "gesture-hint-point",
            Gesture::Polygon if self.points.len() >= 3 => "gesture-hint-close",
            _ if self.points.is_empty() => "gesture-hint-point",
            _ => "gesture-hint-next",
        }
    }

    /// L'appel rendu a réussi : le geste repart de zéro (REQ-15).
    pub fn done(&mut self) {
        self.points.clear();
        self.typed.clear();
        self.pending = false;
    }

    /// Aperçu (REQ-12) : points saisis puis prochain point ; le rectangle est montré entier.
    pub fn preview(&self) -> Vec<Point> {
        if self.measured_field.is_some() && self.points.len() == 2 {
            return self.points.clone();
        }
        let Some(next) = self.next_point() else {
            return Vec::new();
        };
        if self.gesture == Gesture::Rectangle {
            let mut r = rectangle(self.points[0], next);
            r.push(r[0]);
            return r;
        }
        let mut v = self.points.clone();
        v.push(next);
        v
    }

    /// Longueur du segment en cours (mm), affichée pendant le geste (REQ-12).
    pub fn current_length(&self) -> Option<f64> {
        // La longueur à l'échelle provisoire n'aide personne.
        if self.measured_field.is_some() {
            return None;
        }
        let last = *self.points.last()?;
        let next = self.next_point()?;
        Some(dist(last, next))
    }

    /// Mode d'accroche du curseur (S24.18/REQ-04).
    pub fn snapped(&self) -> Option<SnapKind> {
        self.snapped
    }

    /// Curseur accroché.
    pub fn cursor(&self) -> Point {
        self.cursor
    }

    /// Accroche `p` : moteur réglable (S24.18) si le projet a fourni ses réglages, sinon
    /// accrochage historique.
    fn snap(&mut self, p: Point) -> Point {
        let Some(settings) = &self.snap_settings else {
            if self.suspended {
                self.snapped = None;
                return p;
            }
            self.snapped = None;
            return snap(p, &self.snap_targets, self.snap_tolerance);
        };
        let mut settings = settings.clone();
        settings.modes.angle &= !self.free_angle;
        let out = plancraft_render::snap::snap(
            p,
            &SnapInput {
                settings: &settings,
                targets: &self.snap_targets,
                guides: &self.guides,
                tolerance: self.snap_tolerance,
                origin: self.points.last().copied(),
                suspended: self.suspended,
            },
        );
        self.snapped = out.kind;
        out.point
    }

    /// Traite un évènement.
    pub fn handle(&mut self, input: Input) -> Step {
        if self.pending {
            // Appel précédent refusé par la commande : le geste reprend là où il était. Un geste
            // d'un seul point repart de zéro : le clic suivant donne un autre point.
            self.pending = false;
            if self.gesture == Gesture::Point {
                self.points.clear();
            }
        }
        match input {
            Input::Move(p) => {
                self.cursor = self.snap(p);
                Step::Pending
            }
            // Les deux bouts sont donnés : la longueur se tape, un clic de plus déplace le second.
            Input::Click(p, _) if self.measured_field.is_some() => {
                self.cursor = self.snap(p);
                self.points.truncate(1);
                self.points.push(self.cursor);
                match self.points.len() {
                    2 => self.measure(),
                    _ => Step::Pending,
                }
            }
            Input::Click(p, host) => {
                let p = self.snap(p);
                self.cursor = p;
                let typed = std::mem::take(&mut self.typed);
                let step = self.click(p, host);
                match (step, self.typed_field) {
                    (Step::Call(mut m), Some(field)) if self.gesture == Gesture::Point => {
                        if let Some(v) = parse_length(&typed, self.unit) {
                            m.insert(field.to_owned(), json!(round(v)));
                        }
                        Step::Call(m)
                    }
                    (step, _) => step,
                }
            }
            Input::Char(c) if self.measured_field.is_some() => {
                if self.points.len() == 2 {
                    self.typed.push(c);
                }
                Step::Pending
            }
            Input::Char(c) => {
                // Geste `host` : distance tapée le long de l'hôte (S24.4/REQ-04).
                if self.takes_value()
                    || self.gesture == Gesture::Host
                    || (!self.points.is_empty() && self.gesture.draws())
                {
                    self.typed.push(c);
                }
                Step::Pending
            }
            Input::Backspace => {
                // REQ-14 : d'abord la saisie, puis le dernier point.
                if self.typed.pop().is_none() {
                    self.points.pop();
                }
                Step::Pending
            }
            Input::Enter if self.measured_field.is_some() => self.measure(),
            Input::Enter => {
                if let Some(next) = self.typed_point() {
                    self.typed.clear();
                    return self.add(next);
                }
                match self.gesture {
                    Gesture::Polyline => self.finish(),
                    Gesture::Polygon => self.close(),
                    _ => Step::Pending,
                }
            }
            Input::Escape => {
                // REQ-13 : abandon, sans appel.
                self.points.clear();
                self.typed.clear();
                Step::Cancelled
            }
        }
    }

    /// Segment mesuré : aboutit avec ses deux bouts et sa longueur réelle, tapée ou donnée dans
    /// la barre.
    fn measure(&mut self) -> Step {
        let Some(field) = self.measured_field.filter(|_| self.points.len() == 2) else {
            return Step::Pending;
        };
        let typed = parse_length(&self.typed, self.unit).filter(|v| *v > 0.0);
        if typed.is_none() && !self.params.contains_key(field) {
            return Step::Pending;
        }
        let step = self.call(self.points.clone(), None);
        match (step, typed) {
            (Step::Call(mut m), Some(v)) => {
                m.insert(field.to_owned(), json!(round(v)));
                Step::Call(m)
            }
            (step, _) => step,
        }
    }

    fn click(&mut self, p: Point, host: Option<HostHit>) -> Step {
        match self.gesture {
            Gesture::Host => match host {
                Some(h) => self.call(vec![p], Some(h)),
                // S24.14/REQ-04 : pinceau ou pipette hors de toute face.
                None if self.host == Some("face") => Step::Refused("material-brush-no-face"),
                None if self.host == Some("room") => Step::Refused("gesture-room-missing"),
                None => Step::Refused("gesture-host-missing"),
            },
            Gesture::Polygon
                if !self.points.is_empty() && dist(p, self.points[0]) <= self.close_tolerance =>
            {
                self.close()
            }
            Gesture::Polyline
                if self.points.len() >= 2
                    && dist(p, *self.points.last().expect("point")) <= self.close_tolerance =>
            {
                // Double-clic : second clic sur le dernier point.
                self.finish()
            }
            _ => self.add(p),
        }
    }

    /// Ajoute un point ; le geste aboutit quand il a ses points (point, segment, rectangle).
    fn add(&mut self, p: Point) -> Step {
        self.points.push(p);
        let needed = match self.gesture {
            Gesture::Point => 1,
            Gesture::Segment | Gesture::Rectangle => 2,
            _ => usize::MAX,
        };
        if self.points.len() >= needed {
            let points = self.points.clone();
            return match self.gesture {
                Gesture::Rectangle => self.call(rectangle(points[0], points[1]), None),
                _ => self.call(points, None),
            };
        }
        Step::Pending
    }

    fn finish(&mut self) -> Step {
        if self.points.len() < 2 {
            return Step::Pending;
        }
        self.call(self.points.clone(), None)
    }

    /// Ferme le contour (REQ-08) : au moins 3 sommets, sans recoupement (REQ-09).
    fn close(&mut self) -> Step {
        if !valid_polygon(&self.points) {
            return Step::Refused("gesture-polygon-invalid");
        }
        let mut ring = self.points.clone();
        if signed_area(&ring) < 0.0 {
            ring.reverse();
        }
        self.call(ring, None)
    }

    fn call(&mut self, points: Vec<Point>, host: Option<HostHit>) -> Step {
        self.pending = true;
        let points: Vec<Vec<f64>> = points
            .iter()
            .map(|p| {
                let mut v = p.to_vec();
                v.resize(self.dims.max(2), 0.0);
                v
            })
            .collect();
        Step::Call(fill(&self.fills, self.gesture, &points, host))
    }

    fn next_point(&self) -> Option<Point> {
        self.points.last()?;
        Some(self.typed_point().unwrap_or(self.cursor))
    }

    /// REQ-11 : point à la longueur tapée, dans la direction du curseur depuis le dernier point.
    fn typed_point(&self) -> Option<Point> {
        let last = *self.points.last()?;
        let len = parse_length(&self.typed, self.unit)?;
        let (dx, dy) = (self.cursor[0] - last[0], self.cursor[1] - last[1]);
        let d = dx.hypot(dy);
        let (ux, uy) = if d < 1e-9 {
            (1.0, 0.0)
        } else {
            (dx / d, dy / d)
        };
        Some([last[0] + ux * len, last[1] + uy * len])
    }
}

/// Côté du mur sous le point `p` (S24.14) : `left` ou `right`, de part et d'autre du milieu du
/// corps, doublages compris, et non de la ligne tracée (mur aligné sur une face).
pub fn wall_face(w: &Wall, types: &[WallType], p: Point) -> &'static str {
    use plancraft_commands::material::lining_depth;
    let f = plancraft_geom::WallFrame::of(w, types);
    let o = (p[0] - f.origin[0]) * f.n[0] + (p[1] - f.origin[1]) * f.n[1];
    let hi = f.hi + lining_depth(w, WallSide::Left);
    let lo = f.lo - lining_depth(w, WallSide::Right);
    if o >= (hi + lo) / 2.0 {
        "left"
    } else {
        "right"
    }
}

/// Champs d'entrée remplis par le geste, d'après les noms lus dans le schéma (`fills`).
pub fn fill(
    fills: &[String],
    gesture: Gesture,
    points: &[Vec<f64>],
    host: Option<HostHit>,
) -> Map<String, Value> {
    let mut out = Map::new();
    let names: Vec<&str> = fills.iter().map(String::as_str).collect();
    match (gesture, names.as_slice()) {
        (Gesture::Host, ["target"]) => {
            if let Some(h) = host {
                let target = match h.face {
                    Some(face) => json!({ "kind": "face", "id": h.id, "face": face }),
                    None => json!({ "kind": "object", "id": h.id }),
                };
                out.insert("target".into(), target);
            }
        }
        (Gesture::Host, ["object_id", "face"]) => {
            if let Some(h) = host {
                out.insert("object_id".into(), json!(h.id));
                if let Some(face) = h.face {
                    out.insert("face".into(), json!(face));
                }
            }
        }
        (Gesture::Host, [ids]) if ids.ends_with("_ids") => {
            if let Some(h) = host {
                out.insert((*ids).to_owned(), json!([h.id]));
            }
        }
        (Gesture::Host, [id]) => {
            if let Some(h) = host {
                out.insert((*id).to_owned(), json!(h.id));
            }
        }
        (Gesture::Host, [id, "side"]) => {
            if let Some(h) = host {
                out.insert((*id).to_owned(), json!(h.id));
                if let Some(face) = h.face {
                    out.insert("side".into(), json!(face));
                }
            }
        }
        (Gesture::Host, [id, "side", offset]) => {
            if let Some(h) = host {
                out.insert((*id).to_owned(), json!(h.id));
                if let Some(face) = h.face {
                    out.insert("side".into(), json!(face));
                }
                out.insert((*offset).to_owned(), json!(round(h.offset)));
            }
        }
        // Hôte composé et point cliqué (S24.20) : `host: {wall_id}`, `position`.
        (Gesture::Host, [id, "position"]) if id.starts_with("host.") => {
            if let (Some(h), Some(p)) = (host, points.first()) {
                let id = id.trim_start_matches("host.");
                out.insert("host".into(), json!({ id: h.id }));
                out.insert("position".into(), json!(p));
            }
        }
        (Gesture::Host, [id, offset]) => {
            if let Some(h) = host {
                out.insert((*id).to_owned(), json!(h.id));
                out.insert((*offset).to_owned(), json!(round(h.offset)));
            }
        }
        (Gesture::Point, [f]) => {
            if let Some(p) = points.first() {
                out.insert((*f).to_owned(), json!(p));
            }
        }
        (Gesture::Segment, ["start", "end"]) if points.len() >= 2 => {
            out.insert("start".into(), json!(points[0]));
            out.insert("end".into(), json!(points[1]));
        }
        (Gesture::Segment, ["origin", "direction_deg"]) if points.len() >= 2 => {
            let (a, b) = (&points[0], &points[1]);
            let deg = (b[1] - a[1])
                .atan2(b[0] - a[0])
                .to_degrees()
                .rem_euclid(360.0);
            out.insert("origin".into(), json!(a));
            out.insert("direction_deg".into(), json!(round(deg)));
        }
        // Pas d'un réseau (S24.17) : le vecteur du premier point au second.
        (Gesture::Segment, ["step"]) if points.len() >= 2 => {
            let (a, b) = (&points[0], &points[1]);
            out.insert(
                "step".into(),
                json!([round(b[0] - a[0]), round(b[1] - a[1])]),
            );
        }
        (_, [f]) => {
            out.insert((*f).to_owned(), json!(points));
        }
        _ => {}
    }
    out
}

/// Sommets d'un rectangle de coins opposés `a` et `b`, dans l'ordre trigonométrique (REQ-10).
pub fn rectangle(a: Point, b: Point) -> Vec<Point> {
    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// Contour fermable : au moins 3 sommets, aire non nulle, aucune arête qui en recoupe une
/// autre non voisine (REQ-09).
pub fn valid_polygon(points: &[Point]) -> bool {
    let n = points.len();
    if n < 3 || signed_area(points).abs() < 1e-6 {
        return false;
    }
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        for j in i + 1..n {
            // Arêtes voisines : elles partagent un sommet.
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (c, d) = (points[j], points[(j + 1) % n]);
            if segments_cross(a, b, c, d) {
                return false;
            }
        }
    }
    true
}

/// Aire signée (positive dans le sens trigonométrique).
pub fn signed_area(p: &[Point]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

fn segments_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let o = |p: Point, q: Point, r: Point| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2) = (o(c, d, a), o(c, d, b));
    let (d3, d4) = (o(a, b, c), o(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    // Points alignés et superposés.
    let on = |p: Point, q: Point, r: Point| {
        r[0] >= p[0].min(q[0]) - 1e-9
            && r[0] <= p[0].max(q[0]) + 1e-9
            && r[1] >= p[1].min(q[1]) - 1e-9
            && r[1] <= p[1].max(q[1]) + 1e-9
    };
    (d1.abs() < 1e-9 && on(c, d, a))
        || (d2.abs() < 1e-9 && on(c, d, b))
        || (d3.abs() < 1e-9 && on(a, b, c))
        || (d4.abs() < 1e-9 && on(a, b, d))
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Arrondi au centième de mm : évite les fractions de calcul dans l'historique.
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(gesture: Gesture, fills: &[&str]) -> GestureTool {
        let mut t = GestureTool::new(
            "t",
            "c",
            gesture,
            fills.iter().map(|f| (*f).to_owned()).collect(),
        );
        t.snap_tolerance = 0.0;
        t.close_tolerance = 10.0;
        t
    }

    #[test]
    fn rectangle_trigonometrique() {
        let mut t = tool(Gesture::Rectangle, &["polygon"]);
        assert_eq!(
            t.handle(Input::Click([3000.0, 2000.0], None)),
            Step::Pending
        );
        let Step::Call(m) = t.handle(Input::Click([0.0, 0.0], None)) else {
            panic!("appel")
        };
        assert_eq!(
            m["polygon"],
            json!([[0.0, 0.0], [3000.0, 0.0], [3000.0, 2000.0], [0.0, 2000.0]])
        );
    }

    #[test]
    fn hauteur_tapee_avant_le_clic() {
        let mut t = tool(Gesture::Point, &["point"]);
        t.typed_field = Some("height");
        for c in "1100".chars() {
            assert_eq!(t.handle(Input::Char(c)), Step::Pending);
        }
        let Step::Call(m) = t.handle(Input::Click([10.0, 20.0], None)) else {
            panic!("appel")
        };
        assert_eq!(m["height"], json!(1100.0));
        assert_eq!(m["point"], json!([10.0, 20.0]));
        assert_eq!(t.typed(), "");
    }

    #[test]
    fn longueur_tapee_apres_les_deux_points() {
        let mut t = tool(Gesture::Segment, &["start", "end"]);
        t.measured_field = Some("distance_mm");
        assert_eq!(t.hint(), "gesture-hint-scale-start");
        t.handle(Input::Char('9'));
        assert_eq!(t.typed(), "", "rien à taper avant les points");
        assert_eq!(t.handle(Input::Click([0.0, 0.0], None)), Step::Pending);
        assert_eq!(t.handle(Input::Click([900.0, 5.0], None)), Step::Pending);
        // Un clic de plus corrige le second bout.
        assert_eq!(t.handle(Input::Click([1000.0, 0.0], None)), Step::Pending);
        assert_eq!(t.handle(Input::Enter), Step::Pending);
        for c in "5000".chars() {
            t.handle(Input::Char(c));
        }
        let Step::Call(m) = t.handle(Input::Enter) else {
            panic!("appel")
        };
        assert_eq!(
            Value::Object(m),
            json!({ "start": [0.0, 0.0], "end": [1000.0, 0.0], "distance_mm": 5000.0 })
        );
    }

    #[test]
    fn contour_en_huit_refuse() {
        let pts = [[0.0, 0.0], [100.0, 100.0], [100.0, 0.0], [0.0, 100.0]];
        assert!(!valid_polygon(&pts));
        assert!(valid_polygon(&[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]]));
    }
}
