//! Outils de l'interface déclarés au registre (S14.9) : métier, icône, rang, niveau simple ou
//! avancé, raccourci et valeurs par défaut de chaque outil, rattachés à sa commande.
//!
//! Le rail des métiers et les palettes d'outils sont générés depuis ces déclarations : un outil
//! existe parce qu'une commande le déclare, jamais parce que l'interface le code (INV-2). Une
//! commande peut servir plusieurs outils (prises, interrupteurs et points lumineux appellent
//! `elec.place` avec une sorte différente).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::mode::Mode;
use crate::CommandError;

/// Métiers, dans l'ordre des jetons de design (`trade.*` de `design/tokens.json`) : ordre du
/// rail.
pub const TRADES: &[&str] = &[
    "structure",
    "openings",
    "rooms",
    "electricity",
    "water",
    "hvac",
    "kitchen_bath",
    "roof",
    "dimensions",
    "layout",
    "site",
];

/// Pastille du métier `trade` dans le rail : icône du manifeste (style pastille).
pub fn trade_icon(trade: &str) -> Option<&'static str> {
    Some(match trade {
        "structure" => "metier-structure",
        "openings" => "metier-door",
        "rooms" => "metier-rooms",
        "electricity" => "metier-outlet",
        "water" => "metier-drop",
        "hvac" => "metier-hvac",
        "kitchen_bath" => "metier-kitchen",
        "roof" => "metier-roof",
        "dimensions" => "metier-dims",
        "layout" => "metier-sheet",
        "site" => "metier-terrain",
        _ => return None,
    })
}

/// Geste de la souris qui remplit l'entrée de la commande d'un outil (S24.1/REQ-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// Un clic : le point cliqué (`point`, `center`, `origin` ou `position`).
    Point,
    /// Un clic sur un objet hôte : `<hôte>_id` et `offset`, position le long de l'hôte (mm).
    Host,
    /// Deux points : `line`, `points`, `start` et `end`, ou `origin` et `direction_deg`.
    Segment,
    /// Une suite de points terminée par Entrée ou double-clic : `points`.
    Polyline,
    /// Un contour fermé en recliquant le premier point : `polygon` ou `points`.
    Polygon,
    /// Deux coins opposés : les 4 sommets dans `polygon` ou `points`.
    Rectangle,
    /// Exécution sur la sélection ou l'objet visé, sans point (outil d'application).
    Apply,
    /// Accroches visées sous le curseur (S24.10) : point d'un objet `{object_id, ref}` ou point
    /// libre, via `dimension.anchor_at` ; remplit `anchors`, `target` et `text_point`, ou
    /// `object_ref` et `point`.
    Anchors,
}

impl Gesture {
    pub fn name(self) -> &'static str {
        match self {
            Gesture::Point => "point",
            Gesture::Host => "host",
            Gesture::Segment => "segment",
            Gesture::Polyline => "polyline",
            Gesture::Polygon => "polygon",
            Gesture::Rectangle => "rectangle",
            Gesture::Apply => "apply",
            Gesture::Anchors => "anchors",
        }
    }

    /// Le geste pose des points dans la vue (tous sauf `host` et `apply`).
    pub fn draws(self) -> bool {
        !matches!(self, Gesture::Host | Gesture::Apply)
    }
}

/// Champs d'entrée remplis par le geste, lus dans le schéma d'entrée de la commande, jamais
/// dans une table par outil (S24.1/REQ-02). `Err` : le schéma n'a pas les champs du geste.
pub fn fills(gesture: Gesture, host: Option<&str>, schema: &Value) -> Result<Vec<String>, String> {
    let props = schema["properties"].as_object();
    let has = |f: &str| props.is_some_and(|p| p.contains_key(f));
    let first = |cands: &[&[&str]]| {
        cands
            .iter()
            .find(|fs| fs.iter().all(|f| has(f)))
            .map(|fs| fs.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>())
    };
    let found = match gesture {
        Gesture::Apply => return Ok(Vec::new()),
        Gesture::Point => first(&[&["point"], &["center"], &["origin"], &["position"]]),
        // Hôte `face` (S24.14) : la face visée, en cible (`target`) ou en objet et face nommée.
        Gesture::Host if host == Some("face") => first(&[&["target"], &["object_id", "face"]]),
        Gesture::Host => {
            let host = host.ok_or("host")?;
            // Hôte visé par rapport à un autre objet, pris dans la sélection (`to_wall_id`).
            let target = format!("to_{host}_id");
            if has(&target) {
                return Ok(vec![target]);
            }
            // Hôte composé (S24.20) : `host: {wall_id}` et le point cliqué dans `position`.
            let id = format!("{host}_id");
            if has("host") && has("position") && !has(&id) {
                return Ok(vec![format!("host.{id}"), "position".to_owned()]);
            }
            // Liste d'un seul objet visé (`room_ids` : pièce à couvrir, S15.15).
            let ids = format!("{host}_ids");
            if has(&ids) && !has(&id) {
                return Ok(vec![ids]);
            }
            // Position le long de l'hôte, ou côté visé (doublage, élévation), facultatifs.
            has(&id).then(|| {
                let mut v = vec![id];
                if let Some(f) = ["offset", "at", "side"].into_iter().find(|f| has(f)) {
                    v.push(f.to_owned());
                    // Côté d'un mur qui peut border plusieurs pièces : aussi l'endroit visé.
                    if f == "side" && has("wall_offset") {
                        v.push("wall_offset".to_owned());
                    }
                }
                v
            })
        }
        Gesture::Segment => first(&[
            &["line"],
            &["points"],
            &["start", "end"],
            &["origin", "direction_deg"],
        ]),
        Gesture::Polyline => first(&[&["points"]]),
        Gesture::Polygon | Gesture::Rectangle => first(&[&["polygon"], &["points"], &["zone"]]),
        Gesture::Anchors => first(&[
            &["anchors"],
            &["target", "text_point"],
            &["object_ref", "point"],
        ]),
    };
    found.ok_or_else(|| gesture.name().to_owned())
}

/// Déclaration d'un outil, en code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    /// Identifiant de l'outil (unique) ; nom traduit : clé `tool-<id>`.
    pub id: &'static str,
    /// Commande exécutée par l'outil.
    pub command: &'static str,
    /// Métier : un identifiant de [`TRADES`].
    pub trade: &'static str,
    /// Icône : identifiant du manifeste `assets/icons/manifest.json`.
    pub icon: &'static str,
    /// Rang dans la palette du métier (croissant).
    pub rank: u32,
    pub level: Mode,
    /// Raccourci clavier.
    pub shortcut: Option<&'static str>,
    /// Valeurs passées à la commande par l'outil (objet JSON, vide : aucune).
    pub defaults: &'static str,
    /// Geste qui remplit l'entrée de la commande (S24.1).
    pub gesture: Gesture,
    /// Catégorie de l'objet hôte du geste `host` (`wall`).
    pub host: Option<&'static str>,
}

const fn tool(
    id: &'static str,
    command: &'static str,
    trade: &'static str,
    icon: &'static str,
    rank: u32,
    level: Mode,
) -> ToolSpec {
    ToolSpec {
        id,
        command,
        trade,
        icon,
        rank,
        level,
        shortcut: None,
        defaults: "",
        gesture: Gesture::Apply,
        host: None,
    }
}

const fn by(mut t: ToolSpec, gesture: Gesture) -> ToolSpec {
    t.gesture = gesture;
    t
}

const fn on(mut t: ToolSpec, host: &'static str) -> ToolSpec {
    t.gesture = Gesture::Host;
    t.host = Some(host);
    t
}

const fn key(mut t: ToolSpec, shortcut: &'static str) -> ToolSpec {
    t.shortcut = Some(shortcut);
    t
}

const fn with(mut t: ToolSpec, defaults: &'static str) -> ToolSpec {
    t.defaults = defaults;
    t
}

/// Outil d'un type de sanitaire (S24.9/REQ-01) : `plumb.fixture.place` avec sa sorte, geste
/// `point`, palette avancée.
const fn plumb(
    id: &'static str,
    defaults: &'static str,
    icon: &'static str,
    rank: u32,
) -> ToolSpec {
    with(
        by(
            tool(
                id,
                "plumb.fixture.place",
                "water",
                icon,
                rank,
                Mode::Advanced,
            ),
            Gesture::Point,
        ),
        defaults,
    )
}

/// Outil d'un type d'appareil électrique (S24.8/REQ-01) : `elec.place` avec sa sorte, geste
/// `point`, palette avancée.
const fn elec(id: &'static str, defaults: &'static str, icon: &'static str, rank: u32) -> ToolSpec {
    with(
        by(
            tool(id, "elec.place", "electricity", icon, rank, Mode::Advanced),
            Gesture::Point,
        ),
        defaults,
    )
}

/// Outil d'un type d'équipement de chauffage ou de ventilation (S24.20/REQ-01) : `hvac.place`
/// avec son type. Le geste suit le premier support du type dans `data/hvac/types.json` : un mur
/// à viser, un point au sol ou au plafond, le contour d'un plancher chauffant.
const fn hvac(
    id: &'static str,
    defaults: &'static str,
    icon: &'static str,
    rank: u32,
    gesture: Gesture,
) -> ToolSpec {
    let mut t = with(
        by(
            tool(id, "hvac.place", "hvac", icon, rank, Mode::Simple),
            gesture,
        ),
        defaults,
    );
    if matches!(gesture, Gesture::Host) {
        t.host = Some("wall");
    }
    t
}

use Gesture::{Anchors, Point, Polygon, Polyline, Segment};
use Mode::{Advanced, Simple};

/// Outils déclarés (S14.9/REQ-01), avec leur geste (S24.1/REQ-01).
pub const TOOLS: &[ToolSpec] = &[
    // Structure
    key(
        by(
            tool("wall", "wall.create", "structure", "wall", 10, Simple),
            Polyline,
        ),
        "M",
    ),
    key(
        by(
            tool(
                "partition",
                "partition.create",
                "structure",
                "partition",
                20,
                Simple,
            ),
            Polyline,
        ),
        "C",
    ),
    // Trait à main levée reconnu en mur ou cloison (S14.16).
    with(
        by(
            tool(
                "sketch",
                "sketch.recognize",
                "structure",
                "pencil",
                21,
                Simple,
            ),
            Polyline,
        ),
        r#"{"kind":"wall"}"#,
    ),
    // Édition des murs (S03.11) : clic au point de coupe ; sélection ; mur choisi puis clic sur
    // la cible.
    on(
        tool(
            "wall-split",
            "wall.split",
            "structure",
            "wall-split",
            22,
            Simple,
        ),
        "wall",
    ),
    tool(
        "wall-join",
        "wall.join",
        "structure",
        "wall-join",
        24,
        Simple,
    ),
    on(
        tool(
            "wall-extend",
            "wall.extend",
            "structure",
            "wall-extend",
            26,
            Simple,
        ),
        "wall",
    ),
    with(
        tool(
            "wall-offset",
            "wall.offset",
            "structure",
            "wall-offset",
            28,
            Simple,
        ),
        r#"{"distance": 100.0}"#,
    ),
    with(
        on(
            tool(
                "lining",
                "lining.create",
                "structure",
                "lining",
                30,
                Advanced,
            ),
            "wall",
        ),
        r#"{"mode": "glued", "insulation": 100.0, "board": 12.5}"#,
    ),
    by(
        tool("slab", "slab.create", "structure", "slab", 40, Advanced),
        Polygon,
    ),
    with(
        by(
            tool(
                "shaft",
                "slab_opening.create",
                "structure",
                "shaft",
                50,
                Advanced,
            ),
            Polygon,
        ),
        r#"{"usage": "shaft"}"#,
    ),
    // Hauteurs, sections et entraxes : valeurs de départ, modifiables dans la barre de commande ;
    // les seuils réglementaires restent au référentiel (`railing.check`, INV-7).
    with(
        by(
            tool(
                "dropceiling",
                "dropceiling.create",
                "structure",
                "dropceiling",
                52,
                Simple,
            ),
            Polygon,
        ),
        r#"{"height": 2400.0}"#,
    ),
    with(
        by(
            tool(
                "boxing",
                "boxing.create",
                "structure",
                "boxing",
                55,
                Advanced,
            ),
            Polyline,
        ),
        r#"{"section": {"width": 200.0, "height": 200.0}, "against": "wall"}"#,
    ),
    with(
        by(
            tool("stair", "stair.create", "structure", "stair", 60, Simple),
            Segment,
        ),
        r#"{"shape": "straight", "width": 900.0}"#,
    ),
    with(
        by(
            tool(
                "railing",
                "railing.create",
                "structure",
                "railing",
                65,
                Simple,
            ),
            Polyline,
        ),
        r#"{"kind": "guard", "height_mm": 1000.0, "infill": {"type": "balusters", "spacing": 110.0}}"#,
    ),
    // Rénovation (S24.19) : un clic démolit l'élément existant visé, Entrée la sélection.
    key(
        tool(
            "renovation-demolish",
            "phase.demolish",
            "structure",
            "ph-demo",
            80,
            Advanced,
        ),
        "X",
    ),
    // Désordre constaté en visite (S24.19) : un clic pose le repère, à préciser ensuite.
    with(
        by(
            tool(
                "defect-add",
                "defect.add",
                "structure",
                "defect",
                90,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "crack", "severity": 2}"#,
    ),
    // Ouvertures
    key(
        with(
            on(
                tool("door", "door.place", "openings", "door", 10, Simple),
                "wall",
            ),
            r#"{"kind": "swing", "width": 830.0, "height": 2040.0}"#,
        ),
        "P",
    ),
    key(
        with(
            on(
                tool("window", "window.place", "openings", "window", 20, Simple),
                "wall",
            ),
            r#"{"kind": "double", "width": 1000.0, "height": 1150.0}"#,
        ),
        "F",
    ),
    with(
        on(
            tool(
                "frenchdoor",
                "window.place",
                "openings",
                "frenchdoor",
                30,
                Simple,
            ),
            "wall",
        ),
        r#"{"kind": "french_door", "width": 1200.0, "height": 2150.0}"#,
    ),
    // S24.4 : ouverture libre et niche, posées sur un mur comme les baies.
    with(
        on(
            tool(
                "opening-free",
                "opening.free.place",
                "openings",
                "opening-free",
                40,
                Advanced,
            ),
            "wall",
        ),
        r#"{"width": 900.0, "height": 2100.0}"#,
    ),
    with(
        on(
            tool("niche", "niche.place", "openings", "niche", 50, Advanced),
            "wall",
        ),
        r#"{"width": 600.0, "height": 600.0, "sill": 1000.0, "depth": 100.0}"#,
    ),
    // Pièces et surfaces
    tool("rooms", "room.detect", "rooms", "rooms", 10, Simple),
    by(
        tool("text", "annotation.text", "rooms", "text", 20, Simple),
        Point,
    ),
    with(
        tool("table", "schedule.create", "rooms", "table", 30, Advanced),
        r#"{"category": "rooms"}"#,
    ),
    // Matériaux (S24.14) : pinceau et pipette sur la face visée (hôte `face`).
    key(
        on(
            tool("brush", "material.apply", "rooms", "brush", 40, Simple),
            "face",
        ),
        "B",
    ),
    key(
        on(
            tool(
                "eyedropper",
                "material.pick",
                "rooms",
                "eyedropper",
                50,
                Simple,
            ),
            "face",
        ),
        "I",
    ),
    // Électricité
    with(
        by(
            tool("outlet", "elec.place", "electricity", "outlet", 10, Simple),
            Point,
        ),
        r#"{"kind": "socket"}"#,
    ),
    with(
        by(
            tool("switch", "elec.place", "electricity", "switch", 20, Simple),
            Point,
        ),
        r#"{"kind": "switch"}"#,
    ),
    with(
        by(
            tool("light", "elec.place", "electricity", "light", 30, Simple),
            Point,
        ),
        r#"{"kind": "ceiling_light"}"#,
    ),
    by(
        tool(
            "panel",
            "elec.panel.create",
            "electricity",
            "panel",
            40,
            Advanced,
        ),
        Point,
    ),
    tool(
        "circuit",
        "elec.circuit.create",
        "electricity",
        "circuit",
        50,
        Advanced,
    ),
    // Liaison commande → points commandés (S24.8/REQ-05) : outil propre de la vue.
    key(
        tool(
            "elec-link",
            "elec.link",
            "electricity",
            "switch",
            45,
            Advanced,
        ),
        "L",
    ),
    // Un outil par type d'appareil de data/elec/devices.json (S24.8/REQ-01).
    elec(
        "elec-double-switch",
        r#"{"kind": "double_switch"}"#,
        "switch",
        100,
    ),
    elec(
        "elec-two-way-switch",
        r#"{"kind": "two_way_switch"}"#,
        "switch",
        101,
    ),
    elec(
        "elec-intermediate-switch",
        r#"{"kind": "intermediate_switch"}"#,
        "switch",
        102,
    ),
    elec(
        "elec-pilot-light-switch",
        r#"{"kind": "pilot_light_switch"}"#,
        "switch",
        103,
    ),
    elec(
        "elec-push-button",
        r#"{"kind": "push_button"}"#,
        "switch",
        104,
    ),
    elec("elec-dimmer", r#"{"kind": "dimmer"}"#, "switch", 105),
    elec(
        "elec-shutter-control",
        r#"{"kind": "shutter_control"}"#,
        "switch",
        106,
    ),
    elec("elec-wall-light", r#"{"kind": "wall_light"}"#, "light", 107),
    elec("elec-spotlight", r#"{"kind": "spotlight"}"#, "light", 108),
    elec(
        "elec-batten-light",
        r#"{"kind": "batten_light"}"#,
        "light",
        109,
    ),
    elec(
        "elec-waterproof-light",
        r#"{"kind": "waterproof_light"}"#,
        "light",
        110,
    ),
    elec(
        "elec-switched-socket",
        r#"{"kind": "switched_socket"}"#,
        "outlet",
        111,
    ),
    elec(
        "elec-waterproof-socket",
        r#"{"kind": "waterproof_socket"}"#,
        "outlet",
        112,
    ),
    elec("elec-rj45", r#"{"kind": "rj45"}"#, "outlet", 113),
    elec("elec-tv-socket", r#"{"kind": "tv_socket"}"#, "outlet", 114),
    elec(
        "elec-usb-socket",
        r#"{"kind": "usb_socket"}"#,
        "outlet",
        115,
    ),
    elec(
        "elec-cable-outlet",
        r#"{"kind": "cable_outlet"}"#,
        "outlet",
        116,
    ),
    elec("elec-socket32a", r#"{"kind": "socket32a"}"#, "outlet", 117),
    elec("elec-hob", r#"{"kind": "hob"}"#, "outlet", 118),
    elec("elec-oven", r#"{"kind": "oven"}"#, "outlet", 119),
    elec(
        "elec-washing-machine",
        r#"{"kind": "washing_machine"}"#,
        "outlet",
        120,
    ),
    elec(
        "elec-dishwasher",
        r#"{"kind": "dishwasher"}"#,
        "outlet",
        121,
    ),
    elec("elec-dryer", r#"{"kind": "dryer"}"#, "outlet", 122),
    elec(
        "elec-water-heater",
        r#"{"kind": "water_heater"}"#,
        "outlet",
        123,
    ),
    elec(
        "elec-heating-outlet",
        r#"{"kind": "heating_outlet"}"#,
        "outlet",
        124,
    ),
    elec(
        "elec-ev-charger",
        r#"{"kind": "ev_charger"}"#,
        "outlet",
        125,
    ),
    elec(
        "elec-distribution-board",
        r#"{"kind": "distribution_board"}"#,
        "panel",
        126,
    ),
    elec(
        "elec-communication-box",
        r#"{"kind": "communication_box"}"#,
        "panel",
        127,
    ),
    elec(
        "elec-junction-box",
        r#"{"kind": "junction_box"}"#,
        "outlet",
        128,
    ),
    elec(
        "elec-ventilation",
        r#"{"kind": "ventilation"}"#,
        "outlet",
        129,
    ),
    elec(
        "elec-smoke-detector",
        r#"{"kind": "smoke_detector"}"#,
        "outlet",
        130,
    ),
    elec(
        "elec-earth-electrode",
        r#"{"kind": "earth_electrode"}"#,
        "outlet",
        131,
    ),
    // Eau
    with(
        by(
            tool("drop", "plumb.pipe.create", "water", "drop", 10, Advanced),
            Polyline,
        ),
        r#"{"network": "cold"}"#,
    ),
    with(
        by(
            tool("drain", "plumb.pipe.create", "water", "drain", 20, Advanced),
            Polyline,
        ),
        r#"{"network": "waste"}"#,
    ),
    with(
        by(
            tool("sink", "plumb.fixture.place", "water", "sink", 30, Simple),
            Point,
        ),
        r#"{"kind": "washbasin"}"#,
    ),
    with(
        by(
            tool("wc", "plumb.fixture.place", "water", "wc", 40, Simple),
            Point,
        ),
        r#"{"kind": "wc"}"#,
    ),
    with(
        by(
            tool(
                "shower",
                "plumb.fixture.place",
                "water",
                "shower",
                50,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "shower"}"#,
    ),
    // Outil Réseau (S24.9/REQ-04) : réseau, diamètre et pente choisis dans la barre.
    key(
        with(
            by(
                tool(
                    "plumb-network",
                    "plumb.pipe.create",
                    "water",
                    "drop",
                    60,
                    Advanced,
                ),
                Polyline,
            ),
            r#"{"network": "cold"}"#,
        ),
        "E",
    ),
    // Un outil par type de data/plumbing/fixtures.json (S24.9/REQ-01).
    plumb("plumb-basin", r#"{"kind": "basin"}"#, "sink", 100),
    plumb(
        "plumb-shower-tray",
        r#"{"kind": "shower_tray"}"#,
        "shower",
        101,
    ),
    plumb("plumb-bathtub", r#"{"kind": "bathtub"}"#, "shower", 102),
    plumb(
        "plumb-wall-hung-wc",
        r#"{"kind": "wall_hung_wc"}"#,
        "wc",
        103,
    ),
    plumb("plumb-bidet", r#"{"kind": "bidet"}"#, "wc", 104),
    plumb("plumb-sink", r#"{"kind": "sink"}"#, "sink", 105),
    plumb(
        "plumb-washing-machine",
        r#"{"kind": "washing_machine"}"#,
        "drop",
        106,
    ),
    plumb("plumb-dishwasher", r#"{"kind": "dishwasher"}"#, "drop", 107),
    plumb(
        "plumb-water-heater",
        r#"{"kind": "water_heater"}"#,
        "drop",
        108,
    ),
    plumb(
        "plumb-outdoor-tap",
        r#"{"kind": "outdoor_tap"}"#,
        "drop",
        109,
    ),
    // Un outil par type de data/hvac/types.json (S24.20/REQ-01).
    hvac(
        "hvac-radiator",
        r#"{"type": "radiator"}"#,
        "hvac-radiator",
        10,
        Gesture::Host,
    ),
    hvac(
        "hvac-underfloor-heating",
        r#"{"type": "underfloor_heating"}"#,
        "hvac-underfloor-heating",
        20,
        Polygon,
    ),
    hvac(
        "hvac-heat-pump-indoor",
        r#"{"type": "heat_pump_indoor"}"#,
        "hvac-heat-pump-indoor",
        30,
        Gesture::Host,
    ),
    hvac(
        "hvac-heat-pump-outdoor",
        r#"{"type": "heat_pump_outdoor"}"#,
        "hvac-heat-pump-outdoor",
        40,
        Point,
    ),
    hvac(
        "hvac-boiler",
        r#"{"type": "boiler"}"#,
        "hvac-boiler",
        50,
        Gesture::Host,
    ),
    hvac(
        "hvac-water-tank",
        r#"{"type": "water_tank"}"#,
        "hvac-water-tank",
        60,
        Point,
    ),
    hvac(
        "hvac-ventilation-unit",
        r#"{"type": "ventilation_unit"}"#,
        "hvac-ventilation-unit",
        70,
        Point,
    ),
    hvac(
        "hvac-extract-vent",
        r#"{"type": "extract_vent"}"#,
        "hvac-extract-vent",
        80,
        Point,
    ),
    hvac(
        "hvac-air-inlet",
        r#"{"type": "air_inlet"}"#,
        "hvac-air-inlet",
        90,
        Gesture::Host,
    ),
    // Cuisine et bains
    with(
        by(
            tool(
                "cabinet",
                "kitchen.cabinet.place",
                "kitchen_bath",
                "cabinet",
                10,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "base", "width_mm": 600.0}"#,
    ),
    tool(
        "worktop",
        "kitchen.worktop.create",
        "kitchen_bath",
        "worktop",
        20,
        Simple,
    ),
    with(
        by(
            tool(
                "cutout",
                "kitchen.cutout.add",
                "kitchen_bath",
                "cutout",
                24,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "sink"}"#,
    ),
    tool(
        "backsplash",
        "kitchen.backsplash.create",
        "kitchen_bath",
        "backsplash",
        26,
        Simple,
    ),
    with(
        by(
            tool(
                "kitchen",
                "kitchen.appliance.place",
                "kitchen_bath",
                "kitchen",
                30,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "hob", "attach": true}"#,
    ),
    // Toiture (S24.23) : lucarne et fenêtre de toit posées d'un clic sur un pan ; types et
    // dimensions de `roof_opening.types` (S15.10).
    with(
        tool("roof", "roof.generate", "roof", "roof", 10, Simple),
        r#"{"shape": "gable"}"#,
    ),
    // Toit d'annexe (S15.15) : un clic dans la pièce à couvrir.
    with(
        on(
            tool(
                "roof-annex",
                "roof.generate",
                "roof",
                "roof-annex",
                12,
                Simple,
            ),
            "room",
        ),
        r#"{"shape": "shed"}"#,
    ),
    with(
        by(
            tool(
                "roof-window",
                "roof_window.place",
                "roof",
                "roof-window",
                20,
                Simple,
            ),
            Point,
        ),
        r#"{"operation": "pivot", "width_mm": 780.0, "height_mm": 980.0}"#,
    ),
    with(
        by(
            tool("dormer", "dormer.create", "roof", "dormer", 30, Simple),
            Point,
        ),
        r#"{"kind": "gable", "width_mm": 1200.0, "height_mm": 1000.0}"#,
    ),
    // Cotation et vues : cotes et annotations à la souris (S24.10/REQ-01)
    key(
        with(
            by(
                tool(
                    "dimension",
                    "dimension.create",
                    "dimensions",
                    "dims",
                    10,
                    Advanced,
                ),
                Anchors,
            ),
            r#"{"kind": "linear"}"#,
        ),
        "D",
    ),
    with(
        by(
            tool(
                "dimension-angular",
                "dimension.create",
                "dimensions",
                "dims",
                12,
                Advanced,
            ),
            Anchors,
        ),
        r#"{"kind": "angular"}"#,
    ),
    with(
        by(
            tool(
                "dimension-radius",
                "dimension.create",
                "dimensions",
                "dims",
                14,
                Advanced,
            ),
            Anchors,
        ),
        r#"{"kind": "radius"}"#,
    ),
    by(
        tool(
            "annotation-text",
            "annotation.text",
            "dimensions",
            "text",
            15,
            Simple,
        ),
        Point,
    ),
    by(
        tool(
            "annotation-leader",
            "annotation.leader",
            "dimensions",
            "pin",
            16,
            Simple,
        ),
        Anchors,
    ),
    by(
        tool(
            "level-mark",
            "level_mark.create",
            "dimensions",
            "levels",
            18,
            Advanced,
        ),
        Anchors,
    ),
    tool(
        "measure",
        "dimension.temporary",
        "dimensions",
        "measure",
        20,
        Simple,
    ),
    // Fond de plan à l'échelle : les deux bouts d'une cote connue, puis sa longueur.
    by(
        tool(
            "underlay-scale",
            "underlay.scale",
            "dimensions",
            "scan",
            22,
            Simple,
        ),
        Segment,
    ),
    with(
        by(
            tool(
                "section",
                "section.create",
                "dimensions",
                "section",
                30,
                Advanced,
            ),
            Segment,
        ),
        r#"{"look": "left"}"#,
    ),
    // Élévation intérieure du mur cliqué (S24.3/REQ-10).
    with(
        on(
            tool(
                "elevation",
                "elevation.create",
                "dimensions",
                "elevation",
                40,
                Advanced,
            ),
            "wall",
        ),
        r#"{"kind": "interior", "side": "left"}"#,
    ),
    // Façade du mur cliqué, vue de dehors.
    with(
        on(
            tool(
                "facade",
                "elevation.create",
                "dimensions",
                "elevation",
                42,
                Advanced,
            ),
            "wall",
        ),
        r#"{"kind": "facade"}"#,
    ),
    // Mise en page
    with(
        tool("sheet", "sheet.create", "layout", "sheet", 10, Advanced),
        r#"{"format": "A3", "orientation": "landscape"}"#,
    ),
    // Terrain (S24.15) : contour de la parcelle saisi à la main (cadastre hors ligne), puis
    // éléments du site posés d'un clic (une clôture : ligne brisée).
    by(
        tool(
            "site-parcel",
            "site.parcel.set",
            "site",
            "site-parcel",
            5,
            Simple,
        ),
        Polygon,
    ),
    with(
        by(
            tool(
                "site-access",
                "site.feature.place",
                "site",
                "site-access",
                10,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "access"}"#,
    ),
    with(
        by(
            tool(
                "site-parking",
                "site.feature.place",
                "site",
                "site-parking",
                20,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "parking"}"#,
    ),
    with(
        by(
            tool(
                "site-fence",
                "site.feature.place",
                "site",
                "site-fence",
                30,
                Simple,
            ),
            Polyline,
        ),
        r#"{"kind": "fence"}"#,
    ),
    with(
        by(
            tool(
                "site-tree",
                "site.feature.place",
                "site",
                "site-tree",
                40,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "tree"}"#,
    ),
    with(
        by(
            tool(
                "site-water",
                "site.feature.place",
                "site",
                "site-water",
                50,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "water"}"#,
    ),
    with(
        by(
            tool(
                "site-electricity",
                "site.feature.place",
                "site",
                "site-electricity",
                60,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "electricity"}"#,
    ),
    with(
        by(
            tool(
                "site-sewer",
                "site.feature.place",
                "site",
                "site-sewer",
                70,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "sewer"}"#,
    ),
    with(
        by(
            tool(
                "site-telecom",
                "site.feature.place",
                "site",
                "site-telecom",
                80,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "telecom"}"#,
    ),
    with(
        by(
            tool(
                "site-gas",
                "site.feature.place",
                "site",
                "site-gas",
                90,
                Simple,
            ),
            Point,
        ),
        r#"{"kind": "gas"}"#,
    ),
];

/// Bloc `tool` d'une commande, tel que `command.list` le rend (REQ-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Tool {
    pub id: String,
    pub trade: String,
    pub icon: String,
    pub rank: u32,
    /// `simple` ou `advanced` : le mode simple masque les outils avancés (REQ-05).
    pub level: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// Valeurs passées à la commande par l'outil.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub defaults: Map<String, Value>,
    /// Geste de la souris (S24.1/REQ-02).
    pub gesture: Gesture,
    /// Catégorie de l'objet hôte du geste `host`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Champs d'entrée remplis par le geste, lus dans le schéma de la commande.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fills: Vec<String>,
}

impl ToolSpec {
    pub fn to_tool(&self) -> Tool {
        Tool {
            id: self.id.to_owned(),
            trade: self.trade.to_owned(),
            icon: self.icon.to_owned(),
            rank: self.rank,
            level: self.level,
            shortcut: self.shortcut.map(str::to_owned),
            defaults: if self.defaults.is_empty() {
                Map::new()
            } else {
                serde_json::from_str(self.defaults)
                    .unwrap_or_else(|e| panic!("valeurs de l'outil {} invalides : {e}", self.id))
            },
            gesture: self.gesture,
            host: self.host.map(str::to_owned),
            fills: Vec::new(),
        }
    }
}

/// Contrôle d'une déclaration d'outil (REQ-07) : métier connu, icône du manifeste, identifiant
/// unique ; l'erreur nomme la commande.
pub fn check(specs: &[ToolSpec]) -> Result<(), CommandError> {
    let icons = crate::icon::icons();
    let mut seen = std::collections::BTreeSet::new();
    for t in specs {
        let fail = |code: &str, field: &str, value: &str| {
            Err(CommandError::new(code)
                .param("command", t.command)
                .param("tool", t.id)
                .param(field, value.to_owned()))
        };
        if !TRADES.contains(&t.trade) {
            return fail("unknown_trade", "trade", t.trade);
        }
        if !icons.iter().any(|i| i.id == t.icon) {
            return fail("unknown_icon", "icon", t.icon);
        }
        if !seen.insert(t.id) {
            return fail("tool_duplicate", "id", t.id);
        }
    }
    Ok(())
}
