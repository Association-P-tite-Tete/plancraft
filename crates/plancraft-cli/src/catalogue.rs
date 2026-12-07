//! Catalogue des commandes généré depuis le registre (S02.5) : `docs/commands.md`, un schéma JSON
//! par commande dans `docs/commands/`, exemples exécutés et vérifiés.
//!
//! Sortie déterministe : commandes triées par nom, fins de ligne `\n`, exemples exécutés avec une
//! horloge et un aléa fixes.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{i18n, CommandError, Env, Origin, Registry, Workspace};
use serde_json::{json, Map, Value};

/// Langue de référence du catalogue (REQ-07).
pub const LANG: &str = "fr";
/// Fichier des textes tenus à la main, dans le dossier de documentation.
pub const NOTES_FILE: &str = "commands-notes.md";
/// Catalogue généré, dans le dossier de documentation.
pub const CATALOGUE_FILE: &str = "commands.md";
/// Dossier des schémas, dans le dossier de documentation.
pub const SCHEMA_DIR: &str = "commands";
/// Fichier `.plancraft` montré dans les exemples d'appel.
pub const EXAMPLE_PROJECT: &str = "maison.plancraft";
/// Document ouvert pour les exemples.
pub const EXAMPLE_DOC: &str = "doc-1";

/// Environnement des exemples : instant et aléa fixes, pour des sorties toujours identiques.
pub struct ExampleEnv(AtomicU64);

impl Default for ExampleEnv {
    fn default() -> Self {
        Self(AtomicU64::new(1))
    }
}

impl Env for ExampleEnv {
    fn now_millis(&self) -> i64 {
        // 2026-12-07 08:00:00 UTC.
        1_796_630_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
}

/// Exécute un exemple sur un espace de travail neuf, avec l'origine `cli`. Une entrée qui vise
/// le document `doc-1` le trouve ouvert : projet « Maison » créé par `project.new`.
pub fn run_example(
    reg: &Registry<Workspace>,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut ws = Workspace::new(Arc::new(ExampleEnv::default()));
    ws.autosave.enabled = false;
    if input.get("doc").is_some() {
        reg.execute_from(
            "project.new",
            json!({ "name": "Maison" }),
            &mut ws,
            Origin::Cli,
        )?;
    }
    reg.execute_from(name, input.clone(), &mut ws, Origin::Cli)
        .map(|o| o.output)
}

/// Textes tenus à la main : début du catalogue, introduction des domaines, remarques.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Notes {
    pub header: String,
    /// Préfixe → (titre, introduction).
    pub domains: BTreeMap<String, (String, String)>,
    /// Commande → remarques.
    pub commands: BTreeMap<String, String>,
}

impl Notes {
    /// Lit le format de `docs/commands-notes.md` : `# En-tête`, `# Domaine <préfixe> : <titre>`,
    /// `## <commande>`. Un commentaire HTML en tête est ignoré.
    pub fn parse(text: &str) -> Self {
        enum At {
            None,
            Header,
            Domain(String),
            Command(String),
        }
        let mut notes = Notes::default();
        let mut at = At::None;
        let mut buf: Vec<&str> = Vec::new();
        let flush = |at: &At, buf: &mut Vec<&str>, notes: &mut Notes| {
            let text = buf.join("\n").trim().to_owned();
            buf.clear();
            match at {
                At::None => {}
                At::Header => notes.header = text,
                At::Domain(p) => {
                    if let Some(d) = notes.domains.get_mut(p) {
                        d.1 = text;
                    }
                }
                At::Command(c) => {
                    notes.commands.insert(c.clone(), text);
                }
            }
        };
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            let in_section = !matches!(at, At::None | At::Header);
            if line == "# En-tête" {
                flush(&at, &mut buf, &mut notes);
                at = At::Header;
            } else if let Some(rest) = line.strip_prefix("# Domaine ") {
                flush(&at, &mut buf, &mut notes);
                let (prefix, title) = rest.split_once(" : ").unwrap_or((rest, rest));
                let prefix = prefix.trim().to_owned();
                notes
                    .domains
                    .insert(prefix.clone(), (title.trim().to_owned(), String::new()));
                at = At::Domain(prefix);
            } else if let (true, Some(name)) = (in_section, line.strip_prefix("## ")) {
                flush(&at, &mut buf, &mut notes);
                at = At::Command(name.trim().to_owned());
            } else if !matches!(at, At::None) {
                buf.push(line);
            }
        }
        flush(&at, &mut buf, &mut notes);
        notes
    }
}

/// Résultat de la génération : catalogue Markdown et schémas par nom de fichier.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub markdown: String,
    pub schemas: BTreeMap<String, String>,
}

/// Description d'une commande, lue par `command.describe`.
fn describe(reg: &Registry<Workspace>, name: &str) -> Value {
    let mut ws = Workspace::new(Arc::new(ExampleEnv::default()));
    reg.execute("command.describe", json!({ "name": name }), &mut ws)
        .expect("commande listée")
        .output
}

/// Noms de toutes les commandes, triés.
fn names(reg: &Registry<Workspace>) -> Vec<String> {
    let mut names: Vec<String> = reg.names().iter().map(|n| (*n).to_owned()).collect();
    names.sort();
    names
}

/// Domaine d'une commande : son premier segment.
pub fn domain(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

/// Génère le catalogue et les schémas (REQ-01 à REQ-04, REQ-06, REQ-07).
pub fn generate(reg: &Registry<Workspace>, notes: &Notes) -> Generated {
    let mut by_domain: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut schemas = BTreeMap::new();
    for name in names(reg) {
        let d = describe(reg, &name);
        let schema = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": name,
            "description": summary(&d),
            "kind": d["kind"],
            "errors": d["errors"],
            "input": d["input_schema"],
            "output": d["output_schema"],
        });
        schemas.insert(
            format!("{name}.schema.json"),
            serde_json::to_string_pretty(&schema).expect("schéma sérialisable") + "\n",
        );
        by_domain
            .entry(domain(&name).to_owned())
            .or_default()
            .push(d);
    }

    let mut md = String::from("# Catalogue des commandes\n\n");
    md.push_str("<!-- Fichier généré par `plancraft-cli docs commands` : ne pas modifier à la main. -->\n\n");
    if !notes.header.is_empty() {
        md.push_str(&notes.header);
        md.push_str("\n\n");
    }
    md.push_str("## Domaines\n\n| Domaine | Commandes |\n| --- | --- |\n");
    for (prefix, cmds) in &by_domain {
        let list: Vec<String> = cmds
            .iter()
            .map(|c| format!("[`{0}`](#{1})", s(&c["name"]), anchor(s(&c["name"]))))
            .collect();
        md.push_str(&format!(
            "| {} (`{prefix}.*`) | {} |\n",
            domain_title(notes, prefix),
            list.join(", ")
        ));
    }
    for (prefix, cmds) in &by_domain {
        md.push_str(&format!(
            "\n## {} (`{prefix}.*`)\n\n",
            domain_title(notes, prefix)
        ));
        if let Some((_, intro)) = notes.domains.get(prefix).filter(|d| !d.1.is_empty()) {
            md.push_str(intro);
            md.push_str("\n\n");
        }
        md.push_str("| Commande | Nature | Résumé |\n| --- | --- | --- |\n");
        for c in cmds {
            md.push_str(&format!(
                "| `{}` | {} | {} |\n",
                s(&c["name"]),
                s(&c["kind"]),
                cell(&summary(c))
            ));
        }
        for c in cmds {
            md.push('\n');
            md.push_str(&command_section(c, notes));
        }
    }
    Generated {
        markdown: md,
        schemas,
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// Ancre Markdown du titre `### `name`` (forme GitHub : points retirés).
fn anchor(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

fn domain_title(notes: &Notes, prefix: &str) -> String {
    notes
        .domains
        .get(prefix)
        .map(|d| d.0.clone())
        .unwrap_or_else(|| {
            let mut c = prefix.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
}

fn summary(d: &Value) -> String {
    i18n::translate(LANG, s(&d["summary_key"]), &Map::new())
}

/// Texte d'une cellule de tableau : une ligne, barres échappées.
fn cell(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

fn command_section(d: &Value, notes: &Notes) -> String {
    let name = s(&d["name"]);
    let mut out = format!("### `{name}`\n\n");
    out.push_str(&format!("**{}** : {}\n\n", s(&d["kind"]), summary(d)));
    if let Some(n) = notes.commands.get(name).filter(|n| !n.is_empty()) {
        out.push_str(n);
        out.push_str("\n\n");
    }
    out.push_str("Entrée :\n\n");
    out.push_str(&fields(&d["input_schema"]));
    out.push_str("\nSortie :\n\n");
    out.push_str(&fields(&d["output_schema"]));
    let errors: Vec<String> = d["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| format!("`{}`", s(e)))
        .collect();
    out.push_str(&format!("\nErreurs : {}.\n", errors.join(", ")));
    for x in d["examples"].as_array().into_iter().flatten() {
        out.push_str(&example(name, d, x));
    }
    out.push_str(&format!(
        "\nSchéma : [`{SCHEMA_DIR}/{name}.schema.json`]({SCHEMA_DIR}/{name}.schema.json)\n"
    ));
    out
}

fn example(name: &str, d: &Value, x: &Value) -> String {
    let mut input = x["input"].clone();
    let takes_doc = d["input_schema"]["properties"].get("doc").is_some();
    let mut project = String::new();
    if takes_doc {
        if let Some(obj) = input.as_object_mut() {
            if obj.get("doc") == Some(&Value::from(EXAMPLE_DOC)) {
                obj.remove("doc");
                project = format!(" --project {EXAMPLE_PROJECT}");
            }
        }
    }
    let input = serde_json::to_string(&input).expect("JSON");
    let output = serde_json::to_string_pretty(&x["output"]).expect("JSON");
    format!(
        "\nExemple :\n\n```sh\nplancraft-cli run{project} --command {name} '{input}'\n```\n\n\
         Sortie de la commande :\n\n```json\n{output}\n```\n"
    )
}

/// Tableau des champs d'un schéma d'objet.
fn fields(schema: &Value) -> String {
    let props = match schema["properties"].as_object() {
        Some(p) if !p.is_empty() => p,
        _ => return "Aucun champ.\n".to_owned(),
    };
    let required: Vec<&str> = schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut out =
        String::from("| Champ | Type | Obligatoire | Description |\n| --- | --- | --- | --- |\n");
    for (k, v) in props {
        out.push_str(&format!(
            "| `{k}` | {} | {} | {} |\n",
            cell(&type_of(v, schema)),
            if required.contains(&k.as_str()) {
                "oui"
            } else {
                "non"
            },
            cell(v["description"].as_str().unwrap_or("")),
        ));
    }
    out
}

/// Définition visée par un `$ref` local (`#/$defs/Nom`).
fn resolve<'a>(r: &str, root: &'a Value) -> Option<(&'a str, &'a Value)> {
    let name = r.strip_prefix("#/$defs/")?;
    let (k, v) = root["$defs"].as_object()?.get_key_value(name)?;
    Some((k.as_str(), v))
}

fn consts(list: &[Value]) -> Option<Vec<String>> {
    list.iter()
        .map(|v| {
            v.get("const")
                .or_else(|| v["enum"].as_array().filter(|a| a.len() == 1).map(|a| &a[0]))
                .map(|c| format!("`{}`", c.as_str().map_or(c.to_string(), str::to_owned)))
        })
        .collect()
}

/// Type lisible d'un schéma : texte, entier, tableau de…, valeurs possibles.
pub fn type_of(v: &Value, root: &Value) -> String {
    if let Some(r) = v["$ref"].as_str() {
        return match resolve(r, root) {
            Some((name, def)) => {
                let t = type_of(def, root);
                if t == "objet" {
                    name.to_owned()
                } else {
                    t
                }
            }
            None => r.to_owned(),
        };
    }
    if let Some(e) = v["enum"].as_array() {
        return e
            .iter()
            .map(|c| format!("`{}`", c.as_str().map_or(c.to_string(), str::to_owned)))
            .collect::<Vec<_>>()
            .join(", ");
    }
    if let Some(c) = v.get("const") {
        return format!("`{}`", c.as_str().map_or(c.to_string(), str::to_owned));
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(list) = v[key].as_array() {
            if let Some(c) = consts(list) {
                return c.join(", ");
            }
            return list
                .iter()
                .map(|x| type_of(x, root))
                .collect::<Vec<_>>()
                .join(" ou ");
        }
    }
    let base = match &v["type"] {
        Value::String(t) => scalar(t, v, root),
        Value::Array(ts) => ts
            .iter()
            .filter_map(Value::as_str)
            .map(|t| scalar(t, v, root))
            .collect::<Vec<_>>()
            .join(" ou "),
        _ => "valeur JSON".to_owned(),
    };
    let mut bounds = Vec::new();
    if let Some(m) = v.get("minimum") {
        bounds.push(format!("min {m}"));
    }
    if let Some(m) = v.get("maximum") {
        bounds.push(format!("max {m}"));
    }
    if bounds.is_empty() {
        base
    } else {
        format!("{base} ({})", bounds.join(", "))
    }
}

fn scalar(t: &str, v: &Value, root: &Value) -> String {
    match t {
        "string" => "texte".into(),
        "integer" => "entier".into(),
        "number" => "nombre".into(),
        "boolean" => "booléen".into(),
        "null" => "`null`".into(),
        "array" => match v.get("items") {
            Some(items) => format!("tableau de {}", type_of(items, root)),
            None => "tableau".into(),
        },
        "object" => "objet".into(),
        other => other.into(),
    }
}

/// Exécute les exemples de toutes les commandes ; renvoie un message par écart (REQ-08).
pub fn check_examples(reg: &Registry<Workspace>) -> Vec<String> {
    let mut problems = Vec::new();
    for name in names(reg) {
        let d = describe(reg, &name);
        for (i, x) in d["examples"].as_array().into_iter().flatten().enumerate() {
            match run_example(reg, &name, &x["input"]) {
                Ok(out) if out == x["output"] => {}
                Ok(out) => problems.push(format!(
                    "{name}, exemple {} : sortie attendue {}, obtenue {}",
                    i + 1,
                    x["output"],
                    out
                )),
                Err(e) => problems.push(format!(
                    "{name}, exemple {} : erreur {} ({})",
                    i + 1,
                    e.code,
                    Value::Object(e.params)
                )),
            }
        }
    }
    problems
}

/// Différence lisible entre le contenu attendu et le contenu actuel d'un fichier : lignes
/// différentes, avec leur numéro (REQ-05).
pub fn diff(expected: &str, actual: &str) -> String {
    let e: Vec<&str> = expected.lines().collect();
    let a: Vec<&str> = actual.lines().collect();
    // Préfixe et suffixe communs, puis le bloc différent de chaque côté.
    let start = e.iter().zip(&a).take_while(|(x, y)| x == y).count();
    let end = e[start..]
        .iter()
        .rev()
        .zip(a[start..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut out = String::new();
    const MAX: usize = 40;
    for (i, l) in a[start..a.len() - end].iter().enumerate().take(MAX) {
        out.push_str(&format!("-{:>5} {l}\n", start + i + 1));
    }
    for (i, l) in e[start..e.len() - end].iter().enumerate().take(MAX) {
        out.push_str(&format!("+{:>5} {l}\n", start + i + 1));
    }
    out
}

/// Normalise les fins de ligne (dépôt extrait en CRLF sous Windows).
pub fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
}
