//! Spike S00.10 : écrivain IFC 4 maison, sans dépendance, écrit d'après le schéma IFC 4 publié
//! par buildingSMART (ISO 16739-1) au format STEP ISO 10303-21.
//!
//! Contenu : projet, site, bâtiment, niveau ; un mur (5 000 × 200 × 2 500 mm) percé d'une
//! ouverture garnie d'une porte (900 × 2 100 mm), une dalle (5 000 × 4 000 × 200 mm) et un
//! espace (4 800 × 3 800 × 2 500 mm). Géométrie : extrusions de profils rectangulaires.

pub mod step;

use step::{r, reels, refs, t, Step, V};

/// Dimensions écrites (mm), relues et comparées par le script IfcOpenShell.
pub const MUR: [f64; 3] = [5000.0, 200.0, 2500.0];
pub const DALLE: [f64; 3] = [5000.0, 4000.0, 200.0];
pub const PORTE: [f64; 3] = [900.0, 50.0, 2100.0];
pub const PORTE_X: f64 = 1000.0;
pub const ESPACE: [f64; 3] = [4800.0, 3800.0, 2500.0];

/// GlobalId IFC : 128 bits encodés en 22 caractères de l'alphabet IFC (`0-9A-Za-z_$`).
/// Déterministe ici (graine + compteur) pour des fichiers reproductibles.
pub fn global_id(n: u64) -> String {
    const A: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";
    // Mélange simple (SplitMix64) sur deux mots de 64 bits.
    let mix = |mut z: u64| {
        z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let v = (u128::from(mix(n)) << 64) | u128::from(mix(n ^ 0x5DEE_CE66_D1CE_4E5B));
    let mut s = String::with_capacity(22);
    s.push(A[(v >> 126) as usize] as char);
    for k in (0..21).rev() {
        s.push(A[((v >> (6 * k)) & 63) as usize] as char);
    }
    s
}

struct Ifc {
    s: Step,
    gid: u64,
    ctx: usize,
}

impl Ifc {
    fn gid(&mut self) -> V {
        self.gid += 1;
        t(&global_id(self.gid))
    }
    fn point(&mut self, p: &[f64]) -> usize {
        self.s.ajouter("IfcCartesianPoint", vec![reels(p)])
    }
    fn dir(&mut self, d: &[f64]) -> usize {
        self.s.ajouter("IfcDirection", vec![reels(d)])
    }
    fn place3(&mut self, o: [f64; 3]) -> usize {
        let p = self.point(&o);
        self.s
            .ajouter("IfcAxis2Placement3D", vec![r(p), V::Nul, V::Nul])
    }
    fn local(&mut self, rel: Option<usize>, o: [f64; 3]) -> usize {
        let a = self.place3(o);
        self.s
            .ajouter("IfcLocalPlacement", vec![rel.map_or(V::Nul, V::Ref), r(a)])
    }
    /// Boîte : profil rectangulaire (coin à l'origine locale) extrudé selon +Z.
    fn boite(&mut self, d: [f64; 3]) -> usize {
        let c = self.point(&[d[0] / 2.0, d[1] / 2.0]);
        let pos2 = self.s.ajouter("IfcAxis2Placement2D", vec![r(c), V::Nul]);
        let prof = self.s.ajouter(
            "IfcRectangleProfileDef",
            vec![
                V::Enum("AREA"),
                V::Nul,
                r(pos2),
                V::Reel(d[0]),
                V::Reel(d[1]),
            ],
        );
        let z = self.dir(&[0.0, 0.0, 1.0]);
        let pos3 = self.place3([0.0, 0.0, 0.0]);
        let solide = self.s.ajouter(
            "IfcExtrudedAreaSolid",
            vec![r(prof), r(pos3), r(z), V::Reel(d[2])],
        );
        let rep = self.s.ajouter(
            "IfcShapeRepresentation",
            vec![r(self.ctx), t("Body"), t("SweptSolid"), refs(&[solide])],
        );
        self.s.ajouter(
            "IfcProductDefinitionShape",
            vec![V::Nul, V::Nul, refs(&[rep])],
        )
    }
    fn rel(&mut self, entite: &str, a: V, b: V) -> usize {
        let g = self.gid();
        self.s
            .ajouter(entite, vec![g, V::Nul, V::Nul, V::Nul, a, b])
    }
}

/// Écrit le fichier IFC 4 du spike et renvoie son texte.
pub fn ecrire_ifc(horodatage: &str) -> String {
    let mut f = Ifc {
        s: Step::default(),
        gid: 0,
        ctx: 0,
    };
    // Unités : millimètre, mètre carré, mètre cube, radian.
    let u = vec![
        f.s.ajouter(
            "IfcSIUnit",
            vec![
                V::Derive,
                V::Enum("LENGTHUNIT"),
                V::Enum("MILLI"),
                V::Enum("METRE"),
            ],
        ),
        f.s.ajouter(
            "IfcSIUnit",
            vec![
                V::Derive,
                V::Enum("AREAUNIT"),
                V::Nul,
                V::Enum("SQUARE_METRE"),
            ],
        ),
        f.s.ajouter(
            "IfcSIUnit",
            vec![
                V::Derive,
                V::Enum("VOLUMEUNIT"),
                V::Nul,
                V::Enum("CUBIC_METRE"),
            ],
        ),
        f.s.ajouter(
            "IfcSIUnit",
            vec![
                V::Derive,
                V::Enum("PLANEANGLEUNIT"),
                V::Nul,
                V::Enum("RADIAN"),
            ],
        ),
    ];
    let unites = f.s.ajouter("IfcUnitAssignment", vec![refs(&u)]);
    let monde = f.place3([0.0, 0.0, 0.0]);
    f.ctx = f.s.ajouter(
        "IfcGeometricRepresentationContext",
        vec![
            V::Nul,
            t("Model"),
            V::Int(3),
            V::Reel(1e-5),
            r(monde),
            V::Nul,
        ],
    );
    let g = f.gid();
    let projet = f.s.ajouter(
        "IfcProject",
        vec![
            g,
            V::Nul,
            t("Spike S00.10"),
            t("Écrivain IFC 4 maison"),
            V::Nul,
            V::Nul,
            V::Nul,
            refs(&[f.ctx]),
            r(unites),
        ],
    );

    // Structure spatiale : site > bâtiment > niveau.
    let p_site = f.local(None, [0.0; 3]);
    let g = f.gid();
    let site = f.s.ajouter(
        "IfcSite",
        vec![
            g,
            V::Nul,
            t("Terrain"),
            V::Nul,
            V::Nul,
            r(p_site),
            V::Nul,
            V::Nul,
            V::Enum("ELEMENT"),
            V::Nul,
            V::Nul,
            V::Nul,
            V::Nul,
            V::Nul,
        ],
    );
    let p_bat = f.local(Some(p_site), [0.0; 3]);
    let g = f.gid();
    let bat = f.s.ajouter(
        "IfcBuilding",
        vec![
            g,
            V::Nul,
            t("Maison"),
            V::Nul,
            V::Nul,
            r(p_bat),
            V::Nul,
            V::Nul,
            V::Enum("ELEMENT"),
            V::Nul,
            V::Nul,
            V::Nul,
        ],
    );
    let p_niv = f.local(Some(p_bat), [0.0; 3]);
    let g = f.gid();
    let niveau = f.s.ajouter(
        "IfcBuildingStorey",
        vec![
            g,
            V::Nul,
            t("Rez-de-chaussée"),
            V::Nul,
            V::Nul,
            r(p_niv),
            V::Nul,
            V::Nul,
            V::Enum("ELEMENT"),
            V::Reel(0.0),
        ],
    );
    f.rel("IfcRelAggregates", r(projet), refs(&[site]));
    f.rel("IfcRelAggregates", r(site), refs(&[bat]));
    f.rel("IfcRelAggregates", r(bat), refs(&[niveau]));

    // Mur.
    let p_mur = f.local(Some(p_niv), [0.0; 3]);
    let forme = f.boite(MUR);
    let g = f.gid();
    let mur = f.s.ajouter(
        "IfcWall",
        vec![
            g,
            V::Nul,
            t("Mur sud"),
            V::Nul,
            V::Nul,
            r(p_mur),
            r(forme),
            V::Nul,
            V::Enum("SOLIDWALL"),
        ],
    );
    // Ouverture traversante (dépasse de 10 mm de chaque côté) et porte qui la garnit.
    let p_ouv = f.local(Some(p_mur), [PORTE_X, -10.0, 0.0]);
    let forme = f.boite([PORTE[0], MUR[1] + 20.0, PORTE[2]]);
    let g = f.gid();
    let ouverture = f.s.ajouter(
        "IfcOpeningElement",
        vec![
            g,
            V::Nul,
            t("Baie de porte"),
            V::Nul,
            V::Nul,
            r(p_ouv),
            r(forme),
            V::Nul,
            V::Enum("OPENING"),
        ],
    );
    f.rel("IfcRelVoidsElement", r(mur), r(ouverture));
    let p_porte = f.local(Some(p_mur), [PORTE_X, (MUR[1] - PORTE[1]) / 2.0, 0.0]);
    let forme = f.boite(PORTE);
    let g = f.gid();
    let porte = f.s.ajouter(
        "IfcDoor",
        vec![
            g,
            V::Nul,
            t("Porte d'entrée"),
            V::Nul,
            V::Nul,
            r(p_porte),
            r(forme),
            V::Nul,
            V::Reel(PORTE[2]),
            V::Reel(PORTE[0]),
            V::Enum("DOOR"),
            V::Enum("SINGLE_SWING_LEFT"),
            V::Nul,
        ],
    );
    f.rel("IfcRelFillsElement", r(ouverture), r(porte));

    // Dalle sous le mur, côté intérieur (+Y).
    let p_dalle = f.local(Some(p_niv), [0.0, 0.0, -DALLE[2]]);
    let forme = f.boite(DALLE);
    let g = f.gid();
    let dalle = f.s.ajouter(
        "IfcSlab",
        vec![
            g,
            V::Nul,
            t("Dalle basse"),
            V::Nul,
            V::Nul,
            r(p_dalle),
            r(forme),
            V::Nul,
            V::Enum("FLOOR"),
        ],
    );
    let g = f.gid();
    f.s.ajouter(
        "IfcRelContainedInSpatialStructure",
        vec![
            g,
            V::Nul,
            V::Nul,
            V::Nul,
            refs(&[mur, porte, dalle]),
            r(niveau),
        ],
    );

    // Espace : la pièce derrière le mur.
    let p_esp = f.local(Some(p_niv), [100.0, MUR[1], 0.0]);
    let forme = f.boite(ESPACE);
    let g = f.gid();
    let espace = f.s.ajouter(
        "IfcSpace",
        vec![
            g,
            V::Nul,
            t("1"),
            V::Nul,
            V::Nul,
            r(p_esp),
            r(forme),
            t("Séjour"),
            V::Enum("ELEMENT"),
            V::Enum("SPACE"),
            V::Nul,
        ],
    );
    f.rel("IfcRelAggregates", r(niveau), refs(&[espace]));

    f.s.texte("spike-s00-10.ifc", horodatage, "IFC4", "ReferenceView_V1.2")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_id_valide() {
        let a = global_id(1);
        assert_eq!(a.len(), 22);
        assert!(
            matches!(a.as_bytes()[0], b'0'..=b'3'),
            "premier caractère sur 2 bits"
        );
        assert_ne!(a, global_id(2));
    }

    #[test]
    fn req01_quatre_entites() {
        let ifc = ecrire_ifc("2026-12-06T00:00:00");
        for e in ["IFCWALL(", "IFCSLAB(", "IFCDOOR(", "IFCSPACE("] {
            assert_eq!(ifc.matches(e).count(), 1, "{e}");
        }
    }

    #[test]
    fn req02_format_step() {
        let ifc = ecrire_ifc("2026-12-06T00:00:00");
        assert!(ifc.starts_with("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION("));
        assert!(ifc.contains("FILE_SCHEMA(('IFC4'));"));
        assert!(ifc.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));
        // Fichier ASCII pur (accents encodés en \X2\).
        assert!(ifc.is_ascii());
        // Toute référence #n pointe vers une instance existante.
        let n = ifc.lines().filter(|l| l.starts_with('#')).count();
        for (i, c) in ifc.match_indices('#') {
            let num: String = ifc[i + 1..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            let _ = c;
            if let Ok(k) = num.parse::<usize>() {
                assert!(k >= 1 && k <= n, "référence #{k} hors fichier");
            }
        }
    }
}
