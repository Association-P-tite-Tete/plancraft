//! Export IFC complet (S12.19) : garde-corps, faux plafonds, mobilier, sanitaires,
//! électroménager, appareils électriques, réseaux, chauffage et ventilation, chacun dans sa classe
//! IFC4, avec sa boîte ou son solide.

use std::collections::HashMap;
use std::sync::OnceLock;

use plancraft_geom::dropceiling::polygon_of;
use plancraft_model::{
    Appliance, ApplianceKind, ElecDevice, HvacEquipment, HvacKind, HvacMount, Level, PlacedObject,
    ProjectId, RailingKind,
};

use super::step::{reals, refs, Ref, V};
use super::{centroid, gid, gid_of, Category, Writer};

/// Épaisseur de la lisse pleine d'un garde-corps, en mm.
const RAILING_THICKNESS: f64 = 40.0;
/// Côté de la boîte d'un appareil électrique, en mm.
const DEVICE_SIZE: f64 = 80.0;
/// Épaisseur donnée à un plancher chauffant, sous le sol fini, en mm : le projet n'en décrit que la
/// zone.
const UNDERFLOOR_THICKNESS: f64 = 20.0;

/// Appareil raccordé à l'eau : classe et type prédéfini IFC4 par type d'appareil du catalogue
/// (`data/plumbing/fixtures.json`).
fn sanitary_class(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "washbasin" | "basin" => ("IFCSANITARYTERMINAL", "WASHHANDBASIN"),
        "shower" | "shower_tray" => ("IFCSANITARYTERMINAL", "SHOWER"),
        "bathtub" => ("IFCSANITARYTERMINAL", "BATH"),
        "wc" | "wall_hung_wc" => ("IFCSANITARYTERMINAL", "TOILETPAN"),
        "bidet" => ("IFCSANITARYTERMINAL", "BIDET"),
        "sink" => ("IFCSANITARYTERMINAL", "SINK"),
        "washing_machine" => ("IFCELECTRICAPPLIANCE", "WASHINGMACHINE"),
        "dishwasher" => ("IFCELECTRICAPPLIANCE", "DISHWASHER"),
        "water_heater" => ("IFCELECTRICAPPLIANCE", "FREESTANDINGWATERHEATER"),
        "outdoor_tap" => ("IFCVALVE", "FAUCET"),
        _ => ("IFCSANITARYTERMINAL", "USERDEFINED"),
    }
}

/// Électroménager de la cuisine : classe et type prédéfini IFC4. L'évier est un sanitaire.
fn appliance_class(kind: ApplianceKind) -> (Category, &'static str, &'static str) {
    let electric = |t| (Category::Furniture, "IFCELECTRICAPPLIANCE", t);
    match kind {
        ApplianceKind::Hob => electric("USERDEFINED"),
        ApplianceKind::Oven => electric("ELECTRICCOOKER"),
        ApplianceKind::Microwave => electric("MICROWAVE"),
        ApplianceKind::Hood => electric("USERDEFINED"),
        ApplianceKind::Fridge => electric("REFRIGERATOR"),
        ApplianceKind::Freezer => electric("FREEZER"),
        ApplianceKind::Dishwasher => electric("DISHWASHER"),
        ApplianceKind::Sink => (Category::Sanitary, "IFCSANITARYTERMINAL", "SINK"),
    }
}

/// Chauffage et ventilation : classe et type prédéfini IFC4. Une pompe à chaleur n'a pas de classe
/// à elle dans IFC4 ADD2 TC1 : équipement monobloc, précisé par `ObjectType`.
fn hvac_class(kind: HvacKind) -> (&'static str, &'static str) {
    match kind {
        HvacKind::Radiator => ("IFCSPACEHEATER", "RADIATOR"),
        HvacKind::UnderfloorHeating => ("IFCSPACEHEATER", "USERDEFINED"),
        HvacKind::HeatPumpIndoor | HvacKind::HeatPumpOutdoor => {
            ("IFCUNITARYEQUIPMENT", "USERDEFINED")
        }
        HvacKind::Boiler => ("IFCBOILER", "WATER"),
        HvacKind::WaterTank => ("IFCTANK", "STORAGE"),
        HvacKind::VentilationUnit => ("IFCFAN", "USERDEFINED"),
        HvacKind::ExtractVent | HvacKind::AirInlet => ("IFCAIRTERMINAL", "GRILLE"),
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
        "junction_box" | "cable_outlet" | "ventilation" => ("IFCJUNCTIONBOX", "POWER"),
        "communication_box" => ("IFCJUNCTIONBOX", "DATA"),
        // Prise de terre : aucune classe IFC4 ne la nomme.
        "earth_electrode" => ("IFCPROTECTIVEDEVICE", "USERDEFINED"),
        _ => ("IFCOUTLET", "USERDEFINED"),
    }
}

pub(super) fn kind_name<T: serde::Serialize>(k: &T) -> String {
    serde_json::to_value(k)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

impl Writer<'_> {
    pub(super) fn count(&mut self, c: Category) {
        *self.counts.entry(c).or_default() += 1;
    }

    /// Nom d'un objet dans la langue des documents, sinon `raw`.
    pub(super) fn name(&self, id: ProjectId, raw: &str) -> String {
        match self.details.get(&id) {
            Some(d) if !d.name.is_empty() => d.name.clone(),
            _ => raw.to_owned(),
        }
    }

    /// Pièce d'un objet : celle des commandes, sinon celle de son point.
    fn room(&self, level: &Level, id: ProjectId, at: [f64; 2]) -> Option<ProjectId> {
        match self.details.get(&id) {
            Some(d) => d.room,
            None => level
                .rooms
                .iter()
                .find(|r| plancraft_geom::ceiling::contains(&r.polygon, at))
                .map(|r| r.id),
        }
    }

    /// Point de pose et orientation en degrés, d'après le regard donné par les commandes.
    fn pose(&self, id: ProjectId, at: [f64; 2], rot_deg: f64) -> ([f64; 2], f64) {
        match self.details.get(&id).and_then(|d| d.pose) {
            Some((p, up)) => (p, (-up[0]).atan2(up[1]).to_degrees()),
            None => (at, rot_deg),
        }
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

    pub(super) fn shape(&mut self, kind: &str, items: &[Ref]) -> Ref {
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

    /// Écrit un produit ; `kind` précise en `ObjectType` un type sans équivalent.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn product(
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

    pub(super) fn single_values(
        &mut self,
        owner: ProjectId,
        of: Ref,
        pset: &str,
        props: &[(&str, V)],
    ) {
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

    fn object(&mut self, o: &PlacedObject, place: Ref) -> Option<Ref> {
        let kind = sanitary_items().get(&o.item_id).map(String::as_str);
        let (cat, class, t) = match kind {
            Some(k) => {
                let (class, t) = sanitary_class(k);
                (Category::Sanitary, class, t)
            }
            None => (Category::Furniture, "IFCFURNITURE", "NOTDEFINED"),
        };
        if !self.include.contains(&cat) {
            return None;
        }
        let pl = self.turned(place, [o.point[0], o.point[1], o.elevation], o.rotation_deg);
        let shape = self.box_shape(o.size);
        let name = self.name(o.id, &o.item_id);
        let ot = kind.filter(|_| t == "USERDEFINED");
        let r = self.product(class, gid(o.id), &name, ot, pl, shape, t);
        self.count(cat);
        Some(r)
    }

    fn appliance(&mut self, a: &Appliance, place: Ref) -> Option<Ref> {
        let (cat, class, t) = appliance_class(a.kind);
        if !self.include.contains(&cat) {
            return None;
        }
        let kind = kind_name(&a.kind);
        let pl = self.turned(place, [a.point[0], a.point[1], a.elevation], a.rotation_deg);
        let shape = self.box_shape([a.width, a.depth, a.height]);
        let name = self.name(a.id, &kind);
        let ot = (t == "USERDEFINED").then_some(kind.as_str());
        let r = self.product(class, gid(a.id), &name, ot, pl, shape, t);
        self.count(cat);
        Some(r)
    }

    /// Appareil électrique : boîte centrée sur l'axe de l'appareil, à sa hauteur de pose.
    fn device(&mut self, d: &ElecDevice, place: Ref) -> Ref {
        let kind = kind_name(&d.kind);
        let (class, t) = electrical_class(&kind);
        let (at, rot) = self.pose(d.id, d.point, d.rotation_deg);
        let z = d.height - DEVICE_SIZE / 2.0;
        let pl = self.turned(place, [at[0], at[1], z], rot);
        let shape = self.box_shape([DEVICE_SIZE, DEVICE_SIZE / 2.0, DEVICE_SIZE]);
        let name = self.name(d.id, &kind);
        let ot = (t == "USERDEFINED").then_some(kind.as_str());
        let r = self.product(class, gid(d.id), &name, ot, pl, shape, t);
        self.count(Category::Electrical);
        r
    }

    /// Équipement de chauffage ou de ventilation (REQ-08), adossé à son mur ou centré sur son
    /// point ; un plancher chauffant couvre sa zone.
    fn hvac(&mut self, e: &HvacEquipment, place: Ref) -> Ref {
        let kind = kind_name(&e.kind);
        let (class, t) = hvac_class(e.kind);
        let (pl, shape) = if e.zone.is_empty() {
            let (mut at, rot) = self.pose(e.id, e.point, e.rotation_deg);
            if e.mount == HvacMount::Wall {
                let (s, c) = rot.to_radians().sin_cos();
                let half = e.size[1] / 2.0;
                at = [at[0] - s * half, at[1] + c * half];
            }
            let pl = self.turned(place, [at[0], at[1], e.elevation], rot);
            (pl, self.box_shape(e.size))
        } else {
            let zone = std::slice::from_ref(&e.zone);
            let shape = self.extrusion(zone, -UNDERFLOOR_THICKNESS, UNDERFLOOR_THICKNESS);
            (self.local(Some(place), [0.0; 3]), shape)
        };
        let name = self.name(e.id, &kind);
        let r = self.product(class, gid(e.id), &name, Some(&kind), pl, shape, t);
        // Caractéristiques dans les unités du fichier : W, m³/s et m³.
        let mut props = Vec::new();
        let mut add = |name, measure, v: Option<f64>, k: f64| {
            if let Some(v) = v {
                props.push((name, V::Typed(measure, Box::new((v * k).into()))));
            }
        };
        add("RatedPower", "IFCPOWERMEASURE", e.power_w, 1.0);
        add(
            "AirFlowRate",
            "IFCVOLUMETRICFLOWRATEMEASURE",
            e.airflow_m3h,
            1.0 / 3600.0,
        );
        add("StorageVolume", "IFCVOLUMEMEASURE", e.volume_l, 1e-3);
        if !props.is_empty() {
            self.single_values(e.id, r, "PlanCraft_HvacEquipment", &props);
        }
        self.count(Category::Hvac);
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
        let name = self.name(pipe.id, &kind_name(&pipe.network));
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

    /// Mobilier et équipements du niveau, avec la pièce qui les contient (REQ-09).
    pub(super) fn equipment(&mut self, level: &Level, place: Ref) -> Vec<(Option<ProjectId>, Ref)> {
        let mut out = Vec::new();
        for o in &level.objects {
            if let Some(r) = self.object(o, place) {
                out.push((self.room(level, o.id, o.point), r));
            }
        }
        if self.include.contains(&Category::Covering) {
            for c in &level.drop_ceilings {
                let region = polygon_of(level, c);
                let Some(outer) = region.first().filter(|r| r.len() >= 3) else {
                    continue;
                };
                let at = centroid(outer);
                let shape = self.extrusion(region, c.height, c.thickness);
                let pl = self.local(Some(place), [0.0; 3]);
                let name = self.name(c.id, "drop_ceiling");
                let r = self.product("IFCCOVERING", gid(c.id), &name, None, pl, shape, "CEILING");
                self.count(Category::Covering);
                out.push((c.room_id.or_else(|| self.room(level, c.id, at)), r));
            }
        }
        if self.include.contains(&Category::Furniture) {
            for c in &level.cabinets {
                let pl = self.turned(place, [c.point[0], c.point[1], c.elevation], c.rotation_deg);
                let shape = self.box_shape([c.width, c.depth, c.height]);
                let name = self.name(c.id, &kind_name(&c.kind));
                let id = gid(c.id);
                let r = self.product("IFCFURNITURE", id, &name, None, pl, shape, "NOTDEFINED");
                self.count(Category::Furniture);
                out.push((self.room(level, c.id, c.point), r));
            }
        }
        for a in &level.appliances {
            if let Some(r) = self.appliance(a, place) {
                out.push((self.room(level, a.id, a.point), r));
            }
        }
        if self.include.contains(&Category::Electrical) {
            for d in &level.electrical_devices {
                let r = self.device(d, place);
                out.push((self.room(level, d.id, d.point), r));
            }
        }
        if self.include.contains(&Category::Pipe) {
            for p in &level.pipes {
                if let Some(r) = self.pipe(p, place) {
                    let a = p.points[0];
                    out.push((self.room(level, p.id, [a[0], a[1]]), r));
                }
            }
        }
        if self.include.contains(&Category::Hvac) {
            for e in &level.hvac {
                let r = self.hvac(e, place);
                out.push((self.room(level, e.id, e.point), r));
            }
        }
        out
    }

    /// Solide à faces planes entre deux contours de mêmes sommets, l'un au-dessus de l'autre, dans
    /// le sens trigonométrique vus de dessus.
    pub(super) fn prism(&mut self, top: &[[f64; 3]], bottom: &[[f64; 3]]) -> Ref {
        let mut points = |ring: &[[f64; 3]]| -> Vec<Ref> {
            let point = |q: &[f64; 3]| self.point3(q[0], q[1], q[2]);
            ring.iter().map(point).collect()
        };
        let (top, bottom) = (points(top), points(bottom));
        let n = top.len();
        let mut loops = vec![top.clone(), bottom.iter().rev().copied().collect()];
        for i in 0..n {
            let j = (i + 1) % n;
            loops.push(vec![bottom[i], bottom[j], top[j], top[i]]);
        }
        let faces: Vec<Ref> = loops
            .iter()
            .map(|pts| {
                let ring = self.s.add("IFCPOLYLOOP", vec![refs(pts)]);
                let bound = vec![ring.into(), V::Enum("T")];
                let bound = self.s.add("IFCFACEOUTERBOUND", bound);
                self.s.add("IFCFACE", vec![refs(&[bound])])
            })
            .collect();
        let shell = self.s.add("IFCCLOSEDSHELL", vec![refs(&faces)]);
        self.s.add("IFCFACETEDBREP", vec![shell.into()])
    }

    /// Garde-corps en panneau plein de `RAILING_THICKNESS`, un solide par segment entre le pied et
    /// le haut, hauteur en propriété (REQ-02).
    fn railing(
        &mut self,
        id: V,
        of: ProjectId,
        kind: RailingKind,
        runs: &[[[f64; 3]; 2]],
        height: f64,
        place: Ref,
    ) -> Option<Ref> {
        let mut solids = Vec::new();
        for [a, b] in runs {
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            if len <= 0.0 || height <= 0.0 {
                continue;
            }
            let half = RAILING_THICKNESS / 2.0 / len;
            let n = [-(b[1] - a[1]) * half, (b[0] - a[0]) * half];
            let at = |up: f64| {
                [(a, -1.0), (b, -1.0), (b, 1.0), (a, 1.0)]
                    .map(|(q, s)| [q[0] + s * n[0], q[1] + s * n[1], q[2] + up])
            };
            solids.push(self.prism(&at(height), &at(0.0)));
        }
        if solids.is_empty() {
            return None;
        }
        let shape = self.shape("Brep", &solids);
        let pl = self.local(Some(place), [0.0; 3]);
        let raw = kind_name(&kind);
        let name = self.name(of, &raw);
        let (t, ot) = match kind {
            RailingKind::Guard => ("GUARDRAIL", None),
            RailingKind::Handrail => ("HANDRAIL", None),
            RailingKind::Fence => ("USERDEFINED", Some(raw.as_str())),
        };
        let r = self.product("IFCRAILING", id, &name, ot, pl, Some(shape), t);
        self.single_values(
            of,
            r,
            "Pset_RailingCommon",
            &[(
                "Height",
                V::Typed("IFCPOSITIVELENGTHMEASURE", Box::new(height.into())),
            )],
        );
        self.count(Category::Railing);
        Some(r)
    }

    /// Garde-corps du niveau : autonomes (S03.8) et côtés protégés des trémies.
    pub(super) fn railings(&mut self, level: &Level, place: Ref, out: &mut Vec<Ref>) {
        if !self.include.contains(&Category::Railing) {
            return;
        }
        for g in &level.railings {
            let base: Vec<[f64; 3]> = match self.details.get(&g.id).map(|d| &d.base) {
                Some(b) if b.len() == g.points.len() => b
                    .iter()
                    .map(|q| [q[0], q[1], q[2] - level.elevation])
                    .collect(),
                _ => g.points.iter().map(|q| [q[0], q[1], 0.0]).collect(),
            };
            let runs: Vec<_> = base.windows(2).map(|w| [w[0], w[1]]).collect();
            out.extend(self.railing(gid(g.id), g.id, g.kind, &runs, g.height, place));
        }
        for o in &level.slab_openings {
            let Some(g) = &o.guard else { continue };
            let n = o.polygon.len();
            let flat = |q: [f64; 2]| [q[0], q[1], 0.0];
            let side = |&i: &usize| [flat(o.polygon[i]), flat(o.polygon[(i + 1) % n])];
            let runs: Vec<_> = g.sides.iter().filter(|i| **i < n).map(side).collect();
            let id = gid_of(o.id, "guard");
            out.extend(self.railing(id, o.id, RailingKind::Guard, &runs, g.height, place));
        }
    }
}
