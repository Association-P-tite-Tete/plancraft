//! DXF et DWG (S12.4) : `import.dxf` pose un DXF (ou un DWG converti) comme calque de fond
//! vectoriel d'un niveau ; `io.dwg.convert` convertit un fichier entre DWG et DXF par l'outil
//! externe configuré. L'export (`export.dxf`) dessine les vues : il vit avec le rendu
//! (`plancraft-render`).
//!
//! Le DWG n'est jamais lu ni écrit ici : un convertisseur choisi par l'utilisateur, appelé en
//! processus séparé `<programme> <entrée> <sortie>` avec un délai maximal, s'en charge (REQ-09).
//! Aucune bibliothèque DWG n'est liée au binaire (INV-4).

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_io::dxf::{self, Content, DxfError};
use plancraft_model::{
    sha256_hex, Asset, Project, ProjectId, Underlay, VectorLayer, VectorPath, VectorUnderlay,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::underlay::{locate, DeleteInput, UnderlayDelete};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Variable d'environnement qui désigne le convertisseur DWG.
pub const CONVERTER_VAR: &str = "PLANCRAFT_DWG_CONVERTER";
/// Délai maximal d'une conversion.
pub const CONVERTER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);
/// Type de média d'une ressource DXF.
pub const DXF_MEDIA_TYPE: &str = "image/vnd.dxf";

/// Format de dessin échangé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CadFormat {
    Dxf,
    Dwg,
}

impl CadFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Dxf => "dxf",
            Self::Dwg => "dwg",
        }
    }

    /// Format d'un chemin, par son extension.
    pub fn from_path(path: &str) -> Option<Self> {
        let ext = path.rsplit('.').next()?.to_ascii_lowercase();
        match ext.as_str() {
            "dxf" => Some(Self::Dxf),
            "dwg" => Some(Self::Dwg),
            _ => None,
        }
    }

    /// Format d'un contenu : un DWG commence par sa version `AC10xx`.
    pub fn sniff(bytes: &[u8]) -> Self {
        if bytes.starts_with(b"AC10") || bytes.starts_with(b"AC1.") {
            Self::Dwg
        } else {
            Self::Dxf
        }
    }
}

/// Unité imposée d'un DXF importé (REQ-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DxfUnit {
    Mm,
    Cm,
    Dm,
    M,
    In,
    Ft,
}

impl DxfUnit {
    pub fn mm(self) -> f64 {
        match self {
            Self::Mm => 1.0,
            Self::Cm => 10.0,
            Self::Dm => 100.0,
            Self::M => 1000.0,
            Self::In => 25.4,
            Self::Ft => 304.8,
        }
    }
}

/// Erreur « aucun convertisseur DWG configuré » (REQ-10), avec l'aide de configuration : la
/// variable à poser et la forme de l'appel.
pub fn converter_missing() -> CommandError {
    CommandError::new("dwg_converter_missing")
        .param("variable", CONVERTER_VAR)
        .param("call", "<program> <input> <output>")
        .at("/format")
}

#[cfg(not(target_arch = "wasm32"))]
fn conversion_failed(reason: &str, detail: impl Into<Value>) -> CommandError {
    CommandError::new("dwg_conversion_failed")
        .param("reason", reason)
        .param("detail", detail)
}

/// Appelle `program <entrée> <sortie>` en processus séparé (REQ-09) sur une copie de `bytes`,
/// dans un dossier temporaire supprimé ensuite, et renvoie la sortie ; arrêté après `timeout`.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_converter(
    program: &std::path::Path,
    bytes: &[u8],
    to: CadFormat,
    timeout: std::time::Duration,
) -> Result<Vec<u8>, CommandError> {
    use std::process::{Command, Stdio};
    use std::time::Instant;
    let from = match to {
        CadFormat::Dxf => CadFormat::Dwg,
        CadFormat::Dwg => CadFormat::Dxf,
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("plancraft-dwg-{}-{stamp:x}", std::process::id()));
    let io = |e: std::io::Error| conversion_failed("io", e.to_string());
    std::fs::create_dir_all(&dir).map_err(io)?;
    let input = dir.join(format!("input.{}", from.extension()));
    let output = dir.join(format!("output.{}", to.extension()));
    let result = (|| {
        std::fs::write(&input, bytes).map_err(io)?;
        let mut child = Command::new(program)
            .arg(&input)
            .arg(&output)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                conversion_failed("spawn", e.to_string())
                    .param("program", program.display().to_string())
            })?;
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().map_err(io)? {
                break status;
            }
            if start.elapsed() >= timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(conversion_failed("timeout", timeout.as_secs()));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        if !status.success() {
            return Err(conversion_failed(
                "exit_status",
                status.code().map_or(Value::Null, Value::from),
            ));
        }
        match std::fs::read(&output) {
            Ok(b) if !b.is_empty() => Ok(b),
            _ => Err(conversion_failed("no_output", Value::Null)),
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Erreur de lecture d'un DXF.
pub fn invalid_dxf(e: &DxfError, at: &str) -> CommandError {
    let mut err = CommandError::new("invalid_dxf")
        .param("reason", e.reason())
        .at(at.to_owned());
    if let DxfError::Invalid { line } = e {
        err = err.param("line", *line as u64);
    }
    err
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Fond vectoriel tiré d'un DXF lu : calques (cachés d'après le fichier ou `hidden`), traits en
/// pixels de l'image (1 px = 1 mm), taille de l'image et coin haut gauche du dessin en mm.
pub fn vector_content(
    c: &Content,
    hidden: Option<&[String]>,
) -> (VectorUnderlay, [u32; 2], [f64; 2]) {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in c.paths.iter().flat_map(|p| &p.points) {
        b = [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ];
    }
    if b[0] > b[2] {
        b = [0.0, 0.0, 0.0, 0.0];
    }
    let (x0, y1) = (b[0], b[3]);
    let mut layers: Vec<VectorLayer> = c
        .layers
        .iter()
        .map(|l| VectorLayer {
            name: l.name.clone(),
            visible: match hidden {
                Some(h) => !h.contains(&l.name),
                None => l.visible,
            },
            color: l.color.map(hex),
            paths: Vec::new(),
        })
        .collect();
    for p in &c.paths {
        layers[p.layer].paths.push(VectorPath {
            points: p.points.iter().map(|q| [q[0] - x0, y1 - q[1]]).collect(),
            closed: p.closed,
        });
    }
    // Calques sans trait et non déclarés (« 0 » vide) : gardés, masquables comme les autres.
    let size = [
        ((b[2] - b[0]).ceil() as u32).max(1),
        ((b[3] - b[1]).ceil() as u32).max(1),
    ];
    (
        VectorUnderlay {
            mm_per_unit: c.to_mm,
            layers,
        },
        size,
        [x0, y1],
    )
}

// --- import.dxf ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Document visé.
    pub doc: String,
    /// Niveau sous lequel poser le fond.
    pub level_id: ProjectId,
    /// Fichier de l'hôte, DXF ou DWG (exactement une source parmi `path` et `asset_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Ressource DXF déjà chargée dans le document (empreinte SHA-256).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    /// Format de la source ; par défaut d'après l'extension, sinon le contenu. Un DWG passe par
    /// le convertisseur externe (REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<CadFormat>,
    /// Unité du dessin, prioritaire sur `$INSUNITS` ; sans l'une ni l'autre : le millimètre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<DxfUnit>,
    /// Millimètres par unité du dessin, prioritaire sur `units` (rejeu, annulation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mm_per_unit: Option<f64>,
    /// Calques à masquer dès l'import ; par défaut ceux éteints ou gelés dans le fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_layers: Option<Vec<String>>,
    /// Nom affiché ; par défaut le nom du fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Identifiant imposé (rejeu, annulation d'une suppression) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay_id: Option<ProjectId>,
    /// Opacité de 0 à 1 (1 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub opacity: Option<f64>,
    /// Coin haut gauche du dessin dans le projet, en mm ; par défaut le dessin garde ses
    /// coordonnées (son origine sur celle du projet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 2]>,
    /// Échelle, mm du projet par mm du dessin (1 par défaut ; rétablir un calage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mm_per_px: Option<f64>,
    /// Rotation en degrés (0 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Verrouillé dès l'import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    /// Affiché (vrai par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
}

/// Calque importé.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportedLayer {
    pub name: String,
    pub visible: bool,
    /// Traits du calque.
    pub paths: usize,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportOutput {
    pub underlay_id: ProjectId,
    /// Ressource du projet qui porte le DXF (empreinte SHA-256).
    pub asset_id: String,
    /// Calques du dessin (REQ-08).
    pub layers: Vec<ImportedLayer>,
    /// Entités converties en traits.
    pub entities: usize,
    /// Entités laissées de côté (textes, hachures, 3D…), par type DXF.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skipped: BTreeMap<String, usize>,
    /// Millimètres par unité appliqués (REQ-07).
    pub mm_per_unit: f64,
}

/// `import.dxf` : pose un DXF ou un DWG comme fond vectoriel d'un niveau (REQ-06 à REQ-09).
pub struct ImportDxf;
impl CommandInfo for ImportDxf {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "import.dxf";
    const SUMMARY_KEY: &'static str = "import-dxf-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_dxf",
        "dwg_converter_missing",
        "dwg_conversion_failed",
        "file_not_found",
        "io_error",
        "asset_not_found",
        "asset_too_large",
        "invalid_input",
    ];
    // Lecture d'un grand dessin et conversion DWG : servies en tâche.
    const LONG_RUNNING: bool = true;
}

/// Nom du fichier d'un chemin de l'hôte.
fn file_name(path: &str) -> Option<String> {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

impl Mutation<Workspace> for ImportDxf {
    fn run(
        &self,
        input: ImportInput,
        ws: &mut Workspace,
    ) -> Result<Done<ImportOutput>, CommandError> {
        ws.progress(0, "import-dxf-progress")?;
        let max = ws.max_asset_bytes;
        let d = ws.doc(&input.doc)?;
        if !d.project.levels.iter().any(|l| l.id == input.level_id) {
            return Err(crate::wall::level_not_found(input.level_id));
        }
        let (bytes, file): (Arc<Vec<u8>>, Option<String>) = match (&input.path, &input.asset_id) {
            (Some(path), None) => (
                Arc::new(
                    ws.env()
                        .read_file(path)
                        .map_err(|e| e.into_command_error())?,
                ),
                file_name(path),
            ),
            (None, Some(id)) => (
                d.assets.get(id).cloned().ok_or_else(|| {
                    CommandError::new("asset_not_found")
                        .param("asset_id", id.clone())
                        .at("/asset_id")
                })?,
                d.project.assets.get(id).and_then(|a| a.name.clone()),
            ),
            _ => return Err(invalid(Self::NAME, "/path", "one_source")),
        };
        let source = if input.path.is_some() {
            "/path"
        } else {
            "/asset_id"
        };
        let format = input
            .format
            .or_else(|| input.path.as_deref().and_then(CadFormat::from_path))
            .unwrap_or_else(|| CadFormat::sniff(&bytes));
        // DWG : converti en DXF par l'outil externe ; c'est le DXF qui est gardé.
        let bytes = match format {
            CadFormat::Dxf => bytes,
            CadFormat::Dwg => {
                ws.progress(10, "import-dxf-progress")?;
                Arc::new(ws.env().convert_dwg(&bytes, CadFormat::Dxf)?)
            }
        };
        ws.progress(30, "import-dxf-progress")?;
        let units = input.mm_per_unit.or(input.units.map(DxfUnit::mm));
        let content = dxf::read(&bytes, units).map_err(|e| invalid_dxf(&e, source))?;
        ws.progress(80, "import-dxf-progress")?;
        if bytes.len() as u64 > max {
            return Err(CommandError::new("asset_too_large")
                .param("size", bytes.len() as u64)
                .param("max", max)
                .at(source));
        }
        let (vector, [w, h], corner) = vector_content(&content, input.hidden_layers.as_deref());
        let asset_id = sha256_hex(&bytes);
        let id = match input.underlay_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let name = input.name.clone().or_else(|| {
            file.map(|f| match format {
                // Nom gardé, extension du DXF stocké.
                CadFormat::Dwg => format!(
                    "{}.dxf",
                    f.trim_end_matches(".dwg").trim_end_matches(".DWG")
                ),
                CadFormat::Dxf => f,
            })
        });
        let d = ws.doc_mut(&input.doc)?;
        if locate(&d.project, id).is_ok() {
            return Err(invalid(Self::NAME, "/underlay_id", "id_taken"));
        }
        d.assets.entry(asset_id.clone()).or_insert(bytes.clone());
        let keep_asset = d.project.assets.contains_key(&asset_id);
        d.project
            .assets
            .entry(asset_id.clone())
            .or_insert_with(|| Asset {
                media_type: DXF_MEDIA_TYPE.to_owned(),
                size: bytes.len() as u64,
                name: name.clone(),
            });
        let layers = vector
            .layers
            .iter()
            .map(|l| ImportedLayer {
                name: l.name.clone(),
                visible: l.visible,
                paths: l.paths.len(),
            })
            .collect();
        let underlay = Underlay {
            id,
            name,
            asset_id: asset_id.clone(),
            page: None,
            width_px: w,
            height_px: h,
            mm_per_px: input.mm_per_px.unwrap_or(1.0),
            rotation_deg: input.rotation_deg.unwrap_or(0.0),
            offset: input.offset.unwrap_or(corner),
            opacity: input.opacity.unwrap_or(1.0),
            locked: input.locked.unwrap_or(false),
            visible: input.visible.unwrap_or(true),
            lines: Vec::new(),
            vector: Some(vector),
            calibrated: true,
        };
        let level = d
            .project
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .expect("niveau vérifié");
        level.underlays.push(underlay);
        ws.progress(100, "import-dxf-progress")?;
        Ok(Done {
            output: ImportOutput {
                underlay_id: id,
                asset_id,
                layers,
                entities: content.entities,
                skipped: content.skipped,
                mm_per_unit: content.to_mm,
            },
            inverse: Inverse::new(
                UnderlayDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    underlay_id: id,
                    keep_asset,
                },
            ),
        })
    }

    /// Rejeu : la ressource DXF stockée au lieu du fichier (un DWG n'est pas reconverti),
    /// l'identifiant attribué et l'unité appliquée.
    fn recorded_input(&self, input: &Value, output: &ImportOutput) -> Value {
        let mut v = input.clone();
        if let Some(obj) = v.as_object_mut() {
            if let Some(path) = obj.remove("path") {
                if !obj.contains_key("name") {
                    if let Some(name) = path.as_str().and_then(file_name) {
                        obj.insert("name".into(), name.into());
                    }
                }
            }
            obj.insert("format".into(), "dxf".into());
            obj.insert("asset_id".into(), output.asset_id.clone().into());
            obj.insert("underlay_id".into(), output.underlay_id.to_string().into());
            obj.insert("mm_per_unit".into(), output.mm_per_unit.into());
        }
        v
    }
}

/// Entrée de `import.dxf` qui recrée le fond vectoriel `u` du niveau `level_id` tel quel
/// (annulation de `underlay.delete`).
pub fn restore_input(doc: String, level_id: ProjectId, u: Underlay) -> ImportInput {
    let v = u.vector.unwrap_or(VectorUnderlay {
        mm_per_unit: 1.0,
        layers: Vec::new(),
    });
    ImportInput {
        doc,
        level_id,
        path: None,
        asset_id: Some(u.asset_id),
        format: Some(CadFormat::Dxf),
        units: None,
        mm_per_unit: Some(v.mm_per_unit),
        hidden_layers: Some(
            v.layers
                .into_iter()
                .filter(|l| !l.visible)
                .map(|l| l.name)
                .collect(),
        ),
        name: u.name,
        underlay_id: Some(u.id),
        opacity: Some(u.opacity),
        offset: Some(u.offset),
        mm_per_px: Some(u.mm_per_px),
        rotation_deg: Some(u.rotation_deg),
        locked: Some(u.locked),
        visible: Some(u.visible),
    }
}

/// Fond vectoriel `id` du projet, pour en régler les calques.
pub fn vector_mut(p: &mut Project, id: ProjectId) -> Result<&mut VectorUnderlay, CommandError> {
    let (l, i) = locate(p, id)?;
    p.levels[l].underlays[i]
        .vector
        .as_mut()
        .ok_or_else(|| invalid("underlay.update", "/layers", "not_vector"))
}

// --- io.dwg.convert --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertInput {
    /// Fichier lu (DWG ou DXF).
    pub input: String,
    /// Fichier écrit (DXF ou DWG, l'autre format que l'entrée).
    pub output: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ConvertOutput {
    pub output: String,
    pub bytes: u64,
}

/// `io.dwg.convert` : convertit un fichier entre DWG et DXF par l'outil externe (REQ-09).
pub struct IoDwgConvert;
impl CommandInfo for IoDwgConvert {
    type Input = ConvertInput;
    type Output = ConvertOutput;
    const NAME: &'static str = "io.dwg.convert";
    const SUMMARY_KEY: &'static str = "io-dwg-convert-summary";
    const ERRORS: &'static [&'static str] = &[
        "dwg_converter_missing",
        "dwg_conversion_failed",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for IoDwgConvert {
    fn run(&self, input: ConvertInput, ws: &Workspace) -> Result<ConvertOutput, CommandError> {
        let to = CadFormat::from_path(&input.output)
            .ok_or_else(|| invalid(Self::NAME, "/output", "dxf_or_dwg"))?;
        if CadFormat::from_path(&input.input) == Some(to) {
            return Err(invalid(Self::NAME, "/output", "same_format"));
        }
        let bytes = ws
            .env()
            .read_file(&input.input)
            .map_err(|e| e.into_command_error())?;
        ws.progress(0, "io-dwg-convert-summary")?;
        let out = ws.env().convert_dwg(&bytes, to)?;
        ws.env()
            .write_file_atomic(&input.output, &out)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, "io-dwg-convert-summary")?;
        Ok(ConvertOutput {
            output: input.output,
            bytes: out.len() as u64,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ImportDxf)?;
    reg.register_query(IoDwgConvert)
}
