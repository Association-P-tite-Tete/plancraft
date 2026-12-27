//! Aide-mémoire des raccourcis clavier en PDF (S25.3/REQ-08) : `keymap.cheatsheet`.
//!
//! Pages A4 : une rubrique par métier, puis une par menu et les touches fixes, avec les raccourcis
//! en vigueur. Une action sans raccourci n'y figure pas.

use plancraft_commands::keymap::{actions, display, FIXED};
use plancraft_commands::{CommandError, CommandInfo, Example, Kind, Registry, Workspace};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::pdf::{printed_width, text_document, PdfOptions, TextLine, TextPage, TEXT_PAGE};
use crate::text::Align;

/// Clavier de l'aide-mémoire : Cmd sur macOS, Ctrl ailleurs (REQ-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Mac,
    Other,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheatsheetInput {
    /// Fichier `.pdf` écrit.
    pub path: String,
    /// Langue des textes ; absente : celle de l'interface.
    #[serde(default)]
    pub language: Option<String>,
    /// Clavier montré ; absent : celui de la machine.
    #[serde(default)]
    pub platform: Option<Platform>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CheatsheetOutput {
    pub path: String,
    pub pages: usize,
}

/// `keymap.cheatsheet` : PDF des raccourcis en vigueur.
pub struct KeymapCheatsheet;
impl CommandInfo for KeymapCheatsheet {
    type Input = CheatsheetInput;
    type Output = CheatsheetOutput;
    const NAME: &'static str = "keymap.cheatsheet";
    const SUMMARY_KEY: &'static str = "keymap-cheatsheet-summary";
    const ERRORS: &'static [&'static str] = &["invalid_input", "write_failed"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"path": "raccourcis.pdf", "language": "fr", "platform": "other"}"#,
        output: r#"{"path": "raccourcis.pdf", "pages": 1}"#,
    }];
}

const MARGIN: f64 = 18.0;
const TITLE: f64 = 5.0;
const HEADING: f64 = 3.0;
const TEXT: f64 = 2.3;
/// Interligne d'un raccourci, place prise par un titre de rubrique, en mm.
const ROW: f64 = 5.4;
const SECTION: f64 = 11.0;
/// Deux colonnes, séparées de cet écart.
const GUTTER: f64 = 12.0;

/// Une rubrique : titre, puis nom et raccourci de chaque action.
type Section = (String, Vec<(String, String)>);

fn sections(reg: &Registry<Workspace>, ws: &Workspace, lang: &str, mac: bool) -> Vec<Section> {
    let t = |key: &str| plancraft_commands::i18n::translate(lang, key, &Map::new());
    let mut out: Vec<(String, Section)> = Vec::new();
    for a in actions(reg, ws) {
        let Some(shortcut) = &a.effective else {
            continue;
        };
        if out.last().is_none_or(|(g, _)| *g != a.group_key) {
            out.push((a.group_key.clone(), (t(&a.group_key), Vec::new())));
        }
        let (_, (_, rows)) = out.last_mut().expect("rubrique ouverte");
        rows.push((t(&a.label_key), display(shortcut, lang, mac)));
    }
    let mut out: Vec<Section> = out.into_iter().map(|(_, s)| s).collect();
    let fixed = FIXED
        .iter()
        .map(|(k, key)| (t(key), display(k, lang, mac)))
        .collect();
    out.push((t("keymap-fixed"), fixed));
    out
}

/// Texte raccourci à la largeur de la colonne.
fn fit(text: &str, size: f64, room: f64) -> String {
    if printed_width(text, size) <= room {
        return text.to_owned();
    }
    let mut s = text.to_owned();
    while s.pop().is_some() {
        let cut = format!("{}…", s.trim_end());
        if printed_width(&cut, size) <= room {
            return cut;
        }
    }
    s
}

fn blank() -> TextPage {
    TextPage {
        printed: true,
        ..Default::default()
    }
}

fn layout(title: &str, sections: &[Section]) -> Vec<TextPage> {
    let [w, h] = TEXT_PAGE;
    let column = (w - 2.0 * MARGIN - GUTTER) / 2.0;
    let line = |text: String, x: f64, y: f64, size: f64, align: Align| TextLine {
        text,
        at: [x, y],
        size,
        align,
    };
    let top = h - MARGIN - TITLE - 6.0;
    let mut pages = vec![blank()];
    let (mut col, mut y) = (0, top);
    for (heading, rows) in sections {
        // Une rubrique ne se coupe que si elle dépasse une colonne : jamais de titre seul en bas.
        let need = SECTION + ROW * rows.len() as f64;
        let mut open = false;
        for (i, (name, shortcut)) in rows.iter().enumerate() {
            let needed = if i == 0 { need.min(top - MARGIN) } else { ROW };
            if y - needed < MARGIN {
                (col, y, open) = (col + 1, top, false);
                if col == 2 {
                    pages.push(blank());
                    col = 0;
                }
            }
            let page = pages.last_mut().expect("page ouverte");
            let x = MARGIN + col as f64 * (column + GUTTER);
            if !open {
                open = true;
                y -= SECTION - ROW;
                page.lines
                    .push(line(heading.clone(), x, y, HEADING, Align::Left));
                page.rules.push([[x, y - 1.6], [x + column, y - 1.6]]);
                y -= ROW + 0.6;
            }
            let key_width = printed_width(shortcut, TEXT);
            let name = fit(name, TEXT, column - key_width - 3.0);
            page.lines.push(line(name, x, y, TEXT, Align::Left));
            page.lines
                .push(line(shortcut.clone(), x + column, y, TEXT, Align::Right));
            y -= ROW;
        }
    }
    for page in &mut pages {
        let at = h - MARGIN - TITLE;
        page.lines
            .insert(0, line(title.to_owned(), MARGIN, at, TITLE, Align::Left));
    }
    pages
}

fn cheatsheet(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
) -> Result<Value, CommandError> {
    let invalid = |field: &str, detail: String| {
        CommandError::new("invalid_input")
            .param("command", KeymapCheatsheet::NAME)
            .param("field", field)
            .param("detail", detail)
            .at(field)
    };
    let input: CheatsheetInput =
        serde_json::from_value(input).map_err(|e| invalid("/", e.to_string()))?;
    let lang = match input.language {
        Some(l) if plancraft_commands::language::available().contains(&l) => l,
        Some(l) => return Err(invalid("/language", l)),
        None => plancraft_commands::language::current(ws),
    };
    let mac = match input.platform {
        Some(p) => p == Platform::Mac,
        None => cfg!(target_os = "macos"),
    };
    let title = plancraft_commands::i18n::translate(&lang, "keymap-cheatsheet-title", &Map::new());
    let pages = layout(&title, &sections(reg, ws, &lang, mac));
    let failed = |detail: String| {
        CommandError::new("write_failed")
            .param("path", input.path.clone())
            .param("detail", detail)
    };
    let options = PdfOptions {
        image_dpi: crate::pdf::DEFAULT_IMAGE_DPI,
        pdfa: false,
        title: title.clone(),
        author: None,
        subject: title,
        language: lang,
        date: crate::pdf::date_parts(&ws.now().0),
        layers: false,
    };
    let bytes = text_document(&options, &pages).map_err(|e| failed(e.0))?;
    ws.env()
        .write_file_atomic(&input.path, &bytes)
        .map_err(|e| failed(e.detail))?;
    let out = CheatsheetOutput {
        pages: pages.len(),
        path: input.path,
    };
    Ok(serde_json::to_value(out).expect("sortie sérialisable"))
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<KeymapCheatsheet>(Kind::Read, cheatsheet)
}
