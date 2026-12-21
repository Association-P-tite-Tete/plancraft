//! Maillages 3D échangés (S12.5) : écriture glTF 2.0 binaire (.glb) et OBJ/MTL, lecture glTF
//! (.glb, .gltf à données embarquées ou voisines) et OBJ/MTL.
//!
//! Le maillage échangé ([`Model3`]) suit la convention glTF : mètres, axe vertical +y, repère
//! direct. Le passage au repère du projet (millimètres, axe vertical +z) est fait par l'appelant.
//! Les matériaux sont en PBR métal/rugosité : couleur de base, rugosité, métal, texture de
//! couleur facultative (REQ-11).

use base64::Engine;

/// Image de texture : nom de fichier (sans dossier), type de média, octets.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub name: String,
    pub media_type: String,
    pub bytes: Vec<u8>,
}

/// Matériau PBR métal/rugosité.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub name: String,
    /// Couleur de base RVBA linéaire, de 0 à 1.
    pub base_color: [f32; 4],
    pub roughness: f32,
    pub metallic: f32,
    /// Texture de couleur de base (rang dans [`Model3::textures`]).
    pub texture: Option<usize>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: "default".into(),
            base_color: [0.8, 0.8, 0.8, 1.0],
            roughness: 0.8,
            metallic: 0.0,
            texture: None,
        }
    }
}

/// Triangles d'un même matériau.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Primitive {
    /// Rang dans [`Model3::materials`].
    pub material: usize,
    pub positions: Vec<[f32; 3]>,
    /// Coordonnées de texture (origine en haut à gauche, convention glTF) ; vide : aucune.
    pub uvs: Vec<[f32; 2]>,
    /// Trois indices par triangle.
    pub indices: Vec<u32>,
}

/// Nœud nommé : ses triangles et ses enfants.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub name: String,
    pub primitives: Vec<Primitive>,
    pub children: Vec<Node>,
}

impl Node {
    fn walk<'a>(&'a self, out: &mut Vec<&'a Node>) {
        out.push(self);
        for c in &self.children {
            c.walk(out);
        }
    }
}

/// Maillage échangé : arbre de nœuds, matériaux et textures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model3 {
    pub nodes: Vec<Node>,
    pub materials: Vec<Material>,
    pub textures: Vec<Texture>,
}

impl Model3 {
    /// Tous les nœuds, en profondeur d'abord.
    pub fn all_nodes(&self) -> Vec<&Node> {
        let mut out = Vec::new();
        for n in &self.nodes {
            n.walk(&mut out);
        }
        out
    }

    /// Nombre de triangles.
    pub fn triangles(&self) -> usize {
        self.all_nodes()
            .iter()
            .flat_map(|n| &n.primitives)
            .map(|p| p.indices.len() / 3)
            .sum()
    }

    /// Emprise `[min, max]` des sommets ; `None` sans sommet.
    pub fn bounds(&self) -> Option<[[f32; 3]; 2]> {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        let mut any = false;
        for n in self.all_nodes() {
            for q in n.primitives.iter().flat_map(|p| &p.positions) {
                any = true;
                for k in 0..3 {
                    lo[k] = lo[k].min(q[k]);
                    hi[k] = hi[k].max(q[k]);
                }
            }
        }
        any.then_some([lo, hi])
    }
}

/// Erreur de lecture d'un maillage.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshError {
    /// Ni glTF ni OBJ.
    Unsupported,
    /// Fichier abîmé ou non conforme : code du défaut (`no_triangles`…) ou message du lecteur.
    Invalid(String),
    /// Fichier voisin introuvable (tampon, matériau, texture).
    Missing(String),
}

/// Format d'un maillage lu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshKind {
    Glb,
    Gltf,
    Obj,
}

/// Format d'après le contenu, puis l'extension du nom.
pub fn sniff(bytes: &[u8], name: &str) -> Option<MeshKind> {
    if bytes.starts_with(b"glTF") {
        return Some(MeshKind::Glb);
    }
    let lower = name.to_ascii_lowercase();
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let trimmed = head.trim_start();
    if trimmed.starts_with('{') && head.contains("\"asset\"") {
        return Some(MeshKind::Gltf);
    }
    let obj_like = head
        .lines()
        .any(|l| l.starts_with("v ") || l.starts_with("f ") || l.starts_with("o "));
    if lower.ends_with(".obj") && obj_like {
        return Some(MeshKind::Obj);
    }
    if obj_like && !bytes.contains(&0) {
        return Some(MeshKind::Obj);
    }
    None
}

/// Type de média d'une image d'après ses premiers octets.
pub fn image_media_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else {
        None
    }
}

// --- Normales --------------------------------------------------------------------------------

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Normales par sommet : moyenne des normales des triangles qui le touchent (pondérée par
/// l'aire), unitaires ; `+y` pour un sommet isolé ou dégénéré.
pub fn normals(p: &Primitive) -> Vec<[f32; 3]> {
    let mut n = vec![[0.0f32; 3]; p.positions.len()];
    for t in p.indices.chunks_exact(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let f = cross(
            sub(p.positions[b], p.positions[a]),
            sub(p.positions[c], p.positions[a]),
        );
        for i in [a, b, c] {
            for k in 0..3 {
                n[i][k] += f[k];
            }
        }
    }
    n.into_iter()
        .map(|v| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if l > 1e-12 && l.is_finite() {
                [v[0] / l, v[1] / l, v[2] / l]
            } else {
                [0.0, 1.0, 0.0]
            }
        })
        .collect()
}

// --- Écriture glTF ---------------------------------------------------------------------------

const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;

struct Glb {
    bin: Vec<u8>,
    views: Vec<serde_json::Value>,
    accessors: Vec<serde_json::Value>,
}

impl Glb {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let mut v = serde_json::json!({
            "buffer": 0,
            "byteOffset": self.bin.len(),
            "byteLength": bytes.len(),
        });
        if let Some(t) = target {
            v["target"] = t.into();
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(v);
        self.views.len() - 1
    }

    fn floats<const N: usize>(&mut self, data: &[[f32; N]], kind: &str, bounds: bool) -> usize {
        let bytes: Vec<u8> = data
            .iter()
            .flat_map(|v| v.iter().flat_map(|x| x.to_le_bytes()))
            .collect();
        let view = self.view(&bytes, Some(ARRAY_BUFFER));
        let mut a = serde_json::json!({
            "bufferView": view,
            "componentType": FLOAT,
            "count": data.len(),
            "type": kind,
        });
        if bounds {
            let mut lo = [f32::INFINITY; N];
            let mut hi = [f32::NEG_INFINITY; N];
            for v in data {
                for k in 0..N {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
            a["min"] = lo.to_vec().into();
            a["max"] = hi.to_vec().into();
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ELEMENT_ARRAY_BUFFER));
        self.accessors.push(serde_json::json!({
            "bufferView": view,
            "componentType": UNSIGNED_INT,
            "count": data.len(),
            "type": "SCALAR",
        }));
        self.accessors.len() - 1
    }
}

fn round4(v: f32) -> f64 {
    (f64::from(v) * 10_000.0).round() / 10_000.0
}

/// Écrit le maillage en glTF 2.0 binaire (.glb), une scène dont les racines sont
/// `model.nodes` (REQ-01, REQ-04, REQ-11). Les primitives vides sont omises.
pub fn write_glb(model: &Model3) -> Vec<u8> {
    let mut g = Glb {
        bin: Vec::new(),
        views: Vec::new(),
        accessors: Vec::new(),
    };
    let mut nodes: Vec<serde_json::Value> = Vec::new();
    let mut meshes: Vec<serde_json::Value> = Vec::new();
    fn node(
        n: &Node,
        g: &mut Glb,
        nodes: &mut Vec<serde_json::Value>,
        meshes: &mut Vec<serde_json::Value>,
    ) -> usize {
        let at = nodes.len();
        nodes.push(serde_json::json!({ "name": n.name }));
        let prims: Vec<serde_json::Value> = n
            .primitives
            .iter()
            .filter(|p| !p.indices.is_empty() && !p.positions.is_empty())
            .map(|p| {
                let pos = g.floats(&p.positions, "VEC3", true);
                let nor = g.floats(&normals(p), "VEC3", false);
                let mut attrs = serde_json::json!({ "POSITION": pos, "NORMAL": nor });
                if p.uvs.len() == p.positions.len() {
                    attrs["TEXCOORD_0"] = g.floats(&p.uvs, "VEC2", false).into();
                }
                let ind = g.indices(&p.indices);
                serde_json::json!({
                    "attributes": attrs,
                    "indices": ind,
                    "material": p.material,
                    "mode": 4,
                })
            })
            .collect();
        if !prims.is_empty() {
            meshes.push(serde_json::json!({ "name": n.name, "primitives": prims }));
            nodes[at]["mesh"] = (meshes.len() - 1).into();
        }
        let children: Vec<usize> = n
            .children
            .iter()
            .map(|c| node(c, g, nodes, meshes))
            .collect();
        if !children.is_empty() {
            nodes[at]["children"] = children.into();
        }
        at
    }
    let roots: Vec<usize> = model
        .nodes
        .iter()
        .map(|n| node(n, &mut g, &mut nodes, &mut meshes))
        .collect();
    let mut images = Vec::new();
    let mut textures = Vec::new();
    for (i, t) in model.textures.iter().enumerate() {
        let view = g.view(&t.bytes, None);
        images.push(serde_json::json!({
            "name": t.name,
            "bufferView": view,
            "mimeType": t.media_type,
        }));
        textures.push(serde_json::json!({ "sampler": 0, "source": i }));
    }
    let materials: Vec<serde_json::Value> = model
        .materials
        .iter()
        .map(|m| {
            let mut pbr = serde_json::json!({
                "baseColorFactor": m.base_color.map(round4),
                "metallicFactor": round4(m.metallic.clamp(0.0, 1.0)),
                "roughnessFactor": round4(m.roughness.clamp(0.0, 1.0)),
            });
            if let Some(t) = m.texture.filter(|t| *t < model.textures.len()) {
                pbr["baseColorTexture"] = serde_json::json!({ "index": t });
            }
            let mut v = serde_json::json!({ "name": m.name, "pbrMetallicRoughness": pbr });
            if m.base_color[3] < 1.0 {
                v["alphaMode"] = "BLEND".into();
            }
            v
        })
        .collect();
    while !g.bin.len().is_multiple_of(4) {
        g.bin.push(0);
    }
    let mut json = serde_json::json!({
        "asset": { "version": "2.0", "generator": "PlanCraft" },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
    });
    if !meshes.is_empty() {
        json["meshes"] = meshes.into();
    }
    if !materials.is_empty() {
        json["materials"] = materials.into();
    }
    if !textures.is_empty() {
        json["textures"] = textures.into();
        json["images"] = images.into();
        json["samplers"] = serde_json::json!([{ "magFilter": 9729, "minFilter": 9987 }]);
    }
    if !g.accessors.is_empty() {
        json["accessors"] = g.accessors.into();
        json["bufferViews"] = g.views.into();
        json["buffers"] = serde_json::json!([{ "byteLength": g.bin.len() }]);
    }
    let mut text = serde_json::to_vec(&json).expect("JSON glTF");
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let has_bin = !g.bin.is_empty();
    let total = 12 + 8 + text.len() + if has_bin { 8 + g.bin.len() } else { 0 };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    if has_bin {
        out.extend_from_slice(&(g.bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&g.bin);
    }
    out
}

// --- Écriture OBJ ----------------------------------------------------------------------------

fn obj_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .collect();
    if t.is_empty() {
        "_".into()
    } else {
        t
    }
}

/// Écrit le maillage en OBJ et son fichier de matériaux MTL (REQ-02) : un groupe par nœud
/// (chemin des noms de nœuds), `mtllib` vers `mtl_name`. Les textures sont référencées par leur
/// nom, à écrire à côté. Rend `(obj, mtl)`.
pub fn write_obj(model: &Model3, mtl_name: &str) -> (String, String) {
    use std::fmt::Write;
    let mut obj = String::new();
    let _ = writeln!(obj, "# PlanCraft: metres, Y up");
    let _ = writeln!(obj, "mtllib {mtl_name}");
    let (mut nv, mut nt) = (1usize, 1usize);
    fn walk(
        n: &Node,
        path: &str,
        model: &Model3,
        obj: &mut String,
        nv: &mut usize,
        nt: &mut usize,
    ) {
        let name = if path.is_empty() {
            obj_name(&n.name)
        } else {
            format!("{path}/{}", obj_name(&n.name))
        };
        for p in n
            .primitives
            .iter()
            .filter(|p| !p.indices.is_empty() && !p.positions.is_empty())
        {
            let _ = writeln!(obj, "g {name}");
            if let Some(m) = model.materials.get(p.material) {
                let _ = writeln!(obj, "usemtl {}", obj_name(&m.name));
            }
            for q in &p.positions {
                let _ = writeln!(obj, "v {} {} {}", q[0], q[1], q[2]);
            }
            let has_uv = p.uvs.len() == p.positions.len();
            if has_uv {
                for t in &p.uvs {
                    let _ = writeln!(obj, "vt {} {}", t[0], 1.0 - t[1]);
                }
            }
            for nn in normals(p) {
                let _ = writeln!(obj, "vn {} {} {}", nn[0], nn[1], nn[2]);
            }
            for t in p.indices.chunks_exact(3) {
                let f = |i: u32| {
                    let v = *nv + i as usize;
                    if has_uv {
                        format!("{v}/{}/{v}", *nt + i as usize)
                    } else {
                        format!("{v}//{v}")
                    }
                };
                let _ = writeln!(obj, "f {} {} {}", f(t[0]), f(t[1]), f(t[2]));
            }
            *nv += p.positions.len();
            if has_uv {
                *nt += p.uvs.len();
            }
        }
        for c in &n.children {
            walk(c, &name, model, obj, nv, nt);
        }
    }
    for n in &model.nodes {
        walk(n, "", model, &mut obj, &mut nv, &mut nt);
    }
    let mut mtl = String::new();
    let _ = writeln!(mtl, "# PlanCraft: PBR, Pr = roughness, Pm = metallic");
    for m in &model.materials {
        let _ = writeln!(mtl, "newmtl {}", obj_name(&m.name));
        let c = m.base_color;
        let _ = writeln!(mtl, "Kd {} {} {}", c[0], c[1], c[2]);
        let _ = writeln!(mtl, "d {}", c[3]);
        // Brillance approchée depuis la rugosité.
        let r = m.roughness.clamp(0.02, 1.0);
        let _ = writeln!(mtl, "Ns {:.1}", (2.0 / (r * r) - 2.0).clamp(0.0, 1000.0));
        let _ = writeln!(mtl, "Pr {}", m.roughness);
        let _ = writeln!(mtl, "Pm {}", m.metallic);
        if let Some(t) = m.texture.and_then(|t| model.textures.get(t)) {
            let _ = writeln!(mtl, "map_Kd {}", t.name);
        }
    }
    (obj, mtl)
}

// --- Lecture glTF ----------------------------------------------------------------------------

fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let rest = uri.strip_prefix("data:")?;
    let (_, data) = rest.split_once(";base64,")?;
    base64::engine::general_purpose::STANDARD.decode(data).ok()
}

type Mat4 = [[f32; 4]; 4];

fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut m = [[0.0; 4]; 4];
    for (c, col) in m.iter_mut().enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    m
}

fn apply(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0; 3];
    for (r, o) in out.iter_mut().enumerate() {
        *o = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    }
    out
}

/// Analyse et valide un glTF. Le validateur de `gltf-json` 1.4.1 lit l'accesseur `POSITION` d'une
/// primitive avant d'avoir contrôlé son indice et panique s'il est hors limites (trouvé par le
/// fuzzing, S26.2) : les indices d'accesseurs des primitives sont contrôlés ici avant lui.
fn parse_gltf(bytes: &[u8]) -> Result<gltf::Gltf, MeshError> {
    let invalid = |e: gltf::Error| MeshError::Invalid(e.to_string());
    let g = gltf::Gltf::from_slice_without_validation(bytes).map_err(invalid)?;
    let json = g.document.into_json();
    let n = json.accessors.len();
    for mesh in &json.meshes {
        for prim in &mesh.primitives {
            let out_of_range = prim
                .attributes
                .values()
                .chain(prim.targets.iter().flatten().flat_map(|t| {
                    [&t.positions, &t.normals, &t.tangents]
                        .into_iter()
                        .flatten()
                }))
                .chain(prim.indices.iter())
                .any(|i| i.value() >= n);
            if out_of_range {
                return Err(MeshError::Invalid("accessor_out_of_range".into()));
            }
        }
    }
    // `Image::source` déballe `uri` (image sans `bufferView`) ou `mimeType` (image dans un
    // `bufferView`) sans que le validateur les ait exigés : une image sans l'un ni l'autre fait
    // paniquer la lecture (trouvé par le fuzzing nocturne).
    let image_ok = |i: &gltf::json::Image| match i.buffer_view {
        Some(_) => i.mime_type.is_some(),
        None => i.uri.is_some(),
    };
    if !json.images.iter().all(image_ok) {
        return Err(MeshError::Invalid("image_source".into()));
    }
    let document = gltf::Document::from_json(json).map_err(invalid)?;
    Ok(gltf::Gltf {
        document,
        blob: g.blob,
    })
}

/// Refuse les types d'accesseurs que les lecteurs de `gltf` ne savent pas lire : ils
/// paniquent (`unreachable!`) sur un type d'index ou de coordonnées de texture invalide.
fn check_reader_types(p: &gltf::Primitive<'_>) -> Result<(), MeshError> {
    use gltf::accessor::{DataType, Dimensions};
    let bad = |what: &str| Err(MeshError::Invalid(format!("{what}_accessor_type")));
    // Pas plus petit qu'un élément, ou accesseur vide : les itérateurs de `gltf` paniquent
    // (`split_at`, `count - 1`).
    let layout_ok = |a: &gltf::Accessor<'_>| {
        let elem = a.size();
        let stride_ok = |v: Option<gltf::buffer::View<'_>>, size: usize| {
            v.and_then(|v| v.stride()).is_none_or(|s| s >= size)
        };
        a.count() > 0
            && stride_ok(a.view(), elem)
            && a.sparse().is_none_or(|sp| {
                sp.count() > 0
                    && stride_ok(Some(sp.values().view()), elem)
                    && stride_ok(Some(sp.indices().view()), sp.indices().index_type().size())
            })
    };
    for (_, a) in p.attributes() {
        if !layout_ok(&a) {
            return Err(MeshError::Invalid("accessor_layout".into()));
        }
    }
    if p.indices().is_some_and(|a| !layout_ok(&a)) {
        return Err(MeshError::Invalid("accessor_layout".into()));
    }
    if let Some(a) = p.indices() {
        if a.dimensions() != Dimensions::Scalar
            || !matches!(a.data_type(), DataType::U8 | DataType::U16 | DataType::U32)
        {
            return bad("indices");
        }
    }
    if let Some(a) = p.get(&gltf::Semantic::Positions) {
        if a.dimensions() != Dimensions::Vec3 || a.data_type() != DataType::F32 {
            return bad("position");
        }
    }
    if let Some(a) = p.get(&gltf::Semantic::TexCoords(0)) {
        if a.dimensions() != Dimensions::Vec2
            || !matches!(a.data_type(), DataType::U8 | DataType::U16 | DataType::F32)
        {
            return bad("texcoord");
        }
    }
    Ok(())
}

/// Lit un glTF (.glb, ou .gltf JSON) ; `resolve` lit un fichier voisin (tampon, image) par son
/// URI relative. Les maillages des nœuds de la scène par défaut sont mis à plat dans leur repère
/// monde : un nœud par instance de maillage.
pub fn read_gltf(
    bytes: &[u8],
    resolve: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
) -> Result<Model3, MeshError> {
    let g = parse_gltf(bytes)?;
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    for b in g.buffers() {
        let data = match b.source() {
            gltf::buffer::Source::Bin => g
                .blob
                .clone()
                .ok_or_else(|| MeshError::Invalid("missing_binary_chunk".into()))?,
            gltf::buffer::Source::Uri(uri) => match data_uri(uri) {
                Some(d) => d,
                None => resolve(uri).ok_or_else(|| MeshError::Missing(uri.to_owned()))?,
            },
        };
        if data.len() < b.length() {
            return Err(MeshError::Invalid("buffer_too_short".into()));
        }
        buffers.push(data);
    }
    let mut model = Model3::default();
    // Textures : une par image utilisée en couleur de base.
    let mut texture_of_image: Vec<Option<usize>> = vec![None; g.images().len()];
    for (i, img) in g.images().enumerate() {
        let (bytes, name) = match img.source() {
            gltf::image::Source::View { view, .. } => {
                let buf = &buffers[view.buffer().index()];
                let start = view.offset();
                let end = start + view.length();
                let data = buf
                    .get(start..end)
                    .ok_or_else(|| MeshError::Invalid("image_out_of_buffer".into()))?;
                (data.to_vec(), format!("texture-{i}"))
            }
            gltf::image::Source::Uri { uri, .. } => {
                let data = match data_uri(uri) {
                    Some(d) => d,
                    None => resolve(uri).ok_or_else(|| MeshError::Missing(uri.to_owned()))?,
                };
                let base = uri.rsplit('/').next().unwrap_or(uri);
                let base = if uri.starts_with("data:") {
                    format!("texture-{i}")
                } else {
                    base.split('.').next().unwrap_or(base).to_owned()
                };
                (data, base)
            }
        };
        let Some(media) = image_media_type(&bytes) else {
            continue;
        };
        let ext = if media == "image/png" { "png" } else { "jpg" };
        model.textures.push(Texture {
            name: format!("{name}.{ext}"),
            media_type: media.into(),
            bytes,
        });
        texture_of_image[i] = Some(model.textures.len() - 1);
    }
    for m in g.materials() {
        let pbr = m.pbr_metallic_roughness();
        model.materials.push(Material {
            name: m.name().map_or_else(
                || format!("material-{}", m.index().unwrap_or(0)),
                str::to_owned,
            ),
            base_color: pbr.base_color_factor(),
            roughness: pbr.roughness_factor(),
            metallic: pbr.metallic_factor(),
            texture: pbr
                .base_color_texture()
                .and_then(|t| texture_of_image[t.texture().source().index()]),
        });
    }
    let default_material = model.materials.len();
    let mut used_default = false;
    let scene = g.default_scene().or_else(|| g.scenes().next());
    let roots: Vec<gltf::Node> = match &scene {
        Some(s) => s.nodes().collect(),
        None => g.nodes().collect(),
    };
    let identity: Mat4 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut stack: Vec<(gltf::Node, Mat4, usize)> =
        roots.into_iter().map(|n| (n, identity, 0)).collect();
    while let Some((n, parent, depth)) = stack.pop() {
        if depth > 64 {
            return Err(MeshError::Invalid("node_tree_too_deep".into()));
        }
        let world = mul(&parent, &n.transform().matrix());
        if let Some(mesh) = n.mesh() {
            let mut node = Node {
                name: n
                    .name()
                    .or(mesh.name())
                    .map_or_else(|| format!("node-{}", n.index()), str::to_owned),
                ..Node::default()
            };
            for p in mesh.primitives() {
                if p.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                check_reader_types(&p)?;
                let reader = p.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
                let Some(pos) = reader.read_positions() else {
                    continue;
                };
                let positions: Vec<[f32; 3]> = pos.map(|q| apply(&world, q)).collect();
                let indices: Vec<u32> = match reader.read_indices() {
                    Some(ix) => ix.into_u32().collect(),
                    None => (0..positions.len() as u32).collect(),
                };
                if indices.iter().any(|i| *i as usize >= positions.len()) {
                    return Err(MeshError::Invalid("index_out_of_range".into()));
                }
                let uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|t| t.into_f32().collect())
                    .unwrap_or_default();
                let material = match p.material().index() {
                    Some(i) => i,
                    None => {
                        used_default = true;
                        default_material
                    }
                };
                node.primitives.push(Primitive {
                    material,
                    uvs: if uvs.len() == positions.len() {
                        uvs
                    } else {
                        Vec::new()
                    },
                    positions,
                    indices: indices[..indices.len() / 3 * 3].to_vec(),
                });
            }
            if !node.primitives.is_empty() {
                model.nodes.push(node);
            }
        }
        for c in n.children() {
            stack.push((c, world, depth + 1));
        }
    }
    if used_default {
        model.materials.push(Material::default());
    }
    if model.triangles() == 0 {
        return Err(MeshError::Invalid("no_triangles".into()));
    }
    Ok(model)
}

// --- Lecture OBJ -----------------------------------------------------------------------------

/// Lit un OBJ et ses fichiers MTL et textures voisins (lus par `resolve`). Les faces sont
/// triangulées ; un objet OBJ donne un nœud.
pub fn read_obj(
    bytes: &[u8],
    resolve: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
) -> Result<Model3, MeshError> {
    let opts = tobj::LoadOptions {
        single_index: true,
        triangulate: true,
        ignore_points: true,
        ignore_lines: true,
    };
    let mut reader = std::io::BufReader::new(bytes);
    let (loaded, missing) = {
        let missing: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
        let cell = std::cell::RefCell::new(&mut *resolve);
        let loaded = tobj::load_obj_buf(&mut reader, &opts, |p| {
            let name = p.to_string_lossy().into_owned();
            let found = (cell.borrow_mut())(&name);
            match found {
                Some(m) => tobj::load_mtl_buf(&mut std::io::BufReader::new(m.as_slice())),
                None => {
                    *missing.borrow_mut() = Some(name);
                    Err(tobj::LoadError::OpenFileFailed)
                }
            }
        });
        (loaded, missing.into_inner())
    };
    let (models, materials) = loaded.map_err(|e| MeshError::Invalid(e.to_string()))?;
    let materials = materials.unwrap_or_default();
    let mut model = Model3::default();
    for m in &materials {
        let texture = match &m.diffuse_texture {
            Some(t) => match resolve(t) {
                Some(bytes) => image_media_type(&bytes).map(|media| {
                    let base = t.rsplit(['/', '\\']).next().unwrap_or(t).to_owned();
                    model.textures.push(Texture {
                        name: base,
                        media_type: media.into(),
                        bytes,
                    });
                    model.textures.len() - 1
                }),
                None => return Err(MeshError::Missing(t.clone())),
            },
            None => None,
        };
        let d = m.diffuse.unwrap_or([0.8, 0.8, 0.8]);
        let roughness = m
            .shininess
            .map_or(0.8, |ns| (2.0 / (ns.max(0.0) + 2.0)).sqrt())
            .clamp(0.0, 1.0);
        model.materials.push(Material {
            name: m.name.clone(),
            base_color: [d[0], d[1], d[2], m.dissolve.unwrap_or(1.0)],
            roughness,
            metallic: 0.0,
            texture,
        });
    }
    let default_material = model.materials.len();
    let mut used_default = false;
    for m in models {
        let mesh = &m.mesh;
        let positions: Vec<[f32; 3]> = mesh
            .positions
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        let uvs: Vec<[f32; 2]> = mesh
            .texcoords
            .chunks_exact(2)
            .map(|c| [c[0], 1.0 - c[1]])
            .collect();
        if mesh.indices.iter().any(|i| *i as usize >= positions.len()) {
            return Err(MeshError::Invalid("index_out_of_range".into()));
        }
        let material = match mesh.material_id {
            Some(i) if i < default_material => i,
            _ => {
                used_default = true;
                default_material
            }
        };
        model.nodes.push(Node {
            name: if m.name.is_empty() {
                "object".into()
            } else {
                m.name.clone()
            },
            primitives: vec![Primitive {
                material,
                uvs: if uvs.len() == positions.len() {
                    uvs
                } else {
                    Vec::new()
                },
                positions,
                indices: mesh.indices.clone(),
            }],
            children: Vec::new(),
        });
    }
    if used_default {
        model.materials.push(Material::default());
    }
    if let Some(m) = missing {
        if model.triangles() == 0 {
            return Err(MeshError::Missing(m));
        }
    }
    if model.triangles() == 0 {
        return Err(MeshError::Invalid("no_triangles".into()));
    }
    Ok(model)
}

/// Lit un maillage glTF ou OBJ d'après son contenu et son nom.
pub fn read(
    bytes: &[u8],
    name: &str,
    resolve: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
) -> Result<Model3, MeshError> {
    match sniff(bytes, name).ok_or(MeshError::Unsupported)? {
        MeshKind::Glb | MeshKind::Gltf => read_gltf(bytes, resolve),
        MeshKind::Obj => read_obj(bytes, resolve),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Model3 {
        let p = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        Model3 {
            nodes: vec![Node {
                name: "niveau".into(),
                primitives: vec![],
                children: vec![Node {
                    name: "mur".into(),
                    primitives: vec![Primitive {
                        material: 0,
                        positions: p.to_vec(),
                        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                        indices: vec![0, 1, 2, 0, 2, 3],
                    }],
                    children: vec![],
                }],
            }],
            materials: vec![Material {
                name: "bois".into(),
                base_color: [0.6, 0.4, 0.2, 1.0],
                roughness: 0.7,
                metallic: 0.0,
                texture: None,
            }],
            textures: vec![],
        }
    }

    #[test]
    fn glb_aller_retour() {
        let m = cube();
        let bytes = write_glb(&m);
        assert!(bytes.starts_with(b"glTF"));
        assert_eq!(bytes.len() % 4, 0);
        let back = read_gltf(&bytes, &mut |_| None).unwrap();
        assert_eq!(back.triangles(), 2);
        assert_eq!(back.materials[0].name, "bois");
        assert!((back.materials[0].roughness - 0.7).abs() < 1e-4);
        assert_eq!(back.nodes[0].primitives[0].uvs.len(), 4);
    }

    #[test]
    fn obj_aller_retour() {
        let m = cube();
        let (obj, mtl) = write_obj(&m, "x.mtl");
        let back = read_obj(obj.as_bytes(), &mut |n| {
            (n == "x.mtl").then(|| mtl.clone().into_bytes())
        })
        .unwrap();
        assert_eq!(back.triangles(), 2);
        assert_eq!(back.materials[0].name, "bois");
        assert!((back.materials[0].base_color[0] - 0.6).abs() < 1e-4);
    }

    #[test]
    fn format_reconnu() {
        assert_eq!(sniff(b"glTF\x02\0\0\0", "a.glb"), Some(MeshKind::Glb));
        assert_eq!(sniff(b"v 0 0 0\nf 1 1 1\n", "a.obj"), Some(MeshKind::Obj));
        assert_eq!(sniff(b"\x89PNG\r\n", "a.png"), None);
    }
}
