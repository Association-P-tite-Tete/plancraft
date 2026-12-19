//! Cotes et annotations à la souris (S24.10) : un moteur pour les six outils du métier
//! Cotation, partagé par le bureau et le navigateur.
//!
//! Le moteur ne lit pas le projet : l'application lui passe, pour chaque clic, l'accroche
//! visée sous le curseur ([`Pick`], rendue par `dimension.anchor_at`) et le mur touché. Il
//! rend l'entrée de la commande de l'outil quand la pose aboutit (une pose = une opération,
//! INV-3), demande un texte quand l'outil en a besoin, et refuse sans appel deux murs
//! parallèles pour une cote angulaire (REQ-08) ou un texte vide (REQ-14).

use plancraft_model::ProjectId;
use plancraft_render::scene::Point;
use serde_json::{json, Map, Value};

/// Sorte d'outil, d'après son identifiant déclaré au registre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Linear,
    Angular,
    Radius,
    Text,
    Leader,
    LevelMark,
}

impl Kind {
    /// Outil d'annotation `id` (bloc `tools` du registre).
    pub fn of(id: &str) -> Option<Kind> {
        Some(match id {
            "dimension" => Kind::Linear,
            "dimension-angular" => Kind::Angular,
            "dimension-radius" => Kind::Radius,
            "annotation-text" => Kind::Text,
            "annotation-leader" => Kind::Leader,
            "level-mark" => Kind::LevelMark,
            _ => return None,
        })
    }

    /// Commande appelée.
    pub fn command(self) -> &'static str {
        match self {
            Kind::Linear | Kind::Angular | Kind::Radius => "dimension.create",
            Kind::Text => "annotation.text",
            Kind::Leader => "annotation.leader",
            Kind::LevelMark => "level_mark.create",
        }
    }
}

/// Orientation d'une cote linéaire, changée par Tab (REQ-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Aligned,
    Horizontal,
    Vertical,
}

impl Orientation {
    pub fn name(self) -> &'static str {
        match self {
            Orientation::Aligned => "aligned",
            Orientation::Horizontal => "horizontal",
            Orientation::Vertical => "vertical",
        }
    }

    fn next(self) -> Self {
        match self {
            Orientation::Aligned => Orientation::Horizontal,
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Aligned,
        }
    }
}

/// Ce qui est sous le curseur au clic.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    /// Point d'accroche (celui de l'objet) ou point cliqué.
    pub point: Point,
    /// Accroche d'objet : identifiant et `ref` (`start`, `end`, `center`…), absente au-delà de
    /// la tolérance (point libre, REQ-04).
    pub anchor: Option<(ProjectId, String)>,
    /// Objet sous le curseur, avec sa ligne tracée quand c'est un mur (cote angulaire, repère
    /// à flèche, repère de niveau).
    pub object: Option<ProjectId>,
    pub wall: Option<(Point, Point)>,
}

impl Pick {
    /// Clic dans le vide.
    pub fn free(point: Point) -> Self {
        Pick {
            point,
            anchor: None,
            object: None,
            wall: None,
        }
    }

    /// Accroche `{object_id, ref}` ou `{point}` (REQ-03, REQ-04).
    fn anchor_json(&self) -> Value {
        match &self.anchor {
            Some((id, r)) => json!({ "object_id": id, "ref": r }),
            None => json!({ "point": self.point }),
        }
    }
}

/// Évènement passé au moteur.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Click(Pick),
    /// Tab : orientation suivante de la cote linéaire.
    Tab,
    /// Texte validé dans le champ posé en place (Entrée).
    Text(String),
    Escape,
}

/// Résultat d'un évènement.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Pending,
    /// Ouvrir le champ de texte en place au point donné (REQ-09, REQ-10).
    AskText(Point),
    /// La pose aboutit : entrée de la commande, sans `doc` (ajouté par l'application).
    Call(Map<String, Value>),
    Cancelled,
    /// Refus sans appel ; clé de traduction du message.
    Refused(&'static str),
}

/// Outil de cote ou d'annotation en cours.
#[derive(Debug, Clone)]
pub struct AnnotateTool {
    pub id: &'static str,
    pub kind: Kind,
    /// Vue affichée : plan, coupe ou élévation (REQ-13).
    pub view_id: String,
    /// Échelle de la vue (1:scale) : le décalage d'une cote est donné en mm papier.
    pub scale: f64,
    pub orientation: Orientation,
    picks: Vec<Pick>,
    /// Point où le champ de texte est ouvert.
    asking: Option<Point>,
}

/// Murs parallèles (ou confondus) : pas d'angle à coter.
fn parallel(a: (Point, Point), b: (Point, Point)) -> bool {
    let u = [a.1[0] - a.0[0], a.1[1] - a.0[1]];
    let v = [b.1[0] - b.0[0], b.1[1] - b.0[1]];
    let n = u[0].hypot(u[1]) * v[0].hypot(v[1]);
    n < 1e-9 || (u[0] * v[1] - u[1] * v[0]).abs() / n < 1e-6
}

impl AnnotateTool {
    pub fn new(id: &'static str, view_id: impl Into<String>) -> Option<Self> {
        Some(Self {
            id,
            kind: Kind::of(id)?,
            view_id: view_id.into(),
            scale: 1.0,
            orientation: Orientation::Aligned,
            picks: Vec::new(),
            asking: None,
        })
    }

    pub fn command(&self) -> &'static str {
        self.kind.command()
    }

    /// Points déjà saisis de la pose en cours.
    pub fn points(&self) -> Vec<Point> {
        self.picks.iter().map(|p| p.point).collect()
    }

    /// Champ de texte ouvert, s'il l'est.
    pub fn asking(&self) -> Option<Point> {
        self.asking
    }

    /// Clé de l'indication de la barre de commande.
    pub fn hint(&self) -> &'static str {
        match self.kind {
            Kind::Linear if self.picks.len() >= 2 => "dimension-hint-tab",
            Kind::Angular => "dimension-hint-walls",
            _ => "gesture-hint-point",
        }
    }

    fn reset(&mut self) {
        self.picks.clear();
        self.asking = None;
    }

    fn base(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("view_id".into(), json!(self.view_id));
        m
    }

    pub fn handle(&mut self, input: Input) -> Step {
        match input {
            Input::Escape => {
                self.reset();
                Step::Cancelled
            }
            Input::Tab => {
                if self.kind == Kind::Linear {
                    self.orientation = self.orientation.next();
                }
                Step::Pending
            }
            Input::Text(text) => self.text(text),
            Input::Click(pick) => self.click(pick),
        }
    }

    fn click(&mut self, pick: Pick) -> Step {
        if self.asking.is_some() {
            // Un clic ailleurs pendant la saisie : on garde le champ ouvert.
            return Step::Pending;
        }
        match self.kind {
            Kind::Linear => {
                self.picks.push(pick);
                if self.picks.len() < 3 {
                    return Step::Pending;
                }
                let (a, b, c) = (
                    self.picks[0].point,
                    self.picks[1].point,
                    self.picks[2].point,
                );
                let d = match self.orientation {
                    Orientation::Horizontal => c[1] - (a[1] + b[1]) / 2.0,
                    Orientation::Vertical => (a[0] + b[0]) / 2.0 - c[0],
                    Orientation::Aligned => {
                        let u = [b[0] - a[0], b[1] - a[1]];
                        let l = u[0].hypot(u[1]).max(1e-9);
                        // Distance signée, positive à gauche de a→b.
                        (u[0] * (c[1] - a[1]) - u[1] * (c[0] - a[0])) / l
                    }
                };
                let mut m = self.base();
                m.insert("kind".into(), json!("linear"));
                m.insert(
                    "anchors".into(),
                    json!([self.picks[0].anchor_json(), self.picks[1].anchor_json()]),
                );
                m.insert("orientation".into(), json!(self.orientation.name()));
                m.insert("offset_mm".into(), json!(d / self.scale.max(1e-9)));
                self.reset();
                Step::Call(m)
            }
            Kind::Angular => {
                let (Some(id), Some(line)) = (pick.object, pick.wall) else {
                    return Step::Refused("dimension-wall-required");
                };
                if let Some(first) = self.picks.first() {
                    let (Some(fid), Some(fline)) = (first.object, first.wall) else {
                        self.reset();
                        return Step::Pending;
                    };
                    if fid == id || parallel(fline, line) {
                        self.reset();
                        return Step::Refused("dimension-walls-parallel");
                    }
                    let mut m = self.base();
                    m.insert("kind".into(), json!("angular"));
                    m.insert(
                        "anchors".into(),
                        json!([{ "object_id": fid }, { "object_id": id }]),
                    );
                    self.reset();
                    return Step::Call(m);
                }
                self.picks.push(pick);
                Step::Pending
            }
            Kind::Radius => {
                self.picks.push(pick);
                if self.picks.len() < 3 {
                    return Step::Pending;
                }
                let mut m = self.base();
                m.insert("kind".into(), json!("radius"));
                let anchors: Vec<Value> = self.picks.iter().map(Pick::anchor_json).collect();
                m.insert("anchors".into(), json!(anchors));
                self.reset();
                Step::Call(m)
            }
            Kind::Text => {
                self.picks.push(pick.clone());
                self.asking = Some(pick.point);
                Step::AskText(pick.point)
            }
            Kind::Leader => {
                self.picks.push(pick.clone());
                if self.picks.len() < 2 {
                    return Step::Pending;
                }
                self.asking = Some(pick.point);
                Step::AskText(pick.point)
            }
            Kind::LevelMark => {
                let mut m = self.base();
                match pick.object {
                    Some(id) => m.insert("object_ref".into(), json!({ "object_id": id })),
                    None => m.insert("point".into(), json!(pick.point)),
                };
                Step::Call(m)
            }
        }
    }

    fn text(&mut self, text: String) -> Step {
        if self.asking.is_none() {
            return Step::Pending;
        }
        if text.trim().is_empty() {
            // Texte vide : pose abandonnée, outil prêt pour une autre (REQ-14).
            self.reset();
            return Step::Cancelled;
        }
        let mut m = self.base();
        match self.kind {
            Kind::Text => {
                m.insert("point".into(), json!(self.picks[0].point));
            }
            Kind::Leader => {
                let t = &self.picks[0];
                let target = match t.object {
                    Some(id) => json!({ "object_id": id }),
                    None => json!({ "point": t.point }),
                };
                m.insert("target".into(), target);
                m.insert("text_point".into(), json!(self.picks[1].point));
            }
            _ => return Step::Pending,
        }
        m.insert("text".into(), json!(text));
        self.reset();
        Step::Call(m)
    }
}

/// Objet édité en place par double-clic (REQ-12).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edited {
    Dimension(ProjectId),
    Annotation(ProjectId),
}

/// Commande et entrée (sans `doc`) de l'édition en place : texte remplaçant la valeur d'une
/// cote, ou texte d'une annotation ; texte vide d'une cote : retour à la valeur mesurée ;
/// texte vide d'une annotation : rien (REQ-14).
pub fn edit(target: Edited, text: &str) -> Option<(&'static str, Map<String, Value>)> {
    let mut m = Map::new();
    match target {
        Edited::Dimension(id) => {
            m.insert("dimension_id".into(), json!(id));
            let t = text.trim();
            m.insert(
                "override_text".into(),
                if t.is_empty() { Value::Null } else { json!(t) },
            );
            Some(("dimension.update", m))
        }
        Edited::Annotation(id) => {
            if text.trim().is_empty() {
                return None;
            }
            m.insert("annotation_id".into(), json!(id));
            m.insert("text".into(), json!(text));
            Some(("annotation.update", m))
        }
    }
}
