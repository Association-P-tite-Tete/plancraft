//! Maillage 3D du projet (S06.2) : murs percés de leurs baies, doublages, menuiseries (cadre,
//! vitrage, vantail ouvert), planchers percés de leurs trémies, garde-corps, escaliers, plafonds
//! (plats ou rampants) et sol autour du bâtiment.
//!
//! Tout est calculé depuis le modèle à chaque appel (INV-2 : la vue ne fait que lire) ; le rendu
//! garde le résultat tant que le modèle et les niveaux visibles ne changent pas. Chaque morceau
//! ([`Part`]) garde l'identifiant de son objet : la sélection 3D rend le même objet que la vue plan
//! (REQ-10). Mobilier : pas encore dans le modèle (E09), il viendra comme morceaux de plus.

use lyon::math::point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
};
use plancraft_commands::material::{lining_depth, Holder, COVERING};
use plancraft_commands::view3d::View3d;
use plancraft_geom::roof::{DormerPart, WindowPart};
use plancraft_geom::rooms::Region;
use plancraft_geom::slabs::{difference, ring_region, union};
use plancraft_geom::view3d::{self as v3, P3};
use plancraft_geom::{Point, WallFrame};
use plancraft_model::{HingeSide, Level, Opening, OpeningKind, Project, ProjectId, WallSide};

/// Épaisseur d'un vantail de porte, en mm.
const LEAF: f64 = 40.0;
/// Largeur minimale dessinée d'un cadre de menuiserie, en mm.
const MIN_FRAME: f64 = 50.0;
/// Épaisseur d'un vitrage, en mm.
const GLASS: f64 = 12.0;
/// Épaisseur d'une lisse de garde-corps, en mm.
const GUARD: f64 = 40.0;
/// Étendue minimale du sol autour du bâtiment, en mm.
const GROUND_MARGIN: f64 = 20_000.0;
/// Écart entre une face et sa pellicule de finition (S06.7), en mm.
pub const FINISH_GAP: f64 = 2.0;
/// Épaisseur de la pellicule de finition d'un mur, en mm.
const FINISH_FILM: f64 = 1.0;

/// Morceau de la scène 3D : triangles d'un objet, d'une catégorie et d'un matériau.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Objet du modèle ; nul pour le sol (non sélectionnable).
    pub object_id: ProjectId,
    pub level_id: ProjectId,
    /// `wall`, `lining`, `frame`, `glass`, `door`, `slab`, `guardrail`, `railing`, `stair`, `ceiling`,
    /// `floor` (sol fini d'une pièce), `roof` (pan de toiture), `finish` (pellicule de finition d'une face), `furniture`
    /// (objet de bibliothèque), `ground`.
    pub category: &'static str,
    /// Matériau de `data/materials.json` (couleur, REQ-06) ; absent : couleur de la catégorie.
    pub material: Option<String>,
    /// Face visible d'un seul côté, celui de sa normale (plafonds : vus d'en dessous seulement).
    pub one_sided: bool,
    /// Couleur imposée par une finition (S06.7), RGBA ; prime sur le matériau.
    pub rgba: Option<[u8; 4]>,
    /// Face nommée que porte tout le morceau (finition, plafond, sol d'une pièce, S06.7).
    pub face: Option<&'static str>,
    /// Matériau d'origine, pour l'export 3D (S12.5) : finition ou matériau d'un objet importé.
    pub look: Option<Look>,
    pub positions: Vec<P3>,
    pub triangles: Vec<[u32; 3]>,
    /// Coordonnées de texture par sommet (objet importé texturé, ou finition texturée en nombre
    /// de motifs, S06.9) ; vide : aucune.
    pub uvs: Vec<[f32; 2]>,
    /// Réglage qui place le motif (S06.9), quand ce n'est pas celui de l'objet du morceau.
    pub motif: Option<Motif>,
    /// Texture de la finition (S06.9) ; absente : couleur seule.
    pub texture: Option<plancraft_commands::material::TextureInfo>,
}

/// Matériau d'origine d'un morceau (S12.5/REQ-11).
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    /// Matériau de finition (S06.7), du projet ou de la bibliothèque, par son identifiant.
    Finish(String),
    /// Matériau `material` du maillage importé de la ressource `asset_id`.
    Imported { asset_id: String, material: usize },
}

/// Réglage de motif suivi par un morceau (S06.9) : une lucarne prend la matière du toit ou de la
/// façade, donc aussi son réglage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motif {
    /// Objet et face réglés.
    pub object_id: ProjectId,
    pub face: &'static str,
    /// Mur dont le motif suit le tracé ; absent : chaque face dans son propre plan.
    pub wall: Option<ProjectId>,
    /// Origine du motif le long de ce mur, en mm depuis son départ.
    pub origin: f64,
}

impl Part {
    /// Couleur et matériau d'une finition, s'il y en a une.
    fn finished(&mut self, finish: Option<([u8; 4], Look)>) {
        if let Some((rgba, look)) = finish {
            self.rgba = Some(rgba);
            self.look = Some(look);
        }
    }

    fn new(
        object_id: ProjectId,
        level_id: ProjectId,
        category: &'static str,
        material: Option<String>,
    ) -> Self {
        Self {
            object_id,
            level_id,
            category,
            material,
            one_sided: false,
            rgba: None,
            face: None,
            look: None,
            positions: Vec::new(),
            triangles: Vec::new(),
            uvs: Vec::new(),
            motif: None,
            texture: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// Triangle `k` : ses trois sommets.
    pub fn triangle(&self, k: usize) -> [P3; 3] {
        let [a, b, c] = self.triangles[k];
        [
            self.positions[a as usize],
            self.positions[b as usize],
            self.positions[c as usize],
        ]
    }

    /// Emprise `[min, max]`.
    pub fn bbox(&self) -> [P3; 2] {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        [lo, hi]
    }

    fn push(&mut self, a: P3, b: P3, c: P3) {
        let n = self.positions.len() as u32;
        self.positions.extend([a, b, c]);
        self.triangles.push([n, n + 1, n + 2]);
    }

    fn quad(&mut self, a: P3, b: P3, c: P3, d: P3) {
        self.push(a, b, c);
        self.push(a, c, d);
    }

    /// Surface d'une région (anneaux remplis pair-impair) à l'altitude `z(p)` ; `down` : normales
    /// tournées vers le bas.
    fn surface(&mut self, region: &Region, z: impl Fn(Point) -> f64, down: bool) {
        let (pts, tris) = tessellate(region);
        for t in tris {
            let [a, b, c] = t.map(|i| {
                let p = pts[i as usize];
                [p[0], p[1], z(p)]
            });
            let n = v3::cross(v3::sub(b, a), v3::sub(c, a));
            if (n[2] < 0.0) != down {
                self.push(a, c, b);
            } else {
                self.push(a, b, c);
            }
        }
    }

    /// Prisme droit d'une région entre les altitudes `z0` et `z1` : dessous, dessus, côtés.
    fn prism(&mut self, region: &Region, z0: f64, z1: f64) {
        if z1 - z0 < 1e-6 || region.is_empty() {
            return;
        }
        self.surface(region, |_| z0, true);
        self.surface(region, |_| z1, false);
        for ring in region {
            let n = ring.len();
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                if (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9 {
                    continue;
                }
                self.quad(
                    [a[0], a[1], z0],
                    [b[0], b[1], z0],
                    [b[0], b[1], z1],
                    [a[0], a[1], z1],
                );
            }
        }
    }
}

/// Triangles d'une région remplie pair-impair (lyon) : sommets et indices.
pub fn tessellate(region: &Region) -> (Vec<Point>, Vec<[u32; 3]>) {
    let Some(o) = region.iter().flatten().next().copied() else {
        return (Vec::new(), Vec::new());
    };
    let mut b = Path::builder();
    for ring in region.iter().filter(|r| r.len() >= 3) {
        let rel = |p: &Point| point((p[0] - o[0]) as f32, (p[1] - o[1]) as f32);
        b.begin(rel(&ring[0]));
        for p in &ring[1..] {
            b.line_to(rel(p));
        }
        b.end(true);
    }
    let path = b.build();
    let mut buf: VertexBuffers<Point, u32> = VertexBuffers::new();
    let ok = FillTessellator::new().tessellate_path(
        &path,
        &FillOptions::tolerance(0.5).with_fill_rule(FillRule::EvenOdd),
        &mut BuffersBuilder::new(&mut buf, |v: FillVertex| {
            let p = v.position();
            [f64::from(p.x) + o[0], f64::from(p.y) + o[1]]
        }),
    );
    if ok.is_err() {
        return (Vec::new(), Vec::new());
    }
    let tris = buf
        .indices
        .chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    (buf.vertices, tris)
}

/// Scène 3D : morceaux, centre et rayon de l'emprise du bâtiment (sans le sol).
#[derive(Debug, Clone, PartialEq)]
pub struct Scene3d {
    pub parts: Vec<Part>,
    pub center: P3,
    pub radius: f64,
}

impl Scene3d {
    /// Emprise des morceaux de l'objet `id`.
    pub fn object_bbox(&self, id: ProjectId) -> Option<[P3; 2]> {
        let boxes: Vec<[P3; 2]> = self
            .parts
            .iter()
            .filter(|p| p.object_id == id && !p.is_empty())
            .map(Part::bbox)
            .collect();
        merge(&boxes)
    }

    /// Objet touché le premier par le rayon `o + t·d` (REQ-10) : rang du morceau et distance. Le
    /// sol et la face cachée d'un plafond ne se sélectionnent pas.
    pub fn pick(&self, o: P3, d: P3) -> Option<(usize, f64)> {
        self.pick_triangle(o, d).map(|(i, _, t)| (i, t))
    }

    /// Comme [`Scene3d::pick`], avec le rang du triangle touché (sa normale donne la face).
    pub fn pick_triangle(&self, o: P3, d: P3) -> Option<(usize, usize, f64)> {
        let mut best: Option<(usize, usize, f64)> = None;
        for (i, part) in self.parts.iter().enumerate() {
            if part.object_id.is_nil() || part.is_empty() {
                continue;
            }
            let [lo, hi] = part.bbox();
            if !v3::ray_box(o, d, lo, hi) {
                continue;
            }
            for k in 0..part.triangles.len() {
                let [a, b, c] = part.triangle(k);
                if part.one_sided && v3::dot(v3::cross(v3::sub(b, a), v3::sub(c, a)), d) > 0.0 {
                    continue;
                }
                if let Some(t) = v3::ray_triangle(o, d, a, b, c) {
                    if best.is_none_or(|(_, _, bt)| t < bt) {
                        best = Some((i, k, t));
                    }
                }
            }
        }
        best
    }
}

fn merge(boxes: &[[P3; 2]]) -> Option<[P3; 2]> {
    let first = *boxes.first()?;
    Some(boxes.iter().fold(first, |[lo, hi], [a, b]| {
        [
            [lo[0].min(a[0]), lo[1].min(a[1]), lo[2].min(a[2])],
            [hi[0].max(b[0]), hi[1].max(b[1]), hi[2].max(b[2])],
        ]
    }))
}

/// Scène 3D des niveaux affichés par la vue (REQ-01, REQ-08).
pub fn scene_3d(p: &Project, view: &View3d) -> Scene3d {
    let mut parts = Vec::new();
    for level in p.levels.iter().filter(|l| view.shows(l.id)) {
        let first = parts.len();
        walls(p, level, &mut parts);
        slabs(p, level, &mut parts);
        stairs(p, level, &mut parts);
        railings(p, level, &mut parts);
        ceilings(p, level, &mut parts);
        floors(p, level, &mut parts);
        objects(level, &mut parts);
        cabinets(level, &mut parts);
        if view.show_roof {
            roofs(p, level, &mut parts);
            roof_walls(p, level, &mut parts);
            // Murs prolongés jusqu'à leur lucarne pendante (S15.6).
            for r in plancraft_geom::roof::level_rises(p, level) {
                for piece in &r.pieces {
                    gable_parts(p, level, piece, &mut parts);
                }
            }
        }
        worktops(p, level, &mut parts);
        appliances(p, level, &mut parts);
        hvac(p, level, &mut parts);
        drop_ceilings(p, level, &mut parts);
        for part in &mut parts[first..] {
            texture_part(p, level, part);
        }
    }
    parts.retain(|part| !part.is_empty());
    let boxes: Vec<[P3; 2]> = parts.iter().map(Part::bbox).collect();
    let [lo, hi] = merge(&boxes).unwrap_or([[0.0, 0.0, 0.0], [10_000.0, 10_000.0, 2700.0]]);
    let center = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    let radius = (v3::length(v3::sub(hi, lo)) / 2.0).max(1000.0);
    // Sol : au plancher du niveau le plus proche de l'altitude 0, juste sous le dessus du
    // plancher (pas de scintillement entre les deux).
    let ground_z = p
        .levels
        .iter()
        .min_by(|a, b| a.elevation.abs().total_cmp(&b.elevation.abs()))
        .map_or(0.0, |l| l.elevation)
        - 2.0;
    // Caves montrées seules : le terrain passerait au-dessus d'elles et les cacherait. Le haut de
    // ce qui est dessiné en décide, pas l'altitude du niveau : celui d'un toit bas peut être sous
    // zéro. Un escalier ou un mur de cave arrive à l'épaisseur du plancher près. Une cave descend
    // aussi nettement : une dalle seule reste posée sur le terrain.
    let buried =
        !boxes.is_empty() && hi[2] < ground_z + CELLAR_TOP && lo[2] < ground_z - CELLAR_DEPTH;
    let m = GROUND_MARGIN.max(2.0 * radius);
    let mut ground = Part::new(ProjectId::nil(), ProjectId::nil(), "ground", None);
    ground.surface(
        &ring_region(&[
            [lo[0] - m, lo[1] - m],
            [hi[0] + m, lo[1] - m],
            [hi[0] + m, hi[1] + m],
            [lo[0] - m, hi[1] + m],
        ]),
        |_| ground_z,
        false,
    );
    if !buried {
        parts.push(ground);
    }
    Scene3d {
        parts,
        center,
        radius,
    }
}

/// Dépassement permis à une cave au-dessus du terrain, en mm.
const CELLAR_TOP: f64 = 300.0;

/// Profondeur à partir de laquelle ce qui est dessiné est une cave, en mm.
const CELLAR_DEPTH: f64 = 1000.0;

/// Murs (couches à leur matériau), percés de leurs baies à leur hauteur ; doublages ;
/// menuiseries.
fn walls(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    let types = &p.wall_types;
    let solid = v3::solid_walls(&level.walls);
    let geom = plancraft_geom::level_walls_typed(&solid, types);
    let base = level.elevation;
    for (i, w) in level.walls.iter().enumerate() {
        let first = parts.len();
        wall_parts(p, level, w, &geom.layers[i], parts);
        // Faux aplombs (S03.7/REQ-04) : sommets décalés selon leur hauteur.
        if plancraft_geom::batter::has_batter(w) {
            let n = plancraft_geom::batter::normal(w);
            for part in &mut parts[first..] {
                for q in &mut part.positions {
                    let d = plancraft_geom::batter::shift(w, types, [q[0], q[1]], q[2] - base);
                    q[0] += n[0] * d;
                    q[1] += n[1] * d;
                }
            }
        }
    }

    linings_3d(p, level, &solid, &geom, parts);
}

/// Morceaux d'un mur : couches percées des baies, menuiseries, pellicules de finition.
fn wall_parts(
    p: &Project,
    level: &Level,
    w: &plancraft_model::Wall,
    layers: &[plancraft_geom::LayerShape],
    parts: &mut Vec<Part>,
) {
    let types = &p.wall_types;
    let base = level.elevation;
    {
        let f = WallFrame::of(w, types);
        // Baies : bande traversant le mur, de l'allège au linteau ; niches : creux depuis leur
        // face (S03.6).
        let cuts = wall_cuts(&f, w);
        for layer in layers {
            let region: Region = layer.polygons.iter().flat_map(|q| ring_region(q)).collect();
            let mut part = Part::new(w.id, level.id, "wall", layer.material_id.clone());
            pierced(&mut part, &region, &cuts, base, w.height);
            parts.push(part);
        }
        for o in &w.openings {
            joinery(&f, o, level, base, parts);
        }
        // Finitions des deux faces (S06.7) : pellicule devant la face (doublages compris),
        // percée des baies.
        for (side, face) in [(WallSide::Left, "left"), (WallSide::Right, "right")] {
            let Some((rgba, look)) = finish_rgba(p, Holder::Wall(level, w), face) else {
                continue;
            };
            let sgn = match side {
                WallSide::Left => 1.0,
                WallSide::Right => -1.0,
            };
            let o1 = f.face(side) + sgn * (lining_depth(w, side) + FINISH_GAP);
            let o2 = o1 + sgn * FINISH_FILM;
            let region = ring_region(&f.rect(0.0, w.length(), o1.min(o2), o1.max(o2)));
            let mut part = Part::new(w.id, level.id, "finish", None);
            part.rgba = Some(rgba);
            part.look = Some(look);
            part.face = Some(face);
            pierced(&mut part, &region, &cuts, base, w.height);
            parts.push(part);
        }
        // Zones de revêtement (S03.9/REQ-06) : pellicule devant la finition, de la hauteur basse
        // à la haute, percée des baies.
        for z in &level.wall_finish_zones {
            let rgba = plancraft_commands::material::color(p, &z.material_id)
                .as_deref()
                .and_then(plancraft_commands::phase::parse_color);
            for (k, seg) in z.segments.iter().enumerate() {
                if seg.wall_id != w.id {
                    continue;
                }
                let sgn = match seg.side {
                    WallSide::Left => 1.0,
                    WallSide::Right => -1.0,
                };
                let o1 = f.face(seg.side)
                    + sgn * (lining_depth(w, seg.side) + 2.0 * FINISH_GAP + FINISH_FILM);
                let o2 = o1 + sgn * FINISH_FILM;
                let region = ring_region(&f.rect(seg.start, seg.end, o1.min(o2), o1.max(o2)));
                let shifted: Vec<(Region, f64, f64)> = cuts
                    .iter()
                    .map(|(r, a, b)| (r.clone(), a - z.bottom, b - z.bottom))
                    .collect();
                let mut part = Part::new(z.id, level.id, "finish_zone", None);
                part.rgba = rgba;
                part.look = Some(Look::Finish(z.material_id.clone()));
                part.motif = Some(Motif {
                    object_id: z.id,
                    face: COVERING,
                    wall: Some(w.id),
                    origin: plancraft_commands::finish_zone::motif_origin(level, z, k),
                });
                pierced(
                    &mut part,
                    &region,
                    &shifted,
                    base + z.bottom,
                    z.top - z.bottom,
                );
                parts.push(part);
            }
        }
    }
}

/// Doublages (S03.3) : interrompus au droit des baies, sur la hauteur du mur.
fn linings_3d(
    p: &Project,
    level: &Level,
    solid: &[plancraft_model::Wall],
    geom: &plancraft_geom::LevelWalls,
    parts: &mut Vec<Part>,
) {
    let types = &p.wall_types;
    let base = level.elevation;
    if level.walls.iter().any(|w| !w.linings.is_empty()) {
        let spans: Vec<Vec<[f64; 2]>> = level
            .walls
            .iter()
            .map(|w| w.openings.iter().map(Opening::span).collect())
            .collect();
        for s in plancraft_geom::level_linings(solid, types, geom, &spans) {
            let w = &level.walls[s.wall];
            let lining = &w.linings[s.lining];
            for layer in &s.layers {
                let region: Region = layer.polygons.iter().flat_map(|q| ring_region(q)).collect();
                let mut part = Part::new(lining.id, level.id, "lining", layer.material_id.clone());
                part.prism(&region, base, base + w.height);
                parts.push(part);
            }
        }
    }
}

/// Tranches d'un haut cintré en 3D (S03.6/REQ-02).
const ARCH_SLICES: usize = 8;

/// Découpes d'un mur `(bande en plan, bas, haut)` : baies sur toute l'épaisseur (un haut cintré
/// en tranches de largeur décroissante), niches depuis leur face.
pub(crate) fn wall_cuts(f: &WallFrame, w: &plancraft_model::Wall) -> Vec<(Region, f64, f64)> {
    let mut cuts = Vec::new();
    for o in &w.openings {
        let [s, e] = o.span();
        let through = |a: f64, b: f64| ring_region(&f.rect(a, b, f.lo - 10.0, f.hi + 10.0));
        match o.arch {
            None => cuts.push((through(s, e), o.sill, o.head_height())),
            Some(arch) => {
                let spring = o.springing();
                cuts.push((through(s, e), o.sill, spring));
                let r = arch.radius(o.width);
                let (c, cz) = ((s + e) / 2.0, o.head_height() - r);
                for k in 0..ARCH_SLICES {
                    let z0 = spring + arch.rise * k as f64 / ARCH_SLICES as f64;
                    let z1 = spring + arch.rise * (k + 1) as f64 / ARCH_SLICES as f64;
                    let zm = (z0 + z1) / 2.0 - cz;
                    let half = (r * r - zm * zm).max(0.0).sqrt();
                    cuts.push((through(c - half, c + half), z0, z1));
                }
            }
        }
    }
    for n in &w.niches {
        let [s, e] = n.span();
        let [o1, o2] = plancraft_geom::niche_band(f, n);
        let (o1, o2) = match n.side {
            WallSide::Left => (o1, o2 + 10.0),
            WallSide::Right => (o1 - 10.0, o2),
        };
        cuts.push((
            ring_region(&f.rect(s, e, o1, o2)),
            n.sill,
            n.sill + n.height,
        ));
    }
    cuts
}

/// Prisme d'une région de `base` à `base + height`, privé des baies `(bande, allège, linteau)` :
/// tranches horizontales entre les hauteurs remarquables.
fn pierced(part: &mut Part, region: &Region, cuts: &[(Region, f64, f64)], base: f64, height: f64) {
    let mut zs = vec![0.0, height];
    for (_, a, b) in cuts {
        zs.extend([a.clamp(0.0, height), b.clamp(0.0, height)]);
    }
    zs.sort_by(f64::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    for pair in zs.windows(2) {
        let mid = (pair[0] + pair[1]) / 2.0;
        let active: Vec<Region> = cuts
            .iter()
            .filter(|(_, a, b)| *a < mid && mid < *b)
            .map(|(r, _, _)| r.clone())
            .collect();
        let band = if active.is_empty() {
            region.clone()
        } else {
            difference(region, &union(&active))
        };
        part.prism(&band, base + pair[0], base + pair[1]);
    }
}

/// Menuiserie d'une baie : cadre et vitrage d'une fenêtre ; huisserie et vantail ouvert à 90°
/// d'une porte battante.
fn joinery(f: &WallFrame, o: &Opening, level: &Level, base: f64, parts: &mut Vec<Part>) {
    // Ouverture libre (S03.6) : pas de menuiserie.
    if o.kind.is_free() {
        return;
    }
    let [s, e] = o.span();
    let (z0, z1) = (base + o.sill, base + o.head_height());
    let fr = o.frame.max(MIN_FRAME).min((e - s) / 4.0);
    let mut frame = Part::new(o.id, level.id, "frame", None);
    if let Some([o1, o2]) = plancraft_geom::window_band(f, o) {
        // Montants, traverse basse et traverse haute.
        frame.prism(&ring_region(&f.rect(s, s + fr, o1, o2)), z0, z1);
        frame.prism(&ring_region(&f.rect(e - fr, e, o1, o2)), z0, z1);
        frame.prism(&ring_region(&f.rect(s + fr, e - fr, o1, o2)), z0, z0 + fr);
        frame.prism(&ring_region(&f.rect(s + fr, e - fr, o1, o2)), z1 - fr, z1);
        let mid = (o1 + o2) / 2.0;
        let mut glass = Part::new(o.id, level.id, "glass", None);
        glass.prism(
            &ring_region(&f.rect(s + fr, e - fr, mid - GLASS / 2.0, mid + GLASS / 2.0)),
            z0 + fr,
            z1 - fr,
        );
        parts.push(frame);
        parts.push(glass);
        return;
    }
    // Porte : huisserie sur l'épaisseur du mur.
    frame.prism(&ring_region(&f.rect(s, s + fr, f.lo, f.hi)), z0, z1);
    frame.prism(&ring_region(&f.rect(e - fr, e, f.lo, f.hi)), z0, z1);
    frame.prism(&ring_region(&f.rect(s, e, f.lo, f.hi)), z1 - fr, z1);
    parts.push(frame);
    let sgn = match o.opens_to {
        WallSide::Left => 1.0,
        WallSide::Right => -1.0,
    };
    let face = f.face(o.opens_to);
    let leaf = o.leaf_width();
    let (a, b) = (s + fr, e - fr);
    let mut door = Part::new(o.id, level.id, "door", None);
    let mut swing = |hinge: f64, towards: f64| {
        door.prism(
            &ring_region(&f.rect(hinge, hinge + towards * LEAF, face, face + sgn * leaf)),
            z0,
            z1 - fr,
        );
    };
    match o.kind {
        OpeningKind::Swing => match o.hinge_side {
            HingeSide::Start => swing(a, 1.0),
            HingeSide::End => swing(b, -1.0),
        },
        OpeningKind::DoubleSwing => {
            swing(a, 1.0);
            swing(b, -1.0);
        }
        // Coulissantes : vantail ouvert, rangé contre le mur ou dans son logement.
        _ => {}
    }
    parts.push(door);
}

/// Planchers percés de leurs trémies, garde-corps des trémies (S04.1, S04.2).
fn slabs(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    for s in &level.slabs {
        let region = plancraft_commands::slab_opening::net_polygon(level, s);
        let material = s
            .floortype_id
            .and_then(|id| p.floor_types.iter().find(|t| t.id == id))
            .and_then(|t| t.layers.first())
            .map(|l| l.material_id.clone());
        let mut part = Part::new(s.id, level.id, "slab", material);
        let top = s.top(level);
        let bottom = top - s.thickness(level, &p.floor_types);
        part.prism(&region, bottom, top);
        parts.push(part);
        // Finitions du dessus et du dessous (S06.7).
        for (face, z, down) in [
            ("top", top + FINISH_GAP, false),
            ("bottom", bottom - FINISH_GAP, true),
        ] {
            if let Some((rgba, look)) = finish_rgba(p, Holder::Slab(level, s.id), face) {
                let mut f = Part::new(s.id, level.id, "finish", None);
                f.rgba = Some(rgba);
                f.look = Some(look);
                f.face = Some(face);
                f.surface(&region, |_| z, down);
                parts.push(f);
            }
        }
    }
    for o in &level.slab_openings {
        let Some(g) = &o.guard else { continue };
        let n = o.polygon.len();
        let mut part = Part::new(o.id, level.id, "guardrail", None);
        for &k in g.sides.iter().filter(|k| **k < n) {
            let (a, b) = (o.polygon[k], o.polygon[(k + 1) % n]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if l < 1e-9 {
                continue;
            }
            let nrm = [
                -(b[1] - a[1]) / l * GUARD / 2.0,
                (b[0] - a[0]) / l * GUARD / 2.0,
            ];
            let ring = vec![
                [a[0] - nrm[0], a[1] - nrm[1]],
                [b[0] - nrm[0], b[1] - nrm[1]],
                [b[0] + nrm[0], b[1] + nrm[1]],
                [a[0] + nrm[0], a[1] + nrm[1]],
            ];
            part.prism(
                &ring_region(&ring),
                level.elevation,
                level.elevation + g.height,
            );
        }
        parts.push(part);
    }
}

/// Escaliers (S04.3) : une marche pleine par giron, du plancher de départ à sa hauteur.
fn stairs(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    for st in &level.stairs {
        let Ok(c) = plancraft_commands::stair::compute(p, level, st) else {
            continue;
        };
        let mut part = Part::new(st.id, level.id, "stair", None);
        let n = &c.layout.nosings;
        for k in 0..n.len().saturating_sub(1) {
            let ring = vec![n[k][0], n[k][1], n[k + 1][1], n[k + 1][0]];
            part.prism(
                &ring_region(&ring),
                level.elevation,
                level.elevation + (k as f64 + 1.0) * c.riser_height,
            );
        }
        parts.push(part);
    }
}

/// Section des poteaux et de la main courante d'un garde-corps, en mm.
const RAILING_POST: f64 = 50.0;

/// Barre à section rectangulaire de `a` à `b` (pente possible) : largeur horizontale `w`, hauteur
/// verticale `h` sous la ligne `a`-`b`.
fn railing_bar(part: &mut Part, a: P3, b: P3, w: f64, h: f64) {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    if l < 1e-9 {
        return;
    }
    let n = [-(b[1] - a[1]) / l * w / 2.0, (b[0] - a[0]) / l * w / 2.0];
    let c = |p: P3, s: f64, dz: f64| [p[0] + s * n[0], p[1] + s * n[1], p[2] + dz];
    let (a0, a1, a2, a3) = (
        c(a, -1.0, -h),
        c(a, 1.0, -h),
        c(a, 1.0, 0.0),
        c(a, -1.0, 0.0),
    );
    let (b0, b1, b2, b3) = (
        c(b, -1.0, -h),
        c(b, 1.0, -h),
        c(b, 1.0, 0.0),
        c(b, -1.0, 0.0),
    );
    part.quad(a3, a2, b2, b3);
    part.quad(a0, b0, b1, a1);
    part.quad(a1, b1, b2, a2);
    part.quad(a0, a3, b3, b0);
    part.quad(a0, a1, a2, a3);
    part.quad(b0, b3, b2, b1);
}

/// Garde-corps (S03.8/REQ-02) : poteaux, main courante, et barreaux, lisses ou panneau ; le pied
/// suit le sol ou la volée de l'escalier porteur (REQ-05).
fn railings(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    use plancraft_geom::railing as g;
    use plancraft_model::InfillKind;
    for r in &level.railings {
        let lay = plancraft_commands::railing::layout(p, level, r);
        // Abscisses des sommets et altitude du pied à une abscisse.
        let mut at = vec![0.0];
        for w in r.points.windows(2) {
            at.push(at.last().unwrap() + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        let z_at = |s: f64| {
            let k = at
                .iter()
                .rposition(|&a| a <= s)
                .unwrap_or(0)
                .min(at.len() - 2);
            let t = ((s - at[k]) / (at[k + 1] - at[k]).max(1e-9)).clamp(0.0, 1.0);
            lay.base[k][2] + t * (lay.base[k + 1][2] - lay.base[k][2])
        };
        let p3 = |s: f64, dz: f64| {
            let q = g::point_at(&r.points, s);
            [q[0], q[1], z_at(s) + dz]
        };
        let bar = r
            .infill
            .bar
            .unwrap_or(plancraft_commands::railing::DEFAULT_BAR);
        let mut part = Part::new(r.id, level.id, "railing", None);
        let posts = g::posts(&r.points, r.post_spacing);
        for &s in &posts {
            let b = p3(s, 0.0);
            let half = RAILING_POST / 2.0;
            let ring = vec![
                [b[0] - half, b[1] - half],
                [b[0] + half, b[1] - half],
                [b[0] + half, b[1] + half],
                [b[0] - half, b[1] + half],
            ];
            part.prism(&ring_region(&ring), b[2], b[2] + r.height);
        }
        for k in 0..at.len() - 1 {
            let (s0, s1) = (at[k], at[k + 1]);
            railing_bar(
                &mut part,
                p3(s0, r.height),
                p3(s1, r.height),
                RAILING_POST,
                RAILING_POST,
            );
            match r.infill.kind {
                InfillKind::Rails => {
                    let (zs, _) = g::spread(r.height, r.infill.spacing, r.infill.count);
                    for z in zs {
                        railing_bar(
                            &mut part,
                            p3(s0, z + bar / 2.0),
                            p3(s1, z + bar / 2.0),
                            bar,
                            bar,
                        );
                    }
                }
                InfillKind::Panel => {
                    let top = r.height - RAILING_POST;
                    railing_bar(&mut part, p3(s0, top), p3(s1, top), bar, top);
                }
                InfillKind::Balusters => {}
            }
        }
        if r.infill.kind == InfillKind::Balusters {
            let (xs, _) = g::balusters(&r.points, &posts, r.infill.spacing, r.infill.count);
            for s in xs {
                let b = p3(s, 0.0);
                let half = bar / 2.0;
                let ring = vec![
                    [b[0] - half, b[1] - half],
                    [b[0] + half, b[1] - half],
                    [b[0] + half, b[1] + half],
                    [b[0] - half, b[1] + half],
                ];
                part.prism(&ring_region(&ring), b[2], b[2] + r.height - RAILING_POST);
            }
        }
        parts.push(part);
    }
}

/// Faux plafonds et coffrages (S04.6/REQ-05) : volumes sous le plafond porteur.
fn drop_ceilings(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    use plancraft_geom::dropceiling::{boxing_bands, boxing_z, polygon_of};
    for d in &level.drop_ceilings {
        let material = d
            .type_id
            .clone()
            .unwrap_or_else(|| plancraft_commands::dropceiling::DEFAULT_CEILING_MATERIAL.into());
        let mut part = Part::new(d.id, level.id, "drop_ceiling", Some(material));
        let z0 = level.elevation + d.height;
        let z1 = z0 + d.thickness;
        part.prism(polygon_of(level, d), z0, z1);
        parts.push(part);
        if d.insulation > 0.0 {
            let wool = Some("mineral_wool".into());
            let mut part = Part::new(d.id, level.id, "drop_ceiling", wool);
            part.prism(polygon_of(level, d), z1, z1 + d.insulation);
            parts.push(part);
        }
    }
    for b in &level.boxings {
        let [z0, z1] = boxing_z(p, level, b);
        let mut part = Part::new(b.id, level.id, "boxing", Some("plasterboard".into()));
        for band in boxing_bands(b) {
            part.prism(&vec![band], level.elevation + z0, level.elevation + z1);
        }
        parts.push(part);
    }
}

/// Plafonds des pièces (S04.4), vus d'en dessous : plats à la hauteur sous plafond du niveau, ou
/// découpés en pans, chacun là où il est le plus bas (et la partie plate là où elle plafonne) ;
/// arrêtés au bord des lucarnes et des fenêtres de toit, avec l'habillage de leur trémie.
fn ceilings(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    let flat = plancraft_model::clear_height(level, &p.levels);
    // La toiture ne se calcule que si un plafond en pente peut y être percé.
    let roofs = match level.rooms.iter().any(|r| r.ceiling.is_some()) {
        true => {
            let of_level = |l| plancraft_geom::roof::level_roofs(p, l);
            let all: Vec<_> = p.levels.iter().flat_map(of_level).collect();
            plancraft_geom::ceiling_roof::over(p, level, &all)
        }
        false => Vec::new(),
    };
    // Juste sous la dalle ou le toit, dont la face se confondrait avec le plafond.
    let base = level.elevation - FINISH_GAP;
    for room in &level.rooms {
        if room.polygon.is_empty() {
            continue;
        }
        let mut part = Part::new(room.id, level.id, "ceiling", None);
        part.one_sided = true;
        part.face = Some("ceiling");
        if let Some((rgba, look)) = finish_rgba(p, Holder::Room(level, room.id), "ceiling") {
            part.rgba = Some(rgba);
            part.look = Some(look);
        }
        let shape = plancraft_geom::ceiling_roof::shape(level, room, flat, &roofs);
        for piece in &shape.pieces {
            let z = |q: Point| base + piece.height_at(q);
            part.surface(&piece.region, z, true);
        }
        for face in &shape.reveals {
            let up: Vec<P3> = face.iter().map(|q| [q[0], q[1], q[2] + base]).collect();
            polygon(&mut part, &up);
        }
        parts.push(part);
    }
}

/// Sols des pièces qui ont une finition (S06.7) : surface juste au-dessus du plancher.
fn floors(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    for room in &level.rooms {
        let Some((rgba, look)) = finish_rgba(p, Holder::Room(level, room.id), "floor") else {
            continue;
        };
        let mut part = Part::new(room.id, level.id, "floor", None);
        part.rgba = Some(rgba);
        part.look = Some(look);
        part.face = Some("floor");
        part.one_sided = true;
        part.surface(&room.polygon, |_| level.elevation + FINISH_GAP, false);
        parts.push(part);
    }
    // Calepinages (S04.5/REQ-04) : éléments posés au-dessus de la finition du sol, joints vides.
    for l in &level.floor_layouts {
        let Some((l, room)) = plancraft_commands::floor_layout::of_room(level, l.room_id) else {
            continue;
        };
        let mut part = Part::new(l.id, level.id, "floor_layout", None);
        part.rgba = plancraft_commands::material::color(p, &l.material_id)
            .as_deref()
            .and_then(plancraft_commands::phase::parse_color);
        part.look = Some(Look::Finish(l.material_id.clone()));
        part.face = Some("floor");
        part.one_sided = true;
        for piece in plancraft_commands::floor_layout::pieces(l, room) {
            part.surface(&piece.region, |_| level.elevation + 2.0 * FINISH_GAP, false);
        }
        parts.push(part);
    }
}

/// Objets de bibliothèque (S14.4/REQ-04) : faces du modèle à l'échelle de l'objet, tournées et
/// posées à son altitude ; un morceau par couleur.
fn objects(level: &Level, parts: &mut Vec<Part>) {
    for o in &level.objects {
        let Some(item) = plancraft_commands::object::item_of(o) else {
            continue;
        };
        if let Some(e) = plancraft_commands::imported::entry(&item.id) {
            imported(level, o, item, &e.asset_id, parts);
            continue;
        }
        let Some(model) = plancraft_commands::library::model(&item.id) else {
            continue;
        };
        let k = plancraft_commands::library::scale(item, o.size);
        let z0 = level.elevation + o.elevation;
        let mut by_color: Vec<Part> = Vec::new();
        for f in plancraft_commands::library::faces(&model, k) {
            let i = match by_color.iter().position(|p| p.rgba == Some(f.rgba)) {
                Some(i) => i,
                None => {
                    let mut part = Part::new(o.id, level.id, "furniture", None);
                    part.rgba = Some(f.rgba);
                    by_color.push(part);
                    by_color.len() - 1
                }
            };
            let world = |q: [f64; 3]| {
                let xy = plancraft_commands::object::to_level(o, [q[0], q[1]]);
                [xy[0], xy[1], z0 + q[2]]
            };
            let pts: Vec<P3> = f.points.iter().map(|q| world(*q)).collect();
            for t in 1..pts.len().saturating_sub(1) {
                by_color[i].push(pts[0], pts[t], pts[t + 1]);
            }
        }
        parts.extend(by_color);
    }
}

/// Objet importé (S12.5) : triangles de son maillage normalisé à l'échelle de l'objet posé,
/// tournés et posés ; un morceau par primitive, à la couleur de base de son matériau, avec ses
/// coordonnées de texture.
fn imported(
    level: &Level,
    o: &plancraft_model::PlacedObject,
    item: &plancraft_commands::library::Item,
    asset_id: &str,
    parts: &mut Vec<Part>,
) {
    let Some(mesh) = plancraft_commands::imported::mesh(asset_id) else {
        return;
    };
    let k = plancraft_commands::library::scale(item, o.size);
    let z0 = level.elevation + o.elevation;
    for n in mesh.all_nodes() {
        for prim in &n.primitives {
            let mut part = Part::new(o.id, level.id, "furniture", None);
            let m = mesh.materials.get(prim.material);
            let c = m.map_or([0.8, 0.8, 0.8, 1.0], |m| m.base_color);
            part.rgba = Some(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
            part.look = Some(Look::Imported {
                asset_id: asset_id.to_owned(),
                material: prim.material,
            });
            part.positions = prim
                .positions
                .iter()
                .map(|q| {
                    let r = plancraft_commands::imported::to_project(*q);
                    let xy = plancraft_commands::object::to_level(o, [r[0] * k[0], r[1] * k[1]]);
                    [xy[0], xy[1], z0 + r[2] * k[2]]
                })
                .collect();
            // Une échelle négative ou un miroir n'existe pas : l'ordre des sommets est gardé.
            part.triangles = prim
                .indices
                .chunks_exact(3)
                .map(|t| [t[0], t[1], t[2]])
                .collect();
            part.uvs = prim.uvs.clone();
            parts.push(part);
        }
    }
}

/// Épaisseur d'une façade de meuble de cuisine, jeu entre façades et retrait du socle, en mm.
const FRONT: f64 = 19.0;
const FRONT_GAP: f64 = 3.0;
const PLINTH_SETBACK: f64 = 60.0;
const CABINET_BODY: [u8; 4] = [236, 234, 228, 255];
const CABINET_FRONT: [u8; 4] = [214, 206, 192, 255];
const CABINET_PLINTH: [u8; 4] = [90, 90, 92, 255];

/// Pavé `[lo, hi]` (repère local du meuble, z depuis `z0`) ajouté au morceau.
fn cuboid(part: &mut Part, c: &plancraft_model::Cabinet, z0: f64, lo: [f64; 3], hi: [f64; 3]) {
    let at = |x: f64, y: f64, z: f64| {
        let q = plancraft_commands::kitchen::to_level(c, [x, y]);
        [q[0], q[1], z0 + z]
    };
    let v = [
        at(lo[0], lo[1], lo[2]),
        at(hi[0], lo[1], lo[2]),
        at(hi[0], hi[1], lo[2]),
        at(lo[0], hi[1], lo[2]),
        at(lo[0], lo[1], hi[2]),
        at(hi[0], lo[1], hi[2]),
        at(hi[0], hi[1], hi[2]),
        at(lo[0], hi[1], hi[2]),
    ];
    for [a, b, cc, d] in [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ] {
        part.quad(v[a], v[b], v[cc], v[d]);
    }
}

/// Meubles de cuisine (S10.1) : socle en retrait, caisson et façades générés (pas de modèle
/// importé). Portes côte à côte (deux étages pour une colonne), tiroirs empilés.
fn cabinets(level: &Level, parts: &mut Vec<Part>) {
    use plancraft_model::{CabinetKind, FrontKind};
    for c in &level.cabinets {
        let colored = |rgba: [u8; 4]| {
            let mut part = Part::new(c.id, level.id, "furniture", None);
            part.rgba = Some(rgba);
            part
        };
        let (mut body, mut front, mut plinth) = (
            colored(CABINET_BODY),
            colored(CABINET_FRONT),
            colored(CABINET_PLINTH),
        );
        let z0 = level.elevation + c.elevation;
        let (w, d, h) = (c.width / 2.0, c.depth / 2.0, c.height);
        let base = plancraft_commands::kitchen::plinth(c);
        if base > 0.0 {
            cuboid(
                &mut plinth,
                c,
                z0,
                [-w, -d, 0.0],
                [w, d - PLINTH_SETBACK, base],
            );
        }
        let face = d - FRONT;
        if c.kind == CabinetKind::Filler {
            cuboid(&mut front, c, z0, [-w, face, base], [w, d, h]);
        } else {
            cuboid(&mut body, c, z0, [-w, -d, base], [w, face, h]);
            let doors = c
                .fronts
                .iter()
                .filter(|f| f.kind == FrontKind::Door)
                .count();
            let drawers = c.fronts.len() - doors;
            // Grille des façades : colonnes × étages.
            let (cols, rows) = if drawers > 0 && doors == 0 {
                (1, drawers)
            } else if c.kind == CabinetKind::Tall && c.fronts.len() >= 2 {
                (c.fronts.len().div_ceil(2), 2)
            } else {
                (c.fronts.len().max(1), 1)
            };
            if !c.fronts.is_empty() {
                let (cw, rh) = (c.width / cols as f64, (h - base) / rows as f64);
                for r in 0..rows {
                    for k in 0..cols {
                        let x0 = -w + cw * k as f64 + FRONT_GAP / 2.0;
                        let z = base + rh * r as f64 + FRONT_GAP / 2.0;
                        cuboid(
                            &mut front,
                            c,
                            z0,
                            [x0, face, z],
                            [x0 + cw - FRONT_GAP, d, z + rh - FRONT_GAP],
                        );
                    }
                }
            }
        }
        parts.extend([plinth, body, front].into_iter().filter(|p| !p.is_empty()));
    }
}

/// Teinte d'un plan de travail selon son matériau (S10.2), à défaut d'une couleur de matériau
/// du projet.
fn worktop_rgba(p: &Project, material: Option<&str>) -> [u8; 4] {
    if let Some(hex) = material.and_then(|m| plancraft_commands::material::color(p, m)) {
        if let Some(c) = parse_hex(&hex) {
            return c;
        }
    }
    match material.unwrap_or("laminate") {
        "solid_wood" => [176, 130, 86, 255],
        "quartz" => [214, 214, 210, 255],
        "ceramic" => [120, 118, 114, 255],
        "stainless_steel" => [196, 200, 204, 255],
        "glass" => [200, 222, 226, 255],
        "compact" => [70, 70, 72, 255],
        _ => [226, 222, 212, 255],
    }
}

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([v(0)?, v(2)?, v(4)?, 255])
}

/// Teinte d'une crédence sans matériau.
const BACKSPLASH: [u8; 4] = [204, 200, 192, 255];

/// Plans de travail (S10.2) : dalle percée de ses découpes, crédence le long des murs.
fn worktops(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    use plancraft_geom::slabs::{difference, ring_region, union};
    for w in &level.worktops {
        let g = plancraft_commands::worktop::geometry(level, &p.wall_types, w);
        if g.outline.is_empty() {
            continue;
        }
        let holes = union(&g.cutouts.iter().map(|r| ring_region(r)).collect::<Vec<_>>());
        let slab = difference(&g.outline, &holes);
        let mut top = Part::new(w.id, level.id, "furniture", None);
        top.rgba = Some(worktop_rgba(p, w.material_id.as_deref()));
        top.prism(&slab, level.elevation + g.bottom, level.elevation + g.top);
        parts.push(top);
        if let (Some(b), Some(h)) = (&w.backsplash, g.backsplash_height) {
            let mut panel = Part::new(w.id, level.id, "furniture", None);
            panel.rgba = Some(match b.material_id.as_deref() {
                Some(m) => worktop_rgba(p, Some(m)),
                None => BACKSPLASH,
            });
            for r in &g.backsplash {
                panel.prism(
                    &ring_region(r),
                    level.elevation + g.top,
                    level.elevation + g.top + h,
                );
            }
            parts.push(panel);
        }
    }
}

const APPLIANCE_STEEL: [u8; 4] = [178, 182, 186, 255];
const APPLIANCE_DARK: [u8; 4] = [40, 40, 44, 255];

/// Pavé `[lo, hi]` dans le repère local d'un appareil (z depuis `z0`).
fn appliance_box(
    part: &mut Part,
    a: &plancraft_model::Appliance,
    z0: f64,
    lo: [f64; 3],
    hi: [f64; 3],
) {
    let at = |x: f64, y: f64, z: f64| {
        let q = plancraft_commands::appliance::to_level_a(a, [x, y]);
        [q[0], q[1], z0 + z]
    };
    let v = [
        at(lo[0], lo[1], lo[2]),
        at(hi[0], lo[1], lo[2]),
        at(hi[0], hi[1], lo[2]),
        at(lo[0], hi[1], lo[2]),
        at(lo[0], lo[1], hi[2]),
        at(hi[0], lo[1], hi[2]),
        at(hi[0], hi[1], hi[2]),
        at(lo[0], hi[1], hi[2]),
    ];
    for [i, j, k, l] in [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ] {
        part.quad(v[i], v[j], v[k], v[l]);
    }
}

/// Électroménager (S10.3) : appareil debout ou en hauteur en pavé ; encastré, sa façade seule
/// devant celle du meuble ; plaque en plaque sombre sur le plan ; évier en cuve sous le plan.
fn appliances(_p: &Project, level: &Level, parts: &mut Vec<Part>) {
    use plancraft_model::ApplianceKind;
    for a in &level.appliances {
        let mut part = Part::new(a.id, level.id, "furniture", None);
        let z0 = level.elevation + a.elevation;
        let (w, d, h) = (a.width / 2.0, a.depth / 2.0, a.height);
        match (a.kind, a.worktop_id.is_some(), a.host_cabinet_id.is_some()) {
            (ApplianceKind::Hob, true, _) => {
                part.rgba = Some(APPLIANCE_DARK);
                appliance_box(&mut part, a, z0, [-w, -d, 0.0], [w, d, 6.0]);
            }
            (ApplianceKind::Sink, true, _) => {
                part.rgba = Some(APPLIANCE_STEEL);
                appliance_box(
                    &mut part,
                    a,
                    z0,
                    [-w + 40.0, -d + 40.0, 0.0],
                    [w - 40.0, d - 40.0, 2.0],
                );
            }
            (_, _, true) => {
                part.rgba = Some(APPLIANCE_STEEL);
                appliance_box(
                    &mut part,
                    a,
                    z0,
                    [-w + 2.0, d - FRONT, 0.0],
                    [w - 2.0, d + 2.0, h],
                );
            }
            _ => {
                part.rgba = Some(APPLIANCE_STEEL);
                appliance_box(&mut part, a, z0, [-w, -d, 0.0], [w, d, h]);
            }
        }
        parts.push(part);
    }
}

/// Coordonnées d'un sommet sur le plan de sa face, en mm (S06.9/REQ-03) : le long du mur depuis
/// son départ et en hauteur depuis le pied du niveau ; en plan (x, y) pour un sol, un plafond
/// (rampant compris, projeté) ou un plancher.
pub fn face_coords(
    level: &Level,
    part: &Part,
    q: P3,
    types: &[plancraft_model::WallType],
) -> [f64; 2] {
    if matches!(part.face, Some("left" | "right")) {
        if let Some(w) = level.walls.iter().find(|w| w.id == part.object_id) {
            let f = WallFrame::of(w, types);
            return wall_coords(level, &f, q);
        }
    }
    [q[0], q[1]]
}

/// Coordonnées, en mm, d'un point sur la face d'un mur : le long du mur et en hauteur.
fn wall_coords(level: &Level, f: &WallFrame, q: P3) -> [f64; 2] {
    let u = (q[0] - f.origin[0]) * f.d[0] + (q[1] - f.origin[1]) * f.d[1];
    [u, q[2] - level.elevation]
}

/// Coordonnées de texture d'une face : décalage, rotation puis côté du motif (S06.9/REQ-04,
/// REQ-05). En nombre de motifs : 1 = un motif.
pub fn texture_uv(c: [f64; 2], t: &plancraft_model::TextureTransform, side_mm: f64) -> [f32; 2] {
    let side = t.scale_mm.unwrap_or(side_mm).max(1.0);
    let (x, y) = (c[0] - t.offset_mm[0], c[1] - t.offset_mm[1]);
    let (s, k) = (-t.rotation_deg).to_radians().sin_cos();
    [
        ((x * k - y * s) / side) as f32,
        ((x * s + y * k) / side) as f32,
    ]
}

/// Motif retourné autour de ses propres lignes, quand le tracé du mur va de droite à gauche pour
/// qui regarde la face : l'image se lit à l'endroit et le motif ne bouge pas (#624).
fn readable([u, v]: [f32; 2], leftward: bool) -> [f32; 2] {
    [if leftward { -u } else { u }, v]
}

/// Coordonnées, en mm, d'un point sur le plan d'un triangle de normale `n` : horizontale du plan
/// puis montée dans la pente, pour que les rangs de tuiles suivent l'égout (S06.9/REQ-03).
fn plane_coords(n: P3, q: P3) -> [f64; 2] {
    let flat = n[0].hypot(n[1]);
    if flat < 1e-6 {
        return [q[0], q[1]];
    }
    let h = [-n[1] / flat, n[0] / flat];
    // Montée du plan : vers le haut, quel que soit le sens de la normale.
    let up = [-n[0] * n[2] / flat, -n[1] * n[2] / flat, flat];
    [
        q[0] * h[0] + q[1] * h[1],
        q[0] * up[0] + q[1] * up[1] + q[2] * up[2],
    ]
}

/// Texture et coordonnées d'une finition texturée (S06.9) ; les autres morceaux ne changent pas.
fn texture_part(p: &Project, level: &Level, part: &mut Part) {
    let Some(Look::Finish(m)) = &part.look else {
        return;
    };
    // Toitures, lucarnes et zones de revêtement : chaque face dans son propre plan.
    let sloped = part.face.is_none() && matches!(part.category, "roof" | "wall" | "finish_zone");
    let own = part.face.or(sloped.then_some(COVERING)).map(|face| Motif {
        object_id: part.object_id,
        face,
        wall: None,
        origin: 0.0,
    });
    let Some(motif) = part.motif.or(own) else {
        return;
    };
    let Some(tex) = plancraft_commands::material::texture(p, m) else {
        return;
    };
    let t = plancraft_commands::material::texture_transform(p, motif.object_id, motif.face);
    // Le motif d'une façade de lucarne ou d'une zone suit le mur, repéré depuis son départ
    // ou depuis le bord de la zone.
    let wall = level
        .walls
        .iter()
        .find(|w| motif.wall == Some(w.id))
        .map(|w| WallFrame::of(w, &p.wall_types));
    part.uvs = if sloped {
        let mut uvs = vec![[0.0; 2]; part.positions.len()];
        for k in 0..part.triangles.len() {
            let [a, b, c] = part.triangle(k);
            let n = v3::normalize(v3::cross(v3::sub(b, a), v3::sub(c, a)));
            for (i, q) in part.triangles[k].into_iter().zip([a, b, c]) {
                let mut leftward = false;
                let c = match &wall {
                    Some(f)
                        if (n[0] * f.d[0] + n[1] * f.d[1]).abs() < 0.01 && n[2].abs() < 0.01 =>
                    {
                        // Face à gauche du tracé : sa normale est à gauche de la direction.
                        leftward = f.d[0] * n[1] - f.d[1] * n[0] > 0.0;
                        let [u, v] = wall_coords(level, f, q);
                        [u - motif.origin, v]
                    }
                    // Jouées et tableaux : rangs à la même hauteur que sur la façade.
                    Some(_) => plane_coords(n, [q[0], q[1], q[2] - level.elevation]),
                    None => plane_coords(n, q),
                };
                uvs[i as usize] = readable(texture_uv(c, &t, tex.side_mm), leftward);
            }
        }
        uvs
    } else {
        part.positions
            .iter()
            .map(|q| {
                let c = face_coords(level, part, *q, &p.wall_types);
                readable(texture_uv(c, &t, tex.side_mm), part.face == Some("left"))
            })
            .collect()
    };
    part.texture = Some(tex);
}

/// Couleur de la finition d'une face, si elle en a une (S06.7).
fn finish_rgba(p: &Project, h: Holder<'_>, face: &str) -> Option<([u8; 4], Look)> {
    let m = plancraft_commands::material::finish(p, h, face)?;
    plancraft_commands::material::color(p, &m)
        .as_deref()
        .and_then(plancraft_commands::phase::parse_color)
        .map(|c| (c, Look::Finish(m)))
}

/// Finition affectée à un objet sans face (toiture, lucarne).
fn object_finish(p: &Project, level: &Level, id: ProjectId) -> Option<([u8; 4], Look)> {
    finish_rgba(p, Holder::Other(id, level.id), "")
}

/// Finition extérieure du mur de façade que prolonge une lucarne d'emprise `footprint`.
fn facade_finish(
    p: &Project,
    level: &Level,
    footprint: &[Point],
    e: &plancraft_geom::roof::OutlineEdge,
) -> Option<(([u8; 4], Look), Motif)> {
    let (w, side) = plancraft_geom::roof::facade_wall(level, footprint, e)?;
    let face = match side {
        WallSide::Left => "left",
        WallSide::Right => "right",
    };
    let motif = Motif {
        object_id: w.id,
        face,
        wall: Some(w.id),
        origin: 0.0,
    };
    Some((finish_rgba(p, Holder::Wall(level, w), face)?, motif))
}

/// Partie d'un mur au-dessus de son haut, sous le rampant : ses couches, et la pellicule de finition
/// de chaque face comme sur le reste du mur.
fn gable_parts(
    p: &Project,
    level: &Level,
    gable: &plancraft_geom::roof::Gable,
    parts: &mut Vec<Part>,
) {
    let Some(w) = level.walls.iter().find(|w| w.id == gable.wall_id) else {
        return;
    };
    // Mêmes couches et mêmes matériaux que le reste du mur.
    let bands = w.bands(&p.wall_types);
    let last = bands.len() - 1;
    for (k, band) in bands.iter().enumerate() {
        let mut layer = gable.clone();
        if k > 0 {
            layer.frame.lo = band.lo;
        }
        if k < last {
            layer.frame.hi = band.hi;
        }
        let mut part = Part::new(w.id, level.id, "wall", band.material_id.clone());
        for face in layer.faces() {
            polygon(&mut part, &face);
        }
        parts.push(part);
    }
    for (side, face, sgn) in [
        (WallSide::Left, "left", 1.0),
        (WallSide::Right, "right", -1.0),
    ] {
        let Some(finish) = finish_rgba(p, Holder::Wall(level, w), face) else {
            continue;
        };
        let o1 = gable.frame.face(side) + sgn * (lining_depth(w, side) + FINISH_GAP);
        let o2 = o1 + sgn * FINISH_FILM;
        let mut film = gable.clone();
        film.frame.lo = o1.min(o2);
        film.frame.hi = o1.max(o2);
        let mut part = Part::new(w.id, level.id, "finish", None);
        part.finished(Some(finish));
        part.face = Some(face);
        for f in film.faces() {
            polygon(&mut part, &f);
        }
        parts.push(part);
    }
}

/// Toitures (S15.4/REQ-09) : chaque pan en dalle inclinée de l'épaisseur du complexe ; murs
/// pignons prolongés jusqu'au rampant (morceaux du mur, REQ-07).
fn roofs(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    for r in &level.roofs {
        let Ok(g) = plancraft_geom::roof::compute(p, level, r) else {
            continue;
        };
        // Charpente (S15.2) : une poutre par pièce, sous la couverture.
        if let Some(f) = &r.framing {
            let mut part = Part::new(f.id, level.id, "framing", None);
            for m in plancraft_geom::framing::compute(&g, f).members {
                for face in beam(m.a, m.b, m.section.width, m.section.height) {
                    polygon(&mut part, &face);
                }
            }
            parts.push(part);
        }
        let covering = object_finish(p, level, g.roof_id);
        let mut part = Part::new(g.roof_id, level.id, "roof", None);
        part.finished(covering.clone());
        for (_, face) in g.faces() {
            polygon(&mut part, &face);
        }
        parts.push(part);
        // Lucarnes (S15.1/REQ-05) : façade et jouées comme des murs, toit comme la toiture,
        // baie percée avec son cadre et sa vitre.
        for d in &g.dormers {
            let mut walls = Part::new(d.id, level.id, "wall", None);
            let mut roof = Part::new(d.id, level.id, "roof", None);
            let mut glass = Part::new(d.id, level.id, "glass", None);
            let mut frame = Part::new(d.id, level.id, "frame", None);
            // Terrasse rentrante (S15.13).
            let mut floor = Part::new(d.id, level.id, "slab", None);
            let mut rail = Part::new(d.id, level.id, "railing", None);
            // Sans finition propre, la lucarne prend celle de la façade et de la couverture.
            if let Some(own) = object_finish(p, level, d.id) {
                walls.finished(Some(own));
            } else if let Some((f, m)) = facade_finish(p, level, &d.footprint, &g.outline[d.plane])
            {
                walls.finished(Some(f));
                walls.motif = Some(m);
            }
            roof.motif = Some(Motif {
                object_id: g.roof_id,
                face: COVERING,
                wall: None,
                origin: 0.0,
            });
            roof.finished(covering.clone());
            for (kind, face) in &d.volumes() {
                match kind {
                    DormerPart::Wall => polygon(&mut walls, face),
                    DormerPart::Roof => polygon(&mut roof, face),
                    DormerPart::Rail => polygon(&mut rail, face),
                    // 2 mm au-dessus du plancher du niveau, souvent à la même hauteur.
                    DormerPart::Floor => {
                        let up: Vec<P3> = face.iter().map(|q| [q[0], q[1], q[2] + 2.0]).collect();
                        polygon(&mut floor, &up);
                    }
                    DormerPart::Glass => polygon(&mut glass, face),
                    DormerPart::Frame => polygon(&mut frame, face),
                }
            }
            parts.extend([walls, roof, glass]);
            for part in [frame, floor, rail] {
                if !part.positions.is_empty() {
                    parts.push(part);
                }
            }
        }
        // Fenêtres de toit (S15.8/REQ-04) : cadre, ouvrant et vitrage.
        // Les fenêtres d'un groupe (S15.9) ne font qu'un objet.
        for group in g.windows.chunk_by(|a, b| a.id == b.id) {
            let mut frame = Part::new(group[0].id, level.id, "frame", None);
            let mut glass = Part::new(group[0].id, level.id, "glass", None);
            for (part, face) in group.iter().flat_map(|w| outer_faces(&w.faces)) {
                match part {
                    WindowPart::Glass => polygon(&mut glass, face),
                    WindowPart::Frame | WindowPart::Sash => polygon(&mut frame, face),
                }
            }
            parts.extend([frame, glass]);
        }
        for gable in &g.gables {
            gable_parts(p, level, gable, parts);
        }
        // Marches entre pans (#661, #662) : mur prolongé, ou panneau de la couleur du toit.
        for x in g.flanks.iter().filter(|x| !x.taken) {
            if x.wall {
                gable_parts(p, level, &x.piece, parts);
                continue;
            }
            let mut part = Part::new(g.roof_id, level.id, "roof", None);
            part.finished(covering.clone());
            for face in x.piece.faces() {
                polygon(&mut part, &face);
            }
            parts.push(part);
        }
    }
}

/// Faces de boîtes posées bout à bout, sans celles où deux boîtes de même nature se touchent en
/// entier : elles sont à l'intérieur de la pièce.
fn outer_faces(faces: &[(WindowPart, Vec<P3>)]) -> impl Iterator<Item = &(WindowPart, Vec<P3>)> {
    let same = |a: &[P3], b: &[P3]| {
        let on = |p: &P3| b.iter().any(|q| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-3));
        a.len() == b.len() && a.iter().all(on)
    };
    let inner = move |k: usize| {
        let (part, f) = &faces[k];
        let mut others = faces.iter().enumerate();
        others.any(|(j, (p, g))| j != k && p == part && same(f, g))
    };
    (0..faces.len())
        .filter(move |k| !inner(*k))
        .map(|k| &faces[k])
}

/// Murs qui suivent la toiture (S03.10) : leurs morceaux sont arasés à la sous-face des pans,
/// et la partie qui monte au-dessus de leur haut propre est ajoutée (hors pignons déjà prolongés
/// par la toiture).
fn roof_walls(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    let mut extra = Vec::new();
    for a in &level.roof_attachments {
        let Some(w) = level.walls.iter().find(|w| w.id == a.wall_id) else {
            continue;
        };
        let Some(g) = plancraft_commands::wall_roof::attached_roof(p, level, w.id) else {
            continue;
        };
        if !plancraft_geom::wall_roof::covered(w, &g) {
            continue;
        }
        for part in parts.iter_mut().filter(|q| q.object_id == w.id) {
            under(part, &g.surface);
        }
        let outline = plancraft_geom::wall_roof::outline(level, w, &g);
        wall_ends(p, level, w, &outline, &mut extra);
        if g.gables.iter().any(|gb| gb.wall_id == w.id) {
            continue;
        }
        for ring in plancraft_geom::wall_roof::above(level, w, &outline) {
            let gable = plancraft_geom::roof::Gable {
                wall_id: w.id,
                frame: plancraft_geom::WallFrame::of(w, &p.wall_types),
                outline: ring,
                base: level.elevation + w.height,
                across: 0.0,
                miters: Default::default(),
                lean: Vec::new(),
            };
            gable_parts(p, level, &gable, &mut extra);
        }
    }
    parts.extend(extra);
}

/// Arase un volume sous la sous-face des pans : chaque triangle est coupé au bord des pans et à leur
/// sous-face, puis ce qui dépasse est rabattu dessus. Hors des pans, rien ne change.
fn under(part: &mut Part, surface: &[plancraft_geom::roof::RoofFacet]) {
    let pans: Vec<(Vec<Point>, [f64; 3])> = surface
        .iter()
        .map(|f| {
            let [a, b, c] = plancraft_geom::roof_skeleton::plane_of(&f.pts);
            (f.plan(), [a, b, c - f.vt])
        })
        .collect();
    let old = (
        std::mem::take(&mut part.positions),
        std::mem::take(&mut part.triangles),
    );
    for t in old.1 {
        let whole = t.map(|k| old.0[k as usize]);
        let mut left = vec![whole.to_vec()];
        let mut done: Vec<Vec<P3>> = Vec::new();
        let mut cut = false;
        for (plan, z) in &pans {
            let over = |q: &P3| q[2] - (z[0] * q[0] + z[1] * q[1] + z[2]);
            // Un morceau, si haut soit-il, reste entier quand rien n'y dépasse.
            if whole.iter().all(|q| over(q) <= 1e-6) {
                continue;
            }
            let mut outside = Vec::new();
            for mut piece in left {
                for k in 0..plan.len() {
                    let (a, b) = (plan[k], plan[(k + 1) % plan.len()]);
                    let side = |q: &P3| {
                        let d = [b[0] - a[0], b[1] - a[1]];
                        let l = d[0].hypot(d[1]).max(1e-9);
                        (d[0] * (q[1] - a[1]) - d[1] * (q[0] - a[0])) / l
                    };
                    let (inside, out) = halves(&piece, side);
                    outside.extend(out);
                    piece = inside.unwrap_or_default();
                    if piece.is_empty() {
                        break;
                    }
                }
                if piece.is_empty() {
                    continue;
                }
                let (high, low) = halves(&piece, over);
                done.extend(low);
                if let Some(mut high) = high {
                    cut = true;
                    for q in &mut high {
                        q[2] -= over(q);
                    }
                    done.push(high);
                }
            }
            left = outside;
        }
        if !cut {
            part.push(whole[0], whole[1], whole[2]);
            continue;
        }
        done.extend(left);
        for f in done {
            for k in 1..f.len() - 1 {
                let (a, b, c) = (f[0], f[k], f[k + 1]);
                // Un côté vertical rabattu n'a plus d'aire.
                if v3::length(v3::cross(v3::sub(b, a), v3::sub(c, a))) > 1e-3 {
                    part.push(a, b, c);
                }
            }
        }
    }
}

/// Polygone convexe coupé en deux là où `side` s'annule : partie positive, partie négative.
fn halves(pts: &[P3], side: impl Fn(&P3) -> f64) -> (Option<Vec<P3>>, Option<Vec<P3>>) {
    const FLAT: f64 = 1e-6;
    let (mut plus, mut minus) = (Vec::new(), Vec::new());
    for (k, a) in pts.iter().enumerate() {
        let b = &pts[(k + 1) % pts.len()];
        let (u, v) = (side(a), side(b));
        if u >= -FLAT {
            plus.push(*a);
        }
        if u <= FLAT {
            minus.push(*a);
        }
        if (u > FLAT && v < -FLAT) || (u < -FLAT && v > FLAT) {
            let t = u / (u - v);
            let q = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
            plus.push(q);
            minus.push(q);
        }
    }
    // Une pièce tout entière sur la limite va d'un seul côté.
    let some = |x: Vec<P3>, far: bool| (x.len() > 2 && far).then_some(x);
    let far = |sign: f64| pts.iter().any(|q| side(q) * sign > FLAT);
    let (p, m) = (far(1.0), far(-1.0));
    (some(plus, p || !m), some(minus, m))
}

/// Bouts verticaux d'un mur attaché là où son haut fait une marche (bord d'un pan), sous son haut
/// propre ; au-dessus, les morceaux ajoutés portent le leur.
fn wall_ends(
    p: &Project,
    level: &Level,
    w: &plancraft_model::Wall,
    outline: &[Point],
    parts: &mut Vec<Part>,
) {
    let f = WallFrame::of(w, &p.wall_types);
    let own = level.elevation + w.height;
    for k in 2..outline.len() - 1 {
        // Le haut du contour va de la fin du mur vers son début.
        let (a, b) = (outline[k], outline[k + 1]);
        if (a[0] - b[0]).abs() > 1e-6 || a[0] < 1.0 || a[0] > w.length() - 1.0 {
            continue;
        }
        let (z0, z1) = (a[1].min(b[1]), a[1].max(b[1]).min(own));
        if z1 - z0 < 1.0
            || w.openings
                .iter()
                .any(|o| (o.span()[0]..=o.span()[1]).contains(&a[0]))
        {
            continue;
        }
        for band in w.bands(&p.wall_types) {
            let mut part = Part::new(w.id, level.id, "wall", band.material_id.clone());
            let (q, r) = (f.at(a[0], band.lo), f.at(a[0], band.hi));
            let mut face = vec![
                [q[0], q[1], z0],
                [r[0], r[1], z0],
                [r[0], r[1], z1],
                [q[0], q[1], z1],
            ];
            // Tourné vers la partie basse ; `a` est du côté de la fin du mur.
            if a[1] > b[1] {
                face.reverse();
            }
            polygon(&mut part, &face);
            parts.push(part);
        }
    }
}

/// Faces d'une poutre d'axe `a → b`, de largeur horizontale `w` et de hauteur `h`, sommets dans
/// le sens trigonométrique vus de l'extérieur.
fn beam(a: P3, b: P3, w: f64, h: f64) -> Vec<Vec<P3>> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
    let u = [d[0] / l, d[1] / l, d[2] / l];
    // Largeur horizontale, perpendiculaire à l'axe ; hauteur perpendiculaire aux deux.
    let hl = u[0].hypot(u[1]);
    let s = if hl < 1e-9 {
        [1.0, 0.0, 0.0]
    } else {
        [u[1] / hl, -u[0] / hl, 0.0]
    };
    let t = [
        s[1] * u[2] - s[2] * u[1],
        s[2] * u[0] - s[0] * u[2],
        s[0] * u[1] - s[1] * u[0],
    ];
    let c = |p: P3, i: f64, j: f64| {
        [
            p[0] + s[0] * i * w / 2.0 + t[0] * j * h / 2.0,
            p[1] + s[1] * i * w / 2.0 + t[1] * j * h / 2.0,
            p[2] + s[2] * i * w / 2.0 + t[2] * j * h / 2.0,
        ]
    };
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let ring = |p: P3| corners.map(|(i, j)| c(p, i, j));
    let (ra, rb) = (ring(a), ring(b));
    // `s × t = u` : l'anneau de `b` est trigonométrique vu de `b` (dehors), celui de `a` à
    // rebours.
    let mut out = vec![rb.to_vec(), ra.iter().rev().copied().collect()];
    for k in 0..4 {
        let n = (k + 1) % 4;
        out.push(vec![ra[k], ra[n], rb[n], rb[k]]);
    }
    out
}

/// Équipements de chauffage et de ventilation (S19.1/REQ-04) : leur volume, prisme de leur
/// emprise entre le dessous et le dessus ; un plancher chauffant, noyé dans la dalle, n'a pas de
/// volume propre.
fn hvac(p: &Project, level: &Level, parts: &mut Vec<Part>) {
    for e in level.hvac.iter().filter(|e| e.zone.is_empty()) {
        let foot = plancraft_commands::hvac::footprint(level, &p.wall_types, e);
        let z0 = level.elevation + e.elevation;
        let mut part = Part::new(e.id, level.id, "hvac", None);
        part.prism(&ring_region(&foot), z0, z0 + e.size[2]);
        parts.push(part);
    }
}

/// Polygone plan convexe en éventail, dans l'ordre de ses sommets.
fn polygon(part: &mut Part, pts: &[P3]) {
    for k in 1..pts.len().saturating_sub(1) {
        part.push(pts[0], pts[k], pts[k + 1]);
    }
}

/// Couleur de base d'un morceau (REQ-06) : celle de sa finition, sinon de son matériau, sinon
/// celle de sa catégorie.
pub fn color(part: &Part) -> [f32; 4] {
    if let Some(c) = part.rgba {
        return c.map(|v| f32::from(v) / 255.0);
    }
    if let Some(c) = part
        .material
        .as_deref()
        .and_then(plancraft_commands::walltype::material)
        .and_then(|m| m.color.as_deref())
        .and_then(plancraft_commands::phase::parse_color)
    {
        return c.map(|v| f32::from(v) / 255.0);
    }
    let rgb: [f32; 3] = match part.category {
        "wall" | "lining" => [0.93, 0.92, 0.89],
        "slab" => [0.80, 0.79, 0.76],
        "stair" => [0.72, 0.56, 0.38],
        "ceiling" => [0.97, 0.97, 0.96],
        "frame" => [0.36, 0.36, 0.38],
        "glass" => [0.60, 0.76, 0.88],
        "door" => [0.78, 0.66, 0.50],
        "guardrail" | "railing" => [0.40, 0.40, 0.42],
        "roof" => [0.62, 0.33, 0.24],
        "framing" => [0.80, 0.64, 0.42],
        "ground" => [0.69, 0.76, 0.60],
        "hvac" => [0.94, 0.94, 0.95],
        _ => [0.8, 0.8, 0.8],
    };
    [rgb[0], rgb[1], rgb[2], 1.0]
}
