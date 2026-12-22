//! Extension MCP Apps (S02.8) : vue plan / 3D du projet affichée dans le client IA.
//!
//! - Le serveur déclare l'extension `io.modelcontextprotocol/ui` (REQ-01) et publie la ressource
//!   d'interface `ui://plancraft/view` (HTML autonome, type `text/html;profile=mcp-app`).
//! - L'outil `view.app` la désigne dans `_meta.ui.resourceUri` (REQ-02).
//! - Un client qui déclare l'extension reçoit le résumé seul : la vue demande elle-même ses
//!   images par `view.render`. Un autre client reçoit l'image PNG et le résumé (REQ-07).
//! - La ressource ne charge rien de l'extérieur et porte une politique de sécurité de contenu
//!   stricte ; ses métadonnées ne demandent aucun domaine (REQ-08).

use plancraft_commands::i18n;
use plancraft_render::app::APP_RESOURCE_URI;
use rmcp::model::{ClientCapabilities, JsonObject, MetaObject, ResourceContents};
use serde_json::{json, Map, Value};

/// Identifiant de l'extension MCP Apps.
pub const UI_EXTENSION_ID: &str = "io.modelcontextprotocol/ui";
/// Type MIME d'une ressource d'interface MCP Apps.
pub const APP_MIME: &str = "text/html;profile=mcp-app";
/// Ressource d'interface de la vue du projet.
pub const RESOURCE_APP: &str = APP_RESOURCE_URI;
/// Outil qui ouvre la vue.
pub const APP_TOOL: &str = "view.app";

/// Modèle HTML de la vue ; les textes traduits remplacent [`TEXTS_SLOT`].
const VIEW_HTML: &str = include_str!("../app/view.html");
const TEXTS_SLOT: &str = "__PLANCRAFT_TEXTS__";

/// Textes de la vue (clés `mcp-app-*`), avec leurs variables laissées en `{nom}`.
const TEXT_KEYS: &[&str] = &[
    "mcp-app-title",
    "mcp-app-mode-plan",
    "mcp-app-mode-3d",
    "mcp-app-loading",
    "mcp-app-waiting",
    "mcp-app-hint-plan",
    "mcp-app-hint-3d",
    "mcp-app-nothing",
    "mcp-app-selected",
    "mcp-app-context",
    "mcp-app-error",
];

/// Réglages de l'extension déclarés par le serveur.
pub fn extension_settings() -> JsonObject {
    let mut o = JsonObject::new();
    o.insert("mimeTypes".into(), json!([APP_MIME]));
    o
}

/// Le client affiche-t-il les ressources d'interface (extension déclarée avec notre type) ?
pub fn client_supports(capabilities: Option<&ClientCapabilities>) -> bool {
    capabilities
        .and_then(|c| c.extensions.as_ref())
        .and_then(|e| e.get(UI_EXTENSION_ID))
        .is_some_and(|settings| match settings.get("mimeTypes") {
            Some(Value::Array(types)) => types.iter().any(|t| t == APP_MIME),
            // Extension déclarée sans liste : le type de base des vues HTML.
            None => true,
            _ => false,
        })
}

/// `_meta.ui` de l'outil `view.app` (REQ-02).
pub fn tool_meta() -> Value {
    json!({ "resourceUri": RESOURCE_APP, "visibility": ["model", "app"] })
}

/// `_meta.ui` de la ressource : aucun domaine extérieur (REQ-08), bordure conseillée.
pub fn resource_meta() -> MetaObject {
    let mut meta = JsonObject::new();
    meta.insert(
        "ui".into(),
        json!({
            "csp": { "connectDomains": [], "resourceDomains": [], "frameDomains": [], "baseUriDomains": [] },
            "prefersBorder": true,
        }),
    );
    MetaObject(meta)
}

/// HTML de la vue dans la langue `lang`.
pub fn html(lang: &str) -> String {
    let texts: Map<String, Value> = TEXT_KEYS
        .iter()
        .map(|key| {
            let mut params = Map::new();
            for name in ["id", "category", "message"] {
                params.insert(name.into(), Value::from(format!("{{{name}}}")));
            }
            (
                (*key).to_owned(),
                Value::from(i18n::translate(lang, key, &params)),
            )
        })
        .collect();
    // Le JSON est posé dans un élément <script> : « </ » ne doit pas le fermer.
    let json = serde_json::to_string(&texts)
        .expect("textes sérialisables")
        .replace("</", "<\\/");
    VIEW_HTML.replace(TEXTS_SLOT, &json)
}

/// Contenu de la ressource d'interface.
pub fn contents(lang: &str) -> ResourceContents {
    match ResourceContents::text(html(lang), RESOURCE_APP).with_mime_type(APP_MIME) {
        ResourceContents::TextResourceContents {
            uri,
            mime_type,
            text,
            ..
        } => ResourceContents::TextResourceContents {
            uri,
            mime_type,
            text,
            meta: Some(resource_meta()),
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-08 : aucune adresse extérieure, CSP stricte dans la page et dans les métadonnées.
    #[test]
    fn la_ressource_est_isolee() {
        for lang in ["fr", "en"] {
            let page = html(lang);
            for forbidden in ["http://", "https://", "//cdn", "src=\"/", "@import", "url("] {
                assert!(!page.contains(forbidden), "{lang} : {forbidden} présent");
            }
            assert!(!page.contains(TEXTS_SLOT), "textes non injectés");
            let csp = page
                .split("Content-Security-Policy\" content=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .expect("CSP dans la page");
            for rule in [
                "default-src 'none'",
                "connect-src 'none'",
                "img-src data:",
                "frame-src 'none'",
                "base-uri 'none'",
            ] {
                assert!(csp.contains(rule), "{rule} absent de {csp}");
            }
            assert!(!csp.contains('*'), "joker dans la CSP");
        }
        let meta = resource_meta();
        let csp = &meta.0["ui"]["csp"];
        for k in [
            "connectDomains",
            "resourceDomains",
            "frameDomains",
            "baseUriDomains",
        ] {
            assert_eq!(csp[k], json!([]), "{k}");
        }
    }

    #[test]
    fn les_textes_sont_traduits() {
        let fr = html("fr");
        let en = html("en");
        assert!(fr.contains("Vue du projet PlanCraft"));
        assert!(en.contains("PlanCraft project view"));
        assert!(fr.contains("{id}") && fr.contains("{category}"));
        assert!(!fr.contains("mcp-app-title\":\"mcp-app-title"));
    }

    #[test]
    fn prise_en_charge_du_client() {
        let mut caps = ClientCapabilities::default();
        assert!(!client_supports(Some(&caps)));
        let mut ext = rmcp::model::ExtensionCapabilities::new();
        ext.insert(UI_EXTENSION_ID.into(), extension_settings());
        caps.extensions = Some(ext.clone());
        assert!(client_supports(Some(&caps)));
        let mut other = JsonObject::new();
        other.insert("mimeTypes".into(), json!(["text/plain"]));
        ext.insert(UI_EXTENSION_ID.into(), other);
        caps.extensions = Some(ext);
        assert!(!client_supports(Some(&caps)));
        assert!(!client_supports(None));
    }
}
