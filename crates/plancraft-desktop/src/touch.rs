//! Tablette (S14.15) : stylet et doigts sur la vue, éventail d'outils dans un coin.
//!
//! L'hôte passe chaque contact ([`Desktop::contact`]) ; l'arbitrage est ici, le même au bureau et
//! dans le navigateur. Un trait dessine : il pose un point à son départ et un autre à son arrivée.
//! Le stylet dessine toujours ; un doigt dessine tant qu'aucun stylet n'a été vu, ensuite il
//! déplace la vue. Deux doigts déplacent et zooment. La paume est ignorée. Un contact tremble :
//! tant qu'il reste à moins de [`STROKE_PX`] de son départ, c'est un toucher.
//!
//! L'éventail remplace le rail : les métiers, puis les outils du métier touché, en arcs autour
//! d'une pastille. Il se dessine avec la vue, qui le recouvrirait sinon (ADR 0001).

use plancraft_commands::theme::{self, Resolved};
use plancraft_commands::tools::{trade_icon, Gesture, TRADES};
use plancraft_commands::ui_layout::{self, Corner, Form};
use plancraft_render::tools::ToolEvent;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::selection::Press;
use crate::{annotate, gesture, i18n, palette, Desktop, Pointer, Tool, UiError};

/// Largeur de contact d'une paume, en mm (hypothèse de la story, à ajuster sur matériel réel).
const PALM_MM: f64 = 20.0;
/// Déplacement au-delà duquel un contact est un trait et non un toucher, en pixels d'interface.
const STROKE_PX: f64 = 8.0;
/// Distance à laquelle un contact saisit une poignée, en pixels d'interface : cible de 44 px.
const GRAB_PX: f64 = 22.0;
/// Écart admis entre un objet et le toucher qui le vise, en pixels d'interface.
const FINGER_PX: f64 = 14.0;
const PEN_PX: f64 = 6.0;
/// Demi-largeur et hauteur d'un nom sous sa pastille, en pixels d'interface.
const LABEL_HALF: f64 = 40.0;
const LABEL_H: f64 = 28.0;

/// Rayon d'une pastille et de sa cible, en pixels d'interface : 48 px de côté.
const ITEM_R: f64 = 24.0;
const HUB_R: f64 = 28.0;
/// Centre de la pastille de coin, depuis les deux bords.
const HUB_INSET: f64 = 52.0;
/// Écart entre deux pastilles d'un arc, nom compris, et entre deux arcs.
const ITEM_STEP: f64 = 66.0;
const ARC_STEP: f64 = 76.0;
const FIRST_ARC: f64 = 110.0;
/// Écart sans les noms, quand la vue est trop petite.
const TIGHT_STEP: f64 = 52.0;
/// Longueur d'une ligne du nom, en caractères.
const LABEL_CHARS: usize = 12;

/// Ce qui touche l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactKind {
    Pen,
    Finger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// Contact sur la vue, position en pixels de la vue.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub id: u64,
    pub kind: ContactKind,
    pub phase: ContactPhase,
    pub at: [f64; 2],
    /// Largeur du contact, si l'appareil la donne.
    #[serde(default)]
    pub width_mm: Option<f64>,
    /// Premier contact de sa sorte posé : aucun autre doigt ne touche plus l'écran.
    #[serde(default)]
    pub primary: bool,
}

/// Geste en cours.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Mode {
    #[default]
    Idle,
    /// Comme la souris : sélection, poignées, éventail. `started` : le contact a bougé.
    Mouse {
        id: u64,
        from: [f64; 2],
        started: bool,
    },
    /// Trait de l'outil actif. `started` : le contact a bougé ; `chain` : le trait a commencé son
    /// propre tracé, qu'il finit en se levant.
    Stroke {
        id: u64,
        from: [f64; 2],
        started: bool,
        chain: bool,
    },
    /// Un doigt déplace la vue.
    Pan {
        id: u64,
        from: [f64; 2],
        last: [f64; 2],
        moved: bool,
    },
    /// Deux doigts : déplacement et zoom.
    Pinch,
    /// Geste fini, un doigt reste posé.
    Wait,
}

/// État tactile de l'application.
#[derive(Debug, Default)]
pub struct Touch {
    pen_seen: bool,
    /// Stylet posé, même quand son geste est fini : la main qui le tient reste ignorée.
    pen: Option<u64>,
    mode: Mode,
    fingers: Vec<(u64, [f64; 2])>,
    fan: Option<Fan>,
    /// Pixels de la vue par pixel d'interface ; 0 : pas donné, donc 1.
    scale: f64,
    /// Contact en cours de traitement, ou appui long dont le menu va s'ouvrir.
    aim: Option<ContactKind>,
}

impl Touch {
    /// Écart admis autour du point visé, en pixels de la vue ; 0 à la souris.
    pub(crate) fn reach(&self) -> f64 {
        self.scale()
            * match self.aim {
                Some(ContactKind::Finger) => FINGER_PX,
                Some(ContactKind::Pen) => PEN_PX,
                None => 0.0,
            }
    }

    /// Le menu de l'appui long est ouvert : la suite se vise à la souris.
    pub(crate) fn aimed(&mut self) {
        self.aim = None;
    }

    pub(crate) fn scale(&self) -> f64 {
        if self.scale > 0.0 {
            self.scale
        } else {
            1.0
        }
    }
}

/// Éventail déployé.
#[derive(Debug, Clone, PartialEq)]
enum Fan {
    Trades,
    Tools(&'static str),
    /// Choix du coin, après un appui long.
    Corners,
}

/// Cible de l'éventail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum FanTarget {
    /// Pastille de coin : ouvre, revient aux métiers ou referme.
    Hub,
    Trade(String),
    Tool(String),
    Corner(Corner),
    /// Ailleurs, éventail ouvert : le referme.
    Outside,
}

/// Pastille de l'éventail, en pixels de la vue.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FanItem {
    pub target: FanTarget,
    /// Icône du manifeste.
    pub icon: String,
    /// Nom traduit, en une ou deux lignes.
    pub label: Vec<String>,
    pub at: [f64; 2],
    pub r: f64,
    pub rgba: [u8; 4],
    /// Outil ou métier en cours.
    pub active: bool,
    pub enabled: bool,
}

/// Contact trop large pour un doigt.
fn palm(c: &Contact) -> bool {
    c.kind == ContactKind::Finger && c.width_mm.is_some_and(|w| w > PALM_MM)
}

/// Coupe un nom en deux lignes au plus, entre deux mots.
fn wrap(name: &str) -> Vec<String> {
    let length = |s: &str| s.chars().count();
    if length(name) <= LABEL_CHARS {
        return vec![name.to_owned()];
    }
    // Coupé à l'espace qui donne les deux lignes les plus courtes.
    name.match_indices(' ')
        .map(|(i, _)| (&name[..i], &name[i + 1..]))
        .min_by_key(|(a, b)| length(a).max(length(b)))
        .map(|(a, b)| vec![a.to_owned(), b.to_owned()])
        .unwrap_or_else(|| vec![name.to_owned()])
}

/// Place pour les pastilles, en pixels d'interface.
#[derive(Debug, Clone, Copy)]
struct Room {
    /// Place depuis la pastille de coin, en largeur et en hauteur.
    size: [f64; 2],
    /// Coin du haut : les arcs se lisent dans l'autre sens.
    top: bool,
    /// Écart entre deux pastilles d'un arc et entre deux arcs.
    step: [f64; 2],
}

impl Room {
    /// Répartit `n` pastilles en arcs à partir du rayon `first`, dans la partie du quart de
    /// cercle que la vue montre, de haut en bas. Positions depuis la pastille de coin (`x` et `y`
    /// s'éloignent des bords) et dernier rayon ; rien si elles ne tiennent pas.
    fn arcs(&self, n: usize, first: f64) -> Option<(Vec<[f64; 2]>, f64)> {
        let [w, h] = self.size;
        let (mut out, mut radius) = (Vec::with_capacity(n), first);
        loop {
            // Angles depuis l'horizontale.
            let (low, high) = ((w / radius).min(1.0).acos(), (h / radius).min(1.0).asin());
            if high < low {
                return None;
            }
            let span = high - low;
            let fits = (radius * span / self.step[0] + 1e-9).floor() as usize + 1;
            let take = fits.min(n - out.len());
            out.extend((0..take).map(|i| {
                let t = if take > 1 {
                    i as f64 / (take - 1) as f64
                } else {
                    0.5
                };
                let a = low + span * if self.top { t } else { 1.0 - t };
                [radius * a.cos(), radius * a.sin()]
            }));
            if out.len() == n {
                return Some((out, radius));
            }
            radius += self.step[1];
        }
    }
}

/// Rayon de l'arc qui loge `n` pastilles.
fn radius_for(n: usize) -> f64 {
    (n.saturating_sub(1) as f64 * ITEM_STEP / std::f64::consts::FRAC_PI_2).max(FIRST_ARC)
}

impl Desktop {
    /// Écran de l'hôte : forme de l'interface et pixels de la vue par pixel d'interface.
    pub fn set_screen(&mut self, form: Form, scale: f64) {
        self.touch.scale = scale;
        self.ws().ui_form = form;
        if form == Form::Desktop {
            self.touch.fan = None;
        }
    }

    /// Un stylet a été vu depuis l'ouverture de l'application.
    pub fn pen_seen(&self) -> bool {
        self.touch.pen_seen
    }

    /// Contact d'un stylet ou d'un doigt (REQ-03 à REQ-06, REQ-08).
    pub fn contact(&mut self, c: Contact) -> Result<(), UiError> {
        self.touch.aim = Some(c.kind);
        let r = self.route_contact(c);
        self.touch.aim = None;
        r
    }

    fn route_contact(&mut self, c: Contact) -> Result<(), UiError> {
        let c = Contact {
            phase: self.contact_phase(&c),
            ..c
        };
        if c.phase == ContactPhase::Down {
            if c.kind == ContactKind::Finger && c.primary {
                self.forget_fingers()?;
            }
        } else if c.kind == ContactKind::Pen
            && self.touch.pen == Some(c.id)
            && matches!(c.phase, ContactPhase::Up | ContactPhase::Cancel)
        {
            self.touch.pen = None;
        }
        match c.phase {
            ContactPhase::Down => self.contact_down(c),
            ContactPhase::Move => self.contact_move(c),
            ContactPhase::Up => self.contact_up(c),
            ContactPhase::Cancel => {
                self.touch.fingers.retain(|(id, _)| *id != c.id);
                let r = if self.contact_id() == Some(c.id) {
                    self.abort_contact()
                } else {
                    Ok(())
                };
                self.settle_contacts();
                r
            }
        }
    }

    /// Phase retenue : un contact levé hors de la vue, ou qui s'élargit en paume pendant qu'il
    /// conduit le geste, abandonne ce geste.
    fn contact_phase(&self, c: &Contact) -> ContactPhase {
        let leads = self.contact_id() == Some(c.id);
        let [w, h] = self.area.map(f64::from);
        let outside = !(0.0..=w).contains(&c.at[0]) || !(0.0..=h).contains(&c.at[1]);
        match c.phase {
            ContactPhase::Up if leads && outside => ContactPhase::Cancel,
            ContactPhase::Move | ContactPhase::Up if leads && palm(c) => ContactPhase::Cancel,
            phase => phase,
        }
    }

    /// Le système annonce un premier doigt : ceux encore suivis sont levés, leur fin s'est perdue.
    fn forget_fingers(&mut self) -> Result<(), UiError> {
        if self.touch.fingers.is_empty() {
            return Ok(());
        }
        self.touch.fingers.clear();
        if self.pen_down() {
            return Ok(());
        }
        self.abort_contact()
    }

    /// Contact qui conduit le geste en cours.
    fn contact_id(&self) -> Option<u64> {
        match self.touch.mode {
            Mode::Mouse { id, .. } | Mode::Stroke { id, .. } | Mode::Pan { id, .. } => Some(id),
            Mode::Idle | Mode::Pinch | Mode::Wait => None,
        }
    }

    fn pen_down(&self) -> bool {
        self.touch.pen.is_some()
    }

    fn contact_down(&mut self, c: Contact) -> Result<(), UiError> {
        if c.kind == ContactKind::Pen {
            self.touch.pen_seen = true;
            // Doigt ou paume arrivés avant le stylet.
            let r = self.abort_contact();
            self.touch.fingers.clear();
            self.touch.pen = Some(c.id);
            r?;
            return self.begin_contact(c);
        }
        // REQ-06 : paume, ou main posée pendant un trait au stylet.
        if self.pen_down() || palm(&c) {
            return Ok(());
        }
        self.touch.fingers.push((c.id, c.at));
        match self.touch.fingers.len() {
            1 => self.begin_contact(c),
            2 => {
                let r = self.abort_contact();
                self.touch.mode = Mode::Pinch;
                r
            }
            _ => Ok(()),
        }
    }

    fn begin_contact(&mut self, c: Contact) -> Result<(), UiError> {
        self.hide_keyboard_cursor();
        let fan = self.fan_target(c.at).is_some();
        let away = self.elsewhere(c.at);
        // REQ-04 : le stylet dessine, le doigt déplace la vue.
        // Au téléphone, il la déplace aussi tant qu'aucun outil ne trace (S14.18/REQ-06).
        let phone = self.ws().ui_form == Form::Phone && matches!(self.tool, Tool::Select);
        // La poignée d'un objet choisi garde la main.
        let grab = GRAB_PX * self.touch.scale();
        let phone = phone && self.handle_at(c.at, grab).is_none();
        if !fan && !away && c.kind == ContactKind::Finger && (self.touch.pen_seen || phone) {
            self.touch.mode = Mode::Pan {
                id: c.id,
                from: c.at,
                last: c.at,
                moved: false,
            };
            return Ok(());
        }
        self.sync_tool();
        if fan || away || self.drag.is_some() || matches!(self.tool, Tool::Select | Tool::Sketch(_))
        {
            self.touch.mode = Mode::Mouse {
                id: c.id,
                from: c.at,
                started: false,
            };
            return self.press_near(c.at, GRAB_PX * self.touch.scale());
        }
        self.touch.mode = Mode::Stroke {
            id: c.id,
            from: c.at,
            started: false,
            chain: false,
        };
        self.pointer(Pointer::Move(c.at))
    }

    fn contact_move(&mut self, c: Contact) -> Result<(), UiError> {
        let slop = STROKE_PX * self.touch.scale();
        let far = |from: [f64; 2]| (c.at[0] - from[0]).hypot(c.at[1] - from[1]) > slop;
        if self.touch.mode == Mode::Pinch {
            return self.pinch(c);
        }
        if let Some(f) = self.touch.fingers.iter_mut().find(|(id, _)| *id == c.id) {
            f.1 = c.at;
        }
        if self.contact_id() != Some(c.id) {
            return Ok(());
        }
        match self.touch.mode {
            Mode::Mouse { id, from, started } => {
                if !started && !far(from) {
                    return Ok(());
                }
                self.touch.mode = Mode::Mouse {
                    id,
                    from,
                    started: true,
                };
                // Une bascule se touche ; le contact qui glisse, même revenu dessus, ne la fait pas.
                if matches!(self.press, Some(Press::Toggle(..))) {
                    self.press = Some(Press::Done);
                }
                self.pointer(Pointer::Move(c.at))
            }
            Mode::Stroke {
                id,
                from,
                started,
                chain,
            } => {
                if !started && !far(from) {
                    return Ok(());
                }
                if !started {
                    // Un trait donne son départ et son arrivée ; un seul point posé d'un toucher
                    // n'en fait pas partie.
                    if self.tool_draws() && self.tool_points() == 1 {
                        self.stroke_event(ToolEvent::Escape)?;
                    }
                    let first = self.tool_draws() && self.tool_points() == 0;
                    self.touch.mode = Mode::Stroke {
                        id,
                        from,
                        started: true,
                        chain: chain || first,
                    };
                    if first {
                        self.pointer(Pointer::Click(from))?;
                    }
                }
                self.pointer(Pointer::Move(c.at))
            }
            Mode::Pan {
                id,
                from,
                last,
                moved,
            } => {
                if !moved && !far(from) {
                    return Ok(());
                }
                self.touch.mode = Mode::Pan {
                    id,
                    from,
                    last: c.at,
                    moved: true,
                };
                self.pan_px(c.at[0] - last[0], c.at[1] - last[1])
            }
            Mode::Idle | Mode::Pinch | Mode::Wait => Ok(()),
        }
    }

    /// REQ-05 : la vue suit le milieu des deux doigts et zoome autour de lui.
    fn pinch(&mut self, c: Contact) -> Result<(), UiError> {
        let [(ia, a), (_, b)] = match self.touch.fingers.as_slice() {
            [a, b, ..] => [*a, *b],
            _ => return Ok(()),
        };
        let Some(f) = self
            .touch
            .fingers
            .iter_mut()
            .take(2)
            .find(|(id, _)| *id == c.id)
        else {
            return Ok(());
        };
        f.1 = c.at;
        let (na, nb) = if c.id == ia { (c.at, b) } else { (a, c.at) };
        let mid = |p: [f64; 2], q: [f64; 2]| [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        let gap = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]).max(1.0);
        let (from, to) = (mid(a, b), mid(na, nb));
        self.pan_px(to[0] - from[0], to[1] - from[1])?;
        self.zoom_at(gap(na, nb) / gap(a, b), to)
    }

    fn contact_up(&mut self, c: Contact) -> Result<(), UiError> {
        self.touch.fingers.retain(|(id, _)| *id != c.id);
        if self.contact_id() != Some(c.id) {
            self.settle_contacts();
            return Ok(());
        }
        let slop = STROKE_PX * self.touch.scale();
        let far = |from: [f64; 2]| (c.at[0] - from[0]).hypot(c.at[1] - from[1]) > slop;
        let mode = std::mem::take(&mut self.touch.mode);
        self.settle_contacts();
        match mode {
            Mode::Mouse {
                from,
                started: false,
                ..
            } => {
                // Toucher une poignée ne la garde pas en main : le toucher suivant déplacerait
                // l'objet.
                if matches!(self.press, Some(Press::Handle(_))) {
                    self.drop_handle();
                    return Ok(());
                }
                self.release(from, false)
            }
            Mode::Mouse { .. } => self.release(c.at, false),
            Mode::Stroke {
                started: false,
                from,
                ..
            } => self.pointer(Pointer::Click(from)),
            // Revenu à son départ : pas un trait.
            Mode::Stroke {
                chain: true, from, ..
            } if !far(from) => self.stroke_event(ToolEvent::Escape),
            // Un outil sans tracé vise ce que le contact a touché d'abord.
            Mode::Stroke { from, .. } if matches!(self.tool, Tool::Apply(_)) => {
                self.pointer(Pointer::Click(from))
            }
            Mode::Stroke { chain, .. } => {
                self.pointer(Pointer::Click(c.at))?;
                if chain && self.tool_points() > 0 {
                    self.finish_stroke()?;
                }
                Ok(())
            }
            // Toucher d'un doigt avec Sélection : il choisit, comme un clic.
            Mode::Pan {
                moved: false, from, ..
            } if matches!(self.tool, Tool::Select) => {
                self.press(from)?;
                self.release(from, false)
            }
            _ => Ok(()),
        }
    }

    /// Dernier doigt levé : le geste suivant peut commencer.
    fn settle_contacts(&mut self) {
        let left = !self.touch.fingers.is_empty();
        self.touch.mode = match self.touch.mode {
            Mode::Pinch | Mode::Wait if left => Mode::Wait,
            Mode::Pinch | Mode::Wait => Mode::Idle,
            Mode::Idle if left => Mode::Wait,
            m => m,
        };
    }

    /// Abandonne le geste en cours sans rien créer.
    fn abort_contact(&mut self) -> Result<(), UiError> {
        match std::mem::take(&mut self.touch.mode) {
            Mode::Mouse { .. } => {
                self.drop_handle();
                Ok(())
            }
            Mode::Stroke { chain: true, .. } => self.stroke_event(ToolEvent::Escape),
            _ => Ok(()),
        }
    }

    /// Lâche ce que tient l'appui, poignée comprise, sans rien changer.
    fn drop_handle(&mut self) {
        self.cancel_press();
        self.drag = None;
        self.ghost.clear();
    }

    /// L'outil actif se trace : un trait en donne le départ et l'arrivée.
    fn tool_draws(&self) -> bool {
        match &self.tool {
            Tool::Wall(_) => true,
            Tool::Gesture(t) => matches!(
                t.gesture,
                Gesture::Segment | Gesture::Polyline | Gesture::Polygon | Gesture::Rectangle
            ),
            // Cote : le trait donne ce qu'elle mesure, le toucher suivant la place.
            Tool::Annotate(t) => t.kind.is_dimension(),
            _ => false,
        }
    }

    /// Points déjà posés par l'outil actif.
    fn tool_points(&self) -> usize {
        match &self.tool {
            Tool::Wall(t) => t.points().len(),
            Tool::Gesture(t) => t.points().len(),
            Tool::Annotate(t) => t.points().len(),
            _ => 0,
        }
    }

    /// L'outil enchaîne les points et attend qu'on lui dise d'arrêter : la barre de commande montre
    /// Terminer, la touche Entrée d'un écran sans clavier.
    pub(crate) fn tool_finishes(&self) -> bool {
        match &self.tool {
            Tool::Wall(_) => self.tool_points() > 0,
            Tool::Gesture(t) => {
                matches!(t.gesture, Gesture::Polyline | Gesture::Polygon) && self.tool_points() > 0
            }
            Tool::Link(t) => t.input("").is_some(),
            _ => false,
        }
    }

    /// Bouton Terminer : crée ce que les points donnent ; un point seul est abandonné.
    pub(crate) fn finish_tool(&mut self) -> Result<(), UiError> {
        match &self.tool {
            Tool::Link(_) => self.link_finish(),
            Tool::Gesture(t) if t.gesture == Gesture::Polyline && t.points().len() < 2 => {
                self.stroke_event(ToolEvent::Escape)
            }
            _ => self.stroke_event(ToolEvent::Enter),
        }
    }

    /// Fin d'un trait : il fait à lui seul un mur ou un réseau. Un contour attend ses autres côtés.
    fn finish_stroke(&mut self) -> Result<(), UiError> {
        if matches!(&self.tool, Tool::Gesture(t) if t.gesture == Gesture::Polygon) {
            return Ok(());
        }
        self.stroke_event(ToolEvent::Enter)
    }

    fn stroke_event(&mut self, ev: ToolEvent) -> Result<(), UiError> {
        match (&self.tool, ev) {
            (Tool::Wall(_), ev) => self.tool_event(ev),
            (Tool::Gesture(_), ToolEvent::Enter) => self.gesture_input(gesture::Input::Enter, None),
            (Tool::Gesture(_), ToolEvent::Escape) => {
                self.gesture_input(gesture::Input::Escape, None)
            }
            (Tool::Annotate(_), ToolEvent::Escape) => self.annotate_input(annotate::Input::Escape),
            _ => Ok(()),
        }
    }

    /// Appui long du contact `id` au pixel `px` : sur la pastille de coin, montre les quatre coins
    /// à choisir. Rend vrai si l'appui est pris, ou s'il ne compte pas (paume, contact qui ne
    /// conduit pas le geste) ; sinon l'hôte peut ouvrir le menu de la sélection, et le geste en
    /// cours est abandonné.
    pub fn hold(&mut self, id: u64, px: [f64; 2]) -> Result<bool, UiError> {
        if self.contact_id() != Some(id) {
            return Ok(true);
        }
        if let Some(target) = self.fan_target(px) {
            if target == FanTarget::Hub {
                self.touch.fan = Some(Fan::Corners);
                self.press = Some(Press::Done);
            }
            return Ok(true);
        }
        if !matches!(self.tool, Tool::Select) {
            return Ok(true);
        }
        let pen = self.touch.pen == Some(id);
        self.abort_contact()?;
        self.settle_contacts();
        self.touch.aim = Some(if pen {
            ContactKind::Pen
        } else {
            ContactKind::Finger
        });
        Ok(false)
    }

    // --- éventail -------------------------------------------------------------------------------

    /// Pastilles à dessiner et à toucher, vide hors de la tablette (REQ-01, REQ-07).
    pub fn fan(&self) -> Vec<FanItem> {
        let (corner, tool) = {
            let ws = self.ws();
            if ws.ui_form != Form::Tablet || self.doc.is_none() {
                return Vec::new();
            }
            let tool = ws.active_tool.as_ref().map(|t| t.tool.clone());
            (ui_layout::current(&ws).fan_corner, tool)
        };
        let s = self.touch.scale();
        let text = |key: &str| i18n::translate(&self.lang, key, &Default::default());
        let color = |token: &str| theme::rgba(token, Resolved::Light).expect("jeton de couleur");
        let hub_at = |c: Corner| self.corner_px(c, [0.0, 0.0]);
        let current = tool
            .as_ref()
            .and_then(|t| palette::tool(&self.registry, t))
            .map(|(_, t)| t.trade.as_str());
        let mut hub = FanItem {
            target: FanTarget::Hub,
            icon: trade_icon(current.unwrap_or(TRADES[0]))
                .expect("pastille de chaque métier")
                .into(),
            label: Vec::new(),
            at: hub_at(corner),
            r: HUB_R * s,
            rgba: color("bar.surface"),
            active: self.touch.fan.is_some(),
            enabled: true,
        };
        let top = matches!(corner, Corner::TopLeft | Corner::TopRight);
        let key = |id: &str| id.replace('_', "-");
        let trade_color = |id: &str| color(&format!("trade.{id}"));
        let mut out = Vec::new();
        match &self.touch.fan {
            None => {}
            Some(Fan::Corners) => {
                return Corner::ALL
                    .into_iter()
                    .map(|c| FanItem {
                        target: FanTarget::Corner(c),
                        at: hub_at(c),
                        active: c == corner,
                        ..hub.clone()
                    })
                    .collect();
            }
            Some(open) => {
                let trades =
                    palette::palette(&self.registry, &self.keymap, self.mode(), &self.lang);
                let chosen = match open {
                    Fan::Tools(id) => trades.iter().find(|t| t.id == *id),
                    _ => None,
                };
                let [w, h] = self.area.map(|v| f64::from(v) / s - HUB_INSET);
                // Un nom dépasse sa pastille sur les côtés, et dessous.
                let below = if top { LABEL_H } else { 0.0 };
                let room = Room {
                    size: [w - LABEL_HALF - 2.0, h - ITEM_R - below - 2.0],
                    top,
                    step: [ITEM_STEP, ARC_STEP],
                };
                let tight = Room {
                    size: [w - ITEM_R - 2.0, h - ITEM_R - 2.0],
                    step: [TIGHT_STEP, TIGHT_STEP],
                    ..room
                };
                // Noms écrits s'il y a la place, sinon pastilles seules, plus serrées.
                let place = |n: usize| {
                    room.arcs(n, FIRST_ARC)
                        .map(|(p, _)| (p, true))
                        .or_else(|| tight.arcs(n, FIRST_ARC).map(|(p, _)| (p, false)))
                        .unwrap_or_default()
                };
                let radius = radius_for(trades.len());
                let single = room
                    .arcs(trades.len(), radius)
                    .filter(|(_, outer)| *outer == radius);
                // Deuxième arc autour des métiers ; trop peu de place : les outils les remplacent.
                let around = chosen
                    .filter(|_| single.is_some())
                    .and_then(|t| room.arcs(t.tools.len(), radius + ARC_STEP))
                    .map(|(p, _)| (p, true));
                if chosen.is_none() || around.is_some() {
                    let (places, named) = single
                        .map(|(p, _)| (p, true))
                        .unwrap_or_else(|| place(trades.len()));
                    out.extend(trades.iter().zip(places).map(|(t, at)| FanItem {
                        target: FanTarget::Trade(t.id.to_owned()),
                        icon: t.icon.into(),
                        label: if named {
                            wrap(&text(&format!("trade-{}", key(t.id))))
                        } else {
                            Vec::new()
                        },
                        at: self.corner_px(corner, at),
                        r: ITEM_R * s,
                        rgba: trade_color(t.id),
                        active: chosen.map(|c| c.id).or(current) == Some(t.id),
                        enabled: true,
                    }));
                }
                if let Some(t) = chosen {
                    hub.icon = t.icon.into();
                    let (places, named) = around.unwrap_or_else(|| place(t.tools.len()));
                    out.extend(t.tools.iter().zip(places).map(|(x, at)| FanItem {
                        target: FanTarget::Tool(x.id.clone()),
                        icon: x.icon.clone(),
                        label: if named {
                            wrap(&text(&format!("tool-{}", x.id)))
                        } else {
                            Vec::new()
                        },
                        at: self.corner_px(corner, at),
                        r: ITEM_R * s,
                        rgba: trade_color(t.id),
                        active: Some(&x.id) == tool.as_ref(),
                        enabled: x.available,
                    }));
                }
            }
        }
        out.push(hub);
        out
    }

    /// Point de la vue à `d` pixels d'interface de la pastille du coin `c`, vers le centre.
    fn corner_px(&self, c: Corner, d: [f64; 2]) -> [f64; 2] {
        let s = self.touch.scale();
        let [w, h] = self.area.map(f64::from);
        let (x, y) = ((HUB_INSET + d[0]) * s, (HUB_INSET + d[1]) * s);
        match c {
            Corner::BottomLeft => [x, h - y],
            Corner::BottomRight => [w - x, h - y],
            Corner::TopLeft => [x, y],
            Corner::TopRight => [w - x, y],
        }
    }

    /// Cible de l'éventail au pixel `px` ; éventail ouvert, tout le reste de la vue le referme.
    pub fn fan_target(&self, px: [f64; 2]) -> Option<FanTarget> {
        let items = self.fan();
        items
            .iter()
            .map(|i| ((i.at[0] - px[0]).hypot(i.at[1] - px[1]) - i.r, i))
            .filter(|(d, _)| *d <= 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i.target.clone())
            .or_else(|| {
                (self.touch.fan.is_some() && !items.is_empty()).then_some(FanTarget::Outside)
            })
    }

    /// Toucher de la cible `t` (REQ-01).
    pub(crate) fn fan_tap(&mut self, t: FanTarget) -> Result<(), UiError> {
        self.touch.fan = match t {
            FanTarget::Hub => match self.touch.fan {
                None => Some(Fan::Trades),
                Some(Fan::Tools(_)) => Some(Fan::Trades),
                Some(Fan::Trades | Fan::Corners) => None,
            },
            FanTarget::Outside => None,
            FanTarget::Trade(id) => TRADES.iter().find(|t| **t == id).map(|t| Fan::Tools(t)),
            FanTarget::Tool(id) => {
                if !palette::interactive(&id) {
                    return Ok(());
                }
                self.touch.fan = None;
                return self.set_tool(&id);
            }
            FanTarget::Corner(c) => {
                self.touch.fan = None;
                self.execute("ui.layout.set", json!({ "fan_corner": c }))?;
                None
            }
        };
        Ok(())
    }
}

/// Hauteur des noms de l'éventail, en pixels d'interface, et écart entre deux lignes.
#[cfg(not(target_arch = "wasm32"))]
const LABEL_PX: f64 = 8.0;
#[cfg(not(target_arch = "wasm32"))]
const LABEL_LINE: f64 = 12.0;

/// Dessine l'éventail sur l'image de la vue : pastille à la couleur du métier et nom. Le
/// navigateur y ajoute l'icône.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn draw_fan(img: &mut plancraft_render::Image, items: &[FanItem], scale: f64) {
    use plancraft_render::interactive::{draw_disc, draw_polyline};
    use plancraft_render::text::{strokes, Align};
    for i in items {
        if i.active {
            draw_disc(img, i.at, i.r + 4.0 * scale, i.rgba);
        }
        draw_disc(img, i.at, i.r + 2.0 * scale, [255; 4]);
        draw_disc(img, i.at, i.r, i.rgba);
    }
    // Noms après toutes les pastilles : aucune ne les couvre.
    for i in items {
        for (n, line) in i.label.iter().enumerate() {
            let y = i.at[1] + i.r + (4.0 + LABEL_PX + n as f64 * LABEL_LINE) * scale;
            let lines: Vec<Vec<[f64; 2]>> =
                strokes(line, [0.0, 0.0], LABEL_PX * scale, Align::Center)
                    .into_iter()
                    .map(|l| l.into_iter().map(|p| [i.at[0] + p[0], y - p[1]]).collect())
                    .collect();
            for (width, rgba) in [(4.0, [255; 4]), (1.2, i.rgba)] {
                for l in &lines {
                    draw_polyline(img, l, width * scale, rgba);
                }
            }
        }
    }
}
