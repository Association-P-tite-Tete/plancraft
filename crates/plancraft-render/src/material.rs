//! Pipette et pinceau de matériaux dans la vue 3D (S06.7/REQ-05, REQ-06) : le rayon d'un clic
//! désigne une face nommée, celle que `material.pick` lit et que `material.apply` affecte.
//!
//! Faces reconnues : côté gauche ou droit d'un mur (doublage et pellicule de finition compris,
//! d'après la normale du triangle touché), sol et plafond d'une pièce (le dessus d'un plancher
//! sous une pièce est le sol de la pièce), dessus et dessous d'un plancher. Ailleurs (tranche
//! d'un mur, menuiserie, escalier), l'objet entier.

use plancraft_geom::view3d::{self as v3, P3};
use plancraft_geom::WallFrame;
use plancraft_model::{Project, ProjectId};
use serde_json::{json, Value};

use crate::model3d::Scene3d;

/// Face désignée : objet et face nommée (absente : l'objet entier).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceHit {
    pub object_id: ProjectId,
    pub face: Option<&'static str>,
}

/// Faces nommées que rend [`face_at`] ou que la vue plan désigne.
const FACES: [&str; 6] = ["left", "right", "floor", "ceiling", "top", "bottom"];

/// Nom de face connu égal à `name`.
pub fn face_name(name: &str) -> Option<&'static str> {
    FACES.into_iter().find(|f| *f == name)
}

/// Seuil de cosinus entre la normale touchée et celle d'une face nommée.
const ALIGNED: f64 = 0.7;

/// Face touchée en premier par le rayon `o + t·d`.
pub fn face_at(p: &Project, scene: &Scene3d, o: P3, d: P3) -> Option<FaceHit> {
    let (i, k, t) = scene.pick_triangle(o, d)?;
    let part = &scene.parts[i];
    if let Some(face) = part.face {
        return Some(FaceHit {
            object_id: part.object_id,
            face: Some(face),
        });
    }
    let [a, b, c] = part.triangle(k);
    let n = v3::normalize(v3::cross(v3::sub(b, a), v3::sub(c, a)));
    let hit = [o[0] + t * d[0], o[1] + t * d[1], o[2] + t * d[2]];
    let level = p.levels.iter().find(|l| l.id == part.level_id)?;
    match part.category {
        "wall" | "lining" => {
            // Doublage : la face est celle du mur qui le porte.
            let w = level.walls.iter().find(|w| {
                w.id == part.object_id || w.linings.iter().any(|l| l.id == part.object_id)
            })?;
            let f = WallFrame::of(w, &p.wall_types);
            let dot = n[0] * f.n[0] + n[1] * f.n[1];
            let face = if dot > ALIGNED {
                Some("left")
            } else if dot < -ALIGNED {
                Some("right")
            } else {
                None
            };
            Some(FaceHit {
                object_id: w.id,
                face,
            })
        }
        "slab" if n[2] > ALIGNED => {
            // Dessus d'un plancher : sol de la pièce qui s'y trouve, sinon dessus du plancher.
            let room = level
                .rooms
                .iter()
                .find(|r| plancraft_geom::ceiling::contains(&r.polygon, [hit[0], hit[1]]));
            Some(match room {
                Some(r) => FaceHit {
                    object_id: r.id,
                    face: Some("floor"),
                },
                None => FaceHit {
                    object_id: part.object_id,
                    face: Some("top"),
                },
            })
        }
        "slab" if n[2] < -ALIGNED => Some(FaceHit {
            object_id: part.object_id,
            face: Some("bottom"),
        }),
        _ => Some(FaceHit {
            object_id: part.object_id,
            face: None,
        }),
    }
}

/// Entrée de `material.pick` pour la face touchée (pipette, REQ-05).
pub fn pick_input(hit: &FaceHit) -> Value {
    let mut v = json!({"object_id": hit.object_id});
    if let Some(f) = hit.face {
        v["face"] = json!(f);
    }
    v
}

/// Mode pinceau (REQ-06) : tant qu'il est actif, chaque clic sur une face donne l'entrée de
/// `material.apply` qui y pose le matériau courant ; l'interface l'exécute par le registre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrushTool {
    pub material_id: String,
}

impl BrushTool {
    pub fn new(material_id: impl Into<String>) -> Self {
        Self {
            material_id: material_id.into(),
        }
    }

    /// Entrée de `material.apply` pour un clic de rayon `o + t·d` ; rien hors du bâtiment.
    pub fn click(&self, p: &Project, scene: &Scene3d, o: P3, d: P3) -> Option<Value> {
        let hit = face_at(p, scene, o, d)?;
        let target = match hit.face {
            Some(face) => json!({"kind": "face", "id": hit.object_id, "face": face}),
            None => json!({"kind": "object", "id": hit.object_id}),
        };
        Some(json!({"material_id": self.material_id, "target": target}))
    }

    /// Reprend à la pipette le matériau effectif de la face touchée (REQ-05) : il devient le
    /// matériau courant du pinceau.
    pub fn take(&mut self, material_id: &str) {
        self.material_id = material_id.to_owned();
    }
}
