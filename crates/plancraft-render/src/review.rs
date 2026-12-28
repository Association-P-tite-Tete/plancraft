//! Dossier de revue (S14.17) : `review.export` écrit une page autonome que le lecteur ouvre dans
//! son navigateur, sans logiciel ni compte. Elle montre les plans, un par niveau, filtre par
//! métier, mesure, recueille des remarques et les rend en BCF 3.0 pour `bcf.import`.
//!
//! La page ne contient que des dessins (REQ-02) : ni le fichier du projet, ni le logiciel. Son
//! gabarit est dans `apps/web/review/` ; tout est embarqué dans `index.html`, feuilles PDF
//! comprises, car un navigateur bloque les chargements depuis `file://` (REQ-08).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use base64::Engine as _;
use plancraft_commands::project::Workspace;
use plancraft_commands::theme::{self, Resolved};
use plancraft_commands::view::DEFAULT_VIEW;
use plancraft_commands::visibility::{self, Trade};
use plancraft_commands::{issue, CommandError, CommandInfo, Example, Query};
use plancraft_model::{Level, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::command::{plan_drawing_scaled, RenderInput};
use crate::pdf::{chosen_sheets, sheets_pdf, ExportPdfInput};
use crate::scene::{base_category, Item, Shape};
use crate::svg::{self, SvgOptions};

const PAGE: &str = include_str!("../../../apps/web/review/page.html");
const STYLE: &str = include_str!("../../../apps/web/review/page.css");
const SCRIPT: &str = include_str!("../../../apps/web/review/page.js");
/// Fichier à ouvrir, dans le dossier de revue.
pub const INDEX: &str = "index.html";
/// Marge autour du dessin d'un niveau, part de son grand côté.
const MARGIN: f64 = 0.06;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewExportInput {
    /// Document visé.
    pub doc: String,
    /// Dossier écrit ; créé s'il manque.
    pub dir: String,
    /// Feuilles jointes en PDF, dans cet ordre ; absent : toutes, liste vide : aucune.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheets: Option<Vec<ProjectId>>,
    /// Montre aussi les métiers, objets et calques masqués à l'écran ; par défaut la page les omet.
    #[serde(default)]
    pub include_hidden: bool,
    /// Langue de la page ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReviewExportOutput {
    pub dir: String,
    /// Taille du dossier, en octets.
    pub size_bytes: u64,
}

/// `review.export` : dossier de revue en lecture seule, à ouvrir dans un navigateur.
pub struct ReviewExport;
impl CommandInfo for ReviewExport {
    type Input = ReviewExportInput;
    type Output = ReviewExportOutput;
    const NAME: &'static str = "review.export";
    const SUMMARY_KEY: &'static str = "review-export-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "sheet_not_found",
        "invalid_input",
        "write_failed",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "dir": "/revue"}"#,
        output: r#"{"dir": "/revue", "size_bytes": 29248}"#,
    }];
    const LONG_RUNNING: bool = true;
}

fn write_failed(path: &str, detail: String) -> CommandError {
    CommandError::new("write_failed")
        .param("path", path.to_owned())
        .param("detail", detail)
        .at("/dir")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Empreinte du script pour la politique de la page : aucun autre script ne s'exécute.
fn script_hash(script: &str) -> String {
    use sha2::{Digest as _, Sha256};
    let digest = Sha256::digest(script.as_bytes());
    let digest = base64::engine::general_purpose::STANDARD.encode(digest);
    format!("sha256-{digest}")
}

/// JSON à poser dans une balise `<script>` : aucun `<` ne peut la fermer.
fn script_json(v: &Value) -> String {
    v.to_string().replace('<', "\\u003c")
}

/// Gabarit rempli en une passe : une valeur qui contient `{{` n'est pas relue.
fn fill(template: &str, value: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find("{{") {
        let (before, after) = rest.split_at(at);
        out.push_str(before);
        let end = after.find("}}").expect("gabarit de revue valide");
        out.push_str(&value(&after[2..end]));
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

/// Variables de style des jetons clairs : `trade.kitchen_bath` devient `--trade-kitchen-bath`.
fn token_variables() -> String {
    fn walk(v: &Value, name: &str, out: &mut String) {
        match v {
            Value::Object(o) => {
                for (k, v) in o.iter().filter(|(k, _)| *k != "font") {
                    walk(v, &format!("{name}-{}", k.replace('_', "-")), out);
                }
            }
            Value::String(s) => {
                let _ = write!(out, "-{name}:{s};");
            }
            _ => {}
        }
    }
    let mut out = String::from(":root{color-scheme:light;");
    walk(&theme::tokens(Resolved::Light), "", &mut out);
    out.push('}');
    out
}

/// Métiers de chaque objet du projet.
fn trades_of(p: &Project) -> BTreeMap<ProjectId, BTreeSet<Trade>> {
    let mut out: BTreeMap<ProjectId, BTreeSet<Trade>> = BTreeMap::new();
    for (id, _, t) in visibility::objects(p) {
        out.entry(id).or_default().insert(t);
    }
    out
}

/// Angles des murs et des ouvertures du niveau, au millimètre, où la mesure s'accroche, rangés par
/// métiers de leur objet : un mur masqué dans la page n'accroche plus.
fn corners<'a>(items: impl Iterator<Item = (&'a Item, String)>) -> BTreeMap<String, Vec<[i64; 2]>> {
    let mut out: BTreeMap<String, BTreeSet<[i64; 2]>> = BTreeMap::new();
    for (it, trades) in items {
        if Trade::of_kind(base_category(&it.category)) != Some(Trade::Structure) {
            continue;
        }
        if let Shape::Polygon(p) = &it.shape {
            let points = p.iter().map(|p| p.map(|v| v.round() as i64));
            out.entry(trades).or_default().extend(points);
        }
    }
    out.into_iter()
        .map(|(t, points)| (t, points.into_iter().collect()))
        .collect()
}

/// Nom de fichier sans caractère interdit par un système.
fn file_stem(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    match s.trim() {
        "" => "PlanCraft".into(),
        s => s.into(),
    }
}

impl Query<Workspace> for ReviewExport {
    fn run(
        &self,
        input: ReviewExportInput,
        ws: &Workspace,
    ) -> Result<ReviewExportOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        let lang = match &input.language {
            Some(l) if plancraft_commands::language::available().contains(l) => l.clone(),
            Some(l) => {
                return Err(CommandError::new(plancraft_commands::codes::INVALID_INPUT)
                    .param("command", Self::NAME)
                    .param("field", "/language")
                    .param("detail", l.clone())
                    .at("/language"))
            }
            None => plancraft_commands::notes::language(p),
        };
        let sheets = chosen_sheets(p, input.sheets.as_deref(), "/sheets")?;
        ws.progress(0, Self::SUMMARY_KEY)?;
        // Dossier préparé avant le calcul : un refus est dit tout de suite.
        ws.env()
            .create_dir(&input.dir)
            .map_err(|e| write_failed(&input.dir, e.detail))?;
        let tr = |key: &str, params: Value| {
            let params: Map<String, Value> = params.as_object().cloned().unwrap_or_default();
            plancraft_commands::i18n::translate(&lang, key, &params)
        };

        // Feuilles : le PDF de `export.pdf`, embarqué.
        let pdf = if sheets.is_empty() {
            None
        } else {
            let request = ExportPdfInput {
                doc: input.doc.clone(),
                path: String::new(),
                sheet_ids: None,
                image_dpi: None,
                layers: None,
                pdfa: None,
                anonymize: None,
            };
            let bytes = sheets_pdf(ws, d, p, &sheets, &request, Self::SUMMARY_KEY)?;
            Some(base64::engine::general_purpose::STANDARD.encode(bytes))
        };

        let trades = trades_of(p);
        // Les feuilles ont publié leurs étapes jusqu'à 95 %.
        let start = if pdf.is_some() { 95 } else { 0 };
        let mut shown: BTreeSet<Trade> = BTreeSet::new();
        let mut plans = String::new();
        let mut levels = Vec::new();
        // Calques masqués dans le plan : montrés sur demande seulement.
        let mut all = None;
        if input.include_hidden && !d.views[DEFAULT_VIEW].hidden_layers.is_empty() {
            let mut copy = ws.clone();
            if let Some(v) = copy
                .docs
                .get_mut(&input.doc)
                .and_then(|d| d.views.get_mut(DEFAULT_VIEW))
            {
                v.hidden_layers.clear();
            }
            all = Some(copy);
        }
        let drawn = all.as_ref().unwrap_or(ws);
        let mut by_height: Vec<&Level> = p.levels.iter().collect();
        by_height.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
        for (i, l) in by_height.into_iter().enumerate() {
            let request = RenderInput {
                doc: input.doc.clone(),
                view: DEFAULT_VIEW.into(),
                level_id: Some(l.id),
                bbox: None,
                object_ids: None,
                width: None,
                height: None,
                labels: false,
                screen_filters: !input.include_hidden,
            };
            let drawing = plan_drawing_scaled(drawn, &request, [1000, 1000], None)?;
            let t = drawing.target.unwrap_or([0.0, 0.0, 10_000.0, 10_000.0]);
            let m = MARGIN * (t[2] - t[0]).max(t[3] - t[1]).max(1000.0);
            let extent = [t[0] - m, t[1] - m, t[2] + m, t[3] + m].map(f64::round);
            let style = plancraft_commands::view::style(&drawing.view.style_id)
                .or_else(|| plancraft_commands::view::style("standard"))
                .expect("style standard");
            let options = SvgOptions {
                style: &style,
                scale: f64::from(drawing.view.scale),
                extent,
                level: Some(l.id),
                white: false,
                title: &l.name,
                language: &lang,
            };
            let on_level = || drawing.scene.items.iter().filter(|it| it.level_id == l.id);
            // Cotes et annotations : elles portent l'objet mesuré (un mur, une pièce), mais se
            // masquent avec les cotes, comme dans l'application.
            let (scale, layers) = (drawing.view.scale, &drawing.view.hidden_layers);
            let mut notes = crate::dimension::plan_items(p, scale, layers)?;
            notes.extend(crate::annotation::plan_items(p, scale, layers));
            let key = |it: &Item| (it.object_id, it.category.clone(), it.version);
            let notes: BTreeSet<_> = notes.iter().map(key).collect();
            let of = |it: &Item| {
                if notes.contains(&key(it)) {
                    return BTreeSet::from([Trade::Dimensions]);
                }
                trades.get(&it.object_id).cloned().unwrap_or_else(|| {
                    Trade::of_kind(base_category(&it.category))
                        .into_iter()
                        .collect()
                })
            };
            let ids = |it: &Item| {
                of(it)
                    .into_iter()
                    .map(Trade::id)
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            for it in on_level() {
                shown.extend(of(it));
            }
            let body = svg::body(&drawing.scene, &options, &|it| {
                let mut a = String::new();
                if !it.object_id.is_nil() {
                    let _ = write!(a, r#" data-o="{}""#, escape(&issue::ifc_guid(it.object_id)));
                }
                let t = ids(it);
                if !t.is_empty() {
                    let _ = write!(a, r#" data-t="{}""#, t);
                }
                a
            });
            let _ = write!(
                plans,
                r#"<svg data-level="{}" xmlns="http://www.w3.org/2000/svg" aria-hidden="true" hidden>{body}</svg>"#,
                l.id
            );
            levels.push(json!({
                "id": l.id,
                "guid": issue::ifc_guid(l.id),
                "name": l.name,
                "elevation": l.elevation,
                "height": (l.storey_height - l.floor_thickness).max(500.0),
                "extent": extent,
                "points": corners(on_level().map(|it| (it, ids(it)))),
            }));
            let done = start + (i + 1) * (99 - start) / p.levels.len();
            ws.progress(done as u8, Self::SUMMARY_KEY)?;
        }

        let filters: String = shown
            .iter()
            .map(|t| {
                let css = match t {
                    Trade::KitchenBath => "kitchen-bath",
                    t => t.id(),
                };
                format!(
                    r#"<label><input type="checkbox" value="{}" checked><span class="dot" style="background:var(--trade-{css})"></span>{}</label>"#,
                    t.id(),
                    escape(&tr(&format!("views-trade-{css}"), Value::Null)),
                )
            })
            .collect();
        // Textes écrits par le script ; `{n}`, `{length}` y sont remplacés.
        let texts: Map<String, Value> = [
            ("review-hint-measure", Value::Null),
            ("review-hint-measure-end", Value::Null),
            ("review-hint-remark", Value::Null),
            ("review-measured", json!({ "length": "{length}" })),
            ("review-pin", json!({ "n": "{n}" })),
            ("review-see", Value::Null),
            ("review-delete", Value::Null),
            ("review-delete-label", json!({ "n": "{n}" })),
            ("review-remarks", Value::Null),
        ]
        .into_iter()
        .map(|(k, params)| (k.to_owned(), json!(tr(k, params))))
        .collect();
        let now = ws.now().0;
        let data = json!({
            "project": p.name,
            "project_id": p.id,
            "exported_at": now,
            "file_stem": file_stem(&p.name),
            "language": lang,
            "unit": p.display_units.length,
            "levels": levels,
            "pdf": pdf.is_some(),
            "texts": texts,
        });
        let day = plancraft_commands::i18n::format::format_date(
            &lang,
            &now[..10],
            plancraft_commands::i18n::format::DateStyle::Long,
        )
        .unwrap_or_else(|_| now[..10].to_owned());
        let date = tr("review-subtitle", json!({ "date": day }));
        // Un navigateur lit les fins de ligne comme `\n` : l'empreinte aussi.
        let script = SCRIPT.replace("\r\n", "\n");
        let page = fill(PAGE, |name| match name {
            "language" => escape(&lang),
            "title" => escape(&tr("review-title", json!({ "project": p.name }))),
            "project" => escape(&p.name),
            "review-subtitle" => escape(&date),
            "style" => format!("{}{STYLE}", token_variables()),
            "script" => script.clone(),
            "script-hash" => script_hash(&script),
            "data" => script_json(&data),
            "pdf" => pdf.clone().unwrap_or_default(),
            "plans" => plans.clone(),
            "trades" => filters.clone(),
            key => escape(&tr(key, Value::Null)),
        });
        let path = format!("{}/{INDEX}", input.dir.trim_end_matches(['/', '\\']));
        ws.env()
            .write_file_atomic(&path, page.as_bytes())
            .map_err(|e| write_failed(&input.dir, e.detail))?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ReviewExportOutput {
            dir: input.dir,
            size_bytes: page.len() as u64,
        })
    }
}
