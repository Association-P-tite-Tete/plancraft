//! Application navigateur de PlanCraft (S14.2).
//!
//! Le cœur de l'application de bureau ([`plancraft_desktop::Desktop`]) compilé en WebAssembly :
//! même registre de commandes (REQ-02), mêmes outils, inspecteur, journal et bibliothèque. Les
//! panneaux de l'interface sont ceux du bureau ; ils parlent à [`App::call`] avec les mêmes
//! noms d'appels (`ui_state`, `ui_set_tool`…) que la coquille du bureau. La vue plan se dessine
//! dans un canevas, par WebGPU ou WebGL2 (REQ-05). Les fichiers passent par [`env::WebEnv`] :
//! rien n'est envoyé à un serveur (REQ-04).

pub mod env;

use std::sync::Arc;

use base64::Engine;
use plancraft_commands::{i18n, Progress};
use plancraft_desktop::export::{DetachedExport, ExportRequest};
use plancraft_desktop::task::DetachedTask;
use plancraft_desktop::{Desktop, Pointer, UiError};
use serde_json::{json, Value};

use crate::env::WebEnv;

/// Facteur d'un cran de zoom (boutons et menu).
pub const ZOOM_STEP: f64 = 1.25;

/// Erreur rendue à la page : code et message traduit.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct WebError {
    pub code: String,
    pub message: String,
}

impl From<UiError> for WebError {
    fn from(e: UiError) -> Self {
        Self {
            code: e.code,
            message: e.message,
        }
    }
}

/// `invalid_input` au message traduit : `key` du domaine `web`, paramètre `name`.
fn invalid(key: &str, name: &str) -> WebError {
    let mut params = serde_json::Map::new();
    params.insert("name".into(), name.into());
    WebError {
        code: "invalid_input".into(),
        message: i18n::translate(&lang(), key, &params),
    }
}

thread_local! {
    /// Langue des messages d'erreur du pont (celle de l'application).
    static LANG: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn lang() -> String {
    LANG.with(|l| l.borrow().clone())
}

/// L'application dans la page.
pub struct App {
    desktop: Desktop,
    env: Arc<WebEnv>,
}

/// Entrées du stockage de l'application que la page garde d'une visite à l'autre : projets
/// récents, onglets de vues et filtres du plan de chaque projet, disposition des panneaux et coin
/// de l'éventail (S14.15).
const KEPT_DATA: [&str; 3] = ["preferences/recent", "ui/tabs/", "ui/layout"];
const BAD_ARGUMENT: &str = "web-error-argument";

fn arg<'a>(args: &'a Value, name: &str) -> Result<&'a Value, WebError> {
    args.get(name).ok_or_else(|| invalid(BAD_ARGUMENT, name))
}

/// Note le projet affiché comme modifié : son contenu n'est plus enregistré nulle part.
fn touch(d: &Desktop) {
    if let Some(doc) = d.doc() {
        let ws = d.shared_workspace();
        ws.lock().unwrap_or_else(|e| e.into_inner()).touch(doc);
    }
}

fn text<'a>(args: &'a Value, name: &str) -> Result<&'a str, WebError> {
    arg(args, name)?
        .as_str()
        .ok_or_else(|| invalid(BAD_ARGUMENT, name))
}

fn number(args: &Value, name: &str) -> Result<f64, WebError> {
    arg(args, name)?
        .as_f64()
        .ok_or_else(|| invalid(BAD_ARGUMENT, name))
}

/// Copie du projet lue par le worker d'un export (S14.22/REQ-11) ou d'une tâche (S24.15).
const EXPORT_PROJECT: &str = "/worker/projet.plancraft";

fn export_request(args: &Value) -> Result<ExportRequest, WebError> {
    serde_json::from_value(arg(args, "request")?.clone())
        .map_err(|_| invalid(BAD_ARGUMENT, "request"))
}

fn bad_task(e: serde_json::Error) -> UiError {
    UiError {
        code: "invalid_input".into(),
        message: e.to_string(),
        path: None,
    }
}

/// Erreur rendue par un worker : celle de la commande, sinon l'arrêt du worker lui-même (mémoire
/// épuisée, chargement refusé), dit par le texte `key`.
fn worker_error(lang: &str, key: &str, e: &Value) -> UiError {
    serde_json::from_value(e.clone()).unwrap_or_else(|_| {
        let mut params = serde_json::Map::new();
        params.insert("detail".into(), json!(e.as_str().unwrap_or_default()));
        UiError {
            code: "io_error".into(),
            message: i18n::translate(lang, key, &params),
            path: None,
        }
    })
}

fn opt_text<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

impl App {
    /// Application neuve, interface dans la langue `lang` (repli sur le français).
    pub fn new(lang: &str) -> Self {
        let env = Arc::new(WebEnv::default());
        // Langue gardée par l'utilisateur, sinon celle du navigateur négociée (S22.2/REQ-01).
        let desktop = Desktop::new(env.clone(), lang);
        LANG.with(|l| *l.borrow_mut() = desktop.lang().to_owned());
        Self { desktop, env }
    }

    pub fn desktop(&mut self) -> &mut Desktop {
        &mut self.desktop
    }

    /// Dépose un fichier choisi par l'utilisateur (ouvrir, importer).
    pub fn put_file(&self, path: &str, bytes: Vec<u8>) {
        self.env.put(path, bytes);
    }

    /// Fichier écrit par une commande (enregistrer, exporter).
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.env.get(path)
    }

    /// Comme [`App::file`], en retirant le fichier de la mémoire du cœur.
    pub fn take_file(&self, path: &str) -> Option<Vec<u8>> {
        self.env.take(path)
    }

    /// Dans le worker (S14.22/REQ-11) : exécute la tâche rendue par `web_export_detach` ;
    /// `report` reçoit la progression et l'étape traduite. L'annulation arrête le worker entier.
    pub fn export_run(&mut self, task: &Value, report: fn(u8, &str)) -> Result<Value, UiError> {
        let task = serde_json::from_value::<DetachedExport>(task.clone()).map_err(bad_task)?;
        let progress = self.reporter(report);
        self.desktop
            .export_run_detached(task, EXPORT_PROJECT, progress)
    }

    /// Dans le worker (S24.15) : exécute la tâche rendue par `web_task_detach`.
    pub fn task_run(&mut self, task: &Value, report: fn(u8, &str)) -> Result<Value, UiError> {
        let task = serde_json::from_value::<DetachedTask>(task.clone()).map_err(bad_task)?;
        let progress = self.reporter(report);
        let out = self
            .desktop
            .task_run_detached(task, EXPORT_PROJECT, progress)?;
        serde_json::to_value(out).map_err(bad_task)
    }

    /// Progression d'un worker, étape traduite.
    fn reporter(&self, report: fn(u8, &str)) -> Arc<dyn Progress> {
        struct Report(String, fn(u8, &str));
        impl Progress for Report {
            fn report(&self, percent: u8, message_key: &str) {
                let message = i18n::translate(&self.0, message_key, &serde_json::Map::new());
                self.1(percent, &message);
            }
        }
        Arc::new(Report(self.desktop.lang().to_owned(), report))
    }

    /// Appel d'un panneau ou de la page. Noms `ui_*` : ceux de la coquille du bureau ;
    /// `web_*` : actions propres à la page (fichiers, souris, clavier, taille de la vue).
    pub fn call(&mut self, name: &str, args: &Value) -> Result<Value, WebError> {
        let d = &mut self.desktop;
        Ok(match name {
            "ui_state" => {
                // Langue changée par `app.language.set` : messages du pont dans la nouvelle.
                d.sync_language();
                // Outil choisi par `tool.set` : la barre de commande le suit (S14.10).
                d.sync_tool();
                LANG.with(|l| *l.borrow_mut() = d.lang().to_owned());
                let open = d.doc().is_some();
                let (selection_count, selection_key) = d.selection_state();
                json!({
                    "lang": d.lang(),
                    "strings": d.strings(),
                    "status": d.status(),
                    "levels": if open { d.levels().ok() } else { None },
                    "inspector": if open { d.inspector().ok().flatten() } else { None },
                    "selection_count": selection_count,
                    "selection_key": selection_key,
                    "panels": d.panels().unwrap_or_default(),
                    "layout": d.layout().unwrap_or_default(),
                    "views": d.views_state(),
                    "sheet_edit": d.sheet_state(),
                    "help": d.help_state(),
                    "proposal": d.proposal_state(),
                })
            }
            // Appel générique d'un panneau (S24.2/REQ-04, REQ-05) : même entrée, même sortie et
            // mêmes erreurs que la coquille du bureau.
            "ui_call" => {
                // Seuls les fichiers de cet appel sont rendus par `web_written`.
                self.env.take_written();
                d.ui_call(
                    text(args, "command")?,
                    args.get("args").cloned().unwrap_or(Value::Null),
                )?
            }
            // Fichiers écrits par le dernier `ui_call` (tableau, dossier…) : la page les télécharge.
            "web_written" => json!(self.env.take_written()),
            "ui_sheet_place" => {
                d.sheet_place_ui(
                    args.get("kind").and_then(Value::as_str),
                    args.get("id").and_then(Value::as_str),
                )?;
                Value::Null
            }
            "ui_set_tool" => {
                d.set_tool(text(args, "name")?)?;
                Value::Null
            }
            // Barre de commande (S14.10) : réglage, longueur tapée, outil qui agit sur la sélection.
            "ui_set_tool_param" => {
                d.set_tool_param(text(args, "name")?, arg(args, "value")?.clone())?;
                Value::Null
            }
            "ui_type_length" => {
                d.type_length(text(args, "text")?)?;
                Value::Null
            }
            "ui_apply_tool" => {
                d.apply_tool()?;
                Value::Null
            }
            // Proposition en attente et demande à l'assistant (S14.13).
            "ui_open_ask" => {
                d.open_ask(arg(args, "open")?.as_bool().unwrap_or(false));
                Value::Null
            }
            "ui_ask" => {
                d.ask(text(args, "text")?)?;
                Value::Null
            }
            "ui_apply_proposal" => d.apply_proposal(text(args, "id")?)?,
            "ui_discard_proposal" => d.discard_proposal(text(args, "id")?)?,
            "ui_import_model" => d.import_model(arg(args, "answers")?.clone())?,
            "ui_revise_proposal" => {
                d.revise_proposal(
                    text(args, "id")?,
                    number(args, "step")? as usize,
                    text(args, "name")?,
                    arg(args, "value")?.clone(),
                )?;
                Value::Null
            }
            "ui_set_mode" => {
                d.set_mode(text(args, "mode")?)?;
                Value::Null
            }
            "ui_set_level" => {
                d.choose_level(text(args, "levelId")?)?;
                Value::Null
            }
            "ui_set_property" => {
                d.set_property(text(args, "field")?, arg(args, "value")?.clone())?;
                Value::Null
            }
            "ui_log_rows" => {
                let from = number(args, "from")? as usize;
                let to = number(args, "to")? as usize;
                serde_json::to_value(d.log_rows(from, to)).unwrap_or_default()
            }
            "ui_journal_rows" => {
                let from = number(args, "from")? as usize;
                let to = number(args, "to")? as usize;
                serde_json::to_value(d.journal_rows(from, to)).unwrap_or_default()
            }
            "ui_undo_to" => {
                d.undo_to(text(args, "opId")?)?;
                Value::Null
            }
            "ui_hover_op" => {
                d.hover_op(opt_text(args, "opId"));
                Value::Null
            }
            "ui_hover_ids" => {
                let ids = args
                    .get("ids")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(|_| invalid(BAD_ARGUMENT, "ids"))?
                    .unwrap_or_default();
                d.hover_ids(ids);
                Value::Null
            }
            "ui_library" => d.library(opt_text(args, "query"), opt_text(args, "category"))?,
            "ui_blocks" => d.blocks()?,
            "ui_save_block" => d.save_block(text(args, "name")?)?,
            // Écran d'accueil et assistant (S25.1) : mêmes appels que le bureau.
            "ui_home" => d.home()?,
            "ui_create_project" => {
                json!({ "doc": d.create_project(arg(args, "answers")?.clone())? })
            }
            "ui_forget_recent" => d.forget_recent(text(args, "path")?)?,
            // Récents du navigateur (REQ-13) : projets gardés par la page, liste et vignettes
            // rendues au lancement suivant (base64 par clé).
            "web_stored" => {
                let names = arg(args, "names")?
                    .as_array()
                    .ok_or_else(|| invalid(BAD_ARGUMENT, "names"))?
                    .iter()
                    .filter_map(|n| n.as_str().map(str::to_owned))
                    .collect();
                self.env.set_stored(names);
                Value::Null
            }
            "web_recent" => {
                let b64 = base64::engine::general_purpose::STANDARD;
                // Récents, et onglets avec les filtres du plan de chaque projet (S24.21/REQ-09).
                let entries = KEPT_DATA.iter().flat_map(|p| self.env.data_entries(p));
                Value::Object(
                    entries
                        .map(|(k, v)| (k, Value::String(b64.encode(v))))
                        .collect(),
                )
            }
            "web_load_recent" => {
                let b64 = base64::engine::general_purpose::STANDARD;
                if let Some(map) = arg(args, "entries")?.as_object() {
                    for (k, v) in map {
                        let ok = KEPT_DATA.iter().any(|p| k.starts_with(p))
                            && plancraft_commands::project::is_valid_data_key(k);
                        if let (true, Some(bytes)) =
                            (ok, v.as_str().and_then(|s| b64.decode(s).ok()))
                        {
                            self.env.put(&format!("data:{k}"), bytes);
                        }
                    }
                }
                Value::Null
            }
            // Préférences (S25.2) : mêmes appels que la fenêtre du bureau.
            "ui_prefs" => d.prefs()?,
            "ui_set_pref" => {
                d.set_pref(text(args, "key")?, arg(args, "value")?.clone())?;
                d.sync_language();
                Value::Null
            }
            "ui_reset_prefs" => {
                let keys: Vec<String> = arg(args, "keys")?
                    .as_array()
                    .ok_or_else(|| invalid(BAD_ARGUMENT, "keys"))?
                    .iter()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect();
                d.reset_prefs(&keys)?;
                d.sync_language();
                Value::Null
            }
            // Stockage local du navigateur (REQ-12) : la page garde ce texte et le rend au
            // lancement suivant.
            "web_preferences" => self
                .env
                .get(&format!(
                    "data:{}",
                    plancraft_commands::prefs::PREFERENCE_KEY
                ))
                .and_then(|b| String::from_utf8(b).ok())
                .map_or(Value::Null, Value::String),
            "web_load_preferences" => {
                self.env.put(
                    &format!("data:{}", plancraft_commands::prefs::PREFERENCE_KEY),
                    text(args, "json")?.as_bytes().to_vec(),
                );
                d.apply_preferences();
                LANG.with(|l| *l.borrow_mut() = d.lang().to_owned());
                Value::Null
            }
            "ui_action" => self.action(text(args, "name")?)?,
            "ui_help" => serde_json::to_value(d.help(opt_text(args, "panel"))?).unwrap_or_default(),
            // Fenêtres Imprimer et Exporter (S24.16) : mêmes appels que la coquille du bureau ;
            // le chemin est un fichier du cœur que la page télécharge (REQ-05) ou imprime
            // (REQ-10).
            "ui_export_dialog" => serde_json::to_value(d.export_dialog()?).unwrap_or_default(),
            "ui_export_start" => {
                let req = export_request(args)?;
                serde_json::to_value(d.export_start(req)?).unwrap_or_default()
            }
            // Export calculé dans un worker (S14.22/REQ-11) : la page y passe la tâche et les
            // fichiers `project` et `data`, puis rend ici la progression et la fin.
            "web_export_detach" => {
                let req = export_request(args)?;
                let task = d.export_detach(&req)?;
                self.env.put(EXPORT_PROJECT, task.project.clone());
                json!({
                    "task": task,
                    "project": EXPORT_PROJECT,
                    "data": self.env.shared_data(),
                    "status": d.export_status(),
                })
            }
            "web_export_progress" => {
                d.export_report(number(args, "percent")? as u8, text(args, "message")?);
                Value::Null
            }
            "web_export_finish" => {
                let req = export_request(args)?;
                let result = match args.get("error").filter(|e| !e.is_null()) {
                    Some(e) => Err(worker_error(d.lang(), "web-error-export", e)),
                    None => Ok(args.get("output").cloned().unwrap_or_default()),
                };
                serde_json::to_value(d.export_finish(&req, result)).unwrap_or_default()
            }
            "ui_export_status" => serde_json::to_value(d.export_status()).unwrap_or_default(),
            "ui_export_cancel" => {
                d.export_cancel();
                Value::Null
            }
            // Tâche longue d'un panneau (S24.15) : calculée dans un worker, comme un export ; sans
            // worker, tout de suite dans la page.
            "web_task_detach" => {
                let task = d.task_detach(
                    text(args, "command")?,
                    args.get("args").cloned().unwrap_or(Value::Null),
                )?;
                let project = task.project.clone().map(|bytes| {
                    self.env.put(EXPORT_PROJECT, bytes);
                    EXPORT_PROJECT
                });
                json!({
                    "task": task,
                    "project": project,
                    "data": self.env.shared_data(),
                    "status": d.task_status(),
                })
            }
            "web_task_progress" => {
                d.task_report(number(args, "percent")? as u8, text(args, "message")?);
                Value::Null
            }
            "web_task_finish" => {
                let result = match args.get("error").filter(|e| !e.is_null()) {
                    Some(e) => Err(worker_error(d.lang(), "web-error-task", e)),
                    None => serde_json::from_value(arg(args, "output")?.clone()).map_err(bad_task),
                };
                serde_json::to_value(d.task_finish(result)).unwrap_or_default()
            }
            "ui_task_start" => serde_json::to_value(d.task_start(
                text(args, "command")?,
                args.get("args").cloned().unwrap_or(Value::Null),
            )?)
            .unwrap_or_default(),
            "ui_task_status" => serde_json::to_value(d.task_status()).unwrap_or_default(),
            "ui_task_cancel" => {
                d.task_cancel();
                Value::Null
            }
            "web_print" => {
                let ids = args
                    .get("sheetIds")
                    .filter(|v| !v.is_null())
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()
                    .map_err(|_| invalid(BAD_ARGUMENT, "sheetIds"))?;
                d.print_pdf(ids, text(args, "path")?)?
            }
            "web_document" => json!(d.doc()),
            "web_writes" => json!(d.writes(text(args, "command")?)),
            "web_execute" => d.execute(text(args, "name")?, arg(args, "input")?.clone())?,
            "web_open" => json!({ "doc": d.open(text(args, "path")?)? }),
            "web_project_id" => json!(d.project_id()),
            "web_probe" => d.probe(text(args, "path")?)?,
            "web_open_any" => d.open_any(text(args, "path")?)?,
            "web_save" => d.save(opt_text(args, "path"))?,
            // Copie de secours : le projet n'est pas compté comme enregistré (S14.19).
            "web_copy" => {
                let bytes = d.backup_copy()?;
                self.put_file(text(args, "path")?, bytes);
                Value::Null
            }
            // Reprise d'une copie de secours : son contenu reste à enregistrer.
            "web_resume" => {
                let out = d.open_any(text(args, "path")?)?;
                touch(d);
                out
            }
            // Copie du navigateur supprimée : le projet affiché redevient à enregistrer.
            "web_touch" => {
                touch(d);
                Value::Null
            }
            "web_save_copy" => self.save_copy(text(args, "path")?)?,
            "web_saved" => {
                let revision = arg(args, "revision")?
                    .as_u64()
                    .ok_or_else(|| invalid(BAD_ARGUMENT, "revision"))?;
                self.saved(text(args, "doc")?, text(args, "path")?, revision);
                Value::Null
            }
            "web_close" => {
                d.close()?;
                Value::Null
            }
            "web_resize" => {
                d.resize(
                    number(args, "width")? as u32,
                    number(args, "height")? as u32,
                );
                Value::Null
            }
            // Stylet et doigts (S14.15), arbitrés par le cœur.
            "web_contact" => {
                let c = serde_json::from_value(args.clone())
                    .map_err(|_| invalid("web-error-argument", "contact"))?;
                d.contact(c)?;
                Value::Null
            }
            "web_hold" => {
                let id = args.get("id").and_then(Value::as_u64);
                let id = id.ok_or_else(|| invalid("web-error-argument", "id"))?;
                json!(d.hold(id, [number(args, "x")?, number(args, "y")?])?)
            }
            "web_screen" => {
                let coarse = args.get("coarse").and_then(Value::as_bool) == Some(true);
                let form = plancraft_commands::ui_layout::Form::of(
                    number(args, "width")?,
                    number(args, "height")?,
                    coarse,
                );
                d.set_screen(form, number(args, "scale")?);
                json!(form)
            }
            "web_fan" => json!(d.fan()),
            "web_pointer" => {
                let p = [number(args, "x")?, number(args, "y")?];
                let shift = args.get("shift").and_then(Value::as_bool).unwrap_or(false);
                // S24.5 : Maj+clic reprend le contour d'une pièce.
                d.set_shift(shift);
                let ev = match text(args, "kind")? {
                    "move" => Pointer::Move(p),
                    "click" => Pointer::Click(p),
                    // Bouton gauche (S24.17) : rectangle de sélection, poignées, Maj+clic.
                    "down" => {
                        d.press(p)?;
                        return Ok(Value::Null);
                    }
                    "up" => {
                        d.release(p, shift)?;
                        return Ok(Value::Null);
                    }
                    "cancel" => {
                        d.cancel_press();
                        return Ok(Value::Null);
                    }
                    _ => return Err(invalid(BAD_ARGUMENT, "kind")),
                };
                d.pointer(ev)?;
                Value::Null
            }
            // Double-clic et champ de texte en place (S24.10/REQ-09, REQ-12).
            "web_double_click" => {
                let p = [number(args, "x")?, number(args, "y")?];
                // Deux touchers de suite sur l'éventail (S14.15) ne visent pas le plan dessous.
                if d.fan_target(p).is_some() {
                    return Ok(json!(false));
                }
                json!(d.double_click(p)?)
            }
            "ui_annotation_text" => {
                d.annotation_text(text(args, "text")?)?;
                Value::Null
            }
            "ui_cancel_text" => {
                d.cancel_text()?;
                Value::Null
            }
            "web_zoom" => {
                d.zoom_at(
                    number(args, "factor")?,
                    [number(args, "x")?, number(args, "y")?],
                )?;
                Value::Null
            }
            "web_pan" => {
                d.pan_px(number(args, "dx")?, number(args, "dy")?)?;
                Value::Null
            }
            "web_context_menu" => {
                json!(d.context_menu([number(args, "x")?, number(args, "y")?])?)
            }
            "web_snap_suspend" => {
                d.set_snap_suspended(args.get("on").and_then(Value::as_bool).unwrap_or(false));
                Value::Null
            }
            // `ui_key` : boutons Refaire et Aimant de la barre de commande (S14.16).
            "web_key" | "ui_key" => {
                d.key(text(args, "key")?)?;
                Value::Null
            }
            other => return Err(invalid("web-error-call", other)),
        })
    }

    /// Écrit le projet affiché dans la mémoire du cœur sans le dire enregistré : la page l'écrit
    /// ensuite dans un vrai fichier, puis le dit par `web_saved`. Rend la révision écrite.
    fn save_copy(&mut self, path: &str) -> Result<Value, WebError> {
        let doc = self.desktop.doc().map(str::to_owned);
        let ws = self.desktop.shared_workspace();
        let state = |doc: &str| {
            let ws = ws.lock().unwrap_or_else(|e| e.into_inner());
            ws.doc(doc)
                .ok()
                .map(|d| (d.path.clone(), d.save_state.saved_revision))
        };
        let before = doc.as_deref().and_then(state);
        self.desktop.save(Some(path))?;
        let mut ws = ws.lock().unwrap_or_else(|e| e.into_inner());
        let mut revision = 0;
        if let (Some(doc), Some((path, saved))) = (doc, before) {
            if let Ok(d) = ws.doc_mut(&doc) {
                revision = d.save_state.revision;
                d.path = path;
                d.save_state.saved_revision = saved;
            }
        }
        Ok(json!({ "revision": revision }))
    }

    /// Le document `doc` est écrit dans le fichier `path`, tel qu'il était à `revision` : une
    /// modification faite depuis reste à enregistrer.
    fn saved(&mut self, doc: &str, path: &str, revision: u64) {
        let ws = self.desktop.shared_workspace();
        let mut ws = ws.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(d) = ws.doc_mut(doc) {
            d.path = Some(path.to_owned());
            d.save_state.saved_revision = revision;
        }
    }

    /// Actions des boutons et menus qui ne demandent pas de fichier (ouvrir et enregistrer
    /// passent par la page : `web_open`, `web_save`).
    fn action(&mut self, name: &str) -> Result<Value, WebError> {
        let d = &mut self.desktop;
        match name {
            n if n.starts_with("language:") => {
                d.set_language(&n["language:".len()..])?;
                LANG.with(|l| *l.borrow_mut() = d.lang().to_owned());
            }
            "new" => {
                let title = d
                    .strings()
                    .get("app-new-project-name")
                    .cloned()
                    .unwrap_or_else(|| "PlanCraft".into());
                d.new_project(&title)?;
            }
            "undo" => {
                d.undo()?;
            }
            "redo" => {
                d.redo()?;
            }
            "fit" => d.fit()?,
            "zoom_in" => d.zoom_center(ZOOM_STEP)?,
            "zoom_out" => d.zoom_center(1.0 / ZOOM_STEP)?,
            // Copier, coller, dupliquer, menu contextuel (S24.17).
            n if n.starts_with("edit:") => d.edit_action(&n["edit:".len()..])?,
            n if n.starts_with("theme:") => d.set_theme(&n["theme:".len()..])?,
            other => return Err(invalid("web-error-call", other)),
        }
        Ok(Value::Null)
    }
}

#[cfg(target_arch = "wasm32")]
mod bindings;
