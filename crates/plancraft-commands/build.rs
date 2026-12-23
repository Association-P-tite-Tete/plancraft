//! Embarque la bibliothèque d'objets (S14.4) : modèles `assets/library/models/<id>.json` et
//! vignettes `assets/library/thumbnails/<id>.svg`. La liste est générée ici, si bien qu'un objet
//! ajouté au catalogue n'a besoin d'aucune ligne de code ; chaque modèle n'est lu (analysé) qu'à
//! sa première utilisation (REQ-10).

use std::fmt::Write;
use std::path::Path;

fn files(dir: &Path, ext: &str) -> Vec<(String, String)> {
    println!("cargo:rerun-if-changed={}", dir.display());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<_> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .map(|p| {
            println!("cargo:rerun-if-changed={}", p.display());
            let id = p.file_stem().unwrap().to_string_lossy().into_owned();
            (id, p.display().to_string())
        })
        .collect();
    out.sort();
    out
}

fn table(name: &str, entries: &[(String, String)]) -> String {
    let mut out = format!("pub(crate) static {name}: &[(&str, &str)] = &[\n");
    for (id, path) in entries {
        writeln!(out, "    ({id:?}, include_str!({path:?})),").unwrap();
    }
    out.push_str("];\n");
    out
}

/// Guide utilisateur embarqué (S25.4/REQ-04) : chaque page `docs/user/<langue>/<page>.md` est
/// convertie en HTML ici (pulldown-cmark), avec son titre et son `help_id` ; les captures citées
/// sont embarquées pour un affichage hors ligne.
fn guide() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/user");
    let captures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/public");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut pages = String::from(
        "/// (langue, page, help_id, titre, HTML, texte brut, premier bloc)\npub(crate) static GUIDE: &[(&str, &str, &str, &str, &str, &str, &str)] = &[\n",
    );
    let mut images = std::collections::BTreeSet::new();
    let mut langs: Vec<_> = std::fs::read_dir(&root)
        .map(|d| {
            d.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    langs.sort();
    for dir in langs {
        let lang = dir.file_name().unwrap().to_string_lossy().into_owned();
        for (stem, path) in files(&dir, "md") {
            let text = std::fs::read_to_string(&path).unwrap();
            let (front, body) = split_front_matter(&text);
            let field = |k: &str| {
                front
                    .lines()
                    .find_map(|l| l.strip_prefix(&format!("{k}:")))
                    .map(|v| v.trim().trim_matches('"').to_owned())
                    .unwrap_or_default()
            };
            let (help_id, title) = (field("help_id"), field("title"));
            let mut html = String::new();
            let mut plain = String::new();
            // Premier bloc de texte hors titre (paragraphe ou élément de liste) : infobulles.
            let mut lead = String::new();
            let (mut in_heading, mut lead_done) = (false, false);
            let parser =
                pulldown_cmark::Parser::new_ext(body, pulldown_cmark::Options::ENABLE_TABLES)
                    .inspect(|ev| {
                        use pulldown_cmark::{Event, Tag, TagEnd};
                        match ev {
                            Event::Text(t) | Event::Code(t) => {
                                plain.push_str(t);
                                if !in_heading && !lead_done {
                                    lead.push_str(t);
                                }
                            }
                            Event::SoftBreak | Event::HardBreak => {
                                plain.push(' ');
                                if !in_heading && !lead_done {
                                    lead.push(' ');
                                }
                            }
                            Event::Start(Tag::Heading { .. }) => in_heading = true,
                            Event::End(TagEnd::Heading(_)) => {
                                in_heading = false;
                                plain.push(' ');
                            }
                            Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::TableCell) => {
                                plain.push(' ');
                                if !lead.trim().is_empty() {
                                    lead_done = true;
                                }
                            }
                            Event::Start(Tag::Image { dest_url, .. }) => {
                                images.insert(dest_url.to_string());
                            }
                            _ => {}
                        }
                    });
            pulldown_cmark::html::push_html(&mut html, parser);
            writeln!(
                pages,
                "    ({lang:?}, {stem:?}, {help_id:?}, {title:?}, {html:?}, {plain:?}, {:?}),",
                lead.trim()
            )
            .unwrap();
        }
    }
    pages.push_str("];\n/// Captures citées par le guide : (chemin du site, octets PNG).\npub(crate) static CAPTURES: &[(&str, &[u8])] = &[\n");
    for url in images {
        let file = captures.join(url.trim_start_matches('/'));
        if file.is_file() {
            println!("cargo:rerun-if-changed={}", file.display());
            writeln!(
                pages,
                "    ({url:?}, include_bytes!({:?})),",
                file.display().to_string()
            )
            .unwrap();
        }
    }
    pages.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("guide_files.rs");
    std::fs::write(dest, pages).unwrap();
}

/// En-tête YAML `---` … `---` et corps d'une page.
fn split_front_matter(text: &str) -> (&str, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return ("", text);
    };
    match rest.find("\n---\n") {
        Some(i) => (&rest[..i], &rest[i + 5..]),
        None => ("", text),
    }
}

fn main() {
    guide();
    let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/library");
    let manifest = lib.join("manifest.json");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let mut out = format!(
        "pub(crate) static MANIFEST: &str = include_str!({:?});\n",
        manifest.display().to_string()
    );
    out.push_str(&table("MODELS", &files(&lib.join("models"), "json")));
    out.push_str(&table("THUMBNAILS", &files(&lib.join("thumbnails"), "svg")));
    // Modèles réalistes (S14.23), lus par `render.realistic` : absents du navigateur, qui ne rend
    // pas ces images.
    out.push_str("#[cfg(not(target_arch = \"wasm32\"))]\n");
    out.push_str("pub(crate) static REALISTIC: &[(&str, &[u8])] = &[\n");
    for (id, path) in files(&lib.join("realistic"), "glb") {
        writeln!(out, "    ({id:?}, include_bytes!({path:?})),").unwrap();
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("library_files.rs");
    std::fs::write(dest, out).unwrap();
}
