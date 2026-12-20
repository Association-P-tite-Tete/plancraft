//! Lecture des projets `.sh3d` (S12.6) : archive ZIP dont l'entrée `Home.xml` décrit le projet,
//! d'après la description XML publiée avec le format (documentation publique, sans reprise de
//! code).
//!
//! Le fichier compte en centimètres, axe Y vers le bas de l'écran, angles en radians dans le
//! sens horaire à l'écran. Ce module rend des millimètres dans le repère du projet (Y vers le
//! haut) et des angles en degrés dans le sens trigonométrique. Les modèles 3D et textures de
//! l'archive ne sont pas lus (licences inconnues).

use std::collections::BTreeMap;
use std::io::{Cursor, Read as _};

use quick_xml::events::{BytesStart, Event};
use quick_xml::XmlVersion;

/// Niveau du fichier.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub id: String,
    pub name: String,
    /// Altitude du sol, en mm.
    pub elevation: f64,
    pub floor_thickness: f64,
    /// Hauteur d'étage, en mm.
    pub height: f64,
    /// Ordre des niveaux de même altitude.
    pub elevation_index: i64,
}

/// Mur : axe du tracé, épaisseur, hauteur.
#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub level: Option<String>,
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub thickness: f64,
    /// Hauteur au départ ; absente : hauteur par défaut du fichier ou du niveau.
    pub height: Option<f64>,
    /// Hauteur à l'arrivée, si elle diffère (mur en pente).
    pub height_at_end: Option<f64>,
    /// Mur courbe (arc) : tracé ramené à la corde.
    pub arc: bool,
}

/// Pièce : contour et nom.
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    pub level: Option<String>,
    pub name: Option<String>,
    pub points: Vec<[f64; 2]>,
}

/// Meuble, porte ou fenêtre : boîte posée.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub level: Option<String>,
    pub name: String,
    pub catalog_id: Option<String>,
    /// Centre de l'emprise, en mm.
    pub center: [f64; 2],
    /// Largeur, profondeur, hauteur, en mm.
    pub size: [f64; 3],
    /// Hauteur du dessous au-dessus du sol, en mm (allège d'une fenêtre).
    pub elevation: f64,
    /// Orientation, degrés dans le sens trigonométrique (0 : le devant regarde vers −Y du
    /// projet, comme dans le fichier).
    pub angle_deg: f64,
    pub door_or_window: bool,
}

/// Contenu lu de `Home.xml`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Home {
    pub name: Option<String>,
    /// Hauteur des murs par défaut, en mm.
    pub wall_height: Option<f64>,
    pub levels: Vec<Level>,
    pub walls: Vec<Wall>,
    pub rooms: Vec<Room>,
    pub pieces: Vec<Piece>,
    /// Éléments lus mais non repris (lignes, cotes, textes, caméras…), par nom d'élément.
    pub ignored: BTreeMap<String, usize>,
}

/// Erreur de lecture : détail technique (`zip:…`, `no_home_xml`, `xml:…`, `attr:…`).
#[derive(Debug, Clone, PartialEq)]
pub struct Sh3dError(pub String);

const CM: f64 = 10.0;

struct Attrs(Vec<(String, String)>);

impl Attrs {
    fn of(e: &BytesStart) -> Result<Self, Sh3dError> {
        let mut v = Vec::new();
        for a in e.attributes() {
            let a = a.map_err(|e| Sh3dError(format!("xml:{e}")))?;
            let val = a
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|e| Sh3dError(format!("xml:{e}")))?;
            v.push((a.key.as_ref().to_owned(), val.into_owned()));
        }
        Ok(Self(v))
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    fn num(&self, k: &str) -> Result<Option<f64>, Sh3dError> {
        match self.get(k) {
            None => Ok(None),
            Some(v) => v
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .map(Some)
                .ok_or_else(|| Sh3dError(format!("attr:{k}"))),
        }
    }
    fn req(&self, k: &str) -> Result<f64, Sh3dError> {
        self.num(k)?.ok_or_else(|| Sh3dError(format!("attr:{k}")))
    }
    fn len(&self, k: &str) -> Result<Option<f64>, Sh3dError> {
        Ok(self.num(k)?.map(|v| v * CM))
    }
    fn point(&self, x: &str, y: &str) -> Result<[f64; 2], Sh3dError> {
        Ok([self.req(x)? * CM, -self.req(y)? * CM])
    }
}

fn piece(a: &Attrs, level: Option<&str>, door: bool) -> Result<Piece, Sh3dError> {
    let angle = a.num("angle")?.unwrap_or(0.0);
    Ok(Piece {
        level: a.get("level").or(level).map(str::to_owned),
        name: a.get("name").unwrap_or_default().to_owned(),
        catalog_id: a.get("catalogId").map(str::to_owned),
        center: a.point("x", "y")?,
        size: [
            a.req("width")? * CM,
            a.req("depth")? * CM,
            a.req("height")? * CM,
        ],
        elevation: a.len("elevation")?.unwrap_or(0.0),
        // Sens horaire à l'écran (Y vers le bas) = sens trigonométrique inversé.
        angle_deg: (-angle.to_degrees()).rem_euclid(360.0),
        door_or_window: door || a.get("doorOrWindow") == Some("true"),
    })
}

/// Lit `Home.xml` (sans l'archive).
pub fn read_xml(xml: &[u8]) -> Result<Home, Sh3dError> {
    let mut r = quick_xml::Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut home = Home::default();
    // Pile des éléments ouverts : nom et niveau hérité (groupes de meubles).
    let mut stack: Vec<(String, Option<String>)> = Vec::new();
    let mut room: Option<Room> = None;
    let mut seen_home = false;
    loop {
        let ev = r
            .read_event_into(&mut buf)
            .map_err(|e| Sh3dError(format!("xml:{e}")))?;
        let (e, empty) = match &ev {
            Event::Start(e) => (e.clone(), false),
            Event::Empty(e) => (e.clone(), true),
            Event::End(_) => {
                if let Some((name, _)) = stack.pop() {
                    if name == "room" {
                        if let Some(rm) = room.take() {
                            home.rooms.push(rm);
                        }
                    }
                }
                buf.clear();
                continue;
            }
            Event::Eof => break,
            _ => {
                buf.clear();
                continue;
            }
        };
        let name = String::from_utf8_lossy(e.name().as_ref().as_bytes()).into_owned();
        let a = Attrs::of(&e)?;
        let parent_level = stack.last().and_then(|(_, l)| l.clone());
        let in_room = stack.last().is_some_and(|(n, _)| n == "room");
        let mut level_here = parent_level.clone();
        match name.as_str() {
            "home" => {
                seen_home = true;
                home.name = a.get("name").map(str::to_owned);
                home.wall_height = a.len("wallHeight")?;
            }
            "level" if stack.len() == 1 => home.levels.push(Level {
                id: a.get("id").unwrap_or_default().to_owned(),
                name: a.get("name").unwrap_or_default().to_owned(),
                elevation: a.req("elevation")? * CM,
                floor_thickness: a.req("floorThickness")? * CM,
                height: a.req("height")? * CM,
                elevation_index: a.num("elevationIndex")?.unwrap_or(-1.0) as i64,
            }),
            "wall" => home.walls.push(Wall {
                level: a.get("level").map(str::to_owned),
                start: a.point("xStart", "yStart")?,
                end: a.point("xEnd", "yEnd")?,
                thickness: a.req("thickness")? * CM,
                height: a.len("height")?,
                height_at_end: a.len("heightAtEnd")?,
                arc: a.num("arcExtent")?.is_some_and(|x| x.abs() > 1e-6),
            }),
            "room" => {
                room = Some(Room {
                    level: a.get("level").map(str::to_owned),
                    name: a
                        .get("name")
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_owned),
                    points: Vec::new(),
                });
                if empty {
                    room = None;
                }
            }
            "point" if in_room => {
                if let Some(rm) = room.as_mut() {
                    rm.points.push(a.point("x", "y")?);
                }
            }
            "furnitureGroup" => {
                level_here = a.get("level").map(str::to_owned).or(parent_level.clone());
            }
            "pieceOfFurniture" | "light" | "shelfUnit" => {
                home.pieces.push(piece(&a, parent_level.as_deref(), false)?);
            }
            "doorOrWindow" => home.pieces.push(piece(&a, parent_level.as_deref(), true)?),
            "polyline" | "dimensionLine" | "label" | "camera" | "observerCamera" | "compass"
            | "backgroundImage"
                if stack.len() == 1 =>
            {
                *home.ignored.entry(name.clone()).or_default() += 1;
            }
            _ => {}
        }
        if !empty {
            stack.push((name, level_here));
        }
        buf.clear();
    }
    if !seen_home {
        return Err(Sh3dError("xml:no_home".into()));
    }
    Ok(home)
}

/// Lit une archive `.sh3d` : son entrée `Home.xml`.
pub fn read(bytes: &[u8]) -> Result<Home, Sh3dError> {
    let mut z =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| Sh3dError(format!("zip:{e}")))?;
    let mut f = z
        .by_name("Home.xml")
        .map_err(|_| Sh3dError("no_home_xml".into()))?;
    let mut xml = Vec::new();
    f.read_to_end(&mut xml)
        .map_err(|e| Sh3dError(format!("zip:{e}")))?;
    read_xml(&xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centimetres_et_axe_y() {
        let h = read_xml(br#"<?xml version='1.0'?>
<home wallHeight="250">
  <level id="l0" name="RDC" elevation="0" floorThickness="12" height="250"/>
  <furnitureGroup name="g" level="l0">
    <pieceOfFurniture name="Lit" x="100" y="50" width="160" depth="200" height="50" angle="1.5707963"/>
  </furnitureGroup>
  <wall id="w0" level="l0" xStart="0" yStart="0" xEnd="500" yEnd="0" thickness="20"/>
  <room level="l0" name="Salon"><point x="0" y="0"/><point x="500" y="0"/><point x="500" y="400"/></room>
  <label text="x"/>
</home>"#)
        .unwrap();
        assert_eq!(h.wall_height, Some(2500.0));
        assert_eq!(h.levels[0].height, 2500.0);
        assert_eq!(h.walls[0].end, [5000.0, -0.0]);
        assert_eq!(h.walls[0].thickness, 200.0);
        assert_eq!(h.rooms[0].points[2], [5000.0, -4000.0]);
        assert_eq!(h.pieces[0].level.as_deref(), Some("l0"));
        assert_eq!(h.pieces[0].center, [1000.0, -500.0]);
        assert!((h.pieces[0].angle_deg - 270.0).abs() < 1e-4);
        assert_eq!(h.ignored["label"], 1);
        assert!(read_xml(b"<other/>").is_err());
        assert!(read_xml(b"<home><wall xStart='a'/></home>").is_err());
    }
}
