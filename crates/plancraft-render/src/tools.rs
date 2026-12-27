//! Outils de dessin de la vue plan, sans dépendance à une interface : l'application de bureau et
//! la version web leur passent souris et clavier, dessinent l'aperçu et exécutent la commande
//! rendue. Un outil n'écrit jamais dans le modèle : il produit un appel de commande (INV-2).

use plancraft_commands::CommandError;
use plancraft_geom::dimension::Dimensions;
use plancraft_geom::temporary::{Temporary, TemporaryDimension, TemporaryId};
use plancraft_model::snap::SnapSettings;
use plancraft_model::{DimensionStyle, LengthUnit, Project, ProjectId, WallAlignment};
use serde_json::{json, Value};

use crate::scene::Point;
use crate::snap::{GuideLine, SnapInput, SnapKind};

/// Évènement d'entrée, en coordonnées du projet (mm).
#[derive(Debug, Clone, PartialEq)]
pub enum ToolEvent {
    /// Le curseur bouge.
    Move(Point),
    /// Clic principal.
    Click(Point),
    /// Caractère tapé (chiffres, séparateur décimal, unité).
    Char(char),
    /// Effacer le dernier caractère tapé.
    Backspace,
    Enter,
    Escape,
}

/// Appel de commande à exécuter par l'application (registre, historique, journal).
#[derive(Debug, Clone, PartialEq)]
pub struct CommandCall {
    pub command: &'static str,
    pub input: Value,
}

/// Cible d'accrochage (S01.8/REQ-05) : un point (extrémité, angle) ou un segment (face).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapTarget {
    Point(Point),
    Segment(Point, Point),
}

/// Point accroché : l'angle ou l'extrémité la plus proche à moins de `tolerance`, sinon le point
/// le plus proche d'une face à moins de `tolerance`, sinon `p` lui-même.
pub fn snap(p: Point, targets: &[SnapTarget], tolerance: f64) -> Point {
    let best = |cands: &mut dyn Iterator<Item = Point>| {
        cands
            .map(|q| (dist(p, q), q))
            .filter(|(d, _)| *d <= tolerance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, q)| q)
    };
    let mut points = targets.iter().filter_map(|t| match t {
        SnapTarget::Point(q) => Some(*q),
        SnapTarget::Segment(..) => None,
    });
    if let Some(q) = best(&mut points) {
        return q;
    }
    let mut feet = targets.iter().filter_map(|t| match t {
        SnapTarget::Segment(a, b) => {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dy * dy;
            if l2 < 1e-12 {
                return Some(*a);
            }
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
            Some([a[0] + t * dx, a[1] + t * dy])
        }
        SnapTarget::Point(_) => None,
    });
    best(&mut feet).unwrap_or(p)
}

/// Cibles d'accrochage des murs d'un niveau : extrémités des axes, angles et faces des murs
/// raccordés. Sert au niveau actif comme au niveau fantôme (S01.8/REQ-05).
pub fn wall_snap_targets(p: &Project, level_id: ProjectId) -> Vec<SnapTarget> {
    let Some(level) = p.levels.iter().find(|l| l.id == level_id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for w in &level.walls {
        out.push(SnapTarget::Point(w.start));
        out.push(SnapTarget::Point(w.end));
    }
    let geom = plancraft_geom::level_walls_typed(&level.walls, &p.wall_types);
    for ring in &geom.outline {
        for (i, a) in ring.iter().enumerate() {
            out.push(SnapTarget::Point(*a));
            out.push(SnapTarget::Segment(*a, ring[(i + 1) % ring.len()]));
        }
    }
    out
}

/// Cibles d'accrochage des traits importés des calques de fond affichés d'un niveau
/// (S12.1/REQ-12, fonds DXF S12.4) : extrémités et segments, dans le repère du projet.
pub fn underlay_snap_targets(p: &Project, level_id: ProjectId) -> Vec<SnapTarget> {
    let Some(level) = p.levels.iter().find(|l| l.id == level_id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for u in level.underlays.iter().filter(|u| u.visible) {
        for [a, b] in &u.lines {
            let (a, b) = (u.to_project(*a), u.to_project(*b));
            out.push(SnapTarget::Point(a));
            out.push(SnapTarget::Point(b));
            out.push(SnapTarget::Segment(a, b));
        }
        // Fond vectoriel (DXF, S12.4) : sommets et segments des calques affichés.
        for (pts, closed, _) in crate::underlay::vector_paths(u) {
            let n = pts.len();
            for (i, a) in pts.iter().enumerate() {
                out.push(SnapTarget::Point(*a));
                if i + 1 < n || (closed && n > 2) {
                    out.push(SnapTarget::Segment(*a, pts[(i + 1) % n]));
                }
            }
        }
    }
    out
}

/// Outil « Mur » (S03.1, REQ-19 à REQ-22) : une chaîne de points, un seul `wall.create` à la fin.
#[derive(Debug, Clone)]
pub struct WallTool {
    /// Document et niveau visés.
    pub doc: String,
    pub level_id: ProjectId,
    /// Mode avancé : épaisseur, hauteur et alignement choisis ; `None` = valeurs par défaut.
    pub thickness: Option<f64>,
    pub height: Option<f64>,
    pub alignment: Option<WallAlignment>,
    /// Unité des longueurs tapées sans unité (unité d'affichage du projet).
    pub unit: LengthUnit,
    /// Distance (mm) sous laquelle un clic sur le premier point ferme la chaîne ; l'application
    /// la tire de quelques pixels à l'échelle courante.
    pub close_tolerance: f64,
    /// Cibles d'accrochage (murs du niveau actif et du niveau fantôme, S01.8) et distance (mm)
    /// d'accrochage ; l'application la tire de quelques pixels à l'échelle courante.
    pub snap_targets: Vec<SnapTarget>,
    pub snap_tolerance: f64,
    /// Réglages d'accrochage du projet (S24.18) : modes, grille, angles contraints. Absents,
    /// seuls comptent les points et les faces des cibles.
    pub snap_settings: Option<SnapSettings>,
    /// Point donné par le repère clavier : il tombe où on l'a mené, sans angle imposé.
    pub free_angle: bool,
    /// Repères du niveau.
    pub guides: Vec<GuideLine>,
    /// Alt maintenu : aucun accrochage.
    pub suspended: bool,
    /// Commande appelée en fin de chaîne : `wall.create` (défaut) ou `partition.create` (outil
    /// Cloison, S14.9), qui n'a pas d'épaisseur (elle vient du type de cloison).
    pub command: &'static str,
    /// Autres valeurs de l'entrée de la commande (paramètres de l'outil choisis dans la barre
    /// de commande, S14.10), déjà validées ; elles ne remplacent ni le document, ni le niveau,
    /// ni les points, ni les champs ci-dessus.
    pub params: serde_json::Map<String, serde_json::Value>,
    points: Vec<Point>,
    cursor: Point,
    snapped: Option<SnapKind>,
    typed: String,
}

impl WallTool {
    pub fn new(doc: impl Into<String>, level_id: ProjectId, unit: LengthUnit) -> Self {
        Self {
            doc: doc.into(),
            level_id,
            thickness: None,
            height: None,
            alignment: None,
            unit,
            close_tolerance: 50.0,
            snap_targets: Vec::new(),
            snap_tolerance: 50.0,
            snap_settings: None,
            free_angle: false,
            guides: Vec::new(),
            suspended: false,
            command: "wall.create",
            params: serde_json::Map::new(),
            points: Vec::new(),
            cursor: [0.0, 0.0],
            snapped: None,
            typed: String::new(),
        }
    }

    /// Curseur accroché et mode d'accroche retenu.
    pub fn snapped(&self) -> Option<(SnapKind, Point)> {
        self.snapped.map(|k| (k, self.cursor))
    }

    /// Accroche le curseur à `p` : moteur réglable (S24.18) si le projet a fourni ses réglages,
    /// sinon accrochage historique. Les points de la chaîne en cours comptent comme des
    /// extrémités : le contour se ferme malgré l'angle contraint.
    fn aim(&mut self, p: Point) -> Point {
        self.snapped = None;
        self.cursor = match &self.snap_settings {
            _ if self.suspended => p,
            None => snap(p, &self.snap_targets, self.snap_tolerance),
            Some(settings) => {
                let mut settings = settings.clone();
                settings.modes.angle &= !self.free_angle;
                let (origin, placed) = match self.points.split_last() {
                    Some((last, placed)) => (Some(*last), placed),
                    None => (None, &[][..]),
                };
                let mut targets = self.snap_targets.clone();
                targets.extend(placed.iter().map(|q| SnapTarget::Point(*q)));
                let out = crate::snap::snap(
                    p,
                    &SnapInput {
                        settings: &settings,
                        targets: &targets,
                        guides: &self.guides,
                        tolerance: self.snap_tolerance,
                        origin,
                        suspended: false,
                    },
                );
                self.snapped = out.kind;
                out.point
            }
        };
        self.cursor
    }

    /// Points déjà posés de la chaîne en cours.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Texte de longueur en cours de saisie.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Aperçu : points posés puis prochain point (curseur, ou longueur tapée).
    pub fn preview(&self) -> Vec<Point> {
        let mut v = self.points.clone();
        if let Some(next) = self.next_point() {
            v.push(next);
        }
        v
    }

    /// Longueur du segment en cours (mm), affichée en continu pendant le tracé.
    pub fn current_length(&self) -> Option<f64> {
        let last = *self.points.last()?;
        let next = self.next_point()?;
        Some((next[0] - last[0]).hypot(next[1] - last[1]))
    }

    /// Traite un évènement ; rend l'appel `wall.create` quand une chaîne se termine.
    pub fn handle(&mut self, event: ToolEvent) -> Option<CommandCall> {
        match event {
            ToolEvent::Move(p) => {
                self.aim(p);
                None
            }
            ToolEvent::Click(p) => {
                let p = self.aim(p);
                self.typed.clear();
                let closes =
                    self.points.len() >= 3 && dist(p, self.points[0]) <= self.close_tolerance;
                if closes {
                    return self.finish(true);
                }
                self.points.push(p);
                None
            }
            ToolEvent::Char(c) => {
                if !self.points.is_empty() {
                    self.typed.push(c);
                }
                None
            }
            ToolEvent::Backspace => {
                self.typed.pop();
                None
            }
            ToolEvent::Enter => {
                if let (Some(next), Some(_)) = (self.typed_point(), self.points.last()) {
                    self.points.push(next);
                    self.typed.clear();
                    None
                } else {
                    self.finish(false)
                }
            }
            ToolEvent::Escape => {
                if !self.typed.is_empty() {
                    self.typed.clear();
                    return None;
                }
                self.finish(false)
            }
        }
    }

    /// Prochain point : à la longueur tapée dans la direction du curseur, sinon le curseur.
    fn next_point(&self) -> Option<Point> {
        self.points.last()?;
        Some(self.typed_point().unwrap_or(self.cursor))
    }

    fn typed_point(&self) -> Option<Point> {
        let last = *self.points.last()?;
        let len = parse_length(&self.typed, self.unit)?;
        let (dx, dy) = (self.cursor[0] - last[0], self.cursor[1] - last[1]);
        let d = dx.hypot(dy);
        // Curseur sur le dernier point : direction +x par défaut.
        let (ux, uy) = if d < 1e-9 {
            (1.0, 0.0)
        } else {
            (dx / d, dy / d)
        };
        Some([last[0] + ux * len, last[1] + uy * len])
    }

    /// Termine la chaîne : un seul appel pour tous les murs posés (REQ-22), outil prêt pour la
    /// chaîne suivante (REQ-20).
    fn finish(&mut self, closed: bool) -> Option<CommandCall> {
        let points = std::mem::take(&mut self.points);
        self.typed.clear();
        if points.len() < 2 {
            return None;
        }
        let mut input = json!({
            "doc": self.doc,
            "level_id": self.level_id,
            "points": points,
        });
        if closed {
            input["closed"] = true.into();
        }
        if let Some(t) = self.thickness.filter(|_| self.command == "wall.create") {
            input["thickness"] = t.into();
        }
        if let Some(h) = self.height {
            input["height"] = h.into();
        }
        if let Some(a) = self.alignment {
            input["alignment"] = serde_json::to_value(a).expect("alignement");
        }
        if let Some(obj) = input.as_object_mut() {
            for (k, v) in &self.params {
                obj.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        Some(CommandCall {
            command: self.command,
            input,
        })
    }
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Longueur tapée en mm : nombre (virgule ou point), unité facultative `mm`, `cm` ou `m` ; sans
/// unité, celle du projet (pieds décimaux pour l'unité pieds et pouces).
pub fn parse_length(text: &str, unit: LengthUnit) -> Option<f64> {
    let t = text.trim().to_lowercase().replace(',', ".");
    let (num, factor) = split_unit(&t, unit);
    let v: f64 = num.trim().parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v * factor)
}

/// Texte sans son unité finale, et facteur vers les mm (unité du projet sans unité tapée).
fn split_unit(t: &str, unit: LengthUnit) -> (&str, f64) {
    if let Some(n) = t.strip_suffix("mm") {
        (n, 1.0)
    } else if let Some(n) = t.strip_suffix("cm") {
        (n, 10.0)
    } else if let Some(n) = t.strip_suffix('m') {
        (n, 1000.0)
    } else {
        let f = match unit {
            LengthUnit::Millimeter => 1.0,
            LengthUnit::Centimeter => 10.0,
            LengthUnit::Meter => 1000.0,
            LengthUnit::FootInch => 304.8,
        };
        (t, f)
    }
}

/// Profondeur maximale de parenthèses acceptée par l'évaluateur.
const MAX_DEPTH: usize = 32;

/// Évalue une expression simple (S07.4/REQ-09) : nombres (point ou virgule décimale), `+`, `-`,
/// `*` ou `×`, `/` ou `÷`, parenthèses et moins unaire. Rien d'autre n'est accepté : aucun nom,
/// aucune fonction, aucun code exécuté. `None` si l'expression est mal formée ou non finie.
pub fn eval_expression(text: &str) -> Option<f64> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() => {
                chars.next();
            }
            '0'..='9' | '.' | ',' => {
                let mut num = String::new();
                while let Some(&d) = chars.peek() {
                    match d {
                        '0'..='9' => num.push(d),
                        '.' | ',' => num.push('.'),
                        _ => break,
                    }
                    chars.next();
                }
                tokens.push(Token::Num(num.parse().ok()?));
            }
            '+' => {
                chars.next();
                tokens.push(Token::Op('+'));
            }
            '-' | '\u{2212}' => {
                chars.next();
                tokens.push(Token::Op('-'));
            }
            '*' | '×' => {
                chars.next();
                tokens.push(Token::Op('*'));
            }
            '/' | '÷' => {
                chars.next();
                tokens.push(Token::Op('/'));
            }
            '(' | ')' => {
                chars.next();
                tokens.push(Token::Op(c));
            }
            _ => return None,
        }
    }
    let mut p = Parser { tokens, pos: 0 };
    let v = p.expr(0)?;
    (p.pos == p.tokens.len() && v.is_finite()).then_some(v)
}

/// Longueur saisie en mm (REQ-09) : expression simple, unité finale facultative (`mm`, `cm`,
/// `m`), sinon celle du projet : « 350-7 » en cm donne 3430 mm. `None` si mal formée ou
/// négative.
pub fn eval_length(text: &str, unit: LengthUnit) -> Option<f64> {
    let t = text.trim().to_lowercase();
    let (expr, factor) = split_unit(&t, unit);
    let v = eval_expression(expr)? * factor;
    (v >= 0.0).then_some(v)
}

#[derive(Debug, Clone, Copy)]
enum Token {
    Num(f64),
    Op(char),
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    fn expr(&mut self, depth: usize) -> Option<f64> {
        let mut v = self.term(depth)?;
        while let Some(Token::Op(c @ ('+' | '-'))) = self.peek() {
            self.pos += 1;
            let r = self.term(depth)?;
            v = if c == '+' { v + r } else { v - r };
        }
        Some(v)
    }

    fn term(&mut self, depth: usize) -> Option<f64> {
        let mut v = self.factor(depth)?;
        while let Some(Token::Op(c @ ('*' | '/'))) = self.peek() {
            self.pos += 1;
            let r = self.factor(depth)?;
            v = if c == '*' { v * r } else { v / r };
        }
        Some(v)
    }

    fn factor(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_DEPTH {
            return None;
        }
        match self.peek()? {
            Token::Num(n) => {
                self.pos += 1;
                Some(n)
            }
            Token::Op('-') => {
                self.pos += 1;
                Some(-self.factor(depth + 1)?)
            }
            Token::Op('+') => {
                self.pos += 1;
                self.factor(depth + 1)
            }
            Token::Op('(') => {
                self.pos += 1;
                let v = self.expr(depth + 1)?;
                matches!(self.peek()?, Token::Op(')')).then_some(())?;
                self.pos += 1;
                Some(v)
            }
            Token::Op(_) => None,
        }
    }
}

/// Objet sélectionné, figé au moment de la sélection : ce qu'il faut pour traduire une cote en
/// commande.
#[derive(Debug, Clone, PartialEq)]
enum Subject {
    Wall {
        start: Point,
        end: Point,
    },
    Opening {
        offset: f64,
        width: f64,
        wall_length: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Selection {
    object_id: ProjectId,
    temporary: Temporary,
    subject: Subject,
}

/// Cotes temporaires pilotantes (S07.4) : l'application sélectionne un objet, l'outil montre ses
/// cotes ; un clic sur une cote ouvre la saisie, Entrée rend **un seul** appel de commande
/// (`wall.update` ou `opening.update`, REQ-05) ; Échap ferme la saisie puis vide la sélection
/// (REQ-08). Si la commande refuse la valeur, l'application passe l'erreur à [`Self::fail`] :
/// le message traduit s'affiche et l'objet reste en place (REQ-07).
#[derive(Debug, Clone)]
pub struct TemporaryTool {
    pub doc: String,
    /// Unité des valeurs tapées sans unité (unité d'affichage du projet).
    pub unit: LengthUnit,
    /// Langue des messages d'erreur.
    pub lang: String,
    /// Choix contraire de REQ-06 : garder fixe l'autre côté (fin du mur pour sa longueur, bord
    /// de fin de l'ouverture pour sa largeur, bord opposé de l'ouverture pour ses distances, qui
    /// la redimensionnent au lieu de la déplacer).
    pub keep_far: bool,
    /// Distance (mm) sous laquelle un clic prend une cote ; l'application la tire de quelques
    /// pixels à l'échelle courante.
    pub pick_tolerance: f64,
    selection: Option<Selection>,
    active: Option<TemporaryId>,
    typed: String,
    error: Option<String>,
}

impl TemporaryTool {
    pub fn new(doc: impl Into<String>, unit: LengthUnit, lang: impl Into<String>) -> Self {
        Self {
            doc: doc.into(),
            unit,
            lang: lang.into(),
            keep_far: false,
            pick_tolerance: 200.0,
            selection: None,
            active: None,
            typed: String::new(),
            error: None,
        }
    }

    /// Sélectionne l'objet `id` et calcule ses cotes (REQ-01) ; à rappeler après chaque commande
    /// réussie pour suivre le modèle. Une sélection sans cotes (objet d'un autre genre) vide
    /// l'outil.
    pub fn select(&mut self, p: &Project, id: ProjectId) -> Result<(), CommandError> {
        self.active = None;
        self.typed.clear();
        self.error = None;
        self.selection = None;
        let temporary = plancraft_commands::dimension::temporary(p, id)?;
        let subject = p
            .levels
            .iter()
            .flat_map(|l| &l.walls)
            .find_map(|w| {
                if w.id == id {
                    return Some(Subject::Wall {
                        start: w.start,
                        end: w.end,
                    });
                }
                let o = w.openings.iter().find(|o| o.id == id)?;
                Some(Subject::Opening {
                    offset: o.offset,
                    width: o.width,
                    wall_length: w.length(),
                })
            })
            .expect("objet coté");
        self.selection = Some(Selection {
            object_id: id,
            temporary,
            subject,
        });
        Ok(())
    }

    /// Vide la sélection : plus aucune cote (REQ-08).
    pub fn clear(&mut self) {
        self.selection = None;
        self.active = None;
        self.typed.clear();
        self.error = None;
    }

    pub fn object_id(&self) -> Option<ProjectId> {
        self.selection.as_ref().map(|s| s.object_id)
    }

    pub fn level_id(&self) -> Option<ProjectId> {
        self.selection.as_ref().map(|s| s.temporary.level_id)
    }

    /// Cotes affichées (vide sans sélection).
    pub fn dimensions(&self) -> &[TemporaryDimension] {
        self.selection
            .as_ref()
            .map_or(&[], |s| s.temporary.dimensions.as_slice())
    }

    /// Cote en cours de saisie.
    pub fn active(&self) -> Option<TemporaryId> {
        self.active
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Message d'erreur traduit de la dernière saisie refusée (REQ-07).
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Ouvre la saisie d'une cote (REQ-04) ; faux si l'objet n'a pas cette cote.
    pub fn pick(&mut self, id: TemporaryId) -> bool {
        if !self.dimensions().iter().any(|d| d.id == id) {
            return false;
        }
        self.active = Some(id);
        self.typed.clear();
        self.error = None;
        true
    }

    /// Cotes dessinées, texte tapé à la place de la valeur de la cote en saisie.
    pub fn drawing(&self, style: &DimensionStyle, scale: u32) -> Dimensions {
        let edit = self.active.map(|id| (id, self.typed.as_str()));
        plancraft_geom::temporary::drawing(self.dimensions(), style, scale, &self.lang, edit)
    }

    /// Erreur rendue par la commande : message traduit affiché, saisie gardée pour la corriger ;
    /// l'objet n'a pas bougé puisque la commande a été refusée (REQ-07).
    pub fn fail(&mut self, error: &CommandError) {
        self.error = Some(error.message(&self.lang));
    }

    /// Traite un évènement ; rend l'appel de commande quand une valeur est validée.
    pub fn handle(&mut self, event: ToolEvent) -> Option<CommandCall> {
        match event {
            ToolEvent::Move(_) => None,
            ToolEvent::Click(p) => {
                let hit = self
                    .dimensions()
                    .iter()
                    .map(|d| (segment_dist(p, d.from, d.to), d.id))
                    .filter(|(d, _)| *d <= self.pick_tolerance)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, id)| id);
                if let Some(id) = hit {
                    self.pick(id);
                }
                None
            }
            ToolEvent::Char(c) => {
                if self.active.is_some() {
                    self.typed.push(c);
                    self.error = None;
                }
                None
            }
            ToolEvent::Backspace => {
                self.typed.pop();
                None
            }
            ToolEvent::Enter => self.commit(),
            ToolEvent::Escape => {
                if self.active.is_some() {
                    self.active = None;
                    self.typed.clear();
                    self.error = None;
                } else {
                    self.clear();
                }
                None
            }
        }
    }

    /// Valeur tapée → un seul appel de commande (REQ-04, REQ-05, REQ-06).
    fn commit(&mut self) -> Option<CommandCall> {
        let id = self.active?;
        let sel = self.selection.as_ref()?;
        let current = sel.temporary.dimensions.iter().find(|d| d.id == id)?.value;
        let Some(v) = eval_length(&self.typed, self.unit) else {
            let mut params = serde_json::Map::new();
            params.insert("text".into(), self.typed.clone().into());
            self.error = Some(plancraft_commands::i18n::translate(
                &self.lang,
                "error-invalid-length",
                &params,
            ));
            return None;
        };
        let call = |command: &'static str, mut input: Value| {
            input["doc"] = self.doc.clone().into();
            CommandCall { command, input }
        };
        Some(match sel.subject {
            Subject::Wall { start, end } => {
                let len = dist(start, end);
                let d = [(end[0] - start[0]) / len, (end[1] - start[1]) / len];
                let n = [-d[1], d[0]];
                let input = match id {
                    TemporaryId::Length if self.keep_far => json!({
                        "wall_id": sel.object_id,
                        "start": [end[0] - d[0] * v, end[1] - d[1] * v],
                    }),
                    TemporaryId::Length => json!({
                        "wall_id": sel.object_id,
                        "end": [start[0] + d[0] * v, start[1] + d[1] * v],
                    }),
                    // Le voisin reste fixe : le mur sélectionné se déplace parallèlement.
                    TemporaryId::NeighborLeft | TemporaryId::NeighborRight => {
                        let k = if id == TemporaryId::NeighborLeft {
                            current - v
                        } else {
                            v - current
                        };
                        let mv = |q: Point| [q[0] + n[0] * k, q[1] + n[1] * k];
                        json!({"wall_id": sel.object_id, "start": mv(start), "end": mv(end)})
                    }
                    _ => return None,
                };
                call("wall.update", input)
            }
            Subject::Opening {
                offset,
                width,
                wall_length,
            } => {
                let far = self.keep_far;
                let (o, w) = match id {
                    TemporaryId::Width if far => (offset + width - v, v),
                    TemporaryId::Width => (offset, v),
                    TemporaryId::OffsetStart if far => (v, offset + width - v),
                    TemporaryId::OffsetStart => (v, width),
                    TemporaryId::OffsetEnd if far => (offset, wall_length - v - offset),
                    TemporaryId::OffsetEnd => (wall_length - width - v, width),
                    _ => return None,
                };
                let mut input = json!({"opening_id": sel.object_id});
                if (o - offset).abs() > 1e-9 {
                    input["offset"] = o.into();
                }
                if (w - width).abs() > 1e-9 {
                    input["width"] = w.into();
                }
                call("opening.update", input)
            }
        })
    }
}

/// Distance de `p` au segment `[a, b]`.
fn segment_dist(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-12 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    };
    dist(p, [a[0] + t * dx, a[1] + t * dy])
}
