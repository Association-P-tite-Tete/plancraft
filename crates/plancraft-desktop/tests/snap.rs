//! S24.18 : accrochages réglables du geste, Alt, grille, repères et symbole d'accroche, pilotés
//! comme le fait la coquille.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::{Desktop, Pointer};
use plancraft_render::gpu::Adapter;
use plancraft_render::snap::SnapKind;
use serde_json::{json, Value};

fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-accroche-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Projet ouvert avec un mur de 4 m, outil Plancher (polygone, moteur des gestes).
fn app(dir: &Dir) -> (Desktop, String, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Accroches").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    d.set_tool("slab").unwrap();
    (d, doc, level)
}

/// Curseur au point `world` (mm), décalé de `px` pixels.
fn hover(d: &mut Desktop, world: [f64; 2], px: [f64; 2]) {
    let s = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move([s[0] + px[0], s[1] + px[1]]))
        .unwrap();
}

/// REQ-07 : Alt maintenu près d'une extrémité : point brut conservé.
#[test]
fn req07_alt_suspend_les_accrochages() {
    let _g = gpu();
    let dir = Dir::new("alt");
    let (mut d, _, _) = app(&dir);
    hover(&mut d, [0.0, 0.0], [3.0, 2.0]);
    let (kind, p) = d.snapped().expect("accroché");
    assert_eq!(kind, SnapKind::Endpoint);
    assert_eq!(p, [0.0, 0.0]);
    d.set_snap_suspended(true);
    hover(&mut d, [0.0, 0.0], [3.0, 2.0]);
    assert!(d.snapped().is_none());
    d.set_snap_suspended(false);
    hover(&mut d, [0.0, 0.0], [3.0, 2.0]);
    assert!(d.snapped().is_some());
}

/// REQ-02, REQ-05 : `snap.set {angle_deg: 45}`, le tracé suit 0°, 45° ou 90° ; F10 coupe
/// l'accrochage d'angle.
#[test]
fn req05_angle_au_pas_regle_et_f10() {
    let _g = gpu();
    let dir = Dir::new("angle");
    let (mut d, doc, _) = app(&dir);
    d.execute("snap.set", json!({ "doc": doc, "angle_deg": 45 }))
        .unwrap();
    d.set_tool("slab").unwrap();
    let s = d.to_screen([1000.0, 3000.0]).unwrap();
    d.pointer(Pointer::Move(s)).unwrap();
    d.pointer(Pointer::Click(s)).unwrap();
    // Direction à ~40° depuis le premier point : contrainte à 45°.
    let a = 40f64.to_radians();
    hover(
        &mut d,
        [1000.0 + 2000.0 * a.cos(), 3000.0 + 2000.0 * a.sin()],
        [0.0, 0.0],
    );
    let (kind, p) = d.snapped().unwrap();
    assert_eq!(kind, SnapKind::Angle);
    let deg = (p[1] - 3000.0).atan2(p[0] - 1000.0).to_degrees();
    assert!((deg - 45.0).abs() < 1e-6, "{deg}");
    d.key("F10").unwrap();
    let got = d.execute("snap.get", json!({ "doc": doc })).unwrap();
    assert_eq!(got["modes"]["angle"], false);
    hover(
        &mut d,
        [1000.0 + 2000.0 * a.cos(), 3000.0 + 2000.0 * a.sin()],
        [0.0, 0.0],
    );
    assert_ne!(d.snapped().map(|s| s.0), Some(SnapKind::Angle));
}

/// REQ-04, REQ-06 : symbole d'accroche et grille dessinés sur l'image de la vue ; F9 bascule
/// la grille.
#[test]
fn req04_req06_symbole_et_grille() {
    let _g = gpu();
    let dir = Dir::new("dessin");
    let (mut d, doc, _) = app(&dir);
    let Ok(Some(img)) = d.frame() else {
        assert!(
            std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu indisponible"
        );
        return;
    };
    let plain = img.rgba.clone();
    d.key("F9").unwrap();
    let s = d.execute("snap.get", json!({ "doc": doc })).unwrap();
    assert_eq!(
        (s["grid_visible"].clone(), s["modes"]["grid"].clone()),
        (json!(true), json!(true))
    );
    let grid = d.frame().unwrap().unwrap().rgba.clone();
    assert_ne!(plain, grid, "grille dessinée");
    // Milieu du mur : symbole (triangle) au point accroché.
    d.key("F9").unwrap();
    hover(&mut d, [2000.0, 0.0], [2.0, 2.0]);
    assert_eq!(d.snapped().unwrap().0, SnapKind::Midpoint);
    let marked = d.frame().unwrap().unwrap().rgba.clone();
    let c = d.to_screen([2000.0, 0.0]).unwrap();
    let w = 800usize;
    let changed = (-7i64..=7)
        .flat_map(|dy| (-7i64..=7).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| {
            let (x, y) = ((c[0] as i64 + dx) as usize, (c[1] as i64 + dy) as usize);
            let i = (y * w + x) * 4;
            plain[i..i + 4] != marked[i..i + 4]
        })
        .count();
    assert!(
        changed > 10,
        "symbole autour du point accroché ({changed} pixels)"
    );
}

/// REQ-08, REQ-09 : un repère s'accroche mais n'est dans aucun export. Les repères ne sont
/// jamais dans la scène (surimpression de la vue interactive) : PDF, SVG et feuilles, qui
/// partent de la scène comme le DXF, ne peuvent pas les voir.
#[test]
fn req09_repere_hors_exports() {
    let _g = gpu();
    let dir = Dir::new("export");
    let (mut d, doc, level) = app(&dir);
    let out = |d: &mut Desktop, name: &str, ext: &str| {
        let path = dir.0.join(format!("plan-{name}.{ext}"));
        d.execute(
            &format!("export.{ext}"),
            json!({ "doc": doc, "path": path.to_string_lossy() }),
        )
        .unwrap();
        std::fs::read(path).unwrap()
    };
    let dxf = out(&mut d, "avant", "dxf");
    d.execute(
        "guide.create",
        json!({ "doc": doc, "level_id": level, "from": [0.0, 1500.0], "angle_deg": 0 }),
    )
    .unwrap();
    d.set_tool("slab").unwrap();
    hover(&mut d, [2500.0, 1500.0], [0.0, 3.0]);
    assert_eq!(d.snapped().unwrap(), (SnapKind::Guide, [2500.0, 1500.0]));
    assert_eq!(out(&mut d, "apres", "dxf"), dxf, "DXF sans repère");
}
