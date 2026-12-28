//! S14.17 : dossier de revue écrit par `review.export`.

use std::path::PathBuf;

use plancraft_commands::{CommandError, Registry, SystemEnv, Workspace};
use plancraft_render::command::registry;
use serde_json::{json, Value};

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    dir: PathBuf,
}

impl T {
    /// Maison d'exemple ouverte, dossier de travail vide.
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-review-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reg = registry();
        let mut ws = Workspace::new(std::sync::Arc::new(SystemEnv::default()));
        let out = reg
            .execute("sample.open", json!({"sample": "townhouse"}), &mut ws)
            .unwrap()
            .output;
        let doc = out["doc"].as_str().unwrap().to_owned();
        Self { reg, ws, doc, dir }
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = json!(self.doc);
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    /// Exporte dans un dossier neuf et relit la page.
    fn page(&mut self, mut input: Value) -> String {
        let dir = self.dir.join("revue");
        input["dir"] = json!(dir.to_str().unwrap());
        let out = self.run("review.export", input).unwrap();
        let page = std::fs::read(dir.join("index.html")).unwrap();
        assert_eq!(out["size_bytes"], json!(page.len()));
        String::from_utf8(page).unwrap()
    }
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Données de la page.
fn data(page: &str) -> Value {
    let (_, rest) = page
        .split_once(r#"<script type="application/json" id="review-data">"#)
        .unwrap();
    serde_json::from_str(rest.split_once("</script>").unwrap().0).unwrap()
}

#[test]
fn s14_17_req01_req08_page_autonome() {
    let mut t = T::new("page");
    let page = t.page(json!({}));
    let d = data(&page);
    let project = &t.ws.docs[&t.doc].project;
    assert_eq!(d["levels"].as_array().unwrap().len(), project.levels.len());
    assert_eq!(
        page.matches("<svg data-level").count(),
        project.levels.len()
    );
    // Aucune adresse à charger, et la politique de la page l'interdirait.
    assert!(page.contains("default-src 'none'"));
    for loaded in ["src=\"", "href=\"", "@import", "url("] {
        assert!(!page.contains(loaded), "{loaded}");
    }
    // Gabarit rempli.
    assert!(!page.contains("{{"));
    assert_eq!(std::fs::read_dir(t.dir.join("revue")).unwrap().count(), 1);
}

#[test]
fn s14_17_req02_ni_projet_ni_commande() {
    let mut t = T::new("lecture");
    let page = t.page(json!({}));
    let d = data(&page);
    let mut keys: Vec<&str> = d.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "exported_at",
            "file_stem",
            "language",
            "levels",
            "pdf",
            "project",
            "project_id",
            "texts",
            "unit"
        ]
    );
    for command in ["wall.create", "project.save", "ui_action"] {
        assert!(!page.contains(command));
    }
}

#[test]
fn s14_17_req03_objets_ranges_par_metier() {
    let mut t = T::new("metiers");
    let page = t.page(json!({}));
    let project = &t.ws.docs[&t.doc].project;
    let device = project
        .levels
        .iter()
        .find_map(|l| l.electrical_devices.first())
        .unwrap()
        .id;
    let guid = plancraft_commands::issue::ifc_guid(device);
    assert!(page.contains(&format!(r#"data-o="{guid}" data-t="electricity""#)));
    // La cote d'un mur, trait et texte, suit les cotes.
    let (_, plan) = page.split_once("<svg data-level").unwrap();
    let walls = plan
        .split("<g")
        .filter(|g| g.contains(r#"data-t="structure""#));
    assert!(walls.clone().count() > 10);
    let measured = |g: &&str| g.contains("<text") && g.contains(">1100</text>");
    assert!(plan.split("<g").any(|g| measured(&g)));
    assert!(!walls.clone().any(|g| measured(&g)));
    // Le nom d'une pièce suit les pièces.
    let named = |g: &str| g.contains(r#"data-t="rooms""#) && g.contains(">Buanderie</text>");
    assert!(plan.split("<g").any(named));
    // Un appareil sanitaire se voit avec l'eau comme avec l'aménagement.
    assert!(page.contains(r#"data-t="water kitchen_bath""#));
    for trade in ["structure", "rooms", "electricity", "water", "kitchen_bath"] {
        assert!(
            page.contains(&format!(r#"value="{trade}" checked"#)),
            "{trade}"
        );
    }
}

/// Ce que l'écran masque ne part pas chez le lecteur, sauf demande.
#[test]
fn s14_17_masque_a_l_ecran_absent_de_la_page() {
    let mut t = T::new("masque");
    let level = t.ws.docs[&t.doc].project.levels[0].clone();
    let guid = plancraft_commands::issue::ifc_guid;
    let (wall, device) = (
        format!(r#"data-o="{}""#, guid(level.walls[0].id)),
        r#"data-t="electricity""#,
    );
    // Un mur sur un calque masqué dans le plan.
    let layer = t.run("layer.create", json!({"name": "Réserve"})).unwrap()["layer_id"].clone();
    let other = level.walls[1].id;
    t.run(
        "object.set_layer",
        json!({"layer_id": layer, "object_ids": [other]}),
    )
    .unwrap();
    // Sa cote reste, comme à l'écran.
    let on_layer = format!(r#"data-o="{}" data-t="structure""#, guid(other));
    let all = t.page(json!({"sheets": []}));
    for x in [&wall, device, &on_layer] {
        assert!(all.contains(x), "{x}");
    }
    let trades = t
        .run("view.visibility.get", json!({"view_id": "plan"}))
        .unwrap()["trades"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].clone())
        .filter(|x| x != "electricity")
        .collect::<Vec<_>>();
    t.run(
        "view.visibility.set",
        json!({"view_id": "plan", "trades": trades, "hide": [level.walls[0].id]}),
    )
    .unwrap();
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .views
        .get_mut("plan")
        .unwrap()
        .hidden_layers = vec![serde_json::from_value(layer).unwrap()];
    let page = t.page(json!({"sheets": []}));
    for x in [&wall, device, &on_layer] {
        assert!(!page.contains(x), "{x}");
    }
    assert!(!page.contains(r#"value="electricity""#));
    let asked = t.page(json!({"sheets": [], "include_hidden": true}));
    for x in [&wall, device, &on_layer] {
        assert!(asked.contains(x), "{x}");
    }
    // L'écran n'a pas bougé.
    assert_eq!(t.ws.docs[&t.doc].views["plan"].hidden_layers.len(), 1);
}

/// Ce que le dessin ne montre pas ne sort pas : prix, puissance, position du terrain, relevé en
/// cours, nom d'une pièce masquée. Valeurs témoins introuvables ailleurs dans la page.
#[test]
fn s14_17_donnees_du_projet_absentes_de_la_page() {
    let mut t = T::new("fuite");
    let project = &mut t.ws.docs.get_mut(&t.doc).unwrap().project;
    project.prices.push(
        serde_json::from_value(json!({
            "code": "TEMOIN-CODE", "label": "TEMOIN-PRIX", "unit": "u",
            "unit_price_cents": 918273645, "vat_rate": 10.0
        }))
        .unwrap(),
    );
    let site = &mut project.site;
    site.geo = serde_json::from_value(
        json!({ "crs": "EPSG:2154", "origin": [718281828.0, 6628318530.0] }),
    )
    .unwrap();
    site.location = serde_json::from_value(
        json!({ "lat": 41.271828, "lon": -3.314159, "timezone": "Europe/Temoin" }),
    )
    .unwrap();
    let level = &mut project.levels[0];
    let appliance = level.appliances.first_mut().unwrap();
    appliance.power_w = Some(73917391.0);
    level.rooms.first_mut().unwrap().name = "TEMOIN-PIECE".into();
    let level_id = level.id;
    t.run(
        "survey.start",
        json!({"level_id": level_id, "room_name": "TEMOIN-RELEVE"}),
    )
    .unwrap();
    // Le nom d'une pièce est dessiné sur le plan : il ne part pas quand les pièces sont masquées.
    let trades = t
        .run("view.visibility.get", json!({"view_id": "plan"}))
        .unwrap()["trades"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].clone())
        .filter(|x| x != "rooms")
        .collect::<Vec<_>>();
    t.run(
        "view.visibility.set",
        json!({"view_id": "plan", "trades": trades}),
    )
    .unwrap();
    // Limite : l'intérieur du PDF joint n'est pas lu ici (flux compressés, texte codé par glyphe).
    // Il ne contient que les feuilles exportées, les mêmes que par « Exporter ».
    let page = t.page(json!({}));
    for secret in [
        "TEMOIN",
        "918273645",
        "9182736",
        "9 182 736",
        "73917391",
        "73917",
        "718281828",
        "6628318530",
        "718281",
        "662831",
        "EPSG",
        "41.2718",
        "3.3141",
        "Temoin",
    ] {
        let at = page.find(secret).map(|i| {
            page[i.saturating_sub(40)..]
                .chars()
                .take(90)
                .collect::<String>()
        });
        assert_eq!(at, None, "{secret}");
    }
    let asked = t.page(json!({"include_hidden": true}));
    assert!(asked.contains("TEMOIN-PIECE"));
    assert!(!asked.contains("TEMOIN-RELEVE") && !asked.contains("TEMOIN-PRIX"));
}

/// Niveaux du plus bas au plus haut, accroche par métier, script seul autorisé.
#[test]
fn s14_17_niveaux_accroche_et_script() {
    let mut t = T::new("ordre");
    t.ws.docs.get_mut(&t.doc).unwrap().project.levels.reverse();
    let page = t.page(json!({"sheets": []}));
    let d = data(&page);
    let heights: Vec<f64> = d["levels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["elevation"].as_f64().unwrap())
        .collect();
    assert!(heights.windows(2).all(|w| w[0] <= w[1]), "{heights:?}");
    assert!(d["levels"][0]["points"]["structure"]
        .as_array()
        .is_some_and(|p| p.len() > 20));
    let (_, script) = page.rsplit_once("<script>").unwrap();
    let script = script.split_once("</script>").unwrap().0;
    use base64::Engine as _;
    use sha2::Digest as _;
    let hash = base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(script));
    assert!(page.contains(&format!("script-src 'sha256-{hash}'")));
}

#[test]
fn s14_17_req07_feuilles_choisies() {
    let mut t = T::new("feuilles");
    let sheets = t.run("sheet.list", json!({})).unwrap()["sheets"].clone();
    if sheets.as_array().unwrap().is_empty() {
        let plan = t.run("view.list", json!({})).unwrap()["views"][0]["view_id"].clone();
        let sheet = t.run("sheet.create", json!({"name": "Plan"})).unwrap()["sheet_id"].clone();
        let _ = t.run(
            "viewport.add",
            json!({"sheet_id": sheet, "view_id": plan, "scale": "fit"}),
        );
    }
    let with = t.page(json!({}));
    assert_eq!(data(&with)["pdf"], json!(true));
    let (_, pdf) = with.split_once(r#"id="review-pdf">"#).unwrap();
    // « %PDF » en base64.
    assert!(pdf.starts_with("JVBER"));
    let without = t.page(json!({"sheets": []}));
    assert_eq!(data(&without)["pdf"], json!(false));
    let unknown = "01a24f84-4c00-7000-8000-00000000dead";
    let dir = t.dir.join("autre");
    let e = t
        .run(
            "review.export",
            json!({"dir": dir.to_str().unwrap(), "sheets": [unknown]}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("sheet_not_found", "/sheets/0")
    );
    assert!(!dir.exists());
}

#[test]
fn s14_17_langue_et_nom_echappe() {
    let mut t = T::new("langue");
    t.ws.docs.get_mut(&t.doc).unwrap().project.name = "</script><b>{{plans}}".into();
    let page = t.page(json!({"language": "en"}));
    assert!(page.contains("Save my remarks"));
    assert!(!page.contains("<b>"));
    assert_eq!(data(&page)["project"], json!("</script><b>{{plans}}"));
    let dir = t.dir.to_str().unwrap().to_owned();
    let e = t
        .run("review.export", json!({"dir": dir, "language": "xx"}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/language")
    );
}

#[test]
fn s14_17_req09_dossier_non_inscriptible() {
    let mut t = T::new("refus");
    let file = t.dir.join("fichier");
    std::fs::write(&file, b"x").unwrap();
    // Un fichier à la place du dossier, un dossier parent absent.
    for dir in [file.clone(), t.dir.join("absent/revue")] {
        let e = t
            .run("review.export", json!({"dir": dir.to_str().unwrap()}))
            .unwrap_err();
        assert_eq!((e.code.as_str(), e.path.as_str()), ("write_failed", "/dir"));
    }
    assert_eq!(std::fs::read(&file).unwrap(), b"x");
}
