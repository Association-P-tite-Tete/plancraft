//! Aide contextuelle (S25.4) : le guide utilisateur (S25.5) est embarqué, converti en HTML à la
//! construction (`build.rs`), et servi par deux commandes de lecture, `help.topic` et
//! `help.search`, utilisables aussi par un agent (INV-1). Les outils et les panneaux sont reliés
//! à une page par son `help_id` (tables [`tool_help_id`] et [`PANEL_HELP`]).

use std::collections::BTreeMap;

use base64::Engine as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::tools::{ToolSpec, TOOLS};
use crate::{CommandError, CommandInfo, Example, Query, Registry, Workspace};

include!(concat!(env!("OUT_DIR"), "/guide_files.rs"));

/// Adresse du guide publié en ligne (REQ-08).
pub const ONLINE: &str = "https://plancraft.ptitetete.org";

/// Langue des pages quand la langue demandée n'a pas la page (REQ-03).
pub const FALLBACK_LANG: &str = "fr";

/// Page d'aide des zones fixes de la fenêtre (REQ-05). Les panneaux déclarés de S24.2
/// (`data/ui/panels.json`) portent la leur dans leur déclaration (`help_id`).
pub const PANEL_HELP: &[(&str, &str)] = &[
    ("toolbar", "guide.start"),
    ("rail", "guide.start"),
    ("side", "guide.walls"),
    ("status", "guide.start"),
    ("compare", "guide.export"),
];

/// Page d'aide d'un panneau : zone fixe, sinon panneau déclaré.
pub fn panel_help_id(panel: &str) -> Option<&str> {
    PANEL_HELP
        .iter()
        .find(|(p, _)| *p == panel)
        .map(|(_, h)| *h)
        .or_else(|| {
            crate::ui_layout::declared()
                .iter()
                .find(|p| p.id == panel)
                .map(|p| p.help_id.as_str())
        })
}

/// Page d'aide d'un outil : celle de son métier, sauf exceptions (REQ-05).
pub fn tool_help_id(t: &ToolSpec) -> &'static str {
    help_id_of(t.id, t.trade)
}

/// Page d'aide de l'outil `id` du métier `trade`.
pub fn help_id_of(id: &str, trade: &str) -> &'static str {
    match id {
        "lining" | "slab" | "shaft" | "dropceiling" | "boxing" | "stair" | "railing" => {
            "guide.structure"
        }
        "roof" => "guide.roof",
        "renovation-demolish" | "defect-add" => "guide.renovation",
        "section" | "elevation" => "guide.views",
        "text" => "guide.dimensions",
        _ => match trade {
            "structure" => "guide.walls",
            "openings" => "guide.openings",
            "rooms" => "guide.rooms",
            "electricity" => "guide.electrical",
            "water" => "guide.plumbing",
            "hvac" => "guide.hvac",
            "kitchen_bath" => "guide.kitchen",
            "roof" => "guide.roof",
            "dimensions" => "guide.dimensions",
            "layout" => "guide.sheets",
            "site" => "guide.site",
            _ => "guide.index",
        },
    }
}

/// Page embarquée.
#[derive(Debug, Clone, Copy)]
pub struct Page {
    pub lang: &'static str,
    /// Nom du fichier, sans `.md` (`murs`).
    pub stem: &'static str,
    pub help_id: &'static str,
    pub title: &'static str,
    /// HTML, balises `{{t:clé}}` non remplacées.
    html: &'static str,
    /// Texte brut, pour la recherche.
    text: &'static str,
    /// Premier bloc de texte hors titre.
    lead: &'static str,
}

/// Pages embarquées, dans l'ordre des fichiers.
pub fn pages() -> impl Iterator<Item = Page> {
    GUIDE
        .iter()
        .map(|&(lang, stem, help_id, title, html, text, lead)| Page {
            lang,
            stem,
            help_id,
            title,
            html,
            text,
            lead,
        })
}

/// Page `help_id` dans `lang`, sinon en français.
pub fn page(help_id: &str, lang: &str) -> Option<Page> {
    let find = |l: &str| pages().find(|p| p.help_id == help_id && p.lang == l);
    find(lang).or_else(|| find(FALLBACK_LANG))
}

/// Langue servie : celle demandée si le guide l'a, sinon le français.
fn language(lang: Option<&str>) -> &str {
    let l = lang.unwrap_or(FALLBACK_LANG);
    let l = l.split(['-', '_']).next().unwrap_or(l);
    if pages().any(|p| p.lang == l) {
        pages()
            .find(|p| p.lang == l)
            .map(|p| p.lang)
            .unwrap_or(FALLBACK_LANG)
    } else {
        FALLBACK_LANG
    }
}

/// `help_id` désigné par `id` : `tool:<outil>`, `panel:<panneau>`, `command:<commande>`, un
/// `help_id` du guide (`guide.walls`) ou le nom d'une page (`murs`).
pub fn resolve(id: &str) -> Option<&'static str> {
    if let Some(tool) = id.strip_prefix("tool:") {
        return TOOLS.iter().find(|t| t.id == tool).map(tool_help_id);
    }
    if let Some(panel) = id.strip_prefix("panel:") {
        let h = panel_help_id(panel)?;
        return pages().find(|p| p.help_id == h).map(|p| p.help_id);
    }
    if let Some(command) = id.strip_prefix("command:") {
        // Première page, dans l'ordre du sommaire, qui cite la commande.
        return order(FALLBACK_LANG)
            .into_iter()
            .find(|p| words_raw(p.text).any(|w| w == command))
            .map(|p| p.help_id);
    }
    pages()
        .find(|p| p.help_id == id || p.stem == id)
        .map(|p| p.help_id)
}

/// Pages d'une langue dans l'ordre du sommaire (`index` puis `docs/user/sommaire.yaml`).
fn order(lang: &str) -> Vec<Page> {
    let toc = include_str!("../../../docs/user/sommaire.yaml");
    let stems: Vec<&str> = std::iter::once("index")
        .chain(toc.lines().filter_map(|l| l.trim().strip_prefix("- ")))
        .collect();
    let mut v: Vec<Page> = pages().filter(|p| p.lang == lang).collect();
    v.sort_by_key(|p| {
        stems
            .iter()
            .position(|s| *s == p.stem)
            .unwrap_or(usize::MAX)
    });
    v
}

/// Adresse de la page dans le guide en ligne (REQ-08).
pub fn url(p: &Page) -> String {
    let prefix = if p.lang == FALLBACK_LANG {
        String::new()
    } else {
        format!("/{}", p.lang)
    };
    if p.stem == "index" {
        format!("{ONLINE}{prefix}/guide/")
    } else {
        format!("{ONLINE}{prefix}/guide/{}/", p.stem)
    }
}

/// HTML affiché : libellés `{{t:clé}}` traduits, liens entre pages en `help:<help_id>`, captures
/// en données intégrées (hors ligne, REQ-04), lien vers la page en ligne (REQ-08). Aucun script :
/// la page s'affiche sous une politique de sécurité stricte.
pub fn render(p: &Page, lang: &str) -> String {
    let mut html = String::new();
    let mut rest = p.html;
    // Libellés traduits puis échappés (HTML).
    while let Some(i) = rest.find("{{t:") {
        html.push_str(&rest[..i]);
        let after = &rest[i + 4..];
        let Some(j) = after.find("}}") else {
            break;
        };
        html.push_str(&escape(&crate::i18n::translate(
            lang,
            &after[..j],
            &Default::default(),
        )));
        rest = &after[j + 2..];
    }
    html.push_str(rest);
    for q in pages().filter(|q| q.lang == p.lang) {
        html = html.replace(
            &format!("href=\"{}.md\"", q.stem),
            &format!("href=\"help:{}\"", q.help_id),
        );
        // Lien vers un paragraphe de la page.
        html = html.replace(
            &format!("href=\"{}.md#", q.stem),
            &format!("href=\"help:{}#", q.help_id),
        );
    }
    for (path, bytes) in CAPTURES {
        if html.contains(path) {
            let data = format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            );
            html = html.replace(&format!("src=\"{path}\""), &format!("src=\"{data}\""));
        }
    }
    let label = crate::i18n::translate(lang, "help-online", &Default::default());
    html.push_str(&format!(
        "<p class=\"help-online\"><a href=\"{}\">{}</a></p>\n",
        url(p),
        escape(&label)
    ));
    html
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Libellés `{{t:clé}}` d'un texte, traduits.
fn translate_tags(text: &str, lang: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("{{t:") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 4..];
        let Some(j) = after.find("}}") else {
            break;
        };
        out.push_str(&crate::i18n::translate(
            lang,
            &after[..j],
            &Default::default(),
        ));
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    out
}

/// Première phrase de la page d'aide d'un outil, libellés traduits (infobulle, REQ-09).
pub fn tool_summary(t: &ToolSpec, lang: &str) -> Option<String> {
    summary_of(t.id, t.trade, lang)
}

/// Première phrase de l'aide de l'outil `id` du métier `trade`.
pub fn summary_of(id: &str, trade: &str, lang: &str) -> Option<String> {
    // Pinceau et Pipette (S24.14) : leur page commence par la détection des pièces.
    let own = match id {
        "brush" => Some("material-brush-help"),
        "eyedropper" => Some("material-eyedropper-help"),
        _ => None,
    };
    if let Some(key) = own {
        return Some(crate::i18n::translate(lang, key, &Default::default()));
    }
    let p = page(help_id_of(id, trade), lang)?;
    let text = translate_tags(p.lead, lang)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let end = text.find(". ").map_or(text.len(), |i| i + 1);
    Some(text[..end].to_owned())
}

// --- Recherche ---------------------------------------------------------------------------------

/// Mots d'un texte, tels quels (noms de commandes compris).
fn words_raw(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_'))
        .map(|w| w.trim_matches('.'))
        .filter(|w| !w.is_empty())
}

/// Mot normalisé : minuscules, sans accents.
fn fold(w: &str) -> String {
    w.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Un mot cherché correspond à un mot du texte s'il en est le début (« cote » trouve « cotes »).
fn matches(word: &str, query: &str) -> bool {
    word.starts_with(query)
}

/// Score d'une page : occurrences des mots cherchés, titre compté trois fois.
fn score(p: &Page, text: &str, terms: &[String]) -> u32 {
    let count = |text: &str| -> u32 {
        words_raw(text)
            .map(fold)
            .filter(|w| terms.iter().any(|t| matches(w, t)))
            .count() as u32
    };
    3 * count(p.title) + count(text)
}

/// Extrait autour de la première occurrence, environ 160 caractères.
fn excerpt(text: &str, terms: &[String]) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let hit = words
        .iter()
        .position(|w| {
            words_raw(w)
                .map(fold)
                .any(|w| terms.iter().any(|t| matches(&w, t)))
        })
        .unwrap_or(0);
    let from = hit.saturating_sub(8);
    let mut out = String::new();
    if from > 0 {
        out.push('…');
    }
    for w in &words[from..] {
        if out.chars().count() > 160 {
            out.push('…');
            break;
        }
        if !out.is_empty() && !out.ends_with('…') {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

// --- Commandes ---------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TopicInput {
    /// `tool:<outil>`, `panel:<panneau>`, `command:<commande>`, `help_id` du guide ou nom de
    /// page.
    pub id: String,
    /// Langue de l'interface (`fr`, `en`) ; page absente dans cette langue : français.
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct TopicOutput {
    pub help_id: String,
    pub title: String,
    /// Page en HTML, sans script, captures intégrées.
    pub html: String,
    /// Même page dans le guide en ligne.
    pub url: String,
    /// Langue de la page renvoyée.
    pub language: String,
}

pub struct HelpTopic;
impl CommandInfo for HelpTopic {
    type Input = TopicInput;
    type Output = TopicOutput;
    const NAME: &'static str = "help.topic";
    const SUMMARY_KEY: &'static str = "help-topic-summary";
    const ERRORS: &'static [&'static str] = &["help_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"id": "guide.index"}"#,
        output: r##"{"help_id": "guide.index", "html": "<p>Vous débutez ? Commencez par <a href=\"help:guide.first_plan\">votre premier plan</a>, pas à pas.</p>\n<p>Le guide suit les tâches d'un projet, de la création à l'export. Chaque page cite les commandes utilisées : elles sont aussi accessibles en ligne de commande et à un assistant IA.</p>\n<ol>\n<li><a href=\"help:guide.start\">Démarrer</a></li>\n<li><a href=\"help:guide.first_plan\">Votre premier plan</a></li>\n<li><a href=\"help:guide.walls\">Tracer des murs</a></li>\n<li><a href=\"help:guide.openings\">Portes et fenêtres</a></li>\n<li><a href=\"help:guide.rooms\">Pièces et surfaces</a></li>\n<li><a href=\"help:guide.dimensions\">Coter le plan</a></li>\n<li><a href=\"help:guide.levels\">Niveaux</a></li>\n<li><a href=\"help:guide.structure\">Dalles, escaliers et doublages</a></li>\n<li><a href=\"help:guide.roof\">Toiture</a></li>\n<li><a href=\"help:guide.renovation\">Rénovation et état des lieux</a></li>\n<li><a href=\"help:guide.electrical\">Électricité</a></li>\n<li><a href=\"help:guide.plumbing\">Plomberie</a></li>\n<li><a href=\"help:guide.hvac\">Chauffage et ventilation</a></li>\n<li><a href=\"help:guide.kitchen\">Cuisine</a></li>\n<li><a href=\"help:guide.library\">Meubles et objets</a></li>\n<li><a href=\"help:guide.views\">Coupes, façades et 3D</a></li>\n<li><a href=\"help:guide.sheets\">Mettre en page</a></li>\n<li><a href=\"help:guide.export\">Imprimer et exporter</a></li>\n<li><a href=\"help:guide.review\">Partager pour revue</a></li>\n<li><a href=\"help:guide.import\">Partir d'un plan existant</a></li>\n<li><a href=\"help:guide.takeoff\">Métrés et estimation</a></li>\n<li><a href=\"help:guide.checks\">Conformité</a></li>\n<li><a href=\"help:guide.dossier\">Dossier acquéreur et diagnostics</a></li>\n<li><a href=\"help:guide.assistant\">Assistant IA</a></li>\n<li><a href=\"help:guide.site\">Terrain et ensoleillement</a></li>\n<li><a href=\"help:guide.versions\">Navigateur ou application de bureau</a></li>\n<li><a href=\"help:guide.shortcuts\">Raccourcis clavier et souris</a></li>\n<li><a href=\"help:guide.troubleshooting\">Résoudre un problème</a></li>\n</ol>\n<p class=\"help-online\"><a href=\"https://plancraft.ptitetete.org/guide/\">Lire cette page en ligne</a></p>\n", "language": "fr", "title": "Guide utilisateur", "url": "https://plancraft.ptitetete.org/guide/"}"##,
    }];
}

impl Query<Workspace> for HelpTopic {
    fn run(&self, input: TopicInput, _: &Workspace) -> Result<TopicOutput, CommandError> {
        let not_found = || {
            CommandError::new("help_not_found")
                .param("id", input.id.clone())
                .at("/id")
        };
        let help_id = resolve(&input.id).ok_or_else(not_found)?;
        topic(help_id, input.language.as_deref()).ok_or_else(not_found)
    }
}

/// Page `help_id` rendue dans la langue demandée, sinon en français.
fn topic(help_id: &str, language_tag: Option<&str>) -> Option<TopicOutput> {
    let lang = language(language_tag);
    let p = page(help_id, lang)?;
    Some(TopicOutput {
        help_id: p.help_id.to_owned(),
        title: p.title.to_owned(),
        html: render(&p, lang),
        url: url(&p),
        language: p.lang.to_owned(),
    })
}

// --- help.context -----------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ContextInput {
    /// Panneau qui a le focus (identifiant déclaré ou zone fixe), s'il y en a un.
    #[serde(default)]
    pub panel: Option<String>,
    /// Langue de l'interface (`fr` par défaut).
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ContextOutput {
    /// Sujet retenu : `tool:<outil>`, `panel:<panneau>` ou `guide.index`.
    pub topic: String,
    #[serde(flatten)]
    pub page: TopicOutput,
}

/// `help.context` (REQ-02, F1) : aide de l'outil actif, sinon du panneau qui a le focus, sinon
/// le sommaire.
pub struct HelpContext;
impl CommandInfo for HelpContext {
    type Input = ContextInput;
    type Output = ContextOutput;
    const NAME: &'static str = "help.context";
    const SUMMARY_KEY: &'static str = "help-context-summary";
    const ERRORS: &'static [&'static str] = &["help_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"panel": "help"}"#,
        output: r##"{"help_id": "guide.index", "html": "<p>Vous débutez ? Commencez par <a href=\"help:guide.first_plan\">votre premier plan</a>, pas à pas.</p>\n<p>Le guide suit les tâches d'un projet, de la création à l'export. Chaque page cite les commandes utilisées : elles sont aussi accessibles en ligne de commande et à un assistant IA.</p>\n<ol>\n<li><a href=\"help:guide.start\">Démarrer</a></li>\n<li><a href=\"help:guide.first_plan\">Votre premier plan</a></li>\n<li><a href=\"help:guide.walls\">Tracer des murs</a></li>\n<li><a href=\"help:guide.openings\">Portes et fenêtres</a></li>\n<li><a href=\"help:guide.rooms\">Pièces et surfaces</a></li>\n<li><a href=\"help:guide.dimensions\">Coter le plan</a></li>\n<li><a href=\"help:guide.levels\">Niveaux</a></li>\n<li><a href=\"help:guide.structure\">Dalles, escaliers et doublages</a></li>\n<li><a href=\"help:guide.roof\">Toiture</a></li>\n<li><a href=\"help:guide.renovation\">Rénovation et état des lieux</a></li>\n<li><a href=\"help:guide.electrical\">Électricité</a></li>\n<li><a href=\"help:guide.plumbing\">Plomberie</a></li>\n<li><a href=\"help:guide.hvac\">Chauffage et ventilation</a></li>\n<li><a href=\"help:guide.kitchen\">Cuisine</a></li>\n<li><a href=\"help:guide.library\">Meubles et objets</a></li>\n<li><a href=\"help:guide.views\">Coupes, façades et 3D</a></li>\n<li><a href=\"help:guide.sheets\">Mettre en page</a></li>\n<li><a href=\"help:guide.export\">Imprimer et exporter</a></li>\n<li><a href=\"help:guide.review\">Partager pour revue</a></li>\n<li><a href=\"help:guide.import\">Partir d'un plan existant</a></li>\n<li><a href=\"help:guide.takeoff\">Métrés et estimation</a></li>\n<li><a href=\"help:guide.checks\">Conformité</a></li>\n<li><a href=\"help:guide.dossier\">Dossier acquéreur et diagnostics</a></li>\n<li><a href=\"help:guide.assistant\">Assistant IA</a></li>\n<li><a href=\"help:guide.site\">Terrain et ensoleillement</a></li>\n<li><a href=\"help:guide.versions\">Navigateur ou application de bureau</a></li>\n<li><a href=\"help:guide.shortcuts\">Raccourcis clavier et souris</a></li>\n<li><a href=\"help:guide.troubleshooting\">Résoudre un problème</a></li>\n</ol>\n<p class=\"help-online\"><a href=\"https://plancraft.ptitetete.org/guide/\">Lire cette page en ligne</a></p>\n", "language": "fr", "title": "Guide utilisateur", "topic": "panel:help", "url": "https://plancraft.ptitetete.org/guide/"}"##,
    }];
}

/// Sujet de l'aide contextuelle : outil actif (hors sélection), panneau, sommaire.
pub fn context_topic(ws: &Workspace, panel: Option<&str>) -> String {
    if let Some(t) = ws
        .active_tool
        .as_ref()
        .filter(|t| t.tool != crate::active_tool::SELECT)
    {
        if resolve(&format!("tool:{}", t.tool)).is_some() {
            return format!("tool:{}", t.tool);
        }
    }
    if let Some(p) = panel.filter(|p| resolve(&format!("panel:{p}")).is_some()) {
        return format!("panel:{p}");
    }
    INDEX.to_owned()
}

/// Page d'accueil du guide (sommaire).
pub const INDEX: &str = "guide.index";

impl Query<Workspace> for HelpContext {
    fn run(&self, input: ContextInput, ws: &Workspace) -> Result<ContextOutput, CommandError> {
        let topic_id = context_topic(ws, input.panel.as_deref());
        let help_id = resolve(&topic_id).unwrap_or(INDEX);
        let page = topic(help_id, input.language.as_deref()).ok_or_else(|| {
            CommandError::new("help_not_found")
                .param("id", topic_id.clone())
                .at("/panel")
        })?;
        Ok(ContextOutput {
            topic: topic_id,
            page,
        })
    }
}

fn default_limit() -> u32 {
    10
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    /// Mots cherchés (accents et majuscules indifférents, début de mot).
    pub text: String,
    /// Langue des pages ; absente du guide : français.
    #[serde(default)]
    pub language: Option<String>,
    /// Nombre de pages renvoyées au plus (1 à 20, 10 par défaut).
    #[serde(default = "default_limit")]
    #[schemars(range(min = 1, max = 20))]
    pub limit: u32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SearchResult {
    pub help_id: String,
    pub title: String,
    pub excerpt: String,
    /// Occurrences pondérées (titre × 3).
    pub score: u32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SearchOutput {
    /// Pages classées par score décroissant, puis dans l'ordre du sommaire.
    pub results: Vec<SearchResult>,
}

pub struct HelpSearch;
impl CommandInfo for HelpSearch {
    type Input = SearchInput;
    type Output = SearchOutput;
    const NAME: &'static str = "help.search";
    const SUMMARY_KEY: &'static str = "help-search-summary";
    const ERRORS: &'static [&'static str] = &[];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"text": "niveau", "limit": 1}"#,
        output: r##"{"results": [{"excerpt": "…sous-sol et les combles s'ajoutent dans le panneau Niveaux et calques. Ajouter un niveau Ouvrez le panneau Niveaux et calques : bouton + à droite, ou menu Panneaux.…", "help_id": "guide.levels", "score": 16, "title": "Niveaux"}]}"##,
    }];
}

impl Query<Workspace> for HelpSearch {
    fn run(&self, input: SearchInput, _: &Workspace) -> Result<SearchOutput, CommandError> {
        if !(1..=20).contains(&input.limit) {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("field", "/limit")
                .param("detail", "limit_out_of_range")
                .at("/limit"));
        }
        let terms: Vec<String> = words_raw(&input.text).map(fold).collect();
        if terms.is_empty() {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("field", "/text")
                .param("detail", "empty_text")
                .at("/text"));
        }
        let lang = language(input.language.as_deref());
        // Texte tel qu'il s'affiche : libellés de l'interface traduits.
        let mut scored: Vec<(u32, usize, Page, String)> = order(lang)
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                let text = translate_tags(p.text, lang);
                (score(&p, &text, &terms), i, p, text)
            })
            .filter(|(s, ..)| *s > 0)
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        Ok(SearchOutput {
            results: scored
                .into_iter()
                .take(input.limit as usize)
                .map(|(score, _, p, text)| SearchResult {
                    help_id: p.help_id.to_owned(),
                    title: p.title.to_owned(),
                    excerpt: excerpt(&text, &terms),
                    score,
                })
                .collect(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(HelpTopic)?;
    reg.register_query(HelpSearch)?;
    reg.register_query(HelpContext)
}

/// `help_id` des pages, par langue (contrôle de correspondance, REQ-05).
pub fn help_ids() -> BTreeMap<&'static str, Vec<&'static str>> {
    let mut m: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for p in pages() {
        m.entry(p.lang).or_default().push(p.help_id);
    }
    m
}
