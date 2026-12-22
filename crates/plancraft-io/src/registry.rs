//! Registre des formats (S12.8) : une entrée par format et par sens, tenue à jour par chaque
//! story qui ajoute ou complète un format.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Sens d'échange.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Lecture (import).
    Read,
    /// Écriture (export).
    Write,
    /// Lecture et écriture.
    Both,
}

impl Direction {
    /// Vrai si un format de ce sens se prête à `wanted` (`both` : seulement les formats lus et
    /// écrits).
    pub fn covers(self, wanted: Direction) -> bool {
        self == Direction::Both || self == wanted
    }

    fn label(self) -> &'static str {
        match self {
            Self::Read => "lecture",
            Self::Write => "écriture",
            Self::Both => "lecture et écriture",
        }
    }
}

/// Niveau de prise en charge (REQ-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Tout ce que le format sait porter et que le modèle connaît est échangé.
    Complete,
    /// Une partie seulement : voir `missing`.
    Partial,
    /// Pas encore livré : la story qui le fera est citée.
    Planned,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Self::Complete => "complet",
            Self::Partial => "partiel",
            Self::Planned => "prévu",
        }
    }
}

/// Format déclaré (REQ-01, REQ-02, REQ-05).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Format {
    /// Identifiant stable (`ifc4`, `gltf`…).
    pub id: &'static str,
    pub name: &'static str,
    /// Version du format prise en charge.
    pub version: String,
    pub direction: Direction,
    pub level: Level,
    /// Éléments non pris en charge (niveau partiel) ou ce qui reste à faire (niveau prévu).
    pub missing: Vec<&'static str>,
    /// Extensions de fichier, point compris.
    pub extension: &'static str,
    /// Bibliothèque ou outil externe utilisé.
    pub library: &'static str,
    /// Licence de cette bibliothèque ou de cet outil.
    pub license: &'static str,
    /// Story qui l'a livré ou le livrera.
    pub story: &'static str,
}

const OWN: &str = "PlanCraft (code du projet)";
/// Entités d'un DXF importé laissées de côté (S12.4) : textes, hachures, 3D.
const DXF_IMPORT_SKIPPED: &str = "import: TEXT, MTEXT, HATCH, 3D";
const OWN_LICENSE: &str = "MIT OR Apache-2.0";

#[allow(clippy::too_many_arguments)]
fn planned(
    id: &'static str,
    name: &'static str,
    version: &str,
    direction: Direction,
    extension: &'static str,
    library: &'static str,
    license: &'static str,
    story: &'static str,
) -> Format {
    Format {
        id,
        name,
        version: version.to_owned(),
        direction,
        level: Level::Planned,
        missing: vec!["tout : pas encore livré"],
        extension,
        library,
        license,
        story,
    }
}

/// Tous les formats déclarés, dans l'ordre de la table.
pub fn formats() -> Vec<Format> {
    use Direction::{Both, Read, Write};
    vec![
        Format {
            id: "plancraft",
            name: "Projet PlanCraft",
            version: format!(
                "conteneur {}, project.json {}",
                plancraft_model::FORMAT_VERSION,
                plancraft_model::SCHEMA_VERSION
            ),
            direction: Both,
            level: Level::Complete,
            missing: Vec::new(),
            extension: ".plancraft",
            library: "zip (archive ZIP)",
            license: "MIT",
            story: "S01.2",
        },
        Format {
            id: "plancraft_block",
            name: "Bloc de la bibliothèque utilisateur",
            version: "bloc 1".into(),
            direction: Both,
            level: Level::Complete,
            missing: Vec::new(),
            extension: ".plancraft-block",
            library: "zip (archive ZIP)",
            license: "MIT",
            story: "S14.5",
        },
        Format {
            id: "project_json",
            name: "Modèle du projet (JSON)",
            version: plancraft_model::SCHEMA_VERSION.to_string(),
            direction: Both,
            level: Level::Complete,
            missing: Vec::new(),
            extension: ".json",
            library: "serde_json",
            license: "MIT OR Apache-2.0",
            story: "S01.1",
        },
        Format {
            id: "png_view",
            name: "Image PNG d'une vue",
            version: "PNG 1.2".into(),
            direction: Write,
            level: Level::Complete,
            missing: Vec::new(),
            extension: ".png",
            library: "png",
            license: "MIT OR Apache-2.0",
            story: "S02.4",
        },
        Format {
            id: "png_realistic",
            name: "Image réaliste (PNG)",
            version: "PNG 1.2".into(),
            direction: Write,
            level: Level::Complete,
            missing: Vec::new(),
            extension: ".png",
            library: "png",
            license: "MIT OR Apache-2.0",
            story: "S06.11",
        },
        Format {
            id: "svg",
            name: "SVG des vues",
            version: "SVG 1.1".into(),
            direction: Write,
            level: Level::Complete,
            missing: Vec::new(),
            extension: ".svg",
            library: OWN,
            license: OWN_LICENSE,
            story: "S12.10",
        },
        Format {
            id: "pdf",
            name: "PDF vectoriel des planches",
            version: "PDF 1.7, PDF/A-2b".into(),
            direction: Write,
            level: Level::Complete,
            missing: vec![],
            extension: ".pdf",
            library: "krilla",
            license: "MIT OR Apache-2.0",
            story: "S11.3",
        },
        Format {
            id: "pdf_underlay",
            name: "PDF ou image en calque de décalque",
            version: "PDF 1.7 (une page) ; PNG, JPEG, TIFF, WebP".into(),
            direction: Read,
            level: Level::Partial,
            missing: vec![
                "PDF protégé par mot de passe",
                "calques facultatifs du PDF : affichés tels que le document les règle",
                "traits vectoriels : tracés seulement, sans le texte ni les images",
                "TIFF : stocké converti en PNG ; GIF et BMP refusés",
            ],
            extension: ".pdf .png .jpg .jpeg .tif .tiff .webp",
            library: "hayro (PDF) ; image (images)",
            license: "MIT OR Apache-2.0",
            story: "S12.1",
        },
        Format {
            id: "ifc4",
            name: "IFC (export)",
            version: "IFC 4 ADD2 TC1, vue de référence".into(),
            direction: Write,
            level: Level::Partial,
            missing: vec![
                "classification par pays : aucun pack n'en fournit encore",
                "doublages exportés en objets génériques",
                "escaliers sans forme",
            ],
            extension: ".ifc",
            library: OWN,
            license: OWN_LICENSE,
            story: "S12.2",
        },
        Format {
            id: "bcf",
            name: "BCF (remarques liées aux objets)",
            version: "3.0".into(),
            direction: Both,
            level: Level::Partial,
            missing: vec![
                "lignes, plans de coupe, images posées et couleurs des points de vue ignorés",
                "documents joints et extraits de modèle ignorés",
            ],
            extension: ".bcf",
            library: "zip, quick-xml",
            license: "MIT",
            story: "S12.11",
        },
        // S12.3 : lecteur STEP écrit dans le projet ; reconstruction par classe, maillage de repli.
        Format {
            id: "ifc4_import",
            name: "IFC (import)",
            version: "IFC 4 ADD2 TC1, IFC 4.3 ADD2 (STEP)".into(),
            direction: Read,
            level: Level::Partial,
            missing: vec![
                "IFCXML et IFCZIP",
                "IFC2X3 refusé",
                "murs courbes ou en L : objets maillés",
                "découpes booléennes : emprise de l'opérande principal",
                "profils paramétrés autres que rectangle et cercle (I, L, T, U…) : objet ignoré",
                "escaliers, toitures, réseaux : objets maillés",
            ],
            extension: ".ifc",
            library: OWN,
            license: OWN_LICENSE,
            story: "S12.3",
        },
        // S12.4 : écrivain et lecteur du projet (la bibliothèque `dxf` n'écrit pas les hachures).
        // Manques : entités lues mais laissées de côté à l'import (codes DXF).
        Format {
            id: "dxf",
            name: "DXF",
            version: "R2013 (AC1027)".into(),
            direction: Both,
            level: Level::Partial,
            missing: vec![DXF_IMPORT_SKIPPED, "import: binaire"],
            extension: ".dxf",
            library: OWN,
            license: OWN_LICENSE,
            story: "S12.4",
        },
        Format {
            id: "dwg",
            name: "DWG (par conversion DXF)",
            version: "selon l'outil de conversion".into(),
            direction: Both,
            level: Level::Partial,
            missing: vec![DXF_IMPORT_SKIPPED],
            extension: ".dwg",
            library: "outil externe appelé en processus séparé, jamais lié : dwg2dxf et dxf2dwg de LibreDWG ou convertisseur déjà installé",
            license: "GPL-3.0 (outil externe, hors produit)",
            story: "S12.4",
        },
        // S12.5 : export de la scène 3D, import d'objets de bibliothèque.
        Format {
            id: "gltf",
            name: "glTF",
            version: "glTF 2.0".into(),
            direction: Both,
            level: Level::Partial,
            missing: vec![
                "export : binaire .glb seulement",
                "import : objets de bibliothèque (pas de scène), maillages triangulés",
                "import : ni animations, ni peaux, ni extensions KHR ; texture de couleur seule",
            ],
            extension: ".gltf .glb",
            library: "gltf (lecture) ; écrivain du projet",
            license: "MIT OR Apache-2.0",
            story: "S12.5",
        },
        Format {
            id: "obj",
            name: "OBJ",
            version: "Wavefront OBJ et MTL".into(),
            direction: Both,
            level: Level::Partial,
            missing: vec![
                "import : objets de bibliothèque (pas de scène)",
                "unités en mètres et axe vertical +y supposés",
                "MTL : couleur, transparence, rugosité (Pr), métal (Pm), texture de couleur (map_Kd)",
            ],
            extension: ".obj .mtl",
            library: "tobj (lecture) ; écrivain du projet",
            license: "MIT",
            story: "S12.5",
        },
        Format {
            id: "print3d",
            name: "Maquette imprimable (STL, 3MF)",
            version: "STL binaire ; 3MF Core 1.3".into(),
            direction: Write,
            level: Level::Partial,
            missing: vec![
                "murs, baies, niches, planchers et toitures seulement : ni escaliers, ni menuiseries, ni mobilier",
                "STL : tous les objets dans un seul fichier, sans noms",
                "application de bureau seulement (booléens natifs)",
            ],
            extension: ".stl .3mf",
            library: "manifold3d (booléens) ; écrivains du projet",
            license: "MIT OR Apache-2.0",
            story: "S12.17",
        },
        Format {
            id: "sh3d",
            name: "Projet au format ouvert SH3D",
            version: "format ouvert (archive ZIP et Home.xml)".into(),
            direction: Read,
            level: Level::Partial,
            missing: vec![
                "modèles 3D et textures du fichier (licences inconnues) : meubles remplacés",
                "murs courbes ramenés à leur corde, murs en pente à leur plus grande hauteur",
                "lignes, cotes, textes, caméras, escaliers et toitures non repris",
                "fichiers sans Home.xml (anciennes versions) refusés",
            ],
            extension: ".sh3d",
            library: "zip, quick-xml",
            license: "MIT",
            story: "S12.6",
        },
        planned(
            "e57",
            "Nuage de points E57",
            "ASTM E2807",
            Read,
            ".e57",
            "e57",
            "MIT",
            "S12.7",
        ),
        Format {
            id: "ids",
            name: "Exigences d'information IDS",
            version: "IDS 1.0".into(),
            direction: Read,
            level: Level::Complete,
            missing: Vec::new(),
            extension: ".ids",
            library: "quick-xml, regex",
            license: "MIT",
            story: "S12.12",
        },
        Format {
            id: "usdz",
            name: "USDZ (réalité augmentée)",
            version: "USDZ (USDA texte, UsdPreviewSurface)".into(),
            direction: Write,
            level: Level::Partial,
            missing: vec![
                "export seulement ; scène de l'export glTF (pas de sol)",
                "couleur de base texturée seule (pas de carte de rugosité ni de normales)",
            ],
            extension: ".usdz",
            library: OWN,
            license: OWN_LICENSE,
            story: "S12.14",
        },
    ]
}

/// Formats d'un sens (`None` : tous).
pub fn filtered(direction: Option<Direction>) -> Vec<Format> {
    formats()
        .into_iter()
        .filter(|f| direction.is_none_or(|d| f.direction.covers(d)))
        .collect()
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

/// Table `docs/formats.md` (REQ-03), générée : ne pas l'éditer à la main.
pub fn markdown() -> String {
    let mut md = String::new();
    md.push_str(
        "<!-- Fichier généré par `plancraft-cli docs formats` depuis le registre de \
         plancraft-io (crates/plancraft-io/src/registry.rs). Ne pas l'éditer à la main. -->\n\n",
    );
    md.push_str("# Formats lus et écrits\n\n");
    md.push_str(
        "Niveaux : **complet** (tout ce que le format porte et que le modèle connaît), \
         **partiel** (voir les manques), **prévu** (pas encore livré, story citée).\n\n",
    );
    md.push_str(
        "| Format | Version | Sens | Niveau | Extension | Bibliothèque ou outil | Licence | \
         Story |\n",
    );
    md.push_str("| --- | --- | --- | --- | --- | --- | --- | --- |\n");
    for f in formats() {
        md.push_str(&format!(
            "| {} (`{}`) | {} | {} | {} | {} | {} | {} | {} |\n",
            cell(f.name),
            f.id,
            cell(&f.version),
            f.direction.label(),
            f.level.label(),
            cell(f.extension),
            cell(f.library),
            cell(f.license),
            f.story
        ));
    }
    let partial: Vec<Format> = formats()
        .into_iter()
        .filter(|f| f.level == Level::Partial)
        .collect();
    if !partial.is_empty() {
        md.push_str("\n## Manques des formats partiels\n\n");
        for f in partial {
            md.push_str(&format!("- **{}** : {}\n", f.name, f.missing.join(" ; ")));
        }
    }
    md
}

// --- Reconnaissance par le contenu (S25.9) ----------------------------------------------------

/// Identifiant d'un format du registre (`dxf`, `pdf_underlay`…).
pub type FormatId = &'static str;

/// Format lu reconnu par ses premiers octets (S25.9/REQ-06), sans regarder l'extension.
///
/// Rend l'identifiant d'un format qui se lit (`plancraft`, `plancraft_block`, `project_json`,
/// `pdf_underlay`, `ifc4_import`, `dxf`, `dwg`, `gltf`, `obj`, `e57`) ; `None` si aucun ne
/// reconnaît le contenu. Le DXF binaire n'est pas reconnu (import non pris en charge).
pub fn sniff(bytes: &[u8]) -> Option<FormatId> {
    let starts = |magic: &[u8]| bytes.starts_with(magic);
    if starts(b"PK\x03\x04") {
        // Archive ZIP : le nom de l'entrée principale distingue projet et bloc.
        return if zip_has_entry(bytes, b"project.json") {
            Some("plancraft")
        } else if zip_has_entry(bytes, b"block.json") {
            Some("plancraft_block")
        } else {
            None
        };
    }
    if starts(b"%PDF-")
        || starts(b"\x89PNG\r\n\x1a\n")
        || starts(b"\xff\xd8\xff")
        || starts(b"II*\0")
        || starts(b"MM\0*")
        || (starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
    {
        return Some("pdf_underlay");
    }
    if starts(b"glTF") {
        return Some("gltf");
    }
    if starts(b"ASTM-E57") {
        return Some("e57");
    }
    if starts(b"AC10") && bytes.len() >= 6 && bytes[4..6].iter().all(u8::is_ascii_digit) {
        return Some("dwg");
    }
    let head = &bytes[..bytes.len().min(SNIFF_LEN)];
    if !is_text(head) {
        return None;
    }
    let text = String::from_utf8_lossy(head);
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("ISO-10303-21;") {
        return Some("ifc4_import");
    }
    if trimmed.starts_with('{') {
        return sniff_json(bytes);
    }
    if is_dxf(&text) {
        return Some("dxf");
    }
    if is_obj(&text) {
        return Some("obj");
    }
    None
}

/// Format lu d'un fichier : par le contenu d'abord (REQ-06), puis par l'extension pour un
/// fichier texte que le contenu n'a pas tranché. Un fichier binaire non reconnu reste inconnu.
pub fn detect(bytes: &[u8], file_name: &str) -> Option<FormatId> {
    if let Some(id) = sniff(bytes) {
        return Some(id);
    }
    if !is_text(&bytes[..bytes.len().min(SNIFF_LEN)]) {
        return None;
    }
    let ext = file_name.rsplit_once('.')?.1.to_ascii_lowercase();
    let wanted = format!(".{ext}");
    formats()
        .into_iter()
        .filter(|f| f.direction.covers(Direction::Read))
        .filter(|f| TEXT_FORMATS.contains(&f.id))
        .find(|f| f.extension.split(' ').any(|e| e == wanted))
        .map(|f| f.id)
}

/// Octets lus pour reconnaître un format.
const SNIFF_LEN: usize = 4096;
/// Formats texte, reconnus aussi par l'extension quand le contenu ne tranche pas.
const TEXT_FORMATS: &[FormatId] = &["dxf", "obj", "gltf", "project_json", "ifc4_import"];

fn is_text(head: &[u8]) -> bool {
    !head.is_empty()
        && !head.contains(&0)
        && (std::str::from_utf8(head).is_ok()
            // Fin tronquée au milieu d'un caractère, ou texte en Latin-1.
            || head.iter().filter(|b| b.is_ascii()).count() * 10 >= head.len() * 9)
}

/// Vrai si une entrée ZIP porte exactement ce nom (en-têtes locaux ou répertoire central).
fn zip_has_entry(bytes: &[u8], name: &[u8]) -> bool {
    // En-tête local : signature, 26 octets, longueur du nom aux octets 26-27, nom à 30.
    let mut i = 0;
    while let Some(pos) = find(&bytes[i..], b"PK\x03\x04") {
        let at = i + pos;
        let Some(len) = bytes.get(at + 26..at + 28) else {
            break;
        };
        let len = u16::from_le_bytes([len[0], len[1]]) as usize;
        if bytes.get(at + 30..at + 30 + len) == Some(name) {
            return true;
        }
        i = at + 4;
    }
    false
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn sniff_json(bytes: &[u8]) -> Option<FormatId> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let o = v.as_object()?;
    if o.get("asset").and_then(|a| a.get("version")).is_some() {
        Some("gltf")
    } else if o.contains_key("schema_version") {
        Some("project_json")
    } else {
        None
    }
}

/// DXF texte : paires code de groupe / valeur, commentaires `999` ignorés, puis `0` `SECTION`.
fn is_dxf(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim);
    while let (Some(code), Some(value)) = (lines.next(), lines.next()) {
        match code {
            "999" => continue,
            "0" => return value == "SECTION",
            _ => return false,
        }
    }
    false
}

/// OBJ : lignes de mots-clés connus, avec au moins un sommet `v x y z`.
fn is_obj(text: &str) -> bool {
    let mut vertex = false;
    // La dernière ligne peut être coupée par la limite de lecture.
    let complete = text.rsplit_once('\n').map_or(text, |(head, _)| head);
    for line in complete.lines().map(str::trim) {
        let Some(word) = line.split_whitespace().next() else {
            continue;
        };
        match word {
            "v" => {
                let n = line.split_whitespace().skip(1);
                if n.clone().count() < 3 || n.clone().any(|x| x.parse::<f64>().is_err()) {
                    return false;
                }
                vertex = true;
            }
            w if w.starts_with('#') => {}
            "vt" | "vn" | "vp" | "f" | "l" | "p" | "o" | "g" | "s" | "mtllib" | "usemtl" => {}
            _ => return false,
        }
    }
    vertex
}
