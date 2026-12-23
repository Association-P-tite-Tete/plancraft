//! USDZ (S12.14) : scène 3D pour les visualiseurs de réalité augmentée des téléphones.
//!
//! La scène échangée ([`Model3`], la même que celle du glTF de S12.5 : mètres, axe vertical
//! +y) est écrite en USDA texte : un `Xform` par nœud, un `Mesh` triangulé par primitive, un
//! matériau `UsdPreviewSurface` par matériau (couleur, rugosité, métal, opacité, texture de
//! couleur lue par `UsdUVTexture`). L'archive USDZ est un ZIP non compressé dont le premier
//! fichier est la couche racine et dont chaque fichier commence à un multiple de 64 octets
//! (spécification publique du format de paquet USDZ) ; [`check`] le vérifie.
//!
//! [`fit`] borne la taille du fichier (REQ-04) : tant que l'archive dépasse le maximum, les
//! textures sont réduites de moitié ; si elle dépasse encore une fois les textures au plus
//! petit, l'export est refusé (REQ-06).

use std::fmt::Write as _;
use std::io::Write as _;

use crate::mesh::{Model3, Node, Texture};

/// Couche racine du paquet.
pub const ROOT: &str = "scene.usda";
/// Côté en dessous duquel une texture n'est plus réduite, en pixels.
pub const MIN_TEXTURE_SIDE: u32 = 16;
/// Alignement des fichiers dans l'archive, en octets.
pub const ALIGN: u64 = 64;

/// Nom de prim USD valide : lettres, chiffres et `_`, sans chiffre en tête.
fn ident(s: &str, fallback: &str) -> String {
    let mut out: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.is_empty() {
        out = fallback.to_owned();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

fn f(x: f64) -> String {
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.into()
    }
}

/// Chemin de la texture `k` dans le paquet.
pub fn texture_path(t: &Texture, k: usize) -> String {
    let ext = if t.media_type == "image/png" {
        "png"
    } else {
        "jpg"
    };
    format!("textures/texture-{}.{ext}", k + 1)
}

/// Couche USDA de la scène, coordonnées divisées par `scale` (1 : grandeur réelle).
pub fn usda(m: &Model3, root_name: &str, scale: f64) -> String {
    let root = ident(root_name, "Scene");
    let mut s = String::new();
    let _ = writeln!(
        s,
        "#usda 1.0\n(\n    defaultPrim = \"{root}\"\n    metersPerUnit = 1\n    upAxis = \"Y\"\n)\n"
    );
    let _ = writeln!(s, "def Xform \"{root}\" (\n    kind = \"component\"\n)\n{{");
    // Matériaux.
    s.push_str("    def Scope \"Materials\"\n    {\n");
    for (k, mat) in m.materials.iter().enumerate() {
        let path = format!("/{root}/Materials/M{k}");
        let [r, g, b, a] = mat.base_color.map(f64::from);
        let _ = writeln!(
            s,
            "        def Material \"M{k}\"\n        {{\n            token outputs:surface.connect = <{path}/Surface.outputs:surface>\n"
        );
        s.push_str(
            "            def Shader \"Surface\"\n            {\n                uniform token info:id = \"UsdPreviewSurface\"\n",
        );
        let texture = mat.texture.filter(|t| *t < m.textures.len());
        match texture {
            Some(_) => {
                let _ = writeln!(
                    s,
                    "                color3f inputs:diffuseColor.connect = <{path}/Texture.outputs:rgb>"
                );
            }
            None => {
                let _ = writeln!(
                    s,
                    "                color3f inputs:diffuseColor = ({}, {}, {})",
                    f(r),
                    f(g),
                    f(b)
                );
            }
        }
        let _ = writeln!(
            s,
            "                float inputs:roughness = {}\n                float inputs:metallic = {}\n                float inputs:opacity = {}\n                token outputs:surface\n            }}",
            f(f64::from(mat.roughness)),
            f(f64::from(mat.metallic)),
            f(a)
        );
        if let Some(t) = texture {
            let _ = writeln!(
                s,
                "\n            def Shader \"Texture\"\n            {{\n                uniform token info:id = \"UsdUVTexture\"\n                asset inputs:file = @{}@\n                float2 inputs:st.connect = <{path}/Uv.outputs:result>\n                token inputs:wrapS = \"repeat\"\n                token inputs:wrapT = \"repeat\"\n                float3 outputs:rgb\n            }}\n\n            def Shader \"Uv\"\n            {{\n                uniform token info:id = \"UsdPrimvarReader_float2\"\n                string inputs:varname = \"st\"\n                float2 outputs:result\n            }}",
                texture_path(&m.textures[t], t)
            );
        }
        s.push_str("        }\n");
    }
    s.push_str("    }\n");
    let mut counter = 0usize;
    for n in &m.nodes {
        node(&mut s, m, n, &root, 1, scale, &mut counter);
    }
    s.push_str("}\n");
    s
}

fn node(
    s: &mut String,
    m: &Model3,
    n: &Node,
    root: &str,
    depth: usize,
    scale: f64,
    counter: &mut usize,
) {
    let pad = "    ".repeat(depth);
    *counter += 1;
    let name = format!("{}_{}", ident(&n.name, "Node"), counter);
    let _ = writeln!(s, "\n{pad}def Xform \"{name}\"\n{pad}{{");
    let inner = "    ".repeat(depth + 1);
    for (k, p) in n.primitives.iter().enumerate() {
        if p.indices.len() < 3 || p.positions.is_empty() {
            continue;
        }
        let _ = writeln!(
            s,
            "{inner}def Mesh \"Mesh{k}\" (\n{inner}    prepend apiSchemas = [\"MaterialBindingAPI\"]\n{inner})\n{inner}{{"
        );
        let tris = p.indices.len() / 3;
        let _ = writeln!(
            s,
            "{inner}    int[] faceVertexCounts = [{}]",
            vec!["3"; tris].join(", ")
        );
        let idx: Vec<String> = p.indices[..tris * 3].iter().map(u32::to_string).collect();
        let _ = writeln!(
            s,
            "{inner}    int[] faceVertexIndices = [{}]",
            idx.join(", ")
        );
        let k_scale = 1.0 / scale;
        let pts: Vec<String> = p
            .positions
            .iter()
            .map(|q| {
                format!(
                    "({}, {}, {})",
                    f(f64::from(q[0]) * k_scale),
                    f(f64::from(q[1]) * k_scale),
                    f(f64::from(q[2]) * k_scale)
                )
            })
            .collect();
        let _ = writeln!(s, "{inner}    point3f[] points = [{}]", pts.join(", "));
        if p.uvs.len() == p.positions.len() {
            // glTF : origine en haut à gauche ; USD : en bas à gauche.
            let st: Vec<String> = p
                .uvs
                .iter()
                .map(|u| format!("({}, {})", f(f64::from(u[0])), f(1.0 - f64::from(u[1]))))
                .collect();
            let _ = writeln!(
                s,
                "{inner}    texCoord2f[] primvars:st = [{}] (\n{inner}        interpolation = \"vertex\"\n{inner}    )",
                st.join(", ")
            );
        }
        let _ = writeln!(
            s,
            "{inner}    uniform token subdivisionScheme = \"none\"\n{inner}    rel material:binding = </{root}/Materials/M{}>\n{inner}}}",
            p.material.min(m.materials.len().saturating_sub(1))
        );
    }
    for c in &n.children {
        node(s, m, c, root, depth + 1, scale, counter);
    }
    let _ = writeln!(s, "{pad}}}");
}

/// Paquet USDZ : couche racine puis textures, non compressés, alignés sur 64 octets.
pub fn write(m: &Model3, root_name: &str, scale: f64) -> std::io::Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .with_alignment(ALIGN as u16);
    zip.start_file(ROOT, opts).map_err(std::io::Error::other)?;
    zip.write_all(usda(m, root_name, scale).as_bytes())?;
    for (k, t) in m.textures.iter().enumerate() {
        zip.start_file(texture_path(t, k), opts)
            .map_err(std::io::Error::other)?;
        zip.write_all(&t.bytes)?;
    }
    Ok(zip.finish().map_err(std::io::Error::other)?.into_inner())
}

/// Contrôle d'un paquet USDZ : fichiers non compressés, données alignées sur 64 octets, couche
/// racine `.usda`/`.usdc`/`.usd` en premier. Renvoie les noms des fichiers dans l'ordre, ou un
/// code technique (`compressed:<nom>`, `unaligned:<nom>:<octet>`, `empty`, `root_not_first:<nom>`).
pub fn check(bytes: &[u8]) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut at = 0usize;
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]) as usize;
    let u32_at =
        |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    while at + 30 <= bytes.len() && u32_at(at) == 0x0403_4b50 {
        let method = u16_at(at + 8);
        let size = u32_at(at + 18) as usize;
        let n = u16_at(at + 26);
        let e = u16_at(at + 28);
        let name = String::from_utf8_lossy(&bytes[at + 30..at + 30 + n]).into_owned();
        let data = at + 30 + n + e;
        if method != 0 {
            return Err(format!("compressed:{name}"));
        }
        if !(data as u64).is_multiple_of(ALIGN) {
            return Err(format!("unaligned:{name}:{data}"));
        }
        names.push(name);
        at = data + size;
    }
    match names.first() {
        None => Err("empty".into()),
        Some(first)
            if !(first.ends_with(".usda")
                || first.ends_with(".usdc")
                || first.ends_with(".usd")) =>
        {
            Err(format!("root_not_first:{first}"))
        }
        Some(_) => Ok(names),
    }
}

/// Réduit de moitié chaque texture plus grande que [`MIN_TEXTURE_SIDE`] ; `false` si aucune
/// n'a pu l'être.
pub fn halve_textures(m: &mut Model3) -> bool {
    let mut changed = false;
    for t in &mut m.textures {
        let Ok(img) = image::load_from_memory(&t.bytes) else {
            continue;
        };
        if img.width().max(img.height()) <= MIN_TEXTURE_SIDE {
            continue;
        }
        let small = img.resize(
            (img.width() / 2).max(1),
            (img.height() / 2).max(1),
            image::imageops::FilterType::Triangle,
        );
        let mut out = std::io::Cursor::new(Vec::new());
        let format = if t.media_type == "image/png" {
            image::ImageFormat::Png
        } else {
            image::ImageFormat::Jpeg
        };
        let small = if format == image::ImageFormat::Jpeg {
            image::DynamicImage::ImageRgb8(small.to_rgb8())
        } else {
            small
        };
        if small.write_to(&mut out, format).is_ok() {
            t.bytes = out.into_inner();
            changed = true;
        }
    }
    changed
}

/// Paquet ajusté sous `max_bytes` (REQ-04) ; `Err(taille)` si même les textures au plus petit
/// ne suffisent pas (REQ-06). Renvoie aussi le nombre de réductions faites.
pub fn fit(
    mut m: Model3,
    root_name: &str,
    scale: f64,
    max_bytes: usize,
) -> std::io::Result<Result<(Vec<u8>, usize), usize>> {
    let mut reductions = 0;
    loop {
        let bytes = write(&m, root_name, scale)?;
        if bytes.len() <= max_bytes {
            return Ok(Ok((bytes, reductions)));
        }
        if !halve_textures(&mut m) {
            return Ok(Err(bytes.len()));
        }
        reductions += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Material, Primitive};

    fn triangle_model(texture: Option<Vec<u8>>) -> Model3 {
        let mut m = Model3::default();
        m.materials.push(Material {
            name: "bois".into(),
            base_color: [0.6, 0.4, 0.2, 1.0],
            roughness: 0.7,
            metallic: 0.0,
            texture: texture.as_ref().map(|_| 0),
        });
        if let Some(bytes) = texture {
            m.textures.push(Texture {
                name: "bois".into(),
                media_type: "image/png".into(),
                bytes,
            });
        }
        m.nodes.push(Node {
            name: "Rez-de-chaussée".into(),
            primitives: vec![Primitive {
                material: 0,
                positions: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 2.5, 0.0]],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                indices: vec![0, 1, 2],
            }],
            children: Vec::new(),
        });
        m
    }

    fn png(side: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(side, side, |x, y| {
            image::Rgb([
                (x * 7 % 256) as u8,
                (y * 13 % 256) as u8,
                ((x ^ y) % 256) as u8,
            ])
        });
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn couche_usda() {
        let s = usda(&triangle_model(None), "Maison", 50.0);
        assert!(s.starts_with("#usda 1.0"));
        assert!(s.contains("defaultPrim = \"Maison\""));
        assert!(s.contains("metersPerUnit = 1"));
        assert!(s.contains("upAxis = \"Y\""));
        assert!(s.contains("def Xform \"Rez_de_chauss_e_1\""));
        // 10 m au 1:50 = 0,2 m.
        assert!(s.contains("(0.2, 0, 0)"), "{s}");
        assert!(s.contains("color3f inputs:diffuseColor = (0.6, 0.4, 0.2)"));
        assert!(s.contains("float inputs:roughness = 0.7"));
        assert!(s.contains("rel material:binding = </Maison/Materials/M0>"));
    }

    #[test]
    fn paquet_aligne_et_texture() {
        let m = triangle_model(Some(png(64)));
        let bytes = write(&m, "Maison", 1.0).unwrap();
        let names = check(&bytes).unwrap();
        assert_eq!(names, ["scene.usda", "textures/texture-1.png"]);
        let s = usda(&m, "Maison", 1.0);
        assert!(s.contains("asset inputs:file = @textures/texture-1.png@"));
        assert!(s.contains("diffuseColor.connect"));
    }

    #[test]
    fn taille_bornee_puis_refus() {
        let m = triangle_model(Some(png(512)));
        let full = write(&m, "Maison", 1.0).unwrap().len();
        let (bytes, n) = fit(m.clone(), "Maison", 1.0, full / 4).unwrap().unwrap();
        assert!(bytes.len() <= full / 4);
        assert!(n >= 1);
        check(&bytes).unwrap();
        assert!(fit(m, "Maison", 1.0, 200).unwrap().is_err());
    }
}
