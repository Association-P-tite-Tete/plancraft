//! Textes de la brochure (S11.10/REQ-11) : clés `dossier-visit-*`, nombres, unités et listes
//! dans la langue du document. Aucun modèle génératif.

use plancraft_commands::i18n::{has_key, translate};
use plancraft_geom::Point;
use plancraft_model::{Level, LevelKind, Project, Room};
use serde_json::{Map, Value};

/// Espace insécable.
const NB: char = '\u{a0}';

/// Langue du document et mise en forme.
#[derive(Debug, Clone)]
pub struct Words {
    pub lang: String,
}

impl Words {
    pub fn t(&self, key: &str) -> String {
        self.f(key, Value::Null)
    }

    /// Texte `dossier-visit-<key>` avec ses valeurs.
    pub fn f(&self, key: &str, params: Value) -> String {
        let m = match params {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        self.glue(&translate(&self.lang, &format!("dossier-visit-{key}"), &m))
    }

    pub fn has(&self, key: &str) -> bool {
        has_key(&self.lang, &format!("dossier-visit-{key}"))
    }

    /// Ponctuation double française : jamais seule en début de ligne.
    fn glue(&self, s: &str) -> String {
        // Fluent isole les valeurs par des marques de direction, inutiles ici.
        let mut s = s.replace(['\u{2068}', '\u{2069}'], "");
        if self.lang == "fr" {
            for c in [':', ';', '?', '!', '»'] {
                s = s.replace(&format!(" {c}"), &format!("{NB}{c}"));
            }
            s = s.replace("« ", &format!("«{NB}"));
            // Un nombre reste avec ses deux-points.
            for d in '0'..='9' {
                s = s.replace(&format!(": {d}"), &format!(":{NB}{d}"));
            }
        }
        s
    }

    /// Nombre à `digits` décimales au plus, zéros finals retirés.
    pub fn number(&self, v: f64, digits: usize) -> String {
        let s = format!("{v:.digits$}");
        let s = if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            s
        };
        self.comma(s)
    }

    fn comma(&self, s: String) -> String {
        if self.lang == "fr" {
            s.replace('.', ",")
        } else {
            s
        }
    }

    /// Surface en mm², une décimale ; un terrain s'écrit sans décimale.
    pub fn m2(&self, mm2: f64) -> String {
        let v = mm2 / 1.0e6;
        if v >= 100.0 && (v - v.round()).abs() < 0.05 {
            return format!("{v:.0}{NB}m²");
        }
        format!("{}{NB}m²", self.comma(format!("{v:.1}")))
    }

    pub fn m(&self, mm: f64) -> String {
        format!("{}{NB}m", self.comma(format!("{:.2}", mm / 1000.0)))
    }

    pub fn cm(&self, mm: f64) -> String {
        format!("{}{NB}cm", self.number(mm / 10.0, 1))
    }

    pub fn mm(&self, mm: f64) -> String {
        format!("{}{NB}mm", self.number(mm, 1))
    }

    /// « 1,20 × 1,35 m ».
    pub fn size(&self, a: f64, b: f64) -> String {
        let n = |v: f64| self.comma(format!("{:.2}", v / 1000.0));
        format!("{}{NB}×{NB}{}{NB}m", n(a), n(b))
    }

    /// « a, b et c ».
    pub fn list(&self, items: &[String]) -> String {
        match items {
            [] => String::new(),
            [a] => a.clone(),
            [head @ .., last] => {
                format!("{} {} {last}", head.join(", "), self.t("and"))
            }
        }
    }

    /// Titre d'une pièce : article et nom, majuscule au début
    /// (« La cuisine »), ou nom tel quel s'il n'a pas d'article connu.
    pub fn heading(&self, r: &Room) -> String {
        let s = self.the(r);
        if s.contains(r.name.as_str()) && self.low(&r.name) != r.name {
            return r.name.clone();
        }
        let mut c = s.chars();
        c.next()
            .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
    }

    /// Date `2026-12-22` en toutes lettres.
    pub fn date(&self, iso: &str) -> String {
        let mut it = iso.split('-');
        let (Some(y), Some(m), Some(d)) = (it.next(), it.next(), it.next()) else {
            return iso.to_owned();
        };
        let months = self.t("months");
        let Some(month) = m
            .parse::<usize>()
            .ok()
            .and_then(|m| months.split(',').nth(m.checked_sub(1)?))
        else {
            return iso.to_owned();
        };
        let day = d.trim_start_matches('0');
        self.f(
            "date",
            serde_json::json!({ "day": day, "month": month.trim(), "year": y }),
        )
    }

    /// Première lettre en minuscule, sauf un sigle ou un mot suivi d'un numéro (« WC », « R+1 »).
    pub fn low(&self, s: &str) -> String {
        let mut it = s.chars();
        let (Some(a), b) = (it.next(), it.next()) else {
            return String::new();
        };
        if b.is_none_or(|b| !b.is_lowercase() && b != '\'') {
            return s.to_owned();
        }
        a.to_lowercase().chain(s.chars().skip(1)).collect()
    }

    /// Phrase : majuscule au début, point à la fin.
    pub fn sentence(&self, s: &str) -> String {
        let mut it = s.chars();
        let Some(a) = it.next() else {
            return String::new();
        };
        let mut out: String = a.to_uppercase().chain(it).collect();
        if !out.ends_with(['.', '!', '?']) {
            out.push('.');
        }
        out
    }

    /// Nom d'un matériau de la bibliothèque ou du projet.
    pub fn material(&self, p: &Project, id: &str) -> String {
        let key = format!("material-builtin-{}", id.replace('_', "-"));
        if has_key(&self.lang, &key) {
            return self.glue(&translate(&self.lang, &key, &Map::new()));
        }
        plancraft_commands::material::all(p)
            .into_iter()
            .find(|m| m.material_id == id)
            .map_or_else(|| id.to_owned(), |m| m.name)
    }

    pub fn worktop(&self, p: &Project, id: &str) -> String {
        let key = format!("kitchen-worktop-material-{}", id.replace('_', "-"));
        if has_key(&self.lang, &key) {
            return self.glue(&translate(&self.lang, &key, &Map::new()));
        }
        self.material(p, id)
    }

    /// Nom d'un niveau pour un visiteur : « Rez-de-chaussée », « Étage 2 ».
    pub fn level(&self, p: &Project, l: &Level) -> String {
        let key = match l.kind {
            LevelKind::Cellar => "level-cellar",
            LevelKind::Basement => "level-basement",
            LevelKind::GroundFloor => "level-ground",
            LevelKind::Attic => "level-attic",
            LevelKind::Storey => {
                let mut z: Vec<f64> = p
                    .levels
                    .iter()
                    .filter(|x| x.kind == LevelKind::Storey)
                    .map(|x| x.elevation)
                    .collect();
                if z.len() > 1 {
                    z.sort_by(f64::total_cmp);
                    let n = z.iter().filter(|x| **x <= l.elevation).count();
                    return self.f("level-storey-n", serde_json::json!({ "n": n }));
                }
                "level-storey"
            }
        };
        self.t(key)
    }

    /// Pièce dans une phrase : « le séjour », ou son nom entre guillemets si l'article du nom
    /// n'est pas dans la liste de la langue (`dossier-visit-articles`).
    pub fn the(&self, r: &Room) -> String {
        let name = self.low(&r.name);
        let first = name.split([' ', '\'']).next().unwrap_or_default();
        for entry in self.t("articles").split(',') {
            let entry = entry.trim();
            let cut = entry.rfind([' ', '\'', '’']).map_or(0, |i| {
                i + entry[i..].chars().next().map_or(1, char::len_utf8)
            });
            let (article, noun) = entry.split_at(cut);
            if noun == first || noun == "*" {
                return format!("{article}{name}");
            }
        }
        self.f("quoted", serde_json::json!({ "name": r.name }))
    }

    /// Orientation d'une façade tournée vers `n` : « au sud ».
    pub fn compass(&self, p: &Project, n: Point) -> String {
        const KEYS: [&str; 8] = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];
        let az = n[0].atan2(n[1]).to_degrees() - p.site.north_deg.unwrap_or(0.0);
        let i = (az.rem_euclid(360.0) / 45.0).round() as usize % 8;
        self.t(&format!("facing-{}", KEYS[i]))
    }
}
