//! Parcelle depuis le cadastre ouvert (S20.2) : recherche par adresse ou par référence
//! cadastrale, import du contour officiel et des emprises des bâtiments existants.
//!
//! Services publics sans clé d'API (REQ-06), servis par la Géoplateforme de l'IGN :
//!
//! - géocodage des adresses (Base Adresse Nationale) et recherche des parcelles proches ;
//! - service WFS du plan cadastral (PCI Express) : parcelles (`contenance` = surface fiscale) et
//!   bâtiments ; l'édition (millésime) est lue dans la description du service.
//!
//! Données sous Licence Ouverte Etalab 2.0. Les longitudes et latitudes reçues sont projetées en
//! Lambert-93 (outre-mer : UTM) puis ramenées au repère local du plan, en millimètres
//! ([`plancraft_geom::geo`]). Le réseau passe par l'hôte ([`crate::Env::http_get`]) : toute
//! panne donne `cadastre_unreachable` et laisse le projet inchangé (REQ-07).
//!
//! L'import enregistre dans l'historique le résultat lu (contour, bâtiments, provenance) : le
//! rejeu ne refait aucune requête et redonne le même projet.

use plancraft_geom::geo::{self, Crs};
use plancraft_geom::site::{area, clean_ring};
use plancraft_geom::slabs::is_simple;
use plancraft_model::{
    format_utc_millis, GeoReference, Location, Parcel, ParcelSource, ProjectId, ReferenceBuilding,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Mutation, Query, Registry};

/// Géocodage des adresses.
pub const GEOCODE_URL: &str = "https://data.geopf.fr/geocodage/search";
/// Parcelles proches d'un point.
pub const REVERSE_URL: &str = "https://data.geopf.fr/geocodage/reverse";
/// Service WFS du plan cadastral.
pub const WFS_URL: &str = "https://data.geopf.fr/wfs/ows";
const PARCEL_LAYER: &str = "CADASTRALPARCELS.PARCELLAIRE_EXPRESS:parcelle";
const BUILDING_LAYER: &str = "CADASTRALPARCELS.PARCELLAIRE_EXPRESS:batiment";

/// Fournisseur enregistré dans la provenance.
pub const PROVIDER: &str = "fr-cadastre";
/// Jeu de données lu.
pub const DATASET: &str = "PCI Express (IGN, Géoplateforme)";
/// Licence des données.
pub const LICENCE: &str = "Licence Ouverte Etalab 2.0";

/// Nombre maximal de parcelles proposées pour une adresse.
const MAX_CANDIDATES: usize = 5;
/// Bâtiment retenu s'il recouvre la parcelle d'au moins 1 m² (mm²) : écarte les voisins
/// mitoyens qui ne font que la toucher.
const MIN_BUILDING_OVERLAP: f64 = 1.0e6;

fn unreachable(url: &str, detail: impl Into<String>) -> CommandError {
    let service = url
        .trim_start_matches("https://")
        .split(['/', '?'])
        .next()
        .unwrap_or(url)
        .to_owned();
    CommandError::new("cadastre_unreachable")
        .param("service", service)
        .param("detail", detail.into())
}

fn not_found(query: &str) -> CommandError {
    CommandError::new("parcel_not_found")
        .param("source", "cadastre")
        .param("query", query.to_owned())
}

/// Encodage d'un paramètre d'URL (RFC 3986, caractères non réservés gardés).
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn get(ws: &Workspace, url: &str) -> Result<Vec<u8>, CommandError> {
    ws.env()
        .http_get(url)
        .map_err(|e| unreachable(url, e.detail))
}

fn get_json(ws: &Workspace, url: &str) -> Result<Value, CommandError> {
    let bytes = get(ws, url)?;
    serde_json::from_slice(&bytes).map_err(|e| unreachable(url, format!("invalid_json: {e}")))
}

fn features(v: &Value) -> &[Value] {
    v.get("features")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn prop<'a>(f: &'a Value, key: &str) -> Option<&'a str> {
    f.get("properties")?.get(key)?.as_str()
}

/// URL d'une lecture WFS (GeoJSON, longitudes et latitudes) filtrée en CQL.
pub fn wfs_url(layer: &str, cql: &str, count: usize) -> String {
    format!(
        "{WFS_URL}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={layer}\
         &OUTPUTFORMAT=application/json&COUNT={count}&CQL_FILTER={}",
        encode(cql)
    )
}

/// URL de la description du service cadastral (édition des données).
pub fn capabilities_url() -> String {
    format!(
        "{WFS_URL}?SERVICE=WFS&VERSION=1.1.0&REQUEST=GetCapabilities\
         &NAMESPACE=CADASTRALPARCELS.PARCELLAIRE_EXPRESS"
    )
}

/// Identifiant cadastral de parcelle à 14 caractères : commune (5), préfixe (3), section (2),
/// numéro (4).
fn is_idu(s: &str) -> bool {
    s.len() == 14
        && s.bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        && s[8..10].bytes().all(|b| b.is_ascii_alphanumeric())
        && s[10..].bytes().all(|b| b.is_ascii_digit())
}

fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

// --- cadastre.search -------------------------------------------------------------------------

/// Référence cadastrale décomposée.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParcelReference {
    /// Code INSEE de la commune (5 caractères, `2A004`, `97411`).
    pub insee: String,
    /// Section (1 ou 2 caractères, `AB`, `0A`).
    pub section: String,
    /// Numéro de la parcelle dans la section (`123` ou `0123`).
    pub number: String,
}

/// Recherche : adresse (ou identifiant cadastral à 14 caractères), ou référence décomposée.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum SearchQuery {
    Text(String),
    Reference(ParcelReference),
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    /// Adresse postale, identifiant cadastral (`21231000AB0123`) ou
    /// `{insee, section, number}`.
    pub query: SearchQuery,
}

/// Parcelle candidate.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Candidate {
    /// Identifiant cadastral, à passer à `site.parcel.import_cadastre`.
    pub id: String,
    /// Adresse trouvée (recherche par adresse), sinon `null`.
    pub address: Option<String>,
    /// Commune.
    pub city: Option<String>,
    pub section: String,
    pub number: String,
    /// Contenance cadastrale (surface fiscale) en m².
    pub area_m2: Option<f64>,
    /// Distance au point de l'adresse, en m (recherche par adresse).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_m: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SearchOutput {
    /// Parcelles candidates, la plus probable en premier.
    pub parcels: Vec<Candidate>,
}

fn candidate(f: &Value) -> Option<Candidate> {
    Some(Candidate {
        id: prop(f, "idu")?.to_owned(),
        address: None,
        city: prop(f, "nom_com").map(str::to_owned),
        section: prop(f, "section")?.to_owned(),
        number: prop(f, "numero")?.to_owned(),
        area_m2: f
            .get("properties")
            .and_then(|p| p.get("contenance"))
            .and_then(Value::as_f64),
        distance_m: None,
    })
}

fn by_cql(ws: &Workspace, cql: &str, count: usize) -> Result<Vec<Value>, CommandError> {
    let v = get_json(ws, &wfs_url(PARCEL_LAYER, cql, count))?;
    Ok(features(&v).to_vec())
}

fn normalized(r: &ParcelReference) -> Result<(String, String, String), CommandError> {
    let insee = r.insee.trim().to_ascii_uppercase();
    let section = r.section.trim().to_ascii_uppercase();
    let number = r.number.trim();
    let bad = |field: &str, detail: &str| {
        CommandError::new(crate::codes::INVALID_INPUT)
            .param("command", SearchCadastre::NAME)
            .param("field", field.to_owned())
            .param("detail", detail.to_owned())
            .at(field.to_owned())
    };
    if insee.len() != 5 || !insee.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(bad("/query/insee", "expected_5_characters"));
    }
    if section.is_empty()
        || section.len() > 2
        || !section.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err(bad("/query/section", "expected_1_or_2_characters"));
    }
    if number.is_empty() || number.len() > 4 || !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad("/query/number", "expected_1_to_4_digits"));
    }
    Ok((insee, format!("{section:0>2}"), format!("{number:0>4}")))
}

/// Parcelles d'une adresse : géocodage, puis parcelles les plus proches du point trouvé.
fn search_address(ws: &Workspace, text: &str) -> Result<Vec<Candidate>, CommandError> {
    ws.progress(0, "cadastre-progress-address")?;
    let url = format!("{GEOCODE_URL}?q={}&index=address&limit=1", encode(text));
    let v = get_json(ws, &url)?;
    let Some(hit) = features(&v).first() else {
        return Ok(Vec::new());
    };
    let label = prop(hit, "label").map(str::to_owned);
    let coords = hit
        .get("geometry")
        .and_then(|g| g.get("coordinates"))
        .and_then(Value::as_array)
        .filter(|c| c.len() >= 2)
        .ok_or_else(|| unreachable(&url, "missing_coordinates"))?;
    let (lon, lat) = (
        coords[0].as_f64().unwrap_or(0.0),
        coords[1].as_f64().unwrap_or(0.0),
    );
    ws.progress(35, "cadastre-progress-parcels")?;
    let url = format!("{REVERSE_URL}?lon={lon}&lat={lat}&index=parcel&limit={MAX_CANDIDATES}");
    let v = get_json(ws, &url)?;
    let near: Vec<(String, Option<f64>)> = features(&v)
        .iter()
        .filter_map(|f| {
            let id = prop(f, "id")?;
            is_idu(id).then(|| {
                (
                    id.to_owned(),
                    f.get("properties")
                        .and_then(|p| p.get("distance"))
                        .and_then(Value::as_f64),
                )
            })
        })
        .collect();
    if near.is_empty() {
        return Ok(Vec::new());
    }
    ws.progress(70, "cadastre-progress-parcels")?;
    let cql = format!(
        "idu IN ({})",
        near.iter()
            .map(|(id, _)| quoted(id))
            .collect::<Vec<_>>()
            .join(",")
    );
    let found: Vec<Candidate> = by_cql(ws, &cql, MAX_CANDIDATES)?
        .iter()
        .filter_map(candidate)
        .collect();
    // Ordre du plus proche au plus loin.
    Ok(near
        .into_iter()
        .filter_map(|(id, distance)| {
            let mut c = found.iter().find(|c| c.id == id)?.clone();
            c.address.clone_from(&label);
            c.distance_m = distance;
            Some(c)
        })
        .collect())
}

/// `cadastre.search` : parcelles candidates d'une adresse ou d'une référence (REQ-01).
pub struct SearchCadastre;
impl CommandInfo for SearchCadastre {
    type Input = SearchInput;
    type Output = SearchOutput;
    const NAME: &'static str = "cadastre.search";
    const SUMMARY_KEY: &'static str = "cadastre-search-summary";
    const ERRORS: &'static [&'static str] =
        &["cadastre_unreachable", "parcel_not_found", "invalid_input"];
}

impl Query<Workspace> for SearchCadastre {
    fn run(&self, input: SearchInput, ws: &Workspace) -> Result<SearchOutput, CommandError> {
        let (parcels, query) = match &input.query {
            SearchQuery::Text(text) => {
                let t = text.trim();
                if t.is_empty() {
                    return Err(CommandError::new(crate::codes::INVALID_INPUT)
                        .param("command", Self::NAME)
                        .param("field", "/query")
                        .param("detail", "empty")
                        .at("/query"));
                }
                let compact: String = t
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect::<String>()
                    .to_ascii_uppercase();
                if is_idu(&compact) {
                    let found = by_cql(ws, &format!("idu={}", quoted(&compact)), 1)?
                        .iter()
                        .filter_map(candidate)
                        .collect();
                    (found, compact)
                } else {
                    (search_address(ws, t)?, t.to_owned())
                }
            }
            SearchQuery::Reference(r) => {
                let (insee, section, number) = normalized(r)?;
                let cql = format!(
                    "code_insee={} AND section={} AND numero={}",
                    quoted(&insee),
                    quoted(&section),
                    quoted(&number)
                );
                let found = by_cql(ws, &cql, MAX_CANDIDATES)?
                    .iter()
                    .filter_map(candidate)
                    .collect();
                (found, format!("{insee} {section} {number}"))
            }
        };
        if parcels.is_empty() {
            return Err(not_found(&query));
        }
        Ok(SearchOutput { parcels })
    }
}

// --- site.parcel.import_cadastre ---------------------------------------------------------------

/// Résultat lu d'un import, enregistré dans l'historique pour le rejeu sans réseau.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Imported {
    /// Identifiant de la parcelle dans le projet.
    pub id: ProjectId,
    /// Contour dans le repère du plan, en mm.
    pub polygon: Vec<[f64; 2]>,
    pub source: ParcelSource,
    pub geo: GeoReference,
    pub buildings: Vec<ReferenceBuilding>,
    /// Nord géographique au centre de la parcelle (degrés, sens horaire depuis +Y).
    pub north_deg: f64,
    /// Centre de la parcelle, pour le soleil (S24.15) ; absent des imports plus anciens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Document visé.
    pub doc: String,
    /// Identifiant cadastral de la parcelle (14 caractères), donné par `cadastre.search`.
    pub parcel_id: String,
    /// Importe aussi les emprises des bâtiments existants qui recouvrent la parcelle (REQ-04).
    #[serde(default)]
    pub buildings: bool,
    /// Réservé à l'historique : résultat déjà lu, rejoué sans requête.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<Imported>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportOutput {
    /// Identifiant de la parcelle dans le projet.
    pub parcel_id: ProjectId,
    /// Surface du contour en mm² (géométrique ; la contenance cadastrale est dans `source`).
    pub area_mm2: f64,
    /// Provenance : référence, millésime, date d'import, licence, contenance.
    pub source: ParcelSource,
    /// Position géographique du plan.
    pub geo: GeoReference,
    /// Nombre d'emprises de bâtiments importées.
    pub buildings: usize,
    /// Nord posé par l'import (degrés), `null` si le nord du projet était déjà réglé.
    pub north_deg: Option<f64>,
    #[serde(skip)]
    #[schemars(skip)]
    resolved: Option<Imported>,
}

/// Contour extérieur le plus grand d'une géométrie GeoJSON (Polygon ou MultiPolygon), en
/// longitudes et latitudes, sans répéter le premier point.
fn outer_rings(geometry: &Value) -> Vec<Vec<[f64; 2]>> {
    let ring = |r: &Value| -> Vec<[f64; 2]> {
        let mut pts: Vec<[f64; 2]> = r
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?]))
                    .collect()
            })
            .unwrap_or_default();
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        pts
    };
    let coords = geometry.get("coordinates");
    match geometry.get("type").and_then(Value::as_str) {
        Some("Polygon") => coords
            .and_then(|c| c.get(0))
            .map(|r| vec![ring(r)])
            .unwrap_or_default(),
        Some("MultiPolygon") => coords
            .and_then(Value::as_array)
            .map(|polys| polys.iter().filter_map(|p| p.get(0)).map(ring).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
    .into_iter()
    .filter(|r| r.len() >= 3)
    .collect()
}

/// Édition des données d'après la description du service (`Édition AAAA-MM-JJ`).
pub fn vintage_from_capabilities(xml: &str) -> Option<String> {
    let at = xml.find(&format!("{PARCEL_LAYER}</Name>"))?;
    let rest = &xml[at..];
    let end = rest.find("</FeatureType>").unwrap_or(rest.len());
    let block = &rest[..end];
    let i = block.find("Édition")? + "Édition".len() + 1;
    let date = block.get(i..i + 10)?;
    let ok = date.len() == 10
        && date.bytes().enumerate().all(|(k, b)| {
            if k == 4 || k == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    ok.then(|| date.to_owned())
}

fn kind_of(f: &Value) -> String {
    match prop(f, "type") {
        Some(t) if t.to_lowercase().contains("légère") || t.to_lowercase().contains("legere") => {
            "light".into()
        }
        _ => "hard".into(),
    }
}

fn fetch(
    ws: &Workspace,
    doc: &str,
    reference: &str,
    with_buildings: bool,
) -> Result<Imported, CommandError> {
    let reference = reference.trim().to_ascii_uppercase();
    if !is_idu(&reference) {
        return Err(CommandError::new(crate::codes::INVALID_INPUT)
            .param("command", ImportCadastre::NAME)
            .param("field", "/parcel_id")
            .param("detail", "expected_14_characters")
            .at("/parcel_id"));
    }
    ws.progress(0, "cadastre-progress-outline")?;
    let found = by_cql(ws, &format!("idu={}", quoted(&reference)), 1)?;
    let f = found.first().ok_or_else(|| not_found(&reference))?;
    let insee = prop(f, "code_insee").unwrap_or(&reference[..5]).to_owned();
    let crs = geo::crs_for_insee(&insee).ok_or_else(|| not_found(&reference))?;
    let lonlat = outer_rings(f.get("geometry").unwrap_or(&Value::Null))
        .into_iter()
        .max_by(|a, b| {
            let pa: Vec<_> = a.iter().map(|p| crs.project(p[0], p[1])).collect();
            let pb: Vec<_> = b.iter().map(|p| crs.project(p[0], p[1])).collect();
            area(&pa).total_cmp(&area(&pb))
        })
        .ok_or_else(|| not_found(&reference))?;
    let ring_m: Vec<[f64; 2]> = lonlat.iter().map(|p| crs.project(p[0], p[1])).collect();
    // Origine gardée si le plan est déjà placé dans la même projection.
    let p = &ws.doc(doc)?.project;
    let origin = match &p.site.geo {
        Some(g) if Crs::from_name(&g.crs) == Some(crs) => g.origin,
        _ => geo::origin_for(&ring_m),
    };
    let local: Vec<[f64; 2]> = ring_m.iter().map(|q| geo::to_local(*q, origin)).collect();
    let polygon = clean_ring(&local);
    if polygon.len() < 3 || !is_simple(&polygon) {
        return Err(CommandError::new("invalid_polygon").at("/parcel_id"));
    }
    let mut buildings = Vec::new();
    if with_buildings {
        ws.progress(35, "cadastre-progress-buildings")?;
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for q in &lonlat {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        let cql = format!(
            "BBOX(geom,{:.7},{:.7},{:.7},{:.7},'EPSG:4326')",
            lo[0] - 1e-5,
            lo[1] - 1e-5,
            hi[0] + 1e-5,
            hi[1] + 1e-5
        );
        let v = get_json(ws, &wfs_url(BUILDING_LAYER, &cql, 500))?;
        for b in features(&v) {
            let kind = kind_of(b);
            for r in outer_rings(b.get("geometry").unwrap_or(&Value::Null)) {
                let ring: Vec<[f64; 2]> = r
                    .iter()
                    .map(|q| geo::to_local(crs.project(q[0], q[1]), origin))
                    .collect();
                let ring = clean_ring(&ring);
                if ring.len() >= 3
                    && is_simple(&ring)
                    && geo::overlap_area(&ring, &polygon) >= MIN_BUILDING_OVERLAP
                {
                    buildings.push(ReferenceBuilding {
                        polygon: ring,
                        kind: kind.clone(),
                    });
                }
            }
        }
    }
    // Millésime : facultatif, une description illisible ne bloque pas l'import.
    ws.progress(70, "cadastre-progress-vintage")?;
    let vintage = get(ws, &capabilities_url())
        .ok()
        .and_then(|b| vintage_from_capabilities(&String::from_utf8_lossy(&b)));
    // Dernier contrôle avant l'écriture : une annulation laisse le projet intact.
    ws.progress(95, "cadastre-progress-vintage")?;
    let c = geo::centroid(&lonlat);
    let today = format_utc_millis(ws.env().now_millis());
    Ok(Imported {
        id: ProjectId::nil(),
        polygon,
        source: ParcelSource {
            provider: PROVIDER.into(),
            reference,
            dataset: DATASET.into(),
            vintage,
            imported_on: today.get(..10).unwrap_or(&today).to_owned(),
            licence: LICENCE.into(),
            contenance_m2: f
                .get("properties")
                .and_then(|p| p.get("contenance"))
                .and_then(Value::as_f64),
        },
        geo: GeoReference {
            crs: crs.name(),
            origin,
        },
        buildings,
        north_deg: crs.north_deg(c[0], c[1]),
        location: Some(crate::sun::location_at(c[1], c[0])),
    })
}

/// `site.parcel.import_cadastre` : crée ou remplace la parcelle du projet par son contour
/// officiel (REQ-02 à REQ-05). S'annule par `site.restore`.
pub struct ImportCadastre;
impl CommandInfo for ImportCadastre {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "site.parcel.import_cadastre";
    const SUMMARY_KEY: &'static str = "site-parcel-import-cadastre-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "cadastre_unreachable",
        "parcel_not_found",
        "invalid_polygon",
        "invalid_input",
    ];
    const LONG_RUNNING: bool = true;
}

impl Mutation<Workspace> for ImportCadastre {
    fn run(
        &self,
        input: ImportInput,
        ws: &mut Workspace,
    ) -> Result<Done<ImportOutput>, CommandError> {
        ws.doc(&input.doc)?;
        // Toutes les lectures avant la moindre écriture : une panne laisse le projet intact.
        let mut imported = match input.resolved {
            Some(r) => r,
            None => {
                let mut r = fetch(ws, &input.doc, &input.parcel_id, input.buildings)?;
                r.id = ws.new_id();
                r
            }
        };
        if imported.id.is_nil() {
            imported.id = ws.new_id();
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.site.clone();
        let north = p.site.north_deg.is_none().then_some(imported.north_deg);
        p.site.parcel = Some(Parcel {
            id: imported.id,
            polygon: imported.polygon.clone(),
            source: Some(imported.source.clone()),
        });
        p.site.geo = Some(imported.geo.clone());
        p.site.reference_buildings = imported.buildings.clone();
        if north.is_some() {
            p.site.north_deg = north;
        }
        // Position du soleil : celle de la parcelle, sauf si elle est déjà réglée (S24.15).
        if p.site.location.is_none() {
            p.site.location = imported.location.clone();
        }
        let output = ImportOutput {
            parcel_id: imported.id,
            area_mm2: (area(&imported.polygon) * 10.0).round() / 10.0,
            source: imported.source.clone(),
            geo: imported.geo.clone(),
            buildings: imported.buildings.len(),
            north_deg: north,
            resolved: Some(imported),
        };
        Ok(Done {
            output,
            inverse: crate::site::restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &ImportOutput) -> Value {
        let mut v = input.clone();
        if let Some(r) = &output.resolved {
            v["resolved"] = serde_json::to_value(r).unwrap_or(Value::Null);
        }
        v
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(SearchCadastre)?;
    reg.register_mutation(ImportCadastre)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants() {
        assert!(is_idu("21231000AB0123"));
        assert!(is_idu("2A004000AB0001"));
        assert!(is_idu("974110000A0123"));
        assert!(!is_idu("21231000AB012"));
        assert!(!is_idu("21231000ab0123"));
        assert!(!is_idu("1 place de la mairie"));
        assert_eq!(encode("a b'é"), "a%20b%27%C3%A9");
    }

    #[test]
    fn millesime() {
        let xml = "<FeatureType><Name>CADASTRALPARCELS.PARCELLAIRE_EXPRESS:batiment</Name>\
                   <Abstract>Bâtiments ; Édition 2025-01-01</Abstract></FeatureType>\
                   <FeatureType><Name>CADASTRALPARCELS.PARCELLAIRE_EXPRESS:parcelle</Name>\
                   <Title>PCI</Title><Abstract>Parcelles ; Édition 2026-06-01</Abstract>\
                   </FeatureType>";
        assert_eq!(
            vintage_from_capabilities(xml).as_deref(),
            Some("2026-06-01")
        );
        assert_eq!(vintage_from_capabilities("<x/>"), None);
    }
}
