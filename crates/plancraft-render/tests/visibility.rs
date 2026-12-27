//! Tests de la story S24.21 : métiers masqués dans la vue plan, à l'image, au clic et à l'export.

use std::sync::{Arc, Mutex};

use plancraft_commands::visibility::{objects, Trade};
use plancraft_commands::{Registry, SystemEnv, Workspace};
use plancraft_model::ProjectId;
use plancraft_render::command::registry;
use serde_json::{json, Value};

static GPU: Mutex<()> = Mutex::new(());

const ALL: [&str; 6] = [
    "structure",
    "rooms",
    "electricity",
    "water",
    "kitchen_bath",
    "dimensions",
];

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    /// Maison d'exemple ouverte.
    fn new() -> Self {
        let mut t = Self {
            reg: registry(),
            ws: Workspace::new(Arc::new(SystemEnv::default())),
            doc: String::new(),
        };
        let out = t.ok("sample.open", json!({"sample": "townhouse"}));
        t.doc = out["doc"].as_str().unwrap().to_owned();
        t
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        if !self.doc.is_empty() {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    /// Montre tous les métiers sauf `hidden`.
    fn hide(&mut self, hidden: &[&str]) {
        let trades: Vec<&str> = ALL.into_iter().filter(|t| !hidden.contains(t)).collect();
        self.ok(
            "view.visibility.set",
            json!({"view_id": "plan", "trades": trades}),
        );
    }

    /// Image du rez-de-chaussée telle qu'à l'écran, cadrage fixe ; `None` sans moteur de rendu.
    fn image(&mut self) -> Option<String> {
        self.render(true)
    }

    fn render(&mut self, filters: bool) -> Option<String> {
        let input = json!({"doc": self.doc, "view": "plan", "screen_filters": filters, "bbox": [-1000, -1000, 12000, 12000], "width": 900, "height": 900});
        match self.reg.execute("view.render", input, &mut self.ws) {
            Ok(o) => Some(o.output["png_base64"].as_str().unwrap().to_owned()),
            Err(e) => {
                assert!(
                    e.code == "render_unavailable"
                        && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
                    "{e:?}"
                );
                None
            }
        }
    }

    /// SVG de la vue plan exportée.
    fn svg(&mut self, name: &str) -> String {
        let path = std::env::temp_dir().join(format!("plancraft-s2421-{name}.svg"));
        self.ok(
            "view.export",
            json!({"view": "plan", "format": "svg", "path": path}),
        );
        let svg = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        svg
    }
}

#[test]
fn req02_electricite_masquee_comme_si_elle_n_existait_pas() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(before) = t.image() else {
        return;
    };
    t.hide(&["electricity"]);
    let hidden = t.image().unwrap();
    assert_ne!(hidden, before);
    // Ni symbole, ni liaison, ni repère de circuit : même image qu'un projet sans électricité.
    let p = &mut t.ws.doc_mut(&t.doc).unwrap().project;
    p.electrical_links.clear();
    p.electrical_panels.clear();
    p.levels
        .iter_mut()
        .for_each(|l| l.electrical_devices.clear());
    assert_eq!(t.image().unwrap(), hidden);
}

#[test]
fn req03_tout_redonne_l_image_de_depart() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(before) = t.image() else {
        return;
    };
    for trade in ALL {
        t.hide(&[trade]);
        assert_ne!(t.image().unwrap(), before, "{trade} : rien ne change");
    }
    t.hide(&["electricity", "water"]);
    t.hide(&[]);
    assert_eq!(t.image().unwrap(), before);
}

#[test]
fn req05_un_clic_ignore_les_objets_masques() {
    let mut t = T::new();
    let p = t.ws.docs[&t.doc].project.clone();
    let level = t.ws.docs[&t.doc].views["plan"].active_level(&p);
    let electric: Vec<ProjectId> = objects(&p)
        .into_iter()
        .filter(|(_, at, x)| *x == Trade::Electricity && *at == level)
        .map(|(id, ..)| id)
        .collect();
    // Pixel d'un point du projet, d'après deux points relevés dans l'image.
    let at = |t: &mut T, px: [f64; 2]| {
        let out = t.ok(
            "view.plan.pick",
            json!({"pixel": px, "screen_filters": true}),
        );
        [0, 1].map(|i| out["point"][i].as_f64().unwrap())
    };
    let (o, e) = (at(&mut t, [0.0, 0.0]), at(&mut t, [1000.0, 1000.0]));
    let pixels: Vec<[f64; 2]> = electric
        .iter()
        .take(12)
        .filter_map(|id| plancraft_commands::describe::find_object(&p, *id))
        .map(|d| [(d.bbox[0] + d.bbox[2]) / 2.0, (d.bbox[1] + d.bbox[3]) / 2.0])
        .map(|c| [0, 1].map(|i| 1000.0 * (c[i] - o[i]) / (e[i] - o[i])))
        .collect();
    let found = |t: &mut T| {
        let hit = |px| {
            t.ok(
                "view.plan.pick",
                json!({"pixel": px, "screen_filters": true}),
            )["object_id"]
                .clone()
        };
        let hits: Vec<Value> = pixels.iter().map(hit).collect();
        hits.iter()
            .filter(|h| electric.iter().any(|e| **h == json!(e)))
            .count()
    };
    assert!(found(&mut t) > 0);
    t.hide(&["electricity"]);
    assert_eq!(found(&mut t), 0);
}

#[test]
fn req08_export_et_vue_enregistree_ignorent_les_filtres() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let svg = t.svg("tout");
    let view = t.ok("view.save", json!({"name": "Tout"}))["view_id"]
        .as_str()
        .map(str::to_owned);
    t.hide(&["electricity", "water"]);
    assert_eq!(t.svg("filtre"), svg);
    let view = view.expect("vue enregistrée");
    let pick = |t: &mut T| {
        (0..1024)
            .step_by(128)
            .map(|x| {
                t.ok(
                    "view.plan.pick",
                    json!({"view": view, "pixel": [x, 384], "screen_filters": true}),
                )
            })
            .collect::<Vec<_>>()
    };
    let masked = pick(&mut t);
    t.hide(&[]);
    assert_eq!(pick(&mut t), masked);
}

/// Sans demande expresse, une IA ou un script voit tout le plan.
#[test]
fn req08_view_render_ignore_les_filtres_sauf_demande() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(before) = t.render(false) else {
        return;
    };
    assert_eq!(t.image().unwrap(), before);
    t.hide(&["electricity", "rooms"]);
    assert_eq!(t.render(false).unwrap(), before);
    assert_ne!(t.image().unwrap(), before);
}

#[test]
fn un_calque_masque_le_reste_meme_metier_montre() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(before) = t.image() else {
        return;
    };
    let p = &t.ws.docs[&t.doc].project;
    let layer = p
        .default_layer(plancraft_model::LayerCategory::Electrical)
        .unwrap()
        .id;
    let doc = t.doc.clone();
    let views = &mut t.ws.doc_mut(&doc).unwrap().views;
    views.get_mut("plan").unwrap().hidden_layers.push(layer);
    let masked = t.image().unwrap();
    assert_ne!(masked, before);
    t.hide(&["water"]);
    t.hide(&[]);
    assert_eq!(t.image().unwrap(), masked);
}

/// S24.22/REQ-09 : l'œil d'un objet le retire de l'image, l'export et l'historique l'ignorent.
#[test]
fn s24_22_req09_objet_masque_absent_de_l_image() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let project = t.ws.doc(&t.doc).unwrap().project.clone();
    let l = project
        .levels
        .iter()
        .find(|l| l.objects.iter().any(|o| o.item_id.contains("sofa")))
        .expect("canapé");
    let sofa = l
        .objects
        .iter()
        .find(|o| o.item_id.contains("sofa"))
        .unwrap();
    let wall = l.walls.iter().find(|w| !w.openings.is_empty()).unwrap();
    let svg = t.svg("avant-oeil");
    let set = |t: &mut T, key: &str, id: ProjectId| {
        t.ok("view.visibility.set", json!({"view_id": "plan", key: [id]}))
    };
    let Some(before) = t.image() else {
        return;
    };
    set(&mut t, "hide", sofa.id);
    let hidden = t.image().unwrap();
    assert_ne!(hidden, before);
    set(&mut t, "hide", wall.id);
    assert_ne!(t.image().unwrap(), hidden, "un mur se masque aussi");
    assert_eq!(t.svg("oeil"), svg, "l'export montre tout");
    assert_eq!(t.ws.doc(&t.doc).unwrap().project, project);
    set(&mut t, "show", wall.id);
    assert_eq!(t.image().unwrap(), hidden);
    // Même image qu'un projet sans ce canapé.
    set(&mut t, "show", sofa.id);
    assert_eq!(t.image().unwrap(), before);
    let p = &mut t.ws.doc_mut(&t.doc).unwrap().project;
    p.levels
        .iter_mut()
        .for_each(|l| l.objects.retain(|o| o.id != sofa.id));
    assert_eq!(t.image().unwrap(), hidden);
}

/// Pixels différents entre deux images PNG en base64.
fn pixels(a: &str, b: &str) -> usize {
    use base64::Engine;
    let rgba = |png: &str| {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(png)
            .unwrap();
        plancraft_io::underlay::decode_image(&bytes).unwrap().rgba
    };
    let (a, b) = (rgba(a), rgba(b));
    a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count()
}

/// #647 : cotes masquées puis un texte remontré : les cotes automatiques restent masquées.
#[test]
fn t647_un_texte_remontre_sans_les_cotes_automatiques() {
    let mut t = T::new();
    let mut text = |point: [f64; 2]| {
        let input = json!({"view_id": "plan", "text": "Texte", "point": point});
        t.ok("annotation.text", input)["annotation_id"].clone()
    };
    // L'un dans le cadre de l'image, l'autre loin dehors.
    let (seen, away) = (text([2000.0, 2000.0]), text([90000.0, 90000.0]));
    let Some(all) = t.image() else { return };
    t.hide(&["dimensions"]);
    let none = t.image().unwrap();
    assert_ne!(all, none);
    let show = |t: &mut T, id: &Value| {
        t.ok(
            "view.visibility.set",
            json!({"view_id": "plan", "show": [id]}),
        );
        t.image().unwrap()
    };
    // À quelques pixels d'antialiasing près : le texte lointain étend la scène.
    let n = pixels(&show(&mut t, &away), &none);
    assert!(n < 50, "rien d'autre ne revient : {n} pixels");
    let n = pixels(&show(&mut t, &seen), &none);
    assert!(
        (50..5000).contains(&n),
        "le texte seul revient : {n} pixels"
    );
}
