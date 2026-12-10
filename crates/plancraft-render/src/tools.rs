//! Outils de dessin de la vue plan, sans dépendance à une interface : l'application de bureau et
//! la version web leur passent souris et clavier, dessinent l'aperçu et exécutent la commande
//! rendue. Un outil n'écrit jamais dans le modèle : il produit un appel de commande (INV-2).

use plancraft_model::{LengthUnit, Project, ProjectId, WallAlignment};
use serde_json::{json, Value};

use crate::scene::Point;

/// Évènement d'entrée, en coordonnées du projet (mm).
#[derive(Debug, Clone, PartialEq)]
pub enum ToolEvent {
    /// Le curseur bouge.
    Move(Point),
    /// Clic principal.
    Click(Point),
    /// Caractère tapé (chiffres, séparateur décimal, unité).
    Char(char),
    /// Effacer le dernier caractère tapé.
    Backspace,
    Enter,
    Escape,
}

/// Appel de commande à exécuter par l'application (registre, historique, journal).
#[derive(Debug, Clone, PartialEq)]
pub struct CommandCall {
    pub command: &'static str,
    pub input: Value,
}

/// Cible d'accrochage (S01.8/REQ-05) : un point (extrémité, angle) ou un segment (face).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapTarget {
    Point(Point),
    Segment(Point, Point),
}

/// Point accroché : l'angle ou l'extrémité la plus proche à moins de `tolerance`, sinon le point
/// le plus proche d'une face à moins de `tolerance`, sinon `p` lui-même.
pub fn snap(p: Point, targets: &[SnapTarget], tolerance: f64) -> Point {
    let best = |cands: &mut dyn Iterator<Item = Point>| {
        cands
            .map(|q| (dist(p, q), q))
            .filter(|(d, _)| *d <= tolerance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, q)| q)
    };
    let mut points = targets.iter().filter_map(|t| match t {
        SnapTarget::Point(q) => Some(*q),
        SnapTarget::Segment(..) => None,
    });
    if let Some(q) = best(&mut points) {
        return q;
    }
    let mut feet = targets.iter().filter_map(|t| match t {
        SnapTarget::Segment(a, b) => {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dy * dy;
            if l2 < 1e-12 {
                return Some(*a);
            }
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
            Some([a[0] + t * dx, a[1] + t * dy])
        }
        SnapTarget::Point(_) => None,
    });
    best(&mut feet).unwrap_or(p)
}

/// Cibles d'accrochage des murs d'un niveau : extrémités des axes, angles et faces des murs
/// raccordés. Sert au niveau actif comme au niveau fantôme (S01.8/REQ-05).
pub fn wall_snap_targets(p: &Project, level_id: ProjectId) -> Vec<SnapTarget> {
    let Some(level) = p.levels.iter().find(|l| l.id == level_id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for w in &level.walls {
        out.push(SnapTarget::Point(w.start));
        out.push(SnapTarget::Point(w.end));
    }
    let geom = plancraft_geom::level_walls_typed(&level.walls, &p.wall_types);
    for ring in &geom.outline {
        for (i, a) in ring.iter().enumerate() {
            out.push(SnapTarget::Point(*a));
            out.push(SnapTarget::Segment(*a, ring[(i + 1) % ring.len()]));
        }
    }
    out
}

/// Outil « Mur » (S03.1, REQ-19 à REQ-22) : une chaîne de points, un seul `wall.create` à la fin.
#[derive(Debug, Clone)]
pub struct WallTool {
    /// Document et niveau visés.
    pub doc: String,
    pub level_id: ProjectId,
    /// Mode avancé : épaisseur, hauteur et alignement choisis ; `None` = valeurs par défaut.
    pub thickness: Option<f64>,
    pub height: Option<f64>,
    pub alignment: Option<WallAlignment>,
    /// Unité des longueurs tapées sans unité (unité d'affichage du projet).
    pub unit: LengthUnit,
    /// Distance (mm) sous laquelle un clic sur le premier point ferme la chaîne ; l'application
    /// la tire de quelques pixels à l'échelle courante.
    pub close_tolerance: f64,
    /// Cibles d'accrochage (murs du niveau actif et du niveau fantôme, S01.8) et distance (mm)
    /// d'accrochage ; l'application la tire de quelques pixels à l'échelle courante.
    pub snap_targets: Vec<SnapTarget>,
    pub snap_tolerance: f64,
    points: Vec<Point>,
    cursor: Point,
    typed: String,
}

impl WallTool {
    pub fn new(doc: impl Into<String>, level_id: ProjectId, unit: LengthUnit) -> Self {
        Self {
            doc: doc.into(),
            level_id,
            thickness: None,
            height: None,
            alignment: None,
            unit,
            close_tolerance: 50.0,
            snap_targets: Vec::new(),
            snap_tolerance: 50.0,
            points: Vec::new(),
            cursor: [0.0, 0.0],
            typed: String::new(),
        }
    }

    /// Points déjà posés de la chaîne en cours.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Texte de longueur en cours de saisie.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Aperçu : points posés puis prochain point (curseur, ou longueur tapée).
    pub fn preview(&self) -> Vec<Point> {
        let mut v = self.points.clone();
        if let Some(next) = self.next_point() {
            v.push(next);
        }
        v
    }

    /// Longueur du segment en cours (mm), affichée en continu pendant le tracé.
    pub fn current_length(&self) -> Option<f64> {
        let last = *self.points.last()?;
        let next = self.next_point()?;
        Some((next[0] - last[0]).hypot(next[1] - last[1]))
    }

    /// Traite un évènement ; rend l'appel `wall.create` quand une chaîne se termine.
    pub fn handle(&mut self, event: ToolEvent) -> Option<CommandCall> {
        match event {
            ToolEvent::Move(p) => {
                self.cursor = snap(p, &self.snap_targets, self.snap_tolerance);
                None
            }
            ToolEvent::Click(p) => {
                let p = snap(p, &self.snap_targets, self.snap_tolerance);
                self.cursor = p;
                self.typed.clear();
                let closes =
                    self.points.len() >= 3 && dist(p, self.points[0]) <= self.close_tolerance;
                if closes {
                    return self.finish(true);
                }
                self.points.push(p);
                None
            }
            ToolEvent::Char(c) => {
                if !self.points.is_empty() {
                    self.typed.push(c);
                }
                None
            }
            ToolEvent::Backspace => {
                self.typed.pop();
                None
            }
            ToolEvent::Enter => {
                if let (Some(next), Some(_)) = (self.typed_point(), self.points.last()) {
                    self.points.push(next);
                    self.typed.clear();
                    None
                } else {
                    self.finish(false)
                }
            }
            ToolEvent::Escape => {
                if !self.typed.is_empty() {
                    self.typed.clear();
                    return None;
                }
                self.finish(false)
            }
        }
    }

    /// Prochain point : à la longueur tapée dans la direction du curseur, sinon le curseur.
    fn next_point(&self) -> Option<Point> {
        self.points.last()?;
        Some(self.typed_point().unwrap_or(self.cursor))
    }

    fn typed_point(&self) -> Option<Point> {
        let last = *self.points.last()?;
        let len = parse_length(&self.typed, self.unit)?;
        let (dx, dy) = (self.cursor[0] - last[0], self.cursor[1] - last[1]);
        let d = dx.hypot(dy);
        // Curseur sur le dernier point : direction +x par défaut.
        let (ux, uy) = if d < 1e-9 {
            (1.0, 0.0)
        } else {
            (dx / d, dy / d)
        };
        Some([last[0] + ux * len, last[1] + uy * len])
    }

    /// Termine la chaîne : un seul appel pour tous les murs posés (REQ-22), outil prêt pour la
    /// chaîne suivante (REQ-20).
    fn finish(&mut self, closed: bool) -> Option<CommandCall> {
        let points = std::mem::take(&mut self.points);
        self.typed.clear();
        if points.len() < 2 {
            return None;
        }
        let mut input = json!({
            "doc": self.doc,
            "level_id": self.level_id,
            "points": points,
        });
        if closed {
            input["closed"] = true.into();
        }
        if let Some(t) = self.thickness {
            input["thickness"] = t.into();
        }
        if let Some(h) = self.height {
            input["height"] = h.into();
        }
        if let Some(a) = self.alignment {
            input["alignment"] = serde_json::to_value(a).expect("alignement");
        }
        Some(CommandCall {
            command: "wall.create",
            input,
        })
    }
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Longueur tapée en mm : nombre (virgule ou point), unité facultative `mm`, `cm` ou `m` ; sans
/// unité, celle du projet (pieds décimaux pour l'unité pieds et pouces).
pub fn parse_length(text: &str, unit: LengthUnit) -> Option<f64> {
    let t = text.trim().to_lowercase().replace(',', ".");
    let (num, factor) = if let Some(n) = t.strip_suffix("mm") {
        (n, 1.0)
    } else if let Some(n) = t.strip_suffix("cm") {
        (n, 10.0)
    } else if let Some(n) = t.strip_suffix('m') {
        (n, 1000.0)
    } else {
        let f = match unit {
            LengthUnit::Millimeter => 1.0,
            LengthUnit::Centimeter => 10.0,
            LengthUnit::Meter => 1000.0,
            LengthUnit::FootInch => 304.8,
        };
        (t.as_str(), f)
    };
    let v: f64 = num.trim().parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v * factor)
}
