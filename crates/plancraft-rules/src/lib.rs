//! Référentiel de règles sourcées de PlanCraft (S18.1), rangé en packs par juridiction (S23.1).
//!
//! Toute valeur réglementaire (seuil de hauteur, largeur de passage…) vient d'un fichier de
//! données versionné, jamais du code (INV-7). Une règle porte un identifiant `pays.domaine.nom`,
//! un résumé reformulé par langue, des **versions datées** (chacune a ses paramètres, sa source,
//! son statut `verified` / `unverified` et, si elle est vérifiée, la date et le nom de la personne
//! qui l'a vérifiée) et au moins un **cas de test**, exécuté à chaque chargement.
//!
//! Les règles sont rangées en **packs par juridiction** : un dossier `data/rules/<juridiction>/`
//! avec un manifeste `pack.json` (validé par `data/rules/pack.schema.json` : juridiction ISO 3166,
//! parent éventuel, version, date de publication, langues, domaines) et un fichier
//! `<domaine>.json` par domaine (validé par `data/rules/schema.json`). Une région hérite des
//! règles de son parent et les surcharge à identifiant égal. La résolution se fait d'abord par
//! juridiction, puis par date : `valid_from` inclus, `valid_until` exclu. Une règle absente pour
//! une juridiction ou une date n'a **jamais** de valeur par défaut (`rule_missing_for_country`).
//!
//! Sans dépendance au système : compile pour le navigateur (packs embarqués ; un pack chargé à
//! chaud est lu par l'appelant, voir [`Pack::parse`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use plancraft_model::{Project, ProjectId, RegulatoryProfile};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Schéma des fichiers de règles (un fichier par domaine d'un pack).
pub const SCHEMA: &str = include_str!("../../../data/rules/schema.json");

/// Schéma du manifeste `pack.json` d'un pack (S23.1).
pub const PACK_SCHEMA: &str = include_str!("../../../data/rules/pack.schema.json");

/// Nom du manifeste dans le dossier d'un pack.
pub const MANIFEST: &str = "pack.json";

/// Dossiers de `data/rules/` jamais embarqués ni chargés par défaut (S23.10) : le gabarit de
/// pack et le pack d'exemple du pays fictif `XX`, pour les contributeurs. La CI les valide comme
/// les autres (schéma, cas de test).
pub const NOT_SHIPPED: &[&str] = &["_template", "xx"];

/// Packs embarqués : `(chemin sous data/rules/, contenu)`. Tout fichier ajouté sous
/// `data/rules/<juridiction>/` doit figurer ici (vérifié par les tests).
pub const BUILTIN_FILES: &[(&str, &str)] = &[
    (
        "fr/pack.json",
        include_str!("../../../data/rules/fr/pack.json"),
    ),
    (
        "fr/construction.json",
        include_str!("../../../data/rules/fr/construction.json"),
    ),
    (
        "fr/decence.json",
        include_str!("../../../data/rules/fr/decence.json"),
    ),
    (
        "fr/diagnostics.json",
        include_str!("../../../data/rules/fr/diagnostics.json"),
    ),
    (
        "fr/dpe.json",
        include_str!("../../../data/rules/fr/dpe.json"),
    ),
    (
        "fr/electrical.json",
        include_str!("../../../data/rules/fr/electrical.json"),
    ),
    (
        "fr/plumbing.json",
        include_str!("../../../data/rules/fr/plumbing.json"),
    ),
    (
        "fr/safety.json",
        include_str!("../../../data/rules/fr/safety.json"),
    ),
    (
        "fr/stairs.json",
        include_str!("../../../data/rules/fr/stairs.json"),
    ),
    (
        "fr/surface.json",
        include_str!("../../../data/rules/fr/surface.json"),
    ),
    (
        "fr/thermal.json",
        include_str!("../../../data/rules/fr/thermal.json"),
    ),
    (
        "fr/thermal_new.json",
        include_str!("../../../data/rules/fr/thermal_new.json"),
    ),
    (
        "fr/waste.json",
        include_str!("../../../data/rules/fr/waste.json"),
    ),
    (
        "fr/ventilation.json",
        include_str!("../../../data/rules/fr/ventilation.json"),
    ),
    (
        "fr/tax.json",
        include_str!("../../../data/rules/fr/tax.json"),
    ),
    (
        "zz/pack.json",
        include_str!("../../../data/rules/zz/pack.json"),
    ),
    (
        "zz/ergonomics.json",
        include_str!("../../../data/rules/zz/ergonomics.json"),
    ),
    (
        "zz/stairs.json",
        include_str!("../../../data/rules/zz/stairs.json"),
    ),
];

/// Juridiction du pack « sans pays » (S23.3) : `ZZ`, code CLDR de la région inconnue, réservé
/// à l'usage privé par ISO 3166-1. Ce pack ne contient que des recommandations d'ergonomie.
pub const NO_JURISDICTION: &str = "ZZ";

/// Nom du pack « sans pays » accepté partout où une juridiction est demandée (S23.3) :
/// `none` désigne [`NO_JURISDICTION`].
pub const NO_JURISDICTION_ALIAS: &str = "none";

/// Juridiction désignée par `code` : `none` donne [`NO_JURISDICTION`], tout autre code est
/// rendu tel quel.
pub fn canonical_jurisdiction(code: &str) -> &str {
    if code == NO_JURISDICTION_ALIAS {
        NO_JURISDICTION
    } else {
        code
    }
}

/// Avertissement de tout rapport de contrôle d'un projet sans pays (S23.3/REQ-03) : aucune
/// règle réglementaire n'a été vérifiée, seulement des conseils.
pub const NO_REGULATORY_CHECK: &str = "no_regulatory_check";

/// `true` si `jurisdiction` est celle du pack « sans pays ».
pub fn is_no_jurisdiction(jurisdiction: &str) -> bool {
    country_of(jurisdiction) == NO_JURISDICTION
}

/// Code de juridiction valide : ISO 3166-1 alpha-2 pour un pays (`BE`), ISO 3166-2 pour une
/// région (`BE-BRU`, `CH-VD`, `CA-QC` : pays, tiret, 1 à 3 lettres ou chiffres).
pub fn is_jurisdiction(code: &str) -> bool {
    let (country, region) = match code.split_once('-') {
        Some((c, r)) => (c, Some(r)),
        None => (code, None),
    };
    country.len() == 2
        && country.bytes().all(|b| b.is_ascii_uppercase())
        && region.is_none_or(|r| {
            (1..=3).contains(&r.len())
                && r.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        })
}

/// Pays (ISO 3166-1 alpha-2) d'une juridiction : `CH` pour `CH-VD`.
pub fn country_of(jurisdiction: &str) -> &str {
    jurisdiction
        .split_once('-')
        .map_or(jurisdiction, |(country, _)| country)
}

/// Statut de vérification d'une version de règle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Vérifiée sur le texte officiel par une personne nommée.
    Verified,
    /// Saisie mais pas encore vérifiée : tout résultat qui l'utilise porte `rule_unverified`.
    Unverified,
}

/// Nature d'une règle : texte réglementaire, ou règle de l'art (usage de la profession, non
/// obligatoire pour une maison individuelle).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    #[default]
    Regulation,
    Practice,
}

impl Nature {
    fn is_regulation(&self) -> bool {
        *self == Nature::Regulation
    }
}

/// Paramètre d'une règle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    /// Nombre, texte ou booléen.
    pub value: Value,
    /// Unité (`mm`, `m2`, `deg`…) ; absente : sans unité.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Source officielle d'une version de règle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Texte officiel (code, décret, arrêté, norme citée par référence).
    pub text: String,
    pub article: String,
    /// Version du texte.
    pub version: String,
    /// Lien public vers le texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Date de consultation du texte (`AAAA-MM-JJ`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consulted_on: Option<String>,
    /// Comment le texte a été lu, quand ce n'est pas sur le texte officiel lui-même.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consulted_via: Option<String>,
    /// Recommandation propre au projet PlanCraft, sans texte public qui l'impose (S23.3/REQ-05).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub project_recommendation: bool,
}

/// Version datée d'une règle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// Premier jour de validité (`AAAA-MM-JJ`), inclus.
    pub valid_from: String,
    /// Fin de validité, exclue ; absente : toujours en vigueur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    pub parameters: BTreeMap<String, Parameter>,
    pub source: Source,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_by: Option<String>,
}

impl Version {
    /// En vigueur à la date `date` (`AAAA-MM-JJ`).
    pub fn valid_on(&self, date: &str) -> bool {
        self.valid_from.as_str() <= date && self.valid_until.as_deref().is_none_or(|u| date < u)
    }
}

/// Évaluateur générique d'un contrôle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Evaluator {
    /// La propriété doit être au moins égale au paramètre.
    Min,
    /// La propriété doit être au plus égale au paramètre.
    Max,
}

/// Objets contrôlables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    Door,
    Window,
    Wall,
    Stair,
    /// Garde-corps (ni rampe ni clôture).
    Railing,
}

/// Objets retenus parmi ceux du type contrôlé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Au-dessus du rez-de-chaussée ; pour une fenêtre, donnant sur le vide (ni sur une pièce ni
    /// sur un balcon ou une terrasse bordés d'un garde-corps).
    UpperFloors,
}

/// Gravité d'un écart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Info,
    /// Conseil sans valeur réglementaire : seule sévérité du pack « sans pays » (S23.3/REQ-02).
    Advice,
}

/// Contrôle évalué par `rules.check`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub evaluator: Evaluator,
    pub object: ObjectKind,
    /// `width`, `clear_width`, `height`, `sill`, `thickness`, `riser_height`, `going`.
    pub property: String,
    /// Objets concernés ; absent : tous ceux du type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    /// Nom du paramètre de la règle qui donne la limite.
    pub parameter: String,
    pub severity: Severity,
    /// Clé du message quand « sous le minimum » ne dit pas quoi faire ; absente, celle de l'évaluateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_key: Option<String>,
}

impl Check {
    fn message(&self) -> &str {
        self.message_key.as_deref().unwrap_or(match self.evaluator {
            Evaluator::Min => "finding-below-min",
            Evaluator::Max => "finding-above-max",
        })
    }

    /// `measure` est un écart pour la limite `limit`.
    fn fails(&self, measure: f64, limit: f64) -> bool {
        match self.evaluator {
            Evaluator::Min => measure < limit - TOLERANCE,
            Evaluator::Max => measure > limit + TOLERANCE,
        }
    }
}

/// Marge des comparaisons en mm : absorbe l'arrondi d'une cote calculée (hauteur de marche), sous
/// la précision affichée.
pub const TOLERANCE: f64 = 0.01;

/// `check` s'écrit comme un contrôle ou comme une liste de contrôles.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Check>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Checks {
        One(Check),
        Many(Vec<Check>),
    }
    Ok(match Checks::deserialize(d)? {
        Checks::One(c) => vec![c],
        Checks::Many(v) => v,
    })
}

/// Cas de test d'une règle (S23.1/REQ-09), exécuté à chaque chargement du pack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub name: String,
    /// Date `AAAA-MM-JJ` : la version en vigueur à cette date est testée.
    pub date: String,
    /// Valeurs attendues des paramètres.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, Value>,
    /// Propriété mesurée, quand la règle a plusieurs contrôles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub property: Option<String>,
    /// Valeur mesurée de la propriété contrôlée (règle à contrôle).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<f64>,
    /// Écart attendu pour `measure`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding: Option<bool>,
}

/// Règle sourcée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// `pays.domaine.nom`.
    pub id: String,
    /// Code ISO 3166-1 alpha-2 (pays de la juridiction du pack).
    pub country: String,
    pub domain: String,
    /// Résumé reformulé, par langue.
    pub summary: BTreeMap<String, String>,
    /// `regulation` (par défaut) ou `practice` (règle de l'art).
    #[serde(default, skip_serializing_if = "Nature::is_regulation")]
    pub nature: Nature,
    /// Contrôles évalués par `rules.check` ; vide : la règle n'y est pas évaluée.
    #[serde(
        default,
        deserialize_with = "one_or_many",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub check: Vec<Check>,
    /// Commande qui contrôle la règle quand une comparaison simple ne suffit pas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_by: Option<String>,
    /// Par profil hors de `profiles` : clé du texte qui dit ce que l'exclusion laisse sans contrôle.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profile_notes: BTreeMap<RegulatoryProfile, String>,
    /// Profils réglementaires auxquels la règle s'applique (S18.9) ; vide : tous.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<RegulatoryProfile>,
    pub versions: Vec<Version>,
    /// Cas de test (au moins un).
    #[serde(default)]
    pub cases: Vec<Case>,
}

impl Rule {
    /// Exécute les cas de test : rend le rang et la raison du premier cas faux.
    pub fn run_cases(&self) -> Result<(), (usize, String)> {
        for (i, c) in self.cases.iter().enumerate() {
            run_case(self, c).map_err(|d| (i, format!("cas « {} » : {d}", c.name)))?;
        }
        Ok(())
    }
}

fn run_case(r: &Rule, c: &Case) -> Result<(), String> {
    let v = r
        .versions
        .iter()
        .find(|v| v.valid_on(&c.date))
        .ok_or_else(|| format!("aucune version en vigueur le {}", c.date))?;
    for (name, want) in &c.parameters {
        let got = &v
            .parameters
            .get(name)
            .ok_or_else(|| format!("paramètre {name} absent"))?
            .value;
        let same = match (got.as_f64(), want.as_f64()) {
            (Some(g), Some(w)) => (g - w).abs() < 1e-9,
            _ => got == want,
        };
        if !same {
            return Err(format!("{name} vaut {got}, attendu {want}"));
        }
    }
    if let Some(measure) = c.measure {
        // Avec plusieurs contrôles, le cas nomme la propriété mesurée.
        let check = match (&c.property, r.check.as_slice()) {
            (None, [one]) => Some(one),
            (Some(p), all) => all.iter().find(|k| k.property == *p),
            _ => None,
        }
        .ok_or("mesure sur une règle sans contrôle")?;
        let limit = v
            .parameters
            .get(&check.parameter)
            .and_then(|p| p.value.as_f64())
            .ok_or_else(|| format!("paramètre numérique {} absent", check.parameter))?;
        let finding = check.fails(measure, limit);
        if Some(finding) != c.finding {
            return Err(format!(
                "mesure {measure} : écart {finding}, attendu {:?}",
                c.finding
            ));
        }
    }
    Ok(())
}

impl Rule {
    /// S'applique à un projet de ce profil (S18.9/REQ-04) : toujours si la règle ne limite pas
    /// ses profils ou si le projet n'a pas de profil (REQ-05).
    pub fn applies_to(&self, profile: Option<RegulatoryProfile>) -> bool {
        match profile {
            Some(p) => self.profiles.is_empty() || self.profiles.contains(&p),
            None => true,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    #[serde(default)]
    #[allow(dead_code)]
    comment: Option<String>,
    rules: Vec<Rule>,
}

/// Erreur du référentiel : code stable, paramètres pour le message traduit.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleError {
    /// `invalid_rule_file`, `invalid_pack`, `pack_conflict`, `rule_not_found`,
    /// `rule_missing_for_country`, ou le code d'erreur de lecture rendu par l'appelant.
    pub code: &'static str,
    pub params: BTreeMap<String, Value>,
}

impl RuleError {
    pub const INVALID_RULE_FILE: &'static str = "invalid_rule_file";
    pub const INVALID_PACK: &'static str = "invalid_pack";
    pub const PACK_CONFLICT: &'static str = "pack_conflict";
    pub const RULE_NOT_FOUND: &'static str = "rule_not_found";
    pub const RULE_MISSING_FOR_COUNTRY: &'static str = "rule_missing_for_country";

    /// Erreur de code `code`, sans paramètre.
    pub fn new(code: &'static str) -> Self {
        Self {
            code,
            params: BTreeMap::new(),
        }
    }

    /// Ajoute un paramètre.
    pub fn param(mut self, k: &str, v: impl Into<Value>) -> Self {
        self.params.insert(k.to_owned(), v.into());
        self
    }

    fn invalid(file: &str, detail: impl Into<String>) -> Self {
        Self::new(Self::INVALID_RULE_FILE)
            .param("file", file)
            .param("detail", detail.into())
    }

    /// Pack refusé (REQ-08) : fichier, chemin JSON (pointeur RFC 6901) de l'erreur dans ce
    /// fichier, détail.
    pub fn invalid_pack(file: &str, pointer: &str, detail: impl Into<String>) -> Self {
        Self::new(Self::INVALID_PACK)
            .param("file", file)
            .param("pointer", pointer)
            .param("detail", detail.into())
    }
}

/// Avertissement attaché à un résultat calculé avec une règle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RuleWarning {
    /// `rule_unverified`, `translation_missing` ou `profile_missing` (S18.9) ;
    /// `diameter_to_verify` (contrôle des évacuations, dimensionnement sans minimum universel).
    pub code: String,
    /// Règle visée ; vide pour un avertissement qui ne vise aucune règle (`profile_missing`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rule_id: String,
}

/// Langue d'origine d'un pays (sous-étiquette principale), pour le résumé de repli.
pub fn origin_language(country: &str) -> &'static str {
    let (lang, _) = plancraft_model::country_defaults(country_of(country));
    &lang[..lang.find('-').unwrap_or(lang.len())]
}

/// Règle et version retenues pour une juridiction et une date.
#[derive(Debug, Clone, Copy)]
pub struct Resolved<'a> {
    pub rule: &'a Rule,
    pub version: &'a Version,
    /// Juridiction du pack qui a servi la règle (la région, ou son parent par héritage).
    pub jurisdiction: &'a str,
}

impl Resolved<'_> {
    /// Valeur numérique d'un paramètre.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.version.parameters.get(name)?.value.as_f64()
    }

    /// Avertissement à porter par tout résultat calculé avec cette version (REQ-05).
    pub fn warning(&self) -> Option<RuleWarning> {
        (self.version.status == Status::Unverified).then(|| RuleWarning {
            code: "rule_unverified".to_owned(),
            rule_id: self.rule.id.clone(),
        })
    }
}

/// Manifeste `pack.json` d'un pack (S23.1/REQ-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// ISO 3166-1 alpha-2 (pays) ou ISO 3166-2 (région).
    pub jurisdiction: String,
    /// Pack parent ; absent pour une région : son pays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// `MAJEUR.MINEUR.CORRECTIF`.
    pub version: String,
    /// Date de publication `AAAA-MM-JJ`.
    pub published_on: String,
    /// Langues des résumés.
    pub languages: Vec<String>,
    /// Domaines : un fichier `<domaine>.json` chacun.
    pub domains: Vec<String>,
    /// Valeurs par défaut du profil pays (S23.2/REQ-01) : langue des documents, locale, unités,
    /// papier, monnaie, TVA, conventions graphiques ; un champ absent vient du pack parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<plancraft_model::LocaleDefaults>,
    /// Méthodes de calcul des surfaces de la juridiction (S23.4) ; vide : celles du parent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surface_methods: Vec<SurfaceMethod>,
}

/// Méthode de calcul des surfaces d'un pack (S23.4) : une règle du domaine `surface` dont les
/// paramètres la décrivent (hauteur minimale, éléments déduits, usages exclus), sans code propre
/// au pays (REQ-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SurfaceMethod {
    /// Identifiant stable `<pays>.<méthode>` (`fr.habitable`, `ch.sia416`).
    pub id: String,
    /// Nom de la règle du domaine `surface` qui porte les paramètres (`habitable`, `sia416`).
    pub rule: String,
    /// Référence du texte, écrite telle quelle en tête des tableaux (`CCH, art. R156-1`).
    pub reference: String,
    /// Méthode utilisée quand aucune n'est demandée (une au plus ; sinon la première).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
}

impl Manifest {
    /// Pack où chercher une règle absente : le parent déclaré, sinon le pays d'une région.
    pub fn parent_jurisdiction(&self) -> Option<&str> {
        self.parent.as_deref().or_else(|| {
            self.jurisdiction
                .contains('-')
                .then(|| country_of(&self.jurisdiction))
        })
    }
}

/// Pack de règles d'une juridiction.
#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub manifest: Manifest,
    rules: Vec<Rule>,
}

fn validator(schema: &str) -> jsonschema::Validator {
    let schema: Value = serde_json::from_str(schema).expect("schéma JSON");
    jsonschema::draft202012::new(&schema).expect("schéma valide")
}

/// Premier écart au schéma : `(pointeur, détail)`.
fn schema_error(validator: &jsonschema::Validator, value: &Value) -> Option<(String, String)> {
    validator
        .iter_errors(value)
        .next()
        .map(|e| (e.instance_path().as_str().to_owned(), e.to_string()))
}

impl Pack {
    /// Lit un pack : manifeste `manifest` (texte de `pack.json`), puis chaque fichier
    /// `<domaine>.json` rendu par `read` (nom relatif au dossier du pack). `base` préfixe les
    /// noms de fichiers des erreurs (nom du dossier). Contrôles : schémas, juridiction et parent,
    /// règles du pays et des domaines déclarés, résumés dans les langues déclarées, identifiants
    /// uniques, versions sans chevauchement, cas de test justes. Erreur : `invalid_pack` avec le
    /// fichier et le chemin JSON, ou l'erreur rendue par `read`.
    pub fn parse(
        base: &str,
        manifest: &str,
        read: &mut dyn FnMut(&str) -> Result<String, RuleError>,
    ) -> Result<Pack, RuleError> {
        let file = |name: &str| {
            if base.is_empty() {
                name.to_owned()
            } else {
                format!("{base}/{name}")
            }
        };
        let mfile = file(MANIFEST);
        let bad = |f: &str, p: &str, d: String| RuleError::invalid_pack(f, p, d);
        let value: Value =
            serde_json::from_str(manifest).map_err(|e| bad(&mfile, "", e.to_string()))?;
        if let Some((p, d)) = schema_error(&validator(PACK_SCHEMA), &value) {
            return Err(bad(&mfile, &p, d));
        }
        let manifest: Manifest =
            serde_json::from_value(value).map_err(|e| bad(&mfile, "", e.to_string()))?;
        let j = manifest.jurisdiction.clone();
        let country = country_of(&j).to_owned();
        if let Some(parent) = &manifest.parent {
            if !j.contains('-') {
                return Err(bad(
                    &mfile,
                    "/parent",
                    "un pack de pays n'a pas de parent".into(),
                ));
            }
            if *parent == j || country_of(parent) != country {
                return Err(bad(
                    &mfile,
                    "/parent",
                    format!("le parent de {j} doit être une autre juridiction de {country}"),
                ));
            }
        }
        let mut method_ids = std::collections::BTreeSet::new();
        for (i, m) in manifest.surface_methods.iter().enumerate() {
            if !method_ids.insert(m.id.as_str()) {
                return Err(bad(
                    &mfile,
                    &format!("/surface_methods/{i}/id"),
                    // Détail technique (code), le message vient de `invalid_pack`.
                    format!("duplicate_surface_method:{}", m.id),
                ));
            }
        }
        if manifest
            .surface_methods
            .iter()
            .filter(|m| m.default)
            .count()
            > 1
        {
            return Err(bad(
                &mfile,
                "/surface_methods",
                "multiple_default_surface_methods".into(),
            ));
        }
        let origin = origin_language(&country);
        if !manifest.languages.iter().any(|l| l == origin) {
            return Err(bad(
                &mfile,
                "/languages",
                format!("langue du pays ({origin}) manquante"),
            ));
        }
        let rules_validator = validator(SCHEMA);
        let mut rules: Vec<Rule> = Vec::new();
        for domain in &manifest.domains {
            let name = format!("{domain}.json");
            let f = file(&name);
            let text = read(&name)?;
            let value: Value =
                serde_json::from_str(&text).map_err(|e| bad(&f, "", e.to_string()))?;
            if let Some((p, d)) = schema_error(&rules_validator, &value) {
                return Err(bad(&f, &p, d));
            }
            let parsed: RuleFile =
                serde_json::from_value(value).map_err(|e| bad(&f, "", e.to_string()))?;
            for (i, r) in parsed.rules.into_iter().enumerate() {
                let at = format!("/rules/{i}");
                let fail = |p: &str, d: String| Err(bad(&f, p, format!("{} : {d}", r.id)));
                if r.country != country {
                    return fail(&at, format!("règle de {} dans le pack {j}", r.country));
                }
                if r.domain != *domain {
                    return fail(&at, format!("domaine {} dans le fichier {name}", r.domain));
                }
                if let Some(l) = r.summary.keys().find(|l| !manifest.languages.contains(l)) {
                    return fail(
                        &format!("{at}/summary"),
                        format!("langue {l} non déclarée par le manifeste"),
                    );
                }
                if let Err(d) = check_rule(&r) {
                    return fail(&at, d);
                }
                if is_no_jurisdiction(&j) {
                    if let Err(d) = check_advice(&r) {
                        return fail(&at, d);
                    }
                }
                if rules.iter().any(|o| o.id == r.id) {
                    return fail(&at, "identifiant en double dans le pack".into());
                }
                if r.cases.is_empty() {
                    return fail(&at, "aucun cas de test".into());
                }
                if let Err((k, d)) = r.run_cases() {
                    return fail(&format!("{at}/cases/{k}"), d);
                }
                rules.push(r);
            }
        }
        rules.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Pack { manifest, rules })
    }

    /// Juridiction du pack.
    pub fn jurisdiction(&self) -> &str {
        &self.manifest.jurisdiction
    }

    /// Règles du pack, triées par identifiant.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Règle `id` du pack (sans héritage).
    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.id == id)
    }

    /// Nombre de règles dont la version en vigueur à `date` est vérifiée (REQ-10).
    pub fn verified(&self, date: &str) -> usize {
        self.rules
            .iter()
            .filter(|r| {
                r.versions
                    .iter()
                    .find(|v| v.valid_on(date))
                    .is_some_and(|v| v.status == Status::Verified)
            })
            .count()
    }
}

/// Ensemble des packs chargés.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Referential {
    packs: Vec<Pack>,
}

impl Referential {
    /// Packs embarqués (toutes juridictions livrées).
    pub fn builtin() -> &'static Referential {
        static R: OnceLock<Referential> = OnceLock::new();
        R.get_or_init(|| {
            Self::from_files(BUILTIN_FILES).expect("packs de règles embarqués valides")
        })
    }

    /// Packs donnés par fichiers `(<dossier>/<fichier>, contenu)` : chaque dossier qui a un
    /// `pack.json` est un pack, dont le nom est sa juridiction en minuscules.
    pub fn from_files(files: &[(&str, &str)]) -> Result<Self, RuleError> {
        let mut r = Self::default();
        let dirs: BTreeSet<&str> = files
            .iter()
            .filter_map(|(n, _)| n.strip_suffix(&format!("/{MANIFEST}")))
            .collect();
        for dir in dirs {
            let manifest = files
                .iter()
                .find(|(n, _)| *n == format!("{dir}/{MANIFEST}"))
                .map_or("", |f| f.1);
            let pack = Pack::parse(dir, manifest, &mut |name| {
                let path = format!("{dir}/{name}");
                files
                    .iter()
                    .find(|(n, _)| *n == path)
                    .map(|f| f.1.to_owned())
                    .ok_or_else(|| RuleError::invalid_pack(&path, "", "fichier absent"))
            })?;
            if pack.jurisdiction().to_lowercase() != dir {
                return Err(RuleError::invalid_pack(
                    &format!("{dir}/{MANIFEST}"),
                    "/jurisdiction",
                    format!("le dossier {dir} ne porte pas le nom de sa juridiction"),
                ));
            }
            r.add(pack)?;
        }
        Ok(r)
    }

    /// Fichiers de règles sans manifeste `(nom, contenu JSON)`, rangés dans un pack implicite
    /// par pays (tests et outils) : schéma, puis contrôles de cohérence (identifiant = pays +
    /// domaine, langue du pays présente, versions sans chevauchement, paramètre du contrôle
    /// présent dans chaque version, identifiants uniques, cas de test justes).
    pub fn load(files: &[(&str, &str)]) -> Result<Self, RuleError> {
        let validator = validator(SCHEMA);
        let mut rules: Vec<Rule> = Vec::new();
        for (name, text) in files {
            let value: Value =
                serde_json::from_str(text).map_err(|e| RuleError::invalid(name, e.to_string()))?;
            if let Some((p, d)) = schema_error(&validator, &value) {
                return Err(RuleError::invalid(name, format!("{p} : {d}")));
            }
            let file: RuleFile = serde_json::from_value(value)
                .map_err(|e| RuleError::invalid(name, e.to_string()))?;
            for r in file.rules {
                check_rule(&r).map_err(|d| RuleError::invalid(name, format!("{} : {d}", r.id)))?;
                if let Err((_, d)) = r.run_cases() {
                    return Err(RuleError::invalid(name, format!("{} : {d}", r.id)));
                }
                if rules.iter().any(|o| o.id == r.id) {
                    return Err(RuleError::invalid(
                        name,
                        format!("{} : identifiant en double", r.id),
                    ));
                }
                rules.push(r);
            }
        }
        rules.sort_by(|a, b| a.id.cmp(&b.id));
        let mut by_country: BTreeMap<String, Vec<Rule>> = BTreeMap::new();
        for r in rules {
            by_country.entry(r.country.clone()).or_default().push(r);
        }
        let packs = by_country
            .into_iter()
            .map(|(country, rules)| Pack {
                manifest: Manifest {
                    comment: None,
                    jurisdiction: country.clone(),
                    parent: None,
                    version: "0.0.0".to_owned(),
                    published_on: "0000-00-00".to_owned(),
                    languages: vec![origin_language(&country).to_owned()],
                    domains: rules
                        .iter()
                        .map(|r| r.domain.clone())
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect(),
                    surface_methods: Vec::new(),
                    defaults: None,
                },
                rules,
            })
            .collect();
        Ok(Self { packs })
    }

    /// Ajoute un pack (chargement à chaud, REQ-07). Deux packs pour une même juridiction :
    /// `pack_conflict`, jamais de choix implicite.
    pub fn add(&mut self, pack: Pack) -> Result<(), RuleError> {
        if self.pack(pack.jurisdiction()).is_some() {
            return Err(
                RuleError::new(RuleError::PACK_CONFLICT).param("jurisdiction", pack.jurisdiction())
            );
        }
        self.packs.push(pack);
        self.packs
            .sort_by(|a, b| a.jurisdiction().cmp(b.jurisdiction()));
        Ok(())
    }

    /// Packs chargés, triés par juridiction.
    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }

    /// Pack d'une juridiction.
    pub fn pack(&self, jurisdiction: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.jurisdiction() == jurisdiction)
    }

    /// Toutes les règles de tous les packs (par juridiction, puis identifiant).
    pub fn rules(&self) -> impl Iterator<Item = &Rule> {
        self.packs.iter().flat_map(|p| p.rules.iter())
    }

    /// Packs consultés pour une juridiction, du plus précis au plus général : le sien, puis son
    /// parent, et ainsi de suite (REQ-04). Une région sans pack chargé passe à son pays.
    pub fn chain(&self, jurisdiction: &str) -> Vec<&Pack> {
        let mut out: Vec<&Pack> = Vec::new();
        let mut next = Some(jurisdiction.to_owned());
        while let Some(current) = next.take() {
            match self.pack(&current) {
                Some(p) if !out.iter().any(|q| q.jurisdiction() == p.jurisdiction()) => {
                    out.push(p);
                    next = p.manifest.parent_jurisdiction().map(str::to_owned);
                }
                Some(_) => break,
                None => {
                    next = current
                        .contains('-')
                        .then(|| country_of(&current).to_owned());
                }
            }
        }
        out
    }

    /// Règle `id` pour une juridiction à une date : d'abord la juridiction (le pack le plus
    /// précis qui a cette règle, REQ-04, REQ-05), puis la date. Pas de repli sur le parent si la
    /// règle régionale n'a pas de version à cette date.
    pub fn resolve(
        &self,
        jurisdiction: &str,
        id: &str,
        date: &str,
    ) -> Result<Resolved<'_>, RuleError> {
        for p in self.chain(jurisdiction) {
            if let Some(rule) = p.rule(id) {
                let version = rule
                    .versions
                    .iter()
                    .find(|v| v.valid_on(date))
                    .ok_or_else(|| {
                        RuleError::new(RuleError::RULE_MISSING_FOR_COUNTRY)
                            .param("country", jurisdiction)
                            .param("id", id)
                            .param("date", date)
                    })?;
                return Ok(Resolved {
                    rule,
                    version,
                    jurisdiction: p.jurisdiction(),
                });
            }
        }
        Err(RuleError::new(RuleError::RULE_NOT_FOUND).param("id", id))
    }

    /// Méthodes de calcul des surfaces d'une juridiction (S23.4) : celles de son pack, sinon
    /// celles du premier parent qui en déclare.
    pub fn surface_methods(&self, jurisdiction: &str) -> &[SurfaceMethod] {
        self.chain(jurisdiction)
            .into_iter()
            .map(|p| p.manifest.surface_methods.as_slice())
            .find(|m| !m.is_empty())
            .unwrap_or(&[])
    }

    /// Règle `id` dans sa version en vigueur à `date`, pour le pays de son préfixe (S18.1/REQ-04).
    pub fn get(&self, id: &str, date: &str) -> Result<Resolved<'_>, RuleError> {
        let country = id.split('.').next().unwrap_or_default().to_uppercase();
        self.resolve(&country, id, date)
    }

    /// Règle `nom` du domaine pour une juridiction à une date, sans valeur par défaut
    /// (S18.1/REQ-04, REQ-06).
    pub fn find(
        &self,
        jurisdiction: &str,
        domain: &str,
        name: &str,
        date: &str,
    ) -> Result<Resolved<'_>, RuleError> {
        let id = format!(
            "{}.{domain}.{name}",
            country_of(jurisdiction).to_lowercase()
        );
        self.resolve(jurisdiction, &id, date).map_err(|e| {
            if e.code == RuleError::RULE_NOT_FOUND {
                RuleError::new(RuleError::RULE_MISSING_FOR_COUNTRY)
                    .param("country", jurisdiction)
                    .param("id", id)
                    .param("date", date)
            } else {
                e
            }
        })
    }

    /// Règles en vigueur à `date` d'une juridiction (héritage compris, triées par identifiant)
    /// et éventuellement de quelques domaines.
    pub fn in_force<'a>(
        &'a self,
        jurisdiction: &str,
        domains: Option<&[String]>,
        date: &str,
    ) -> std::vec::IntoIter<Resolved<'a>> {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut out: Vec<Resolved<'a>> = Vec::new();
        for p in self.chain(jurisdiction) {
            for r in &p.rules {
                // La règle la plus précise masque celle du parent, même sans version à la date.
                if !seen.insert(&r.id) || domains.is_some_and(|d| !d.contains(&r.domain)) {
                    continue;
                }
                if let Some(version) = r.versions.iter().find(|v| v.valid_on(date)) {
                    out.push(Resolved {
                        rule: r,
                        version,
                        jurisdiction: p.jurisdiction(),
                    });
                }
            }
        }
        out.sort_by(|a, b| a.rule.id.cmp(&b.rule.id));
        out.into_iter()
    }
}

/// Contrôles de cohérence d'une règle : rend le détail du premier écart.
fn check_rule(r: &Rule) -> Result<(), String> {
    let prefix = format!("{}.{}.", r.country.to_lowercase(), r.domain);
    if !r.id.starts_with(&prefix) {
        return Err(format!("l'identifiant doit commencer par {prefix}"));
    }
    if !r.summary.contains_key(origin_language(&r.country)) {
        return Err(format!(
            "résumé dans la langue du pays ({}) manquant",
            origin_language(&r.country)
        ));
    }
    let mut versions: Vec<&Version> = r.versions.iter().collect();
    versions.sort_by(|a, b| a.valid_from.cmp(&b.valid_from));
    for (i, v) in versions.iter().enumerate() {
        if v.valid_until.as_ref().is_some_and(|u| *u <= v.valid_from) {
            return Err(format!("version du {} : fin avant le début", v.valid_from));
        }
        if let Some(next) = versions.get(i + 1) {
            match &v.valid_until {
                Some(u) if *u <= next.valid_from => {}
                _ => {
                    return Err(format!(
                        "versions du {} et du {} qui se chevauchent",
                        v.valid_from, next.valid_from
                    ))
                }
            }
        }
        for c in &r.check {
            if v.parameters
                .get(&c.parameter)
                .and_then(|p| p.value.as_f64())
                .is_none()
            {
                return Err(format!(
                    "version du {} : paramètre numérique {} absent",
                    v.valid_from, c.parameter
                ));
            }
        }
    }
    Ok(())
}

/// Règle du pack « sans pays » (S23.3) : règle de l'art (REQ-01), contrôle de sévérité
/// `advice` (REQ-02), source publique (lien) ou recommandation du projet (REQ-05).
fn check_advice(r: &Rule) -> Result<(), String> {
    if r.nature != Nature::Practice {
        return Err(
            "le pack sans pays ne contient que des règles de l'art (nature practice)".into(),
        );
    }
    if r.check.iter().any(|c| c.severity != Severity::Advice) {
        return Err("contrôle du pack sans pays : sévérité advice seulement".into());
    }
    for v in &r.versions {
        if v.source.url.is_none() && !v.source.project_recommendation {
            return Err(format!(
                "version du {} : source publique (url) ou project_recommendation attendue",
                v.valid_from
            ));
        }
    }
    Ok(())
}

/// Écart relevé par un contrôle (REQ-07).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    pub rule_id: String,
    /// Juridiction du pack qui a servi la règle (S23.1).
    pub jurisdiction: String,
    pub severity: Severity,
    /// `finding-below-min`, `finding-above-max` ou le message propre au contrôle.
    pub message_key: String,
    pub object_ids: Vec<ProjectId>,
    /// `{property, value, limit, unit?}`.
    pub values: Value,
}

/// Résultat des contrôles d'un projet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, JsonSchema)]
pub struct CheckReport {
    pub findings: Vec<Finding>,
    /// `rule_unverified` pour chaque règle non vérifiée utilisée (REQ-05).
    pub warnings: Vec<RuleWarning>,
}

/// Règle comparée au projet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EvaluatedRule {
    pub rule_id: String,
    pub status: Status,
    /// Objets comparés ; 0 : le projet n'a rien à comparer à cette règle.
    pub objects: usize,
}

/// Règle en vigueur, du profil du projet, que `rules.check` n'évalue pas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NotEvaluatedRule {
    pub rule_id: String,
    pub status: Status,
    /// Commande qui la contrôle à part ; absente : aucun contrôle automatique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_by: Option<String>,
}

/// Règle en vigueur que le profil réglementaire du projet écarte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OutOfProfileRule {
    pub rule_id: String,
    pub status: Status,
    /// Profils auxquels la règle s'applique.
    pub profiles: Vec<RegulatoryProfile>,
    /// Clé du texte qui dit ce que ce profil laisse sans contrôle (S18.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_key: Option<String>,
}

/// Résultat de `rules.check` : écarts, et ce qui a été évalué ou non. Une liste d'écarts vide ne
/// vaut donc jamais « tout est conforme » à elle seule.
#[derive(Debug, Clone, Default, PartialEq, Serialize, JsonSchema)]
pub struct RulesReport {
    pub findings: Vec<Finding>,
    /// `profile_missing`, `rule_unverified` pour chaque règle non vérifiée utilisée (REQ-05),
    /// `nothing_evaluated` si aucun objet n'a été comparé à une règle, `no_regulatory_check`.
    pub warnings: Vec<RuleWarning>,
    /// Règles comparées au projet, triées par identifiant.
    pub evaluated: Vec<EvaluatedRule>,
    /// Règles en vigueur sans contrôle ici, triées par identifiant.
    pub not_evaluated: Vec<NotEvaluatedRule>,
    /// Règles en vigueur écartées par le profil du projet, triées par identifiant.
    pub out_of_profile: Vec<OutOfProfileRule>,
}

impl RulesReport {
    /// Ajoute `nothing_evaluated` si aucun objet du projet n'a été comparé à une règle.
    pub fn warn_if_nothing_evaluated(&mut self) {
        if self.evaluated.iter().all(|e| e.objects == 0) {
            self.warnings.push(RuleWarning {
                code: NOTHING_EVALUATED.to_owned(),
                rule_id: String::new(),
            });
        }
    }
}

/// Objets d'un type et leurs propriétés en mm.
fn objects(p: &Project, kind: ObjectKind, property: &str) -> Vec<(ProjectId, f64)> {
    let mut out = Vec::new();
    for w in p.levels.iter().flat_map(|l| &l.walls) {
        match kind {
            ObjectKind::Wall => {
                let v = match property {
                    "thickness" => Some(w.thickness),
                    "height" => Some(w.height),
                    _ => None,
                };
                out.extend(v.map(|v| (w.id, v)));
            }
            ObjectKind::Door | ObjectKind::Window => {
                for o in &w.openings {
                    // Une porte-fenêtre compte comme fenêtre (S03.5).
                    if o.kind.is_window() != (kind == ObjectKind::Window) {
                        continue;
                    }
                    let v = match property {
                        "width" => Some(o.width),
                        "clear_width" => Some(o.clear_width()),
                        "height" => Some(o.height),
                        "sill" => Some(o.sill),
                        _ => None,
                    };
                    out.extend(v.map(|v| (o.id, v)));
                }
            }
            // Mesurés par l'appelant (`Measure`) : ils demandent un calcul sur le projet.
            ObjectKind::Stair | ObjectKind::Railing => {}
        }
    }
    out
}

/// Avertissement d'un contrôle fait sans profil réglementaire (S18.9/REQ-05) : toutes les règles
/// ont été appliquées. Ne vise aucune règle (`rule_id` vide).
pub const PROFILE_MISSING: &str = "profile_missing";

/// Avertissement d'un contrôle qui n'a comparé aucun objet à aucune règle : l'absence d'écart ne
/// dit rien de la conformité. Ne vise aucune règle (`rule_id` vide).
pub const NOTHING_EVALUATED: &str = "nothing_evaluated";

/// `no_regulatory_check` si le projet est sans pays (S23.3/REQ-03).
pub fn no_regulatory_warning(project: &Project) -> Option<RuleWarning> {
    is_no_jurisdiction(&project.locale.jurisdiction).then(|| RuleWarning {
        code: NO_REGULATORY_CHECK.to_owned(),
        rule_id: String::new(),
    })
}

/// `profile_missing` si le projet n'a pas de profil réglementaire (S18.9/REQ-05).
pub fn profile_warning(project: &Project) -> Option<RuleWarning> {
    project
        .info
        .regulatory
        .profile
        .is_none()
        .then(|| RuleWarning {
            code: PROFILE_MISSING.to_owned(),
            rule_id: String::new(),
        })
}

/// Mesures d'un contrôle que le référentiel ne sait pas faire seul : `(objet, valeur en mm)` ;
/// `None` : mesure par défaut sur les objets du projet.
pub type Measure<'a> = &'a dyn Fn(&Resolved<'_>, &Check) -> Option<Vec<(ProjectId, f64)>>;

/// Juridiction des règles d'un projet : celle de son profil pays (région comprise, S23.1), ou son
/// pays si le profil en désigne un autre.
fn jurisdiction(project: &Project) -> &str {
    let j = project.locale.jurisdiction.as_str();
    if country_of(j) == project.country {
        j
    } else {
        &project.country
    }
}

/// Évalue les contrôles des règles du pays du projet (sa juridiction, héritage compris) en
/// vigueur à `date` (S18.1/REQ-07), limitées à celles du profil réglementaire du projet
/// (S18.9/REQ-04) ; sans profil, toutes. Sans `nothing_evaluated` : l'appelant l'ajoute après ses
/// propres contrôles ([`RulesReport::warn_if_nothing_evaluated`]).
pub fn check_with(
    referential: &Referential,
    project: &Project,
    domains: Option<&[String]>,
    date: &str,
    measure: Measure<'_>,
) -> RulesReport {
    let mut report = RulesReport::default();
    let profile = project.info.regulatory.profile;
    for r in referential.in_force(jurisdiction(project), domains, date) {
        if !r.rule.applies_to(profile) {
            report.out_of_profile.push(OutOfProfileRule {
                rule_id: r.rule.id.clone(),
                status: r.version.status,
                profiles: r.rule.profiles.clone(),
                note_key: profile.and_then(|p| r.rule.profile_notes.get(&p).cloned()),
            });
            continue;
        }
        if r.rule.check.is_empty() {
            report.not_evaluated.push(NotEvaluatedRule {
                rule_id: r.rule.id.clone(),
                status: r.version.status,
                checked_by: r.rule.checked_by.clone(),
            });
            continue;
        }
        let mut seen: BTreeSet<ProjectId> = BTreeSet::new();
        for c in &r.rule.check {
            // Présent dans chaque version : contrôlé au chargement (`check_rule`).
            let Some(limit) = r.number(&c.parameter) else {
                continue;
            };
            let unit = &r.version.parameters[&c.parameter].unit;
            let measured =
                measure(&r, c).unwrap_or_else(|| objects(project, c.object, &c.property));
            for (id, value) in measured {
                seen.insert(id);
                if !c.fails(value, limit) {
                    continue;
                }
                let mut values = serde_json::json!({
                    "property": c.property, "value": value, "limit": limit,
                });
                if let Some(u) = unit {
                    values["unit"] = Value::String(u.clone());
                }
                report.findings.push(Finding {
                    rule_id: r.rule.id.clone(),
                    jurisdiction: r.jurisdiction.to_owned(),
                    severity: c.severity,
                    message_key: c.message().to_owned(),
                    object_ids: vec![id],
                    values,
                });
            }
        }
        if !seen.is_empty() {
            report.warnings.extend(r.warning());
        }
        report.evaluated.push(EvaluatedRule {
            rule_id: r.rule.id.clone(),
            status: r.version.status,
            objects: seen.len(),
        });
    }
    report.warnings.extend(no_regulatory_warning(project));
    report
}

/// [`check_with`] avec les seules mesures du référentiel (portes, fenêtres, murs).
pub fn check(
    referential: &Referential,
    project: &Project,
    domains: Option<&[String]>,
    date: &str,
) -> RulesReport {
    let mut report = check_with(referential, project, domains, date, &|_, _| None);
    report.warn_if_nothing_evaluated();
    report
}
