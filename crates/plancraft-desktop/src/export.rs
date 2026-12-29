//! Fenêtres Imprimer et Exporter (S24.16). Aucune commande nouvelle (INV-1) : les formats
//! viennent de `io.formats.list`, les options du schéma d'entrée de la commande d'export de
//! chaque format ; le dialogue appelle cette commande. Un export long tourne sur une copie de
//! l'espace de travail, hors du fil de l'interface, avec progression et annulation (S02.6).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::ui_views::ViewTabs;
use plancraft_commands::view::PlanView;
use plancraft_commands::{i18n, CommandError, Env, Origin, Progress};
use plancraft_model::write_archive;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::inspector::{self, FieldKind};
use crate::log::LogOrigin;
use crate::{Desktop, UiError, PLAN_VIEW};

/// Champs jamais montrés en option : document et chemin (posés par le dialogue), feuilles
/// (cases à cocher à part, REQ-03).
const HIDDEN: &[&str] = &["doc", "path", "sheet_ids", DIR, FOLDER_SHEETS];
/// Vue exportée : liste des façades et des coupes du projet (S06.3, S06.4).
const VIEW_ID: &str = "view_id";
/// Champ des feuilles exportées (REQ-03).
pub const SHEETS: &str = "sheet_ids";
/// Champs d'une commande qui écrit un dossier : le dossier, ses feuilles.
const DIR: &str = "dir";
const FOLDER_SHEETS: &str = "sheets";
/// Dossier de revue (S14.17) : seul format qui écrit un dossier.
const REVIEW: &str = "review";
const REVIEW_COMMAND: &str = "review.export";
const REVIEW_PAGE: &str = "index.html";
/// Rapport de visite (S21.3), lancé par le panneau Désordres (S24.19).
pub const VISIT_REPORT: &str = "visit_report";
const VISIT_COMMAND: &str = "visit.report";
/// Format des feuilles : proposé par la fenêtre Imprimer, pas par la fenêtre Exporter.
const PDF: &str = "pdf";
/// Ce que propose la fenêtre Exporter : groupe, ligne, formats de la ligne (le premier d'abord).
/// Un format absent d'ici a sa propre ligne dans [`OTHER_GROUP`].
const FAMILIES: &[(&str, &str, &[&str])] = &[
    ("pro", "model", &["ifc4"]),
    ("pro", "plan", &["dxf", "dwg"]),
    ("pro", "remarks", &["bcf"]),
    ("show", "image", &[VIEW_IMAGE, "svg"]),
    ("show", "review", &[REVIEW]),
    ("show", "room", &["usdz"]),
    ("solid", "mesh", &["gltf", "obj"]),
    ("solid", "maquette", &["print3d"]),
];
const OTHER_GROUP: &str = "other";
/// Options montrées d'emblée ; les autres attendent sous « Plus de réglages ».
const MAIN_OPTIONS: &[&str] = &[
    "phase",
    "view",
    VIEW_ID,
    "level_id",
    "sheet_id",
    "format",
    "include_hidden",
    "anonymize",
];
/// Dossier des options retenues par projet, dans le stockage de l'application (REQ-11).
const MEMORY_DIR: &str = "export";

/// Option d'export, générée depuis le schéma de la commande (REQ-02).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportOption {
    pub name: String,
    /// Libellé traduit (`export-option-<commande>-<champ>`), sinon description du schéma.
    pub label: String,
    pub kind: FieldKind,
    /// Choix d'une liste fermée, libellés traduits (`export-value-<valeur>`).
    pub choices: Vec<ExportChoice>,
    /// Valeur de départ : option retenue, sinon défaut du schéma ou premier choix obligatoire.
    pub value: Value,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub required: bool,
    /// Montrée d'emblée ; sinon sous « Plus de réglages ».
    pub main: bool,
    /// Ce que veut dire une liste laissée vide (`export-empty-<champ>`).
    pub empty: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportChoice {
    pub value: Value,
    pub label: String,
}

/// Format proposé par le dialogue (REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportFormat {
    pub id: String,
    pub name: String,
    /// Extensions, point compris ; la première nomme le fichier proposé.
    pub extensions: Vec<String>,
    pub command: String,
    /// Entrée imposée par le format (`{"format": "svg"}`).
    pub fixed: Map<String, Value>,
    pub options: Vec<ExportOption>,
    /// La commande accepte `sheet_ids` : cases des feuilles (REQ-03).
    pub sheets: bool,
    /// Tâche longue : progression et bouton Annuler (REQ-06).
    pub long_running: bool,
    /// Le format écrit un dossier, pas un fichier (S14.17).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<ExportFolder>,
}

/// Groupe de la fenêtre Exporter : ce que l'utilisateur veut faire du fichier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportGroup {
    pub id: String,
    pub name: String,
    pub families: Vec<ExportFamily>,
}

/// Ligne de la fenêtre Exporter : un ou plusieurs formats qui servent à la même chose.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportFamily {
    pub id: String,
    pub name: String,
    /// À qui ou à quoi sert le fichier ; vide si le format n'est pas décrit.
    pub hint: String,
    /// Ce que contient le fichier.
    pub detail: String,
    pub formats: Vec<String>,
    /// Extensions des fichiers que ses formats écrivent.
    pub extensions: Vec<String>,
}

/// Dossier écrit par un format (S14.17).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportFolder {
    /// Fichier à ouvrir ; il se suffit, la page web ne télécharge que lui.
    pub entry: String,
    /// Ajouté au nom du projet pour nommer le dossier.
    pub suffix: String,
    /// Ce que l'utilisateur en fait, montré sous les options.
    pub hint: String,
}

impl ExportFormat {
    /// Extension du fichier écrit avec ces options : celle que nomme l'option `format` si la
    /// commande en écrit plusieurs (STL, 3MF), sinon la première.
    pub fn extension(&self, options: &Map<String, Value>) -> &str {
        let chosen = options
            .get("format")
            .and_then(Value::as_str)
            .map(|v| format!(".{v}"));
        self.extensions
            .iter()
            .find(|e| Some(*e) == chosen.as_ref())
            .or(self.extensions.first())
            .map_or("", String::as_str)
    }
}

/// Listes d'identifiants proposées dans les options : `(identifiant, nom)`.
#[derive(Default)]
struct Choices {
    levels: Vec<(String, String)>,
    sheets: Vec<(String, String)>,
    /// Façades et coupes, avec leur sorte de vue (`elevation`, `section`).
    views: Vec<(String, String, &'static str)>,
}

fn id_choices<'a>(list: impl Iterator<Item = (&'a String, &'a String)>) -> Vec<ExportChoice> {
    list.map(|(id, name)| ExportChoice {
        value: json!(id),
        label: name.clone(),
    })
    .collect()
}

/// Feuille à cocher (REQ-03).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportSheet {
    pub sheet_id: String,
    pub name: String,
    /// Son cartouche montre l'adresse du chantier : à dire avant de l'envoyer à quelqu'un.
    pub shows_address: bool,
}

impl ExportDialog {
    /// Format ou document `id`, avec le nom de fichier proposé sans extension : celui du projet,
    /// suivi du nom du document pour ne pas proposer d'écraser le dossier de plans, ou de celui
    /// du dossier que le format écrit.
    pub fn target(&self, id: &str) -> Option<(&ExportFormat, String)> {
        let format = self.formats.iter().find(|f| f.id == id);
        let stem = |f: &ExportFormat| match &f.folder {
            Some(d) => format!("{} - {}", self.file_stem, d.suffix),
            None => self.file_stem.clone(),
        };
        format.map(|f| (f, stem(f))).or_else(|| {
            let f = self.documents.iter().find(|f| f.id == id)?;
            Some((f, format!("{} - {}", self.file_stem, f.name)))
        })
    }
}

/// Contenu du dialogue : formats, feuilles, choix retenus, nom de fichier proposé.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExportDialog {
    pub formats: Vec<ExportFormat>,
    /// Formats de la fenêtre Exporter, par usage ; le PDF des feuilles est dans Imprimer.
    pub groups: Vec<ExportGroup>,
    /// Documents lancés par un panneau, hors de la liste du dialogue : rapport de visite (S24.19).
    pub documents: Vec<ExportFormat>,
    pub sheets: Vec<ExportSheet>,
    /// Format retenu au dernier export réussi de ce projet (REQ-11).
    pub format: Option<String>,
    /// Nom de fichier sans extension : nom du projet (REQ-04).
    pub file_stem: String,
    /// L'impression est possible : `export.pdf` est dans l'application (REQ-09, REQ-10).
    pub can_print: bool,
}

/// Demande d'export validée par l'utilisateur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportRequest {
    pub format: String,
    pub path: String,
    #[serde(default)]
    pub options: Map<String, Value>,
    /// Feuilles cochées ; absent : toutes (ou le format n'en a pas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExportState {
    #[default]
    Idle,
    Running,
    Done,
    Failed,
    Cancelled,
}

/// Avancement de l'export en cours ou du dernier export (REQ-06 à REQ-08).
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct ExportStatus {
    pub state: ExportState,
    pub format: Option<String>,
    pub path: Option<String>,
    pub percent: u8,
    /// Étape traduite.
    pub message: String,
    /// Sortie de la commande, une fois l'export réussi.
    pub output: Value,
    /// Erreur traduite (REQ-08) ; `cancelled` après une annulation (REQ-07).
    pub error: Option<UiError>,
    /// L'export peut être annulé (tâche longue en cours).
    pub cancellable: bool,
}

/// Export en cours : progression publiée par la commande et jeton d'annulation.
#[derive(Default)]
pub struct ExportJob {
    status: Mutex<ExportStatus>,
    cancel: AtomicBool,
    lang: Mutex<String>,
    /// L'export tourne dans une autre instance du cœur (S14.22/REQ-11).
    detached: AtomicBool,
    /// Pause après chaque étape publiée (essais de l'annulation), en millisecondes.
    throttle_ms: std::sync::atomic::AtomicU64,
}

/// Export confié à une autre instance du cœur (S14.22/REQ-11) : une page n'a qu'un fil, le worker
/// qui calcule reçoit la commande, son entrée et une copie du projet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetachedExport {
    pub command: String,
    pub input: Value,
    /// Vue plan et ce qu'elle masque : hors du fichier de projet, mais suivis par l'export.
    pub plan: PlanView,
    pub tabs: ViewTabs,
    /// Projet au format `.plancraft`, sans son historique.
    #[serde(skip)]
    pub project: Vec<u8>,
}

impl ExportJob {
    fn status(&self) -> std::sync::MutexGuard<'_, ExportStatus> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Progress for ExportJob {
    fn report(&self, percent: u8, message_key: &str) {
        let lang = self.lang.lock().unwrap_or_else(|e| e.into_inner()).clone();
        {
            let mut s = self.status();
            s.percent = percent;
            s.message = i18n::translate(&lang, message_key, &Map::new());
        }
        let ms = self.throttle_ms.load(Ordering::SeqCst);
        if ms > 0 {
            #[cfg(not(target_arch = "wasm32"))]
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// Texte de `key` dans `lang` s'il existe (ou en français), sinon `fallback`.
fn label(lang: &str, key: &str, fallback: &str) -> String {
    if i18n::has_key(lang, key) || i18n::has_key("fr", key) {
        i18n::translate(lang, key, &Map::new())
    } else {
        fallback.to_owned()
    }
}

/// Extensions d'un format listé, celle du fichier écrit par l'export en tête (REQ-04).
fn extensions(f: &Value) -> Vec<String> {
    let mut out: Vec<String> = f["export_extension"]
        .as_str()
        .map(str::to_owned)
        .into_iter()
        .collect();
    for e in f["extension"]
        .as_str()
        .unwrap_or_default()
        .split_whitespace()
    {
        if !out.iter().any(|o| o == e) {
            out.push(e.to_owned());
        }
    }
    out
}

/// Formats rangés par usage, dans l'ordre de [`FAMILIES`] ; un format inconnu garde sa ligne.
fn groups(lang: &str, formats: &[ExportFormat]) -> Vec<ExportGroup> {
    let mut out: Vec<ExportGroup> = Vec::new();
    let mut push = |group: &str, family: ExportFamily| {
        if out.last().is_none_or(|g| g.id != group) {
            out.push(ExportGroup {
                id: group.to_owned(),
                name: label(lang, &format!("export-group-{group}"), group),
                families: Vec::new(),
            });
        }
        out.last_mut().expect("groupe ajouté").families.push(family);
    };
    let family = |id: &str, name: String, members: Vec<&ExportFormat>| {
        let described = |part: &str| label(lang, &format!("export-family-{id}-{part}"), "");
        ExportFamily {
            id: id.to_owned(),
            name,
            hint: described("hint"),
            detail: described("detail"),
            extensions: members
                .iter()
                .flat_map(|f| {
                    // Une option `format` fait choisir l'extension : elles sont toutes possibles.
                    let all = f.options.iter().any(|o| o.name == "format");
                    f.extensions.iter().take(if all { usize::MAX } else { 1 })
                })
                .cloned()
                .collect(),
            formats: members.iter().map(|f| f.id.clone()).collect(),
        }
    };
    for (group, id, ids) in FAMILIES {
        let members: Vec<&ExportFormat> = ids
            .iter()
            .filter_map(|i| formats.iter().find(|f| f.id == *i))
            .collect();
        if !members.is_empty() {
            let name = label(lang, &format!("export-family-{id}"), id);
            push(group, family(id, name, members));
        }
    }
    for f in formats {
        let known = |(_, _, ids): &(&str, &str, &[&str])| ids.contains(&f.id.as_str());
        if f.id != PDF && !FAMILIES.iter().any(known) {
            push(OTHER_GROUP, family(&f.id, f.name.clone(), vec![f]));
        }
    }
    out
}

/// Partie de clé d'une commande : `export.pdf` → `export-pdf`.
fn key_part(command: &str) -> String {
    command.replace(['.', '_'], "-")
}

fn translated(lang: &str, e: &CommandError) -> UiError {
    UiError {
        code: e.code.clone(),
        message: i18n::translate(lang, &e.message_key, &crate::shown_params(e)),
        path: (!e.path.is_empty()).then(|| e.path.clone()),
    }
}

/// Options retenues pour un projet (REQ-11).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Remembered {
    pub format: Option<String>,
    /// Options par format.
    #[serde(default)]
    pub options: Map<String, Value>,
}

fn memory_key(project_id: &str) -> String {
    format!("{MEMORY_DIR}/{project_id}.json")
}

fn remembered(env: &dyn Env, project_id: &str) -> Remembered {
    env.data_read(&memory_key(project_id))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn remember(env: &dyn Env, project_id: &str, req: &ExportRequest) {
    // Un document de panneau ne change pas le format proposé par le dialogue.
    if req.format == VISIT_REPORT {
        return;
    }
    let mut r = remembered(env, project_id);
    // Le PDF a sa fenêtre : il ne change pas le format que propose la fenêtre Exporter.
    if req.format != PDF {
        r.format = Some(req.format.clone());
    }
    r.options
        .insert(req.format.clone(), Value::Object(req.options.clone()));
    if let Ok(bytes) = serde_json::to_vec_pretty(&r) {
        let _ = env.data_write(&memory_key(project_id), &bytes);
    }
}

/// Largeur proposée d'une image HD de la vue 3D, en pixels (S24.24/REQ-09).
const HD_WIDTH: u32 = 3840;
/// Format d'une image de vue.
const VIEW_IMAGE: &str = "png_view";

impl Desktop {
    /// Prépare le dialogue Exporter pour une image de la vue 3D affichée, avec sa caméra
    /// (S24.24/REQ-09) ; la taille choisie la dernière fois est gardée.
    pub fn prepare_hd_image(&mut self) -> Result<(), UiError> {
        self.doc_or_err()?;
        let Some(id) = self.project_id() else {
            return Ok(());
        };
        let kept = remembered(self.env.as_ref(), &id)
            .options
            .remove(VIEW_IMAGE);
        let mut options = kept
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        if options.get("view") != Some(&json!("3d")) {
            options = Map::from_iter([("width_px".to_owned(), json!(HD_WIDTH))]);
        }
        // La vue affichée, avec ses niveaux : pas ceux du dernier export (S24.24/REQ-09).
        options.remove("level_id");
        options.remove(VIEW_ID);
        options.insert("view".into(), json!("3d"));
        let request = json!({ "format": VIEW_IMAGE, "options": options, "path": "" });
        if let Ok(req) = serde_json::from_value(request) {
            remember(self.env.as_ref(), &id, &req);
        }
        Ok(())
    }

    /// Identifiant du projet affiché, le même d'un enregistrement à l'autre (clé des options
    /// retenues).
    pub fn project_id(&self) -> Option<String> {
        let doc = self.doc.as_ref()?;
        Some(self.ws().doc(doc).ok()?.project.id.to_string())
    }

    /// Formats, options, feuilles et choix retenus du dialogue (REQ-01 à REQ-03, REQ-11).
    pub fn export_dialog(&mut self) -> Result<ExportDialog, UiError> {
        let doc = self.doc_or_err()?;
        let memory = self
            .project_id()
            .map(|id| remembered(self.env.as_ref(), &id))
            .unwrap_or_default();
        let listed = self.execute("io.formats.list", json!({ "direction": "write" }))?;
        let with_address = self.sheets_with_address(&doc);
        let sheets: Vec<ExportSheet> = self
            .execute("sheet.list", json!({ "doc": doc }))
            .ok()
            .and_then(|o| o["sheets"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|s| {
                Some(ExportSheet {
                    sheet_id: s["sheet_id"].as_str()?.to_owned(),
                    name: s["name"].as_str().unwrap_or_default().to_owned(),
                    shows_address: with_address.iter().any(|id| s["sheet_id"] == id.as_str()),
                })
            })
            .collect();
        let levels = self
            .levels()
            .ok()
            .and_then(|l| l["levels"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|l| {
                Some((
                    l["level_id"].as_str()?.to_owned(),
                    l["name"].as_str().unwrap_or_default().to_owned(),
                ))
            })
            .collect();
        let choices = Choices {
            levels,
            sheets: sheets
                .iter()
                .map(|s| (s.sheet_id.clone(), s.name.clone()))
                .collect(),
            views: self.export_views(&doc),
        };
        let mut formats = Vec::new();
        for f in listed["formats"].as_array().into_iter().flatten() {
            let Some(command) = f["export_command"].as_str() else {
                continue;
            };
            // REQ-01 : seulement les commandes de cette application (S14.22 : DESKTOP_ONLY).
            let Ok(schema) = self.registry.input_schema(command) else {
                continue;
            };
            let id = f["id"].as_str().unwrap_or_default().to_owned();
            // Le DWG passe par un convertisseur installé sur l'ordinateur (S12.4) : jamais dans
            // le navigateur.
            if cfg!(target_arch = "wasm32") && id == "dwg" {
                continue;
            }
            let fixed = f["export_input"].as_object().cloned().unwrap_or_default();
            let kept = memory.options.get(&id).and_then(Value::as_object);
            let options = self.export_options(command, schema, &fixed, kept, &choices);
            formats.push(ExportFormat {
                name: label(
                    &self.lang,
                    &format!("export-format-{id}"),
                    f["name"].as_str().unwrap_or(&id),
                ),
                extensions: extensions(f),
                command: command.to_owned(),
                sheets: schema["properties"].get(SHEETS).is_some(),
                long_running: self.registry.is_long_running(command),
                fixed,
                options,
                folder: None,
                id,
            });
        }
        formats.extend(self.review_format());
        let file_stem = self
            .status()
            .project
            .filter(|p| !p.trim().is_empty())
            .unwrap_or_else(|| "PlanCraft".into());
        Ok(ExportDialog {
            format: memory.format.filter(|m| formats.iter().any(|f| &f.id == m)),
            can_print: self.registry.input_schema("export.pdf").is_ok(),
            documents: self.export_documents(),
            groups: groups(&self.lang, &formats),
            formats,
            sheets,
            file_stem,
        })
    }

    /// Feuilles dont le cartouche montre l'adresse du chantier.
    fn sheets_with_address(&self, doc: &str) -> Vec<String> {
        let ws = self.ws();
        let Ok(d) = ws.doc(doc) else {
            return Vec::new();
        };
        let p = &d.project;
        let shown = |i: usize| {
            let (_, block) = plancraft_commands::titleblock::resolve(p, i)?;
            let mut fields = block.fields.iter();
            fields.find(|f| f.name == "site_address" && !f.value.is_empty())?;
            Some(p.sheets[i].id.to_string())
        };
        (0..p.sheets.len()).filter_map(shown).collect()
    }

    /// « Partager pour revue » (S14.17) : un dossier, donc hors de `io.formats.list`.
    fn review_format(&self) -> Option<ExportFormat> {
        let schema = self.registry.input_schema(REVIEW_COMMAND).ok()?;
        // Un seul choix, jamais repris du dernier envoi : la page part chez quelqu'un d'autre.
        let mut options = self.export_options(
            REVIEW_COMMAND,
            schema,
            &Map::new(),
            None,
            &Choices::default(),
        );
        options.retain(|o| o.name == "include_hidden");
        let lang = &self.lang;
        Some(ExportFormat {
            id: REVIEW.into(),
            name: label(lang, "export-format-review", REVIEW),
            extensions: Vec::new(),
            command: REVIEW_COMMAND.into(),
            fixed: Map::new(),
            options,
            sheets: true,
            long_running: self.registry.is_long_running(REVIEW_COMMAND),
            folder: Some(ExportFolder {
                entry: REVIEW_PAGE.into(),
                suffix: label(lang, "review-folder", REVIEW),
                hint: label(lang, "review-share-hint", REVIEW),
            }),
        })
    }

    /// Documents d'un panneau (S24.19/REQ-11) : même dialogue d'enregistrement, même progression
    /// et même annulation qu'un export, sans figurer parmi les formats proposés.
    fn export_documents(&self) -> Vec<ExportFormat> {
        let Ok(schema) = self.registry.input_schema(VISIT_COMMAND) else {
            return Vec::new();
        };
        vec![ExportFormat {
            id: VISIT_REPORT.into(),
            name: label(&self.lang, "defect-panel-report", VISIT_REPORT),
            extensions: vec![".pdf".into()],
            command: VISIT_COMMAND.into(),
            sheets: false,
            folder: None,
            long_running: self.registry.is_long_running(VISIT_COMMAND),
            fixed: Map::new(),
            options: self.export_options(
                VISIT_COMMAND,
                schema,
                &Map::new(),
                None,
                &Choices::default(),
            ),
        }]
    }

    /// Façades et coupes du projet, dans l'ordre de leurs listes.
    fn export_views(&mut self, doc: &str) -> Vec<(String, String, &'static str)> {
        let mut views = Vec::new();
        for (command, field, kind) in [
            ("elevation.list", "elevations", "elevation"),
            ("section.list", "sections", "section"),
        ] {
            let Ok(out) = self.execute(command, json!({ "doc": doc })) else {
                continue;
            };
            for v in out[field].as_array().into_iter().flatten() {
                if let (Some(id), Some(name)) = (v["id"].as_str(), v["name"].as_str()) {
                    views.push((id.to_owned(), name.to_owned(), kind));
                }
            }
        }
        views
    }

    fn export_options(
        &self,
        command: &str,
        schema: &Value,
        fixed: &Map<String, Value>,
        kept: Option<&Map<String, Value>>,
        lists: &Choices,
    ) -> Vec<ExportOption> {
        let required: Vec<&str> = schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let prefix = format!("export-option-{}", key_part(command));
        // Sans `required`, l'inspecteur ne prend aucun champ pour l'identifiant de l'objet.
        let mut open = schema.clone();
        open["required"] = json!([]);
        inspector::fields(&open, &Value::Null)
            .into_iter()
            .filter(|f| f.editable && !HIDDEN.contains(&f.name.as_str()))
            .filter(|f| !fixed.contains_key(&f.name))
            .filter_map(|f| {
                // Identifiants : niveau, feuille, façade et coupe se choisissent dans une liste ;
                // les autres ne sont pas des options du dialogue.
                let (kind, choices): (FieldKind, Vec<ExportChoice>) = match f.name.as_str() {
                    "level_id" => (
                        FieldKind::Choice,
                        id_choices(lists.levels.iter().map(|(i, n)| (i, n))),
                    ),
                    "sheet_id" => (
                        FieldKind::Choice,
                        id_choices(lists.sheets.iter().map(|(i, n)| (i, n))),
                    ),
                    VIEW_ID if lists.views.is_empty() => return None,
                    VIEW_ID => (
                        FieldKind::Choice,
                        id_choices(lists.views.iter().map(|(i, n, _)| (i, n))),
                    ),
                    n if n.ends_with("_id") => return None,
                    _ => (
                        f.kind.clone(),
                        f.choices
                            .iter()
                            // Façade et coupe : choisies par leur nom (`view_id`) ; pas de vue 3D
                            // en dessin vectoriel, ni dans le navigateur (S14.22).
                            .filter(|c| {
                                f.name != "view"
                                    || !matches!(c.value.as_str(), Some("elevation" | "section"))
                                        && (c.value != "3d"
                                            || !cfg!(target_arch = "wasm32")
                                                && fixed.get("format") != Some(&json!("svg")))
                            })
                            .map(|c| {
                                let v = c
                                    .value
                                    .as_str()
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| c.value.to_string());
                                let fallback = if c.description.is_empty() {
                                    v.clone()
                                } else {
                                    c.description.clone()
                                };
                                ExportChoice {
                                    value: c.value.clone(),
                                    label: label(
                                        &self.lang,
                                        &format!("export-value-{}", key_part(&v)),
                                        &fallback,
                                    ),
                                }
                            })
                            .collect(),
                    ),
                };
                let required = required.contains(&f.name.as_str());
                let default = schema["properties"][&f.name].get("default").cloned();
                let value = kept
                    .and_then(|k| k.get(&f.name).cloned())
                    .or(default)
                    .or_else(|| {
                        (required && kind == FieldKind::Choice)
                            .then(|| choices.first().map(|c: &ExportChoice| c.value.clone()))
                            .flatten()
                    })
                    .unwrap_or(Value::Null);
                // L'échelle d'une maquette dit sa taille ; celle d'une image, sa finesse.
                let main = required
                    || MAIN_OPTIONS.contains(&f.name.as_str())
                    || f.name == "scale" && command != "view.export";
                let empty = label(
                    &self.lang,
                    &format!("export-empty-{}", key_part(&f.name)),
                    &i18n::translate(&self.lang, "export-dialog-default", &Map::new()),
                );
                Some(ExportOption {
                    label: label(
                        &self.lang,
                        &format!("{prefix}-{}", key_part(&f.name)),
                        &f.description,
                    ),
                    name: f.name,
                    kind,
                    choices,
                    value,
                    minimum: f.minimum,
                    maximum: f.maximum,
                    required,
                    main,
                    empty,
                })
            })
            .collect()
    }

    /// Entrée de la commande d'export : options saisies (vides retirées), entrée imposée par le
    /// format, feuilles cochées, document et chemin.
    fn export_input(&mut self, req: &ExportRequest) -> Result<(ExportFormat, Value), UiError> {
        let doc = self.doc_or_err()?;
        let dialog = self.export_dialog()?;
        let format = dialog
            .formats
            .into_iter()
            .chain(dialog.documents)
            .find(|f| f.id == req.format)
            .ok_or_else(|| {
                self.ui_error(
                    "format_not_supported",
                    "export-dialog-unknown-format",
                    json!({ "format": req.format }),
                )
            })?;
        let mut input: Map<String, Value> = req
            .options
            .iter()
            .filter(|(k, v)| {
                !v.is_null() && v.as_str() != Some("") && !HIDDEN.contains(&k.as_str())
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        input.extend(format.fixed.clone());
        // Façade ou coupe choisie : elle décide de la sorte de vue de `view.export`.
        if let Some(id) = input.get(VIEW_ID).and_then(Value::as_str) {
            let kind = self
                .export_views(&doc)
                .into_iter()
                .find(|(v, ..)| v == id)
                .map(|(.., kind)| kind);
            if let (Some(kind), true) = (kind, format.options.iter().any(|o| o.name == "view")) {
                input.insert("view".into(), json!(kind));
            }
        }
        let (path, sheets) = match &format.folder {
            Some(_) => (DIR, FOLDER_SHEETS),
            None => ("path", SHEETS),
        };
        if format.sheets {
            if let Some(ids) = &req.sheet_ids {
                input.insert(sheets.into(), json!(ids));
            }
        }
        input.insert("doc".into(), json!(doc));
        input.insert(path.into(), json!(req.path));
        Ok((format, Value::Object(input)))
    }

    /// Contrôle la demande et marque l'export en cours.
    fn export_begin(
        &mut self,
        req: &ExportRequest,
        detached: bool,
    ) -> Result<(ExportFormat, Value), UiError> {
        if self.export.status().state == ExportState::Running {
            return Err(self.ui_error("export_running", "export-dialog-running", json!({})));
        }
        let (format, input) = self.export_input(req)?;
        let _ = self.settle_sun();
        let job = &self.export;
        job.cancel.store(false, Ordering::SeqCst);
        job.detached.store(detached, Ordering::SeqCst);
        *job.lang.lock().unwrap_or_else(|e| e.into_inner()) = self.lang.clone();
        *job.status() = ExportStatus {
            state: ExportState::Running,
            format: Some(req.format.clone()),
            path: Some(req.path.clone()),
            cancellable: detached || format.long_running,
            ..Default::default()
        };
        Ok((format, input))
    }

    /// Prépare l'export pour une autre instance du cœur (S14.22/REQ-11). L'hôte lui passe la
    /// tâche ([`Desktop::export_run_detached`]), rend ici sa progression
    /// ([`Desktop::export_report`]) et sa fin ([`Desktop::export_finish`]).
    pub fn export_detach(&mut self, req: &ExportRequest) -> Result<DetachedExport, UiError> {
        let doc = self.doc_or_err()?;
        let (format, input) = self.export_begin(req, true)?;
        let ws = self.ws();
        let (project, plan, tabs) = ws
            .doc(&doc)
            .and_then(|d| {
                let app = concat!("PlanCraft ", env!("CARGO_PKG_VERSION"));
                Ok((
                    write_archive(&d.project, &d.assets, &Default::default(), app, ws.now()),
                    plancraft_commands::view::view(&ws, &doc, PLAN_VIEW)?.clone(),
                    plancraft_commands::ui_views::tabs(&ws, &doc)?,
                ))
            })
            .map_err(|e| translated(&self.lang, &e))?;
        drop(ws);
        Ok(DetachedExport {
            command: format.command,
            input,
            plan,
            tabs,
            project,
        })
    }

    /// Exécute, dans l'instance de calcul, la tâche préparée par [`Desktop::export_detach`] sur
    /// la copie du projet rangée sous `project` ; rend la sortie de la commande.
    pub fn export_run_detached(
        &mut self,
        task: DetachedExport,
        project: &str,
        progress: Arc<dyn Progress>,
    ) -> Result<Value, UiError> {
        let opened = self.execute("project.open", json!({ "path": project }))?;
        let mut input = task.input;
        input["doc"] = opened["doc"].clone();
        if let Some(doc) = opened["doc"].as_str() {
            let mut ws = self.ws();
            if let Some(d) = ws.docs.get_mut(doc) {
                d.views.insert(PLAN_VIEW.into(), task.plan);
            }
            ws.ui_views.insert(doc.to_owned(), task.tabs);
        }
        self.ws().set_progress(Some(progress));
        let out = self.execute(&task.command, input);
        self.ws().set_progress(None);
        out
    }

    /// Progression reçue de l'instance de calcul ; `message` est déjà traduit.
    pub fn export_report(&self, percent: u8, message: &str) {
        let mut s = self.export.status();
        if s.state == ExportState::Running {
            s.percent = percent.min(100);
            s.message = message.to_owned();
        }
    }

    /// Fin de l'export confié à l'instance de calcul. Sans effet sur un export déjà annulé.
    pub fn export_finish(
        &mut self,
        req: &ExportRequest,
        result: Result<Value, UiError>,
    ) -> ExportStatus {
        if self.export.status().state != ExportState::Running {
            return self.export_status();
        }
        if result.is_ok() {
            if let Some(id) = self.project_id() {
                remember(self.env.as_ref(), &id, req);
            }
        }
        let mut s = self.export.status();
        s.cancellable = false;
        match result {
            Ok(out) => {
                s.state = ExportState::Done;
                s.percent = 100;
                s.output = out;
            }
            Err(e) => {
                s.state = ExportState::Failed;
                s.error = Some(e);
            }
        }
        s.clone()
    }

    /// Lance l'export (REQ-04, REQ-05) : une tâche longue tourne sur une copie de l'espace de
    /// travail, hors du fil de l'interface (REQ-06) ; dans le navigateur, sans fils, l'export
    /// se fait tout de suite. L'état se lit par [`Desktop::export_status`].
    pub fn export_start(&mut self, req: ExportRequest) -> Result<ExportStatus, UiError> {
        let (format, input) = self.export_begin(&req, false)?;
        self.note_written(&req.path);
        let job = self.export.clone();
        let mut ws = self.ws().clone();
        ws.set_progress(Some(job.clone() as Arc<dyn Progress>));
        let registry = self.registry.clone();
        let log = self.log.clone();
        let env = self.env.clone();
        let lang = self.lang.clone();
        let project_id = self.project_id();
        let existed = file_exists(&req.path);
        let command = format.command.clone();
        let run = move || {
            let result = registry
                .execute_from(&command, input, &mut ws, Origin::Ui)
                .map(|o| o.output);
            log.lock().unwrap_or_else(|e| e.into_inner()).push(
                &command,
                LogOrigin::Ui,
                result.as_ref().err().map(|e| e.code.clone()),
            );
            let mut s = job.status();
            s.cancellable = false;
            match result {
                Ok(out) => {
                    if let Some(id) = &project_id {
                        remember(env.as_ref(), id, &req);
                    }
                    s.state = ExportState::Done;
                    s.percent = 100;
                    s.output = out;
                }
                Err(e) => {
                    // REQ-07 : rien ne reste d'un export annulé (l'écriture est atomique ; un
                    // fichier écrit juste avant l'annulation est retiré).
                    if e.code == plancraft_commands::codes::CANCELLED && !existed {
                        remove_file(&req.path);
                    }
                    s.state = if e.code == plancraft_commands::codes::CANCELLED {
                        ExportState::Cancelled
                    } else {
                        ExportState::Failed
                    };
                    s.error = Some(translated(&lang, &e));
                }
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        if format.long_running {
            std::thread::spawn(run);
            return Ok(self.export_status());
        }
        run();
        Ok(self.export_status())
    }

    /// État de l'export en cours ou du dernier export.
    pub fn export_status(&self) -> ExportStatus {
        self.export.status().clone()
    }

    /// Demande l'arrêt de l'export en cours (REQ-07). Un export confié à une autre instance est
    /// annulé tout de suite : l'hôte arrête cette instance, qui n'a rien écrit ici.
    pub fn export_cancel(&self) {
        let mut s = self.export.status();
        if s.state != ExportState::Running {
            return;
        }
        self.export.cancel.store(true, Ordering::SeqCst);
        if self.export.detached.load(Ordering::SeqCst) {
            let e = CommandError::new(plancraft_commands::codes::CANCELLED);
            s.state = ExportState::Cancelled;
            s.cancellable = false;
            s.error = Some(translated(&self.lang, &e));
        }
    }

    /// Attend la fin de l'export en cours (essais, impression), au plus `timeout_ms`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn export_wait(&self, timeout_ms: u64) -> ExportStatus {
        let start = std::time::Instant::now();
        loop {
            let s = self.export_status();
            if s.state != ExportState::Running || start.elapsed().as_millis() as u64 >= timeout_ms {
                return s;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Pause après chaque étape publiée par un export (essais de l'annulation seulement).
    #[doc(hidden)]
    pub fn export_throttle(&self, ms: u64) {
        self.export.throttle_ms.store(ms, Ordering::SeqCst);
    }

    /// PDF des feuilles cochées pour l'impression (REQ-09, REQ-10) : toujours `export.pdf`,
    /// jamais un rendu d'écran, pour imprimer le document livré. Rend la sortie de la commande.
    pub fn print_pdf(
        &mut self,
        sheet_ids: Option<Vec<String>>,
        path: &str,
    ) -> Result<Value, UiError> {
        let doc = self.doc_or_err()?;
        let mut input = json!({ "doc": doc, "path": path });
        if let Some(ids) = sheet_ids {
            input[SHEETS] = json!(ids);
        }
        self.execute("export.pdf", input)
    }
}

/// Programme et arguments qui confient le PDF `path` à l'impression du système (REQ-09) :
/// Windows imprime par l'action « Imprimer » de l'application associée aux PDF ; macOS et Linux
/// ouvrent le PDF dans la visionneuse du système, dont la commande Imprimer garde la taille réelle
/// (REQ-12, rappelé par le dialogue). `os` : valeur de `std::env::consts::OS`.
pub fn print_command(os: &str, path: &str) -> (&'static str, Vec<String>) {
    match os {
        "windows" => (
            "powershell",
            vec![
                "-NoProfile".into(),
                "-Command".into(),
                format!(
                    "Start-Process -FilePath '{}' -Verb Print",
                    path.replace('\'', "''")
                ),
            ],
        ),
        "macos" => ("open", vec![path.to_owned()]),
        _ => ("xdg-open", vec![path.to_owned()]),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn file_exists(path: &str) -> bool {
    std::path::Path::new(path).exists()
}

#[cfg(target_arch = "wasm32")]
fn file_exists(_path: &str) -> bool {
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn remove_file(path: &str) {
    let _ = std::fs::remove_file(path);
}

#[cfg(target_arch = "wasm32")]
fn remove_file(_path: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cle_d_une_commande() {
        assert_eq!(key_part("view.export"), "view-export");
        assert_eq!(key_part("image_dpi"), "image-dpi");
    }
}
