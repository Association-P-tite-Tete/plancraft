//! Décalque assisté d'un plan existant (S13.1).
//!
//! PlanCraft ne contient pas de modèle d'IA : ce crate fournit à l'agent des mesures sur le fond
//! de plan et un moyen de juger son travail.
//!
//! - [`lsd`] : détection des segments rectilignes d'une image en niveaux de gris, implémentation
//!   originale de l'algorithme LSD décrit dans la publication de R. Grompone von Gioi, J.
//!   Jakubowicz, J.-M. Morel et G. Randall, « LSD: a Line Segment Detector », Image Processing
//!   On Line 2 (2012), p. 35-55, <https://doi.org/10.5201/ipol.2012.gjmr-lsd>.
//! - [`lines`] : des bords détectés (ou des traits vectoriels) aux traits du dessin, fusion des
//!   morceaux alignés, passage en coordonnées du projet.
//! - [`walls`] : regroupement des traits parallèles proches en candidats murs (axe, épaisseur).
//! - [`dimensions`] : lecture de la valeur d'un texte de cote (« 4,25 », « 425 cm »…).
//! - [`compare`] : appariement des murs et ouvertures de deux projets et écarts de position.
//!
//! Tout est pur et déterministe (pas d'horloge, pas d'aléa) : compilable en wasm32.

pub mod compare;
pub mod dimensions;
pub mod lines;
pub mod lsd;
pub mod walls;

/// Point ou vecteur du plan `[x, y]`.
pub type Point = [f64; 2];

pub(crate) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

pub(crate) fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

pub(crate) fn scale(a: Point, k: f64) -> Point {
    [a[0] * k, a[1] * k]
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(crate) fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub(crate) fn norm(a: Point) -> f64 {
    a[0].hypot(a[1])
}

pub(crate) fn dist(a: Point, b: Point) -> f64 {
    norm(sub(a, b))
}

pub(crate) fn unit(a: Point) -> Point {
    let n = norm(a);
    if n < 1e-12 {
        [1.0, 0.0]
    } else {
        [a[0] / n, a[1] / n]
    }
}

/// Normale gauche de `d` dans un repère direct.
pub(crate) fn left(d: Point) -> Point {
    [-d[1], d[0]]
}
