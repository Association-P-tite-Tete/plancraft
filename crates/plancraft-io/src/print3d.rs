//! Maquette imprimable (S12.17) : solides fermés par booléens 3D, puis STL binaire ou 3MF.
//!
//! Chaque objet de la maquette (un niveau, une toiture) est décrit comme un arbre de solides
//! simples ([`Csg`]) : prismes droits d'une région en plan entre deux altitudes, enveloppes
//! convexes de points, unions et différences. [`solidify`] l'évalue avec Manifold (ADR 0001,
//! spike S00.8) : le résultat est un maillage fermé et orienté, sans arête non partagée
//! (REQ-02), même quand les solides se recouvrent (murs et planchers, baies traversantes).
//!
//! Les écrivains [`write_stl`] et [`write_3mf`] prennent des maillages en millimètres
//! d'impression. Le STL binaire est le format documenté d'origine (en-tête de 80 octets, nombre
//! de triangles, puis normale, trois sommets et un mot d'attribut par triangle) ; le 3MF suit la
//! spécification Core publique du 3MF Consortium (paquet ZIP, modèle XML en millimètres, un
//! objet par élément de la maquette).

use std::collections::HashMap;
use std::io::Write;

use manifold3d::{CrossSection, FillRule, Manifold};

/// Point en plan, en mm du projet.
pub type Point = [f64; 2];
/// Point dans l'espace, en mm.
pub type P3 = [f64; 3];

/// Arbre de solides.
#[derive(Debug, Clone, PartialEq)]
pub enum Csg {
    /// Prisme droit d'une région en plan (anneaux remplis pair-impair) de `z0` à `z1`.
    Prism {
        rings: Vec<Vec<Point>>,
        z0: f64,
        z1: f64,
    },
    /// Enveloppe convexe de points.
    Hull(Vec<P3>),
    /// Union.
    Union(Vec<Csg>),
    /// Premier solide privé des suivants.
    Difference(Box<Csg>, Vec<Csg>),
}

impl Csg {
    fn eval(&self) -> Manifold {
        match self {
            Csg::Prism { rings, z0, z1 } => {
                if z1 - z0 < 1e-6 || rings.is_empty() {
                    return Manifold::empty();
                }
                let cs = CrossSection::from_polygons_with_fill_rule(rings, FillRule::EvenOdd);
                Manifold::extrude(&cs, z1 - z0).translate(0.0, 0.0, *z0)
            }
            Csg::Hull(points) => {
                if points.len() < 4 {
                    Manifold::empty()
                } else {
                    Manifold::hull_pts(points)
                }
            }
            Csg::Union(items) => {
                let parts: Vec<Manifold> = items
                    .iter()
                    .map(Csg::eval)
                    .filter(|m| !m.is_empty())
                    .collect();
                match parts.len() {
                    0 => Manifold::empty(),
                    1 => parts.into_iter().next().unwrap_or_else(Manifold::empty),
                    _ => Manifold::batch_union(&parts),
                }
            }
            Csg::Difference(base, cuts) => {
                let base = base.eval();
                let cuts: Vec<Manifold> = cuts
                    .iter()
                    .map(Csg::eval)
                    .filter(|m| !m.is_empty())
                    .collect();
                if base.is_empty() || cuts.is_empty() {
                    base
                } else {
                    base.difference(&Manifold::batch_union(&cuts))
                }
            }
        }
    }
}

/// Maillage triangulé d'un objet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub vertices: Vec<P3>,
    /// Triangles tournés dans le sens trigonométrique vus de l'extérieur.
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// Volume enfermé (théorème de la divergence), en unités cubes.
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.vertices[i as usize]);
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum()
    }

    /// Boîte englobante `[min, max]`.
    pub fn bbox(&self) -> Option<[P3; 2]> {
        let first = *self.vertices.first()?;
        Some(self.vertices.iter().fold([first, first], |[lo, hi], q| {
            [
                [lo[0].min(q[0]), lo[1].min(q[1]), lo[2].min(q[2])],
                [hi[0].max(q[0]), hi[1].max(q[1]), hi[2].max(q[2])],
            ]
        }))
    }
}

/// Défaut d'un maillage censé être fermé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leak {
    /// Arête parcourue sans arête opposée (bord ouvert ou face mal orientée).
    OpenEdge([u32; 2]),
    /// Arête parcourue deux fois dans le même sens (faces retournées ou non manifold).
    DuplicateEdge([u32; 2]),
    /// Triangle dégénéré (deux sommets identiques).
    Degenerate(usize),
}

/// Contrôle d'étanchéité (REQ-02) : chaque arête orientée apparaît une fois et son opposée une
/// fois. Renvoie les défauts trouvés ; vide pour un maillage fermé et orienté.
pub fn leaks(mesh: &Mesh) -> Vec<Leak> {
    let mut out = Vec::new();
    let mut edges: HashMap<[u32; 2], usize> = HashMap::new();
    for (k, t) in mesh.triangles.iter().enumerate() {
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            out.push(Leak::Degenerate(k));
            continue;
        }
        for e in [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]] {
            *edges.entry(e).or_default() += 1;
        }
    }
    let mut sorted: Vec<_> = edges.iter().collect();
    sorted.sort();
    for (e, n) in sorted {
        if *n > 1 {
            out.push(Leak::DuplicateEdge(*e));
        } else if !edges.contains_key(&[e[1], e[0]]) {
            out.push(Leak::OpenEdge(*e));
        }
    }
    out
}

/// Évalue un objet et le met à l'échelle : coordonnées divisées par `scale` (1:`scale`), puis
/// décalées de `-origin / scale`. Renvoie `None` pour un solide vide.
pub fn solidify(name: &str, csg: &Csg, scale: f64, origin: P3) -> Option<Mesh> {
    let m = csg.eval();
    if m.is_empty() || m.status().is_err() {
        return None;
    }
    let (props, n, tris) = m.to_mesh_f64();
    let k = 1.0 / scale;
    let vertices = props
        .chunks(n.max(3))
        .map(|v| {
            [
                (v[0] - origin[0]) * k,
                (v[1] - origin[1]) * k,
                (v[2] - origin[2]) * k,
            ]
        })
        .collect();
    let triangles = tris
        .chunks(3)
        .map(|t| [t[0] as u32, t[1] as u32, t[2] as u32])
        .collect();
    Some(Mesh {
        name: name.to_owned(),
        vertices,
        triangles,
    })
}

fn normal(a: P3, b: P3, c: P3) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l < 1e-30 {
        [0.0; 3]
    } else {
        [(n[0] / l) as f32, (n[1] / l) as f32, (n[2] / l) as f32]
    }
}

/// STL binaire de tous les maillages (REQ-01) : le format n'a pas d'objets, ils sont mis bout à
/// bout dans le même fichier.
pub fn write_stl(meshes: &[Mesh]) -> Vec<u8> {
    let count: usize = meshes.iter().map(|m| m.triangles.len()).sum();
    let mut out = Vec::with_capacity(84 + 50 * count);
    let mut header = [b' '; 80];
    let title = b"PlanCraft";
    header[..title.len()].copy_from_slice(title);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    for m in meshes {
        for t in &m.triangles {
            let [a, b, c] = t.map(|i| m.vertices[i as usize]);
            for x in normal(a, b, c) {
                out.extend_from_slice(&x.to_le_bytes());
            }
            for q in [a, b, c] {
                for x in q {
                    out.extend_from_slice(&(x as f32).to_le_bytes());
                }
            }
            out.extend_from_slice(&0u16.to_le_bytes());
        }
    }
    out
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// Nombre écrit sans zéros inutiles (au micron près).
fn num(x: f64) -> String {
    let s = format!("{:.4}", if x.abs() < 5e-5 { 0.0 } else { x });
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_owned()
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;

/// Modèle XML 3MF : un objet par maillage, tous posés sur le plateau (REQ-01, REQ-04).
pub fn model_xml(meshes: &[Mesh]) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" \
         xml:lang=\"fr-FR\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n\
         <metadata name=\"Application\">PlanCraft</metadata>\n<resources>\n",
    );
    for (k, m) in meshes.iter().enumerate() {
        s.push_str(&format!(
            "<object id=\"{}\" type=\"model\" name=\"{}\">\n<mesh>\n<vertices>\n",
            k + 1,
            xml_escape(&m.name)
        ));
        for v in &m.vertices {
            s.push_str(&format!(
                "<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>\n",
                num(v[0]),
                num(v[1]),
                num(v[2])
            ));
        }
        s.push_str("</vertices>\n<triangles>\n");
        for t in &m.triangles {
            s.push_str(&format!(
                "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>\n",
                t[0], t[1], t[2]
            ));
        }
        s.push_str("</triangles>\n</mesh>\n</object>\n");
    }
    s.push_str("</resources>\n<build>\n");
    for k in 0..meshes.len() {
        s.push_str(&format!("<item objectid=\"{}\"/>\n", k + 1));
    }
    s.push_str("</build>\n</model>\n");
    s
}

/// Paquet 3MF (ZIP) : types de contenu, relation racine et modèle.
pub fn write_3mf(meshes: &[Mesh]) -> std::io::Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in [
        ("[Content_Types].xml", CONTENT_TYPES.to_owned()),
        ("_rels/.rels", RELS.to_owned()),
        ("3D/3dmodel.model", model_xml(meshes)),
    ] {
        zip.start_file(name, opts).map_err(std::io::Error::other)?;
        zip.write_all(body.as_bytes())?;
    }
    Ok(zip.finish().map_err(std::io::Error::other)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f64, y0: f64, s: f64) -> Vec<Point> {
        vec![[x0, y0], [x0 + s, y0], [x0 + s, y0 + s], [x0, y0 + s]]
    }

    #[test]
    fn prismes_recouvrants_unis_en_maillage_ferme() {
        let a = Csg::Prism {
            rings: vec![square(0.0, 0.0, 10.0)],
            z0: 0.0,
            z1: 10.0,
        };
        let b = Csg::Prism {
            rings: vec![square(5.0, 5.0, 10.0)],
            z0: 5.0,
            z1: 15.0,
        };
        let m = solidify("t", &Csg::Union(vec![a, b]), 1.0, [0.0; 3]).unwrap();
        assert!(leaks(&m).is_empty());
        assert!((m.volume() - (1000.0 + 1000.0 - 125.0)).abs() < 1e-6);
    }

    #[test]
    fn baie_traversante_et_echelle() {
        let wall = Csg::Prism {
            rings: vec![vec![
                [0.0, 0.0],
                [5000.0, 0.0],
                [5000.0, 200.0],
                [0.0, 200.0],
            ]],
            z0: 0.0,
            z1: 2500.0,
        };
        let hole = Csg::Prism {
            rings: vec![vec![
                [2000.0, -10.0],
                [3000.0, -10.0],
                [3000.0, 210.0],
                [2000.0, 210.0],
            ]],
            z0: 900.0,
            z1: 2100.0,
        };
        let m = solidify(
            "mur",
            &Csg::Difference(Box::new(wall), vec![hole]),
            100.0,
            [0.0; 3],
        )
        .unwrap();
        assert!(leaks(&m).is_empty());
        let [lo, hi] = m.bbox().unwrap();
        assert!((hi[0] - lo[0] - 50.0).abs() < 1e-9);
        let v = (5000.0 * 200.0 * 2500.0 - 1000.0 * 200.0 * 1200.0) / 1e6;
        assert!((m.volume() - v).abs() < 1e-6);
    }

    #[test]
    fn fuite_detectee() {
        let m = Mesh {
            name: "x".into(),
            vertices: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
        };
        assert_eq!(leaks(&m).len(), 3);
    }

    #[test]
    fn stl_et_3mf() {
        let m = solidify(
            "cube <1>",
            &Csg::Hull(vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 1.0],
                [0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
            ]),
            1.0,
            [0.0; 3],
        )
        .unwrap();
        let stl = write_stl(std::slice::from_ref(&m));
        assert_eq!(stl.len(), 84 + 50 * 12);
        assert_eq!(u32::from_le_bytes(stl[80..84].try_into().unwrap()), 12);
        let xml = model_xml(std::slice::from_ref(&m));
        assert!(xml.contains("name=\"cube &lt;1&gt;\""));
        assert_eq!(xml.matches("<triangle ").count(), 12);
        let bytes = write_3mf(&[m]).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert!(z.by_name("3D/3dmodel.model").is_ok());
        assert!(z.by_name("[Content_Types].xml").is_ok());
    }
}
