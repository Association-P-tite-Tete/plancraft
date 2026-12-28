//! Lecture et écriture de `project.json` : schéma, validation, migrations (S01.1).

use serde_json::Value;

use crate::Project;

/// Version courante du schéma de `project.json`. Tout champ ajouté l'incrémente, avec une
/// migration testée dans [`MIGRATIONS`] (INV-9).
pub const SCHEMA_VERSION: u32 = 87;

/// Version 86 → 87 : hauteur d'une lucarne qui suit sa fenêtre (`Dormer.height_follows_bay`) ; un fichier v86 n'a rien à réécrire, ses lucarnes gardent leur hauteur.
pub fn v86_to_v87(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 85 → 86 (#761) : épaisseurs facultatives des parois d'une lucarne (`cheek_thickness`, `front_thickness`, `roof_thickness`) ; un fichier v85 n'a rien à réécrire.
pub fn v85_to_v86(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 84 → 85 (S14.19) : relevés en cours (`surveys`) et photos des murs (`photos`), champs
/// facultatifs ; un fichier v84 n'a rien à réécrire.
pub fn v84_to_v85(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 83 → 84 (#726, S15.15) : bâtiment que couvre une toiture (`walls`, `place`), toit d'annexe à une pente (`rooms`, `fall`, `shape: shed`) ; un fichier v83 n'a rien à réécrire.
pub fn v83_to_v84(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 82 → 83 (S17.9) : nomenclatures de l'électroménager et du chauffage, puissance d'un
/// appareil de cuisine (`power_w`), facultative ; un fichier v82 n'a rien à réécrire.
pub fn v82_to_v83(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 81 → 82 (#696) : ce que touche un mur (`contact`) et isolant d'un faux plafond
/// (`insulation`), facultatifs ; un fichier v81 n'a rien à réécrire.
pub fn v81_to_v82(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 80 → 81 (#514) : pièce d'où une élévation intérieure regarde son mur (`room_id`),
/// facultative ; un fichier v80 n'a rien à réécrire.
pub fn v80_to_v81(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 79 → 80 (S15.13, S15.14) : terrasse creusée d'une lucarne rentrante, verrière à travées et fenêtre balcon ; un fichier v79 n'a rien à réécrire.
pub fn v79_to_v80(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 78 → 79 (S15.11, S15.12) : formes de lucarne normande, trapèze, à fronton, bombée, œil-de-bœuf et outeau, débord devant la façade, fronton et flèche ; un fichier v78 n'a rien à réécrire.
pub fn v78_to_v79(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 77 → 78 (S15.9) : groupe de fenêtres de toit (`grid`), facultatif ; un fichier v77 n'a rien à réécrire.
pub fn v77_to_v78(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 76 → 77 (S19.2) : passages de transit d'air des portes (`ventilation`), champ
/// facultatif ; un fichier v76 n'a rien à réécrire.
pub fn v76_to_v77(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 75 → 76 (S15.8) : ouverture d'une fenêtre de toit (`operation`, `open_deg`),
/// champs facultatifs ; un fichier v75 n'a rien à réécrire.
pub fn v75_to_v76(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 74 → 75 (S19.3) : données thermiques (`thermal`), champ facultatif ; un fichier v74
/// n'a rien à réécrire.
pub fn v74_to_v75(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 73 → 74 (S15.6) : pose (`placement`) et baie (`opening_id`) d'une lucarne, champs
/// facultatifs ; un fichier v73 n'a rien à réécrire.
pub fn v73_to_v74(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 72 → 73 (S19.1) : équipements de chauffage et de ventilation (`levels[].hvac`),
/// champ facultatif ; un fichier v72 n'a rien à réécrire.
pub fn v72_to_v73(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 71 → 72 (S15.7) : lucarne capucine (`kind: "hip"`), valeur de plus ; un fichier v71
/// n'a rien à réécrire.
pub fn v71_to_v72(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 70 → 71 (S06.9) : placement des textures par face (`finishes.textures`), champ
/// facultatif ; un fichier v70 n'a rien à réécrire.
pub fn v70_to_v71(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 69 → 70 (S24.19) : désordres rattachés à un mur (`wall`, `wall_gap`), champs
/// facultatifs ; un désordre d'un fichier v69 reste libre et garde sa position.
pub fn v69_to_v70(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 68 → 69 (S05.8) : pondération des surfaces (`weighting`), champ facultatif ; un
/// fichier v68 n'a rien à réécrire.
pub fn v68_to_v69(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 66 → 67 (S03.8) : garde-corps des niveaux (`railings`) ; champ facultatif, rien à
/// réécrire.
pub fn v66_to_v67(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 65 → 66 (S03.10) : murs qui suivent une toiture (`roof_attachments` des niveaux) ;
/// champ facultatif, rien à réécrire.
pub fn v65_to_v66(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 63 → 64 (S03.7) : forme des murs anciens (`Wall.shape` : épaisseur variable, faux
/// aplombs), champ facultatif ; un fichier v63 n'a rien à réécrire.
pub fn v63_to_v64(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 62 → 63 (S21.1) : diagnostics immobiliers (`diagnostics`), champ facultatif ; un
/// fichier v62 n'a rien à réécrire.
pub fn v62_to_v63(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 61 → 62 (S04.5) : calepinages des sols (`Level.floor_layouts`), champ facultatif ;
/// un fichier v61 n'a rien à réécrire.
pub fn v61_to_v62(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 60 → 61 (S21.3) : désordres constatés en visite (`defects`), champ facultatif ; un
/// fichier v60 n'a rien à réécrire.
pub fn v60_to_v61(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 59 → 60 (S11.5) : descriptif des travaux (`description`), champ facultatif ; un
/// fichier v59 n'a rien à réécrire.
pub fn v59_to_v60(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 58 → 59 (S11.9) : références cadastrales du projet (`info.cadastral_refs`), champ
/// facultatif ; un fichier v58 n'a rien à réécrire.
pub fn v58_to_v59(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 57 → 58 (S11.8) : auteur des indices (`author`), suite des indices
/// (`revision_scheme`) et tables des révisions posées (`revision_tables`) des feuilles ; champs
/// facultatifs, un fichier v57 n'a rien à réécrire.
pub fn v57_to_v58(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 56 → 57 (S03.9) : zones de revêtement mural des niveaux (`wall_finish_zones`) ; champ
/// facultatif, rien à réécrire.
pub fn v56_to_v57(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 55 → 56 (S24.18) : réglages d'accrochage (`snap`) et repères des niveaux
/// (`guides`) ; champs facultatifs, valeurs par défaut posées à la lecture.
pub fn v55_to_v56(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 54 → 55 (S12.11) : remarques échangées en BCF (`issues`), champ facultatif ; un
/// fichier v54 n'a rien à réécrire.
pub fn v54_to_v55(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 52 → 53 (S15.2) : charpente des toitures (`framing`), champ facultatif ; un fichier
/// v52 n'a rien à réécrire.
pub fn v52_to_v53(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 49 → 50 (S13.6) : blocs de pièces de l'esquisse des niveaux (`sketch_blocks`), champ
/// facultatif ; un fichier v49 n'a rien à réécrire.
pub fn v49_to_v50(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 50 → 51 (S20.2) : parcelle importée d'un cadastre (`site.parcel.source`), position
/// géographique du plan (`site.geo`) et bâtiments existants (`site.reference_buildings`) ;
/// champs facultatifs, rien à réécrire.
pub fn v50_to_v51(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 53 → 54 (S20.3) : éléments du terrain (`site.features`) et vues de plan de masse
/// (`site.plans`) ; champs facultatifs, rien à réécrire.
pub fn v53_to_v54(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 64 → 65 (S06.8) : position géographique (`site.location`) et instant
/// d'ensoleillement (`site.sun`) ; champs facultatifs, rien à réécrire.
pub fn v64_to_v65(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 67 → 68 (S08.7) : réseaux dessinés sur une vue posée (`sheets.viewports.networks`) ;
/// champ facultatif, rien à réécrire.
pub fn v67_to_v68(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 48 → 49 (S15.1) : réglages par côté, lucarnes et fenêtres des toitures (`edges`,
/// `dormers`, `windows`), champs facultatifs ; un fichier v48 n'a rien à réécrire.
pub fn v48_to_v49(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 51 → 52 (S04.6) : faux plafonds (`drop_ceilings`) et coffrages (`boxings`) des
/// niveaux ; champs facultatifs, rien à réécrire.
pub fn v51_to_v52(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 47 → 48 (S03.6) : ouvertures libres (`kind: free`), hauts cintrés (`arch`),
/// linteaux (`lintel`) et niches des murs (`niches`) ; champs facultatifs, rien à réécrire.
pub fn v47_to_v48(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 46 → 47 (S13.3) : variantes d'aménagement (`variants`), champ facultatif ; un
/// fichier v46 n'a rien à réécrire.
pub fn v46_to_v47(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 45 → 46 (S13.1) : fonds de plan calés (`Underlay.calibrated`). Un calque déjà mis à
/// une autre échelle que celle de l'import (10 mm par pixel) ou un fond vectoriel est réputé
/// calé.
pub fn v45_to_v46(mut value: Value) -> Result<Value, FormatError> {
    let Some(levels) = value.get_mut("levels").and_then(Value::as_array_mut) else {
        return Ok(value);
    };
    for level in levels {
        let Some(underlays) = level.get_mut("underlays").and_then(Value::as_array_mut) else {
            continue;
        };
        for u in underlays {
            let Some(obj) = u.as_object_mut() else {
                continue;
            };
            let scaled = obj
                .get("mm_per_px")
                .and_then(Value::as_f64)
                .is_some_and(|s| (s - 10.0).abs() > 1e-9);
            if scaled || obj.contains_key("vector") {
                obj.insert("calibrated".into(), true.into());
            }
        }
    }
    Ok(value)
}

/// Version 44 → 45 (S10.3) : électroménager des niveaux (`appliances`) ; champ facultatif, un
/// fichier v44 n'a rien à réécrire.
pub fn v44_to_v45(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 43 → 44 (S15.4) : toitures simples des niveaux (`roofs`), champ facultatif ; un
/// fichier v43 n'a rien à réécrire.
pub fn v43_to_v44(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 42 → 43 (S10.2) : plans de travail des niveaux (`worktops`), avec découpes et
/// crédence ; champ facultatif, un fichier v42 n'a rien à réécrire.
pub fn v42_to_v43(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 41 → 42 (S12.5) : objets 3D importés dans la bibliothèque du projet
/// (`imported_items`), champ facultatif ; un fichier v41 n'a rien à réécrire.
pub fn v41_to_v42(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 40 → 41 (S10.1) : meubles de cuisine des niveaux (`cabinets`), champ facultatif ; un
/// fichier v40 n'a rien à réécrire.
pub fn v40_to_v41(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 39 → 40 (S08.3) : tableaux électriques du projet (`electrical_panels`), champ
/// facultatif ; un fichier v39 n'a rien à réécrire.
pub fn v39_to_v40(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 38 → 39 (S09.2) : tronçons des réseaux de plomberie des niveaux (`pipes`), champ
/// facultatif ; un fichier v38 n'a rien à réécrire.
pub fn v38_to_v39(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 37 → 38 (S14.4) : objets de bibliothèque posés sur les niveaux (`objects`), champ
/// facultatif ; un fichier v37 n'a rien à réécrire.
pub fn v37_to_v38(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 36 → 37 (S12.4) : fond vectoriel importé d'un DXF (`Underlay.vector`), champ
/// facultatif ; un fichier v36 n'a rien à réécrire.
pub fn v36_to_v37(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 35 → 36 (S23.2) : profil pays du projet (`locale`), champ obligatoire déduit du
/// pays, de la langue et des unités d'affichage ; les projets existants restent en `FR` s'ils
/// l'étaient.
pub fn v35_to_v36(mut value: Value) -> Result<Value, FormatError> {
    let Some(obj) = value.as_object_mut() else {
        return Ok(value);
    };
    if obj.contains_key("locale") {
        return Ok(value);
    }
    let country = obj.get("country").and_then(Value::as_str).unwrap_or("FR");
    let language = obj
        .get("language")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| crate::country_defaults(country).0.to_owned());
    let mut locale = crate::LocaleProfile::for_project(country, &language);
    let length = obj
        .get("display_units")
        .and_then(|u| u.get("length"))
        .and_then(Value::as_str);
    if length == Some("foot_inch") {
        locale.units = crate::UnitSystem::Imperial;
    }
    let locale =
        serde_json::to_value(locale).map_err(|e| FormatError::invalid("/locale", e.to_string()))?;
    obj.insert("locale".into(), locale);
    Ok(value)
}

/// Version 34 → 35 (S17.4) : prix copiés dans le projet (`prices`) ; champ facultatif, rien à
/// réécrire.
pub fn v34_to_v35(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 33 → 34 (S17.3) : nomenclatures (`schedules`), repères des objets (`marks`) et
/// nomenclatures posées sur les feuilles (`sheets[].tables`) ; champs facultatifs, rien à
/// réécrire.
pub fn v33_to_v34(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 32 → 33 (S17.2) : formes de métré des niveaux (`levels[].takeoff_shapes`), champ
/// facultatif ; un projet qui a les vues fournies reçoit la vue fournie « Métrés », sauf si une
/// vue porte déjà ce nom.
pub fn v32_to_v33(value: Value) -> Result<Value, FormatError> {
    add_builtin_view(value, crate::BuiltinView::Takeoff)
}

/// Version 31 → 32 (S06.7) : matériaux du projet (`materials`) et finitions (`finishes`) ;
/// champs facultatifs, rien à réécrire.
pub fn v31_to_v32(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 29 → 30 (S11.2) : cartouche (`titleblock`) et indices (`revisions`) des feuilles ;
/// champs facultatifs, rien à réécrire.
pub fn v29_to_v30(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 30 → 31 (S07.3) : annotations des vues (`annotations`) ; champ facultatif, rien à
/// réécrire.
pub fn v30_to_v31(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 28 → 29 (S08.2) : liaisons de commande des appareils électriques
/// (`electrical_links`) ; champ facultatif, rien à réécrire.
pub fn v28_to_v29(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 27 → 28 (S08.1) : appareils électriques des niveaux (`electrical_devices`) ; champ
/// facultatif, rien à réécrire.
pub fn v27_to_v28(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 26 → 27 (S11.1) : feuilles de mise en page (`sheets`) ; champ facultatif, rien à
/// réécrire.
pub fn v26_to_v27(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 25 → 26 (S18.9) : profil réglementaire et date de référence du projet
/// (`info.regulatory`) ; champs facultatifs, rien à réécrire (sans date, la date de référence est
/// le jour de création du projet).
pub fn v25_to_v26(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 24 → 25 (S05.3) : étiquettes de pièces, style par vue plan (`room_labels`) et
/// position déplacée (`label_point` des pièces) ; champs facultatifs, rien à réécrire.
pub fn v24_to_v25(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 23 → 24 (S05.5) : lots du projet (`lots`) et rattachement des pièces (`lot_id`),
/// champs facultatifs ; un projet qui a les vues fournies reçoit la vue fournie « Lots »
/// (pièces colorées selon leur lot), sauf si une vue porte déjà ce nom.
pub fn v23_to_v24(value: Value) -> Result<Value, FormatError> {
    add_builtin_view(value, crate::BuiltinView::Lots)
}

/// Ajoute la vue fournie `view` à un projet qui a les vues fournies, sauf si une vue porte déjà
/// ce nom (dans l'une des langues) ou vient déjà de cette vue fournie.
fn add_builtin_view(mut value: Value, view: crate::BuiltinView) -> Result<Value, FormatError> {
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| crate::ProjectId::parse_str(s).ok())
        .ok_or_else(|| FormatError::invalid("/id", "id invalide"))?;
    let language = value
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or("en")
        .to_owned();
    let key = serde_json::to_value(view).expect("vue fournie");
    let Some(views) = value.get_mut("views").and_then(Value::as_array_mut) else {
        return Ok(value);
    };
    let has_builtin = views.iter().any(|v| v.get("builtin").is_some());
    let taken = views.iter().any(|v| {
        v.get("builtin") == Some(&key)
            || v.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| n == view.default_name("fr") || n == view.default_name("en"))
    });
    if has_builtin && !taken {
        let i = crate::BuiltinView::ALL
            .iter()
            .position(|b| *b == view)
            .expect("vue fournie");
        let v = crate::SavedView {
            id: crate::derived_id(id, i as u32, b"view"),
            name: view.default_name(&language).to_owned(),
            builtin: Some(view),
            level_id: None,
            layers: None,
            phase: None,
            scale: crate::DEFAULT_VIEW_SCALE,
            style_id: view.style_id().to_owned(),
            bbox: None,
        };
        views.push(serde_json::to_value(v).expect("vue"));
    }
    Ok(value)
}

/// Version 22 → 23 (S12.1) : calques de fond des niveaux (`levels[].underlays`) ; champ
/// facultatif, rien à réécrire.
pub fn v22_to_v23(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 21 → 22 (S20.1) : terrain du projet (`site` : parcelle, nord, altitudes NGF) ;
/// champ facultatif, rien à réécrire.
pub fn v21_to_v22(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 20 → 21 (S06.4) : coupes du projet (`sections`) ; champ facultatif, rien à
/// réécrire.
pub fn v20_to_v21(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 19 → 20 (S16.1) : styles de phase du projet (`phase_styles`) ; champ facultatif,
/// rien à réécrire.
pub fn v19_to_v20(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 18 → 19 (S16.2) : phases des objets (`phases`) et phase active
/// (`info.active_phase`) ; champs facultatifs, rien à réécrire.
pub fn v18_to_v19(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 17 → 18 (S06.6) : vues enregistrées (`views`) ; un projet sans vues reçoit les vues
/// fournies (Plan général, Électricité, Plomberie, Démolition, Projet).
pub fn v17_to_v18(mut value: Value) -> Result<Value, FormatError> {
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| crate::ProjectId::parse_str(s).ok())
        .ok_or_else(|| FormatError::invalid("/id", "id invalide"))?;
    let language = value
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or("en")
        .to_owned();
    let layers: Vec<crate::DrawingLayer> = value
        .get("layers")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| FormatError::invalid("/layers", e.to_string()))?
        .unwrap_or_default();
    if let Some(obj) = value.as_object_mut() {
        if !obj.contains_key("views") {
            let views = crate::project::builtin_views(id, &layers, &language);
            obj.insert("views".into(), serde_json::to_value(views).expect("vues"));
        }
    }
    Ok(value)
}

/// Version 16 → 17 (S07.2) : cotes manuelles (`manual`) et repères d'altitude (`level_marks`)
/// de la cotation des vues ; champs facultatifs, rien à réécrire.
pub fn v16_to_v17(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 15 → 16 (S07.1) : cotation des vues (`dimensions`) ; champ facultatif, rien à
/// réécrire.
pub fn v15_to_v16(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 14 → 15 (S06.3) : élévations du projet (`elevations`) ; champ facultatif, rien à
/// réécrire.
pub fn v14_to_v15(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Migration du JSON brut d'une version `n` à `n + 1`.
pub type Migration = fn(Value) -> Result<Value, FormatError>;

/// Migrations successives : l'élément `i` passe de la version `i + 1` à `i + 2`.
/// `MIGRATIONS.len() + 1 == SCHEMA_VERSION`.
pub const MIGRATIONS: &[Migration] = &[
    v1_to_v2, v2_to_v3, v3_to_v4, v4_to_v5, v5_to_v6, v6_to_v7, v7_to_v8, v8_to_v9, v9_to_v10,
    v10_to_v11, v11_to_v12, v12_to_v13, v13_to_v14, v14_to_v15, v15_to_v16, v16_to_v17, v17_to_v18,
    v18_to_v19, v19_to_v20, v20_to_v21, v21_to_v22, v22_to_v23, v23_to_v24, v24_to_v25, v25_to_v26,
    v26_to_v27, v27_to_v28, v28_to_v29, v29_to_v30, v30_to_v31, v31_to_v32, v32_to_v33, v33_to_v34,
    v34_to_v35, v35_to_v36, v36_to_v37, v37_to_v38, v38_to_v39, v39_to_v40, v40_to_v41, v41_to_v42,
    v42_to_v43, v43_to_v44, v44_to_v45, v45_to_v46, v46_to_v47, v47_to_v48, v48_to_v49, v49_to_v50,
    v50_to_v51, v51_to_v52, v52_to_v53, v53_to_v54, v54_to_v55, v55_to_v56, v56_to_v57, v57_to_v58,
    v58_to_v59, v59_to_v60, v60_to_v61, v61_to_v62, v62_to_v63, v63_to_v64, v64_to_v65, v65_to_v66,
    v66_to_v67, v67_to_v68, v68_to_v69, v69_to_v70, v70_to_v71, v71_to_v72, v72_to_v73, v73_to_v74,
    v74_to_v75, v75_to_v76, v76_to_v77, v77_to_v78, v78_to_v79, v79_to_v80, v80_to_v81, v81_to_v82,
    v82_to_v83, v83_to_v84, v84_to_v85, v85_to_v86, v86_to_v87,
];

/// Version 1 → 2 (S01.4) : chaque niveau reçoit un type et une épaisseur de plancher, et
/// `height` devient `storey_height`. Type déduit de l'altitude : négative → cave, nulle →
/// rez-de-chaussée, positive → étage ; épaisseur par défaut 200 mm.
pub fn v1_to_v2(mut value: Value) -> Result<Value, FormatError> {
    let Some(levels) = value.get_mut("levels").and_then(Value::as_array_mut) else {
        return Ok(value);
    };
    for (i, level) in levels.iter_mut().enumerate() {
        let Some(obj) = level.as_object_mut() else {
            return Err(FormatError::invalid(
                format!("/levels/{i}"),
                "niveau non objet",
            ));
        };
        if let Some(h) = obj.remove("height") {
            obj.insert("storey_height".into(), h);
        }
        let elevation = obj.get("elevation").and_then(Value::as_f64).unwrap_or(0.0);
        let kind = if elevation < 0.0 {
            "cellar"
        } else if elevation == 0.0 {
            "ground_floor"
        } else {
            "storey"
        };
        obj.entry("kind").or_insert_with(|| kind.into());
        obj.entry("floor_thickness")
            .or_insert_with(|| crate::project::DEFAULT_FLOOR_THICKNESS.into());
    }
    Ok(value)
}

/// Version 2 → 3 (S03.1) : préférences de dessin (épaisseur de mur par défaut 200 mm) ; les
/// niveaux peuvent porter des murs (tableau absent = aucun mur).
pub fn v2_to_v3(mut value: Value) -> Result<Value, FormatError> {
    if let Some(obj) = value.as_object_mut() {
        obj.entry("preferences").or_insert_with(
            || serde_json::json!({ "wall_thickness": crate::project::DEFAULT_WALL_THICKNESS }),
        );
    }
    Ok(value)
}

/// Version 3 → 4 (S03.2) : types de murs (`wall_types`) et, sur les murs, `walltype_id` et
/// `reference` ; tous facultatifs : rien à réécrire.
pub fn v3_to_v4(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 4 → 5 (S03.3) : murs de catégorie cloison (`category`) et doublages (`linings`) ;
/// champs facultatifs, rien à réécrire.
pub fn v4_to_v5(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 5 → 6 (S03.4) : ouvertures des murs (`openings`) ; champ facultatif, rien à
/// réécrire.
pub fn v5_to_v6(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 6 → 7 (S03.5) : fenêtres (types d'ouverture, `sill`, `shutter`, `setting`) ;
/// champs facultatifs, rien à réécrire.
pub fn v6_to_v7(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 7 → 8 (S05.1) : pièces des niveaux (`rooms`, `room_counter`) ; champs facultatifs,
/// rien à réécrire (les pièces apparaissent à la prochaine modification des murs ou avec
/// `room.detect`).
pub fn v7_to_v8(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 8 → 9 (S04.1) : types de planchers (`floor_types`) et planchers des niveaux
/// (`slabs`). Chaque niveau reçoit son plancher de niveau, d'identifiant dérivé du niveau, au
/// contour vide : il prend l'emprise des murs à la prochaine modification des murs.
pub fn v8_to_v9(mut value: Value) -> Result<Value, FormatError> {
    let Some(levels) = value.get_mut("levels").and_then(Value::as_array_mut) else {
        return Ok(value);
    };
    for (i, level) in levels.iter_mut().enumerate() {
        let id = level
            .get("id")
            .and_then(Value::as_str)
            .and_then(|s| crate::ProjectId::parse_str(s).ok())
            .ok_or_else(|| FormatError::invalid(format!("/levels/{i}/id"), "id invalide"))?;
        let Some(obj) = level.as_object_mut() else {
            return Err(FormatError::invalid(
                format!("/levels/{i}"),
                "niveau non objet",
            ));
        };
        if !obj.contains_key("slabs") {
            let slab = serde_json::to_value(crate::Slab::for_level(id)).expect("plancher");
            obj.insert("slabs".into(), Value::Array(vec![slab]));
        }
    }
    Ok(value)
}

/// Version 9 → 10 (S04.4) : plafond des pièces (`ceiling`) ; champ facultatif, rien à
/// réécrire (sans plafond, une pièce a un plafond plat à la hauteur sous plafond du niveau).
pub fn v9_to_v10(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 10 → 11 (S04.2) : trémies des niveaux (`slab_openings`) ; champ facultatif, rien à
/// réécrire.
pub fn v10_to_v11(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 11 → 12 (S04.3) : escaliers des niveaux (`stairs`) ; champ facultatif, rien à
/// réécrire.
pub fn v11_to_v12(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Version 12 → 13 (S01.5) : calques (`layers`) et rangement des objets (`object_layers`). Le
/// projet reçoit les calques par défaut, d'identifiants dérivés du projet, nommés dans sa
/// langue ; chaque objet est dans le calque par défaut de sa catégorie.
pub fn v12_to_v13(mut value: Value) -> Result<Value, FormatError> {
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| crate::ProjectId::parse_str(s).ok())
        .ok_or_else(|| FormatError::invalid("/id", "id invalide"))?;
    let language = value
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or("en")
        .to_owned();
    if let Some(obj) = value.as_object_mut() {
        if !obj.contains_key("layers") {
            let layers = crate::project::default_layers(id, &language);
            obj.insert(
                "layers".into(),
                serde_json::to_value(layers).expect("calques"),
            );
        }
    }
    Ok(value)
}

/// Version 13 → 14 (S01.6) : fiche du projet (`info` : client, concepteur, adresse du chantier) ;
/// champ facultatif, rien à réécrire.
pub fn v13_to_v14(value: Value) -> Result<Value, FormatError> {
    Ok(value)
}

/// Erreur de lecture d'un projet : code stable et pointeur JSON (RFC 6901) du champ en cause.
#[derive(Debug, Clone, PartialEq)]
pub struct FormatError {
    /// `invalid_project` ou `schema_too_new`.
    pub code: &'static str,
    /// Champ en cause, vide pour le document entier.
    pub path: String,
    /// Détail technique (anglais, pour les journaux).
    pub detail: String,
    /// Version trouvée dans le fichier, si connue.
    pub found_version: Option<u64>,
}

impl FormatError {
    pub const INVALID_PROJECT: &'static str = "invalid_project";
    pub const SCHEMA_TOO_NEW: &'static str = "schema_too_new";

    fn invalid(path: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: Self::INVALID_PROJECT,
            path: path.into(),
            detail: detail.into(),
            found_version: None,
        }
    }
}

/// Schéma JSON Schema 2020-12 de `project.json`, tel que publié dans `docs/format/`.
pub fn project_schema() -> Value {
    serde_json::to_value(schemars::schema_for!(Project)).expect("schéma sérialisable")
}

/// Écrit un projet : JSON indenté, champs en ordre fixe, terminé par un saut de ligne.
/// Le même modèle donne toujours les mêmes octets (S01.1/REQ-06).
pub fn write_project(project: &Project) -> Vec<u8> {
    let mut out = serde_json::to_vec_pretty(project).expect("projet sérialisable");
    out.push(b'\n');
    out
}

/// Lit un projet : version, migrations, validation par le schéma, puis désérialisation.
pub fn read_project(bytes: &[u8]) -> Result<Project, FormatError> {
    let raw: Value =
        serde_json::from_slice(bytes).map_err(|e| FormatError::invalid("", e.to_string()))?;
    let value = migrate(raw, MIGRATIONS, SCHEMA_VERSION)?;
    let schema = project_schema();
    let validator = jsonschema::draft202012::new(&schema).expect("schéma du projet valide");
    if let Some(err) = validator.iter_errors(&value).next() {
        return Err(FormatError::invalid(
            err.instance_path().as_str(),
            err.to_string(),
        ));
    }
    serde_json::from_value(value).map_err(|e| FormatError::invalid("", e.to_string()))
}

/// Amène le JSON brut d'un projet à la version `current` en appliquant les migrations
/// successives (S01.1/REQ-07) ; refuse une version future (`schema_too_new`, REQ-08).
pub fn migrate(
    mut value: Value,
    migrations: &[Migration],
    current: u32,
) -> Result<Value, FormatError> {
    let version = value
        .get("schema_version")
        .and_then(Value::as_u64)
        .filter(|v| *v >= 1)
        .ok_or_else(|| {
            FormatError::invalid("/schema_version", "schema_version absent ou invalide")
        })?;
    if version > u64::from(current) {
        return Err(FormatError {
            code: FormatError::SCHEMA_TOO_NEW,
            path: "/schema_version".to_owned(),
            detail: format!("version {version} > {current}"),
            found_version: Some(version),
        });
    }
    for v in version..u64::from(current) {
        let step = migrations
            .get((v - 1) as usize)
            .unwrap_or_else(|| panic!("migration {v} → {} manquante", v + 1));
        value = step(value)?;
        value["schema_version"] = Value::from(v + 1);
    }
    Ok(value)
}
