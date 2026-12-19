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

use plancraft_commands::i18n;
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

const BAD_ARGUMENT: &str = "web-error-argument";

fn arg<'a>(args: &'a Value, name: &str) -> Result<&'a Value, WebError> {
    args.get(name).ok_or_else(|| invalid(BAD_ARGUMENT, name))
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

fn opt_text<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

impl App {
    /// Application neuve, interface dans la langue `lang` (repli sur le français).
    pub fn new(lang: &str) -> Self {
        let env = Arc::new(WebEnv::default());
        let lang = plancraft_desktop::lang::ui_language(Some(lang));
        LANG.with(|l| *l.borrow_mut() = lang.clone());
        Self {
            desktop: Desktop::new(env.clone(), &lang),
            env,
        }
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

    /// Appel d'un panneau ou de la page. Noms `ui_*` : ceux de la coquille du bureau ;
    /// `web_*` : actions propres à la page (fichiers, souris, clavier, taille de la vue).
    pub fn call(&mut self, name: &str, args: &Value) -> Result<Value, WebError> {
        let d = &mut self.desktop;
        Ok(match name {
            "ui_state" => {
                let open = d.doc().is_some();
                let selection_count = if open {
                    d.selection().map(|s| s.object_ids.len()).unwrap_or(0)
                } else {
                    0
                };
                json!({
                    "lang": d.lang(),
                    "strings": d.strings(),
                    "status": d.status(),
                    "levels": if open { d.levels().ok() } else { None },
                    "inspector": if open { d.inspector().ok().flatten() } else { None },
                    "selection_count": selection_count,
                    "panels": d.panels().unwrap_or_default(),
                    "layout": d.layout().unwrap_or_default(),
                })
            }
            // Appel générique d'un panneau (S24.2/REQ-04, REQ-05) : même entrée, même sortie et
            // mêmes erreurs que la coquille du bureau.
            "ui_call" => d.ui_call(
                text(args, "command")?,
                args.get("args").cloned().unwrap_or(Value::Null),
            )?,
            "ui_set_tool" => {
                d.set_tool(text(args, "name")?)?;
                Value::Null
            }
            "ui_set_mode" => {
                d.set_mode(text(args, "mode")?)?;
                Value::Null
            }
            "ui_set_level" => {
                let id = text(args, "levelId")?
                    .parse()
                    .map_err(|_| invalid(BAD_ARGUMENT, "levelId"))?;
                d.set_level(id)?;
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
            "ui_library" => d.library(opt_text(args, "query"), opt_text(args, "category"))?,
            "ui_blocks" => d.blocks()?,
            "ui_save_block" => d.save_block(text(args, "name")?)?,
            "ui_action" => self.action(text(args, "name")?)?,
            // Dialogue Exporter et imprimer (S24.16) : mêmes appels que la coquille du bureau ;
            // le chemin est un fichier du cœur que la page télécharge (REQ-05) ou imprime
            // (REQ-10).
            "ui_export_dialog" => serde_json::to_value(d.export_dialog()?).unwrap_or_default(),
            "ui_export_start" => {
                let req = serde_json::from_value(arg(args, "request")?.clone())
                    .map_err(|_| invalid(BAD_ARGUMENT, "request"))?;
                serde_json::to_value(d.export_start(req)?).unwrap_or_default()
            }
            "ui_export_status" => serde_json::to_value(d.export_status()).unwrap_or_default(),
            "ui_export_cancel" => {
                d.export_cancel();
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
            "web_save" => d.save(opt_text(args, "path"))?,
            "web_export" => self.export(text(args, "format")?)?,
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
            "web_pointer" => {
                let p = [number(args, "x")?, number(args, "y")?];
                let ev = match text(args, "kind")? {
                    "move" => Pointer::Move(p),
                    "click" => Pointer::Click(p),
                    _ => return Err(invalid(BAD_ARGUMENT, "kind")),
                };
                d.pointer(ev)?;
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
            "web_key" => {
                d.key(text(args, "key")?)?;
                Value::Null
            }
            other => return Err(invalid("web-error-call", other)),
        })
    }

    /// Exporte le document affiché (S14.22/REQ-09) : la commande du bureau écrit le fichier dans
    /// la mémoire du cœur ; la page le lit (`file`) et le propose au téléchargement.
    fn export(&mut self, format: &str) -> Result<Value, WebError> {
        let d = &mut self.desktop;
        let doc = d
            .doc()
            .map(str::to_owned)
            .ok_or_else(|| invalid(BAD_ARGUMENT, "doc"))?;
        let base: String = d
            .status()
            .project
            .unwrap_or_else(|| "plancraft".into())
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let name = format!("{base}.{format}");
        let path = format!("/export/{name}");
        let (command, input) = match format {
            "pdf" => ("export.pdf", json!({ "doc": doc, "path": path })),
            "dxf" => ("export.dxf", json!({ "doc": doc, "path": path })),
            "svg" | "png" => (
                "view.export",
                json!({ "doc": doc, "view": "plan", "format": format, "path": path }),
            ),
            _ => return Err(invalid(BAD_ARGUMENT, "format")),
        };
        d.execute(command, input)?;
        Ok(json!({ "path": path, "name": name }))
    }

    /// Actions des boutons et menus qui ne demandent pas de fichier (ouvrir et enregistrer
    /// passent par la page : `web_open`, `web_save`).
    fn action(&mut self, name: &str) -> Result<Value, WebError> {
        let d = &mut self.desktop;
        match name {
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
            n if n.starts_with("theme:") => d.set_theme(&n["theme:".len()..])?,
            other => return Err(invalid("web-error-call", other)),
        }
        Ok(Value::Null)
    }
}

#[cfg(target_arch = "wasm32")]
mod bindings;
