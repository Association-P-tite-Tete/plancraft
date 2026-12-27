//! Registre unique des commandes (S02.1) : enregistrement, validation, exécution.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::builtin;
use crate::command::{
    is_valid_name, CommandInfo, Example, Inverse, Kind, Mutation, Origin, Query, Record, Session,
};
use crate::error::{codes, CommandError};

/// Résultat d'une exécution réussie : la sortie JSON et, pour une commande modifiante, l'inverse.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub output: Value,
    pub inverse: Option<Inverse>,
}

type QueryFn<C> = Box<dyn Fn(Value, &C) -> Result<Value, CommandError> + Send + Sync>;
/// Commande modifiante effacée : (sortie, inverse, entrée à enregistrer).
type MutationFn<C> =
    Box<dyn Fn(Value, &mut C) -> Result<(Value, Inverse, Value), CommandError> + Send + Sync>;
type SessionFn<C> = Box<dyn Fn(Value, &mut C) -> Result<Value, CommandError> + Send + Sync>;
type BuiltinFn<C> = fn(&Registry<C>, Value) -> Result<Value, CommandError>;
/// Commande qui a besoin du registre et du contexte (historique : annuler, rétablir, rejouer).
pub type MetaFn<C> = fn(&Registry<C>, Value, &mut C) -> Result<Value, CommandError>;
/// Comme [`MetaFn`], avec l'origine de l'appel : `Some` quand l'appel est enregistré dans
/// l'historique, `None` sinon. Une commande qui exécute d'autres commandes en les enregistrant
/// (application d'une proposition, S13.2) leur transmet ainsi son origine.
pub type MetaFromFn<C> =
    fn(&Registry<C>, Value, &mut C, Option<Origin>) -> Result<Value, CommandError>;
/// Enregistreur appelé sur le contexte après chaque commande modifiante réussie.
pub type Recorder<C> = fn(&mut C, Record);

enum Run<C> {
    Query(QueryFn<C>),
    Mutation(MutationFn<C>),
    Session(SessionFn<C>),
    Builtin(BuiltinFn<C>),
    Meta(Kind, MetaFn<C>),
    MetaFrom(Kind, MetaFromFn<C>),
}

pub(crate) struct Entry<C> {
    pub(crate) name: &'static str,
    pub(crate) summary_key: &'static str,
    pub(crate) errors: Vec<&'static str>,
    pub(crate) examples: &'static [Example],
    pub(crate) long_running: bool,
    pub(crate) confirms: &'static [crate::confirm::ConfirmPoint],
    pub(crate) input_schema: Value,
    pub(crate) output_schema: Value,
    validator: jsonschema::Validator,
    run: Run<C>,
}

impl<C> Entry<C> {
    pub(crate) fn kind(&self) -> Kind {
        match self.run {
            Run::Mutation(_) => Kind::Write,
            Run::Session(_) => Kind::Session,
            Run::Query(_) | Run::Builtin(_) => Kind::Read,
            Run::Meta(kind, _) | Run::MetaFrom(kind, _) => kind,
        }
    }
}

/// Registre des commandes sur un contexte `C` (le projet ouvert, défini par S01.x).
///
/// `C: Clone` : une commande modifiante ou de session travaille sur une copie du contexte, remise en place
/// seulement si elle réussit (REQ-06). Les parties coûteuses du contexte (historique) sont
/// partagées par `Arc` pour que la copie reste légère.
pub struct Registry<C> {
    entries: BTreeMap<&'static str, Entry<C>>,
    recorder: Option<Recorder<C>>,
    after_mutation: Option<AfterMutation<C>>,
    guard: Option<Guard<C>>,
    id_guard: Option<IdGuard<C>>,
    /// Outils de l'interface déclarés par chaque commande (S14.9), dans l'ordre de déclaration.
    tools: BTreeMap<&'static str, Vec<crate::tools::Tool>>,
}

/// Contrôle commun à toutes les commandes modifiantes, avant leur suite : reçoit le contexte
/// d'avant et celui d'après ; une erreur annule la commande (par exemple un objet d'un calque
/// verrouillé modifié, S01.5/REQ-06).
pub type Guard<C> = fn(&str, &C, &C) -> Result<(), CommandError>;

/// Contrôle des identifiants d'une entrée après une commande modifiante demandée par l'utilisateur
/// (ni annulée, ni rejouée) : nom de la commande, identifiants avec leur chemin, contexte d'avant
/// et d'après ([`crate::ids`]).
pub(crate) type IdGuard<C> = fn(&str, &[(String, String)], &C, &C) -> Result<(), CommandError>;

/// Contrôle à passer après une commande, avec les identifiants de son entrée.
type Imposed<C> = (IdGuard<C>, Vec<(String, String)>);

/// Suite d'une commande modifiante réussie, dans la même opération d'historique : reçoit le
/// contexte d'avant et celui d'après (modifiable) et l'inverse de la commande ; rend l'inverse
/// complet (par exemple la détection des pièces après une commande de mur, S05.1).
pub type AfterMutation<C> = fn(&C, &mut C, Inverse) -> Inverse;

impl<C: Clone + 'static> Default for Registry<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Clone + 'static> Registry<C> {
    /// Registre contenant les commandes intégrées `command.list` et `command.describe`.
    pub fn new() -> Self {
        let mut reg = Self {
            entries: BTreeMap::new(),
            recorder: None,
            after_mutation: None,
            guard: None,
            id_guard: None,
            tools: BTreeMap::new(),
        };
        builtin::register(&mut reg).expect("commandes intégrées valides");
        reg
    }

    /// Enregistre une commande en lecture seule.
    pub fn register_query<Q: Query<C>>(&mut self, cmd: Q) -> Result<(), CommandError> {
        let run: QueryFn<C> = Box::new(move |input, ctx| {
            let input = deserialize::<Q::Input>(Q::NAME, input)?;
            let output = cmd.run(input, ctx)?;
            serialize(Q::NAME, &output)
        });
        self.insert::<Q>(Run::Query(run))
    }

    /// Enregistre une commande modifiante.
    pub fn register_mutation<M: Mutation<C>>(&mut self, cmd: M) -> Result<(), CommandError> {
        let run: MutationFn<C> = Box::new(move |raw, ctx| {
            let input = deserialize::<M::Input>(M::NAME, raw.clone())?;
            let done = cmd.run(input, ctx)?;
            let recorded = cmd.recorded_input(&raw, &done.output);
            Ok((serialize(M::NAME, &done.output)?, done.inverse, recorded))
        });
        self.insert::<M>(Run::Mutation(run))
    }

    /// Enregistre une commande de session (espace de travail, sans inverse).
    pub fn register_session<S: Session<C>>(&mut self, cmd: S) -> Result<(), CommandError> {
        let run: SessionFn<C> = Box::new(move |input, ctx| {
            let input = deserialize::<S::Input>(S::NAME, input)?;
            let output = cmd.run(input, ctx)?;
            serialize(S::NAME, &output)
        });
        self.insert::<S>(Run::Session(run))
    }

    /// Enregistre une commande qui reçoit le registre et le contexte (historique, S01.3).
    /// Nature `Session` ou `Write` : exécutée sur une copie, comme les autres (REQ-06).
    pub fn register_meta<I: CommandInfo>(
        &mut self,
        kind: Kind,
        run: MetaFn<C>,
    ) -> Result<(), CommandError> {
        self.insert::<I>(Run::Meta(kind, run))
    }

    /// Comme [`Registry::register_meta`], pour une commande qui reçoit l'origine de l'appel
    /// (S13.2).
    pub fn register_meta_from<I: CommandInfo>(
        &mut self,
        kind: Kind,
        run: MetaFromFn<C>,
    ) -> Result<(), CommandError> {
        self.insert::<I>(Run::MetaFrom(kind, run))
    }

    /// Branche le contrôle commun appelé après chaque commande modifiante, avant sa suite.
    pub fn set_guard(&mut self, guard: Guard<C>) {
        self.guard = Some(guard);
    }

    /// Branche le contrôle des identifiants imposés à la création.
    pub(crate) fn set_id_guard(&mut self, guard: IdGuard<C>) {
        self.id_guard = Some(guard);
    }

    /// Branche la suite appelée après chaque commande modifiante réussie, avant l'historique.
    pub fn set_after_mutation(&mut self, after: AfterMutation<C>) {
        self.after_mutation = Some(after);
    }

    /// Branche l'enregistreur appelé après chaque commande modifiante réussie (historique).
    pub fn set_recorder(&mut self, recorder: Recorder<C>) {
        self.recorder = Some(recorder);
    }

    pub(crate) fn register_builtin<I: CommandInfo>(
        &mut self,
        run: BuiltinFn<C>,
    ) -> Result<(), CommandError> {
        self.insert::<I>(Run::Builtin(run))
    }

    fn insert<I: CommandInfo>(&mut self, run: Run<C>) -> Result<(), CommandError> {
        let name = I::NAME;
        if !is_valid_name(name) {
            return Err(CommandError::new(codes::INVALID_COMMAND_NAME).param("name", name));
        }
        if self.entries.contains_key(name) {
            return Err(CommandError::new(codes::COMMAND_DUPLICATE).param("name", name));
        }
        let mut input_schema = schema::<I::Input>();
        // Marques de mode (S14.3) : la commande et chacune de ses propriétés.
        crate::mode::mark_schema(name, &mut input_schema);
        let output_schema = schema::<I::Output>();
        let validator = jsonschema::draft202012::new(&input_schema)
            .unwrap_or_else(|e| panic!("schéma d'entrée de {name} invalide : {e}"));
        let mut errors = I::ERRORS.to_vec();
        errors.extend([codes::INVALID_INPUT, codes::COMMAND_NOT_FOUND]);
        errors.sort_unstable();
        errors.dedup();
        self.entries.insert(
            name,
            Entry {
                name,
                summary_key: I::SUMMARY_KEY,
                errors,
                examples: I::EXAMPLES,
                long_running: I::LONG_RUNNING,
                confirms: I::CONFIRMS,
                input_schema,
                output_schema,
                validator,
                run,
            },
        );
        Ok(())
    }

    /// Exécute la commande `name` avec l'entrée JSON `input`.
    ///
    /// L'entrée est validée contre le schéma avant l'appel (REQ-04, REQ-05). Une commande
    /// modifiante qui échoue laisse `ctx` exactement dans son état d'avant l'appel (REQ-06).
    pub fn execute(&self, name: &str, input: Value, ctx: &mut C) -> Result<Outcome, CommandError> {
        self.execute_from(name, input, ctx, Origin::Ui)
    }

    /// Comme [`Registry::execute`], en notant l'origine de l'appel dans l'historique.
    pub fn execute_from(
        &self,
        name: &str,
        input: Value,
        ctx: &mut C,
        origin: Origin,
    ) -> Result<Outcome, CommandError> {
        self.run(name, input, ctx, Some(origin))
    }

    /// Exécute sans enregistrer dans l'historique (annuler, rétablir, rejouer).
    pub fn execute_unrecorded(
        &self,
        name: &str,
        input: Value,
        ctx: &mut C,
    ) -> Result<Outcome, CommandError> {
        self.run(name, input, ctx, None)
    }

    fn run(
        &self,
        name: &str,
        input: Value,
        ctx: &mut C,
        record: Option<Origin>,
    ) -> Result<Outcome, CommandError> {
        let entry = self.entry(name)?;
        if let Some(err) = entry.validator.iter_errors(&input).next() {
            let path = err.instance_path().as_str().to_owned();
            return Err(CommandError::new(codes::INVALID_INPUT)
                .param("command", name)
                .param(
                    "field",
                    if path.is_empty() {
                        "/".to_owned()
                    } else {
                        path.clone()
                    },
                )
                .param("detail", err.to_string())
                .at(path));
        }
        // Noms des dernières commandes qui changent quelque chose, pour le rapport d'incident
        // (S25.10/REQ-06) ; jamais les arguments.
        if entry.kind() != Kind::Read {
            crate::recovery::note_command(entry.name);
        }
        match &entry.run {
            Run::Query(run) => Ok(Outcome {
                output: run(input, ctx)?,
                inverse: None,
            }),
            Run::Builtin(run) => Ok(Outcome {
                output: run(self, input)?,
                inverse: None,
            }),
            Run::Mutation(run) => {
                let mut work = ctx.clone();
                let imposed = self.imposed(&input, record);
                let (output, mut inverse, recorded) = run(input, &mut work)?;
                if let Some((guard, ids)) = imposed {
                    guard(entry.name, &ids, ctx, &work)?;
                }
                if let Some(guard) = self.guard {
                    guard(entry.name, ctx, &work)?;
                }
                if let Some(after) = self.after_mutation {
                    inverse = after(ctx, &mut work, inverse);
                }
                *ctx = work;
                if let (Some(origin), Some(recorder)) = (record, self.recorder) {
                    recorder(
                        ctx,
                        Record {
                            command: name.to_owned(),
                            input: recorded,
                            inverse: inverse.clone(),
                            origin,
                        },
                    );
                }
                Ok(Outcome {
                    output,
                    inverse: Some(inverse),
                })
            }
            // Les étapes d'une séquence ne sont pas contrôlées une à une : elles servent aussi à
            // annuler et à rejouer. Le contrôle porte sur la séquence demandée, à sa fin.
            Run::Meta(kind, run) => {
                let imposed = self
                    .imposed(&input, record)
                    .filter(|_| *kind == Kind::Write);
                self.run_meta(*kind, ctx, |work| {
                    let Some((guard, ids)) = imposed else {
                        return run(self, input, work);
                    };
                    let before = work.clone();
                    let output = run(self, input, work)?;
                    guard(entry.name, &ids, &before, work)?;
                    Ok(output)
                })
            }
            Run::MetaFrom(kind, run) => {
                self.run_meta(*kind, ctx, |work| run(self, input, work, record))
            }
            Run::Session(run) => {
                let mut work = ctx.clone();
                let output = run(input, &mut work)?;
                *ctx = work;
                Ok(Outcome {
                    output,
                    inverse: None,
                })
            }
        }
    }

    /// Contrôle des identifiants de l'entrée d'une commande demandée, ni annulée ni rejouée.
    fn imposed(&self, input: &Value, record: Option<Origin>) -> Option<Imposed<C>> {
        let guard = self.id_guard.filter(|_| record.is_some())?;
        let ids = crate::ids::of_input(input);
        (!ids.is_empty()).then_some((guard, ids))
    }

    /// Commande méta : sur une copie jetée (lecture) ou remise en place si elle réussit.
    fn run_meta(
        &self,
        kind: Kind,
        ctx: &mut C,
        run: impl FnOnce(&mut C) -> Result<Value, CommandError>,
    ) -> Result<Outcome, CommandError> {
        if kind == Kind::Read {
            let mut scratch = ctx.clone();
            return Ok(Outcome {
                output: run(&mut scratch)?,
                inverse: None,
            });
        }
        let mut work = ctx.clone();
        let output = run(&mut work)?;
        *ctx = work;
        Ok(Outcome {
            output,
            inverse: None,
        })
    }

    /// Exécute l'inverse rendu par une commande modifiante (utilisé par l'historique, S01.3).
    /// L'inverse n'est pas enregistré dans l'historique.
    pub fn undo(&self, inverse: &Inverse, ctx: &mut C) -> Result<Outcome, CommandError> {
        self.execute_unrecorded(&inverse.command, inverse.input.clone(), ctx)
    }

    pub(crate) fn entry(&self, name: &str) -> Result<&Entry<C>, CommandError> {
        self.entries
            .get(name)
            .ok_or_else(|| CommandError::new(codes::COMMAND_NOT_FOUND).param("name", name))
    }

    /// Commandes triées par nom.
    /// Déclare les outils de l'interface (S14.9/REQ-01, REQ-07) : chaque outil doit désigner une
    /// commande du registre, un métier des jetons et une icône du manifeste ; sinon l'erreur
    /// nomme la commande et rien n'est déclaré.
    pub fn declare_tools(&mut self, specs: &[crate::tools::ToolSpec]) -> Result<(), CommandError> {
        crate::tools::check(specs)?;
        let mut declared = Vec::with_capacity(specs.len());
        for t in specs {
            let entry = self.entry(t.command).map_err(|e| e.param("tool", t.id))?;
            // S24.1/REQ-01 : le geste doit trouver ses champs dans le schéma de la commande.
            let fills =
                crate::tools::fills(t.gesture, t.host, &entry.input_schema).map_err(|_| {
                    CommandError::new("tool_gesture_invalid")
                        .param("command", t.command)
                        .param("tool", t.id)
                        .param("gesture", t.gesture.name())
                })?;
            let mut tool = t.to_tool();
            tool.fills = fills;
            declared.push((t.command, tool));
        }
        for (command, tool) in declared {
            self.tools.entry(command).or_default().push(tool);
        }
        Ok(())
    }

    /// Schéma d'entrée de la commande `name`.
    pub fn input_schema(&self, name: &str) -> Result<&Value, CommandError> {
        Ok(&self.entry(name)?.input_schema)
    }

    /// Valide une entrée partielle de la commande `name` (S14.10/REQ-03) : chaque valeur donnée
    /// doit respecter le schéma, mais les champs obligatoires peuvent manquer (paramètres d'un
    /// outil, sans les points ni la cible). Un champ inconnu est refusé.
    pub fn check_partial(&self, name: &str, input: &Value) -> Result<(), CommandError> {
        let mut schema = self.entry(name)?.input_schema.clone();
        if let Some(root) = schema.as_object_mut() {
            root.remove("required");
        }
        let validator = jsonschema::draft202012::new(&schema)
            .unwrap_or_else(|e| panic!("schéma partiel de {name} invalide : {e}"));
        if let Some(err) = validator.iter_errors(input).next() {
            let path = err.instance_path().as_str().to_owned();
            return Err(CommandError::new(codes::INVALID_INPUT)
                .param("command", name)
                .param(
                    "field",
                    if path.is_empty() {
                        "/".to_owned()
                    } else {
                        path.clone()
                    },
                )
                .param("detail", err.to_string())
                .at(path));
        }
        Ok(())
    }

    /// Outils déclarés par la commande `name`.
    pub fn tools_of(&self, name: &str) -> &[crate::tools::Tool] {
        self.tools.get(name).map_or(&[], Vec::as_slice)
    }

    /// Tous les outils déclarés, avec leur commande.
    pub fn tools(&self) -> impl Iterator<Item = (&'static str, &crate::tools::Tool)> {
        self.tools
            .iter()
            .flat_map(|(c, ts)| ts.iter().map(move |t| (*c, t)))
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = &Entry<C>> {
        self.entries.values()
    }

    /// Vrai si `name` est une commande longue, à servir en tâche (S02.6/REQ-02).
    pub fn is_long_running(&self, name: &str) -> bool {
        self.entries.get(name).is_some_and(|e| e.long_running)
    }

    /// Points de validation déclarés par la commande `name` (S02.7/REQ-08).
    pub fn confirms(&self, name: &str) -> &'static [crate::confirm::ConfirmPoint] {
        self.entries.get(name).map_or(&[], |e| e.confirms)
    }

    /// Noms des commandes enregistrées, triés.
    pub fn names(&self) -> Vec<&'static str> {
        self.entries.keys().copied().collect()
    }
}

/// Schéma JSON Schema 2020-12 d'un type, stable d'une compilation à l'autre (clés triées).
pub fn schema<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).expect("schéma sérialisable")
}

fn deserialize<T: serde::de::DeserializeOwned>(
    command: &str,
    input: Value,
) -> Result<T, CommandError> {
    serde_json::from_value(input).map_err(|e| {
        CommandError::new(codes::INVALID_INPUT)
            .param("command", command)
            .param("field", "/")
            .param("detail", e.to_string())
    })
}

fn serialize<T: Serialize>(command: &str, output: &T) -> Result<Value, CommandError> {
    serde_json::to_value(output).map_err(|e| {
        CommandError::new(codes::INVALID_OUTPUT)
            .param("command", command)
            .param("detail", e.to_string())
    })
}
