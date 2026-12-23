//! Moteur de poignées générique (S24.1/REQ-19, REQ-20), partagé par les métiers.
//!
//! Une poignée est une donnée rendue par une requête `<domaine>.handles` : un point, une sorte
//! (`slide` le long d'un axe, `move` libre), la commande à appeler et le champ d'entrée qui
//! reçoit la valeur. Le moteur suit le glissement, accepte une longueur tapée à la place du
//! pointeur et rend un seul appel au relâchement ; il ne connaît aucun métier.
//!
//! Poignées à valeur absolue (S15.5) : avec `base`, la valeur envoyée est la valeur de départ
//! plus le déplacement (multiplié par `scale`), une valeur tapée la remplace telle quelle ; `range`
//! la borne (la borne est gardée et `range_error` signalé) ; `rotate` tourne autour de `center`
//! et donne un angle en degrés.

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
    /// Rotation autour de `center` : la valeur est l'angle tourné, en degrés (sens
    /// trigonométrique), ajouté à `base` (S15.5).
    Rotate,
}

/// Unité de la valeur d'une poignée : longueur (saisie avec unité) ou angle en degrés.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandleUnit {
    #[default]
    Length,
    Angle,
}

/// Second champ modifié par le même glissement : `base + factor × déplacement` (S24.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Linked {
    pub field: String,
    pub base: f64,
    pub factor: f64,
}

/// Contrat d'une poignée : `{kind, role?, point, axis?, command, field, value?, also?, step?,
/// input?, center?, base?, scale?, range?, range_error?, unit, relative?}`.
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
    /// Centre de rotation (`rotate`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<Point>,
    /// Valeur au début du glissement : la valeur envoyée devient absolue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<f64>,
    /// Valeur par mm de déplacement (`slide`) ; 1 par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// Bornes de la valeur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    /// Code d'erreur signalé quand la valeur demandée sort de `range`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range_error: Option<String>,
    /// Unité de la valeur (saisie au clavier).
    #[serde(default)]
    pub unit: HandleUnit,
    /// Poignée `move` dont la valeur est le déplacement `[dx, dy]` et non le nouveau point
    /// (S24.17).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub relative: bool,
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

    /// Valeur tapée, dans l'unité de la poignée.
    fn typed_value(&self) -> Option<f64> {
        if self.typed.is_empty() {
            return None;
        }
        match self.handle.unit {
            HandleUnit::Length => parse_length(&self.typed, self.unit),
            HandleUnit::Angle => {
                let t: String = self
                    .typed
                    .trim()
                    .trim_end_matches('°')
                    .replace(',', ".")
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                t.parse::<f64>().ok().filter(|v| v.is_finite())
            }
        }
    }

    /// Valeur d'une poignée à un nombre, avant les bornes : arrondie au pas.
    fn scalar(&self) -> Option<f64> {
        let typed = self.typed_value();
        let d = [
            self.cursor[0] - self.start[0],
            self.cursor[1] - self.start[1],
        ];
        let v = match self.handle.kind {
            HandleKind::Slide => {
                let a = self.axis();
                let along = (d[0] * a[0] + d[1] * a[1]) * self.handle.scale.unwrap_or(1.0);
                match (typed, self.handle.base) {
                    (Some(t), _) => t,
                    (None, Some(b)) => b + along,
                    (None, None) => along,
                }
            }
            HandleKind::Rotate => {
                let c = self.handle.center.unwrap_or(self.handle.point);
                let (u, w) = (
                    [self.start[0] - c[0], self.start[1] - c[1]],
                    [self.cursor[0] - c[0], self.cursor[1] - c[1]],
                );
                let turned = (u[0] * w[1] - u[1] * w[0])
                    .atan2(u[0] * w[0] + u[1] * w[1])
                    .to_degrees();
                let b = self.handle.base.unwrap_or(0.0);
                match typed {
                    Some(t) => t,
                    None => (b + turned).rem_euclid(360.0),
                }
            }
            HandleKind::Move | HandleKind::Toggle => return None,
        };
        // Une valeur tapée est prise telle quelle : le pas ne vaut que pour le pointeur.
        Some(match typed {
            Some(t) => (t * 100.0).round() / 100.0,
            None => self.snap_step(v),
        })
    }

    /// Le glissement ne change rien : ni saisie, ni déplacement retenu (S24.17).
    pub fn is_idle(&self) -> bool {
        if !self.typed.is_empty() {
            return false;
        }
        match self.handle.kind {
            HandleKind::Move => self.start == self.cursor,
            HandleKind::Rotate => self
                .scalar()
                .is_some_and(|v| (v - self.handle.base.unwrap_or(0.0)).rem_euclid(360.0) < 1e-9),
            HandleKind::Slide | HandleKind::Toggle => false,
        }
    }

    /// Vrai si la valeur demandée sort des bornes de la poignée.
    pub fn out_of_range(&self) -> bool {
        match (self.scalar(), self.handle.range) {
            (Some(v), Some([lo, hi])) => v < lo || v > hi,
            _ => false,
        }
    }

    /// Code d'erreur à signaler au relâchement : valeur demandée hors des bornes.
    pub fn range_error(&self) -> Option<&str> {
        self.out_of_range()
            .then_some(self.handle.range_error.as_deref())
            .flatten()
    }

    /// Valeur du champ : déplacement le long de l'axe, ou nouveau point ; une longueur tapée
    /// remplace le pointeur (dans la direction du glissement pour `move`). Avec `base`, valeur
    /// absolue, gardée dans les bornes.
    pub fn value(&self) -> Value {
        if let Some(v) = self.scalar() {
            let v = match self.handle.range {
                Some([lo, hi]) => v.clamp(lo, hi),
                None => v,
            };
            return json!(v);
        }
        let typed = self.typed_value();
        let d = [
            self.cursor[0] - self.start[0],
            self.cursor[1] - self.start[1],
        ];
        match self.handle.kind {
            HandleKind::Toggle => self.handle.value.clone().unwrap_or(Value::Null),
            // Valeurs à un nombre, rendues plus haut.
            HandleKind::Slide | HandleKind::Rotate => Value::Null,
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
                let p = if self.handle.relative {
                    [0.0, 0.0]
                } else {
                    self.handle.point
                };
                json!([self.snap_step(p[0] + d[0]), self.snap_step(p[1] + d[1])])
            }
        }
    }

    /// Relâchement (ou Entrée) : l'appel unique de la poignée (REQ-19).
    pub fn release(&self) -> (String, Value) {
        let mut input = self.handle.input.clone();
        let value = self.value();
        if let (HandleKind::Slide, Some(l), Some(v)) =
            (self.handle.kind, &self.handle.also, value.as_f64())
        {
            // Déplacement réellement retenu (valeur tapée, pas et bornes compris).
            let moved = (v - self.handle.base.unwrap_or(0.0)) / self.handle.scale.unwrap_or(1.0);
            let linked = self.snap_step(l.base + l.factor * moved);
            input.insert(l.field.clone(), json!(linked));
        }
        input.insert(self.handle.field.clone(), value);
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
        // Rond au-dessus de la sélection : tourner (S24.17).
        (HandleKind::Rotate, _) => (0..=16)
            .map(|k| {
                let a = f64::from(k) / 16.0 * std::f64::consts::TAU;
                [x + r * a.cos(), y + r * a.sin()]
            })
            .collect(),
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
            value: None,
            also: None,
            step: None,
            input: Map::new(),
            center: None,
            base: None,
            scale: None,
            range: None,
            range_error: None,
            unit: HandleUnit::Length,
            relative: false,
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
