//! Brochure de visite (S11.10) : `dossier.generate` avec le modèle `visit`, et `dossier.preview`,
//! qui rend l'image d'une page sans écrire de fichier.

use std::collections::BTreeMap;

use base64::Engine as _;
use plancraft_commands::{CommandError, CommandInfo, Example, Query, Workspace};
use plancraft_io::underlay;
use plancraft_model::ViewPhase;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::options::{Contact, EnergyClass, Equipment, ImageChoice, Length, Quality};
use super::page::{Page, PAGE};
use super::studio::{bookmarks, from_file, write_pdf, Studio};
use super::visit::{compose, Brochure, Chosen, Options, TextSlot};
use super::{
    load_renders, write_failed, DossierGenerate, DossierInput, DossierOutput, DossierWarning,
    Section, TEMPLATES, VISIT,
};

/// Points par pouce de l'aperçu.
const PREVIEW_DPI: f64 = 110.0;

/// Fichiers et vues choisis, vérifiés avant tout calcul.
fn chosen(
    ws: &Workspace,
    doc: &str,
    images: &BTreeMap<String, ImageChoice>,
) -> Result<BTreeMap<String, Chosen>, CommandError> {
    let mut out = BTreeMap::new();
    for (key, choice) in images {
        // Pointeur JSON : `/` et `~` s'échappent.
        let at = format!("/images/{}", key.replace('~', "~0").replace('/', "~1"));
        let c = match choice {
            ImageChoice::View { view_id } => {
                plancraft_commands::view3d::view3d(ws, doc, view_id)
                    .map_err(|e| e.at(at.clone()))?;
                Chosen::View(view_id.clone())
            }
            ImageChoice::File { path } => {
                let r = load_renders(ws, std::slice::from_ref(path))
                    .map_err(|e| e.at(at.clone()))?
                    .remove(0);
                Chosen::File {
                    picture: from_file(r.bytes).ok_or_else(|| {
                        CommandError::new("unsupported_image")
                            .param("path", path.clone())
                            .at(at)
                    })?,
                    name: r.name,
                    ai: r.ai,
                }
            }
        };
        out.insert(key.clone(), c);
    }
    Ok(out)
}

/// Compose les pages, sans calculer d'image.
fn draft(
    input: &DossierInput,
    ws: &Workspace,
) -> Result<(plancraft_model::Project, String, Brochure), CommandError> {
    let p = &ws.doc(&input.doc)?.project;
    let lang = input
        .language
        .clone()
        .unwrap_or_else(|| plancraft_commands::notes::language(p));
    let o = Options {
        length: input.length.unwrap_or_default(),
        sections: input.sections.clone(),
        images: chosen(ws, &input.doc, &input.images)?,
        texts: input.texts.clone(),
        energy_target: input.energy_target,
        contact: input.contact.clone().unwrap_or_default(),
        show_address: input.show_address,
        equipment: input.equipment,
    };
    let shown =
        plancraft_commands::phase::visible_project(p, Some(ViewPhase::Project)).into_owned();
    let mut b = compose(&shown, ws, &lang, &o);
    // Rubrique d'un autre modèle : elle n'a pas de page ici.
    let foreign = input
        .sections
        .iter()
        .flatten()
        .filter(|s| !Section::VISIT.contains(s));
    b.missing.extend(foreign);
    Ok((shown, lang, b))
}

fn collect(warnings: &mut Vec<DossierWarning>, studio: &Studio<'_>) {
    for w in &studio.warnings {
        warnings.push(DossierWarning {
            code: w.code.clone(),
            rule_id: None,
            detail: w
                .params
                .get("item_id")
                .and_then(|v| v.as_str())
                .map(str::to_owned),
        });
    }
}

/// `dossier.generate`, modèle `visit`.
pub(super) fn generate(input: DossierInput, ws: &Workspace) -> Result<DossierOutput, CommandError> {
    const KEY: &str = DossierGenerate::SUMMARY_KEY;
    ws.progress(0, KEY)?;
    let (p, lang, mut b) = draft(&input, ws)?;
    let mut studio = Studio::new(ws, &input.doc, &p, input.quality.unwrap_or_default());
    let slots = std::mem::take(&mut b.slots);
    {
        let mut pages: Vec<_> = b.sheets.iter_mut().map(|s| &mut s.page).collect();
        studio.fill(&mut pages, &slots, |k| ws.progress((k * 96.0) as u8, KEY))?;
    }
    let marks = bookmarks(&b);
    let pages: Vec<_> = b.sheets.iter().map(|s| &s.page).collect();
    let title = b
        .texts
        .iter()
        .find(|t| t.key == "cover")
        .map_or_else(String::new, |t| t.text.replace('\n', " "));
    let bytes = write_pdf(&pages, &marks, &title, &lang, &ws.now().0)
        .map_err(|e| write_failed(&input.path, e.0))?;
    ws.env()
        .write_file_atomic(&input.path, &bytes)
        .map_err(|e| write_failed(&input.path, e.detail))?;
    studio.tidy();
    collect(&mut b.warnings, &studio);
    ws.progress(100, KEY)?;
    Ok(DossierOutput {
        path: input.path,
        pages: b.sheets.len(),
        missing_sections: b.missing,
        warnings: b.warnings,
    })
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewInput {
    /// Document visé.
    pub doc: String,
    /// Page rendue, à partir de 1.
    #[serde(default = "first")]
    #[schemars(range(min = 1))]
    pub page: usize,
    /// Modèle ; `visit`, le seul qui a un aperçu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    /// `short` (4 pages) ou `full` (par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Length>,
    /// Rubriques voulues, dans l'ordre du modèle ; absentes : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<Vec<Section>>,
    /// Images choisies, par clé (`slots` de la sortie).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, ImageChoice>,
    /// Textes à la place de ceux proposés, par clé (`texts` de la sortie).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_target: Option<EnergyClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<Contact>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_address: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<Equipment>,
    /// Langue (`fr`, `en`) ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Qualité des images ; `draft` par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    /// `false` : liste des pages, images et textes seulement, sans calculer d'image.
    #[serde(default = "yes")]
    pub image: bool,
}

fn yes() -> bool {
    true
}

fn first() -> usize {
    1
}

/// Page en PNG base64, rasterisée depuis son PDF : l'aperçu montre ce qui sera imprimé.
fn raster(page: &Page, title: &str, lang: &str, now: &str) -> Result<String, CommandError> {
    let failed = |detail: String| {
        CommandError::new("io_error")
            .param("path", String::new())
            .param("detail", detail)
    };
    let pdf = write_pdf(&[page], &[], title, lang, now).map_err(|e| failed(e.0))?;
    let (reference, _) = underlay::pdf_page_size(&pdf, 1).map_err(|e| failed(format!("{e:?}")))?;
    let factor = PAGE[0] / 25.4 * PREVIEW_DPI / f64::from(reference);
    let raster = underlay::rasterize_pdf(&pdf, 1, factor).map_err(|e| failed(format!("{e:?}")))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(raster.to_png()))
}

/// Image de la brochure : clé de l'entrée `images`, nom, page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ImageSlot {
    pub key: String,
    pub title: String,
    pub page: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PreviewOutput {
    pub page: usize,
    pub pages: usize,
    /// Titre de la page.
    pub title: String,
    /// Image PNG de la page, en base64 ; absente avec `image: false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Images que `images` peut remplacer, dans l'ordre des pages.
    pub slots: Vec<ImageSlot>,
    /// Textes que `texts` peut remplacer, tels qu'affichés.
    pub texts: Vec<TextSlot>,
    pub missing_sections: Vec<Section>,
    pub warnings: Vec<DossierWarning>,
}

/// `dossier.preview` : image d'une page de la brochure (REQ-18).
pub struct DossierPreview;
impl CommandInfo for DossierPreview {
    type Input = PreviewInput;
    type Output = PreviewOutput;
    const NAME: &'static str = "dossier.preview";
    const SUMMARY_KEY: &'static str = "dossier-preview-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "template_not_found",
        "page_not_found",
        "view_not_found",
        "file_not_found",
        "unsupported_image",
        "io_error",
        "cancelled",
    ];
    const LONG_RUNNING: bool = true;
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "length": "short", "sections": ["energy"], "energy_target": "C", "image": false}"#,
        output: r#"{"page": 1, "pages": 1, "title": "L'énergie", "slots": [], "texts": [], "missing_sections": [], "warnings": []}"#,
    }];
}

impl Query<Workspace> for DossierPreview {
    fn run(&self, input: PreviewInput, ws: &Workspace) -> Result<PreviewOutput, CommandError> {
        let template = input.template_id.as_deref().unwrap_or(VISIT);
        if template != VISIT {
            return Err(CommandError::new("template_not_found")
                .param("template_id", template.to_owned())
                .param("templates", TEMPLATES.join(", "))
                .at("/template_id"));
        }
        ws.progress(0, Self::SUMMARY_KEY)?;
        let quality = input.quality.unwrap_or(Quality::Draft);
        let request = DossierInput {
            doc: input.doc,
            path: String::new(),
            template_id: input.template_id,
            sections: input.sections,
            renders: Vec::new(),
            lot_ids: None,
            language: input.language,
            length: input.length,
            images: input.images,
            texts: input.texts,
            energy_target: input.energy_target,
            contact: input.contact,
            show_address: input.show_address,
            equipment: input.equipment,
            quality: Some(quality),
        };
        let (p, lang, mut b) = draft(&request, ws)?;
        let pages = b.sheets.len();
        let Some(i) = input.page.checked_sub(1).filter(|i| *i < pages) else {
            return Err(CommandError::new("page_not_found")
                .param("page", input.page as u64)
                .param("pages", pages as u64)
                .at("/page"));
        };
        let mut slots = Vec::new();
        for (n, s) in b.sheets.iter().enumerate() {
            for item in &s.page.items {
                if let super::page::Item::Slot { slot, .. } = item {
                    slots.push(ImageSlot {
                        key: b.slots[*slot].key.clone(),
                        title: b.slots[*slot].title.clone(),
                        page: n + 1,
                    });
                }
            }
        }
        let title = b.sheets[i].title.clone();
        let mut image = None;
        if input.image {
            let mut studio = Studio::new(ws, &request.doc, &p, quality);
            studio.fill(&mut [&mut b.sheets[i].page], &b.slots, |k| {
                ws.progress((k * 94.0) as u8, Self::SUMMARY_KEY)
            })?;
            image = Some(raster(&b.sheets[i].page, &title, &lang, &ws.now().0)?);
            studio.tidy();
            collect(&mut b.warnings, &studio);
        }
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(PreviewOutput {
            page: input.page,
            pages,
            title,
            image,
            slots,
            texts: b.texts,
            missing_sections: b.missing,
            warnings: b.warnings,
        })
    }
}
