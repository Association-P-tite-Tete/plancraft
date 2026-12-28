//! Chauffage, ventilation et thermique dans l'interface (S24.20) : niveau d'un équipement posé au
//! sol ou au plafond, champs d'un équipement et sections thermiques de l'inspecteur.
//!
//! Rien ici ne modifie le projet : les champs viennent des schémas de `hvac.update`,
//! `wall.update` (`contact`), `dropceiling.update` (`insulation`), `material.set_thermal`, `opening.set_thermal`,
//! `opening.set_air_transfer` et `room.set_heated` ; chaque saisie appelle la commande de sa section.

use plancraft_commands::description::material_name;
use plancraft_commands::mode::{self, Mode};
use plancraft_commands::notes::language;
use plancraft_commands::view::format_length;
use plancraft_commands::{hvac, thermal, thermal_floor, ventilation};
use plancraft_model::{HvacKind, Project, ProjectId, WallContact};
use serde_json::{json, Map, Value};

use crate::inspector::{self, Field, Section};
use crate::Desktop;

/// Commande des outils d'équipements.
pub const PLACE: &str = "hvac.place";
/// Commande de l'inspecteur d'un équipement.
pub const UPDATE: &str = "hvac.update";

/// Sans mur visé, l'équipement se pose sur le niveau actif, au support par défaut de son type.
pub fn on_level(command: &str, input: &mut Map<String, Value>, level: Option<ProjectId>) {
    let Some(level) = level.filter(|_| command == PLACE) else {
        return;
    };
    let host = input.entry("host").or_insert_with(|| json!({}));
    if let Some(h) = host.as_object_mut() {
        if !h.contains_key("wall_id") {
            h.entry("level_id").or_insert_with(|| json!(level));
        }
    }
}

/// Champs de l'inspecteur d'un équipement (REQ-04) : type et position, enregistrés sous d'autres
/// noms que dans `hvac.update`, et les caractéristiques que son type admet (`props.*`).
pub fn equipment_fields(schema: &Value, fields: Vec<Field>, object: &Value) -> Vec<Field> {
    let kind: Option<HvacKind> = serde_json::from_value(object["kind"].clone()).ok();
    let admitted: Vec<String> = kind
        .map(|k| {
            let list = serde_json::to_value(&hvac::entry(k).props).unwrap_or_default();
            serde_json::from_value(list).unwrap_or_default()
        })
        .unwrap_or_default();
    let mut out = Vec::new();
    for mut f in fields {
        match f.name.as_str() {
            // Sa zone donne sa place et sa taille.
            "position" | "size" if kind == Some(HvacKind::UnderfloorHeating) => continue,
            "type" => f.value = object["kind"].clone(),
            "position" => f.value = object["point"].clone(),
            "props" => {
                f.value = object.clone();
                out.extend(
                    inspector::nested(schema, &f)
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|p| admitted.iter().any(|a| p.name == format!("props.{a}"))),
                );
                continue;
            }
            // L'hôte change en posant l'équipement ailleurs, le contour par commande.
            "host" => continue,
            "zone" if kind != Some(HvacKind::UnderfloorHeating) => continue,
            _ => {}
        }
        out.push(f);
    }
    out.sort_by_key(|f| !f.editable);
    out
}

/// Réglage d'une section : commande, titre, nom montré, entrée fixe, valeurs, champs retenus
/// (vide : tous).
struct Setting {
    command: &'static str,
    title: &'static str,
    suffix: Option<String>,
    name: Option<String>,
    input: Value,
    values: Value,
    only: &'static [&'static str],
    /// Phrase sous le titre.
    note: Option<&'static str>,
}

/// Ce qui touche un mur du côté sans pièce (#696), et ce que ce choix change au contrôle.
fn contact(w: &plancraft_model::Wall) -> Setting {
    Setting {
        command: "wall.update",
        title: "energy-section-contact",
        suffix: None,
        name: None,
        input: json!({ "wall_id": w.id }),
        values: json!({ "contact": w.contact }),
        only: &["contact"],
        note: Some(match w.contact {
            WallContact::OpenAir => "energy-contact-open-air",
            WallContact::HeatedBuilding => "energy-contact-heated-building",
            WallContact::UnheatedBuilding => "energy-contact-unheated-building",
            WallContact::Ground => "energy-contact-ground",
        }),
    }
}

/// Caractéristiques d'un matériau : λ, R et son épaisseur.
fn material(p: &Project, id: String) -> Setting {
    Setting {
        command: "material.set_thermal",
        title: "energy-section-material",
        name: Some(material_name(p, &id)),
        input: json!({ "material_id": id }),
        values: json!(p.thermal.materials.get(&id)),
        suffix: Some(id),
        only: &[],
        // λ appartient au matériau, pas à la dalle ou au mur choisi.
        note: Some("energy-material-shared"),
    }
}

/// Isolant posé sur un faux plafond (#696), qui se corrige ici : un faux plafond ne se choisit pas
/// dans les vues. Sa pièce et sa hauteur le distinguent d'un autre sous le même plancher.
fn ceiling(p: &Project, d: &plancraft_model::DropCeiling) -> Setting {
    let room = (p.levels.iter().flat_map(|l| &l.rooms))
        .find(|r| Some(r.id) == d.room_id)
        .map(|r| r.name.clone());
    let height = format_length(d.height, p.display_units.length, &language(p));
    Setting {
        command: "dropceiling.update",
        title: "energy-section-ceiling",
        suffix: Some(d.id.to_string()),
        name: Some(
            room.into_iter()
                .chain([height])
                .collect::<Vec<_>>()
                .join(", "),
        ),
        input: json!({ "ceiling_id": d.id }),
        values: json!({ "insulation": d.insulation }),
        only: &["insulation"],
        note: Some("energy-ceiling-note"),
    }
}

/// Uw et Sw d'une menuiserie, fenêtre de toit comprise.
fn joinery(p: &Project, id: ProjectId, only: &'static [&'static str]) -> Setting {
    Setting {
        command: "opening.set_thermal",
        title: "energy-section-opening",
        suffix: None,
        name: None,
        input: json!({ "opening_ids": [id] }),
        values: json!(p.thermal.openings.get(&id)),
        only,
        note: None,
    }
}

fn settings(p: &Project, id: ProjectId) -> Vec<Setting> {
    let mut out = Vec::new();
    for level in &p.levels {
        if let Some(room) = level.rooms.iter().find(|r| r.id == id) {
            out.push(Setting {
                command: "room.set_heated",
                title: "energy-section-room",
                suffix: None,
                name: None,
                input: json!({ "room_ids": [id] }),
                values: json!({ "heated": thermal::is_heated(p, level, room) }),
                only: &[],
                note: None,
            });
            let over: Vec<_> = thermal_floor::ceilings_over(level, room).collect();
            out.extend(over.iter().map(|d| ceiling(p, d)));
            if over.iter().any(|d| d.insulation > 0.0) {
                out.push(material(p, thermal_floor::CEILING_WOOL.to_owned()));
            }
        }
        if let Some(s) = level.slabs.iter().find(|s| s.id == id) {
            let list = p.floor_types.iter().find(|t| Some(t.id) == s.floortype_id);
            // L'isolant des faux plafonds posés dessous compte dans la même paroi.
            let under = thermal_floor::ceilings_under(p, s.id);
            out.extend(under.iter().map(|d| ceiling(p, d)));
            let wool = (!under.is_empty()).then_some(thermal_floor::CEILING_WOOL);
            let mut seen: Vec<&str> = Vec::new();
            for m in list
                .iter()
                .flat_map(|t| &t.layers)
                .map(|l| l.material_id.as_str())
                .chain(wool)
            {
                if !seen.contains(&m) {
                    seen.push(m);
                    out.push(material(p, m.to_owned()));
                }
            }
        }
        let mut lights = level.roofs.iter().flat_map(|r| &r.windows);
        if lights.any(|w| w.id == id) {
            out.push(joinery(p, id, &[]));
        }
        for w in &level.walls {
            if w.id == id {
                out.push(contact(w));
                out.extend(wall_materials(p, w).into_iter().map(|m| material(p, m)));
            }
            // Une ouverture libre n'a ni menuiserie ni vantail.
            let Some(o) = w.openings.iter().find(|o| o.id == id && !o.kind.is_free()) else {
                continue;
            };
            let door = ventilation::is_door(o.kind);
            // Le facteur solaire concerne le vitrage.
            out.push(joinery(p, id, if door { &["uw"] } else { &[] }));
            if door {
                let air = p.ventilation.doors.get(&id).cloned().unwrap_or_default();
                out.push(Setting {
                    command: "opening.set_air_transfer",
                    title: "energy-section-air",
                    suffix: None,
                    name: None,
                    input: json!({ "opening_ids": [id] }),
                    values: json!({ "undercut_mm": air.undercut_mm, "grille": air.grille }),
                    only: &[],
                    note: None,
                });
            }
        }
    }
    out
}

/// Matériaux des couches du mur et de ses doublages, chacun une fois.
fn wall_materials(p: &Project, w: &plancraft_model::Wall) -> Vec<String> {
    let mut at = vec![w.length() / 2.0];
    for l in &w.linings {
        let (a, b) = (l.from.unwrap_or(0.0), l.to.unwrap_or(w.length()));
        at.push((a + b) / 2.0);
    }
    let mut out: Vec<String> = Vec::new();
    for t in at {
        for m in thermal::layers_at(p, w, t)
            .into_iter()
            .filter_map(|l| l.material_id)
        {
            if !out.contains(&m) {
                out.push(m);
            }
        }
    }
    out
}

impl Desktop {
    /// Sections thermiques et de ventilation de l'objet `id` (REQ-05 à REQ-08), pour les
    /// commandes que le mode montre.
    pub(crate) fn energy_sections(&self, doc: &str, id: ProjectId, mode: Mode) -> Vec<Section> {
        let ws = self.ws();
        let Ok(p) = ws.doc(doc).map(|d| &d.project) else {
            return Vec::new();
        };
        let list = settings(p, id);
        list.into_iter()
            .filter(|s| mode::command_mark(s.command).is_none_or(|m| mode::shows(mode, m)))
            .filter_map(|s| {
                let schema = self.registry.input_schema(s.command).ok()?;
                let input = s.input.as_object().cloned().unwrap_or_default();
                let mut fields = inspector::all_fields(schema, &s.values);
                fields.retain(|f| {
                    !input.contains_key(&f.name)
                        && (s.only.is_empty() || s.only.contains(&f.name.as_str()))
                });
                // Un isolant accepte un λ plus petit que le schéma : le refus doit dire sa limite.
                if let Some(m) = &s.suffix {
                    for f in fields.iter_mut().filter(|f| f.name == "lambda_w_mk") {
                        f.maximum = Some(thermal::lambda_max(p, m));
                    }
                }
                Some(Section {
                    id: match &s.suffix {
                        Some(x) => format!("{}#{x}", s.command),
                        None => s.command.to_owned(),
                    },
                    command: s.command.to_owned(),
                    title: s.title,
                    name: s.name,
                    note: s.note,
                    input,
                    fields,
                })
            })
            .collect()
    }
}
