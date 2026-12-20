//! Export IFC complet (S12.19) : toitures, mobilier, sanitaires, appareils électriques et
//! réseaux, chacun dans sa classe IFC4, avec sa boîte ou son solide.

use std::collections::HashMap;
use std::sync::OnceLock;

use plancraft_geom::roof::{level_roofs, Pan};
use plancraft_model::{ElecDevice, Level, PlacedObject, ProjectId};

use super::step::{reals, refs, Ref, V};
use super::{centroid, contains, gid, gid_of, Category, Writer};

/// Épaisseur de la lisse pleine d'un garde-corps, en mm.
const RAILING_THICKNESS: f64 = 40.0;

/// Appareil sanitaire : type prédéfini IFC4 par type d'appareil du catalogue
/// (`data/plumbing/fixtures.json`) ; les autres en `USERDEFINED`.
fn sanitary_type(kind: &str) -> &'static str {
    match kind {
        "washbasin" | "basin" => "WASHHANDBASIN",
        "shower" | "shower_tray" => "SHOWER",
        "bathtub" => "BATH",
        "wc" | "wall_hung_wc" => "TOILETPAN",
        "bidet" => "BIDET",
        "sink" => "SINK",
        _ => "USERDEFINED",
    }
}

/// Type d'appareil sanitaire de chaque objet de la bibliothèque.
fn sanitary_items() -> &'static HashMap<String, String> {
    static ITEMS: OnceLock<HashMap<String, String>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../../../../data/plumbing/fixtures.json"))
                .unwrap_or_default();
        let mut out = HashMap::new();
        for f in v["fixtures"].as_array().into_iter().flatten() {
            let kind = f["kind"].as_str().unwrap_or_default().to_owned();
            let mut items: Vec<&str> = f["item"].as_str().into_iter().collect();
            items.extend(
                f["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|i| i.as_str()),
            );
            for i in items {
                out.insert(i.to_owned(), kind.clone());
            }
        }
        out
    })
}

/// Classe et type prédéfini d'un appareil électrique.
fn electrical_class(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "socket" | "switched_socket" | "socket32a" | "waterproof_socket" | "usb_socket" | "hob"
        | "oven" | "washing_machine" | "dishwasher" | "dryer" | "water_heater" | "ev_charger"
        | "heating_outlet" => ("IFCOUTLET", "POWEROUTLET"),
        "rj45" => ("IFCOUTLET", "DATAOUTLET"),
        "tv_socket" => ("IFCOUTLET", "AUDIOVISUALOUTLET"),
        "switch"
        | "two_way_switch"
        | "double_switch"
        | "intermediate_switch"
        | "pilot_light_switch"
        | "shutter_control" => ("IFCSWITCHINGDEVICE", "TOGGLESWITCH"),
        "push_button" => ("IFCSWITCHINGDEVICE", "MOMENTARYSWITCH"),
        "dimmer" => ("IFCSWITCHINGDEVICE", "DIMMERSWITCH"),
        "ceiling_light" | "wall_light" | "spotlight" | "batten_light" | "waterproof_light" => {
            ("IFCLIGHTFIXTURE", "POINTSOURCE")
        }
        "smoke_detector" => ("IFCSENSOR", "SMOKESENSOR"),
        "distribution_board" => ("IFCELECTRICDISTRIBUTIONBOARD", "DISTRIBUTIONBOARD"),
        "junction_box" | "cable_outlet" => ("IFCJUNCTIONBOX", "POWER"),
        "communication_box" => ("IFCJUNCTIONBOX", "DATA"),
        _ => ("IFCOUTLET", "USERDEFINED"),
    }
}

fn kind_name<T: serde::Serialize>(k: &T) -> String {
    serde_json::to_value(k)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

impl Writer<'_> {
    pub(super) fn count(&mut self, c: Category) {
        *self.counts.entry(c).or_default() += 1;
    }

    fn direction(&mut self, d: [f64; 3]) -> Ref {
        self.s.add("IFCDIRECTION", vec![reals(&d)])
    }

    /// Placement local tourné de `rot_deg` autour de Z.
    fn turned(&mut self, parent: Ref, at: [f64; 3], rot_deg: f64) -> Ref {
        let o = self.point3(at[0], at[1], at[2]);
        let (s, c) = rot_deg.to_radians().sin_cos();
        let x = if rot_deg == 0.0 {
            self.x
        } else {
            self.direction([c, s, 0.0])
        };
        let a = self.s.add(
            "IFCAXIS2PLACEMENT3D",
            vec![o.into(), self.z.into(), x.into()],
        );
        self.s
            .add("IFCLOCALPLACEMENT", vec![parent.into(), a.into()])
    }

    fn shape(&mut self, kind: &str, items: &[Ref]) -> Ref {
        let rep = self.s.add(
            "IFCSHAPEREPRESENTATION",
            vec![self.body.into(), "Body".into(), kind.into(), refs(items)],
        );
        self.s.add(
            "IFCPRODUCTDEFINITIONSHAPE",
            vec![V::Null, V::Null, refs(&[rep])],
        )
    }

    /// Boîte `[largeur, profondeur, hauteur]` centrée en plan sur l'origine locale.
    fn box_shape(&mut self, size: [f64; 3]) -> Option<Ref> {
        let [w, d, h] = size;
        if w <= 0.0 || d <= 0.0 || h <= 0.0 {
            return None;
        }
        let o2 = self.s_origin2();
        let pos2 = self.s.add("IFCAXIS2PLACEMENT2D", vec![o2.into(), V::Null]);
        let profile = self.s.add(
            "IFCRECTANGLEPROFILEDEF",
            vec![V::Enum("AREA"), V::Null, pos2.into(), w.into(), d.into()],
        );
        let pos = self.placement3([0.0; 3]);
        let solid = self.s.add(
            "IFCEXTRUDEDAREASOLID",
            vec![profile.into(), pos.into(), self.z.into(), h.into()],
        );
        Some(self.shape("SweptSolid", &[solid]))
    }

    fn s_origin2(&mut self) -> Ref {
        self.s.add("IFCCARTESIANPOINT", vec![reals(&[0.0, 0.0])])
    }

    #[allow(clippy::too_many_arguments)]
    fn product(
        &mut self,
        class: &str,
        id: V,
        name: &str,
        object_type: Option<&str>,
        place: Ref,
        shape: Option<Ref>,
        predefined: &'static str,
    ) -> Ref {
        self.s.add(
            class,
            vec![
                id,
                V::Null,
                name.into(),
                V::Null,
                object_type.map_or(V::Null, |t| t.into()),
                place.into(),
                shape.map_or(V::Null, V::Ref),
                V::Null,
                V::Enum(predefined),
            ],
        )
    }

    fn single_values(&mut self, owner: ProjectId, of: Ref, pset: &str, props: &[(&str, V)]) {
        let props: Vec<Ref> = props
            .iter()
            .map(|(n, v)| {
                self.s.add(
                    "IFCPROPERTYSINGLEVALUE",
                    vec![(*n).into(), V::Null, v.clone(), V::Null],
                )
            })
            .collect();
        let set = self.s.add(
            "IFCPROPERTYSET",
            vec![
                gid_of(owner, pset),
                V::Null,
                pset.into(),
                V::Null,
                refs(&props),
            ],
        );
        self.s.add(
            "IFCRELDEFINESBYPROPERTIES",
            vec![
                gid_of(owner, &format!("{pset}-rel")),
                V::Null,
                V::Null,
                V::Null,
                refs(&[of]),
                set.into(),
            ],
        );
    }

    fn object(&mut self, o: &PlacedObject, place: Ref) -> Option<(Category, Ref)> {
        let sanitary = sanitary_items().get(&o.item_id).cloned();
        let cat = if sanitary.is_some() {
            Category::Sanitary
        } else {
            Category::Furniture
        };
        if !self.include.contains(&cat) {
            return None;
        }
        let pl = self.turned(place, [o.point[0], o.point[1], o.elevation], o.rotation_deg);
        let shape = self.box_shape(o.size);
        let r = match &sanitary {
            Some(kind) => {
                let t = sanitary_type(kind);
                let ot = (t == "USERDEFINED").then_some(kind.as_str());
                self.product(
                    "IFCSANITARYTERMINAL",
                    gid(o.id),
                    &o.item_id,
                    ot,
                    pl,
                    shape,
                    t,
                )
            }
            None => self.product(
                "IFCFURNITURE",
                gid(o.id),
                &o.item_id,
                None,
                pl,
                shape,
                "NOTDEFINED",
            ),
        };
        self.count(cat);
        Some((cat, r))
    }

    fn device(&mut self, d: &ElecDevice, place: Ref) -> Ref {
        let kind = kind_name(&d.kind);
        let (class, t) = electrical_class(&kind);
        let pl = self.turned(
            place,
            [d.point[0], d.point[1], d.height - d.suspension],
            d.rotation_deg,
        );
        let shape = self.box_shape([80.0, 40.0, 80.0]);
        let ot = (t == "USERDEFINED").then_some(kind.as_str());
        let r = self.product(class, gid(d.id), &kind, ot, pl, shape, t);
        self.count(Category::Electrical);
        r
    }

    fn pipe(&mut self, pipe: &plancraft_model::Pipe, place: Ref) -> Option<Ref> {
        let d = pipe.diameter_mm.unwrap_or(32.0).max(1.0);
        let mut solids = Vec::new();
        let mut length = 0.0;
        for seg in pipe.points.windows(2) {
            let [a, b] = [seg[0], seg[1]];
            let v = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if l < 1e-6 {
                continue;
            }
            length += l;
            let axis = [v[0] / l, v[1] / l, v[2] / l];
            // Direction de référence perpendiculaire à l'axe.
            let r = if axis[2].abs() < 0.9 {
                [-axis[1], axis[0], 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let n = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
            let r = [r[0] / n, r[1] / n, r[2] / n];
            let o = self.point3(a[0], a[1], a[2]);
            let ax = self.direction(axis);
            let rd = self.direction(r);
            let pos = self
                .s
                .add("IFCAXIS2PLACEMENT3D", vec![o.into(), ax.into(), rd.into()]);
            let profile = self.s.add(
                "IFCCIRCLEPROFILEDEF",
                vec![V::Enum("AREA"), V::Null, V::Null, (d / 2.0).into()],
            );
            solids.push(self.s.add(
                "IFCEXTRUDEDAREASOLID",
                vec![profile.into(), pos.into(), self.z.into(), l.into()],
            ));
        }
        if solids.is_empty() {
            return None;
        }
        let shape = self.shape("SweptSolid", &solids);
        let pl = self.local(Some(place), [0.0; 3]);
        let name = kind_name(&pipe.network);
        let r = self.product(
            "IFCPIPESEGMENT",
            gid(pipe.id),
            &name,
            None,
            pl,
            Some(shape),
            "RIGIDSEGMENT",
        );
        self.single_values(
            pipe.id,
            r,
            "Pset_PipeSegmentTypeCommon",
            &[(
                "NominalDiameter",
                V::Typed("IFCPOSITIVELENGTHMEASURE", Box::new(d.into())),
            )],
        );
        let q = self.s.add(
            "IFCQUANTITYLENGTH",
            vec!["Length".into(), V::Null, V::Null, length.into(), V::Null],
        );
        let qto = self.s.add(
            "IFCELEMENTQUANTITY",
            vec![
                gid_of(pipe.id, "qto"),
                V::Null,
                "Qto_PipeSegmentBaseQuantities".into(),
                V::Null,
                V::Null,
                refs(&[q]),
            ],
        );
        self.s.add(
            "IFCRELDEFINESBYPROPERTIES",
            vec![
                gid_of(pipe.id, "qto-rel"),
                V::Null,
                V::Null,
                V::Null,
                refs(&[r]),
                qto.into(),
            ],
        );
        self.count(Category::Pipe);
        Some(r)
    }

    /// Mobilier et équipements du niveau, avec le point qui les range dans une pièce.
    pub(super) fn equipment(&mut self, level: &Level, place: Ref) -> Vec<([f64; 2], Ref)> {
        let mut out = Vec::new();
        for o in &level.objects {
            if let Some((_, r)) = self.object(o, place) {
                out.push((o.point, r));
            }
        }
        if self.include.contains(&Category::Covering) {
            for c in &level.drop_ceilings {
                let Some(outer) = c.polygon.first().filter(|r| r.len() >= 3) else {
                    continue;
                };
                let at = centroid(outer);
                let shape = self.extrusion(&c.polygon, c.height, c.thickness);
                let pl = self.local(Some(place), [0.0; 3]);
                let r = self.product(
                    "IFCCOVERING",
                    gid(c.id),
                    "Faux-plafond",
                    None,
                    pl,
                    shape,
                    "CEILING",
                );
                self.count(Category::Covering);
                out.push((at, r));
            }
        }
        if self.include.contains(&Category::Furniture) {
            for c in &level.cabinets {
                let pl = self.turned(place, [c.point[0], c.point[1], c.elevation], c.rotation_deg);
                let shape = self.box_shape([c.width, c.depth, c.height]);
                let name = kind_name(&c.kind);
                let r = self.product(
                    "IFCFURNITURE",
                    gid(c.id),
                    &name,
                    None,
                    pl,
                    shape,
                    "NOTDEFINED",
                );
                self.count(Category::Furniture);
                out.push((c.point, r));
            }
        }
        if self.include.contains(&Category::Electrical) {
            for d in &level.electrical_devices {
                let r = self.device(d, place);
                out.push((d.point, r));
            }
        }
        if self.include.contains(&Category::Pipe) {
            for p in &level.pipes {
                if let Some(r) = self.pipe(p, place) {
                    let a = p.points[0];
                    out.push(([a[0], a[1]], r));
                }
            }
        }
        out
    }

    /// Pan de toiture en solide à faces planes : dessus sur le plan du pan, dessous à
    /// l'épaisseur verticale, côtés verticaux.
    fn pan_brep(&mut self, pan: &Pan) -> Option<Ref> {
        let mut solids = Vec::new();
        for piece in &pan.pieces {
            let mut ring = piece.clone();
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            if ring.len() < 3 {
                continue;
            }
            // Sens trigonométrique vu de dessus.
            let area: f64 = (0..ring.len())
                .map(|i| {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum();
            if area < 0.0 {
                ring.reverse();
            }
            let top: Vec<Ref> = ring
                .iter()
                .map(|q| self.point3(q[0], q[1], pan.top(*q)))
                .collect();
            let bottom: Vec<Ref> = ring
                .iter()
                .map(|q| self.point3(q[0], q[1], pan.top(*q) - pan.vt))
                .collect();
            let mut faces = Vec::new();
            let mut face = |w: &mut Self, pts: Vec<Ref>| {
                let lp = w.s.add("IFCPOLYLOOP", vec![refs(&pts)]);
                let b = w.s.add("IFCFACEOUTERBOUND", vec![lp.into(), V::Enum("T")]);
                faces.push(w.s.add("IFCFACE", vec![refs(&[b])]));
            };
            face(self, top.clone());
            face(self, bottom.iter().rev().copied().collect());
            let n = ring.len();
            for i in 0..n {
                let j = (i + 1) % n;
                face(self, vec![bottom[i], bottom[j], top[j], top[i]]);
            }
            let shell = self.s.add("IFCCLOSEDSHELL", vec![refs(&faces)]);
            solids.push(self.s.add("IFCFACETEDBREP", vec![shell.into()]));
        }
        if solids.is_empty() {
            return None;
        }
        Some(self.shape("Brep", &solids))
    }

    /// Toitures du niveau : `IfcRoof` agrégeant un `IfcSlab` `ROOF` par pan, percé des
    /// fenêtres de toit (REQ-01).
    pub(super) fn roofs(&mut self, level: &Level, place: Ref, out: &mut Vec<Ref>) {
        if !self.include.contains(&Category::Roof) {
            return;
        }
        for g in level_roofs(self.p, level) {
            let pl = self.local(Some(place), [0.0; 3]);
            let roof = self.product(
                "IFCROOF",
                gid(g.roof_id),
                "Toiture",
                None,
                pl,
                None,
                "NOTDEFINED",
            );
            out.push(roof);
            self.count(Category::Roof);
            let mut slabs = Vec::new();
            for pan in &g.pans {
                let shape = self.pan_brep(pan);
                let pl = self.local(Some(place), [0.0; 3]);
                let s = self.product(
                    "IFCSLAB",
                    gid_of(g.roof_id, &format!("pan-{}", pan.edge)),
                    &format!("Pan {}", pan.edge + 1),
                    None,
                    pl,
                    shape,
                    "ROOF",
                );
                slabs.push((pan, s));
            }
            let parts: Vec<Ref> = slabs.iter().map(|(_, s)| *s).collect();
            self.rel_aggregates(gid_of(g.roof_id, "pans"), roof, &parts);
            for win in &g.windows {
                let c = centroid(&win.footprint);
                let Some((pan, host)) = slabs
                    .iter()
                    .find(|(p, _)| p.pieces.iter().any(|r| contains(r, c)))
                    .map(|(p, s)| (*p, *s))
                else {
                    continue;
                };
                let zs: Vec<f64> = win.footprint.iter().map(|q| pan.top(*q)).collect();
                let lo = zs.iter().cloned().fold(f64::MAX, f64::min) - pan.vt - 50.0;
                let hi = zs.iter().cloned().fold(f64::MIN, f64::max) + 50.0;
                self.opening(
                    gid_of(win.id, "opening"),
                    "Ouverture",
                    host,
                    place,
                    std::slice::from_ref(&win.footprint),
                    [lo, hi - lo],
                );
            }
        }
    }

    /// Garde-corps des trémies : `IfcRailing` `GUARDRAIL`, une lisse pleine par côté protégé,
    /// hauteur en propriété (REQ-02).
    pub(super) fn railings(&mut self, level: &Level, place: Ref, out: &mut Vec<Ref>) {
        if !self.include.contains(&Category::Railing) {
            return;
        }
        for o in &level.slab_openings {
            let Some(g) = &o.guard else { continue };
            let n = o.polygon.len();
            let mut solids = Vec::new();
            for &i in &g.sides {
                if i >= n {
                    continue;
                }
                let (a, b) = (o.polygon[i], o.polygon[(i + 1) % n]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = dx.hypot(dy);
                if len <= 0.0 || g.height <= 0.0 {
                    continue;
                }
                let o2 = self.s_origin2();
                let pos2 = self.s.add("IFCAXIS2PLACEMENT2D", vec![o2.into(), V::Null]);
                let profile = self.s.add(
                    "IFCRECTANGLEPROFILEDEF",
                    vec![
                        V::Enum("AREA"),
                        V::Null,
                        pos2.into(),
                        len.into(),
                        RAILING_THICKNESS.into(),
                    ],
                );
                let mid = self.point3((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.0);
                let x = self.direction([dx / len, dy / len, 0.0]);
                let pos = self.s.add(
                    "IFCAXIS2PLACEMENT3D",
                    vec![mid.into(), self.z.into(), x.into()],
                );
                solids.push(self.s.add(
                    "IFCEXTRUDEDAREASOLID",
                    vec![profile.into(), pos.into(), self.z.into(), g.height.into()],
                ));
            }
            if solids.is_empty() {
                continue;
            }
            let shape = self.shape("SweptSolid", &solids);
            let pl = self.local(Some(place), [0.0; 3]);
            let r = self.product(
                "IFCRAILING",
                gid_of(o.id, "guard"),
                "Garde-corps",
                None,
                pl,
                Some(shape),
                "GUARDRAIL",
            );
            self.single_values(
                o.id,
                r,
                "Pset_RailingCommon",
                &[(
                    "Height",
                    V::Typed("IFCPOSITIVELENGTHMEASURE", Box::new(g.height.into())),
                )],
            );
            self.count(Category::Railing);
            out.push(r);
        }
    }
}
