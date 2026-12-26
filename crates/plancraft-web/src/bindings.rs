//! Interface JavaScript (wasm-bindgen) de l'application navigateur.

use plancraft_render::PlanRenderer;
use wasm_bindgen::prelude::*;

use plancraft_desktop::UiError;

use crate::{App, WebError};

fn js_error(e: WebError) -> JsValue {
    let o = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&o, &"code".into(), &e.code.into());
    let _ = js_sys::Reflect::set(&o, &"message".into(), &e.message.into());
    o.into()
}

/// Rendu ouvert pour un canevas : WebGPU, ou WebGL2 en repli (REQ-05).
#[wasm_bindgen]
pub struct Renderer {
    inner: Option<(PlanRenderer, plancraft_render::gpu::Canvas)>,
    backend: &'static str,
}

#[wasm_bindgen]
impl Renderer {
    /// `webgpu` ou `webgl2`.
    #[wasm_bindgen(getter)]
    pub fn backend(&self) -> String {
        self.backend.to_owned()
    }
}

/// Ouvre le rendu du canevas. Échoue sans WebGPU ni WebGL2 (REQ-09).
#[wasm_bindgen(js_name = openRenderer)]
pub async fn open_renderer(canvas: web_sys::HtmlCanvasElement) -> Result<Renderer, JsValue> {
    let (r, c) = PlanRenderer::for_canvas(canvas)
        .await
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let backend = r.gpu().backend();
    Ok(Renderer {
        inner: Some((r, c)),
        backend,
    })
}

thread_local! {
    /// Récepteur de la progression du calcul en cours dans ce worker.
    static ON_PROGRESS: std::cell::RefCell<Option<js_sys::Function>> =
        const { std::cell::RefCell::new(None) };
}

/// L'application, côté page.
#[wasm_bindgen(js_name = PlanCraft)]
pub struct WebApp {
    app: App,
}

#[wasm_bindgen(js_class = PlanCraft)]
impl WebApp {
    /// Application neuve, interface dans la langue `lang` (`navigator.language`).
    #[wasm_bindgen(constructor)]
    pub fn new(lang: &str) -> WebApp {
        WebApp {
            app: App::new(lang),
        }
    }

    /// Branche le rendu du canevas.
    pub fn attach(&mut self, renderer: &mut Renderer) {
        if let Some((r, c)) = renderer.inner.take() {
            self.app.desktop().attach_canvas(r, c);
        }
    }

    /// Appel d'un panneau ou de la page : arguments et résultat en JSON.
    pub fn call(&mut self, name: &str, args: &str) -> Result<String, JsValue> {
        let args: serde_json::Value = if args.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_str(args).map_err(|e| JsValue::from_str(&e.to_string()))?
        };
        let out = self.app.call(name, &args).map_err(js_error)?;
        Ok(out.to_string())
    }

    /// Dessine la vue ; rend en JSON les tracés à poser par-dessus (sélection, aperçu), ou
    /// `null` sans projet.
    pub fn present(&mut self) -> Result<String, JsValue> {
        let o = self
            .app
            .desktop()
            .present()
            .map_err(|e| js_error(e.into()))?;
        Ok(serde_json::to_string(&o).unwrap_or_default())
    }

    /// Dépose un fichier choisi par l'utilisateur.
    #[wasm_bindgen(js_name = putFile)]
    pub fn put_file(&self, path: &str, bytes: Vec<u8>) {
        self.app.put_file(path, bytes);
    }

    /// Contenu d'un fichier écrit par une commande, ou `undefined`.
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        self.app.file(path)
    }

    /// Comme `file`, en retirant le fichier de la mémoire du cœur.
    #[wasm_bindgen(js_name = takeFile)]
    pub fn take_file(&self, path: &str) -> Option<Vec<u8>> {
        self.app.take_file(path)
    }

    /// Exécute la tâche d'export `task` (JSON de `web_export_detach`) ; `onprogress(pourcent,
    /// étape)` est appelé pendant le calcul (S14.22/REQ-11).
    #[wasm_bindgen(js_name = exportRun)]
    pub fn export_run(
        &mut self,
        task: &str,
        onprogress: js_sys::Function,
    ) -> Result<String, JsValue> {
        self.in_worker(task, onprogress, App::export_run)
    }

    /// Exécute la tâche `task` (JSON de `web_task_detach`, S24.15), comme `exportRun`.
    #[wasm_bindgen(js_name = taskRun)]
    pub fn task_run(
        &mut self,
        task: &str,
        onprogress: js_sys::Function,
    ) -> Result<String, JsValue> {
        self.in_worker(task, onprogress, App::task_run)
    }
}

/// Calcul d'un worker : tâche en JSON et récepteur de la progression.
type Run = fn(&mut App, &serde_json::Value, fn(u8, &str)) -> Result<serde_json::Value, UiError>;

impl WebApp {
    fn in_worker(
        &mut self,
        task: &str,
        onprogress: js_sys::Function,
        run: Run,
    ) -> Result<String, JsValue> {
        let task: serde_json::Value =
            serde_json::from_str(task).map_err(|e| JsValue::from_str(&e.to_string()))?;
        ON_PROGRESS.with(|f| *f.borrow_mut() = Some(onprogress));
        let out = run(&mut self.app, &task, |percent, message| {
            ON_PROGRESS.with(|f| {
                if let Some(f) = f.borrow().as_ref() {
                    let _ = f.call2(&JsValue::NULL, &percent.into(), &message.into());
                }
            });
        });
        ON_PROGRESS.with(|f| *f.borrow_mut() = None);
        out.map(|v| v.to_string()).map_err(|e| {
            let o: JsValue = js_error(e.clone().into());
            let path = e.path.map_or(JsValue::NULL, JsValue::from);
            let _ = js_sys::Reflect::set(&o, &"path".into(), &path);
            o
        })
    }
}
