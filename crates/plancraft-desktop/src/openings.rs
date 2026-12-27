//! Pose des ouvertures à la souris (S24.4) : aperçu coté, position tapée, touches F et G.
//!
//! Les outils du métier Ouvertures sont des gestes `host` sur un mur (S24.1). Ce module ne
//! fait que ce qui leur est propre : convertir la position du curseur (milieu de la baie) en
//! `offset` (bord de la baie depuis le départ du mur), choisir la face d'une niche, inverser
//! sens et main dans les réglages de l'outil, et décrire l'aperçu. La validité de l'aperçu vient
//! d'un appel à blanc de la commande de pose (`opening_handles::try_place`), jamais d'une copie
//! de ses règles.

use plancraft_commands::opening_handles::PLACE_COMMANDS;
use plancraft_model::{Project, ProjectId, WallSide};
use plancraft_render::opening_preview::OpeningPreview;
use plancraft_render::scene::Point;
use serde_json::{json, Map, Value};

/// Commande de pose d'une ouverture sur un mur ?
pub fn is_opening(command: &str) -> bool {
    PLACE_COMMANDS.contains(&command)
}

/// Niche : posée sur une face, sans vantail.
pub fn is_niche(command: &str) -> bool {
    command == "niche.place"
}

/// Menuiserie à vantail (porte, fenêtre) : sens et main s'inversent.
pub fn has_leaf(command: &str) -> bool {
    matches!(command, "door.place" | "window.place")
}

/// Largeur de la baie proposée (réglage de l'outil, 0 sans réglage).
pub fn width(params: &Map<String, Value>) -> f64 {
    params.get("width").and_then(Value::as_f64).unwrap_or(0.0)
}

/// Bord de la baie quand le curseur, à `t` mm du départ du mur, en vise le milieu (REQ-03).
pub fn start_offset(t: f64, width: f64) -> f64 {
    t - width / 2.0
}

/// Bord de la baie posée à `distance` mm de l'extrémité du mur la plus proche du curseur
/// (REQ-04) : depuis le départ, la distance va au bord côté départ ; depuis la fin, au bord côté
/// fin.
pub fn typed_offset(t: f64, length: f64, width: f64, distance: f64) -> f64 {
    if t <= length / 2.0 {
        distance
    } else {
        length - distance - width
    }
}

/// Face du mur du côté du point `p` : `left` ou `right` du tracé (REQ-11).
pub fn face(start: Point, end: Point, p: Point) -> &'static str {
    let cross = (end[0] - start[0]) * (p[1] - start[1]) - (end[1] - start[1]) * (p[0] - start[0]);
    if cross >= 0.0 {
        "left"
    } else {
        "right"
    }
}

/// Inverse un réglage à deux valeurs (`opens_to` : left/right, `hinge_side` : start/end), absent
/// valant la première (REQ-06, REQ-07).
pub fn flip(params: &mut Map<String, Value>, field: &str, a: &str, b: &str) {
    let now = params.get(field).and_then(Value::as_str).unwrap_or(a);
    let next = if now == a { b } else { a };
    params.insert(field.to_owned(), json!(next));
}

/// Touche propre aux ouvertures : F inverse le sens, G la main ; une niche n'en a pas (sa face
/// suit le curseur). `true` si la touche a servi.
pub fn key(command: &str, params: &mut Map<String, Value>, key: &str) -> bool {
    if !has_leaf(command) {
        return false;
    }
    match key {
        "f" | "F" => flip(params, "opens_to", "left", "right"),
        "g" | "G" => flip(params, "hinge_side", "start", "end"),
        _ => return false,
    }
    true
}

/// Côté qui donne sur une pièce au point `along` (0 à 1) du mur, s'il est le seul : une fenêtre ou
/// une porte d'entrée s'ouvre vers l'intérieur, quel que soit le sens du tracé du mur.
pub fn room_side(p: &Project, wall_id: ProjectId, along: f64) -> Option<&'static str> {
    use plancraft_commands::material::room_facing_at;
    let (level, w) = p
        .levels
        .iter()
        .find_map(|l| l.walls.iter().find(|w| w.id == wall_id).map(|w| (l, w)))?;
    let room = |side| room_facing_at(p, level, w, side, along).is_some();
    match (room(WallSide::Left), room(WallSide::Right)) {
        (true, false) => Some("left"),
        (false, true) => Some("right"),
        _ => None,
    }
}

/// Mur visé par l'outil : identifiant, ligne tracée, épaisseur et position du curseur.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub wall_id: ProjectId,
    pub start: Point,
    pub end: Point,
    pub thickness: f64,
    /// Curseur projeté sur le mur, en mm depuis son départ (non borné).
    pub t: f64,
    /// Curseur, en mm.
    pub cursor: Point,
}

impl Target {
    pub fn length(&self) -> f64 {
        (self.end[0] - self.start[0]).hypot(self.end[1] - self.start[1])
    }

    /// Mur `wall_id` du projet, visé au point `cursor`.
    pub fn of(p: &Project, wall_id: ProjectId, cursor: Point) -> Option<Self> {
        let w = p
            .levels
            .iter()
            .flat_map(|l| l.walls.iter())
            .find(|w| w.id == wall_id)?;
        let f = plancraft_geom::WallFrame::of(w, &p.wall_types);
        let (dx, dy) = (w.end[0] - w.start[0], w.end[1] - w.start[1]);
        let len = dx.hypot(dy);
        if len < 1e-9 {
            return None;
        }
        Some(Self {
            wall_id,
            start: w.start,
            end: w.end,
            thickness: f.hi - f.lo,
            t: ((cursor[0] - w.start[0]) * dx + (cursor[1] - w.start[1]) * dy) / len,
            cursor,
        })
    }

    /// Bord de la baie : distance tapée, sinon curseur au milieu.
    pub fn offset(&self, width: f64, typed: Option<f64>) -> f64 {
        match typed {
            Some(d) => typed_offset(self.t, self.length(), width, d),
            None => start_offset(self.t.clamp(0.0, self.length()), width),
        }
    }

    /// Champs de l'entrée de la commande remplis par la pose : mur, bord, et face d'une niche.
    pub fn fills(
        &self,
        command: &str,
        params: &Map<String, Value>,
        typed: Option<f64>,
    ) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("wall_id".into(), json!(self.wall_id));
        let off = self.offset(width(params), typed);
        m.insert("offset".into(), json!((off * 100.0).round() / 100.0));
        if is_niche(command) {
            m.insert(
                "side".into(),
                json!(face(self.start, self.end, self.cursor)),
            );
        }
        m
    }
}

/// Aperçu de la baie proposée (REQ-02) ; `error` : le refus de l'appel à blanc (REQ-05).
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub target: Target,
    pub drawing: OpeningPreview,
    /// Entrée complète de la commande, telle que le clic l'enverrait.
    pub input: Value,
    pub error: Option<plancraft_commands::CommandError>,
}

/// Dessin de l'aperçu d'après l'entrée de la commande.
pub fn drawing(command: &str, target: &Target, input: &Value, error: bool) -> OpeningPreview {
    let leaf = has_leaf(command).then(|| {
        (
            input["opens_to"].as_str().unwrap_or("left") == "left",
            input["hinge_side"].as_str().unwrap_or("start") == "start",
        )
    });
    OpeningPreview {
        start: target.start,
        end: target.end,
        thickness: target.thickness,
        offset: input["offset"].as_f64().unwrap_or(0.0),
        width: input["width"].as_f64().unwrap_or(0.0),
        leaf,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milieu_vise_et_distance_tapee() {
        assert_eq!(start_offset(1200.0, 830.0), 785.0);
        // Curseur près du départ : 500 mm du départ ; près de la fin : 500 mm de la fin.
        assert_eq!(typed_offset(1000.0, 4000.0, 830.0, 500.0), 500.0);
        assert_eq!(typed_offset(3500.0, 4000.0, 830.0, 500.0), 2670.0);
    }

    #[test]
    fn touches_f_et_g() {
        let mut p = Map::new();
        assert!(key("door.place", &mut p, "f"));
        assert_eq!(p["opens_to"], "right");
        assert!(key("door.place", &mut p, "G"));
        assert_eq!(p["hinge_side"], "end");
        assert!(!key("niche.place", &mut p, "f"));
    }

    #[test]
    fn face_du_curseur() {
        assert_eq!(face([0.0, 0.0], [1000.0, 0.0], [500.0, 50.0]), "left");
        assert_eq!(face([0.0, 0.0], [1000.0, 0.0], [500.0, -50.0]), "right");
    }
}
