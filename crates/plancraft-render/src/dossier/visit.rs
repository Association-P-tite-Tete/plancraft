//! Brochure de visite (S11.10) : pages de la version complète et de la version courte. Ce module
//! compose des pages sans calculer d'image : chaque image est une place ([`Item::Slot`]) décrite
//! par un cadrage, un fichier ou une vue, remplie ensuite par [`super::studio`].

use std::collections::BTreeMap;

use plancraft_commands::diagnostic::Status;
use plancraft_commands::surface::ReportOutput;
use plancraft_commands::Workspace;
use plancraft_geom::label::signed_distance;
use plancraft_geom::Point;
use plancraft_model::{
    DiagnosticKind, Level, LevelKind, Project, ProjectId, Room, RoomState, RoomUsage,
    SiteFeatureKind,
};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::json;

use super::cameras::{
    self, above_ground, facades, glazed, obstacles, openings, Obstacle, Shot, CUT_OPEN, CUT_PLAN,
};
use super::notice::{self, State};
use super::options::{Contact, EnergyClass, Equipment, Length};
use super::page::{
    width, wrap, Align, Color, Face, Fact, Item, Page, Picture, ACCENT, GREY, INK, PAGE, PALE,
    WHITE,
};
use super::text::Words;
use super::{method_report, DossierWarning, Section};
use crate::pdf::PT_PER_MM;

const MARGIN: f64 = 18.0;
const ROOM: f64 = PAGE[0] - 2.0 * MARGIN;
const TITLE: f64 = 43.0;
const LEAD: f64 = 18.5;
const TEXT: f64 = 11.0;
const LEADING: f64 = 1.52;
/// Bas du contenu : le pied de page est dessous.
const BOTTOM: f64 = 281.0;
/// Surface en deçà de laquelle une pièce est présentée en hauteur, en mm².
const SMALL_ROOM: f64 = 7.0e6;

const CLASSES: [(EnergyClass, char, Color); 7] = [
    (EnergyClass::A, 'A', [0x2f, 0x8f, 0x5b, 255]),
    (EnergyClass::B, 'B', [0x5f, 0xa8, 0x57, 255]),
    (EnergyClass::C, 'C', [0xa5, 0xbf, 0x4e, 255]),
    (EnergyClass::D, 'D', [0xe6, 0xc8, 0x4a, 255]),
    (EnergyClass::E, 'E', [0xdf, 0xa0, 0x44, 255]),
    (EnergyClass::F, 'F', [0xcf, 0x74, 0x40, 255]),
    (EnergyClass::G, 'G', [0xb9, 0x49, 0x3a, 255]),
];

/// Image choisie pour une page, à la place de celle proposée.
#[derive(Debug, Clone)]
pub enum Chosen {
    View(String),
    File {
        picture: Picture,
        name: String,
        /// Image générée ou retouchée par IA.
        ai: bool,
    },
}

/// Réglages de la brochure.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub length: Length,
    /// Rubriques voulues ; absentes : toutes.
    pub sections: Option<Vec<Section>>,
    pub images: BTreeMap<String, Chosen>,
    pub texts: BTreeMap<String, String>,
    pub energy_target: Option<EnergyClass>,
    pub contact: Contact,
    pub show_address: bool,
    pub equipment: Option<Equipment>,
}

/// D'où vient l'image d'une place.
#[derive(Debug, Clone)]
pub enum Source {
    Shot {
        shot: Shot,
        /// Niveau montré seul, et hauteur de coupe ; aucun : toute la maison.
        level: Option<(ProjectId, f64)>,
    },
    View(String),
    File(Picture),
}

/// Image de la brochure.
#[derive(Debug, Clone)]
pub struct Slot {
    /// Clé de l'entrée `images`.
    pub key: String,
    pub title: String,
    pub source: Source,
    /// Taille sur la page, en mm.
    pub size: [f64; 2],
    /// Fond transparent, recadré sur la maison.
    pub cutout: bool,
}

/// Texte modifiable : clé de l'entrée `texts`, texte affiché.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TextSlot {
    pub key: String,
    pub title: String,
    pub text: String,
    /// Page où il est imprimé, à partir de 1.
    pub page: usize,
}

#[derive(Debug, Clone)]
pub struct Sheet {
    pub section: Section,
    pub title: String,
    pub page: Page,
}

#[derive(Debug, Clone, Default)]
pub struct Brochure {
    pub sheets: Vec<Sheet>,
    pub slots: Vec<Slot>,
    pub texts: Vec<TextSlot>,
    pub missing: Vec<Section>,
    pub warnings: Vec<DossierWarning>,
}

/// Phrase d'accroche et texte d'une page.
#[derive(Debug, Clone, Default)]
struct Copy2 {
    lead: String,
    body: String,
}

struct Maker<'a> {
    /// Projet dans son état après travaux.
    p: &'a Project,
    ws: &'a Workspace,
    w: Words,
    o: &'a Options,
    report: Option<ReportOutput>,
    out: Brochure,
}

/// Compose la brochure du projet `p` (état après travaux).
pub fn compose(p: &Project, ws: &Workspace, lang: &str, o: &Options) -> Brochure {
    let report = method_report(p, ws, "habitable");
    let mut m = Maker {
        p,
        ws,
        w: Words {
            lang: lang.to_owned(),
        },
        o,
        report,
        out: Brochure::default(),
    };
    m.warn_rule();
    match o.length {
        Length::Full => m.full(),
        Length::Short => m.short(),
    }
    m.out.missing.sort();
    m.out.missing.dedup();
    let n = m.out.sheets.len();
    for (i, s) in m.out.sheets.iter_mut().enumerate() {
        if i > 0 && n > 1 {
            let [_, grey, _] = s.page.colors();
            let color = if s.page.dark() { grey } else { GREY };
            s.page.line(
                [PAGE[0] - MARGIN, PAGE[1] - 9.0],
                Align::Right,
                Face::Text,
                7.4,
                color,
                &(i + 1).to_string(),
            );
        }
    }
    m.out
}

/// Pièce présentée sur sa propre page.
fn main_room(r: &Room) -> bool {
    r.state != RoomState::NotClosed
        && !matches!(
            r.usage,
            Some(
                RoomUsage::Wc
                    | RoomUsage::Hallway
                    | RoomUsage::Entrance
                    | RoomUsage::Laundry
                    | RoomUsage::Storage
                    | RoomUsage::Dressing
                    | RoomUsage::Garage
                    | RoomUsage::Cellar
                    | RoomUsage::Attic
                    | RoomUsage::TechnicalRoom
                    | RoomUsage::Other
            )
        )
        && plancraft_geom::slabs::area(&r.polygon) > 3.0e6
}

fn rank(r: &Room) -> u8 {
    match r.usage {
        Some(RoomUsage::Living) => 0,
        Some(RoomUsage::Dining) => 1,
        Some(RoomUsage::Kitchen) => 2,
        None => 3,
        Some(RoomUsage::Bedroom) => 5,
        Some(RoomUsage::Bathroom | RoomUsage::ShowerRoom) => 6,
        _ => 4,
    }
}

fn floor(r: &Room) -> f64 {
    plancraft_geom::slabs::area(&r.polygon)
}

impl<'a> Maker<'a> {
    fn wants(&self, s: Section) -> bool {
        self.o.sections.as_ref().is_none_or(|x| x.contains(&s))
    }

    fn miss(&mut self, s: Section) {
        if self.wants(s) {
            self.out.missing.push(s);
        }
    }

    fn warn_rule(&mut self) {
        let warning = match self.report.as_ref().and_then(|r| r.rule.as_ref()) {
            Some(r) if r.verified => return,
            Some(r) => DossierWarning {
                code: "rule_unverified".into(),
                rule_id: Some(r.id.clone()),
                detail: None,
            },
            None => DossierWarning {
                code: "rule_missing_for_country".into(),
                rule_id: None,
                detail: None,
            },
        };
        self.out.warnings.push(warning);
    }

    // --- Données -----------------------------------------------------------------------------

    /// Surface habitable d'une pièce ; `None` : pas de règle dans ce pays.
    fn habitable(&self, id: ProjectId) -> Option<f64> {
        let r = self.report.as_ref()?;
        r.rule.as_ref()?;
        r.levels
            .iter()
            .flat_map(|l| &l.rooms)
            .find(|x| x.room_id == id)?
            .habitable_mm2
    }

    /// Surface annoncée d'une pièce : habitable si elle compte, sinon au sol.
    fn area(&self, r: &Room) -> f64 {
        self.habitable(r.id)
            .filter(|a| *a > 0.0)
            .unwrap_or_else(|| floor(r))
    }

    fn total(&self, level: Option<ProjectId>) -> Option<f64> {
        let r = self.report.as_ref()?;
        r.rule.as_ref()?;
        let sum: f64 = r
            .levels
            .iter()
            .filter(|l| level.is_none_or(|id| l.level_id == id))
            .flat_map(|l| &l.rooms)
            .filter(|x| !x.not_closed)
            .filter_map(|x| x.habitable_mm2)
            .sum();
        (sum > 0.0).then_some(sum)
    }

    fn levels(&self) -> Vec<&'a Level> {
        let mut v: Vec<&Level> = self
            .p
            .levels
            .iter()
            .filter(|l| above_ground(l) && !l.walls.is_empty())
            .collect();
        v.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
        v
    }

    fn rooms(&self) -> impl Iterator<Item = (&'a Level, &'a Room)> {
        self.p
            .levels
            .iter()
            .flat_map(|l| l.rooms.iter().map(move |r| (l, r)))
    }

    fn bedrooms(&self) -> usize {
        self.rooms()
            .filter(|(_, r)| r.usage == Some(RoomUsage::Bedroom))
            .count()
    }

    /// Cave, garage : pièces annexes et leur surface au sol.
    fn annexes(&self) -> Vec<(&'a Level, &'a Room)> {
        self.rooms()
            .filter(|(_, r)| matches!(r.usage, Some(RoomUsage::Cellar | RoomUsage::Garage)))
            .collect()
    }

    fn land(&self) -> Option<f64> {
        self.p
            .site
            .parcel
            .as_ref()
            .map(|x| plancraft_geom::site::area(&x.polygon))
            .filter(|a| *a > 0.0)
    }

    // --- Textes et images --------------------------------------------------------------------

    /// Texte d'une page : celui donné par `texts` (première ligne : accroche), sinon `proposed`.
    fn copy(&mut self, key: &str, title: &str, proposed: Copy2) -> Copy2 {
        let c = match self.o.texts.get(key) {
            Some(t) => {
                let (lead, body) = t.split_once('\n').unwrap_or((t, ""));
                Copy2 {
                    lead: lead.trim().to_owned(),
                    body: body.trim().to_owned(),
                }
            }
            None => proposed,
        };
        let text = if c.body.is_empty() {
            c.lead.clone()
        } else {
            format!("{}\n{}", c.lead, c.body)
        };
        self.out.texts.push(TextSlot {
            key: key.to_owned(),
            title: title.to_owned(),
            text,
            page: self.out.sheets.len() + 1,
        });
        c
    }

    /// Pose l'image `key` sur la page ; `None` sans cadrage ni image choisie.
    #[allow(clippy::too_many_arguments)]
    fn image(
        &mut self,
        page: &mut Page,
        key: &str,
        title: &str,
        shot: Option<Shot>,
        level: Option<(ProjectId, f64)>,
        rect: [f64; 4],
        cutout: bool,
    ) -> bool {
        let source = match (self.o.images.get(key), shot) {
            (Some(Chosen::View(v)), _) => Source::View(v.clone()),
            (Some(Chosen::File { picture, name, ai }), _) => {
                if *ai {
                    let w = DossierWarning {
                        code: "ai_generated_render".into(),
                        rule_id: None,
                        detail: Some(name.clone()),
                    };
                    if !self.out.warnings.contains(&w) {
                        self.out.warnings.push(w);
                    }
                }
                Source::File(picture.clone())
            }
            (None, Some(shot)) => Source::Shot { shot, level },
            (None, None) => return false,
        };
        page.items.push(Item::Slot {
            slot: self.out.slots.len(),
            rect,
            focus: [0.5, 0.55],
            fit: cutout,
        });
        self.out.slots.push(Slot {
            key: key.to_owned(),
            title: title.to_owned(),
            source,
            size: [rect[2], rect[3]],
            cutout,
        });
        true
    }

    /// Mention sous une image faite par IA.
    fn ai(&self, key: &str) -> bool {
        matches!(self.o.images.get(key), Some(Chosen::File { ai: true, .. }))
    }

    fn footer(&self, page: &mut Page, note: &str, keys: &[&str]) {
        let [_, grey, _] = page.colors();
        let mut text = self.w.t(note);
        if keys.iter().any(|k| self.ai(k)) {
            text = format!("{} {text}", self.w.t("note-ai"));
        }
        page.para(
            [MARGIN, PAGE[1] - 11.6],
            ROOM - 12.0,
            Face::Text,
            7.4,
            1.35,
            grey,
            &text,
        );
    }

    fn push(&mut self, section: Section, title: &str, page: Page) {
        self.out.sheets.push(Sheet {
            section,
            title: title.to_owned(),
            page,
        });
    }

    // --- Version complète --------------------------------------------------------------------

    fn full(&mut self) {
        if self.wants(Section::Cover) {
            self.cover();
        }
        if self.wants(Section::Welcome) {
            self.welcome();
        }
        if self.wants(Section::Outside) {
            self.outside();
        }
        let (rooms, plans) = (self.wants(Section::Rooms), self.wants(Section::Plans));
        let levels = self.levels();
        let (mut any_room, mut any_plan) = (false, false);
        for (i, l) in levels.iter().enumerate() {
            if rooms {
                any_room |= self.level_rooms(l);
            }
            if plans {
                any_plan |= self.plan(l);
            }
            // La maison ouverte sépare le premier niveau des suivants.
            if i == 0 && self.wants(Section::OpenHouse) {
                self.open_house(&levels);
            }
        }
        if !any_room {
            self.miss(Section::Rooms);
        }
        if !any_plan {
            self.miss(Section::Plans);
        }
        if levels.is_empty() {
            self.miss(Section::OpenHouse);
        }
        if self.wants(Section::Site) {
            self.site();
        }
        if self.wants(Section::Notice) {
            self.notice();
        }
        if self.wants(Section::Energy) {
            self.energy();
        }
        if self.wants(Section::Contact) {
            self.contact();
        }
    }

    fn title(&mut self) -> String {
        let mut with = Vec::new();
        if self.land().is_some() {
            with.push(self.w.t("feature-garden"));
        }
        let annexes = self.annexes();
        for (usage, key) in [
            (RoomUsage::Garage, "feature-garage"),
            (RoomUsage::Cellar, "feature-cellar"),
        ] {
            if annexes.iter().any(|(_, r)| r.usage == Some(usage)) {
                with.push(self.w.t(key));
            }
        }
        let what = if self.p.lots.len() > 1 {
            self.w.t("kind-building")
        } else {
            self.w.t("kind-house")
        };
        let proposed = if with.is_empty() {
            what
        } else {
            self.w.f(
                "title-with",
                json!({ "what": what, "features": self.w.list(&with) }),
            )
        };
        let label = self.w.t("page-cover");
        let c = self.copy(
            "cover",
            &label,
            Copy2 {
                lead: proposed,
                body: String::new(),
            },
        );
        [c.lead, c.body]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn cover(&mut self) {
        let title = self.title();
        let label = self.w.t("page-cover");
        let mut page = Page::new(INK);
        let shot = facades(self.p)
            .first()
            .and_then(|f| cameras::facade_shot(self.p, f, PAGE[0] / PAGE[1]));
        if self.image(
            &mut page,
            "cover",
            &label,
            shot,
            None,
            [0.0, 0.0, PAGE[0], PAGE[1]],
            false,
        ) {
            page.items.push(Item::Shade {
                rect: [0.0, 0.0, PAGE[0], PAGE[1] * 0.36],
                color: [20, 34, 60, 255],
                stops: vec![(0.0, 0.42), (0.5, 0.24), (1.0, 0.0)],
            });
            page.items.push(Item::Shade {
                rect: [0.0, PAGE[1] * 0.66, PAGE[0], PAGE[1] * 0.34],
                color: [18, 30, 14, 255],
                stops: vec![(0.0, 0.0), (0.6, 0.52), (1.0, 0.8)],
            });
        }
        let y = page.title([MARGIN, 17.0], ROOM, 58.0, WHITE, &title);
        if self.o.show_address {
            let a = self.address();
            page.para([MARGIN, y + 4.0], ROOM, Face::Text, 12.0, 1.4, WHITE, &a);
        }
        let mut figures = Vec::new();
        if let Some(a) = self.total(None) {
            figures.push((self.w.m2(a), self.w.t("figure-habitable")));
        }
        let n = self.bedrooms();
        if n > 0 {
            figures.push((
                n.to_string(),
                self.w.f("figure-bedrooms", json!({ "count": n })),
            ));
        }
        for (usage, key) in [
            (RoomUsage::Garage, "figure-garage"),
            (RoomUsage::Cellar, "figure-cellar"),
        ] {
            let a: f64 = self
                .annexes()
                .iter()
                .filter(|(_, r)| r.usage == Some(usage))
                .map(|(_, r)| floor(r))
                .sum();
            if a > 0.0 && figures.len() < 3 {
                figures.push((self.w.m2(a), self.w.t(key)));
            }
        }
        if let Some(a) = self.land() {
            figures.push((self.w.m2(a), self.w.t("figure-land")));
        }
        let step = ROOM / figures.len().max(3) as f64;
        for (i, (v, l)) in figures.iter().enumerate() {
            let x = MARGIN + step * i as f64;
            page.line([x, 265.0], Align::Left, Face::Display, 25.0, WHITE, v);
            page.line([x, 270.5], Align::Left, Face::Text, 9.5, WHITE, l);
        }
        self.footer(&mut page, "note-cover", &["cover"]);
        self.push(Section::Cover, &label, page);
    }

    fn address(&self) -> String {
        let Some(a) = &self.p.info.site_address else {
            return String::new();
        };
        let city = [a.postal_code.clone(), a.city.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        a.lines
            .iter()
            .cloned()
            .chain((!city.is_empty()).then_some(city))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Porte d'entrée : orientation, et pièce où elle donne.
    fn entrance(&self) -> Option<(String, &'a Room)> {
        let l = self.levels().into_iter().next()?;
        l.rooms.iter().find_map(|r| {
            openings(self.p, l, r)
                .into_iter()
                .find(|o| {
                    o.beyond.is_none()
                        && !o.opening.kind.is_window()
                        && o.opening.kind != plancraft_model::OpeningKind::Free
                })
                .map(|o| (self.w.compass(self.p, o.out), r))
        })
    }

    /// Phrases de présentation de la maison.
    fn presentation(&self) -> Vec<String> {
        let mut out = Vec::new();
        let levels = self.levels();
        let cellar = self
            .p
            .levels
            .iter()
            .any(|l| matches!(l.kind, LevelKind::Cellar | LevelKind::Basement));
        if !levels.is_empty() {
            let key = if cellar { "levels-cellar" } else { "levels" };
            out.push(self.w.f(key, json!({ "count": levels.len() })));
        }
        if let Some((facing, room)) = self.entrance() {
            out.push(self.w.f(
                "entrance",
                json!({ "facing": facing, "room": self.w.the(room) }),
            ));
        }
        for l in &levels {
            let names: Vec<String> = l.rooms.iter().map(|r| self.w.low(&r.name)).collect();
            if !names.is_empty() {
                out.push(self.w.f(
                    "level-rooms",
                    json!({ "level": self.w.level(self.p, l), "rooms": self.w.list(&names) }),
                ));
            }
        }
        out
    }

    /// Ce qui est en place et ce qui est prévu, dans une maison transformée.
    fn works(&self) -> Option<(String, String)> {
        let lots = notice::notice(self.p, &self.w, self.o.equipment);
        let pick = |s: State| {
            lots.iter()
                .flat_map(|l| &l.rows)
                .filter(|r| r.state == s || r.state == State::Both && s == State::New)
                .map(|r| self.w.low(&r.label))
                .collect::<Vec<_>>()
        };
        let (kept, new) = (pick(State::Kept), pick(State::New));
        (!kept.is_empty() && !new.is_empty()).then(|| {
            (
                self.w
                    .f("works-kept", json!({ "items": self.w.list(&kept) })),
                self.w.f("works-new", json!({ "items": self.w.list(&new) })),
            )
        })
    }

    /// Surfaces de toute la maison : pièces par usage, annexes, terrain.
    /// Surfaces par pièce ; au-delà de `rooms` pièces, un total par niveau.
    fn surface_facts(&self, rooms: usize) -> Vec<Fact> {
        let mut rows = Vec::new();
        for l in self.levels() {
            for r in &l.rooms {
                rows.push(Fact::new(r.name.clone(), self.w.m2(self.area(r))));
            }
        }
        if rows.len() > rooms {
            rows = self
                .levels()
                .iter()
                .filter_map(|l| {
                    Some(Fact::new(
                        self.w.level(self.p, l),
                        self.w.m2(self.total(Some(l.id))?),
                    ))
                })
                .collect();
        }
        if let Some(a) = self.total(None) {
            rows.push(Fact {
                total: true,
                ..Fact::new(self.w.t("fact-habitable"), self.w.m2(a))
            });
        }
        for (_, r) in self.annexes() {
            rows.push(Fact::new(r.name.clone(), self.w.m2(floor(r))));
        }
        if let Some(a) = self.land() {
            rows.push(Fact::new(self.w.t("fact-land"), self.w.m2(a)));
        }
        rows
    }

    fn welcome(&mut self) {
        let facts = self.surface_facts(9);
        let mut body = self.presentation();
        if facts.is_empty() && body.is_empty() {
            return self.miss(Section::Welcome);
        }
        if let Some((kept, new)) = self.works() {
            body.push(format!("\n{kept}"));
            body.push(new);
        }
        let title = self.w.t("page-welcome");
        let c = self.copy(
            "welcome",
            &title,
            Copy2 {
                lead: self.w.t("welcome-lead"),
                body: body.join(" ").replace(" \n", "\n"),
            },
        );
        let mut page = Page::new(PALE);
        page.title([MARGIN, 18.0], ROOM, 54.0, INK, &title);
        page.para([MARGIN, 60.0], 150.0, Face::Lead, 20.0, 1.34, INK, &c.lead);
        let mut y = 140.0;
        for part in c.body.lines().filter(|l| !l.is_empty()) {
            y = page.para([MARGIN, y], 84.0, Face::Text, TEXT, LEADING, INK, part) + 3.0;
        }
        page.facts([118.0, 139.0], 74.0, &facts);
        self.footer(&mut page, "note-surfaces", &[]);
        self.push(Section::Welcome, &title, page);
    }

    /// Façade la plus vitrée, hors façade d'entrée.
    fn garden_side(&self) -> Option<cameras::Facade> {
        facades(self.p)
            .into_iter()
            .skip(1)
            .max_by(|a, b| a.glazing_mm2.total_cmp(&b.glazing_mm2))
    }

    fn outside(&mut self) {
        let Some(f) = self.garden_side() else {
            return self.miss(Section::Outside);
        };
        let facing = self.w.compass(self.p, f.normal);
        let title = self.w.f("page-outside", json!({ "facing": facing }));
        let mut lead = self.w.f("outside-lead", json!({ "facing": facing }));
        if let Some([w, h]) = f.largest {
            if h > 1900.0 {
                lead = self.w.f("bay-open", json!({ "size": self.w.size(w, h) }));
            }
        }
        let mut body = Vec::new();
        if let Some(d) = self.depth(f.normal) {
            body.push(self.w.f("outside-depth", json!({ "depth": self.w.m(d) })));
        }
        if let Some(a) = self.land() {
            body.push(self.w.f("outside-land", json!({ "area": self.w.m2(a) })));
        }
        let c = self.copy(
            "outside",
            &title,
            Copy2 {
                lead,
                body: body.join(" "),
            },
        );
        let mut page = Page::new(WHITE);
        let shot = cameras::facade_shot(self.p, &f, PAGE[0] / 186.0);
        self.image(
            &mut page,
            "outside",
            &title,
            shot,
            None,
            [0.0, 0.0, PAGE[0], 186.0],
            false,
        );
        self.beside(&mut page, 186.0, &title, &c, &[]);
        self.footer(&mut page, "note-images", &["outside"]);
        self.push(Section::Outside, &title, page);
    }

    /// Sous une image haute de `top` mm : titre à gauche, texte puis faits à droite.
    fn beside(&self, page: &mut Page, top: f64, title: &str, c: &Copy2, facts: &[Fact]) {
        page.title([MARGIN, top + 14.0], 80.0, TITLE, INK, title);
        let mut y = page.para(
            [104.0, top + 16.5],
            88.0,
            Face::Lead,
            LEAD,
            1.32,
            INK,
            &c.lead,
        );
        if !c.body.is_empty() {
            y = page.para(
                [104.0, y + 4.0],
                88.0,
                Face::Text,
                TEXT,
                LEADING,
                INK,
                &c.body,
            );
        }
        page.facts([104.0, (y + 6.0).max(top + 65.0)], 88.0, facts);
    }

    /// Profondeur de terrain devant la façade tournée vers `n`.
    fn depth(&self, n: Point) -> Option<f64> {
        let parcel = &self.p.site.parcel.as_ref()?.polygon;
        let level = self.levels().into_iter().next()?;
        let b = cameras::extent(level)?;
        let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        let half = ((b[2] - b[0]) * n[0]).abs() / 2.0 + ((b[3] - b[1]) * n[1]).abs() / 2.0;
        let d = ray(c, n, parcel)? - half;
        (d > 0.0).then_some(d)
    }

    // --- Pièces ------------------------------------------------------------------------------

    fn level_rooms(&mut self, l: &'a Level) -> bool {
        let mut rooms: Vec<&Room> = l.rooms.iter().filter(|r| main_room(r)).collect();
        rooms.sort_by(|a, b| rank(a).cmp(&rank(b)).then(floor(b).total_cmp(&floor(a))));
        let beds: Vec<&Room> = rooms
            .iter()
            .copied()
            .filter(|r| r.usage == Some(RoomUsage::Bedroom))
            .collect();
        let mut done = false;
        for r in rooms {
            if r.usage == Some(RoomUsage::Bedroom) {
                // Les chambres d'un niveau partagent une page.
                if r.id == beds[0].id {
                    self.room(l, r, &beds);
                }
            } else {
                self.room(l, r, &[r]);
            }
            done = true;
        }
        done
    }

    /// Accroche et texte d'une page de pièce, tirés du projet seul.
    fn room_copy(&self, l: &Level, r: &Room, group: &[&Room]) -> Copy2 {
        let w = &self.w;
        let all = openings(self.p, l, r);
        let windows: Vec<_> = all.iter().filter(|o| glazed(o)).collect();
        let bay = windows
            .iter()
            .filter(|o| o.opening.sill < 100.0)
            .max_by(|a, b| a.opening.width.total_cmp(&b.opening.width));
        let entrance = self.entrance().is_some_and(|(_, e)| e.id == r.id);
        let area = w.m2(self.area(r));
        let sanitary = notice::sanitary(l, r, w);
        let mut told = false;
        let lead = if group.len() > 1 {
            let mut a: Vec<f64> = group.iter().map(|x| self.area(x)).collect();
            a.sort_by(f64::total_cmp);
            let (lo, hi) = (a[0], a[a.len() - 1]);
            if hi - lo < 0.03 * hi {
                w.f(
                    "lead-bedrooms-same",
                    json!({ "count": group.len(), "area": w.m2(hi) }),
                )
            } else {
                w.f(
                    "lead-bedrooms",
                    json!({ "count": group.len(), "min": w.m2(lo), "max": w.m2(hi) }),
                )
            }
        } else {
            match r.usage {
                Some(RoomUsage::Living) if entrance => w.t("lead-living-entrance"),
                Some(RoomUsage::Living) => w.t("lead-living"),
                _ if bay.is_some() => {
                    let o = bay.map_or([0.0; 2], |o| [o.opening.width, o.opening.height]);
                    w.f("bay-open", json!({ "size": w.size(o[0], o[1]) }))
                }
                Some(RoomUsage::Bathroom | RoomUsage::ShowerRoom)
                    if notice::bounded_by_new_wall(self.p, l, r) =>
                {
                    w.t("lead-new-room")
                }
                Some(RoomUsage::Bathroom | RoomUsage::ShowerRoom) if !sanitary.is_empty() => {
                    told = true;
                    w.sentence(&w.list(&sanitary))
                }
                Some(RoomUsage::Kitchen) if notice::worktop_length(self.p) > 0.0 => w.f(
                    "lead-worktop",
                    json!({ "length": w.m(notice::worktop_length(self.p)) }),
                ),
                _ => w.f("lead-area", json!({ "area": area })),
            }
        };
        let mut body = Vec::new();
        let same = group.len() > 1
            && group
                .windows(2)
                .all(|x| self.facings(l, x[0]) == self.facings(l, x[1]));
        if same {
            let facing = self.facings(l, r);
            if !facing.is_empty() {
                body.push(w.f("rooms-light", json!({ "facings": w.list(&facing) })));
            }
        } else if group.len() > 1 {
            for x in group {
                let facing = self.facings(l, x);
                if !facing.is_empty() {
                    body.push(w.f(
                        "room-light",
                        json!({ "room": w.sentence(&x.name).trim_end_matches('.'), "facings": w.list(&facing) }),
                    ));
                }
            }
        } else {
            let facings = self.facings(l, r);
            if !facings.is_empty() {
                body.push(w.f(
                    "light",
                    json!({ "count": windows.len(), "facings": w.list(&facings) }),
                ));
            }
            let through = windows.iter().enumerate().any(|(i, a)| {
                windows[i + 1..]
                    .iter()
                    .any(|b| a.out[0] * b.out[0] + a.out[1] * b.out[1] < -0.9)
            });
            if through {
                body.push(w.t("through"));
            }
        }
        if group.len() == 1 {
            let next: Vec<String> = notice::neighbours(self.p, l, r)
                .iter()
                .filter_map(|n| l.rooms.iter().find(|x| x.name == *n))
                .map(|x| w.the(x))
                .collect();
            if !next.is_empty() {
                body.push(w.f("neighbours", json!({ "rooms": w.list(&next) })));
            }
            let stair = l
                .stairs
                .iter()
                .any(|s| signed_distance(&r.polygon, s.origin) > -200.0);
            if stair {
                body.push(w.t("stair-here"));
            }
            if r.usage == Some(RoomUsage::Kitchen) {
                let a = notice::appliances(self.p, w);
                if !a.is_empty() {
                    body.push(w.f("equipment", json!({ "items": w.list(&a) })));
                }
            }
            if !sanitary.is_empty() && !told {
                body.push(w.f("equipment", json!({ "items": w.list(&sanitary) })));
            }
        }
        Copy2 {
            lead,
            body: body.join(" "),
        }
    }

    /// Orientations des fenêtres d'une pièce, une fois chacune.
    fn facings(&self, l: &Level, r: &Room) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for o in openings(self.p, l, r).iter().filter(|o| glazed(o)) {
            let t = self.w.compass(self.p, o.out);
            if !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    fn room_facts(&self, l: &Level, r: &Room, group: &[&Room]) -> Vec<Fact> {
        let w = &self.w;
        let mut out = Vec::new();
        if group.len() > 1 {
            for x in group.iter().take(4) {
                let size = cameras::dimensions(x)
                    .map_or(String::new(), |[a, b]| format!(" ({})", w.size(a, b)));
                out.push(Fact::new(format!("{}{size}", x.name), w.m2(self.area(x))));
            }
            return out;
        }
        out.push(Fact::new(w.t("fact-area"), w.m2(self.area(r))));
        if let Some([a, b]) = cameras::dimensions(r) {
            out.push(Fact::new(w.t("fact-dimensions"), w.size(a, b)));
        }
        let (lo, hi) = plancraft_geom::ceiling::height_range(
            &r.polygon,
            r.ceiling.as_ref(),
            plancraft_model::clear_height(l, &self.p.levels),
        );
        let h = if hi - lo > 1.0 {
            w.f("height-range", json!({ "min": w.m(lo), "max": w.m(hi) }))
        } else {
            w.m(hi)
        };
        out.push(Fact::new(w.t("fact-height"), h));
        if r.usage == Some(RoomUsage::Kitchen) && notice::worktop_length(self.p) > 0.0 {
            out.push(Fact::new(
                w.t("fact-worktop"),
                w.m(notice::worktop_length(self.p)),
            ));
        }
        out
    }

    fn room(&mut self, l: &'a Level, r: &'a Room, group: &[&Room]) {
        let title = if group.len() > 1 {
            self.w.t("page-bedrooms")
        } else {
            self.w.heading(r)
        };
        let key = format!("room:{}", r.id);
        let proposed = self.room_copy(l, r, group);
        let c = self.copy(&key, &title, proposed);
        let facts = self.room_facts(l, r, group);
        let mut page = Page::new(WHITE);
        let small = group.len() == 1 && floor(r) < SMALL_ROOM;
        let wide = r.usage == Some(RoomUsage::Living);
        let rect = if small {
            [0.0, 0.0, 128.0, PAGE[1]]
        } else if wide {
            [0.0, 96.0, PAGE[0], 140.0]
        } else {
            [0.0, 0.0, PAGE[0], 157.0]
        };
        let shot = cameras::room_shot(self.p, l, r, rect[2] / rect[3]);
        self.image(&mut page, &key, &title, shot, None, rect, false);
        if small {
            let x = 138.0;
            let room = PAGE[0] - x - 12.0;
            let mut y = page.title([x, 18.0], room, 34.0, INK, &title);
            y = page.para([x, y + 8.0], room, Face::Lead, 16.0, 1.32, INK, &c.lead);
            if !c.body.is_empty() {
                y = page.para([x, y + 5.0], room, Face::Text, 10.5, LEADING, INK, &c.body);
            }
            page.facts([x, (y + 8.0).max(180.0)], room, &facts);
            let mut note = self.w.t("note-images");
            if self.ai(&key) {
                note = format!("{} {note}", self.w.t("note-ai"));
            }
            page.para([x, 270.0], room - 8.0, Face::Text, 7.4, 1.4, GREY, &note);
        } else if wide {
            page.title([MARGIN, 18.0], ROOM, TITLE, INK, &title);
            page.para([MARGIN, 48.0], 84.0, Face::Lead, LEAD, 1.32, INK, &c.lead);
            page.para([110.0, 49.0], 82.0, Face::Text, TEXT, LEADING, INK, &c.body);
            let step = ROOM / facts.len().max(1) as f64;
            for (i, f) in facts.iter().enumerate() {
                let x = MARGIN + step * i as f64;
                page.line([x, 249.0], Align::Left, Face::Text, 9.5, GREY, &f.label);
                page.line([x, 258.0], Align::Left, Face::Display, 20.0, INK, &f.value);
            }
            self.footer(&mut page, "note-images", &[&key]);
        } else {
            self.beside(&mut page, 157.0, &title, &c, &facts);
            self.footer(&mut page, "note-images", &[&key]);
        }
        self.push(Section::Rooms, &title, page);
    }

    // --- Plans -------------------------------------------------------------------------------

    /// Plan meublé dans `frame` : image, étiquettes. Rend l'échelle (mm de papier par mètre), le
    /// rectangle de l'image et la légende des pièces trop petites pour leur étiquette.
    fn draw_plan(
        &mut self,
        page: &mut Page,
        l: &'a Level,
        frame: [f64; 4],
        scale: f64,
    ) -> Option<(f64, [f64; 4], Vec<String>)> {
        let (shot, cover) = cameras::plan_shot(self.p, l)?;
        let [w, h] = [cover[2] - cover[0], cover[3] - cover[1]];
        let k = (frame[2] / w).min(frame[3] / h);
        let rect = [
            frame[0] + (frame[2] - w * k) / 2.0,
            frame[1] + (frame[3] - h * k) / 2.0,
            w * k,
            h * k,
        ];
        let key = format!("plan:{}", l.id);
        let title = self.w.f(
            "plan-of",
            json!({ "level": self.w.low(&self.w.level(self.p, l)) }),
        );
        self.image(
            page,
            &key,
            &title,
            Some(shot),
            Some((l.id, CUT_PLAN)),
            rect,
            true,
        );
        let rooms: Vec<(&Room, String)> = l
            .rooms
            .iter()
            .filter(|r| !r.polygon.is_empty())
            .map(|r| (r, self.w.m2(self.area(r))))
            .collect();
        let mut legend = Vec::new();
        for x in place_labels(&rooms, &obstacles(self.p, l), k, scale) {
            let at = |q: Point| {
                [
                    rect[0] + (q[0] - cover[0]) * k,
                    rect[1] + (cover[3] - q[1]) * k,
                ]
            };
            let c = at(x.center);
            page.items.push(Item::Rect {
                rect: [
                    c[0] - x.size[0] / 2.0,
                    c[1] - x.size[1] / 2.0,
                    x.size[0],
                    x.size[1],
                ],
                radius: if x.number.is_some() {
                    x.size[1] / 2.0
                } else {
                    0.8
                },
                color: [255, 255, 255, 236],
            });
            if let Some(n) = x.number {
                let size = 8.0 * scale.max(0.8);
                page.line(
                    [c[0], c[1] + size * 0.35 / PT_PER_MM],
                    Align::Center,
                    Face::Bold,
                    size,
                    INK,
                    &n.to_string(),
                );
                legend.push(self.w.f(
                    "plan-legend",
                    json!({ "number": n, "room": x.name, "area": x.area }),
                ));
                continue;
            }
            let (big, small) = (12.5 * x.scale, 8.4 * x.scale);
            let top = c[1] - x.size[1] / 2.0;
            page.line(
                [c[0], top + (1.2 * x.scale) + big * 0.82 / PT_PER_MM],
                Align::Center,
                Face::Display,
                big,
                INK,
                &x.name,
            );
            page.line(
                [
                    c[0],
                    top + (1.2 * x.scale) + (big * 1.12 + small * 0.92) / PT_PER_MM,
                ],
                Align::Center,
                Face::Text,
                small,
                INK,
                &x.area,
            );
        }
        Some((k * 1000.0, rect, legend))
    }

    fn north(&self, page: &mut Page, at: Point) {
        let d = plancraft_geom::site::north_direction(self.p.site.north_deg.unwrap_or(0.0));
        // Papier : y vers le bas.
        let q = |along: f64, across: f64| {
            [
                at[0] + d[0] * along - d[1] * across,
                at[1] - d[1] * along - d[0] * across,
            ]
        };
        let [ink, _, _] = page.colors();
        page.items.push(Item::Polygon {
            points: vec![q(4.2, 0.0), q(-3.2, 2.3), q(-1.8, 0.0), q(-3.2, -2.3)],
            color: ink,
        });
        let n = q(-6.4, 0.0);
        page.line(
            [n[0], n[1] + 1.2],
            Align::Center,
            Face::Bold,
            8.0,
            ink,
            &self.w.t("north"),
        );
    }

    /// Échelle graphique de deux mètres ; `m` : mm de papier par mètre.
    fn ruler(&self, page: &mut Page, [x, y]: Point, m: f64) {
        let [ink, grey, _] = page.colors();
        let mut line = |points: Vec<Point>| {
            page.items.push(Item::Line {
                points,
                width: 0.25,
                color: ink,
                dash: None,
            });
        };
        line(vec![
            [x, y],
            [x, y + 2.0],
            [x + 2.0 * m, y + 2.0],
            [x + 2.0 * m, y],
        ]);
        line(vec![[x + m, y + 0.8], [x + m, y + 2.0]]);
        for (i, t) in ["0", "1", "2"].iter().enumerate() {
            let t = if i == 0 {
                (*t).to_owned()
            } else {
                format!("{t}\u{a0}m")
            };
            page.line(
                [x + m * i as f64, y + 5.4],
                if i == 0 { Align::Left } else { Align::Center },
                Face::Text,
                7.4,
                grey,
                &t,
            );
        }
    }

    fn plan(&mut self, l: &'a Level) -> bool {
        let title = self.w.level(self.p, l);
        let mut page = Page::new(WHITE);
        page.title([MARGIN, 18.0], 150.0, TITLE, INK, &title);
        self.north(&mut page, [188.0, 27.0]);
        let Some((m, rect, legend)) = self.draw_plan(&mut page, l, [10.0, 50.0, 190.0, 160.0], 1.0)
        else {
            return false;
        };
        self.ruler(
            &mut page,
            [MARGIN + 2.0, (rect[1] + rect[3]).min(212.0) + 5.0],
            m,
        );
        let mut rows: Vec<Fact> = l
            .rooms
            .iter()
            .filter(|r| self.habitable(r.id).is_none_or(|a| a > 0.0))
            .map(|r| Fact::new(r.name.clone(), self.w.m2(self.area(r))))
            .collect();
        // Trop de pièces pour la page : le plan les nomme déjà.
        if rows.len() > 4 {
            rows.clear();
            rows.push(Fact::new(self.w.t("fact-rooms"), l.rooms.len().to_string()));
        }
        if let Some(a) = self.total(Some(l.id)) {
            rows.push(Fact {
                total: true,
                ..Fact::new(self.w.t("fact-level-habitable"), self.w.m2(a))
            });
        }
        let mut body = Vec::new();
        let names: Vec<String> = l.rooms.iter().map(|r| self.w.low(&r.name)).collect();
        if !names.is_empty() {
            body.push(self.w.f(
                "plan-text",
                json!({ "count": names.len(), "rooms": self.w.list(&names) }),
            ));
        }
        for t in &legend {
            body.push(format!("\n{t}"));
        }
        let key = format!("plan:{}", l.id);
        let c = self.copy(
            &key,
            &title,
            Copy2 {
                lead: body.concat(),
                body: String::new(),
            },
        );
        let y = 230.0;
        let mut top = y + 1.0;
        for part in c.lead.lines().chain(c.body.lines()) {
            top = page.para([MARGIN, top], 80.0, Face::Text, TEXT, LEADING, INK, part) + 1.0;
        }
        page.facts([118.0, y], 74.0, &rows);
        self.footer(&mut page, "note-plan", &[&key]);
        self.push(Section::Plans, &title, page);
        true
    }

    fn open_house(&mut self, levels: &[&'a Level]) {
        let title = self.w.t("page-open");
        for (i, pair) in levels.chunks(2).enumerate() {
            let mut page = Page::new(INK);
            let [ink, grey, _] = page.colors();
            page.title([MARGIN, 18.0], ROOM, TITLE, ink, &title);
            if i == 0 {
                let c = self.copy(
                    "open",
                    &title,
                    Copy2 {
                        lead: self.w.t("open-lead"),
                        body: String::new(),
                    },
                );
                let text = [c.lead, c.body].join(" ");
                page.para(
                    [MARGIN, 38.0],
                    120.0,
                    Face::Text,
                    TEXT,
                    LEADING,
                    grey,
                    &text,
                );
            }
            // Du haut vers le bas, comme la maison.
            let mut keys = Vec::new();
            for (k, l) in pair.iter().rev().enumerate() {
                let y = if pair.len() == 1 {
                    96.0
                } else {
                    52.0 + 114.0 * k as f64
                };
                let name = self.w.level(self.p, l);
                let key = format!("open:{}", l.id);
                let rect = [27.0, y, 165.0, 112.0];
                let shot = cameras::open_shot(self.p, l, rect[2] / rect[3]);
                self.image(
                    &mut page,
                    &key,
                    &name,
                    shot,
                    Some((l.id, CUT_OPEN)),
                    rect,
                    true,
                );
                page.para([MARGIN, y + 8.0], 60.0, Face::Lead, 16.0, 1.2, ink, &name);
                keys.push(key);
            }
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            self.footer(&mut page, "note-furniture", &keys);
            self.push(Section::OpenHouse, &title, page);
        }
    }

    // --- Terrain, notice, énergie, contact ---------------------------------------------------

    fn site(&mut self) {
        let land = self.land();
        let annexes = self.annexes();
        if land.is_none() && annexes.is_empty() {
            return self.miss(Section::Site);
        }
        let title = match (land.is_some(), annexes.is_empty()) {
            (true, true) => self.w.t("page-site"),
            (true, false) => self.w.t("page-site-annexes"),
            _ => self.w.t("page-annexes"),
        };
        let mut page = Page::new(PALE);
        page.title([MARGIN, 18.0], ROOM, TITLE, INK, &title);
        let mut y = 54.0;
        if let Some(a) = land {
            self.parcel(&mut page, [MARGIN, 54.0, 114.0, 128.0]);
            self.north(&mut page, [145.0, 62.0]);
            let mut body = Vec::new();
            if let Some(b) = self.levels().first().and_then(|l| cameras::extent(l)) {
                body.push(self.w.f(
                    "site-house",
                    json!({ "size": self.w.size(b[2] - b[0], b[3] - b[1]) }),
                ));
            }
            let kinds: Vec<String> = [
                (SiteFeatureKind::Water, "network-water"),
                (SiteFeatureKind::Electricity, "network-electricity"),
                (SiteFeatureKind::Gas, "network-gas"),
                (SiteFeatureKind::Sewer, "network-sewer"),
                (SiteFeatureKind::Telecom, "network-telecom"),
            ]
            .iter()
            .filter(|(k, _)| self.p.site.features.iter().any(|f| f.kind == *k))
            .map(|(_, t)| self.w.t(t))
            .collect();
            if !kinds.is_empty() {
                body.push(
                    self.w
                        .f("site-networks", json!({ "networks": self.w.list(&kinds) })),
                );
            }
            let c = self.copy(
                "site",
                &title,
                Copy2 {
                    lead: self.w.f("site-lead", json!({ "area": self.w.m2(a) })),
                    body: body.join(" "),
                },
            );
            let t = page.para([140.0, 74.0], 52.0, Face::Lead, LEAD, 1.32, INK, &c.lead);
            page.para(
                [140.0, t + 4.0],
                52.0,
                Face::Text,
                TEXT,
                LEADING,
                INK,
                &c.body,
            );
            y = 196.0;
        }
        for (i, (l, r)) in annexes.iter().take(2).enumerate() {
            let x = if i == 0 { MARGIN } else { 110.0 };
            let room = 82.0;
            let top = page.title([x, y], room, 28.0, INK, &self.w.heading(r));
            let mut facts = vec![Fact::new(self.w.t("fact-floor"), self.w.m2(floor(r)))];
            if let Some([a, b]) = cameras::dimensions(r) {
                facts.push(Fact::new(self.w.t("fact-dimensions"), self.w.size(a, b)));
            }
            facts.push(Fact::new(
                self.w.t("fact-height"),
                self.w.m(plancraft_model::clear_height(l, &self.p.levels)),
            ));
            if self.report.is_some() {
                let counted = self.habitable(r.id).is_some_and(|a| a > 0.0);
                facts.push(Fact::new(
                    self.w.t("fact-counted"),
                    self.w.t(if counted { "yes" } else { "no" }),
                ));
            }
            page.facts([x, top + 5.0], room, &facts);
        }
        self.footer(&mut page, "note-default", &[]);
        self.push(Section::Site, &title, page);
    }

    /// Schéma de la parcelle dans `frame`.
    fn parcel(&self, page: &mut Page, frame: [f64; 4]) {
        let Some(parcel) = &self.p.site.parcel else {
            return;
        };
        let Some(b) = plancraft_geom::bbox(&parcel.polygon) else {
            return;
        };
        let edge = 11.0;
        let k =
            ((frame[2] - 2.0 * edge) / (b[2] - b[0])).min((frame[3] - 2.0 * edge) / (b[3] - b[1]));
        let at = |q: Point| {
            [
                frame[0] + edge + (q[0] - b[0]) * k,
                frame[1] + edge + (b[3] - q[1]) * k,
            ]
        };
        let ring: Vec<Point> = parcel.polygon.iter().map(|q| at(*q)).collect();
        page.items.push(Item::Polygon {
            points: ring.clone(),
            color: [0xcb, 0xd9, 0xc6, 255],
        });
        let mut closed = ring;
        closed.extend(closed.first().copied());
        page.items.push(Item::Line {
            points: closed,
            width: 0.35,
            color: INK,
            dash: Some([2.4, 1.4]),
        });
        // Longueur des grands côtés, à l'extérieur.
        let ccw = plancraft_geom::signed_area(&parcel.polygon) > 0.0;
        let n = parcel.polygon.len();
        for i in 0..n {
            let (a, c) = (parcel.polygon[i], parcel.polygon[(i + 1) % n]);
            let l = (c[0] - a[0]).hypot(c[1] - a[1]);
            if l * k < 16.0 {
                continue;
            }
            let s = if ccw { 1.0 } else { -1.0 };
            let o = [s * (c[1] - a[1]) / l, -s * (c[0] - a[0]) / l];
            let mid = at([(a[0] + c[0]) / 2.0, (a[1] + c[1]) / 2.0]);
            let gap = 3.4 + 4.0 * o[0].abs();
            page.line(
                [mid[0] + o[0] * gap, mid[1] - o[1] * gap + 1.0],
                Align::Center,
                Face::Text,
                8.0,
                GREY,
                &self.w.m(l),
            );
        }
        let Some(l) = self.levels().into_iter().next() else {
            return;
        };
        let Some(h) = cameras::extent(l) else { return };
        for ring in plancraft_geom::slabs::footprint(&l.walls, &self.p.wall_types) {
            page.items.push(Item::Polygon {
                points: ring.iter().map(|q| at(*q)).collect(),
                color: ACCENT,
            });
        }
        let c = [(h[0] + h[2]) / 2.0, (h[1] + h[3]) / 2.0];
        let m = at(c);
        page.line(
            [m[0], m[1] + 1.6],
            Align::Center,
            Face::Display,
            14.0,
            WHITE,
            &self.w.t("the-house"),
        );
        // Distances aux limites.
        for n in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            let half = if n[0] != 0.0 {
                (h[2] - h[0]) / 2.0
            } else {
                (h[3] - h[1]) / 2.0
            };
            let Some(d) = ray(c, n, &parcel.polygon) else {
                continue;
            };
            if d - half < 300.0 {
                continue;
            }
            let from = at([c[0] + n[0] * half, c[1] + n[1] * half]);
            let to = at([c[0] + n[0] * d, c[1] + n[1] * d]);
            page.items.push(Item::Line {
                points: vec![from, to],
                width: 0.2,
                color: INK,
                dash: None,
            });
            let mid = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
            let text = self.w.m(d - half);
            let w = width(Face::Bold, 8.4, &text) + 2.4;
            page.items.push(Item::Rect {
                rect: [mid[0] - w / 2.0, mid[1] - 2.4, w, 4.8],
                radius: 0.6,
                color: [0xcb, 0xd9, 0xc6, 255],
            });
            page.line(
                [mid[0], mid[1] + 1.1],
                Align::Center,
                Face::Bold,
                8.4,
                INK,
                &text,
            );
        }
        for f in &self.p.site.features {
            let (SiteFeatureKind::Access, Some(q)) = (f.kind, f.points.first()) else {
                continue;
            };
            let q = at(*q);
            page.items.push(Item::Polygon {
                points: vec![[q[0] - 2.0, q[1]], [q[0], q[1] - 3.0], [q[0] + 2.0, q[1]]],
                color: ACCENT,
            });
            // Du côté où il y a le plus de place, sans toucher la cote du milieu.
            page.line(
                [q[0] - 3.2, q[1] - 1.0],
                Align::Right,
                Face::Bold,
                8.4,
                INK,
                &self.w.t("access"),
            );
        }
    }

    fn notice(&mut self) {
        const SIZE: f64 = 10.0;
        const GAP: f64 = 4.6;
        const HEAD: f64 = 14.0;
        const STEP: f64 = SIZE * 1.4 / PT_PER_MM;
        const TEXT_X: f64 = MARGIN + 38.0;
        const TEXT_W: f64 = ROOM - 38.0 - 27.0;
        let lots = notice::notice(self.p, &self.w, self.o.equipment);
        if lots.is_empty() {
            return self.miss(Section::Notice);
        }
        let title = self.w.t("page-notice");
        // Partage équilibré : un lot n'est pas coupé quand deux pages suffisent.
        let row_h = |r: &notice::Row| {
            let text = wrap(Face::Text, SIZE, &r.text, TEXT_W).len();
            text.max(wrap(Face::Bold, SIZE, &r.label, 35.0).len()) as f64 * STEP + GAP
        };
        let heights: Vec<f64> = lots
            .iter()
            .map(|l| HEAD + l.rows.iter().map(row_h).sum::<f64>())
            .collect();
        let all: f64 = heights.iter().sum();
        let (first, next) = (BOTTOM - 56.0, BOTTOM - 15.0);
        let split = (all > first && all <= first + next)
            .then(|| {
                (1..lots.len())
                    .map(|i| (i, heights[..i].iter().sum::<f64>()))
                    .filter(|(_, h)| *h <= first && all - h <= next)
                    .min_by(|a, b| {
                        let gap = |h: f64| (h + 41.0 - (all - h)).abs();
                        gap(a.1).total_cmp(&gap(b.1))
                    })
                    .map(|x| x.0)
            })
            .flatten();
        let mut pages = Vec::new();
        let mut page = Page::new(WHITE);
        let mut y = page.title([MARGIN, 18.0], ROOM, TITLE, INK, &title);
        y = page.para(
            [MARGIN, y + 3.0],
            150.0,
            Face::Text,
            TEXT,
            1.45,
            INK,
            &self.w.t("notice-legend"),
        ) + 1.0;
        for (n, lot) in lots.iter().enumerate() {
            for (i, r) in lot.rows.iter().enumerate() {
                let text = wrap(Face::Text, SIZE, &r.text, TEXT_W);
                let label = wrap(Face::Bold, SIZE, &r.label, 35.0);
                let h = row_h(r);
                let head = if i == 0 { HEAD } else { 0.0 };
                if y + head + h > BOTTOM || (i == 0 && split == Some(n)) {
                    pages.push(std::mem::replace(&mut page, Page::new(WHITE)));
                    y = 15.0;
                }
                if i == 0 {
                    y += 6.0;
                    page.line(
                        [MARGIN, y + 5.0],
                        Align::Left,
                        Face::Display,
                        17.0,
                        ACCENT,
                        &lot.title,
                    );
                    y += 8.0;
                }
                page.items.push(Item::Line {
                    points: vec![[MARGIN, y], [MARGIN + ROOM, y]],
                    width: 0.18,
                    color: super::page::RULE,
                    dash: None,
                });
                let base = y + 5.4;
                for (k, l) in label.iter().enumerate() {
                    let b = base + k as f64 * STEP;
                    page.line([MARGIN, b], Align::Left, Face::Bold, SIZE, INK, l);
                }
                for (k, l) in text.iter().enumerate() {
                    let b = base + k as f64 * STEP;
                    page.line([TEXT_X, b], Align::Left, Face::Text, SIZE, INK, l);
                }
                let (key, face, color) = match r.state {
                    State::Kept => ("state-kept", Face::Text, GREY),
                    State::New => ("state-new", Face::Bold, ACCENT),
                    State::Both => ("state-both", Face::Bold, ACCENT),
                    State::Unknown => ("state-unknown", Face::Text, GREY),
                };
                page.line(
                    [MARGIN + ROOM, base],
                    Align::Right,
                    face,
                    SIZE,
                    color,
                    &self.w.t(key),
                );
                y += h;
            }
        }
        pages.push(page);
        for mut page in pages {
            self.footer(&mut page, "note-notice", &[]);
            self.push(Section::Notice, &title, page);
        }
    }

    /// DPE rattaché le plus récent : lettre lue dans son résultat, texte, dates, statut.
    fn dpe(&mut self) -> Option<(Option<EnergyClass>, String, String, Option<String>)> {
        let today = self.ws.now().0[..10].to_owned();
        let list =
            plancraft_commands::diagnostic::list(self.p, self.ws.referential(), &today, None);
        let d = list
            .diagnostics
            .into_iter()
            .filter(|d| d.kind == DiagnosticKind::Dpe)
            .max_by(|a, b| a.date.cmp(&b.date))?;
        if d.status == Status::Expired {
            self.out.warnings.push(DossierWarning {
                code: "diagnostic_expired".into(),
                rule_id: d.rule_id.clone(),
                detail: Some(d.kind.as_str().to_owned()),
            });
        }
        let result = d.result.unwrap_or_default();
        Some((class_of(&result), result, d.date, d.valid_until))
    }

    /// Titre, phrase et classe de la page Énergie.
    fn energy_copy(&mut self) -> (Option<EnergyClass>, String, String, String) {
        let w = self.w.clone();
        if let Some((class, result, date, until)) = self.dpe() {
            let lead = match class {
                Some(c) => w.f("energy-official", json!({ "class": letter(c).to_string() })),
                None if result.is_empty() => w.t("energy-official-plain"),
                None => w.f("energy-official-text", json!({ "result": result })),
            };
            let until = until.map_or_else(|| w.t("energy-no-term"), |u| w.date(&u));
            let body = w.f(
                "energy-dates",
                json!({ "date": w.date(&date), "until": until }),
            );
            return (class, lead, w.t("energy-official-title"), body);
        }
        match self.o.energy_target {
            Some(c) => (
                Some(c),
                w.f("energy-target", json!({ "class": letter(c).to_string() })),
                w.t("energy-not-diagnosis"),
                w.t("energy-target-note"),
            ),
            None => (
                None,
                w.t("energy-none"),
                w.t("energy-none-title"),
                w.t("energy-none-note"),
            ),
        }
    }

    fn energy(&mut self) {
        let title = self.w.t("page-energy");
        let (class, lead, head, body) = self.energy_copy();
        let mut page = Page::new(WHITE);
        page.title([MARGIN, 18.0], ROOM, TITLE, INK, &title);
        page.para([MARGIN, 46.0], 150.0, Face::Lead, LEAD, 1.32, INK, &lead);
        let (x, y) = if class.is_some() {
            (140.0, 70.0)
        } else {
            (MARGIN, 72.0)
        };
        if let Some(c) = class {
            scale(&mut page, [MARGIN, 70.0], c);
        }
        let room = if class.is_some() { 52.0 } else { 120.0 };
        let t = page.para([x, y], room, Face::Bold, TEXT, 1.4, INK, &head) + 1.2;
        page.para([x, t], room, Face::Text, TEXT, LEADING, INK, &body);
        let top = if class.is_some() { 170.0 } else { 120.0 };
        page.title([MARGIN, top], ROOM, 24.0, INK, &self.w.t("ask-title"));
        for (i, k) in ["energy", "works", "land", "budget"].iter().enumerate() {
            let x = if i < 2 { MARGIN } else { 110.0 };
            let y = top + 17.0 + if i % 2 == 0 { 0.0 } else { 32.0 };
            let t = page.para(
                [x, y],
                82.0,
                Face::Bold,
                TEXT,
                1.4,
                INK,
                &self.w.t(&format!("ask-{k}")),
            );
            page.para(
                [x, t + 1.0],
                82.0,
                Face::Text,
                TEXT,
                LEADING,
                INK,
                &self.w.t(&format!("ask-{k}-text")),
            );
        }
        self.footer(&mut page, "note-default", &[]);
        self.push(Section::Energy, &title, page);
    }

    fn contact_facts(&self) -> Vec<Fact> {
        let c = &self.o.contact;
        [
            (&c.name, "contact-name"),
            (&c.phone, "contact-phone"),
            (&c.email, "contact-email"),
        ]
        .into_iter()
        .filter_map(|(v, k)| {
            let v = v.as_ref().filter(|v| !v.trim().is_empty())?;
            Some(Fact::new(self.w.t(k), v.trim()))
        })
        .collect()
    }

    /// Règle de la surface, date, caractère non contractuel.
    fn legal(&self) -> String {
        let mut out = Vec::new();
        let method = self.report.as_ref().and_then(|r| r.method.as_ref());
        if let Some(m) = method.filter(|_| self.total(None).is_some()) {
            out.push(
                self.w
                    .f("legal-surface", json!({ "reference": m.reference })),
            );
        }
        let date = self.w.date(&self.ws.now().0[..10]);
        out.push(self.w.f("legal-date", json!({ "date": date })));
        out.push(self.w.t("note-default"));
        out.join(" ")
    }

    fn note_lines(page: &mut Page, y: f64, step: f64, count: usize) {
        let [_, _, rule] = page.colors();
        for i in 1..=count {
            let y = y + step * i as f64;
            page.items.push(Item::Line {
                points: vec![[MARGIN, y], [MARGIN + ROOM, y]],
                width: 0.14,
                color: rule,
                dash: None,
            });
        }
    }

    fn contact(&mut self) {
        let title = self.w.t("page-notes");
        let mut page = Page::new(INK);
        let [ink, grey, _] = page.colors();
        page.title([MARGIN, 18.0], ROOM, TITLE, ink, &title);
        let facts = self.contact_facts();
        Self::note_lines(
            &mut page,
            48.0,
            10.5,
            if facts.is_empty() { 19 } else { 14 },
        );
        if !facts.is_empty() {
            page.title([MARGIN, 212.0], 80.0, 24.0, ink, &self.w.t("contact-title"));
            page.facts([108.0, 212.0], 84.0, &facts);
        }
        page.para(
            [MARGIN, 262.0],
            ROOM,
            Face::Text,
            8.0,
            1.45,
            grey,
            &self.legal(),
        );
        self.push(Section::Contact, &title, page);
    }

    // --- Version courte ----------------------------------------------------------------------

    fn short(&mut self) {
        if self.wants(Section::Cover) {
            self.cover();
        }
        if self.wants(Section::Welcome) || self.wants(Section::Rooms) {
            self.short_rooms();
        }
        if self.wants(Section::Plans)
            || self.wants(Section::OpenHouse)
            || self.wants(Section::Notice)
        {
            self.short_plans();
        }
        if self.wants(Section::Energy)
            || self.wants(Section::Contact)
            || self.wants(Section::Outside)
        {
            self.short_end();
        }
        if self.wants(Section::Site) && self.land().is_none() && self.annexes().is_empty() {
            self.miss(Section::Site);
        }
    }

    fn short_rooms(&mut self) {
        let title = self.w.t("page-short");
        let mut rooms: Vec<(&Level, &Room)> = self
            .levels()
            .into_iter()
            .flat_map(|l| l.rooms.iter().map(move |r| (l, r)))
            .filter(|(_, r)| main_room(r))
            .collect();
        rooms.sort_by_key(|(_, r)| rank(r));
        // Une image par usage : séjour, cuisine, une chambre.
        let mut seen: Vec<Option<RoomUsage>> = Vec::new();
        rooms.retain(|(_, r)| {
            let new = r.usage.is_none() || !seen.contains(&r.usage);
            seen.push(r.usage);
            new && floor(r) >= SMALL_ROOM
        });
        let mut body = self.presentation();
        if let Some(a) = self.land() {
            body.push(self.w.f("outside-land", json!({ "area": self.w.m2(a) })));
        }
        for (_, r) in self.annexes().iter().take(2) {
            body.push(self.w.f(
                "short-annex",
                json!({ "room": r.name, "area": self.w.m2(floor(r)) }),
            ));
        }
        let c = self.copy(
            "welcome",
            &title,
            Copy2 {
                lead: body.join(" "),
                body: String::new(),
            },
        );
        // Deux colonnes de même hauteur.
        let text = [c.lead, c.body].join(" ");
        let lines = wrap(Face::Text, TEXT, text.trim(), 82.0);
        let half = lines.len().div_ceil(2);
        let mut page = Page::new(WHITE);
        let mut keys = Vec::new();
        let images = self.wants(Section::Rooms);
        if images && rooms.is_empty() {
            self.miss(Section::Rooms);
        }
        // La grande image prend la hauteur que le texte laisse.
        let step = TEXT * LEADING / PT_PER_MM;
        let hero = (170.0 - half as f64 * step).clamp(96.0, 140.0);
        let mut y = 18.0;
        if images {
            let two = rooms.len() > 2;
            for (i, (l, r)) in rooms.iter().take(3).enumerate() {
                let rect = match (i, two) {
                    (0, _) => [0.0, 0.0, PAGE[0], hero],
                    (1, true) => [0.0, 202.0, 104.0, 82.0],
                    (1, false) => [0.0, 202.0, PAGE[0], 82.0],
                    _ => [106.0, 202.0, 104.0, 82.0],
                };
                let key = format!("room:{}", r.id);
                let shot = cameras::room_shot(self.p, l, r, rect[2] / rect[3]);
                self.image(&mut page, &key, &r.name, shot, None, rect, false);
                keys.push(key);
                y = hero + 10.0;
            }
        }
        y = page.title([MARGIN, y], ROOM, 36.0, INK, &title) + 5.0;
        for (i, part) in lines.chunks(half.max(1)).enumerate() {
            let x = if i == 0 { MARGIN } else { 110.0 };
            for (k, l) in part.iter().enumerate() {
                let b = y + 4.6 + k as f64 * step;
                page.line([x, b], Align::Left, Face::Text, TEXT, INK, l);
            }
        }
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        self.footer(&mut page, "note-images", &keys);
        self.push(Section::Rooms, &title, page);
    }

    fn short_plans(&mut self) {
        let title = self.w.t("page-plans");
        let levels = self.levels();
        if levels.is_empty() {
            self.miss(Section::Plans);
        }
        let mut page = Page::new(WHITE);
        page.title([MARGIN, 13.0], ROOM, 36.0, INK, &title);
        self.north(&mut page, [190.0, 21.0]);
        let mut keys = Vec::new();
        let n = levels.len().clamp(1, 3);
        let rows = levels.len().div_ceil(n).max(1);
        let cell = [
            186.0 / n as f64,
            (if rows == 1 { 76.0 } else { 152.0 / rows as f64 }),
        ];
        let mut ruler = None;
        let mut legends = Vec::new();
        if self.wants(Section::Plans) {
            for (i, l) in levels.iter().enumerate() {
                let x = 12.0 + cell[0] * (i % n) as f64;
                let y = 36.0 + cell[1] * (i / n) as f64;
                let frame = [x + 1.0, y, cell[0] - 2.0, cell[1] - 8.0];
                if let Some((m, rect, legend)) = self.draw_plan(&mut page, l, frame, 0.72) {
                    ruler.get_or_insert((m, rect[0]));
                    legends.extend(legend);
                }
                let name = self.w.level(self.p, l);
                let t = match self.total(Some(l.id)) {
                    Some(a) => self.w.f(
                        "short-level",
                        json!({ "level": name, "area": self.w.m2(a) }),
                    ),
                    None => name,
                };
                page.line(
                    [x + 4.0, y + cell[1] - 2.0],
                    Align::Left,
                    Face::Bold,
                    9.0,
                    INK,
                    &t,
                );
                keys.push(format!("plan:{}", l.id));
            }
        }
        if self.wants(Section::OpenHouse) && rows == 1 {
            for (i, l) in levels.iter().enumerate() {
                let rect = [12.0 + cell[0] * i as f64, 121.0, cell[0], 70.0];
                let key = format!("open:{}", l.id);
                let name = self.w.level(self.p, l);
                let shot = cameras::open_shot(self.p, l, rect[2] / rect[3]);
                self.image(
                    &mut page,
                    &key,
                    &name,
                    shot,
                    Some((l.id, CUT_OPEN)),
                    rect,
                    true,
                );
                keys.push(key);
            }
        }
        if let Some((m, _)) = ruler {
            self.ruler(&mut page, [MARGIN, 193.0], m);
        }
        let mut y = 203.0;
        if !legends.is_empty() {
            y = page.para(
                [MARGIN, y],
                ROOM,
                Face::Text,
                8.0,
                1.4,
                GREY,
                &legends.join("   "),
            ) + 4.0;
        }
        if self.wants(Section::Notice) {
            let text = self.works().map(|(_, new)| new);
            let (head, text) = match text {
                Some(t) => ("short-works", t),
                None => ("short-build", self.build()),
            };
            let t = page.title([MARGIN, y], 82.0, 22.0, INK, &self.w.t(head)) + 3.0;
            page.para([MARGIN, t], 82.0, Face::Text, 10.0, 1.5, INK, &text);
        }
        // Lignes qui tiennent au-dessus du pied de page ; la couverture porte déjà la cave et
        // le terrain, premiers retirés.
        let fit = ((PAGE[1] - 14.0 - y) / 10.4).floor().max(1.0) as usize;
        let facts = self.surface_facts(fit - 1);
        page.facts([112.0, y], 80.0, facts.get(..fit).unwrap_or(&facts));
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        self.footer(&mut page, "note-plan", &keys);
        self.push(Section::Plans, &title, page);
    }

    /// Construction en une phrase : murs et toiture.
    fn build(&self) -> String {
        notice::notice(self.p, &self.w, self.o.equipment)
            .first()
            .map(|l| {
                l.rows
                    .iter()
                    .filter(|r| r.state != State::Unknown)
                    .take(4)
                    .map(|r| {
                        self.w
                            .f("label-text", json!({ "label": r.label, "text": r.text }))
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    }

    fn short_end(&mut self) {
        let title = self.w.t("page-energy");
        let mut page = Page::new(INK);
        let [ink, grey, _] = page.colors();
        let mut y = 18.0;
        let mut keys = Vec::new();
        if self.wants(Section::Outside) {
            match self.garden_side() {
                Some(f) => {
                    let facing = self.w.compass(self.p, f.normal);
                    let name = self.w.f("page-outside", json!({ "facing": facing }));
                    let shot = cameras::facade_shot(self.p, &f, PAGE[0] / 140.0);
                    self.image(
                        &mut page,
                        "outside",
                        &name,
                        shot,
                        None,
                        [0.0, 0.0, PAGE[0], 140.0],
                        false,
                    );
                    keys.push("outside");
                    y = 153.0;
                }
                None => self.miss(Section::Outside),
            }
        }
        let mut bottom = y;
        if self.wants(Section::Energy) {
            let (class, lead, head, body) = self.energy_copy();
            page.title([MARGIN, y], 82.0, 28.0, ink, &title);
            let mut t = y + 16.0;
            if let Some(c) = class {
                small_scale(&mut page, [MARGIN, t], c);
                t += 11.0;
            }
            t = page.para([MARGIN, t], 82.0, Face::Bold, TEXT, 1.45, ink, &lead);
            let text = format!("{} {body}", self.w.sentence(&head));
            bottom = page.para([MARGIN, t + 1.0], 82.0, Face::Text, 10.0, 1.5, ink, &text);
        }
        if self.wants(Section::Contact) {
            let facts = self.contact_facts();
            if !facts.is_empty() {
                bottom = bottom.max(page.facts([112.0, y + 1.0], 80.0, &facts));
            }
            let top = (bottom + 6.0).max(206.0);
            page.line(
                [MARGIN, top + 4.0],
                Align::Left,
                Face::Bold,
                TEXT,
                ink,
                &self.w.t("page-notes"),
            );
            let count = ((264.0 - top - 4.0) / 9.5).floor().max(0.0) as usize;
            Self::note_lines(&mut page, top + 4.0, 9.5, count);
        }
        let mut legal = self.legal();
        if !keys.is_empty() {
            legal = format!("{} {legal}", self.w.t("note-images"));
        }
        if self.ai("outside") {
            legal = format!("{} {legal}", self.w.t("note-ai"));
        }
        page.para(
            [MARGIN, 270.0],
            ROOM - 10.0,
            Face::Text,
            7.6,
            1.45,
            grey,
            &legal,
        );
        self.push(Section::Contact, &title, page);
    }
}

fn letter(c: EnergyClass) -> char {
    CLASSES.iter().find(|x| x.0 == c).map_or(' ', |x| x.1)
}

/// Lettre d'un résultat de DPE : un mot d'une seule lettre, de A à G (« D », « classe D »).
fn class_of(result: &str) -> Option<EnergyClass> {
    result
        .split(|c: char| !c.is_alphanumeric())
        .find_map(|w| CLASSES.iter().find(|x| w.len() == 1 && w.starts_with(x.1)))
        .map(|x| x.0)
}

/// Échelle de A à G, classe `on` agrandie.
fn scale(page: &mut Page, [x, mut y]: Point, on: EnergyClass) {
    for (i, (c, l, color)) in CLASSES.iter().enumerate() {
        let big = *c == on;
        let h = if big { 15.0 } else { 8.6 };
        let w = 44.0 + 11.0 * i as f64;
        page.items.push(Item::Polygon {
            points: vec![
                [x, y],
                [x + w - 4.0, y],
                [x + w, y + h / 2.0],
                [x + w - 4.0, y + h],
                [x, y + h],
            ],
            color: *color,
        });
        let (face, size) = if big {
            (Face::Display, 30.0)
        } else {
            (Face::Bold, 11.0)
        };
        page.line(
            [x + 4.0, y + h / 2.0 + size * 0.34 / PT_PER_MM],
            Align::Left,
            face,
            size,
            // Fond clair des classes C à E : texte sombre pour rester lisible.
            if (2..5).contains(&i) { INK } else { WHITE },
            &l.to_string(),
        );
        y += h + 1.1;
    }
}

/// Sept cases sur une ligne, classe `on` agrandie.
fn small_scale(page: &mut Page, [mut x, y]: Point, on: EnergyClass) {
    for (i, (c, l, color)) in CLASSES.iter().enumerate() {
        let big = *c == on;
        let s = if big { 9.0 } else { 6.4 };
        page.items.push(Item::Rect {
            rect: [x, y + (9.0 - s) / 2.0, s * 1.15, s],
            radius: 0.8,
            color: *color,
        });
        let size = if big { 17.0 } else { 9.0 };
        page.line(
            [x + s * 0.575, y + 4.5 + size * 0.34 / PT_PER_MM],
            Align::Center,
            Face::Bold,
            size,
            if (2..5).contains(&i) { INK } else { WHITE },
            &l.to_string(),
        );
        x += s * 1.15 + 1.2;
    }
}

/// Distance de `c` au contour dans la direction `n`.
fn ray(c: Point, n: Point, ring: &[Point]) -> Option<f64> {
    (0..ring.len())
        .filter_map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let e = [b[0] - a[0], b[1] - a[1]];
            let det = e[0] * n[1] - e[1] * n[0];
            if det.abs() < 1e-9 {
                return None;
            }
            let v = [a[0] - c[0], a[1] - c[1]];
            let t = (e[0] * v[1] - e[1] * v[0]) / det;
            let u = (n[0] * v[1] - n[1] * v[0]) / det;
            (t > 0.0 && (0.0..=1.0).contains(&u)).then_some(t)
        })
        .min_by(f64::total_cmp)
}

// --- Étiquettes des plans ----------------------------------------------------------------------

/// Étiquette posée sur un plan.
#[derive(Debug, Clone)]
pub struct Label {
    pub room: ProjectId,
    pub name: String,
    pub area: String,
    /// Centre dans le repère du niveau, en mm.
    pub center: Point,
    /// Taille sur le papier, en mm.
    pub size: [f64; 2],
    /// Réduction du texte.
    pub scale: f64,
    /// Pastille numérotée d'une pièce trop petite, expliquée en légende.
    pub number: Option<usize>,
}

/// Place les étiquettes (REQ-08) : dans leur pièce, sans recouvrir d'équipement ; `k` : mm de
/// papier par mm du projet. Une étiquette qui ne tient pas est réduite, puis remplacée par une
/// pastille.
pub fn place_labels(
    rooms: &[(&Room, String)],
    things: &[Obstacle],
    k: f64,
    scale: f64,
) -> Vec<Label> {
    // Un tapis peut passer sous une étiquette ; ce qui est au-dessus de la coupe ne se voit pas.
    let things: Vec<[f64; 4]> = things
        .iter()
        .filter(|o| o.high > 60.0 && o.low < CUT_PLAN)
        .filter_map(|o| plancraft_geom::bbox(&o.ring))
        .collect();
    let mut out: Vec<Label> = Vec::new();
    let mut numbers = 0;
    for (r, area) in rooms {
        let make = |center: Point, size: [f64; 2], scale: f64, number: Option<usize>| Label {
            room: r.id,
            name: r.name.clone(),
            area: area.clone(),
            center,
            size,
            scale,
            number,
        };
        let found = [1.0, 0.85, 0.72, 0.6].iter().find_map(|s| {
            let s = s * scale;
            if s < 0.5 {
                return None;
            }
            let w = width(Face::Display, 12.5 * s, &r.name).max(width(Face::Text, 8.4 * s, area));
            let size = [
                w + 5.2 * s,
                (12.5 * 1.1 + 8.4 * 1.25) * s / PT_PER_MM + 2.4 * s,
            ];
            Some(make(free_spot(r, &things, size, k)?, size, s, None))
        });
        let label = found.or_else(|| {
            numbers += 1;
            let d = 5.0 * scale.max(0.8);
            let center = [1.0, 0.8, 0.6]
                .iter()
                .find_map(|s| free_spot(r, &things, [d * s, d * s], k))
                .or_else(|| plancraft_commands::room_label::auto_point(&r.polygon))?;
            Some(make(center, [d, d], 1.0, Some(numbers)))
        });
        out.extend(label);
    }
    out
}

/// Meilleure place d'un rectangle de `size` mm de papier dans la pièce, loin de tout.
fn free_spot(r: &Room, things: &[[f64; 4]], size: [f64; 2], k: f64) -> Option<Point> {
    let [x0, y0, x1, y1] = plancraft_geom::bbox(r.polygon.first()?)?;
    let half = [size[0] / k / 2.0, size[1] / k / 2.0];
    let pole = plancraft_commands::room_label::point(r)?;
    let step = 100.0;
    let mut best: Option<(f64, Point)> = None;
    let mut y = y0 + half[1];
    while y <= y1 - half[1] {
        let mut x = x0 + half[0];
        while x <= x1 - half[0] {
            let edge = [-1.0, 0.0, 1.0]
                .iter()
                .flat_map(|i| [-1.0, 0.0, 1.0].map(|j| [x + i * half[0], y + j * half[1]]))
                .map(|q| signed_distance(&r.polygon, q))
                .fold(f64::MAX, f64::min);
            let gap = things
                .iter()
                .map(|b| {
                    let dx = (b[0] - x - half[0]).max(x - half[0] - b[2]);
                    let dy = (b[1] - y - half[1]).max(y - half[1] - b[3]);
                    dx.max(dy)
                })
                .fold(f64::MAX, f64::min);
            if edge > 30.0 && gap > 30.0 {
                let score = edge.min(gap).min(500.0) - 0.12 * (x - pole[0]).hypot(y - pole[1]);
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, [x, y]));
                }
            }
            x += step;
        }
        y += step;
    }
    best.map(|b| b.1)
}
