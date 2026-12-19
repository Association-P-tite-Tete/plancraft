//! Moteur de poignées générique (S24.1/REQ-19, REQ-20), partagé par les métiers.
//!
//! Une poignée est une donnée rendue par une requête `<domaine>.handles` : un point, une sorte
//! (`slide` le long d'un axe, `move` libre), la commande à appeler et le champ d'entrée qui
//! reçoit la valeur. Le moteur suit le glissement, accepte une longueur tapée à la place du
//! pointeur et rend un seul appel au relâchement ; il ne connaît aucun métier.

use plancraft_model::LengthUnit;
use plancraft_render::scene::Point;
use plancraft_render::tools::parse_length;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Sorte de poignée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandleKind {
    /// Glissement le long de `axis` : la valeur est le déplacement le long de l'axe (mm).
    Slide,
    /// Déplacement libre : la valeur est le nouveau point `[x, y]` (mm).
    Move,
    /// Bascule (S24.4) : un clic envoie `value`, sans glissement.
    Toggle,
}

/// Second champ modifié par le même glissement : `base + factor × déplacement` (S24.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Linked {
    pub field: String,
    pub base: f64,
    pub factor: f64,
}

/// Contrat d'une poignée : `{kind, role?, point, axis?, command, field, base?, value?, also?,
/// step?, input?}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Handle {
    pub kind: HandleKind,
    /// Rôle propre au métier (`slide`, `width_start`, `swing`…), pour le dessin et l'infobulle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Position de la poignée (mm).
    pub point: Point,
    /// Direction du glissement (`slide`), normalisée par le moteur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<Point>,
    /// Commande appelée au relâchement.
    pub command: String,
    /// Champ d'entrée qui reçoit la valeur.
    pub field: String,
    /// Valeur de départ d'un glissement : la valeur est `base` plus le déplacement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<f64>,
    /// Valeur envoyée par une bascule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// Champ modifié en même temps par le glissement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also: Option<Linked>,
    /// Pas d'arrondi de la valeur (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// Autres valeurs de l'entrée (document, objet visé).
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub input: Map<String, Value>,
}

/// Glissement d'une poignée en cours.
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    pub handle: Handle,
    /// Unité des longueurs tapées sans unité.
    pub unit: LengthUnit,
    start: Point,
    cursor: Point,
    typed: String,
}

impl Drag {
    /// Commence le glissement de `handle`, saisi au point `at` (mm).
    pub fn begin(handle: Handle, at: Point, unit: LengthUnit) -> Self {
        Self {
            handle,
            unit,
            start: at,
            cursor: at,
            typed: String::new(),
        }
    }

    /// Le pointeur bouge.
    pub fn move_to(&mut self, p: Point) {
        self.cursor = p;
    }

    /// Caractère tapé (REQ-20) ; Retour arrière retire le dernier.
    pub fn key(&mut self, c: Option<char>) {
        match c {
            Some(c) => self.typed.push(c),
            None => {
                self.typed.pop();
            }
        }
    }

    /// Longueur en cours de saisie.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    fn axis(&self) -> Point {
        let a = self.handle.axis.unwrap_or([1.0, 0.0]);
        let n = a[0].hypot(a[1]);
        if n < 1e-12 {
            [1.0, 0.0]
        } else {
            [a[0] / n, a[1] / n]
        }
    }

    fn snap_step(&self, v: f64) -> f64 {
        match self.handle.step.filter(|s| *s > 0.0) {
            Some(s) => (v / s).round() * s,
            None => (v * 100.0).round() / 100.0,
        }
    }

    /// Valeur du champ : déplacement le long de l'axe, ou nouveau point ; une longueur tapée
    /// remplace le pointeur (dans la direction du glissement pour `move`).
    pub fn value(&self) -> Value {
        let typed = (!self.typed.is_empty())
            .then(|| parse_length(&self.typed, self.unit))
            .flatten();
        let d = [
            self.cursor[0] - self.start[0],
            self.cursor[1] - self.start[1],
        ];
        match self.handle.kind {
            HandleKind::Toggle => self.handle.value.clone().unwrap_or(Value::Null),
            HandleKind::Slide => {
                let along = self.along(typed);
                json!(self.snap_step(self.handle.base.unwrap_or(0.0) + along))
            }
            HandleKind::Move => {
                let d = match typed {
                    Some(len) => {
                        let n = d[0].hypot(d[1]);
                        let u = if n < 1e-9 {
                            self.axis()
                        } else {
                            [d[0] / n, d[1] / n]
                        };
                        [u[0] * len, u[1] * len]
                    }
                    None => d,
                };
                let p = self.handle.point;
                json!([self.snap_step(p[0] + d[0]), self.snap_step(p[1] + d[1])])
            }
        }
    }

    /// Déplacement le long de l'axe : longueur tapée, sinon pointeur projeté.
    fn along(&self, typed: Option<f64>) -> f64 {
        let a = self.axis();
        let d = [
            self.cursor[0] - self.start[0],
            self.cursor[1] - self.start[1],
        ];
        typed.unwrap_or(d[0] * a[0] + d[1] * a[1])
    }

    /// Relâchement (ou Entrée) : l'appel unique de la poignée (REQ-19).
    pub fn release(&self) -> (String, Value) {
        let mut input = self.handle.input.clone();
        input.insert(self.handle.field.clone(), self.value());
        if let (HandleKind::Slide, Some(l)) = (self.handle.kind, &self.handle.also) {
            let typed = (!self.typed.is_empty())
                .then(|| parse_length(&self.typed, self.unit))
                .flatten();
            let v = self.snap_step(l.base + l.factor * self.along(typed));
            input.insert(l.field.clone(), json!(v));
        }
        (self.handle.command.clone(), Value::Object(input))
    }
}

/// Repère dessiné d'une poignée, en mm, de demi-taille `r` : losange pour le glissement le
/// long du mur, carré pour une largeur ou un déplacement, triangle pour une bascule (S24.4).
pub fn marker(h: &Handle, r: f64) -> Vec<Point> {
    let [x, y] = h.point;
    match (h.kind, h.role.as_deref()) {
        (HandleKind::Toggle, _) => vec![[x - r, y - r], [x + r, y - r], [x, y + r], [x - r, y - r]],
        (HandleKind::Slide, Some("slide")) => {
            vec![[x - r, y], [x, y - r], [x + r, y], [x, y + r], [x - r, y]]
        }
        _ => vec![
            [x - r, y - r],
            [x + r, y - r],
            [x + r, y + r],
            [x - r, y + r],
            [x - r, y - r],
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slide() -> Handle {
        Handle {
            kind: HandleKind::Slide,
            point: [0.0, 0.0],
            axis: Some([0.0, 2.0]),
            command: "test.handle".into(),
            field: "offset".into(),
            role: None,
            base: None,
            value: None,
            also: None,
            step: None,
            input: Map::new(),
        }
    }

    #[test]
    fn glissement_le_long_de_l_axe() {
        let mut d = Drag::begin(slide(), [10.0, 10.0], LengthUnit::Millimeter);
        d.move_to([60.0, 260.0]);
        assert_eq!(
            d.release(),
            ("test.handle".to_owned(), json!({ "offset": 250.0 }))
        );
    }

    #[test]
    fn longueur_tapee() {
        let mut d = Drag::begin(slide(), [0.0, 0.0], LengthUnit::Meter);
        d.move_to([0.0, 40.0]);
        for c in "1,20".chars() {
            d.key(Some(c));
        }
        assert_eq!(d.value(), json!(1200.0));
    }
}
