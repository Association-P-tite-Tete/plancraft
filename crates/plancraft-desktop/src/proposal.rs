//! Propositions en attente et demande à l'assistant (S14.13) : bandeau, aperçu sur le plan,
//! validation, modification, rejet. Aucune logique propre à l'interface (INV-2) : tout passe par
//! `proposal.*` et `assistant.*`. Une proposition d'un agent externe connecté en MCP et une de
//! l'assistant intégré suivent le même chemin (REQ-12).

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};

use plancraft_commands::assistant::{self, ConfigureOutput};
use plancraft_commands::proposal::{self, Proposal, ProposalSource, ProposalStep};
use plancraft_commands::view::format_length;
use plancraft_commands::{CommandError, Origin};
use plancraft_model::{LengthUnit, ProjectId};
use plancraft_render::interactive::{self, PlanFrame, ProposalOutline};
use serde::Serialize;
use serde_json::{json, Value};

use crate::inspector::{self, Choice, FieldKind};
use crate::log::LogOrigin;
use crate::{commandbar, Desktop, UiError, PLAN_VIEW};

/// Paramètre dérivé d'un tracé à deux points : sa longueur (REQ-05).
pub const LENGTH: &str = "length";
/// Au-delà, un tracé est résumé par son nombre de points.
const POINTS_MAX: usize = 4;

/// Hauteur (pixels logiques) du bandeau, au-dessus de la barre de commande : champ de demande
/// ou réglage seul, proposition.
const BAND_ASK: f64 = 150.0;
const BAND_FULL: f64 = 190.0;

/// Hauteur de la fiche d'un objet 3D déposé.
const BAND_MODEL: f64 = 164.0;

/// Hauteur de la bande du soleil, sous une vue 3D (S24.24).
const BAND_SUN: f64 = 44.0;

fn band_height(proposal: bool, open: bool) -> f64 {
    match (proposal, open) {
        (true, _) => BAND_FULL,
        (false, true) => BAND_ASK,
        (false, false) => 0.0,
    }
}

/// Demande en cours ou dernière réponse de l'assistant.
#[derive(Debug, Default)]
pub(crate) struct Ask {
    /// Champ de demande ouvert.
    open: bool,
    busy: bool,
    /// Consommation de la dernière demande aboutie.
    usage: Option<Value>,
    /// Document de la demande.
    doc: String,
    /// Dernière demande envoyée, gardée pour y joindre la réponse à une question.
    request: String,
    question: Option<String>,
    error: Option<CommandError>,
}

/// Aperçu calculé d'une proposition à un niveau, refait seulement quand l'un des deux change.
pub(crate) struct Cached {
    id: String,
    level: Option<ProjectId>,
    outline: Arc<ProposalOutline>,
}

/// Paramètre affiché d'une commande proposée (REQ-02).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Param {
    pub name: String,
    pub kind: FieldKind,
    /// Description du schéma, en infobulle.
    pub description: String,
    pub value: Value,
    /// Valeur lisible : longueur dans l'unité du projet, nom du niveau.
    pub text: String,
    pub editable: bool,
    pub choices: Vec<Choice>,
    /// Nombre de points d'un tracé trop long pour être écrit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<usize>,
}

/// Commande proposée : nom du registre et paramètres.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub command: String,
    pub params: Vec<Param>,
}

/// Proposition montrée par le bandeau : la plus récente.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub request: Option<String>,
    pub source: ProposalSource,
    pub steps: Vec<Step>,
    /// Propositions en attente, celle-ci comprise.
    pub pending: usize,
    /// La dernière validation a trouvé un conflit : objets surlignés dans la vue (REQ-09).
    pub conflicts: usize,
}

/// État du bandeau.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BandState {
    /// Hauteur du bandeau en pixels logiques ; 0 : rien à montrer.
    pub height: f64,
    /// Champ de demande ouvert.
    pub open: bool,
    pub busy: bool,
    pub question: Option<String>,
    pub error: Option<UiError>,
    /// Réglage de l'assistant intégré ; absent tant que rien n'est réglé (REQ-08).
    pub assistant: Option<ConfigureOutput>,
    /// Nom à afficher du fournisseur réglé ; vide pour une adresse saisie.
    pub provider_name: String,
    /// Consommation de la dernière demande (S14.25/REQ-14) : `assistant.ask`, sortie `usage`.
    pub usage: Option<Value>,
    /// L'assistant intégré peut servir ici : il lui faut le trousseau du système, que le
    /// navigateur n'a pas.
    pub available: bool,
    pub proposal: Option<Card>,
    /// Objet 3D déposé qui attend sa licence.
    pub model: Option<crate::model_import::ModelForm>,
}

/// Unité du bandeau et de l'aperçu : le mètre pour un projet métrique (REQ-02), quelle que soit
/// l'unité du projet ; un nombre tapé sans unité se lit dans la même.
fn band_unit(project: LengthUnit) -> LengthUnit {
    match project {
        LengthUnit::FootInch => LengthUnit::FootInch,
        LengthUnit::Millimeter | LengthUnit::Centimeter | LengthUnit::Meter => LengthUnit::Meter,
    }
}

/// Longueur lisible sans perte : en centimètres quand le mètre à deux décimales l'arrondirait.
fn readable(mm: f64, unit: LengthUnit, lang: &str) -> String {
    let exact = (mm / 10.0 - (mm / 10.0).round()).abs() < 1e-3;
    let unit = if unit == LengthUnit::Meter && !exact {
        LengthUnit::Centimeter
    } else {
        unit
    };
    format_length(mm, unit, lang)
}

fn point(v: &Value) -> Option<[f64; 2]> {
    let a = v.as_array().filter(|a| a.len() == 2)?;
    Some([a[0].as_f64()?, a[1].as_f64()?])
}

fn points(v: &Value) -> Option<Vec<[f64; 2]>> {
    let a = v.as_array().filter(|a| !a.is_empty())?;
    a.iter().map(point).collect()
}

/// Tracé ouvert à deux points de l'entrée `input`.
fn segment(input: &Value) -> Option<[[f64; 2]; 2]> {
    if input["closed"] == true {
        return None;
    }
    points(&input["points"])?.try_into().ok()
}

fn length([a, b]: [[f64; 2]; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Paramètres lisibles d'une étape : longueurs dans l'unité du projet, nom du niveau ; sans le
/// document, les identifiants ni les valeurs absentes.
fn params(
    schema: &Value,
    step: &ProposalStep,
    p: &Proposal,
    unit: LengthUnit,
    lang: &str,
) -> Vec<Param> {
    let mm = |v: f64| readable(v, unit, lang);
    let mut out = Vec::new();
    if let Some(s) = segment(&step.input) {
        out.push(Param {
            name: LENGTH.to_owned(),
            kind: FieldKind::Number,
            description: String::new(),
            value: json!(length(s)),
            text: mm(length(s)),
            editable: true,
            choices: Vec::new(),
            points: None,
        });
    }
    for f in inspector::all_fields(schema, &step.input) {
        if f.value.is_null() {
            continue;
        }
        let level = (f.name == "level_id")
            .then(|| {
                let levels = &p.project.levels;
                levels.iter().find(|l| json!(l.id) == f.value)
            })
            .flatten();
        let identifier = f.name.ends_with("_id") || f.name.ends_with("_ids") || f.name == "id";
        let mut count = None;
        let text = match (&f.kind, &f.value) {
            _ if level.is_some() => level.map(|l| l.name.clone()).unwrap_or_default(),
            _ if identifier => continue,
            (FieldKind::Number, v) if commandbar::is_length(&f) => {
                v.as_f64().map(&mm).unwrap_or_default()
            }
            (FieldKind::Complex | FieldKind::Point, v) => {
                let pts = points(v).or_else(|| point(v).map(|p| vec![p]));
                match pts {
                    Some(pts) if pts.len() <= POINTS_MAX => pts
                        .iter()
                        .map(|p| format!("({} ; {})", mm(p[0]), mm(p[1])))
                        .collect::<Vec<_>>()
                        .join(" "),
                    Some(pts) => {
                        count = Some(pts.len());
                        String::new()
                    }
                    None => v.to_string(),
                }
            }
            (_, Value::String(s)) => s.clone(),
            (_, v) => v.to_string(),
        };
        let editable = level.is_none()
            && matches!(
                f.kind,
                FieldKind::Number | FieldKind::Integer | FieldKind::Boolean | FieldKind::Choice
            );
        out.push(Param {
            name: f.name,
            kind: f.kind,
            description: f.description,
            value: f.value,
            text,
            editable,
            choices: f.choices,
            points: count,
        });
    }
    out
}

/// Entrée d'étape où le paramètre `name` prend la valeur saisie `value`. La longueur d'un tracé
/// à deux points déplace le second.
fn changed(
    schema: &Value,
    input: &Value,
    name: &str,
    value: Value,
    unit: LengthUnit,
) -> Option<Value> {
    let mut out = input.clone();
    if let (LENGTH, Some(s)) = (name, segment(input)) {
        let wanted = match &value {
            Value::String(t) => plancraft_render::tools::eval_length(t, unit)?,
            v => v.as_f64()?,
        };
        let now = length(s);
        if wanted <= 0.0 || now <= 0.0 {
            return None;
        }
        let ([a, b], k) = (s, wanted / now);
        out["points"][1] = json!([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]);
        return Some(out);
    }
    let fields = inspector::all_fields(schema, input);
    let field = fields.iter().find(|f| f.name == name)?;
    out[name] = commandbar::convert(Some(field), value, unit)?;
    Some(out)
}

impl Desktop {
    /// Proposition montrée : la plus récente du document (identifiants dans l'ordre du temps).
    fn pending(&self) -> Option<(Arc<Proposal>, usize)> {
        let ws = self.ws();
        let d = ws.doc(self.doc.as_deref()?).ok()?;
        let p = d.proposals.values().next_back()?.clone();
        Some((p, d.proposals.len()))
    }

    fn asking(&self) -> std::sync::MutexGuard<'_, Ask> {
        self.ask.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// État du bandeau de proposition et du champ de demande (REQ-02, REQ-08).
    pub fn proposal_state(&self) -> BandState {
        let unit = band_unit(self.length_unit());
        let proposal = self.pending().map(|(p, pending)| Card {
            steps: p
                .steps
                .iter()
                .map(|s| Step {
                    command: s.command.clone(),
                    params: self
                        .registry
                        .input_schema(&s.command)
                        .map(|schema| params(schema, s, &p, unit, &self.lang))
                        .unwrap_or_default(),
                })
                .collect(),
            id: p.id.clone(),
            title: p.title.clone(),
            request: p.request.clone(),
            source: p.source,
            pending,
            conflicts: self.conflicts_of(&p.id).len(),
        });
        let assistant = assistant::status(&self.ws());
        let ask = self.asking();
        let open = ask.open && self.doc.is_some();
        // Une demande partie d'un autre document ne se montre pas dans celui-ci.
        let here = self.doc.as_deref() == Some(ask.doc.as_str());
        BandState {
            height: band_height(proposal.is_some(), open),
            model: self.model_form(),
            open,
            busy: ask.busy,
            question: ask.question.clone().filter(|_| here),
            error: ask.error.as_ref().filter(|_| here).map(|e| self.error(e)),
            provider_name: assistant
                .as_ref()
                .map(|a| assistant::provider_name(&a.provider).to_owned())
                .unwrap_or_default(),
            usage: ask.usage.clone(),
            assistant,
            available: cfg!(not(target_arch = "wasm32")),
            proposal,
        }
    }

    /// Hauteur du bandeau et de la bande du soleil, sans lire le reste de son état : relue à chaque rafraîchissement.
    pub fn band_height(&self) -> f64 {
        let open = self.doc.is_some() && self.asking().open;
        let sun = if self.shown_3d().is_some() {
            BAND_SUN
        } else {
            0.0
        };
        let model = if self.model_form().is_some() {
            BAND_MODEL
        } else {
            0.0
        };
        band_height(self.pending().is_some(), open) + sun + model
    }

    /// Ouvre ou ferme le champ de demande ; fermé, la question et l'erreur sont oubliées.
    pub fn open_ask(&mut self, open: bool) {
        let mut ask = self.asking();
        ask.open = open;
        if !open {
            ask.question = None;
            ask.error = None;
        }
    }

    /// Envoie une demande à l'assistant (REQ-07) par `assistant.ask`, hors du fil de
    /// l'interface : la réponse (proposition, question, erreur) arrive avec un changement de
    /// [`Desktop::generation`]. Après une question, le texte y répond : la demande d'origine et
    /// la question repartent avec lui.
    pub fn ask(&mut self, text: &str) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        let text = text.trim();
        let request = {
            let mut ask = self.asking();
            if ask.busy || text.is_empty() {
                return Ok(());
            }
            let request = match ask.question.take() {
                Some(q) if ask.doc == doc => format!("{}\n\n{q}\n{text}", ask.request),
                _ => text.to_owned(),
            };
            let usage = ask.usage.take();
            *ask = Ask {
                usage,
                open: true,
                busy: true,
                doc: doc.clone(),
                request: request.clone(),
                question: None,
                error: None,
            };
            request
        };
        // Soleil au curseur : écrit avant que l'assistant ne lise le projet.
        let _ = self.settle_sun();
        let input = json!({ "doc": doc, "text": request, "language": self.lang });
        let (reg, ws) = (self.registry.clone(), self.workspace.clone());
        let (ask, log, generation) = (self.ask.clone(), self.log.clone(), self.generation.clone());
        let work = move || {
            // Une panique finit la demande en erreur : sans cela, elle resterait en cours.
            let out = catch_unwind(AssertUnwindSafe(|| {
                assistant::ask_shared(&reg, &ws, input, Origin::Ui, None)
            }))
            .unwrap_or_else(|_| {
                Err(CommandError::new("assistant_failed")
                    .param("reason", "provider")
                    .param("detail", ""))
            });
            log.lock().unwrap_or_else(PoisonError::into_inner).push(
                "assistant.ask",
                LogOrigin::Ui,
                out.as_ref().err().map(|e| e.code.clone()),
            );
            finish(&ask, out);
            generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        };
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(work);
        #[cfg(target_arch = "wasm32")]
        work();
        Ok(())
    }

    /// Valide la proposition montrée par `proposal.apply` (REQ-04). En conflit, elle est gardée
    /// et les objets en cause sont surlignés (REQ-09).
    pub fn apply_proposal(&mut self, id: &str) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        self.conflicts = None;
        let r = self.execute("proposal.apply", json!({ "doc": doc, "proposal_id": id }));
        if r.as_ref().is_err_and(|e| e.code == "proposal_conflict") {
            let ids = {
                let ws = self.ws();
                ws.doc(&doc)
                    .ok()
                    .and_then(|d| {
                        let p = d.proposals.get(id)?;
                        Some(proposal::conflicting(p, &d.project))
                    })
                    .unwrap_or_default()
            };
            self.conflicts = Some((id.to_owned(), ids));
            self.outline = None;
        }
        r
    }

    /// Rejette la proposition par `proposal.discard` (REQ-06).
    pub fn discard_proposal(&mut self, id: &str) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        self.execute("proposal.discard", json!({ "doc": doc, "proposal_id": id }))
    }

    /// Change le paramètre `name` de l'étape `step` : la proposition est recréée sur le projet
    /// courant et l'aperçu refait (REQ-05). Une valeur refusée laisse la proposition d'avant.
    pub fn revise_proposal(
        &mut self,
        id: &str,
        step: usize,
        name: &str,
        value: Value,
    ) -> Result<(), UiError> {
        let doc = self.doc_or_err()?;
        let unit = band_unit(self.length_unit());
        let result = {
            let mut ws = self
                .workspace
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let mut steps = proposal::proposal(&ws, &doc, id)
                .map_err(|e| self.error(&e))?
                .steps
                .clone();
            let input = steps.get(step).and_then(|s| {
                let schema = self.registry.input_schema(&s.command).ok()?;
                changed(schema, &s.input, name, value.clone(), unit)
            });
            let Some(input) = input else {
                return Err(self.ui_error(
                    "invalid_input",
                    "proposal-banner-invalid",
                    json!({ "value": value.as_str().map_or(value.to_string(), str::to_owned) }),
                ));
            };
            steps[step].input = input;
            proposal::recreate(&self.registry, &mut ws, &doc, id, steps)
        };
        let error = result.as_ref().err().map(|e| e.code.clone());
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push("proposal.create", LogOrigin::Ui, error);
        result.map(|_| ()).map_err(|e| self.error(&e))
    }

    fn conflicts_of(&self, id: &str) -> BTreeSet<ProjectId> {
        match &self.conflicts {
            Some((p, ids)) if p == id => ids.clone(),
            _ => BTreeSet::new(),
        }
    }

    /// Aperçu de la proposition montrée au niveau `level` (REQ-01), gardé d'une image à l'autre.
    pub fn proposal_outline(&mut self, level: Option<ProjectId>) -> Option<Arc<ProposalOutline>> {
        let Some((p, _)) = self.pending() else {
            self.outline = None;
            return None;
        };
        if let Some(c) = &self.outline {
            if c.id == p.id && c.level == level {
                return Some(c.outline.clone());
            }
        }
        let conflicts = self.conflicts_of(&p.id);
        let outline = {
            let ws = self.ws();
            let doc = self.doc.as_deref()?;
            interactive::proposal_outline(&ws, doc, PLAN_VIEW, self.viewport, level, &p, &conflicts)
                .ok()?
        };
        let outline = Arc::new(outline);
        self.outline = Some(Cached {
            id: p.id.clone(),
            level,
            outline: outline.clone(),
        });
        Some(outline)
    }

    /// Tracés de l'aperçu dans la vue `frame`, en mm : lignes en tireté, longueurs écrites et
    /// contours des objets en conflit.
    pub(crate) fn proposal_drawing(&mut self, frame: &PlanFrame) -> ProposalDrawing {
        // Mur ou cloison de l'outil Croquis (S14.16), dans le même magenta tireté.
        let (mut lines, mut labels) = (Vec::new(), Vec::new());
        if let Some(([a, b], text)) = self.sketch_drawing() {
            lines.push(vec![a, b]);
            labels.push(([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], text));
        }
        let Some(o) = self.proposal_outline(frame.level) else {
            return ProposalDrawing {
                lines,
                labels,
                ..ProposalDrawing::default()
            };
        };
        let unit = band_unit(self.length_unit());
        // Objet en conflit tel qu'il est ; supprimé du projet, tel que la proposition l'attend.
        let conflicts = o
            .conflicts
            .iter()
            .flat_map(|(id, proposed)| {
                let current = frame.outlines(&[*id]);
                if current.is_empty() {
                    proposed.clone()
                } else {
                    current
                }
            })
            .collect();
        lines.extend(o.lines.iter().cloned());
        lines.extend(frame.outlines(&o.removed));
        labels.extend(
            o.lengths
                .iter()
                .map(|(at, mm)| (*at, readable(*mm, unit, &self.lang))),
        );
        ProposalDrawing {
            lines,
            labels,
            conflicts,
        }
    }
}

/// Tracés de l'aperçu d'une proposition, en mm.
#[derive(Debug, Default)]
pub(crate) struct ProposalDrawing {
    pub lines: Vec<Vec<[f64; 2]>>,
    pub labels: Vec<([f64; 2], String)>,
    pub conflicts: Vec<Vec<[f64; 2]>>,
}

/// Range la réponse de l'assistant ; une proposition ferme le champ de demande.
fn finish(ask: &Mutex<Ask>, out: Result<Value, CommandError>) {
    let mut ask = ask.lock().unwrap_or_else(PoisonError::into_inner);
    ask.busy = false;
    match out {
        Ok(v) => {
            ask.usage = v.get("usage").cloned();
            ask.question = v["question"].as_str().map(str::to_owned);
            ask.open = ask.question.is_some();
        }
        Err(e) => ask.error = Some(e),
    }
}
