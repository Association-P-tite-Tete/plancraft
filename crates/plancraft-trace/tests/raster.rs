//! Chaîne complète sur un fond synthétique : image → bords → traits → candidats murs.

use plancraft_trace::lines::{from_edges, to_project, LineKind, LineParams};
use plancraft_trace::lsd::{detect, GrayImage, Params};
use plancraft_trace::walls::{candidates, WallParams};

/// Rectangle `[x0, x1] × [y0, y1]` (pixels) tracé d'un trait de `w` pixels.
fn rect_outline(img: &mut GrayImage, x0: usize, y0: usize, x1: usize, y1: usize, w: usize) {
    for y in y0..y1 + w {
        for x in x0..x1 + w {
            let on = y < y0 + w || y >= y1 || x < x0 + w || x >= x1;
            if on {
                img.set(x, y, 0.0);
            }
        }
    }
}

#[test]
fn rectangle_trace_au_trait() {
    // 20 mm par pixel : murs extérieurs 10 × 8 m, épaisseur 200 (10 px), traits de 2 px.
    let mut img = GrayImage::blank(620, 520);
    rect_outline(&mut img, 50, 50, 550, 450, 2);
    rect_outline(&mut img, 60, 60, 540, 440, 2);
    let edges = detect(&img, &Params::default());
    let lines = from_edges(&edges, &LineParams::default());
    let strokes: Vec<_> = lines
        .iter()
        .filter(|l| l.kind == LineKind::Stroke)
        .collect();
    assert_eq!(strokes.len(), 8, "{lines:#?}");
    let mm = to_project(&lines, |p| [p[0] * 20.0, -p[1] * 20.0], 20.0);
    let walls = candidates(&mm, &WallParams::default());
    assert_eq!(walls.len(), 4, "{walls:#?}");
    for w in &walls {
        assert!((w.thickness - 200.0).abs() <= 10.0, "{w:?}");
    }
}
