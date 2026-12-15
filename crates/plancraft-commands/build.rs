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

fn main() {
    let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/library");
    let manifest = lib.join("manifest.json");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let mut out = format!(
        "pub(crate) static MANIFEST: &str = include_str!({:?});\n",
        manifest.display().to_string()
    );
    out.push_str(&table("MODELS", &files(&lib.join("models"), "json")));
    out.push_str(&table("THUMBNAILS", &files(&lib.join("thumbnails"), "svg")));
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("library_files.rs");
    std::fs::write(dest, out).unwrap();
}
