//! Dossier acquéreur (S11.4) : `dossier.generate` assemble en un PDF la page de garde, le
//! sommaire, les plans existant et projeté de chaque niveau, les surfaces par lot, le descriptif
//! des travaux, les visuels et les diagnostics, avec des signets PDF.
//!
//! Le projet n'est pas modifié : les vues et feuilles des plans sont ajoutées à une copie, jamais
//! enregistrée. Une section sans données est omise et listée dans `missing_sections`.

use plancraft_commands::diagnostic::Status;
use plancraft_commands::project::Workspace;
use plancraft_commands::surface::{report_using, resolve_method, ReportOutput, ReportPhase};
use plancraft_commands::{CommandError, CommandInfo, Query};
use plancraft_model::{Project, ProjectId, Sheet, ViewPhase};
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::pdf::{Bookmark, DocPage, ExtraPage, PdfError, PdfOptions, DEFAULT_IMAGE_DPI};
use crate::visit::{level_bbox, wrap, SCALES};

// La brochure de visite (S11.10) demande le moteur de rendu du bureau.
#[cfg(not(target_arch = "wasm32"))]
pub mod cameras;
#[cfg(not(target_arch = "wasm32"))]
pub mod notice;
pub mod options;
#[cfg(not(target_arch = "wasm32"))]
pub mod page;
#[cfg(not(target_arch = "wasm32"))]
pub mod preview;
#[cfg(not(target_arch = "wasm32"))]
pub mod studio;
#[cfg(not(target_arch = "wasm32"))]
pub mod text;
#[cfg(not(target_arch = "wasm32"))]
pub mod visit;

use options::{Contact, EnergyClass, Equipment, ImageChoice, Length, Quality};

/// Pages de texte : A4 portrait.
const PAGE: [f64; 2] = [210.0, 297.0];
const MARGIN: f64 = 20.0;
const TITLE_MM: f64 = 6.0;
const HEAD_MM: f64 = 4.2;
const TEXT_MM: f64 = 3.0;
const LINE: f64 = 2.0;
/// Caractères par ligne de texte courant.
const WRAP: usize = 66;
/// Pages des plans : A4 paysage.
const PLAN_PAGE: [f64; 2] = [297.0, 210.0];
const PLAN_MARGIN: f64 = 15.0;
/// Bas de page : numéro de page.
const FOOTER_Y: f64 = 10.0;

/// Modèles de dossier disponibles : dossier acquéreur, brochure de visite (bureau seulement).
#[cfg(not(target_arch = "wasm32"))]
pub const TEMPLATES: &[&str] = &["standard", VISIT];
#[cfg(target_arch = "wasm32")]
pub const TEMPLATES: &[&str] = &["standard"];
/// Brochure de visite (S11.10).
pub const VISIT: &str = "visit";

/// Sections du dossier, dans leur ordre.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    /// Page de garde.
    Cover,
    /// Plans existant et projeté de chaque niveau.
    Plans,
    /// Surfaces par lot.
    Surfaces,
    /// Descriptif des travaux.
    Description,
    /// Visuels.
    Renders,
    /// Diagnostics.
    Diagnostics,
    /// Brochure : présentation et surfaces.
    Welcome,
    /// Brochure : façade du jardin.
    Outside,
    /// Brochure : une page par pièce principale.
    Rooms,
    /// Brochure : niveaux sans plafond.
    OpenHouse,
    /// Brochure : terrain et annexes.
    Site,
    /// Brochure : notice descriptive.
    Notice,
    /// Brochure : DPE officiel ou objectif.
    Energy,
    /// Brochure : notes et contact.
    Contact,
}

impl Section {
    /// Sections du dossier acquéreur.
    pub const ALL: [Section; 6] = [
        Self::Cover,
        Self::Plans,
        Self::Surfaces,
        Self::Description,
        Self::Renders,
        Self::Diagnostics,
    ];

    /// Rubriques de la brochure de visite.
    pub const VISIT: [Section; 10] = [
        Self::Cover,
        Self::Welcome,
        Self::Outside,
        Self::Rooms,
        Self::Plans,
        Self::OpenHouse,
        Self::Site,
        Self::Notice,
        Self::Energy,
        Self::Contact,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Cover => "dossier-section-cover",
            Self::Plans => "dossier-section-plans",
            Self::Surfaces => "dossier-section-surfaces",
            Self::Description => "dossier-section-description",
            Self::Renders => "dossier-section-renders",
            Self::Diagnostics => "dossier-section-diagnostics",
            Self::Welcome => "dossier-section-welcome",
            Self::Outside => "dossier-section-outside",
            Self::Rooms => "dossier-section-rooms",
            Self::OpenHouse => "dossier-section-open-house",
            Self::Site => "dossier-section-site",
            Self::Notice => "dossier-section-notice",
            Self::Energy => "dossier-section-energy",
            Self::Contact => "dossier-section-contact",
        }
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DossierInput {
    /// Document visé.
    pub doc: String,
    /// Fichier `.pdf` écrit.
    pub path: String,
    /// Modèle : `standard` (dossier acquéreur, par défaut) ou `visit` (brochure de visite,
    /// application de bureau et ligne de commande).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    /// Sections voulues, dans l'ordre du modèle ; absentes : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<Vec<Section>>,
    /// Visuels à joindre (fichiers PNG, JPEG ou WebP de l'hôte) ; le premier sert de visuel
    /// principal de la page de garde.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renders: Vec<String>,
    /// Lots du tableau des surfaces ; absents : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_ids: Option<Vec<ProjectId>>,
    /// Langue du dossier (`fr`, `en`) ; absente : celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Brochure : `short` (4 pages) ou `full` (par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Length>,
    /// Brochure : images choisies, par clé (`cover`, `outside`, `room:<pièce>`, `plan:<niveau>`,
    /// `open:<niveau>`) ; les autres sont cadrées automatiquement.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, ImageChoice>,
    /// Brochure : textes à la place de ceux proposés, par clé (`cover`, `welcome`, `outside`,
    /// `room:<pièce>`, `plan:<niveau>`, `open`, `site`) ; la première ligne est l'accroche.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<String, String>,
    /// Brochure : classe d'énergie visée après travaux, montrée si aucun DPE n'est rattaché.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_target: Option<EnergyClass>,
    /// Brochure : contact imprimé en dernière page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<Contact>,
    /// Brochure : adresse du bien sur la couverture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_address: bool,
    /// Brochure : état des équipements (cuisine, sanitaires, réseaux), que le projet ne range pas
    /// par phase ; absent : créés dans une construction ou une pièce neuve, sinon à préciser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<Equipment>,
    /// Brochure : qualité des images ; `standard` par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
}

/// Avertissement du dossier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DossierWarning {
    /// `rule_unverified` (surface sur une règle non vérifiée), `rule_missing_for_country`,
    /// `diagnostic_expired`, `ai_generated_render`, `realistic_model_missing`.
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DossierOutput {
    pub path: String,
    /// Pages du PDF, attributions comprises.
    pub pages: usize,
    /// Sections demandées omises faute de données (REQ-09).
    pub missing_sections: Vec<Section>,
    pub warnings: Vec<DossierWarning>,
}

fn tr(lang: &str, key: &str, params: Value) -> String {
    let m: Map<String, Value> = match params {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    plancraft_commands::i18n::translate(lang, key, &m)
}

fn write_failed(path: &str, detail: String) -> CommandError {
    CommandError::new("write_failed")
        .param("path", path.to_owned())
        .param("detail", detail)
        .at("/path")
}

/// Surface en m², deux décimales, virgule en français.
fn m2(lang: &str, mm2: f64) -> String {
    let s = format!("{:.2}", mm2 / 1_000_000.0);
    if lang == "fr" {
        s.replace('.', ",")
    } else {
        s
    }
}

// --- Mise en page des pages de texte ---------------------------------------------------------

/// Pages de texte en cours d'écriture : lignes posées de haut en bas, page suivante quand la
/// place manque.
struct Flow<'a> {
    pages: Vec<ExtraPage<'a>>,
    y: f64,
}

impl<'a> Flow<'a> {
    fn new() -> Self {
        let mut f = Self {
            pages: Vec::new(),
            y: 0.0,
        };
        f.page();
        f
    }

    fn page(&mut self) {
        self.pages.push(ExtraPage {
            size: PAGE,
            margin: MARGIN,
            lines: Vec::new(),
            images: Vec::new(),
        });
        self.y = PAGE[1] - MARGIN;
    }

    fn room(&mut self, h: f64) {
        if self.y - h < MARGIN + FOOTER_Y {
            self.page();
        }
    }

    fn line(&mut self, text: String, x: f64, size: f64) {
        self.room(size * (1.0 + LINE / 2.0));
        self.y -= size;
        let y = self.y;
        self.pages
            .last_mut()
            .expect("page")
            .lines
            .push((text, x, y, size));
        self.y -= size * LINE / 2.0 + 1.0;
    }

    fn gap(&mut self, h: f64) {
        self.y -= h;
    }

    fn para(&mut self, text: &str, x: f64) {
        for l in wrap(text, WRAP) {
            self.line(l, x, TEXT_MM);
        }
    }

    fn image(&mut self, bytes: &'a [u8], h: f64) {
        self.room(h);
        let rect = [MARGIN, self.y - h, PAGE[0] - 2.0 * MARGIN, h];
        self.pages
            .last_mut()
            .expect("page")
            .images
            .push((bytes, rect));
        self.y -= h + 3.0;
    }
}

/// Ligne d'un tableau : colonnes posées à des abscisses fixes.
fn row(flow: &mut Flow<'_>, cells: &[(String, f64)], size: f64) {
    flow.room(size * 2.0);
    flow.y -= size;
    let y = flow.y;
    let page = flow.pages.last_mut().expect("page");
    for (text, x) in cells {
        page.lines.push((text.clone(), *x, y, size));
    }
    flow.y -= size + 1.0;
}

// --- Plans -----------------------------------------------------------------------------------

/// Plan à joindre : niveau et phase montrée.
struct Plan {
    level: String,
    phase: Option<ViewPhase>,
    sheet_id: ProjectId,
}

/// Copie du projet avec une vue et une feuille par niveau et par phase (REQ-03) : existant
/// puis projeté quand le projet a des phases, sinon un seul plan par niveau.
fn with_plan_sheets(p: &Project, lang: &str) -> Result<(Project, Vec<Plan>), CommandError> {
    let mut q = p.clone();
    let mut plans = Vec::new();
    let phases: Vec<Option<ViewPhase>> = if p.phases.is_empty() {
        vec![None]
    } else {
        vec![Some(ViewPhase::Existing), Some(ViewPhase::Project)]
    };
    let rect = [
        PLAN_MARGIN,
        PLAN_MARGIN,
        PLAN_PAGE[0] - 2.0 * PLAN_MARGIN,
        PLAN_PAGE[1] - 2.0 * PLAN_MARGIN,
    ];
    let invalid = |e: serde_json::Error| {
        CommandError::new(plancraft_commands::codes::INVALID_INPUT).param("reason", e.to_string())
    };
    let mut n = 0u128;
    for level in &p.levels {
        let scene = crate::plan_scene(p);
        if !scene.items.iter().any(|it| it.level_id == level.id) {
            continue;
        }
        let b = level_bbox(p, level.id, &[]);
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let scale = SCALES
            .iter()
            .copied()
            .find(|s| w / f64::from(*s) <= rect[2] && h / f64::from(*s) <= rect[3])
            .unwrap_or(SCALES[SCALES.len() - 1]);
        for phase in &phases {
            // Identifiants propres à cette copie, jamais enregistrés.
            let view_id = ProjectId::from_u128(0x5114_0000_0000_0000_0000_0000_0000_0000 + 2 * n);
            let sheet_id = ProjectId::from_u128(view_id.as_u128() + 1);
            n += 1;
            let mut view = json!({
                "id": view_id,
                "name": format!("dossier-{}-{n}", level.id),
                "level_id": level.id,
                "scale": scale,
                "style_id": "standard",
            });
            if let Some(ph) = phase {
                view["phase"] = serde_json::to_value(ph).map_err(invalid)?;
            }
            q.views.push(serde_json::from_value(view).map_err(invalid)?);
            q.sheets.push(
                serde_json::from_value(json!({
                    "id": sheet_id,
                    "name": level.name,
                    "format": "A4",
                    "orientation": "landscape",
                    "margins_mm": [PLAN_MARGIN, PLAN_MARGIN, PLAN_MARGIN, PLAN_MARGIN],
                    "viewports": [{
                        "id": ProjectId::from_u128(sheet_id.as_u128() + 0x1_0000),
                        "view_id": view_id,
                        "rect_mm": rect,
                        "scale": scale,
                        "center": [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0],
                    }],
                }))
                .map_err(invalid)?,
            );
            plans.push(Plan {
                level: level.name.clone(),
                phase: *phase,
                sheet_id,
            });
        }
    }
    let _ = lang;
    Ok((q, plans))
}

fn plan_title(lang: &str, plan: &Plan) -> String {
    let key = match plan.phase {
        Some(ViewPhase::Existing) => "dossier-plan-existing",
        Some(_) => "dossier-plan-projected",
        None => "dossier-plan",
    };
    tr(lang, key, json!({ "level": plan.level }))
}

// --- Surfaces --------------------------------------------------------------------------------

/// Ligne du tableau des surfaces : un lot, ou tout le bien sans lot.
pub struct SurfaceRow {
    pub label: String,
    pub habitable_mm2: Option<f64>,
    pub carrez_mm2: Option<f64>,
    pub floor_mm2: f64,
}

/// Rapport de surface d'une méthode du pack (`habitable`, `carrez`), état projeté.
fn method_report(p: &Project, ws: &Workspace, rule: &str) -> Option<ReportOutput> {
    let refs = ws.referential();
    let jur = &p.locale.jurisdiction;
    let method = refs
        .surface_methods(jur)
        .iter()
        .find(|m| m.rule == rule)
        .map(|m| m.id.clone())?;
    let m = resolve_method(refs, jur, Some(&method)).ok()??;
    let shown = plancraft_commands::phase::visible_project(p, Some(ViewPhase::Project));
    Some(report_using(
        &shown,
        refs,
        None,
        ReportPhase::Projected,
        Some(m),
    ))
}

/// Somme d'une surface sur les pièces fermées de `rooms` (lot ou tout le bien).
fn sum(
    r: Option<&ReportOutput>,
    rooms: &dyn Fn(ProjectId) -> bool,
    get: fn(&plancraft_commands::surface::RoomSurface) -> Option<f64>,
) -> Option<f64> {
    let r = r?;
    r.rule.as_ref()?;
    Some(
        r.levels
            .iter()
            .flat_map(|l| &l.rooms)
            .filter(|x| !x.not_closed && rooms(x.room_id))
            .filter_map(get)
            .sum(),
    )
}

/// Surface Carrez d'un lot, la même que celle de l'attestation (`carrez.report`, S05.6) ; `None`
/// pour un lot non concerné ou sous la surface minimale de la règle.
fn lot_carrez(p: &Project, ws: &Workspace, lot: ProjectId) -> Option<f64> {
    let r = plancraft_commands::carrez::report_with(
        p,
        ws.referential(),
        Some(&[lot]),
        ReportPhase::Projected,
    )
    .ok()?;
    let l = r.lots.first()?;
    (l.concerned && l.reason_key.is_none()).then_some(l.total_mm2)
}

/// Tableau des surfaces par lot (REQ-04) et avertissements des règles (REQ-10).
fn surfaces(
    p: &Project,
    ws: &Workspace,
    lots: Option<&[ProjectId]>,
    lang: &str,
) -> (Vec<SurfaceRow>, Vec<String>, Vec<DossierWarning>) {
    let habitable = method_report(p, ws, "habitable");
    let carrez = method_report(p, ws, "carrez");
    let lot_of = |room: ProjectId| {
        p.levels
            .iter()
            .flat_map(|l| &l.rooms)
            .find(|r| r.id == room)
            .and_then(|r| r.lot_id)
    };
    let floor = |rooms: &dyn Fn(ProjectId) -> bool| {
        sum(habitable.as_ref().or(carrez.as_ref()), rooms, |x| {
            Some(x.floor_mm2)
        })
        .unwrap_or_else(|| {
            let r = plancraft_commands::surface::report(p, None, ReportPhase::Projected);
            r.levels
                .iter()
                .flat_map(|l| &l.rooms)
                .filter(|x| !x.not_closed && rooms(x.room_id))
                .map(|x| x.floor_mm2)
                .sum()
        })
    };
    let mut rows = Vec::new();
    let chosen: Vec<_> = p
        .lots
        .iter()
        .filter(|l| lots.is_none_or(|ids| ids.contains(&l.id)))
        .collect();
    if p.lots.is_empty() {
        let all = |_: ProjectId| true;
        rows.push(SurfaceRow {
            label: tr(lang, "dossier-surfaces-whole", Value::Null),
            habitable_mm2: sum(habitable.as_ref(), &all, |x| x.habitable_mm2),
            carrez_mm2: sum(carrez.as_ref(), &all, |x| x.habitable_mm2),
            floor_mm2: floor(&all),
        });
    }
    for lot in chosen {
        let mine = |room: ProjectId| lot_of(room) == Some(lot.id);
        let label = match &lot.name {
            Some(n) => tr(
                lang,
                "dossier-surfaces-lot-named",
                json!({ "number": lot.number, "name": n }),
            ),
            None => tr(
                lang,
                "dossier-surfaces-lot",
                json!({ "number": lot.number }),
            ),
        };
        rows.push(SurfaceRow {
            label,
            habitable_mm2: sum(habitable.as_ref(), &mine, |x| x.habitable_mm2),
            carrez_mm2: carrez.as_ref().and_then(|_| lot_carrez(p, ws, lot.id)),
            floor_mm2: floor(&mine),
        });
    }
    let mut notes = Vec::new();
    let mut warnings = Vec::new();
    for (r, key) in [
        (&habitable, "dossier-surfaces-rule-habitable"),
        (&carrez, "dossier-surfaces-rule-carrez"),
    ] {
        let Some(r) = r else { continue };
        let (Some(rule), Some(method)) = (&r.rule, &r.method) else {
            continue;
        };
        notes.push(tr(
            lang,
            key,
            json!({ "reference": method.reference, "rule": rule.id }),
        ));
        if !rule.verified {
            notes.push(tr(
                lang,
                "dossier-surfaces-unverified",
                json!({ "rule": rule.id }),
            ));
            warnings.push(DossierWarning {
                code: "rule_unverified".into(),
                rule_id: Some(rule.id.clone()),
                detail: None,
            });
        }
    }
    if habitable.is_none() && carrez.is_none() {
        warnings.push(DossierWarning {
            code: "rule_missing_for_country".into(),
            rule_id: None,
            detail: None,
        });
    }
    (rows, notes, warnings)
}

// --- dossier.generate ------------------------------------------------------------------------

/// Visuel joint : octets et mention IA.
struct Render {
    bytes: Vec<u8>,
    name: String,
    ai: bool,
}

fn load_renders(ws: &Workspace, paths: &[String]) -> Result<Vec<Render>, CommandError> {
    let mut out = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        let bytes = ws
            .env()
            .read_file(path)
            .map_err(|e| e.into_command_error().at(format!("/renders/{i}")))?;
        let ok = plancraft_io::underlay::sniff(&bytes)
            .is_some_and(|k| k != plancraft_io::underlay::Kind::Pdf)
            && plancraft_io::underlay::image_size(&bytes).is_ok();
        if !ok {
            return Err(CommandError::new("unsupported_image")
                .param("path", path.clone())
                .at(format!("/renders/{i}")));
        }
        // Mention IA (S06.5/REQ-04) : type de source IPTC écrit dans le PNG.
        let ai = crate::iptc::ai_source_type(&bytes).is_some();
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned();
        out.push(Render { bytes, name, ai });
    }
    Ok(out)
}

/// `dossier.generate` : dossier acquéreur en un PDF (REQ-01).
pub struct DossierGenerate;
impl CommandInfo for DossierGenerate {
    type Input = DossierInput;
    type Output = DossierOutput;
    const NAME: &'static str = "dossier.generate";
    const SUMMARY_KEY: &'static str = "dossier-generate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "template_not_found",
        "write_failed",
        "file_not_found",
        "unsupported_image",
        "io_error",
        "view_not_found",
        "render_too_large",
        "cancelled",
    ];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for DossierGenerate {
    fn run(&self, input: DossierInput, ws: &Workspace) -> Result<DossierOutput, CommandError> {
        let template = input.template_id.as_deref().unwrap_or("standard");
        if !TEMPLATES.contains(&template) {
            return Err(CommandError::new("template_not_found")
                .param("template_id", template.to_owned())
                .at("/template_id"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if template == VISIT {
            return preview::generate(input, ws);
        }
        let doc = ws.doc(&input.doc)?;
        let p = &doc.project;
        let lang = input
            .language
            .clone()
            .unwrap_or_else(|| plancraft_commands::notes::language(p));
        ws.progress(0, Self::SUMMARY_KEY)?;
        let wanted: Vec<Section> = match &input.sections {
            Some(s) => Section::ALL.into_iter().filter(|x| s.contains(x)).collect(),
            None => Section::ALL.to_vec(),
        };
        let renders = load_renders(ws, &input.renders)?;
        let today = &ws.now().0[..10];
        // Une rubrique de la brochure n'existe pas dans ce modèle.
        let mut missing: Vec<Section> = input
            .sections
            .iter()
            .flatten()
            .copied()
            .filter(|s| !Section::ALL.contains(s))
            .collect();
        let mut warnings = Vec::new();

        // Sections de texte, chacune sur ses propres pages.
        let (q, plans) = if wanted.contains(&Section::Plans) {
            with_plan_sheets(p, &lang)?
        } else {
            (p.clone(), Vec::new())
        };
        if wanted.contains(&Section::Plans) && plans.is_empty() {
            missing.push(Section::Plans);
        }
        // (section, titre du signet, pages)
        let mut blocks: Vec<(Section, Vec<ExtraPage<'_>>)> = Vec::new();

        if wanted.contains(&Section::Surfaces) {
            let has_rooms = p.levels.iter().any(|l| !l.rooms.is_empty());
            if has_rooms {
                let (rows, notes, w) = surfaces(p, ws, input.lot_ids.as_deref(), &lang);
                warnings.extend(w);
                let mut f = Flow::new();
                f.line(
                    tr(&lang, Section::Surfaces.key(), Value::Null),
                    MARGIN,
                    TITLE_MM,
                );
                f.gap(4.0);
                let cols = [MARGIN, 95.0, 125.0, 155.0];
                row(
                    &mut f,
                    &[
                        (tr(&lang, "dossier-surfaces-lot-head", Value::Null), cols[0]),
                        (
                            tr(&lang, "dossier-surfaces-habitable", Value::Null),
                            cols[1],
                        ),
                        (tr(&lang, "dossier-surfaces-carrez", Value::Null), cols[2]),
                        (tr(&lang, "dossier-surfaces-floor", Value::Null), cols[3]),
                    ],
                    TEXT_MM,
                );
                let none = "-".to_owned();
                for r in &rows {
                    row(
                        &mut f,
                        &[
                            (r.label.clone(), cols[0]),
                            (
                                r.habitable_mm2.map_or(none.clone(), |v| m2(&lang, v)),
                                cols[1],
                            ),
                            (r.carrez_mm2.map_or(none.clone(), |v| m2(&lang, v)), cols[2]),
                            (m2(&lang, r.floor_mm2), cols[3]),
                        ],
                        TEXT_MM,
                    );
                }
                f.gap(4.0);
                f.line(
                    tr(&lang, "dossier-surfaces-unit", Value::Null),
                    MARGIN,
                    TEXT_MM,
                );
                for n in notes {
                    f.para(&n, MARGIN);
                }
                blocks.push((Section::Surfaces, f.pages));
            } else {
                missing.push(Section::Surfaces);
            }
        }

        if wanted.contains(&Section::Description) {
            let o = plancraft_commands::description::outline(p);
            if o.levels
                .iter()
                .any(|l| l.rooms.iter().any(|r| !r.paragraphs.is_empty()))
            {
                let mut f = Flow::new();
                f.line(
                    tr(&lang, Section::Description.key(), Value::Null),
                    MARGIN,
                    TITLE_MM,
                );
                for level in &o.levels {
                    f.gap(3.0);
                    f.line(level.name.clone(), MARGIN, HEAD_MM);
                    for room in &level.rooms {
                        f.gap(1.0);
                        f.line(room.name.clone(), MARGIN + 3.0, TEXT_MM * 1.15);
                        for x in &room.paragraphs {
                            f.para(&x.text, MARGIN + 6.0);
                        }
                    }
                }
                blocks.push((Section::Description, f.pages));
            } else {
                missing.push(Section::Description);
            }
        }

        if wanted.contains(&Section::Renders) {
            if renders.is_empty() {
                missing.push(Section::Renders);
            } else {
                let mut f = Flow::new();
                f.line(
                    tr(&lang, Section::Renders.key(), Value::Null),
                    MARGIN,
                    TITLE_MM,
                );
                for (i, r) in renders.iter().enumerate() {
                    if i > 0 {
                        f.page();
                    }
                    f.gap(3.0);
                    f.image(&r.bytes, 150.0);
                    f.line(r.name.clone(), MARGIN, TEXT_MM);
                    // Mention visible d'un visuel généré par IA (REQ-06, AI Act art. 50).
                    if r.ai {
                        f.line(tr(&lang, "dossier-render-ai", Value::Null), MARGIN, HEAD_MM);
                        warnings.push(DossierWarning {
                            code: "ai_generated_render".into(),
                            rule_id: None,
                            detail: Some(r.name.clone()),
                        });
                    }
                    f.line(
                        tr(&lang, "dossier-render-not-contractual", Value::Null),
                        MARGIN,
                        TEXT_MM,
                    );
                }
                blocks.push((Section::Renders, f.pages));
            }
        }

        if wanted.contains(&Section::Diagnostics) {
            let list = plancraft_commands::diagnostic::list(p, ws.referential(), today, None);
            if list.diagnostics.is_empty() {
                missing.push(Section::Diagnostics);
            } else {
                let mut f = Flow::new();
                f.line(
                    tr(&lang, Section::Diagnostics.key(), Value::Null),
                    MARGIN,
                    TITLE_MM,
                );
                f.line(
                    tr(&lang, "dossier-diagnostics-on", json!({ "date": today })),
                    MARGIN,
                    TEXT_MM,
                );
                f.gap(3.0);
                let cols = [MARGIN, 70.0, 105.0, 150.0];
                row(
                    &mut f,
                    &[
                        (tr(&lang, "dossier-diagnostics-type", Value::Null), cols[0]),
                        (tr(&lang, "dossier-diagnostics-date", Value::Null), cols[1]),
                        (tr(&lang, "dossier-diagnostics-until", Value::Null), cols[2]),
                        (
                            tr(&lang, "dossier-diagnostics-status", Value::Null),
                            cols[3],
                        ),
                    ],
                    TEXT_MM,
                );
                for d in &list.diagnostics {
                    let status_key = match d.status {
                        Status::Valid => "diagnostic-status-valid",
                        Status::ExpiringSoon => "diagnostic-status-expiring-soon",
                        Status::Expired => "diagnostic-status-expired",
                        Status::NotRequired => "diagnostic-status-not-required",
                        Status::Unknown => "diagnostic-status-unknown",
                    };
                    let mut status = tr(&lang, status_key, Value::Null);
                    // Diagnostic expiré signalé (REQ-07).
                    if d.status == Status::Expired {
                        status = status.to_uppercase();
                        warnings.push(DossierWarning {
                            code: "diagnostic_expired".into(),
                            rule_id: d.rule_id.clone(),
                            detail: Some(d.kind.as_str().to_owned()),
                        });
                    }
                    let until = d
                        .valid_until
                        .clone()
                        .unwrap_or_else(|| tr(&lang, "dossier-diagnostics-no-term", Value::Null));
                    row(
                        &mut f,
                        &[
                            (
                                tr(
                                    &lang,
                                    &format!("diagnostic-type-{}", d.kind.as_str()),
                                    Value::Null,
                                ),
                                cols[0],
                            ),
                            (d.date.clone(), cols[1]),
                            (until, cols[2]),
                            (status, cols[3]),
                        ],
                        TEXT_MM,
                    );
                }
                f.gap(3.0);
                f.para(&tr(&lang, "dossier-diagnostics-note", Value::Null), MARGIN);
                blocks.push((Section::Diagnostics, f.pages));
            }
        }

        // Ordre : garde, sommaire, plans, puis les sections de texte dans l'ordre du modèle.
        let cover = wanted.contains(&Section::Cover);
        let start = usize::from(cover) + 1;
        let mut toc: Vec<(String, usize)> = Vec::new();
        let mut at = start;
        if !plans.is_empty() {
            toc.push((tr(&lang, Section::Plans.key(), Value::Null), at));
        }
        let plan_marks: Vec<(String, usize)> = plans
            .iter()
            .enumerate()
            .map(|(i, pl)| (plan_title(&lang, pl), at + i))
            .collect();
        at += plans.len();
        for (s, pages) in &blocks {
            toc.push((tr(&lang, s.key(), Value::Null), at));
            at += pages.len();
        }
        let total = at;

        // Page de garde (REQ-02) : titre, adresse, visuel principal, date.
        let mut cover_page = Flow::new();
        if cover {
            cover_page.gap(30.0);
            cover_page.line(tr(&lang, "dossier-title", Value::Null), MARGIN, TITLE_MM);
            cover_page.gap(2.0);
            cover_page.line(p.name.clone(), MARGIN, TITLE_MM * 1.4);
            if let Some(a) = &p.info.site_address {
                let mut parts = a.lines.clone();
                let city = [a.postal_code.clone(), a.city.clone()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !city.is_empty() {
                    parts.push(city);
                }
                for l in parts {
                    cover_page.line(l, MARGIN, HEAD_MM);
                }
            }
            cover_page.gap(6.0);
            if let Some(r) = renders.first() {
                cover_page.image(&r.bytes, 120.0);
                if r.ai {
                    cover_page.line(tr(&lang, "dossier-render-ai", Value::Null), MARGIN, TEXT_MM);
                }
            }
            cover_page.line(
                tr(&lang, "dossier-date", json!({ "date": today })),
                MARGIN,
                HEAD_MM,
            );
        }

        // Sommaire paginé (REQ-08).
        let mut toc_page = Flow::new();
        toc_page.line(tr(&lang, "dossier-toc", Value::Null), MARGIN, TITLE_MM);
        toc_page.gap(4.0);
        for (title, page) in &toc {
            row(
                &mut toc_page,
                &[
                    (title.clone(), MARGIN),
                    ((page + 1).to_string(), PAGE[0] - MARGIN - 10.0),
                ],
                HEAD_MM,
            );
        }

        // Numéros de page en pied des pages de texte.
        let footer = |page: &mut ExtraPage<'_>, n: usize| {
            page.lines.push((
                tr(
                    &lang,
                    "dossier-page",
                    json!({ "page": n + 1, "total": total }),
                ),
                PAGE[0] - MARGIN - 25.0,
                FOOTER_Y,
                2.5,
            ));
        };
        let mut cover_pages = cover_page.pages;
        cover_pages.truncate(1);
        let mut toc_pages = toc_page.pages;
        toc_pages.truncate(1);
        if cover {
            footer(&mut cover_pages[0], 0);
        }
        footer(&mut toc_pages[0], start - 1);
        let mut n = start + plans.len();
        for (_, pages) in &mut blocks {
            for page in pages.iter_mut() {
                footer(page, n);
                n += 1;
            }
        }

        let sheets: Vec<(&Sheet, String)> = plans
            .iter()
            .filter_map(|pl| {
                q.sheets
                    .iter()
                    .find(|s| s.id == pl.sheet_id)
                    .map(|s| (s, plan_title(&lang, pl)))
            })
            .collect();
        let mut pages: Vec<DocPage<'_, '_>> = Vec::new();
        if cover {
            pages.push(DocPage::Extra(&cover_pages[0]));
        }
        pages.push(DocPage::Extra(&toc_pages[0]));
        pages.extend(sheets.iter().map(|(s, c)| DocPage::Captioned(s, c)));
        for (_, block) in &blocks {
            pages.extend(block.iter().map(DocPage::Extra));
        }
        let mut bookmarks = Vec::new();
        if cover {
            bookmarks.push(Bookmark {
                title: tr(&lang, Section::Cover.key(), Value::Null),
                page: 0,
            });
        }
        bookmarks.push(Bookmark {
            title: tr(&lang, "dossier-toc", Value::Null),
            page: start - 1,
        });
        for (title, page) in plan_marks.iter().chain(
            toc.iter()
                .filter(|(t, _)| *t != tr(&lang, Section::Plans.key(), Value::Null)),
        ) {
            bookmarks.push(Bookmark {
                title: title.clone(),
                page: *page,
            });
        }
        bookmarks.sort_by_key(|b| b.page);

        let title = tr(&lang, "dossier-pdf-title", json!({ "project": p.name }));
        let options = PdfOptions {
            image_dpi: DEFAULT_IMAGE_DPI,
            pdfa: false,
            title: title.clone(),
            author: p
                .info
                .designer
                .as_ref()
                .and_then(|d| d.company_name.clone()),
            subject: title,
            language: lang.clone(),
            date: crate::pdf::date_parts(&ws.now().0),
            layers: false,
        };
        let count = sheets.len().max(1);
        let mut cancelled: Option<CommandError> = None;
        let bytes =
            crate::pdf::write_document(&q, &pages, None, &options, &bookmarks, &mut |done| {
                ws.progress((done * 90 / count) as u8, Self::SUMMARY_KEY)
                    .map_err(|e| {
                        let msg = e.code.clone();
                        cancelled = Some(e);
                        PdfError(msg)
                    })
            });
        if let Some(e) = cancelled {
            return Err(e);
        }
        let bytes = bytes.map_err(|e| write_failed(&input.path, e.0))?;
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| write_failed(&input.path, e.detail))?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(DossierOutput {
            path: input.path,
            pages: pages.len() + crate::pdf::attribution_page_count(&q, &lang),
            missing_sections: missing,
            warnings,
        })
    }
}
