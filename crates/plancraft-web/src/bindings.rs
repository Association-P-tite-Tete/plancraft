//! Interface JavaScript (wasm-bindgen) de l'application navigateur.

use plancraft_render::PlanRenderer;
use wasm_bindgen::prelude::*;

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
}
