//! Vues de phase (S16.1) : habillage de la scène selon l'état de chaque objet (existant
//! conservé, démoli, neuf) et légende des phases.
//!
//! La vue filtre et habille, sans toucher aux objets (INV-2) : le filtrage par phase est fait
//! par `plancraft_commands::phase::visible_project` (pièces recalculées comprises, REQ-09),
//! l'habillage ici, d'après le code graphique du projet (pack pays, à défaut l'usage français,
//! puis styles du projet).

use std::collections::BTreeMap;

use plancraft_commands::phase::ResolvedStyle;
use plancraft_commands::view::Dash;
use plancraft_model::{PhaseHatch, PhaseLine, PhaseState, Project, ProjectId, ViewPhase};

use crate::scene::{base_category, Item, PhaseLook, Point, Scene, Shape};
use crate::text::{self, Align};

/// Apparence d'un style de phase.
pub fn look(s: &ResolvedStyle) -> PhaseLook {
    PhaseLook {
        color: s.rgba(),
        dash: match s.line {
            PhaseLine::Solid => Dash::Solid,
            PhaseLine::Dashed => Dash::Dashed {
                on_mm: 3.0,
                off_mm: 1.5,
            },
            PhaseLine::Dotted => Dash::Dashed {
                on_mm: 0.4,
                off_mm: 0.8,
            },
        },
        hatch: s.hatch,
    }
}

/// Apparences du code graphique du projet, par état.
pub fn looks(p: &Project) -> BTreeMap<String, PhaseLook> {
    plancraft_commands::phase::code(p)
        .iter()
        .map(|(state, s)| (state.as_str().to_owned(), look(s)))
        .collect()
}

/// Empreinte d'une apparence : un style changé refait le pavage.
fn look_fingerprint(l: &PhaseLook) -> u64 {
    let dash = match l.dash {
        Dash::Solid => 0u64,
        Dash::Dashed { on_mm, off_mm } => on_mm.to_bits() ^ off_mm.to_bits().rotate_left(17),
    };
    let color = u64::from(u32::from_le_bytes(l.color));
    let hatch = match l.hatch {
        PhaseHatch::None => 1u64,
        PhaseHatch::Solid => 2,
        PhaseHatch::Diagonal => 3,
        PhaseHatch::Cross => 4,
    };
    (color.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ dash ^ hatch.rotate_left(40)).max(1)
}

/// Habille la scène `scene`, tirée du projet `p` déjà réduit à la phase de la vue, avec le code
/// graphique des phases (REQ-03 à REQ-06). L'état des lieux (REQ-02) se dessine sans code : il
/// montre l'existant tel qu'il est.
pub fn apply(scene: &mut Scene, p: &Project, phase: ViewPhase) {
    if phase == ViewPhase::Existing {
        return;
    }
    let looks = looks(p);
    let states = plancraft_commands::phase::states(p);
    for item in &mut scene.items {
        let Some(state) = states.get(&item.object_id) else {
            continue;
        };
        let key = state.as_str();
        item.version ^= looks.get(key).map_or(0, look_fingerprint);
        // Morceaux de murs démolis ou neufs : contour à eux, dans le trait de leur état (le
        // contour d'ensemble ne garde que l'existant conservé).
        if base_category(&item.category) == "wall"
            && matches!(item.shape, Shape::Polygon(_))
            && *state != PhaseState::Kept
        {
            item.stroke = true;
        }
        item.category = format!("{}@{key}", item.category);
    }
    // Contour d'ensemble des murs conservés seuls, là où le niveau a des murs démolis ou neufs.
    for level in &p.levels {
        let kept: Vec<_> = level
            .walls
            .iter()
            .filter(|w| states.get(&w.id) == Some(&PhaseState::Kept))
            .cloned()
            .collect();
        if kept.len() == level.walls.len() {
            for it in scene.items.iter_mut().filter(|it| outline_of(it, level.id)) {
                it.category = "wall@kept".into();
                it.version ^= looks.get("kept").map_or(0, look_fingerprint);
            }
            continue;
        }
        scene.items.retain(|it| !outline_of(it, level.id));
        let geom = plancraft_geom::level_walls_typed(&kept, &p.wall_types);
        for ring in &geom.outline {
            let mut closed = ring.clone();
            if let Some(first) = ring.first() {
                closed.push(*first);
            }
            scene.items.push(Item {
                text: None,
                object_id: ProjectId::nil(),
                level_id: level.id,
                category: "wall@kept".into(),
                version: crate::model::fingerprint(ring)
                    ^ looks.get("kept").map_or(0, look_fingerprint),
                shape: Shape::Polyline(closed),
                layers: Vec::new(),
                stroke: true,
            });
        }
    }
    scene.phase_looks = looks;
}

/// Contour d'ensemble des murs d'un niveau (élément sans objet, catégorie `wall`).
fn outline_of(it: &Item, level: ProjectId) -> bool {
    it.object_id.is_nil()
        && it.level_id == level
        && it.category == "wall"
        && matches!(it.shape, Shape::Polyline(_))
}

/// États montrés par une vue de phase, dans l'ordre de la légende.
pub fn legend_states(phase: ViewPhase) -> &'static [PhaseState] {
    match phase {
        ViewPhase::Existing => &[],
        ViewPhase::Demolition => &[PhaseState::Kept, PhaseState::Demolished],
        ViewPhase::Project => &[PhaseState::Kept, PhaseState::New],
        ViewPhase::Overlay => &[PhaseState::Kept, PhaseState::Demolished, PhaseState::New],
    }
}

/// Légende des phases d'une vue (REQ-08) : titre, puis pour chaque état une pastille dans son
/// style et son nom, dans la langue du projet. Coin haut gauche `at`, tailles en mm papier
/// multipliées par `scale` ; à poser sur la planche (S11.1).
pub fn legend(p: &Project, phase: ViewPhase, at: Point, scale: f64, level: ProjectId) -> Scene {
    let h = 2.5 * scale;
    let row = 7.0 * scale;
    let swatch = [12.0 * scale, 5.0 * scale];
    let tr =
        |key: &str| plancraft_commands::i18n::translate(&p.language, key, &serde_json::Map::new());
    let mut items = Vec::new();
    let text_item = |s: &str, at: Point, items: &mut Vec<Item>| {
        for stroke in text::strokes(s, at, h, Align::Left) {
            items.push(Item {
                text: None,
                object_id: ProjectId::nil(),
                level_id: level,
                category: "text".into(),
                version: crate::model::fingerprint(&stroke),
                shape: Shape::Polyline(stroke),
                layers: Vec::new(),
                stroke: true,
            });
        }
        items.push(text::anchor_item(
            level,
            ProjectId::nil(),
            s,
            text::anchor_points(s, at, h, Align::Left),
        ));
    };
    text_item(&tr("legend-phase-title"), [at[0], at[1] - h], &mut items);
    let looks = looks(p);
    for (i, state) in legend_states(phase).iter().enumerate() {
        let top = at[1] - 2.0 * h - i as f64 * row;
        let rect = vec![
            [at[0], top - swatch[1]],
            [at[0] + swatch[0], top - swatch[1]],
            [at[0] + swatch[0], top],
            [at[0], top],
        ];
        let key = state.as_str();
        items.push(Item {
            text: None,
            object_id: ProjectId::nil(),
            level_id: level,
            category: format!("wall@{key}"),
            version: crate::model::fingerprint(&rect) ^ looks.get(key).map_or(0, look_fingerprint),
            shape: Shape::Polygon(rect),
            layers: Vec::new(),
            stroke: true,
        });
        text_item(
            &tr(&format!("legend-phase-{}", key)),
            [
                at[0] + swatch[0] + 2.0 * scale,
                top - swatch[1] + (swatch[1] - h) / 2.0,
            ],
            &mut items,
        );
    }
    Scene {
        items,
        phase_looks: looks,
    }
}
