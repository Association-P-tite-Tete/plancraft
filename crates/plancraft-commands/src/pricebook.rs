//! Bordereau de prix unitaires (S17.4) : `pricebook.set`, `pricebook.import`, `pricebook.list`,
//! `pricebook.restore` ; `pricebook.freeze` fige en une opération les prix utilisés (S24.12).
//!
//! Deux bordereaux : la bibliothèque de l'utilisateur, dans le stockage de l'application
//! ([`USER_PRICES_KEY`], hors du fichier projet, REQ-02), et la copie datée du projet
//! (`Project::prices`, REQ-03). Un prix est copié dans le projet par `pricebook.set` en portée
//! `project` : avec son seul code, il reprend le prix de la bibliothèque. `estimate.build` lit
//! d'abord le projet, puis la bibliothèque.
//!
//! Un prix lié à une catégorie de métré doit avoir l'unité de la règle de cette catégorie
//! (REQ-08, `unit_mismatch`). Les montants sont des centimes entiers (REQ-10).

use plancraft_model::{Price, PriceUnit};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::template::present;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Clé du stockage de l'application qui garde la bibliothèque de prix de l'utilisateur.
pub const USER_PRICES_KEY: &str = "pricebook/prices.json";

/// Bordereau visé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Bibliothèque de l'utilisateur, commune à tous ses projets.
    User,
    /// Prix copiés dans le projet (`doc` requis).
    Project,
}

#[derive(Serialize, Deserialize)]
struct PricesFile {
    prices: Vec<Price>,
}

/// Bibliothèque de l'utilisateur ; vide si le stockage n'en a pas.
pub fn user_prices(ws: &Workspace) -> Vec<Price> {
    ws.env()
        .data_read(USER_PRICES_KEY)
        .ok()
        .and_then(|b| serde_json::from_slice::<PricesFile>(&b).ok())
        .map(|f| f.prices)
        .unwrap_or_default()
}

fn write_user_prices(ws: &Workspace, prices: Vec<Price>) -> Result<(), CommandError> {
    let bytes = serde_json::to_vec_pretty(&PricesFile { prices }).expect("prix sérialisables");
    ws.env()
        .data_write(USER_PRICES_KEY, &bytes)
        .map_err(|e| e.into_command_error())
}

fn doc_required(command: &str) -> CommandError {
    crate::wall::invalid(command, "/doc").param("detail", "doc requis en portée project")
}

/// Bordereau de la portée.
fn read(
    ws: &Workspace,
    scope: Scope,
    doc: Option<&str>,
    command: &str,
) -> Result<Vec<Price>, CommandError> {
    match scope {
        Scope::User => Ok(user_prices(ws)),
        Scope::Project => {
            let doc = doc.ok_or_else(|| doc_required(command))?;
            Ok(ws.doc(doc)?.project.prices.clone())
        }
    }
}

/// Remplace le bordereau de la portée (trié par code) et rend l'annulation.
fn write(
    ws: &mut Workspace,
    scope: Scope,
    doc: Option<String>,
    mut prices: Vec<Price>,
) -> Result<Inverse, CommandError> {
    prices.sort_by(|a, b| a.code.cmp(&b.code));
    let before = match scope {
        Scope::User => {
            let before = user_prices(ws);
            write_user_prices(ws, prices)?;
            before
        }
        Scope::Project => {
            let d = doc
                .as_deref()
                .ok_or_else(|| doc_required(PricebookRestore::NAME))?;
            std::mem::replace(&mut ws.doc_mut(d)?.project.prices, prices)
        }
    };
    Ok(Inverse::new(
        PricebookRestore::NAME,
        RestoreInput {
            doc,
            scope,
            prices: before,
        },
    ))
}

/// Unité de métré de la catégorie, d'après les règles en vigueur.
fn rule_unit(ws: &Workspace, category: &str) -> Option<String> {
    crate::takeoff::rules(ws, &[])
        .into_iter()
        .find(|r| r.category == category)
        .map(|r| r.unit)
}

fn unit_mismatch(category: &str, price: PriceUnit, takeoff: &str, path: &str) -> CommandError {
    CommandError::new("unit_mismatch")
        .param("category", category.to_owned())
        .param("price_unit", price.as_str().to_owned())
        .param("takeoff_unit", takeoff.to_owned())
        .at(path)
}

/// Taux en pour cent valide : de 0 à 100, au centième au plus.
pub fn valid_rate(r: f64) -> bool {
    r.is_finite() && (0.0..=100.0).contains(&r) && ((r * 100.0).round() - r * 100.0).abs() < 1e-6
}

fn valid_code(c: &str) -> bool {
    let c = c.trim();
    !c.is_empty() && c.chars().count() <= 64 && !c.chars().any(char::is_control)
}

/// Contrôle d'un prix complet ; `Err((champ, code))`.
fn check(ws: &Workspace, p: &Price) -> Result<(), (&'static str, CommandError)> {
    let bad = |field: &'static str, detail: &str| {
        (
            field,
            crate::wall::invalid("pricebook.set", &format!("/{field}"))
                .param("detail", detail.to_owned()),
        )
    };
    if !valid_code(&p.code) {
        return Err(bad("code", "code de 1 à 64 caractères"));
    }
    if p.label.trim().is_empty() {
        return Err(bad("label", "libellé requis"));
    }
    if p.unit_price_cents < 0 {
        return Err(bad("unit_price_cents", "prix positif attendu"));
    }
    if !valid_rate(p.vat_rate) {
        return Err(bad("vat_rate", "taux de 0 à 100, au centième"));
    }
    if let Some(c) = &p.category {
        if let Some(u) = rule_unit(ws, c) {
            if u != p.unit.as_str() {
                return Err(("unit", unit_mismatch(c, p.unit, &u, "/unit")));
            }
        }
    }
    Ok(())
}

// --- pricebook.set ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé, requis en portée `project`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    pub scope: Scope,
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<PriceUnit>,
    /// Prix unitaire hors taxes, en centimes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0))]
    pub unit_price_cents: Option<i64>,
    /// Taux de TVA en pour cent (`20`, `10`, `5.5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vat_rate: Option<f64>,
    /// Catégorie de métré ; `null` l'efface ; absente : inchangée.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub category: Option<Option<String>>,
    /// Matériau des lignes visées ; `null` l'efface.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub material_id: Option<Option<String>>,
    /// Sorte des lignes visées ; `null` l'efface.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub kind: Option<Option<String>>,
    /// Date de copie imposée, `AAAA-MM-JJ` (rejeu) ; par défaut aujourd'hui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_on: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetOutput {
    pub code: String,
    /// Prix enregistré.
    pub price: Price,
}

/// Jour de copie dans un projet : celui du rejeu, sinon aujourd'hui.
fn copy_day(ws: &Workspace, given: Option<&str>, name: &str) -> Result<String, CommandError> {
    let Some(day) = given else {
        return Ok(ws.now().0[..10].to_owned());
    };
    let digits = |c: &u8, i: usize| match i {
        4 | 7 => *c == b'-',
        _ => c.is_ascii_digit(),
    };
    if day.len() != 10 || !day.bytes().enumerate().all(|(i, c)| digits(&c, i)) {
        return Err(crate::wall::invalid(name, "/copied_on"));
    }
    Ok(day.to_owned())
}

/// Entrée notée dans l'historique : rétablir garde la date de copie.
fn with_day(input: &Value, day: Option<&str>) -> Value {
    let mut v = input.clone();
    if let Some(day) = day {
        v["copied_on"] = day.into();
    }
    v
}

pub struct PricebookSet;
impl CommandInfo for PricebookSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "pricebook.set";
    const SUMMARY_KEY: &'static str = "pricebook-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "invalid_input",
        "unit_mismatch",
        "io_error",
    ];
}
impl Mutation<Workspace> for PricebookSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<Done<SetOutput>, CommandError> {
        let mut prices = read(ws, input.scope, input.doc.as_deref(), Self::NAME)?;
        let code = input.code.trim().to_owned();
        let today = copy_day(ws, input.copied_on.as_deref(), Self::NAME)?;
        let existing = prices.iter().position(|p| p.code == code);
        // Base : le prix du bordereau, sinon (portée projet) celui de la bibliothèque.
        let base = match existing {
            Some(i) => Some(prices[i].clone()),
            None if input.scope == Scope::Project => {
                user_prices(ws).into_iter().find(|p| p.code == code)
            }
            None => None,
        };
        let mut price = match base {
            Some(p) => p,
            None => {
                let missing: Vec<&str> = [
                    ("label", input.label.is_none()),
                    ("unit", input.unit.is_none()),
                    ("unit_price_cents", input.unit_price_cents.is_none()),
                    ("vat_rate", input.vat_rate.is_none()),
                ]
                .into_iter()
                .filter_map(|(f, m)| m.then_some(f))
                .collect();
                if let Some(f) = missing.first() {
                    return Err(crate::wall::invalid(Self::NAME, &format!("/{f}")).param(
                        "detail",
                        format!("nouveau prix : {} requis", missing.join(", ")),
                    ));
                }
                Price {
                    code: code.clone(),
                    label: String::new(),
                    unit: PriceUnit::U,
                    unit_price_cents: 0,
                    vat_rate: 0.0,
                    category: None,
                    material_id: None,
                    kind: None,
                    copied_on: None,
                }
            }
        };
        price.code = code.clone();
        if let Some(v) = input.label {
            price.label = v.trim().to_owned();
        }
        if let Some(v) = input.unit {
            price.unit = v;
        }
        if let Some(v) = input.unit_price_cents {
            price.unit_price_cents = v;
        }
        if let Some(v) = input.vat_rate {
            price.vat_rate = v;
        }
        if let Some(v) = input.category {
            price.category = v;
        }
        if let Some(v) = input.material_id {
            price.material_id = v;
        }
        if let Some(v) = input.kind {
            price.kind = v;
        }
        price.copied_on = (input.scope == Scope::Project).then(|| today.clone());
        check(ws, &price).map_err(|(_, e)| e)?;
        match existing {
            Some(i) => prices[i] = price.clone(),
            None => prices.push(price.clone()),
        }
        let inverse = write(ws, input.scope, input.doc, prices)?;
        Ok(Done {
            output: SetOutput { code, price },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &SetOutput) -> Value {
        // Prix complet : le rétablir ne relit pas la bibliothèque de l'utilisateur.
        let mut v = with_day(input, output.price.copied_on.as_deref());
        let p = &output.price;
        v["label"] = p.label.clone().into();
        v["unit"] = serde_json::to_value(p.unit).unwrap_or_default();
        v["unit_price_cents"] = p.unit_price_cents.into();
        v["vat_rate"] = p.vat_rate.into();
        v["category"] = p.category.clone().into();
        v["material_id"] = p.material_id.clone().into();
        v["kind"] = p.kind.clone().into();
        v
    }
}

// --- pricebook.import ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Document visé, requis en portée `project`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    pub scope: Scope,
    /// Fichier CSV de l'hôte ; ou bien `content`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Texte CSV, à la place de `path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Date de copie imposée, `AAAA-MM-JJ` (rejeu) ; par défaut aujourd'hui.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_on: Option<String>,
}

/// Ligne refusée d'un import (REQ-09).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Rejected {
    /// Numéro de ligne dans le fichier, en-tête compris (en-tête = 1).
    pub line: usize,
    /// `invalid_row`, `invalid_code`, `duplicate_code`, `invalid_label`, `invalid_unit`,
    /// `invalid_price`, `invalid_vat_rate` ou `unit_mismatch`.
    pub code: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ImportOutput {
    pub created: usize,
    pub updated: usize,
    pub rejected: Vec<Rejected>,
    /// Date de copie, gardée pour le rejeu.
    #[serde(skip)]
    #[schemars(skip)]
    copied_on: Option<String>,
    /// Texte lu, gardé pour le rejeu.
    #[serde(skip)]
    #[schemars(skip)]
    text: String,
}

fn invalid_csv(detail: &str) -> CommandError {
    CommandError::new("invalid_csv").param("detail", detail.to_owned())
}

/// Champs d'une ligne CSV : séparateur donné, guillemets doubles (`""` = guillemet).
fn split(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_owned()).collect()
}

/// Nombre décimal à virgule ou point, `max` décimales au plus, en entier × 10^max (`32,5` → 3250
/// pour max = 2). Espaces, `€` et `%` ignorés.
pub fn parse_fixed(s: &str, max: u32) -> Option<i64> {
    let t: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '€' && *c != '%' && *c != '\u{a0}')
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let (int, frac) = t.split_once('.').unwrap_or((&t, ""));
    if int.is_empty() && frac.is_empty()
        || !int.chars().all(|c| c.is_ascii_digit())
        || !frac.chars().all(|c| c.is_ascii_digit())
        || frac.len() > max as usize
        || int.len() > 12
    {
        return None;
    }
    let scale = 10i64.pow(max);
    let i: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let f: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse::<i64>().ok()? * 10i64.pow(max - frac.len() as u32)
    };
    Some(i * scale + f)
}

/// Colonne d'en-tête reconnue (noms anglais ou français, sans accents ni casse).
fn column(name: &str) -> Option<&'static str> {
    let n: String = name
        .trim()
        .trim_start_matches('\u{feff}')
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' => 'e',
            ' ' | '-' => '_',
            c => c,
        })
        .collect();
    Some(match n.as_str() {
        "code" => "code",
        "label" | "libelle" | "designation" => "label",
        "unit" | "unite" => "unit",
        "unit_price" | "prix" | "prix_unitaire" | "prix_ht" | "prix_unitaire_ht" | "pu_ht" => {
            "unit_price"
        }
        "vat_rate" | "vat" | "tva" | "taux_tva" => "vat_rate",
        "category" | "categorie" => "category",
        "material_id" | "materiau" => "material_id",
        "kind" | "sorte" => "kind",
        _ => return None,
    })
}

/// Prix lus d'un CSV, et lignes refusées.
fn parse_csv(ws: &Workspace, text: &str) -> Result<(Vec<Price>, Vec<Rejected>), CommandError> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty());
    let (_, header) = lines.next().ok_or_else(|| invalid_csv("fichier vide"))?;
    let sep = [';', '\t', ',']
        .into_iter()
        .max_by_key(|s| header.matches(*s).count())
        .unwrap_or(';');
    let cols: Vec<Option<&str>> = split(header, sep).iter().map(|c| column(c)).collect();
    let at = |name: &str| cols.iter().position(|c| *c == Some(name));
    let required = ["code", "label", "unit", "unit_price", "vat_rate"];
    let missing: Vec<&str> = required.into_iter().filter(|c| at(c).is_none()).collect();
    if !missing.is_empty() {
        return Err(invalid_csv(&format!(
            "colonnes manquantes : {}",
            missing.join(", ")
        )));
    }
    let idx = |name: &str| at(name).expect("colonne requise");
    let mut prices: Vec<Price> = Vec::new();
    let mut rejected = Vec::new();
    for (i, raw) in lines {
        let line = i + 1;
        let f = split(raw, sep);
        let reject = |code: &str, rejected: &mut Vec<Rejected>| {
            rejected.push(Rejected {
                line,
                code: code.to_owned(),
            })
        };
        if f.len() < cols.len() {
            reject("invalid_row", &mut rejected);
            continue;
        }
        let get = |name: &str| at(name).map(|k| f[k].clone()).filter(|v| !v.is_empty());
        let code = f[idx("code")].clone();
        if !valid_code(&code) {
            reject("invalid_code", &mut rejected);
            continue;
        }
        if prices.iter().any(|p| p.code == code) {
            reject("duplicate_code", &mut rejected);
            continue;
        }
        let label = f[idx("label")].clone();
        if label.is_empty() {
            reject("invalid_label", &mut rejected);
            continue;
        }
        let unit = f[idx("unit")]
            .to_lowercase()
            .replace('²', "2")
            .replace('³', "3");
        let Some(unit) = PriceUnit::parse(&unit) else {
            reject("invalid_unit", &mut rejected);
            continue;
        };
        let Some(cents) = parse_fixed(&f[idx("unit_price")], 2) else {
            reject("invalid_price", &mut rejected);
            continue;
        };
        let Some(rate) = parse_fixed(&f[idx("vat_rate")], 2).filter(|r| *r <= 10_000) else {
            reject("invalid_vat_rate", &mut rejected);
            continue;
        };
        let price = Price {
            code,
            label,
            unit,
            unit_price_cents: cents,
            vat_rate: rate as f64 / 100.0,
            category: get("category"),
            material_id: get("material_id"),
            kind: get("kind"),
            copied_on: None,
        };
        if let Err((field, e)) = check(ws, &price) {
            reject(
                if e.code == "unit_mismatch" {
                    "unit_mismatch"
                } else {
                    match field {
                        "code" => "invalid_code",
                        "label" => "invalid_label",
                        "unit_price_cents" => "invalid_price",
                        "vat_rate" => "invalid_vat_rate",
                        _ => "invalid_row",
                    }
                },
                &mut rejected,
            );
            continue;
        }
        prices.push(price);
    }
    Ok((prices, rejected))
}

pub struct PricebookImport;
impl CommandInfo for PricebookImport {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "pricebook.import";
    const SUMMARY_KEY: &'static str = "pricebook-import-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "invalid_input", "invalid_csv", "io_error"];
}
impl Mutation<Workspace> for PricebookImport {
    fn run(
        &self,
        input: ImportInput,
        ws: &mut Workspace,
    ) -> Result<Done<ImportOutput>, CommandError> {
        let text = match (&input.path, &input.content) {
            (Some(path), None) => {
                let bytes = ws
                    .env()
                    .read_file(path)
                    .map_err(|e| e.into_command_error())?;
                String::from_utf8(bytes).map_err(|_| invalid_csv("fichier non UTF-8"))?
            }
            (None, Some(c)) => c.clone(),
            _ => {
                return Err(crate::wall::invalid(Self::NAME, "/path")
                    .param("detail", "path ou content, l'un des deux"))
            }
        };
        let mut prices = read(ws, input.scope, input.doc.as_deref(), Self::NAME)?;
        let (read_prices, rejected) = parse_csv(ws, &text)?;
        let today = copy_day(ws, input.copied_on.as_deref(), Self::NAME)?;
        let (mut created, mut updated) = (0, 0);
        for mut p in read_prices {
            if input.scope == Scope::Project {
                p.copied_on = Some(today.clone());
            }
            match prices.iter_mut().find(|x| x.code == p.code) {
                Some(x) => {
                    *x = p;
                    updated += 1;
                }
                None => {
                    prices.push(p);
                    created += 1;
                }
            }
        }
        let inverse = write(ws, input.scope, input.doc, prices)?;
        Ok(Done {
            output: ImportOutput {
                created,
                updated,
                rejected,
                copied_on: (input.scope == Scope::Project).then_some(today),
                text,
            },
            inverse,
        })
    }

    /// Rejeu sans relire le fichier : son texte est noté à la place de son chemin.
    fn recorded_input(&self, input: &Value, output: &ImportOutput) -> Value {
        let mut v = with_day(input, output.copied_on.as_deref());
        if let Some(o) = v.as_object_mut() {
            o.remove("path");
            o.insert("content".into(), output.text.clone().into());
        }
        v
    }
}

// --- pricebook.list --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé, requis en portée `project`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    pub scope: Scope,
    /// Seuls les prix de cette catégorie de métré.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub items: Vec<Price>,
}

pub struct PricebookList;
impl CommandInfo for PricebookList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "pricebook.list";
    const SUMMARY_KEY: &'static str = "pricebook-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}
impl Query<Workspace> for PricebookList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let mut items = read(ws, input.scope, input.doc.as_deref(), Self::NAME)?;
        items.retain(|p| {
            input
                .category
                .as_ref()
                .is_none_or(|c| p.category.as_ref() == Some(c))
        });
        Ok(ListOutput { items })
    }
}

// --- pricebook.restore -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé, requis en portée `project`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    pub scope: Scope,
    /// Bordereau complet, tel quel.
    pub prices: Vec<Price>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RestoreOutput {
    pub count: usize,
}

pub struct PricebookRestore;
impl CommandInfo for PricebookRestore {
    type Input = RestoreInput;
    type Output = RestoreOutput;
    const NAME: &'static str = "pricebook.restore";
    const SUMMARY_KEY: &'static str = "pricebook-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input", "io_error"];
}
impl Mutation<Workspace> for PricebookRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<RestoreOutput>, CommandError> {
        if input.scope == Scope::Project && input.doc.is_none() {
            return Err(doc_required(Self::NAME));
        }
        let count = input.prices.len();
        let inverse = write(ws, input.scope, input.doc, input.prices)?;
        Ok(Done {
            output: RestoreOutput { count },
            inverse,
        })
    }
}

/// Prix d'un bordereau par code.
// --- pricebook.freeze ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreezeInput {
    /// Document visé.
    pub doc: String,
    /// Codes à figer ; absents : tous les codes des lignes de `estimate.build`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codes: Option<Vec<String>>,
    /// Réservé à l'historique : prix déjà copiés, rejoués sans relire la bibliothèque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<Vec<Price>>,
}

/// Prix copié dans le projet.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Frozen {
    pub code: String,
    pub unit_price_cents: i64,
    /// Date de copie (`AAAA-MM-JJ`).
    pub copied_on: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct FreezeOutput {
    pub frozen: Vec<Frozen>,
    /// Codes sans prix dans la bibliothèque de l'utilisateur, laissés tels quels.
    pub skipped: Vec<String>,
    #[serde(skip)]
    #[schemars(skip)]
    resolved: Vec<Price>,
}

/// Fige les prix (S24.12/REQ-07, REQ-08, REQ-10) : copie dans le projet, datés du jour, les prix
/// de la bibliothèque de l'utilisateur des codes utilisés par l'estimation, en une seule
/// opération annulable. Les prix ne se figent que sur demande (décision du 2026-12-14).
pub struct PricebookFreeze;
impl CommandInfo for PricebookFreeze {
    type Input = FreezeInput;
    type Output = FreezeOutput;
    const NAME: &'static str = "pricebook.freeze";
    const SUMMARY_KEY: &'static str = "pricebook-freeze-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "nothing_to_freeze", "io_error"];
}
impl Mutation<Workspace> for PricebookFreeze {
    fn run(
        &self,
        input: FreezeInput,
        ws: &mut Workspace,
    ) -> Result<Done<FreezeOutput>, CommandError> {
        let mut prices = ws.doc(&input.doc)?.project.prices.clone();
        let replayed = input.resolved.is_some();
        let library = input.resolved.unwrap_or_else(|| user_prices(ws));
        let codes: Vec<String> = match input.codes {
            _ if replayed => library.iter().map(|p| p.code.clone()).collect(),
            Some(codes) => codes.iter().map(|c| c.trim().to_owned()).collect(),
            None => {
                let built = crate::estimate::EstimateBuild.run(
                    crate::estimate::BuildInput {
                        doc: input.doc.clone(),
                        margin_pct: None,
                        overrides: Vec::new(),
                        group_by: Vec::new(),
                        locale: None,
                    },
                    ws,
                )?;
                built.lines.into_iter().filter_map(|l| l.code).collect()
            }
        };
        let mut seen = std::collections::BTreeSet::new();
        let today = ws.now().0[..10].to_owned();
        let mut frozen = Vec::new();
        let mut resolved = Vec::new();
        let mut skipped = Vec::new();
        for code in codes {
            if !seen.insert(code.clone()) {
                continue;
            }
            let Some(user) = by_code(&library, &code) else {
                skipped.push(code);
                continue;
            };
            let mut price = user.clone();
            let copied_on = match price.copied_on.take() {
                Some(day) if replayed => day,
                _ => today.clone(),
            };
            price.copied_on = Some(copied_on.clone());
            frozen.push(Frozen {
                code: code.clone(),
                unit_price_cents: price.unit_price_cents,
                copied_on,
            });
            resolved.push(price.clone());
            match prices.iter().position(|p| p.code == code) {
                Some(i) => prices[i] = price,
                None => prices.push(price),
            }
        }
        if frozen.is_empty() {
            return Err(CommandError::new("nothing_to_freeze").param("skipped", skipped.join(", ")));
        }
        let inverse = write(ws, Scope::Project, Some(input.doc), prices)?;
        Ok(Done {
            output: FreezeOutput {
                frozen,
                skipped,
                resolved,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &FreezeOutput) -> Value {
        let mut v = input.clone();
        v["resolved"] = serde_json::to_value(&output.resolved).unwrap_or(Value::Null);
        v
    }
}

pub fn by_code<'a>(prices: &'a [Price], code: &str) -> Option<&'a Price> {
    prices.iter().find(|p| p.code == code)
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(PricebookSet)?;
    reg.register_mutation(PricebookImport)?;
    reg.register_query(PricebookList)?;
    reg.register_mutation(PricebookRestore)?;
    reg.register_mutation(PricebookFreeze)
}
