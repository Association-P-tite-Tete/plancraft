//! Plomberie à la souris (S24.9) : sanitaires posés d'un clic (dos au mur, rotation), outil
//! Réseau (réseau, diamètre, pente, accroche aux raccords), pastilles des raccordements et
//! défauts de `plumb.check` sur le plan.
//!
//! Rien ici ne modifie le projet : l'outil complète l'entrée de `plumb.fixture.place` et de
//! `plumb.pipe.create` (une opération par geste, INV-3) ; pentes et diamètres minimaux restent
//! ceux du référentiel, lus par `plumb.check` (INV-7).

use plancraft_commands::plumbing::{self, Connection, FixtureKind};
use plancraft_model::{PipeNetwork, PlacedObject, Project, ProjectId};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::commandbar;

/// Commande des outils de sanitaires.
pub const FIXTURE: &str = "plumb.fixture.place";
/// Commande de l'outil Réseau.
pub const PIPE: &str = "plumb.pipe.create";
/// Accroche du curseur aux raccords des sanitaires pendant le tracé (REQ-08), en mm.
pub const CONNECTION_SNAP: f64 = 100.0;
/// Paramètres propres à l'outil Réseau, hors entrée de la commande : pente en % (évacuation) et
/// hauteur du premier point en mm (REQ-07).
pub const SLOPE: &str = "slope_pct";
pub const START_Z: &str = "start_z";
/// Pas de rotation d'un sanitaire à la touche R (REQ-03), en degrés.
pub const ROTATE_STEP_DEG: f64 = 90.0;

/// Sorte de sanitaire des paramètres d'un outil `plumb.fixture.place`.
pub fn fixture_kind(params: &Map<String, Value>) -> Option<FixtureKind> {
    serde_json::from_value(params.get("kind")?.clone()).ok()
}

/// Réseau des paramètres de l'outil Réseau.
pub fn network(params: &Map<String, Value>) -> Option<PipeNetwork> {
    serde_json::from_value(params.get("network")?.clone()).ok()
}

/// Couleur de la catégorie de rendu du réseau (`pipe_cold`, `pipe_hot`, `pipe_waste`), pour
/// l'aperçu du tracé (REQ-05).
pub fn network_rgba(n: PipeNetwork) -> [u8; 4] {
    use plancraft_commands::view::{PIPE_COLD, PIPE_HOT, PIPE_WASTE};
    match n {
        PipeNetwork::Cold => PIPE_COLD,
        PipeNetwork::Hot => PIPE_HOT,
        PipeNetwork::Waste => PIPE_WASTE,
    }
}

/// Couleur des défauts (jeton `warn`) et des pastilles de raccordement (`trade.water`).
pub fn issue_rgba() -> [u8; 4] {
    token("warn")
}

pub fn mark_rgba() -> [u8; 4] {
    token("trade.water")
}

fn token(path: &str) -> [u8; 4] {
    plancraft_commands::theme::rgba(path, plancraft_commands::theme::Resolved::Light)
        .unwrap_or([200, 30, 30, 255])
}

/// Sanitaire virtuel de la sorte `kind` centré en `point`, tourné de `rotation` (aperçu).
fn virtual_fixture(kind: FixtureKind, point: [f64; 2], rotation: f64) -> Option<PlacedObject> {
    let item = plancraft_commands::library::item(&plumbing::spec(kind).item)?;
    Some(PlacedObject {
        id: ProjectId::nil(),
        item_id: item.id.clone(),
        point,
        elevation: 0.0,
        rotation_deg: rotation,
        size: item.size,
        wall: None,
    })
}

/// Emprise du sanitaire sous le curseur, contour fermé (aperçu tourné, REQ-03).
pub fn fixture_preview(kind: FixtureKind, point: [f64; 2], rotation: f64) -> Vec<[f64; 2]> {
    let Some(o) = virtual_fixture(kind, point, rotation) else {
        return Vec::new();
    };
    let fp = plancraft_commands::object::footprint(&o);
    let mut v = fp.to_vec();
    v.push(fp[0]);
    v
}

/// Mur auquel adosser un sanitaire posé en `point` (REQ-02) : dos à moins de 200 mm d'une face
/// (même seuil que la commande).
pub fn fixture_wall(
    p: &Project,
    level_id: ProjectId,
    kind: FixtureKind,
    point: [f64; 2],
) -> Option<ProjectId> {
    let level = p.levels.iter().find(|l| l.id == level_id)?;
    let spec = plumbing::spec(kind);
    if !spec.against_wall {
        return None;
    }
    let [width, depth, _] = plancraft_commands::library::item(&spec.item)?.size;
    plancraft_commands::object::attach(level, &p.wall_types, point, [width, depth], None)
        .map(|(a, _, _)| a.wall_id)
}

/// Raccords de tous les sanitaires du niveau.
pub fn connections(p: &Project, level_id: ProjectId) -> Vec<Connection> {
    p.levels
        .iter()
        .find(|l| l.id == level_id)
        .map(|l| l.objects.iter().flat_map(plumbing::connections).collect())
        .unwrap_or_default()
}

/// Raccord le plus proche de `point` à moins de [`CONNECTION_SNAP`] (REQ-08).
pub fn snap_connection(conns: &[Connection], point: [f64; 2]) -> Option<&Connection> {
    conns
        .iter()
        .map(|c| (dist(c.point, point), c))
        .filter(|(d, _)| *d <= CONNECTION_SNAP)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c)
}

/// Altitudes des points d'un réseau (REQ-07) : premier point à `start_z` ; une évacuation à
/// `slope_pct` descend de la pente fois la longueur en plan de chaque segment ; un point posé
/// sur un raccord prend la hauteur du raccord. Les autres réseaux restent à `start_z`.
pub fn heights(
    points: &[[f64; 2]],
    start_z: f64,
    slope_pct: Option<f64>,
    waste: bool,
    conns: &[Connection],
) -> Vec<[f64; 3]> {
    let on = |p: [f64; 2]| {
        conns
            .iter()
            .find(|c| dist(c.point, p) < 1.0)
            .map(|c| c.height)
    };
    let slope = slope_pct.filter(|_| waste).unwrap_or(0.0) / 100.0;
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(points.len());
    let mut z = start_z;
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            z -= slope * dist(points[i - 1], *p);
        }
        let zi = on(*p).unwrap_or(z);
        if i == 0 {
            z = zi;
        }
        out.push([p[0], p[1], round(zi)]);
    }
    out
}

/// Défaut d'un segment dessiné sur le plan (REQ-10, REQ-11).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IssueMark {
    pub pipe_id: ProjectId,
    /// Segment en défaut (mm) ; tout le tronçon pour un défaut de diamètre.
    pub points: Vec<[f64; 2]>,
    /// Type de défaut (`counter_slope`…) et libellé traduit (`plumb-check-*`).
    pub kind: String,
    pub label: String,
    /// Contre-pente : segment en couleur d'erreur.
    pub error: bool,
}

/// État de plomberie montré sur le plan : défauts et raccords raccordés.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PlumbView {
    pub issues: Vec<IssueMark>,
    /// Pastilles des sanitaires raccordés (REQ-09), au centre de chaque appareil.
    pub connected: Vec<[f64; 2]>,
}

/// Lit les sorties de `plumb.check` et `plumb.pipe.list` pour le niveau.
pub fn view(
    p: &Project,
    level_id: ProjectId,
    check: &Value,
    list: &Value,
    lang: &str,
) -> PlumbView {
    let Some(level) = p.levels.iter().find(|l| l.id == level_id) else {
        return PlumbView::default();
    };
    let issues = check["issues"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| {
            let pipe_id: ProjectId = i["pipe_id"].as_str()?.parse().ok()?;
            let pipe = level.pipes.iter().find(|x| x.id == pipe_id)?;
            let pts: Vec<[f64; 2]> = pipe.points.iter().map(|q| [q[0], q[1]]).collect();
            let points = match i["segment"].as_u64() {
                Some(s) => pts.get(s as usize..s as usize + 2)?.to_vec(),
                None => pts,
            };
            let kind = i["kind"].as_str()?.to_owned();
            let value = i["value"].as_f64().unwrap_or_default();
            let label = plancraft_commands::i18n::translate(
                lang,
                &format!("plumb-check-{kind}"),
                json!({ "value": (value * 100.0).round() / 100.0 })
                    .as_object()
                    .expect("objet"),
            );
            Some(IssueMark {
                pipe_id,
                points,
                error: kind == "counter_slope",
                kind,
                label,
            })
        })
        .collect();
    let mut ids: Vec<ProjectId> = list["pipes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|x| x["connected_to"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str()?.parse().ok())
        .collect();
    ids.sort();
    ids.dedup();
    let connected = level
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .map(|o| o.point)
        .collect();
    PlumbView { issues, connected }
}

impl crate::Desktop {
    /// Outil de geste actif de la commande `command`.
    fn gesture_of(&self, command: &str) -> Option<&crate::gesture::GestureTool> {
        match &self.tool {
            crate::Tool::Gesture(t) if t.command == command => Some(t),
            _ => None,
        }
    }

    /// Projet ouvert et niveau actif, à lire sous le verrou.
    fn with_level<R>(&self, f: impl FnOnce(&Project, ProjectId) -> R) -> Option<R> {
        let level = self.active_level()?;
        let doc = self.doc.clone()?;
        let ws = self.ws();
        let d = ws.doc(&doc).ok()?;
        Some(f(&d.project, level))
    }

    /// Complète l'entrée de `command` (S24.9) : sanitaire dos au mur (REQ-02) et tourné
    /// (REQ-03) ; réseau en 3D, altitudes par la pente et les raccords (REQ-07).
    pub(crate) fn plumb_input(
        &self,
        command: &str,
        params: &mut Map<String, Value>,
        rotation: f64,
        extra: &Map<String, Value>,
    ) {
        if command == FIXTURE {
            if rotation != 0.0 && !params.contains_key("rotation_deg") {
                params.insert("rotation_deg".into(), json!(rotation));
            }
            let (Some(kind), Some(point)) = (
                fixture_kind(params),
                params
                    .get("point")
                    .and_then(|v| serde_json::from_value::<[f64; 2]>(v.clone()).ok()),
            ) else {
                return;
            };
            if !params.contains_key("wall_id") {
                if let Some(Some(w)) =
                    self.with_level(|p, level| fixture_wall(p, level, kind, point))
                {
                    params.insert("wall_id".into(), json!(w));
                }
            }
        }
        if command == PIPE {
            let Some(pts) = params
                .get("points")
                .and_then(|v| serde_json::from_value::<Vec<Vec<f64>>>(v.clone()).ok())
            else {
                return;
            };
            let flat: Vec<[f64; 2]> = pts.iter().map(|q| [q[0], q[1]]).collect();
            let waste = network(params) == Some(PipeNetwork::Waste);
            let start = extra.get(START_Z).and_then(Value::as_f64).unwrap_or(0.0);
            let slope = extra.get(SLOPE).and_then(Value::as_f64);
            let conns = self.with_level(connections).unwrap_or_default();
            params.insert(
                "points".into(),
                json!(heights(&flat, start, slope, waste, &conns)),
            );
        }
    }

    /// Accroche du curseur aux raccords des sanitaires, outil Réseau actif (REQ-08).
    pub(crate) fn plumb_snap(&self, world: [f64; 2]) -> [f64; 2] {
        if self.gesture_of(PIPE).is_none() {
            return world;
        }
        self.with_level(|p, level| snap_connection(&connections(p, level), world).map(|c| c.point))
            .flatten()
            .unwrap_or(world)
    }

    /// Réglage propre à l'outil Réseau (pente, hauteur de départ) : gardé par l'outil, jamais
    /// passé à `tool.set` (ce n'est pas un champ de la commande). `false` : autre paramètre.
    pub(crate) fn set_plumb_param(
        &mut self,
        name: &str,
        value: &Value,
    ) -> Result<bool, crate::UiError> {
        if ![SLOPE, START_Z].contains(&name) || self.gesture_of(PIPE).is_none() {
            return Ok(false);
        }
        let Some(field) = self.plumb_fields().into_iter().find(|f| f.name == name) else {
            return Ok(false);
        };
        // La pente en %, la hauteur dans l'unité du projet, comme les autres longueurs.
        let v = match commandbar::convert(Some(&field), value.clone(), self.length_unit()) {
            None => None,
            Some(v) => match v.as_f64() {
                Some(v) => Some(v),
                None => {
                    let refused = self.refused("", &field, &v, commandbar::is_length(&field));
                    return Err(refused.unwrap_or_else(|| {
                        self.ui_error(
                            "invalid_input",
                            "commandbar-invalid-length",
                            json!({ "text": value }),
                        )
                    }));
                }
            },
        };
        if let crate::Tool::Gesture(t) = &mut self.tool {
            match v {
                Some(v) => t.extra.insert(name.to_owned(), json!(v)),
                None => t.extra.remove(name),
            };
        }
        Ok(true)
    }

    /// Pastilles de l'outil Réseau en plus de celles du schéma : pente et hauteur de départ.
    pub(crate) fn plumb_fields(&self) -> Vec<crate::inspector::Field> {
        let Some(t) = self.gesture_of(PIPE) else {
            return Vec::new();
        };
        let field = |name: &str, key: &str| crate::inspector::Field {
            name: name.to_owned(),
            kind: crate::inspector::FieldKind::Number,
            value: t.extra.get(name).cloned().unwrap_or(Value::Null),
            description: plancraft_commands::i18n::translate(&self.lang, key, &Map::new()),
            minimum: None,
            maximum: None,
            exclusive_minimum: false,
            choices: Vec::new(),
            note: None,
            editable: true,
        };
        vec![
            field(SLOPE, "plumb-tool-slope"),
            field(START_Z, "plumb-tool-start-z"),
        ]
    }

    /// Aperçu de la pose d'un sanitaire : son emprise tournée sous le curseur (REQ-03).
    pub fn fixture_preview(&self) -> Vec<[f64; 2]> {
        let Some(t) = self.gesture_of(FIXTURE) else {
            return Vec::new();
        };
        let (Some(kind), Some(c)) = (fixture_kind(&t.params), self.cursor) else {
            return Vec::new();
        };
        fixture_preview(kind, c, t.rotation_deg)
    }

    /// Couleur de l'aperçu : celle du réseau choisi pour l'outil Réseau (REQ-05).
    pub fn preview_color(&self) -> [u8; 4] {
        self.gesture_of(PIPE)
            .and_then(|t| network(&t.params))
            .map(network_rgba)
            .unwrap_or_else(plancraft_render::interactive::preview_rgba)
    }

    /// Défauts et raccordements montrés sur le plan tant qu'un outil du métier Eau est actif
    /// (REQ-09 à REQ-11) ; relus à chaque image (niveau courant seulement).
    pub fn plumb_view(&self) -> Option<PlumbView> {
        let water = match &self.tool {
            crate::Tool::Gesture(t) => [FIXTURE, PIPE].contains(&t.command),
            _ => false,
        };
        if !water {
            return None;
        }
        let level = self.active_level()?;
        let doc = self.doc.clone()?;
        let mut ws = self.ws();
        let input = json!({ "doc": doc, "level_id": level });
        let check = self
            .registry
            .execute("plumb.check", input.clone(), &mut ws)
            .ok()?
            .output;
        let list = self
            .registry
            .execute("plumb.pipe.list", input, &mut ws)
            .ok()?
            .output;
        let p = &ws.doc(&doc).ok()?.project;
        Some(view(p, level, &check, &list, &self.lang))
    }
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use plumbing::ConnectionKind;

    #[test]
    fn pente_de_2_pour_cent_sur_2_m() {
        let z = heights(&[[0.0, 0.0], [2000.0, 0.0]], 0.0, Some(2.0), true, &[]);
        assert_eq!(z[1][2], -40.0);
        // Eau froide : pas de pente.
        let z = heights(&[[0.0, 0.0], [2000.0, 0.0]], 300.0, Some(2.0), false, &[]);
        assert_eq!(z[1][2], 300.0);
    }

    #[test]
    fn point_sur_un_raccord_prend_sa_hauteur() {
        let c = Connection {
            kind: ConnectionKind::Waste,
            point: [0.0, 0.0],
            height: 450.0,
        };
        let z = heights(
            &[[0.0, 0.0], [1000.0, 0.0], [2000.0, 0.0]],
            0.0,
            Some(2.0),
            true,
            std::slice::from_ref(&c),
        );
        assert_eq!(z[0][2], 450.0);
        assert_eq!(z[1][2], 430.0);
        assert_eq!(z[2][2], 410.0);
        assert!(snap_connection(std::slice::from_ref(&c), [80.0, 0.0]).is_some());
        assert!(snap_connection(&[c], [120.0, 0.0]).is_none());
    }
}
