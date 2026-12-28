//! Nom lisible d'une ligne de métré : catégorie, sorte et matériau dans la langue demandée.
//!
//! Le code de la sorte (`swing`, `cable_1p5mm2`, `waste_elbow_100`…) reste dans `kind`, qui sert
//! aux prix ; il ne s'affiche jamais.

use std::collections::HashMap;

use plancraft_model::Project;
use serde_json::Map;

use crate::i18n::{has_key, translate};

/// Ce qui nomme une ligne ou un total.
#[derive(Clone, Copy)]
pub struct Item<'a> {
    pub category: &'a str,
    pub label: Option<&'a str>,
    pub kind: Option<&'a str>,
    pub material_id: Option<&'a str>,
    pub unit: &'a str,
}

/// Noms des ouvrages d'un projet dans une langue.
pub struct Namer<'a> {
    lang: &'a str,
    /// Nom de chaque matériau du projet et de la bibliothèque.
    materials: HashMap<String, String>,
}

impl<'a> Namer<'a> {
    pub fn new(p: &Project, lang: &'a str) -> Self {
        let materials = crate::material::all(p)
            .into_iter()
            .map(|m| {
                let name = match m.name_key {
                    Some(k) if has_key(lang, &k) => translate(lang, &k, &Map::new()),
                    _ => m.name,
                };
                (m.material_id, name)
            })
            .collect();
        Self { lang, materials }
    }

    /// Texte de la clé, `None` si le catalogue ne l'a pas.
    fn get(&self, key: &str) -> Option<String> {
        (has_key(self.lang, key) || has_key(crate::i18n::DEFAULT_LANG, key))
            .then(|| translate(self.lang, key, &Map::new()))
    }

    /// Nombre d'un code (`2p5`) dans la langue.
    fn number(&self, code: &str) -> String {
        code.replace('p', if self.lang == "en" { "." } else { "," })
    }

    /// Dimensions d'un code (`75x225`).
    fn size(&self, code: &str) -> String {
        code.split('x').collect::<Vec<_>>().join(" × ")
    }

    /// Diamètre d'un tube ou d'un raccord ; `None` s'il n'est pas saisi (`x`).
    fn diameter(&self, code: &str) -> Option<String> {
        let sizes: Vec<String> = code
            .split('x')
            .filter(|d| !d.is_empty())
            .map(|d| self.number(d))
            .collect();
        (!sizes.is_empty()).then(|| format!("DN {}", sizes.join(" × ")))
    }

    /// Protection du tableau : `breaker_16a`, `rcd_ac_30ma_40a`…
    fn protection(&self, kind: &str) -> Option<String> {
        let mut parts = kind.split('_');
        let head = parts.next()?;
        let mut out = vec![match head {
            "breaker" => self.get("takeoff-kind-breaker")?,
            _ => self.get(&format!("elec-panel-equipment-{head}"))?,
        }];
        for part in parts {
            out.push(if let Some(ma) = part.strip_suffix("ma") {
                format!("{} mA", self.number(ma))
            } else if let Some(a) = part
                .strip_suffix('a')
                .filter(|a| a.starts_with(|c: char| c.is_ascii_digit()))
            {
                format!("{} A", self.number(a))
            } else {
                format!(
                    "{} {}",
                    self.get("takeoff-kind-rcd-type")?,
                    part.to_uppercase()
                )
            });
        }
        Some(out.join(", "))
    }

    /// Nom de la sorte et s'il se suffit, sans la catégorie devant.
    fn kind(&self, category: &str, kind: &str) -> Option<(String, bool)> {
        let dashed = kind.replace('_', "-");
        let after = |text: Option<String>| text.map(|t| (t, false));
        let alone = |text: Option<String>| text.map(|t| (t, true));
        match category {
            "door" | "window" | "free_opening" => {
                alone(self.get(&format!("opening-kind-{dashed}")))
            }
            "hvac" | "underfloor_heating" => alone(self.get(&format!("hvac-type-{dashed}"))),
            "electrical_protection" => alone(self.protection(kind)),
            "electrical" => after(self.get(&format!("elec-kind-{dashed}"))),
            "electrical_cable" => after(
                kind.strip_prefix("cable_")
                    .and_then(|k| k.strip_suffix("mm2"))
                    .map(|s| format!("{} mm²", self.number(s))),
            ),
            "plumbing_fixture" => after(self.get(&format!("plumb-fixture-kind-{kind}"))),
            "plumbing_pipe" => {
                let mut parts = kind.splitn(3, '_');
                let mut out = vec![self.get(&format!("legend-pipe-{}", parts.next()?))?];
                out.extend(
                    parts
                        .next()
                        .filter(|m| *m != "x")
                        .map(|m| m.replace('-', " ")),
                );
                out.extend(parts.next().and_then(|d| self.diameter(d)));
                after(Some(out.join(", ")))
            }
            "plumbing_fitting" => {
                let mut parts = kind.splitn(3, '_');
                let mut out = vec![self.get(&format!("legend-pipe-{}", parts.next()?))?];
                out.push(self.get(&format!("takeoff-kind-fitting-{}", parts.next()?))?);
                out.extend(parts.next().and_then(|d| self.diameter(d)));
                after(Some(out.join(", ")))
            }
            "roof_window" => after(self.get(&format!("roof-window-operation-{dashed}"))),
            "framing" => {
                let (member, section) = kind.split_once(':')?;
                let member = self.get(&format!("framing-member-{member}"))?;
                after(Some(format!("{member} {} mm", self.size(section))))
            }
            "floor_layout" => after(Some(format!("{} mm", self.size(kind)))),
            // La catégorie dit déjà tout.
            "railing" if kind == "guard" => None,
            // Coffrage au mur ou sous plafond, escalier, garde-corps, toiture et zinguerie.
            _ => after(self.get(&format!(
                "takeoff-kind-{}-{dashed}",
                category.replace('_', "-")
            ))),
        }
    }

    /// Libellé de prix que l'application a rempli seule pour cet ouvrage : son nom dans cette
    /// langue ou, avant #743, la catégorie suivie du code de la sorte (« Porte · swing »).
    pub fn filled(&self, label: &str, item: Item<'_>) -> bool {
        let coded = |kind| {
            let category = item.category.replace('_', "-");
            self.get(&format!("takeoff-category-{category}"))
                .is_some_and(|c| label == format!("{c} · {kind}"))
        };
        label == self.name(item) || item.kind.is_some_and(coded)
    }

    /// Nom de l'ouvrage : celui saisi pour une forme de métré, sinon composé.
    pub fn name(&self, item: Item<'_>) -> String {
        let dimensions = match (item.label, item.category) {
            // Une fenêtre de toit porte ses dimensions en libellé.
            (Some(l), "roof_window") => Some(format!("{l} mm")),
            (Some(l), _) => return l.to_owned(),
            (None, _) => None,
        };
        // Un garde-corps se compte en longueur et en poteaux.
        let category = match (item.category, item.unit) {
            ("railing", "u") => "railing-posts".to_owned(),
            ("boxing_face", _) => "boxing-face".to_owned(),
            (c, _) => c.replace('_', "-"),
        };
        let kind = item.kind.and_then(|k| {
            self.kind(
                if item.category == "boxing_face" {
                    "boxing"
                } else {
                    item.category
                },
                k,
            )
        });
        let mut parts = Vec::new();
        if !kind.as_ref().is_some_and(|(_, alone)| *alone) {
            parts.push(
                self.get(&format!("takeoff-category-{category}"))
                    .unwrap_or_else(|| item.category.to_owned()),
            );
        }
        parts.extend(kind.map(|(text, _)| text));
        parts.extend(dimensions);
        parts.extend(item.material_id.map(|id| {
            self.materials
                .get(id)
                .cloned()
                .unwrap_or_else(|| id.to_owned())
        }));
        parts.join(" · ")
    }
}
