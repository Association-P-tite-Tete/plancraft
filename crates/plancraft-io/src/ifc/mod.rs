//! Export IFC4 (S12.2) : écrivain écrit dans le projet, sans bibliothèque externe (INV-4).
//!
//! - Hiérarchie projet, site, bâtiment, un étage par niveau (REQ-02).
//! - Géométrie en extrusions de profils : murs (contour en plan, hauteur), dalles (contour,
//!   épaisseur sous le plancher fini), ouvertures (boîtes), espaces (contour, hauteur d'étage).
//! - GlobalId dérivé de l'identifiant PlanCraft de l'objet, ou d'une empreinte de l'identifiant
//!   du parent pour les entités sans identifiant propre : identiques d'un export à l'autre
//!   (REQ-07).
//! - Millimètre en unité de longueur (REQ-08), vue de référence IFC4 ADD2 TC1 (REQ-13).
//! - Objets sans équivalent pris en charge ici (doublages) : `IfcBuildingElementProxy`, listés
//!   dans le rapport (REQ-11).

mod equipment;
pub mod step;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use plancraft_geom::{
    level_linings, level_walls_typed, level_walls_uncut, slabs, wall_rectangle_typed, WallFrame,
};
use plancraft_model::{
    Level, Opening, Project, ProjectId, Room, Slab, Wall, WallCategory, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use step::{global_id, reals, refs, Ref, Step, V};

/// Schéma écrit.
pub const SCHEMA: &str = "IFC4";
/// Vue de modèle déclarée dans l'en-tête (REQ-13).
pub const VIEW_DEFINITION: &str = "ViewDefinition [ReferenceView_V1.2]";
/// Marge des ouvertures de part et d'autre de l'objet percé, en mm.
const OPENING_MARGIN: f64 = 10.0;
/// Épaisseur du corps d'une porte, en mm.
const DOOR_DEPTH: f64 = 50.0;

/// Catégories d'objets exportables (filtre `include`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Wall,
    Slab,
    Door,
    Window,
    Space,
    Stair,
    Lining,
    Roof,
    Railing,
    Covering,
    Furniture,
    Sanitary,
    Electrical,
    Pipe,
}

impl Category {
    pub const ALL: [Category; 14] = [
        Category::Wall,
        Category::Slab,
        Category::Door,
        Category::Window,
        Category::Space,
        Category::Stair,
        Category::Lining,
        Category::Roof,
        Category::Railing,
        Category::Covering,
        Category::Furniture,
        Category::Sanitary,
        Category::Electrical,
        Category::Pipe,
    ];
}

/// Réglages de l'export.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Catégories écrites.
    pub include: BTreeSet<Category>,
    /// Horodatage de l'en-tête (ISO 8601).
    pub timestamp: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            include: Category::ALL.into_iter().collect(),
            timestamp: "1970-01-01T00:00:00".into(),
        }
    }
}

/// Fichier écrit et son rapport.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub text: String,
    /// Nombre d'entités STEP.
    pub entities: usize,
    /// Objets exportés en `IfcBuildingElementProxy` (REQ-11).
    pub proxies: Vec<ProjectId>,
    /// Objets écrits par catégorie (S12.19).
    pub counts: BTreeMap<Category, usize>,
}

/// Identifiant de 128 bits dérivé de `id` et d'un suffixe (entités sans identifiant propre).
fn derived(id: ProjectId, suffix: &str) -> [u8; 16] {
    let mut h = Sha256::new();
    h.update(id.as_bytes());
    h.update(suffix.as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    b
}

fn gid(id: ProjectId) -> V {
    V::Str(global_id(*id.as_bytes()))
}

fn gid_of(id: ProjectId, suffix: &str) -> V {
    V::Str(global_id(derived(id, suffix)))
}

struct Writer<'a> {
    p: &'a Project,
    s: Step,
    body: Ref,
    z: Ref,
    x: Ref,
    origin: Ref,
    proxies: Vec<ProjectId>,
    include: &'a BTreeSet<Category>,
    /// Jeu de couches déjà écrit pour chaque type de mur.
    layer_sets: HashMap<ProjectId, Ref>,
    /// Matériaux déjà écrits.
    materials: HashMap<String, Ref>,
    counts: BTreeMap<Category, usize>,
    /// Morceaux en plan de chaque doublage du niveau en cours.
    lining_shapes: HashMap<ProjectId, Vec<Vec<[f64; 2]>>>,
}

impl Writer<'_> {
    fn point3(&mut self, x: f64, y: f64, z: f64) -> Ref {
        self.s.add("IFCCARTESIANPOINT", vec![reals(&[x, y, z])])
    }

    fn placement3(&mut self, at: [f64; 3]) -> Ref {
        let o = if at == [0.0; 3] {
            self.origin
        } else {
            self.point3(at[0], at[1], at[2])
        };
        self.s.add(
            "IFCAXIS2PLACEMENT3D",
            vec![o.into(), self.z.into(), self.x.into()],
        )
    }

    fn local(&mut self, parent: Option<Ref>, at: [f64; 3]) -> Ref {
        let a = self.placement3(at);
        self.s.add(
            "IFCLOCALPLACEMENT",
            vec![parent.map_or(V::Null, V::Ref), a.into()],
        )
    }

    /// Polyligne fermée d'un contour en plan.
    fn polyline(&mut self, ring: &[[f64; 2]]) -> Ref {
        let mut pts: Vec<Ref> = ring
            .iter()
            .map(|p| self.s.add("IFCCARTESIANPOINT", vec![reals(&[p[0], p[1]])]))
            .collect();
        if let Some(first) = pts.first().copied() {
            if ring.first() != ring.last() {
                pts.push(first);
            }
        }
        self.s.add("IFCPOLYLINE", vec![refs(&pts)])
    }

    /// Profil d'un contour extérieur et de ses trous.
    fn profile(&mut self, rings: &[Vec<[f64; 2]>]) -> Option<Ref> {
        let outer = rings.first().filter(|r| r.len() >= 3)?;
        let o = self.polyline(outer);
        let holes: Vec<Ref> = rings[1..]
            .iter()
            .filter(|r| r.len() >= 3)
            .map(|r| self.polyline(r))
            .collect();
        Some(if holes.is_empty() {
            self.s.add(
                "IFCARBITRARYCLOSEDPROFILEDEF",
                vec![V::Enum("AREA"), V::Null, o.into()],
            )
        } else {
            self.s.add(
                "IFCARBITRARYPROFILEDEFWITHVOIDS",
                vec![V::Enum("AREA"), V::Null, o.into(), refs(&holes)],
            )
        })
    }

    /// Forme d'un solide extrudé vers le haut de `depth` depuis `z0`.
    pub(super) fn extrusion(
        &mut self,
        rings: &[Vec<[f64; 2]>],
        z0: f64,
        depth: f64,
    ) -> Option<Ref> {
        if depth <= 0.0 {
            return None;
        }
        let profile = self.profile(rings)?;
        let pos = self.placement3([0.0, 0.0, z0]);
        let solid = self.s.add(
            "IFCEXTRUDEDAREASOLID",
            vec![profile.into(), pos.into(), self.z.into(), depth.into()],
        );
        let rep = self.s.add(
            "IFCSHAPEREPRESENTATION",
            vec![
                self.body.into(),
                "Body".into(),
                "SweptSolid".into(),
                refs(&[solid]),
            ],
        );
        Some(self.s.add(
            "IFCPRODUCTDEFINITIONSHAPE",
            vec![V::Null, V::Null, refs(&[rep])],
        ))
    }

    /// Forme de plusieurs solides extrudés (un par contour, sans trou) de `depth` depuis `z0`.
    fn extrusions(&mut self, pieces: &[Vec<[f64; 2]>], z0: f64, depth: f64) -> Option<Ref> {
        if depth <= 0.0 {
            return None;
        }
        let mut solids = Vec::new();
        for piece in pieces {
            if let Some(profile) = self.profile(std::slice::from_ref(piece)) {
                let pos = self.placement3([0.0, 0.0, z0]);
                solids.push(self.s.add(
                    "IFCEXTRUDEDAREASOLID",
                    vec![profile.into(), pos.into(), self.z.into(), depth.into()],
                ));
            }
        }
        if solids.is_empty() {
            return None;
        }
        let rep = self.s.add(
            "IFCSHAPEREPRESENTATION",
            vec![
                self.body.into(),
                "Body".into(),
                "SweptSolid".into(),
                refs(&solids),
            ],
        );
        Some(self.s.add(
            "IFCPRODUCTDEFINITIONSHAPE",
            vec![V::Null, V::Null, refs(&[rep])],
        ))
    }

    fn rel_aggregates(&mut self, id: V, whole: Ref, parts: &[Ref]) {
        if parts.is_empty() {
            return;
        }
        self.s.add(
            "IFCRELAGGREGATES",
            vec![id, V::Null, V::Null, V::Null, whole.into(), refs(parts)],
        );
    }

    fn wall_material(&mut self, w: &Wall, t: &WallType) -> Ref {
        let set = match self.layer_sets.get(&t.id) {
            Some(set) => *set,
            None => {
                let set = self.layer_set(t);
                self.layer_sets.insert(t.id, set);
                set
            }
        };
        let lo = w.bands(&self.p.wall_types)[0].lo;
        self.s.add(
            "IFCMATERIALLAYERSETUSAGE",
            vec![
                set.into(),
                V::Enum("AXIS2"),
                V::Enum("POSITIVE"),
                lo.into(),
                V::Null,
            ],
        )
    }

    fn layer_set(&mut self, t: &WallType) -> Ref {
        let layers: Vec<Ref> = t
            .layers
            .iter()
            .map(|l| {
                let m = match self.materials.get(l.material_id.as_str()) {
                    Some(m) => *m,
                    None => {
                        let m = self.s.add(
                            "IFCMATERIAL",
                            vec![l.material_id.as_str().into(), V::Null, V::Null],
                        );
                        self.materials.insert(l.material_id.as_str().to_owned(), m);
                        m
                    }
                };
                self.s.add(
                    "IFCMATERIALLAYER",
                    vec![
                        m.into(),
                        l.thickness.into(),
                        V::Null,
                        V::Null,
                        V::Null,
                        V::Null,
                        V::Null,
                    ],
                )
            })
            .collect();
        self.s.add(
            "IFCMATERIALLAYERSET",
            vec![refs(&layers), t.name.as_str().into(), V::Null],
        )
    }

    /// Ouverture percée dans un objet hôte : boîte en plan × hauteur.
    fn opening(
        &mut self,
        id: V,
        name: &str,
        host: Ref,
        place: Ref,
        rings: &[Vec<[f64; 2]>],
        [z0, depth]: [f64; 2],
    ) -> Option<Ref> {
        self.void(id, name, host, place, rings, [z0, depth], "OPENING")
    }

    /// Vide dans un objet hôte, de type prédéfini `kind` (`OPENING` traversant, `RECESS` niche).
    #[allow(clippy::too_many_arguments)]
    fn void(
        &mut self,
        id: V,
        name: &str,
        host: Ref,
        place: Ref,
        rings: &[Vec<[f64; 2]>],
        [z0, depth]: [f64; 2],
        kind: &'static str,
    ) -> Option<Ref> {
        let shape = self.extrusion(rings, z0, depth)?;
        let pl = self.local(Some(place), [0.0; 3]);
        let o = self.s.add(
            "IFCOPENINGELEMENT",
            vec![
                id,
                V::Null,
                name.into(),
                V::Null,
                V::Null,
                pl.into(),
                shape.into(),
                V::Null,
                V::Enum(kind),
            ],
        );
        self.s.add(
            "IFCRELVOIDSELEMENT",
            vec![
                V::Str(global_id(derived_ref(host, o))),
                V::Null,
                V::Null,
                V::Null,
                host.into(),
                o.into(),
            ],
        );
        Some(o)
    }

    fn door_or_window(
        &mut self,
        frame: &WallFrame,
        o: &Opening,
        storey_place: Ref,
        wall: Ref,
    ) -> Option<Ref> {
        let window = o.kind.is_window();
        let cat = if window {
            Category::Window
        } else {
            Category::Door
        };
        if !self.include.contains(&cat) {
            return None;
        }
        let [a, b] = [o.offset, o.offset + o.width];
        let hole = vec![frame.rect(a, b, frame.lo - OPENING_MARGIN, frame.hi + OPENING_MARGIN)];
        let opening = self.opening(
            gid_of(o.id, "opening"),
            "Ouverture",
            wall,
            storey_place,
            &hole,
            [o.sill, o.height],
        )?;
        let [o1, o2] = if window {
            plancraft_geom::window_band(frame, o).unwrap_or([frame.lo, frame.hi])
        } else {
            let mid = (frame.lo + frame.hi) / 2.0;
            let d = DOOR_DEPTH.min(frame.hi - frame.lo);
            [mid - d / 2.0, mid + d / 2.0]
        };
        let body = vec![frame.rect(a, b, o1, o2)];
        let shape = self.extrusion(&body, o.sill, o.height);
        let pl = self.local(Some(storey_place), [0.0; 3]);
        let name = if window { "Fenêtre" } else { "Porte" };
        let (entity, kind) = if window {
            ("IFCWINDOW", "WINDOW")
        } else {
            ("IFCDOOR", "DOOR")
        };
        let filling = self.s.add(
            entity,
            vec![
                gid(o.id),
                V::Null,
                name.into(),
                V::Null,
                V::Null,
                pl.into(),
                shape.map_or(V::Null, V::Ref),
                V::Null,
                o.height.into(),
                o.width.into(),
                V::Enum(kind),
                V::Null,
                V::Null,
            ],
        );
        self.s.add(
            "IFCRELFILLSELEMENT",
            vec![
                gid_of(o.id, "fills"),
                V::Null,
                V::Null,
                V::Null,
                opening.into(),
                filling.into(),
            ],
        );
        Some(filling)
    }

    /// Mur : volume extrudé de ses morceaux en plan, raccords d'angle compris (sans quoi un carré
    /// de l'épaisseur manque à chaque angle), percé ensuite par ses ouvertures ; à défaut de
    /// morceau (mur entièrement recouvert), son rectangle.
    fn wall(&mut self, w: &Wall, pieces: &[Vec<[f64; 2]>], storey_place: Ref, out: &mut Vec<Ref>) {
        let types = &self.p.wall_types;
        let shape = if pieces.is_empty() {
            let outline = wall_rectangle_typed(w, types);
            self.extrusion(&[outline], 0.0, w.height)
        } else {
            self.extrusions(pieces, 0.0, w.height)
        };
        let pl = self.local(Some(storey_place), [0.0; 3]);
        let (name, kind) = match w.category {
            WallCategory::Wall => ("Mur", "STANDARD"),
            WallCategory::Partition => ("Cloison", "PARTITIONING"),
        };
        let wall = self.s.add(
            "IFCWALL",
            vec![
                gid(w.id),
                V::Null,
                name.into(),
                V::Null,
                V::Null,
                pl.into(),
                shape.map_or(V::Null, V::Ref),
                V::Null,
                V::Enum(kind),
            ],
        );
        out.push(wall);
        self.count(Category::Wall);
        if let Some(t) = w
            .walltype_id
            .and_then(|id| self.p.wall_types.iter().find(|t| t.id == id))
        {
            let usage = self.wall_material(w, t);
            self.s.add(
                "IFCRELASSOCIATESMATERIAL",
                vec![
                    gid_of(w.id, "material"),
                    V::Null,
                    V::Null,
                    V::Null,
                    refs(&[wall]),
                    usage.into(),
                ],
            );
        }
        let frame = WallFrame::of(w, types);
        for o in w.openings.iter().filter(|o| !o.kind.is_free()) {
            if let Some(f) = self.door_or_window(&frame, o, storey_place, wall) {
                out.push(f);
                self.count(if o.kind.is_window() {
                    Category::Window
                } else {
                    Category::Door
                });
            }
        }
        // Ouvertures libres et niches (S03.6) : vides du mur, sans remplissage. Le haut cintré
        // est exporté par sa boîte englobante.
        for o in w.openings.iter().filter(|o| o.kind.is_free()) {
            let [a, b] = o.span();
            let hole = vec![frame.rect(a, b, frame.lo - OPENING_MARGIN, frame.hi + OPENING_MARGIN)];
            self.opening(
                gid_of(o.id, "opening"),
                "Ouverture",
                wall,
                storey_place,
                &hole,
                [o.sill, o.height],
            );
        }
        for n in &w.niches {
            let ring = plancraft_geom::niche_outline(w, types, n);
            self.void(
                gid(n.id),
                "Niche",
                wall,
                storey_place,
                &[ring],
                [n.sill, n.height],
                "RECESS",
            );
        }
        // Doublages : revêtements `CLADDING` (S12.19/REQ-03).
        if self.include.contains(&Category::Lining) {
            for l in &w.linings {
                let shape = match self.lining_shapes.get(&l.id).cloned() {
                    Some(pieces) if !pieces.is_empty() => self.extrusions(&pieces, 0.0, w.height),
                    _ => None,
                };
                let pl = self.local(Some(storey_place), [0.0; 3]);
                let covering = self.s.add(
                    "IFCCOVERING",
                    vec![
                        gid(l.id),
                        V::Null,
                        "Doublage".into(),
                        V::Null,
                        V::Null,
                        pl.into(),
                        shape.map_or(V::Null, V::Ref),
                        V::Null,
                        V::Enum("CLADDING"),
                    ],
                );
                out.push(covering);
                self.count(Category::Lining);
            }
        }
    }

    fn slab(&mut self, level: &Level, slab: &Slab, storey_place: Ref, out: &mut Vec<Ref>) {
        let t = slab.thickness(level, &self.p.floor_types);
        let top = slab.offset;
        // Plancher sans contour (niveau sans pièce) : rien à exporter.
        let Some(shape) = self.extrusion(&slab.polygon, top - t, t) else {
            return;
        };
        let pl = self.local(Some(storey_place), [0.0; 3]);
        let r = self.s.add(
            "IFCSLAB",
            vec![
                gid(slab.id),
                V::Null,
                "Plancher".into(),
                V::Null,
                V::Null,
                pl.into(),
                shape.into(),
                V::Null,
                V::Enum("FLOOR"),
            ],
        );
        out.push(r);
        self.count(Category::Slab);
        // Trémies dont le centre est dans le plancher.
        for o in &level.slab_openings {
            let c = centroid(&o.polygon);
            let inside = slab.polygon.first().is_some_and(|outer| contains(outer, c));
            if inside {
                self.opening(
                    gid(o.id),
                    "Trémie",
                    r,
                    storey_place,
                    std::slice::from_ref(&o.polygon),
                    [top - t - OPENING_MARGIN, t + 2.0 * OPENING_MARGIN],
                );
            }
        }
    }

    fn space(&mut self, level: &Level, room: &Room, storey_place: Ref) -> Ref {
        let shape = self.extrusion(&room.polygon, 0.0, level.storey_height);
        let pl = self.local(Some(storey_place), [0.0; 3]);
        let usage = room.usage.map(|u| {
            serde_json::to_value(u)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default()
        });
        let space = self.s.add(
            "IFCSPACE",
            vec![
                gid(room.id),
                V::Null,
                room.name.as_str().into(),
                V::Null,
                usage.clone().map_or(V::Null, V::Str),
                pl.into(),
                shape.map_or(V::Null, V::Ref),
                usage.map_or(V::Null, V::Str),
                V::Enum("ELEMENT"),
                V::Enum("INTERNAL"),
                V::Null,
            ],
        );
        // Surface calculée (m²), quantités de base de l'espace (REQ-06).
        let area = slabs::area(&room.polygon) / 1e6;
        let q = |w: &mut Self, name: &str| {
            w.s.add(
                "IFCQUANTITYAREA",
                vec![name.into(), V::Null, V::Null, area.into(), V::Null],
            )
        };
        let net = q(self, "NetFloorArea");
        let gross = q(self, "GrossFloorArea");
        let qto = self.s.add(
            "IFCELEMENTQUANTITY",
            vec![
                gid_of(room.id, "qto"),
                V::Null,
                "Qto_SpaceBaseQuantities".into(),
                V::Null,
                V::Null,
                refs(&[net, gross]),
            ],
        );
        self.s.add(
            "IFCRELDEFINESBYPROPERTIES",
            vec![
                gid_of(room.id, "qto-rel"),
                V::Null,
                V::Null,
                V::Null,
                refs(&[space]),
                qto.into(),
            ],
        );
        space
    }
}

/// Identifiant d'une relation sans objet propre : dérivé des deux numéros d'entités, stables
/// car l'ordre d'écriture l'est.
fn derived_ref(a: Ref, b: Ref) -> [u8; 16] {
    derived(ProjectId::nil(), &format!("rel-{}-{}", a.0, b.0))
}

fn centroid(ring: &[[f64; 2]]) -> [f64; 2] {
    let n = ring.len().max(1) as f64;
    let (x, y) = ring
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
    [x / n, y / n]
}

fn contains(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut inside = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// Écrit le projet en IFC4. `progress` reçoit l'avancement (niveaux écrits, total).
pub fn write(p: &Project, options: &Options, progress: &mut dyn FnMut(usize, usize)) -> Written {
    let mut s = Step::default();
    let origin = s.add("IFCCARTESIANPOINT", vec![reals(&[0.0, 0.0, 0.0])]);
    let z = s.add("IFCDIRECTION", vec![reals(&[0.0, 0.0, 1.0])]);
    let x = s.add("IFCDIRECTION", vec![reals(&[1.0, 0.0, 0.0])]);
    let world = s.add(
        "IFCAXIS2PLACEMENT3D",
        vec![origin.into(), z.into(), x.into()],
    );
    let ctx = s.add(
        "IFCGEOMETRICREPRESENTATIONCONTEXT",
        vec![
            V::Null,
            "Model".into(),
            V::Int(3),
            1e-5.into(),
            world.into(),
            V::Null,
        ],
    );
    let body = s.add(
        "IFCGEOMETRICREPRESENTATIONSUBCONTEXT",
        vec![
            "Body".into(),
            "Model".into(),
            V::Derived,
            V::Derived,
            V::Derived,
            V::Derived,
            ctx.into(),
            V::Null,
            V::Enum("MODEL_VIEW"),
            V::Null,
        ],
    );
    // Unités : millimètre (REQ-08), m², m³, radian.
    let mm = s.add(
        "IFCSIUNIT",
        vec![
            V::Derived,
            V::Enum("LENGTHUNIT"),
            V::Enum("MILLI"),
            V::Enum("METRE"),
        ],
    );
    let m2 = s.add(
        "IFCSIUNIT",
        vec![
            V::Derived,
            V::Enum("AREAUNIT"),
            V::Null,
            V::Enum("SQUARE_METRE"),
        ],
    );
    let m3 = s.add(
        "IFCSIUNIT",
        vec![
            V::Derived,
            V::Enum("VOLUMEUNIT"),
            V::Null,
            V::Enum("CUBIC_METRE"),
        ],
    );
    let rad = s.add(
        "IFCSIUNIT",
        vec![
            V::Derived,
            V::Enum("PLANEANGLEUNIT"),
            V::Null,
            V::Enum("RADIAN"),
        ],
    );
    let units = s.add("IFCUNITASSIGNMENT", vec![refs(&[mm, m2, m3, rad])]);
    let project = s.add(
        "IFCPROJECT",
        vec![
            gid(p.id),
            V::Null,
            p.name.as_str().into(),
            V::Null,
            V::Null,
            V::Null,
            V::Null,
            refs(&[ctx]),
            units.into(),
        ],
    );
    let include = &options.include;
    let mut w = Writer {
        p,
        s,
        body,
        z,
        x,
        origin,
        proxies: Vec::new(),
        include,
        layer_sets: HashMap::new(),
        materials: HashMap::new(),
        counts: BTreeMap::new(),
        lining_shapes: HashMap::new(),
    };
    let site_place = w.local(None, [0.0; 3]);
    let site = w.s.add(
        "IFCSITE",
        vec![
            gid_of(p.id, "site"),
            V::Null,
            "Terrain".into(),
            V::Null,
            V::Null,
            site_place.into(),
            V::Null,
            V::Null,
            V::Enum("ELEMENT"),
            V::Null,
            V::Null,
            V::Null,
            V::Null,
            V::Null,
        ],
    );
    let building_place = w.local(Some(site_place), [0.0; 3]);
    let building = w.s.add(
        "IFCBUILDING",
        vec![
            gid_of(p.id, "building"),
            V::Null,
            p.name.as_str().into(),
            V::Null,
            V::Null,
            building_place.into(),
            V::Null,
            V::Null,
            V::Enum("ELEMENT"),
            V::Null,
            V::Null,
            V::Null,
        ],
    );
    w.rel_aggregates(gid_of(p.id, "agg-project"), project, &[site]);
    w.rel_aggregates(gid_of(p.id, "agg-site"), site, &[building]);
    let mut storeys = Vec::new();
    let total = p.levels.len();
    for (i, level) in p.levels.iter().enumerate() {
        let place = w.local(Some(building_place), [0.0, 0.0, level.elevation]);
        let storey = w.s.add(
            "IFCBUILDINGSTOREY",
            vec![
                gid(level.id),
                V::Null,
                level.name.as_str().into(),
                V::Null,
                V::Null,
                place.into(),
                V::Null,
                V::Null,
                V::Enum("ELEMENT"),
                level.elevation.into(),
            ],
        );
        storeys.push(storey);
        let mut elements = Vec::new();
        w.lining_shapes = level_linings(
            &level.walls,
            &p.wall_types,
            &level_walls_typed(&level.walls, &p.wall_types),
            &[],
        )
        .into_iter()
        .map(|sh| (level.walls[sh.wall].linings[sh.lining].id, sh.polygons))
        .collect();
        if include.contains(&Category::Wall) {
            let pieces = level_walls_uncut(&level.walls, &p.wall_types);
            for (wall, pieces) in level.walls.iter().zip(&pieces) {
                w.wall(wall, pieces, place, &mut elements);
            }
        }
        if include.contains(&Category::Slab) {
            for slab in &level.slabs {
                w.slab(level, slab, place, &mut elements);
            }
        }
        if include.contains(&Category::Stair) {
            for st in &level.stairs {
                let pl = w.local(Some(place), [st.origin[0], st.origin[1], 0.0]);
                let r = w.s.add(
                    "IFCSTAIR",
                    vec![
                        gid(st.id),
                        V::Null,
                        "Escalier".into(),
                        V::Null,
                        V::Null,
                        pl.into(),
                        V::Null,
                        V::Null,
                        V::Enum("NOTDEFINED"),
                    ],
                );
                elements.push(r);
                w.count(Category::Stair);
            }
        }
        let mut spaces = Vec::new();
        if include.contains(&Category::Space) {
            for r in &level.rooms {
                spaces.push((r, w.space(level, r, place)));
            }
            let refs_: Vec<Ref> = spaces.iter().map(|(_, s)| *s).collect();
            w.rel_aggregates(gid_of(level.id, "spaces"), storey, &refs_);
            w.counts.insert(Category::Space, spaces.len());
        }
        // Toitures, mobilier et équipements (S12.19) : rangés dans leur pièce, sinon l'étage.
        let mut in_spaces: Vec<(ProjectId, Ref, Vec<Ref>)> =
            spaces.iter().map(|(r, s)| (r.id, *s, Vec::new())).collect();
        w.roofs(level, place, &mut elements);
        w.railings(level, place, &mut elements);
        for (at, item) in w.equipment(level, place) {
            let room = spaces
                .iter()
                .position(|(r, _)| r.polygon.first().is_some_and(|ring| contains(ring, at)));
            match room {
                Some(i) => in_spaces[i].2.push(item),
                None => elements.push(item),
            }
        }
        if !elements.is_empty() {
            w.s.add(
                "IFCRELCONTAINEDINSPATIALSTRUCTURE",
                vec![
                    gid_of(level.id, "contains"),
                    V::Null,
                    V::Null,
                    V::Null,
                    refs(&elements),
                    storey.into(),
                ],
            );
        }
        for (room, space, items) in in_spaces {
            if !items.is_empty() {
                w.s.add(
                    "IFCRELCONTAINEDINSPATIALSTRUCTURE",
                    vec![
                        gid_of(room, "contains"),
                        V::Null,
                        V::Null,
                        V::Null,
                        refs(&items),
                        space.into(),
                    ],
                );
            }
        }
        progress(i + 1, total);
    }
    w.rel_aggregates(gid_of(p.id, "agg-building"), building, &storeys);
    let entities = w.s.len();
    let text = w.s.finish(
        &[VIEW_DEFINITION],
        &format!("{}.ifc", p.name),
        &options.timestamp,
        SCHEMA,
    );
    Written {
        text,
        entities,
        proxies: w.proxies,
        counts: w.counts,
    }
}
