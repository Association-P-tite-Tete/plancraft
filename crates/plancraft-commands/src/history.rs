//! Historique d'opérations d'un document : annuler, rétablir, groupes, liste et rejeu (S01.3).
//!
//! Le registre appelle l'enregistreur ([`Workspace::record`]) après chaque commande modifiante
//! réussie (REQ-01) ; les commandes en lecture seule et de session ne passent pas par lui
//! (REQ-07). Chaque document porte son historique, partagé par `Arc` : la copie de l'espace de
//! travail faite par le registre avant chaque commande reste légère.
//!
//! Au-delà de la limite réglée, les opérations les plus anciennes sont écrites hors mémoire par
//! l'hôte ([`Env::spill_write`]) et relues quand une annulation les atteint (REQ-12).

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_model::{read_project, write_project, Project, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::command::Kind;
use crate::confined::{rerun, Reach};
use crate::file::{DocInput, Nothing};
use crate::project::{Document, Env, Workspace};
use crate::{CommandError, CommandInfo, Inverse, Origin, Query, Record, Registry, Session};

/// Nombre d'opérations gardées en mémoire par défaut (hypothèse de la story).
pub const DEFAULT_HISTORY_LIMIT: usize = 1000;
/// Historique dans l'archive : une opération JSON par ligne (REQ-08).
pub const HISTORY_FILE: &str = "history.jsonl";
/// Projet de départ de l'historique, point de départ du rejeu (REQ-09).
pub const HISTORY_BASE_FILE: &str = "history-base.json";
/// Dossier des ressources utilisées par l'historique mais plus par le projet (ressource retirée
/// ou ajout annulé) : sans elles, le rejeu d'une archive rouverte échouerait.
pub const HISTORY_BLOBS_DIR: &str = "history/blobs/";

/// Groupe d'opérations annulées et rétablies en une fois (REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Group {
    pub id: u64,
    /// Libellé affiché (« tracer 4 murs »).
    pub label: String,
}

/// Opération enregistrée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Op {
    /// Identifiant UUID v7.
    pub op_id: String,
    pub at: Timestamp,
    pub command: String,
    /// Entrée à rejouer, identifiants générés compris.
    pub input: Value,
    pub inverse: Inverse,
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Group>,
    /// État dans `history.jsonl` ; en mémoire, l'état vient de la position du curseur.
    #[serde(default)]
    pub undone: bool,
}

/// Bloc d'opérations écrit hors mémoire.
#[derive(Debug, Clone, PartialEq)]
struct Chunk {
    key: String,
    len: usize,
}

/// Historique d'un document.
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    base: Arc<Project>,
    /// Blocs hors mémoire, du plus ancien au plus récent ; toutes leurs opérations sont appliquées.
    spilled: Vec<Chunk>,
    /// Opérations en mémoire, après les blocs hors mémoire.
    ops: Vec<Op>,
    /// Nombre d'opérations de `ops` appliquées ; les suivantes sont annulées (à rétablir).
    cursor: usize,
    open_group: Option<Group>,
    /// Nombre d'opérations, les plus anciennes, lues dans un fichier : les annuler ou les rétablir
    /// ne touche qu'au projet.
    received: usize,
    depth: u32,
    next_group: u64,
    /// Nombre d'opérations au-delà duquel les plus anciennes quittent la mémoire.
    pub limit: usize,
}

impl History {
    /// Historique vide partant de `base`.
    pub fn new(base: Project) -> Self {
        Self {
            base: Arc::new(base),
            spilled: Vec::new(),
            ops: Vec::new(),
            cursor: 0,
            open_group: None,
            received: 0,
            depth: 0,
            next_group: 1,
            limit: DEFAULT_HISTORY_LIMIT,
        }
    }

    /// Projet de départ du rejeu.
    pub fn base(&self) -> &Project {
        &self.base
    }

    /// Nombre total d'opérations (annulées comprises).
    pub fn len(&self) -> usize {
        self.spilled.iter().map(|c| c.len).sum::<usize>() + self.ops.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Nombre d'opérations appliquées (non annulées), blocs hors mémoire compris.
    pub fn applied(&self) -> usize {
        self.spilled.iter().map(|c| c.len).sum::<usize>() + self.cursor
    }

    /// Nombre d'opérations gardées en mémoire.
    pub fn in_memory(&self) -> usize {
        self.ops.len()
    }

    /// Portée de l'opération de rang `index`.
    fn reach(&self, index: usize) -> Reach {
        match index < self.received {
            true => Reach::File,
            false => Reach::Session,
        }
    }

    /// Ajoute une opération réussie : les opérations annulées sont abandonnées (REQ-04).
    pub fn push(&mut self, mut op: Op, env: &dyn Env) {
        self.received = self.received.min(self.applied());
        self.ops.truncate(self.cursor);
        if op.group.is_none() {
            op.group = self.open_group.clone();
        }
        op.undone = false;
        self.ops.push(op);
        self.cursor += 1;
        self.spill(env);
    }

    /// Écrit hors mémoire les opérations les plus anciennes tant que la limite est dépassée.
    /// Si l'hôte ne sait pas le faire, elles restent en mémoire.
    fn spill(&mut self, env: &dyn Env) {
        while self.limit > 0 && self.ops.len() > self.limit {
            let n = (self.limit / 2).max(1).min(self.cursor);
            if n == 0 {
                return;
            }
            // Jamais un identifiant d'opération : il peut venir d'un fichier et se répéter.
            let id = env.random_bytes().map(|b| format!("{b:02x}")).concat();
            let key = format!("{:x}-{id}", env.now_millis());
            if env.spill_write(&key, &to_jsonl(&self.ops[..n])).is_err() {
                return;
            }
            self.ops.drain(..n);
            self.cursor -= n;
            self.spilled.push(Chunk { key, len: n });
        }
    }

    /// Ramène en mémoire le bloc le plus récent si l'annulation l'atteint.
    fn load_for_undo(&mut self, env: &dyn Env) -> Result<(), CommandError> {
        if self.cursor > 0 {
            return Ok(());
        }
        let Some(chunk) = self.spilled.last() else {
            return Ok(());
        };
        let mut ops = read_chunk(env, chunk)?;
        let n = ops.len();
        self.spilled.pop();
        ops.append(&mut self.ops);
        self.ops = ops;
        self.cursor += n;
        Ok(())
    }

    /// Dernière opération appliquée, marquée annulée.
    fn undo_step(&mut self, env: &dyn Env) -> Result<Option<(Op, Reach)>, CommandError> {
        self.load_for_undo(env)?;
        if self.cursor == 0 {
            return Ok(None);
        }
        self.cursor -= 1;
        let op = self.ops[self.cursor].clone();
        Ok(Some((op, self.reach(self.applied()))))
    }

    /// Groupe de la prochaine opération à annuler.
    fn next_undo_group(&mut self, env: &dyn Env) -> Result<Option<u64>, CommandError> {
        self.load_for_undo(env)?;
        Ok(self
            .cursor
            .checked_sub(1)
            .and_then(|i| self.ops[i].group.as_ref().map(|g| g.id)))
    }

    /// Première opération annulée, marquée appliquée.
    fn redo_step(&mut self) -> Option<(Op, Reach)> {
        let op = self.ops.get(self.cursor)?.clone();
        let reach = self.reach(self.applied());
        self.cursor += 1;
        Some((op, reach))
    }

    fn next_redo_group(&self) -> Option<u64> {
        self.ops
            .get(self.cursor)
            .and_then(|o| o.group.as_ref().map(|g| g.id))
    }

    /// Ouvre un groupe ; un groupe déjà ouvert englobe le nouveau.
    pub fn begin_group(&mut self, label: String) {
        if self.open_group.is_none() {
            self.open_group = Some(Group {
                id: self.next_group,
                label,
            });
            self.next_group += 1;
        }
        self.depth += 1;
    }

    /// Un groupe est-il ouvert (geste fait de plusieurs opérations) ?
    pub(crate) fn grouping(&self) -> bool {
        self.open_group.is_some()
    }

    /// Ferme le groupe ouvert ; `false` si aucun ne l'est.
    pub fn end_group(&mut self) -> bool {
        if self.depth == 0 {
            return false;
        }
        self.depth -= 1;
        if self.depth == 0 {
            self.open_group = None;
        }
        true
    }

    /// Toutes les opérations, de la plus ancienne à la plus récente, avec leur état.
    pub fn ops(&self, env: &dyn Env) -> Result<Vec<Op>, CommandError> {
        let mut all = Vec::with_capacity(self.len());
        for chunk in &self.spilled {
            all.extend(read_chunk(env, chunk)?);
        }
        all.extend(self.ops.iter().enumerate().map(|(i, op)| Op {
            undone: i >= self.cursor,
            ..op.clone()
        }));
        Ok(all)
    }

    /// Fichiers de l'archive (REQ-08) : `history-base.json`, `history.jsonl`, et sous
    /// `history/blobs/` les ressources citées par l'historique que le projet ne référence plus.
    /// Les opérations sur le bordereau personnel de l'utilisateur n'y sont pas.
    pub fn to_files(
        &self,
        project: &Project,
        assets: &BTreeMap<String, Arc<Vec<u8>>>,
        env: &dyn Env,
    ) -> Result<BTreeMap<String, Vec<u8>>, CommandError> {
        let mut ops = self.ops(env)?;
        ops.retain(|op| !personal(op));
        let mut files = BTreeMap::new();
        for op in &ops {
            for input in [&op.input, &op.inverse.input] {
                cited(input, &mut |id| {
                    if let (Some(bytes), false) = (assets.get(id), project.assets.contains_key(id))
                    {
                        files
                            .entry(format!("{HISTORY_BLOBS_DIR}{id}"))
                            .or_insert_with(|| bytes.to_vec());
                    }
                });
            }
        }
        files.insert(HISTORY_BASE_FILE.to_owned(), write_project(&self.base));
        files.insert(HISTORY_FILE.to_owned(), to_jsonl(&ops));
        Ok(files)
    }

    /// Relit l'historique d'une archive. Sans `history-base.json`, l'historique part de
    /// `current` et ne contient aucune opération.
    pub fn from_files(
        current: &Project,
        base: Option<&[u8]>,
        jsonl: Option<&[u8]>,
    ) -> Result<Self, String> {
        let Some(base) = base else {
            return Ok(Self::new(current.clone()));
        };
        let base = read_project(base).map_err(|e| format!("{HISTORY_BASE_FILE} : {e:?}"))?;
        let mut ops = parse_jsonl(jsonl.unwrap_or_default())?;
        // Fichier d'avant ce tri : les annuler remplacerait le bordereau de qui ouvre le projet.
        ops.retain(|op| !personal(op));
        let cursor = ops.iter().take_while(|o| !o.undone).count();
        if ops[cursor..].iter().any(|o| !o.undone) {
            return Err(format!(
                "{HISTORY_FILE} : opération appliquée après une opération annulée"
            ));
        }
        let mut h = Self::new(base);
        h.next_group = ops
            .iter()
            .filter_map(|o| o.group.as_ref().map(|g| g.id + 1))
            .max()
            .unwrap_or(1);
        h.received = ops.len();
        h.ops = ops;
        h.cursor = cursor;
        Ok(h)
    }
}

/// Vrai pour une opération sur le bordereau personnel de l'utilisateur : elle ne change pas le
/// projet, et son entrée comme son inverse contiennent des prix que le fichier, qui se partage,
/// ne doit pas emporter. Elle s'annule tant que le projet reste ouvert.
fn personal(op: &Op) -> bool {
    op.command.starts_with("pricebook.") && op.input["scope"] == "user"
}

/// Passe à `f` tous les textes et noms de champ de `v` qui peuvent être l'empreinte d'une
/// ressource (SHA-256), où qu'ils soient : une commande la cite sous le nom qu'elle veut.
fn cited(v: &Value, f: &mut impl FnMut(&str)) {
    let mut check = |s: &str| {
        if s.len() == 64 {
            f(s);
        }
    };
    match v {
        Value::String(s) => check(s),
        Value::Array(a) => a.iter().for_each(|v| cited(v, f)),
        Value::Object(m) => {
            m.keys().for_each(|k| check(k));
            m.values().for_each(|v| cited(v, f));
        }
        _ => {}
    }
}

fn to_jsonl(ops: &[Op]) -> Vec<u8> {
    let mut out = Vec::new();
    for op in ops {
        serde_json::to_writer(&mut out, op).expect("opération sérialisable");
        out.push(b'\n');
    }
    out
}

fn parse_jsonl(bytes: &[u8]) -> Result<Vec<Op>, String> {
    bytes
        .split(|b| *b == b'\n')
        .enumerate()
        .filter(|(_, line)| !line.iter().all(u8::is_ascii_whitespace))
        .map(|(i, line)| {
            let mut op: Op = serde_json::from_slice(line)
                .map_err(|e| format!("{HISTORY_FILE}, ligne {} : {e}", i + 1))?;
            upgrade_input(&op.command, &mut op.input);
            Ok(op)
        })
        .collect()
}

/// Identifiants des opérations appliquées d'un `history.jsonl` ; une ligne illisible est ignorée.
pub(crate) fn applied_ids(jsonl: &[u8]) -> std::collections::BTreeSet<String> {
    #[derive(Deserialize)]
    struct Id {
        op_id: String,
        #[serde(default)]
        undone: bool,
    }
    let ids = jsonl.split(|b| *b == b'\n');
    let ids = ids.filter_map(|line| serde_json::from_slice::<Id>(line).ok());
    ids.filter(|op| !op.undone).map(|op| op.op_id).collect()
}

/// Entrée enregistrée sous la forme d'une version passée de la commande, remise à la forme
/// courante (S26.4/REQ-09). À compléter quand une commande renomme ou retire un champ d'entrée :
/// le rejeu et le rétablissement des anciens projets en dépendent.
fn upgrade_input(command: &str, input: &mut Value) {
    let Some(o) = input.as_object_mut() else {
        return;
    };
    // Avant S11.8, un indice de révision visait une seule feuille : `sheet_id`.
    if command == "sheet.revision.add" && !o.contains_key("sheet_ids") {
        if let Some(id) = o.remove("sheet_id") {
            o.insert("sheet_ids".into(), json!([id]));
        }
    }
}

fn read_chunk(env: &dyn Env, chunk: &Chunk) -> Result<Vec<Op>, CommandError> {
    let bytes = env
        .spill_read(&chunk.key)
        .map_err(|e| e.into_command_error())?;
    let ops = parse_jsonl(&bytes).map_err(|detail| {
        CommandError::new("io_error")
            .param("path", chunk.key.clone())
            .param("detail", detail)
    })?;
    if ops.len() != chunk.len {
        return Err(CommandError::new("io_error")
            .param("path", chunk.key.clone())
            .param("detail", "bloc d'historique incomplet"));
    }
    Ok(ops)
}

/// Même valeur avec le champ `doc` remplacé : les entrées enregistrées visent le document où
/// elles s'exécutent (identifiant différent après réouverture ou rejeu).
pub fn retarget(input: &Value, doc: &str) -> Value {
    let mut v = input.clone();
    if let Some(obj) = v.as_object_mut() {
        if obj.contains_key("doc") {
            obj.insert("doc".into(), Value::String(doc.to_owned()));
        }
    }
    v
}

impl Workspace {
    /// Enregistreur du registre : ajoute l'opération à l'historique du document visé par le
    /// champ `doc` de son entrée (REQ-01, REQ-11).
    pub fn record(&mut self, rec: Record) {
        let Some(doc) = rec
            .input
            .get("doc")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return;
        };
        let op = Op {
            op_id: self.new_id().to_string(),
            at: self.now(),
            command: rec.command,
            input: rec.input,
            inverse: rec.inverse,
            origin: rec.origin,
            group: None,
            undone: false,
        };
        if let Ok((history, env)) = self.history_mut(&doc) {
            history.push(op, env);
        }
        self.touch(&doc);
    }
}

// --- Commandes ------------------------------------------------------------------------------

fn parse<T: serde::de::DeserializeOwned>(input: Value) -> Result<T, CommandError> {
    // L'entrée a déjà été validée par le schéma.
    serde_json::from_value(input)
        .map_err(|e| CommandError::new(crate::codes::INVALID_INPUT).param("detail", e.to_string()))
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoInput {
    /// Document visé.
    pub doc: String,
    /// Retour ciblé (S14.11) : annule toutes les opérations plus récentes que celle-ci, qui reste
    /// appliquée. Sans `to`, annule la dernière opération (ou tout son groupe).
    #[serde(default)]
    pub to: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UndoOutput {
    /// Opérations annulées, de la plus récente à la plus ancienne.
    pub undone: Vec<String>,
}

pub struct HistoryUndo;
impl CommandInfo for HistoryUndo {
    type Input = UndoInput;
    type Output = UndoOutput;
    const NAME: &'static str = "history.undo";
    const SUMMARY_KEY: &'static str = "history-undo-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "nothing_to_undo",
        "op_not_found",
        "io_error",
        "outside_project",
        "step_not_allowed",
    ];
}

fn undo(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
) -> Result<Value, CommandError> {
    // Annuler, rétablir et rejouer ne redemandent rien (S02.7) : choix déjà faits.
    ws.set_confirmation(crate::confirm::Confirmation::default());
    let UndoInput { doc, to } = parse(input)?;
    let undo_one = |ws: &mut Workspace| -> Result<Option<Op>, CommandError> {
        let (h, env) = ws.history_mut(&doc)?;
        let Some((op, reach)) = h.undo_step(env)? else {
            return Ok(None);
        };
        let input = retarget(&op.inverse.input, &doc);
        rerun(reg, &op.inverse.command, input, ws, reach)?;
        Ok(Some(op))
    };
    let nothing = || CommandError::new("nothing_to_undo").at("/doc");
    let mut undone = Vec::new();
    if let Some(to) = to {
        // REQ-05 : opération absente → rien n'est annulé.
        let keep = {
            let d = ws.doc(&doc)?;
            let index = d
                .history
                .ops(ws.env())?
                .iter()
                .position(|o| o.op_id == to)
                .ok_or_else(|| {
                    CommandError::new("op_not_found")
                        .param("op_id", to.clone())
                        .at("/to")
                })?;
            index + 1
        };
        if ws.doc(&doc)?.history.applied() <= keep {
            return Err(nothing());
        }
        while ws.doc(&doc)?.history.applied() > keep {
            match undo_one(ws)? {
                Some(op) => undone.push(op.op_id),
                None => break,
            }
        }
        ws.touch(&doc);
        return Ok(json!({ "undone": undone }));
    }
    let first = undo_one(ws)?.ok_or_else(nothing)?;
    ws.touch(&doc);
    undone.push(first.op_id.clone());
    if let Some(g) = first.group.as_ref().map(|g| g.id) {
        loop {
            let (h, env) = ws.history_mut(&doc)?;
            if h.next_undo_group(env)? != Some(g) {
                break;
            }
            if let Some(op) = undo_one(ws)? {
                undone.push(op.op_id);
            }
        }
    }
    Ok(json!({ "undone": undone }))
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RedoOutput {
    /// Opération rétablie (la plus ancienne du groupe).
    pub redone: String,
}

pub struct HistoryRedo;
impl CommandInfo for HistoryRedo {
    type Input = DocInput;
    type Output = RedoOutput;
    const NAME: &'static str = "history.redo";
    const SUMMARY_KEY: &'static str = "history-redo-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "nothing_to_redo",
        "outside_project",
        "step_not_allowed",
    ];
}

fn redo(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
) -> Result<Value, CommandError> {
    // Annuler, rétablir et rejouer ne redemandent rien (S02.7) : choix déjà faits.
    ws.set_confirmation(crate::confirm::Confirmation::default());
    let DocInput { doc } = parse(input)?;
    let redo_one = |ws: &mut Workspace| -> Result<Option<Op>, CommandError> {
        let Some((op, reach)) = ws.history_mut(&doc)?.0.redo_step() else {
            return Ok(None);
        };
        let out = rerun(reg, &op.command, retarget(&op.input, &doc), ws, reach)?;
        // L'inverse peut changer (ex. ressource déjà présente) : on garde le plus récent.
        if let Some(inverse) = out.inverse {
            let (h, _) = ws.history_mut(&doc)?;
            let i = h.cursor - 1;
            h.ops[i].inverse = inverse;
        }
        Ok(Some(op))
    };
    let first = redo_one(ws)?.ok_or_else(|| CommandError::new("nothing_to_redo").at("/doc"))?;
    ws.touch(&doc);
    if let Some(g) = first.group.as_ref().map(|g| g.id) {
        while ws.history_mut(&doc)?.0.next_redo_group() == Some(g) {
            redo_one(ws)?;
        }
    }
    Ok(json!({ "redone": first.op_id }))
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Nombre maximal d'opérations renvoyées.
    pub limit: Option<u32>,
    /// Nombre d'opérations sautées, depuis la plus ancienne.
    pub offset: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedOp {
    pub op_id: String,
    pub at: Timestamp,
    pub command: String,
    pub origin: Origin,
    pub undone: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<Group>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Opérations, de la plus ancienne à la plus récente.
    pub ops: Vec<ListedOp>,
    /// Nombre total d'opérations.
    pub total: u64,
}

pub struct HistoryList;
impl CommandInfo for HistoryList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "history.list";
    const SUMMARY_KEY: &'static str = "history-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "io_error"];
}
impl Query<Workspace> for HistoryList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let history = &ws.doc(&input.doc)?.history;
        let all = history.ops(ws.env())?;
        let total = all.len() as u64;
        let ops = all
            .into_iter()
            .skip(input.offset.unwrap_or(0) as usize)
            .take(input.limit.map_or(usize::MAX, |l| l as usize))
            .map(|o| ListedOp {
                op_id: o.op_id,
                at: o.at,
                command: o.command,
                origin: o.origin,
                undone: o.undone,
                group: o.group,
            })
            .collect();
        Ok(ListOutput { ops, total })
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplayInput {
    /// Document dont l'historique est rejoué.
    pub doc: String,
    /// Dernière opération à rejouer (incluse) ; par défaut toutes les opérations appliquées.
    pub until: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReplayOutput {
    /// Nouveau document obtenu par le rejeu.
    pub doc: String,
}

pub struct HistoryReplay;
impl CommandInfo for HistoryReplay {
    type Input = ReplayInput;
    type Output = ReplayOutput;
    const NAME: &'static str = "history.replay";
    const SUMMARY_KEY: &'static str = "history-replay-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "replay_failed", "io_error"];
}

fn replay(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
) -> Result<Value, CommandError> {
    // Annuler, rétablir et rejouer ne redemandent rien (S02.7) : choix déjà faits.
    ws.set_confirmation(crate::confirm::Confirmation::default());
    let ReplayInput { doc, until } = parse(input)?;
    let src = ws.doc(&doc)?;
    let mut ops: Vec<Op> = src
        .history
        .ops(ws.env())?
        .into_iter()
        .filter(|o| !o.undone)
        .collect();
    if let Some(until) = &until {
        let i = ops.iter().position(|o| &o.op_id == until).ok_or_else(|| {
            CommandError::new("replay_failed")
                .param("op_id", until.clone())
                .param("cause", "op_not_found")
                .at("/until")
        })?;
        ops.truncate(i + 1);
    }
    let current = serde_json::to_value(&src.project).unwrap_or(Value::Null);
    recover_generated_ids(&mut ops, &current);
    let received = src.history.received;
    let base = src.history.base().clone();
    let assets = src.assets.clone();
    let mut copy = Document::new(base);
    copy.assets = assets;
    let new_doc = ws.insert(copy);
    ws.touch(&new_doc);
    for (i, op) in ops.into_iter().enumerate() {
        let reach = match i < received {
            true => Reach::File,
            false => Reach::Session,
        };
        let out =
            rerun(reg, &op.command, retarget(&op.input, &new_doc), ws, reach).map_err(|e| {
                CommandError::new("replay_failed")
                    .param("op_id", op.op_id.clone())
                    .param("command", op.command.clone())
                    .param("cause", e.code)
            })?;
        let (h, env) = ws.history_mut(&new_doc)?;
        h.push(
            Op {
                inverse: out.inverse.unwrap_or(op.inverse.clone()),
                ..op
            },
            env,
        );
        if reach == Reach::File {
            h.received = i + 1;
        }
    }
    Ok(json!({ "doc": new_doc }))
}

/// Commandes qui, avant S26.4, n'enregistraient pas l'identifiant qu'elles créent : commande,
/// champ de l'identifiant, liste du projet qui porte l'objet, champ qui le reconnaît.
const UNRECORDED_IDS: &[(&str, &str, &str, &str)] = &[
    ("layer.create", "layer_id", "layers", "name"),
    ("material.create", "material_id", "materials", "name"),
    ("view.save", "view_id", "views", "name"),
    ("annotation.text", "annotation_id", "texts", "text"),
    ("annotation.leader", "annotation_id", "leaders", "text"),
];

/// Cherche, sous `value`, un tableau `list` dont un élément a `key == wanted` ; rend son `id`.
fn find_id(value: &Value, list: &str, key: &str, wanted: &Value) -> Option<Value> {
    match value {
        Value::Object(o) => {
            if let Some(Value::Array(items)) = o.get(list) {
                if let Some(id) = items
                    .iter()
                    .find(|i| i.get(key) == Some(wanted))
                    .and_then(|i| i.get("id"))
                {
                    return Some(id.clone());
                }
            }
            o.values().find_map(|v| find_id(v, list, key, wanted))
        }
        Value::Array(a) => a.iter().find_map(|v| find_id(v, list, key, wanted)),
        _ => None,
    }
}

/// Historiques enregistrés avant S26.4 : retrouve l'identifiant que la commande a créé, dans les
/// états notés par les opérations suivantes (leurs inverses) ou dans le projet courant, pour que
/// le rejeu le réutilise et que les opérations qui y renvoient le retrouvent.
fn recover_generated_ids(ops: &mut [Op], current: &Value) {
    for i in 0..ops.len() {
        let Some(&(_, field, list, key)) = UNRECORDED_IDS
            .iter()
            .find(|(c, f, _, _)| ops[i].command == *c && ops[i].input.get(*f).is_none())
        else {
            continue;
        };
        let Some(wanted) = ops[i].input.get(key).cloned() else {
            continue;
        };
        let found = ops[i + 1..]
            .iter()
            .find_map(|o| find_id(&o.inverse.input, list, key, &wanted))
            .or_else(|| find_id(current, list, key, &wanted));
        if let (Some(id), Value::Object(input)) = (found, &mut ops[i].input) {
            input.insert(field.to_owned(), id);
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BeginGroupInput {
    /// Document visé.
    pub doc: String,
    /// Libellé du groupe, affiché dans « Annuler : … ».
    #[schemars(length(min = 1))]
    pub label: String,
}

pub struct HistoryBeginGroup;
impl CommandInfo for HistoryBeginGroup {
    type Input = BeginGroupInput;
    type Output = Nothing;
    const NAME: &'static str = "history.begin_group";
    const SUMMARY_KEY: &'static str = "history-begin-group-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Session<Workspace> for HistoryBeginGroup {
    fn run(&self, input: BeginGroupInput, ws: &mut Workspace) -> Result<Nothing, CommandError> {
        ws.history_mut(&input.doc)?.0.begin_group(input.label);
        Ok(Nothing {})
    }
}

pub struct HistoryEndGroup;
impl CommandInfo for HistoryEndGroup {
    type Input = DocInput;
    type Output = Nothing;
    const NAME: &'static str = "history.end_group";
    const SUMMARY_KEY: &'static str = "history-end-group-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "no_open_group"];
}
impl Session<Workspace> for HistoryEndGroup {
    fn run(&self, input: DocInput, ws: &mut Workspace) -> Result<Nothing, CommandError> {
        if !ws.history_mut(&input.doc)?.0.end_group() {
            return Err(CommandError::new("no_open_group").at("/doc"));
        }
        Ok(Nothing {})
    }
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<HistoryUndo>(Kind::Session, |reg, input, ws| {
        ws.as_undo(|ws| undo(reg, input, ws))
    })?;
    reg.register_meta::<HistoryRedo>(Kind::Session, |reg, input, ws| {
        ws.as_replay(|ws| redo(reg, input, ws))
    })?;
    reg.register_meta::<HistoryReplay>(Kind::Session, |reg, input, ws| {
        ws.as_replay(|ws| replay(reg, input, ws))
    })?;
    reg.register_query(HistoryList)?;
    reg.register_session(HistoryBeginGroup)?;
    reg.register_session(HistoryEndGroup)?;
    reg.set_recorder(Workspace::record);
    Ok(())
}
