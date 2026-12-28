//! BCF 3.0 (S12.11) : archive ZIP de sujets (`<guid>/markup.bcf`), points de vue
//! (`*.bcfv`) et captures, d'après la spécification publique BCF-XML de buildingSMART.
//!
//! Les remarques du modèle (`plancraft_model::Issue`) sont écrites et relues telles quelles ;
//! seules les caméras changent d'unité (mm du projet ↔ mètres du BCF). La version 2.1, de
//! structure différente, est refusée plutôt que mal lue.

use std::collections::BTreeMap;
use std::io::{Cursor, Read as _, Write as _};

use plancraft_model::{Issue, IssueCamera, IssueComment, IssueViewpoint, ProjectId};
use quick_xml::events::Event;
use quick_xml::XmlVersion;
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

/// Archive reçue d'un tiers : au-delà de ces bornes, elle est refusée avant de remplir la mémoire.
/// Octets décompressés, toutes entrées comprises.
const MAX_BYTES: u64 = 256 << 20;
/// Octets décompressés d'un fichier XML.
const MAX_XML_BYTES: u64 = 16 << 20;
/// Éléments XML, tous fichiers compris, et leur imbrication.
const MAX_ELEMENTS: usize = 200_000;
const MAX_DEPTH: usize = 64;
/// Objets liés, tous points de vue compris.
const MAX_OBJECTS: usize = 50_000;

/// Erreur de lecture.
#[derive(Debug, Clone, PartialEq)]
pub enum BcfError {
    /// Archive ou XML illisible, élément obligatoire absent (détail technique).
    Invalid(String),
    /// Version autre que 3.x (`VersionId` lu).
    Unsupported(String),
    /// Au-delà des bornes ; le fichier en cause.
    TooLarge(String),
}

/// Capture : type de média et octets.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub media_type: String,
    pub bytes: Vec<u8>,
}

/// Contenu relu : remarques, et captures par identifiant de ressource (SHA-256 hexadécimal).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Archive {
    pub issues: Vec<Issue>,
    pub snapshots: BTreeMap<String, Snapshot>,
    /// Captures citées par une remarque et laissées de côté.
    pub skipped_snapshots: usize,
}

// --- écriture --------------------------------------------------------------------------------

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c => o.push(c),
        }
    }
    o
}

fn el(out: &mut String, name: &str, text: &str) {
    out.push_str(&format!("<{name}>{}</{name}>", esc(text)));
}

fn opt(out: &mut String, name: &str, text: &Option<String>) {
    if let Some(t) = text.as_deref().filter(|t| !t.trim().is_empty()) {
        el(out, name, t);
    }
}

fn xyz(out: &mut String, name: &str, v: [f64; 3]) {
    out.push_str(&format!(
        "<{name}><X>{}</X><Y>{}</Y><Z>{}</Z></{name}>",
        v[0], v[1], v[2]
    ));
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

fn markup(i: &Issue, snapshots: &BTreeMap<ProjectId, String>) -> String {
    let mut o = String::from(HEAD);
    o.push_str(&format!(
        "<Markup><Topic Guid=\"{}\" TopicType=\"{}\" TopicStatus=\"{}\">",
        i.id,
        esc(&i.topic_type),
        esc(&i.status)
    ));
    el(&mut o, "Title", &i.title);
    opt(&mut o, "Priority", &i.priority);
    if !i.labels.is_empty() {
        o.push_str("<Labels>");
        for l in &i.labels {
            el(&mut o, "Label", l);
        }
        o.push_str("</Labels>");
    }
    el(&mut o, "CreationDate", &i.created_at);
    el(&mut o, "CreationAuthor", &i.author);
    opt(&mut o, "ModifiedDate", &i.modified_at);
    opt(&mut o, "ModifiedAuthor", &i.modified_by);
    opt(&mut o, "AssignedTo", &i.assigned_to);
    opt(&mut o, "Description", &i.description);
    if !i.comments.is_empty() {
        o.push_str("<Comments>");
        for c in &i.comments {
            o.push_str(&format!("<Comment Guid=\"{}\">", c.id));
            el(&mut o, "Date", &c.date);
            el(&mut o, "Author", &c.author);
            opt(&mut o, "Comment", &c.text);
            if let Some(v) = c.viewpoint_id {
                o.push_str(&format!("<Viewpoint Guid=\"{v}\"/>"));
            }
            o.push_str("</Comment>");
        }
        o.push_str("</Comments>");
    }
    if !i.viewpoints.is_empty() {
        o.push_str("<Viewpoints>");
        for v in &i.viewpoints {
            o.push_str(&format!("<ViewPoint Guid=\"{}\">", v.id));
            if v.camera.is_some() {
                el(&mut o, "Viewpoint", &format!("viewpoint-{}.bcfv", v.id));
            }
            if let Some(name) = snapshots.get(&v.id) {
                el(&mut o, "Snapshot", name);
            }
            o.push_str("</ViewPoint>");
        }
        o.push_str("</Viewpoints>");
    }
    o.push_str("</Topic></Markup>\n");
    o
}

fn visinfo(v: &IssueViewpoint, c: &IssueCamera) -> String {
    let mut o = String::from(HEAD);
    o.push_str(&format!(
        "<VisualizationInfo Guid=\"{}\"><Components>",
        v.id
    ));
    if !v.ifc_guids.is_empty() {
        o.push_str("<Selection>");
        for g in &v.ifc_guids {
            o.push_str(&format!("<Component IfcGuid=\"{}\"/>", esc(g)));
        }
        o.push_str("</Selection>");
    }
    o.push_str("<Visibility DefaultVisibility=\"true\"/></Components>");
    let m = |p: [f64; 3]| p.map(|x| x / 1000.0);
    let (tag, extra) = match (c.fov_deg, c.view_height) {
        (Some(f), _) => (
            "PerspectiveCamera",
            format!("<FieldOfView>{f}</FieldOfView>"),
        ),
        (None, h) => (
            "OrthogonalCamera",
            format!(
                "<ViewToWorldScale>{}</ViewToWorldScale>",
                h.unwrap_or(10_000.0) / 1000.0
            ),
        ),
    };
    o.push_str(&format!("<{tag}>"));
    xyz(&mut o, "CameraViewPoint", m(c.position));
    xyz(&mut o, "CameraDirection", c.direction);
    xyz(&mut o, "CameraUpVector", c.up);
    o.push_str(&extra);
    o.push_str(&format!("<AspectRatio>{}</AspectRatio>", c.aspect_ratio));
    o.push_str(&format!("</{tag}></VisualizationInfo>\n"));
    o
}

fn extension(media_type: &str) -> &'static str {
    if media_type == "image/jpeg" {
        "jpg"
    } else {
        "png"
    }
}

/// Écrit l'archive BCF 3.0 des remarques ; `snapshot` donne les octets d'une capture.
pub fn write(
    project: (ProjectId, &str),
    issues: &[&Issue],
    snapshot: &dyn Fn(&str) -> Option<Snapshot>,
) -> std::io::Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let put = |z: &mut zip::ZipWriter<Cursor<Vec<u8>>>, name: &str, bytes: &[u8]| {
        z.start_file(name, opts)
            .map_err(std::io::Error::other)
            .and_then(|_| z.write_all(bytes))
    };
    put(
        &mut z,
        "bcf.version",
        format!("{HEAD}<Version VersionId=\"3.0\"/>\n").as_bytes(),
    )?;
    put(
        &mut z,
        "project.bcfp",
        format!(
            "{HEAD}<ProjectInfo><Project ProjectId=\"{}\"><Name>{}</Name></Project></ProjectInfo>\n",
            project.0,
            esc(project.1)
        )
        .as_bytes(),
    )?;
    // Extensions : les types et statuts employés (obligatoires pour les lecteurs stricts).
    let mut types: Vec<&str> = issues.iter().map(|i| i.topic_type.as_str()).collect();
    let mut statuses: Vec<&str> = issues.iter().map(|i| i.status.as_str()).collect();
    for v in [&mut types, &mut statuses] {
        v.sort_unstable();
        v.dedup();
    }
    let mut ext = format!("{HEAD}<Extensions><TopicTypes>");
    for t in types {
        el(&mut ext, "TopicType", t);
    }
    ext.push_str("</TopicTypes><TopicStatuses>");
    for s in statuses {
        el(&mut ext, "TopicStatus", s);
    }
    ext.push_str("</TopicStatuses></Extensions>\n");
    put(&mut z, "extensions.xml", ext.as_bytes())?;
    for i in issues {
        let mut names = BTreeMap::new();
        let mut files = Vec::new();
        for v in &i.viewpoints {
            if let Some(s) = v.snapshot_asset_id.as_deref().and_then(snapshot) {
                let name = format!("snapshot-{}.{}", v.id, extension(&s.media_type));
                names.insert(v.id, name.clone());
                files.push((name, s.bytes));
            }
            if let Some(c) = &v.camera {
                files.push((
                    format!("viewpoint-{}.bcfv", v.id),
                    visinfo(v, c).into_bytes(),
                ));
            }
        }
        put(
            &mut z,
            &format!("{}/markup.bcf", i.id),
            markup(i, &names).as_bytes(),
        )?;
        for (name, bytes) in files {
            put(&mut z, &format!("{}/{name}", i.id), &bytes)?;
        }
    }
    Ok(z.finish().map_err(std::io::Error::other)?.into_inner())
}

// --- lecture ---------------------------------------------------------------------------------

/// Élément XML relu : nom local, attributs, texte et enfants.
#[derive(Debug, Default)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
    fn text_of(&self, name: &str) -> Option<String> {
        self.child(name)
            .map(|c| c.text.trim().to_owned())
            .filter(|t| !t.is_empty())
    }
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or_default().to_owned()
}

/// Lit un fichier XML ; `left` : éléments encore permis dans l'archive.
fn parse(bytes: &[u8], file: &str, left: &mut usize) -> Result<Node, BcfError> {
    let bad = |e: &dyn std::fmt::Display| BcfError::Invalid(format!("xml:{file}:{e}"));
    let mut r = quick_xml::Reader::from_reader(bytes);
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut buf = Vec::new();
    let open = |e: &quick_xml::events::BytesStart| -> Result<Node, BcfError> {
        let mut n = Node {
            name: local(e.name().as_ref()),
            ..Node::default()
        };
        for a in e.attributes() {
            let a = a.map_err(|e| bad(&e))?;
            let v = a
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|e| bad(&e))?;
            n.attrs.push((local(a.key.as_ref()), v.into_owned()));
        }
        Ok(n)
    };
    loop {
        let event = r.read_event_into(&mut buf).map_err(|e| bad(&e))?;
        if matches!(event, Event::Start(_) | Event::Empty(_)) {
            if *left == 0 || stack.len() > MAX_DEPTH {
                return Err(BcfError::TooLarge(file.to_owned()));
            }
            *left -= 1;
        }
        match event {
            Event::Start(e) => stack.push(open(&e)?),
            Event::Empty(e) => {
                let n = open(&e)?;
                stack.last_mut().unwrap().children.push(n);
            }
            Event::End(_) => {
                let n = stack.pop().unwrap();
                match stack.last_mut() {
                    Some(p) => p.children.push(n),
                    None => return Err(bad(&"end")),
                }
            }
            Event::Text(t) => {
                let s = t.xml_content(XmlVersion::Implicit1_0);
                stack.last_mut().unwrap().text.push_str(&s);
            }
            Event::CData(t) => {
                stack.last_mut().unwrap().text.push_str(t.as_ref());
            }
            Event::GeneralRef(e) => {
                let t = if let Some(c) = e.resolve_char_ref().map_err(|e| bad(&e))? {
                    c.to_string()
                } else {
                    match e.as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        other => return Err(bad(&format!("entity {other}"))),
                    }
                };
                stack.last_mut().unwrap().text.push_str(&t);
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    let mut root = stack.pop().unwrap();
    if !stack.is_empty() || root.children.len() != 1 {
        return Err(bad(&"structure"));
    }
    Ok(root.children.remove(0))
}

fn guid(s: Option<&str>, what: &str) -> Result<ProjectId, BcfError> {
    s.and_then(|g| ProjectId::parse_str(g.trim()).ok())
        .ok_or_else(|| BcfError::Invalid(format!("guid:{what}")))
}

/// Nombre fini : `NaN` ou l'infini, lus ou nés de la conversion, rendraient le projet illisible.
fn finite(x: f64, what: &str) -> Result<f64, BcfError> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(BcfError::Invalid(format!("number:{what}")))
    }
}

/// Vecteur en `unit` : 1 pour une direction, 1000 pour une position en mètres.
fn vec3(n: Option<&Node>, unit: f64, what: &str) -> Result<[f64; 3], BcfError> {
    let n = n.ok_or_else(|| BcfError::Invalid(format!("missing:{what}")))?;
    let mut v = [0.0; 3];
    for (k, c) in ["X", "Y", "Z"].into_iter().enumerate() {
        let x: f64 = n
            .text_of(c)
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| BcfError::Invalid(format!("number:{what}")))?;
        v[k] = finite(x * unit, what)?;
    }
    Ok(v)
}

fn camera(vis: &Node) -> Result<Option<IssueCamera>, BcfError> {
    let (c, perspective) = match (
        vis.child("PerspectiveCamera"),
        vis.child("OrthogonalCamera"),
    ) {
        (Some(c), _) => (c, true),
        (None, Some(c)) => (c, false),
        (None, None) => return Ok(None),
    };
    let num = |name: &str, unit: f64| {
        c.text_of(name)
            .and_then(|t| t.parse::<f64>().ok())
            .map(|x| finite(x * unit, name))
            .transpose()
    };
    Ok(Some(IssueCamera {
        position: vec3(c.child("CameraViewPoint"), 1000.0, "CameraViewPoint")?,
        direction: vec3(c.child("CameraDirection"), 1.0, "CameraDirection")?,
        up: vec3(c.child("CameraUpVector"), 1.0, "CameraUpVector")?,
        fov_deg: if perspective {
            Some(num("FieldOfView", 1.0)?.unwrap_or(60.0))
        } else {
            None
        },
        view_height: if perspective {
            None
        } else {
            num("ViewToWorldScale", 1000.0)?
        },
        aspect_ratio: num("AspectRatio", 1.0)?.filter(|a| *a > 0.0).unwrap_or(1.0),
    }))
}

/// Type de média d'une capture : PNG ou JPEG, d'après ses premiers octets.
pub fn media_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else {
        None
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Relit une archive BCF 3.x.
pub fn read(bytes: &[u8]) -> Result<Archive, BcfError> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| BcfError::Invalid(format!("zip:{e}")))?;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut left = MAX_BYTES;
    for k in 0..z.len() {
        let mut f = z
            .by_index(k)
            .map_err(|e| BcfError::Invalid(format!("zip:{e}")))?;
        if f.is_dir() {
            continue;
        }
        let name = f
            .name()
            .map_err(|e| BcfError::Invalid(format!("zip:{e}")))?
            .trim_start_matches("./")
            .to_owned();
        let xml = [".version", ".bcf", ".bcfv"]
            .iter()
            .any(|e| name.ends_with(e));
        let max = if xml { left.min(MAX_XML_BYTES) } else { left };
        // La taille annoncée par l'archive ne fait pas foi : la lecture s'arrête à la borne.
        let mut b = Vec::new();
        f.by_ref()
            .take(max + 1)
            .read_to_end(&mut b)
            .map_err(|e| BcfError::Invalid(format!("zip:{e}")))?;
        if b.len() as u64 > max {
            return Err(BcfError::TooLarge(name));
        }
        left -= b.len() as u64;
        files.insert(name, b);
    }
    let version = files
        .get("bcf.version")
        .ok_or_else(|| BcfError::Invalid("missing:bcf.version".into()))?;
    let mut elements = MAX_ELEMENTS;
    let mut objects = MAX_OBJECTS;
    let v = parse(version, "bcf.version", &mut elements)?;
    let id = v.attr("VersionId").unwrap_or_default().trim().to_owned();
    if !id.starts_with("3.") && id != "3" {
        return Err(BcfError::Unsupported(id));
    }
    let mut out = Archive::default();
    for (name, bytes) in &files {
        let Some(dir) = name.strip_suffix("/markup.bcf") else {
            continue;
        };
        let m = parse(bytes, name, &mut elements)?;
        let t = m
            .child("Topic")
            .ok_or_else(|| BcfError::Invalid(format!("missing:{name}:Topic")))?;
        let text = |n: &str| -> Result<String, BcfError> {
            t.text_of(n)
                .ok_or_else(|| BcfError::Invalid(format!("missing:{name}:{n}")))
        };
        let mut issue = Issue {
            id: guid(t.attr("Guid"), name)?,
            title: text("Title")?,
            topic_type: t.attr("TopicType").unwrap_or("Issue").trim().to_owned(),
            status: t.attr("TopicStatus").unwrap_or("Open").trim().to_owned(),
            priority: t.text_of("Priority"),
            labels: t
                .child("Labels")
                .map(|l| l.all("Label").map(|x| x.text.trim().to_owned()).collect())
                .unwrap_or_default(),
            created_at: text("CreationDate")?,
            author: text("CreationAuthor")?,
            modified_at: t.text_of("ModifiedDate"),
            modified_by: t.text_of("ModifiedAuthor"),
            assigned_to: t.text_of("AssignedTo"),
            description: t.text_of("Description"),
            comments: Vec::new(),
            viewpoints: Vec::new(),
        };
        for c in t.child("Comments").iter().flat_map(|c| c.all("Comment")) {
            issue.comments.push(IssueComment {
                id: guid(c.attr("Guid"), name)?,
                date: c
                    .text_of("Date")
                    .ok_or_else(|| BcfError::Invalid(format!("missing:{name}:Date")))?,
                author: c.text_of("Author").unwrap_or_default(),
                text: c.text_of("Comment"),
                viewpoint_id: c
                    .child("Viewpoint")
                    .map(|v| guid(v.attr("Guid"), name))
                    .transpose()?,
            });
        }
        for vp in t
            .child("Viewpoints")
            .iter()
            .flat_map(|v| v.all("ViewPoint"))
        {
            let mut v = IssueViewpoint {
                id: guid(vp.attr("Guid"), name)?,
                camera: None,
                ifc_guids: Vec::new(),
                snapshot_asset_id: None,
            };
            if let Some(f) = vp.text_of("Viewpoint") {
                let path = format!("{dir}/{f}");
                let b = files
                    .get(&path)
                    .ok_or_else(|| BcfError::Invalid(format!("missing:{path}")))?;
                let vis = parse(b, &path, &mut elements)?;
                v.camera = camera(&vis)?;
                if let Some(sel) = vis.child("Components").and_then(|c| c.child("Selection")) {
                    v.ifc_guids = sel
                        .all("Component")
                        .filter_map(|c| c.attr("IfcGuid"))
                        .map(|g| g.trim().to_owned())
                        .filter(|g| !g.is_empty())
                        .collect();
                    objects = objects
                        .checked_sub(v.ifc_guids.len())
                        .ok_or(BcfError::TooLarge(path))?;
                }
            }
            if let Some(f) = vp.text_of("Snapshot") {
                // Capture absente, d'un autre format, illisible ou trop grande : laissée de côté.
                out.skipped_snapshots += 1;
                if let Some(b) = files.get(&format!("{dir}/{f}")) {
                    let clean = crate::metadata::strip(b, false).ok();
                    if let Some((mt, b)) = media_type(b).zip(clean) {
                        out.skipped_snapshots -= 1;
                        let id = sha256_hex(&b);
                        out.snapshots.entry(id.clone()).or_insert(Snapshot {
                            media_type: mt.to_owned(),
                            bytes: b,
                        });
                        v.snapshot_asset_id = Some(id);
                    }
                }
            }
            issue.viewpoints.push(v);
        }
        out.issues.push(issue);
    }
    Ok(out)
}
