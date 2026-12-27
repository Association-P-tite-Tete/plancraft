//! Vignette d'un projet (S25.1/REQ-06) : plan du niveau principal en 256 × 192 pixels, écrite
//! par `project.save` dans l'archive (`thumbnail.png`) et montrée par l'écran d'accueil.
//!
//! Rendu logiciel ([`crate::raster`]) à basse résolution : pièces en aplat, murs en noir, sur
//! fond blanc. Même image sur toute machine, et assez rapide pour ne pas ralentir
//! l'enregistrement (piège connu de la story : moins de 200 ms).

use plancraft_model::{LevelKind, Project};

use crate::raster::{Canvas, Shape};

/// Fichier de la vignette dans l'archive `.plancraft`.
pub const THUMBNAIL_FILE: &str = "thumbnail.png";
/// Largeur de la vignette, en pixels.
pub const WIDTH: usize = 256;
/// Hauteur de la vignette, en pixels.
pub const HEIGHT: usize = 192;
/// Marge autour du plan, en pixels.
const MARGIN: f64 = 12.0;

const PAPER: [u8; 4] = [255, 255, 255, 255];
const ROOM: [u8; 4] = [226, 232, 240, 255];
const WALL: [u8; 4] = [31, 41, 55, 255];

/// Vignette PNG du projet : rez-de-chaussée (sinon premier niveau) vu de dessus.
pub fn thumbnail(p: &Project) -> Vec<u8> {
    let mut canvas = Canvas::sized(WIDTH, HEIGHT);
    let frame = vec![
        [0.0, 0.0],
        [WIDTH as f64, 0.0],
        [WIDTH as f64, HEIGHT as f64],
        [0.0, HEIGHT as f64],
    ];
    canvas.draw(&Shape {
        points: frame,
        closed: true,
        fill: Some(PAPER),
        stroke: None,
    });
    let level = p
        .levels
        .iter()
        .find(|l| l.kind == LevelKind::GroundFloor)
        .or_else(|| p.levels.first());
    let Some(level) = level else {
        return canvas.png();
    };
    let rooms: Vec<&Vec<[f64; 2]>> = level.rooms.iter().flat_map(|r| &r.polygon).collect();
    let walls = plancraft_geom::level_walls_typed(&level.walls, &p.wall_types);
    let wall_polys: Vec<&Vec<[f64; 2]>> = walls.pieces.iter().flatten().collect();
    let Some([x0, y0, x1, y1]) =
        plancraft_geom::bbox(rooms.iter().chain(&wall_polys).flat_map(|p| p.iter()))
    else {
        return canvas.png();
    };
    let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let scale = ((WIDTH as f64 - 2.0 * MARGIN) / w).min((HEIGHT as f64 - 2.0 * MARGIN) / h);
    let (ox, oy) = (
        (WIDTH as f64 - w * scale) / 2.0,
        (HEIGHT as f64 - h * scale) / 2.0,
    );
    // Plan en millimètres, y vers le haut ; image en pixels, y vers le bas.
    let to_px = |poly: &Vec<[f64; 2]>| -> Vec<[f64; 2]> {
        poly.iter()
            .map(|q| [ox + (q[0] - x0) * scale, oy + (y1 - q[1]) * scale])
            .collect()
    };
    for (polys, color) in [(&rooms, ROOM), (&wall_polys, WALL)] {
        for poly in polys.iter() {
            canvas.draw(&Shape {
                points: to_px(poly),
                closed: true,
                fill: Some(color),
                stroke: None,
            });
        }
    }
    canvas.png()
}
