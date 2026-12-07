//! Registre unique des commandes (S02.1) : enregistrement, validation, exécution.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::builtin;
use crate::command::{is_valid_name, CommandInfo, Inverse, Kind, Mutation, Query, Session};
use crate::error::{codes, CommandError};

/// Résultat d'une exécution réussie : la sortie JSON et, pour une commande modifiante, l'inverse.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub output: Value,
    pub inverse: Option<Inverse>,
}

type QueryFn<C> = Box<dyn Fn(Value, &C) -> Result<Value, CommandError> + Send + Sync>;
type MutationFn<C> =
    Box<dyn Fn(Value, &mut C) -> Result<(Value, Inverse), CommandError> + Send + Sync>;
type SessionFn<C> = Box<dyn Fn(Value, &mut C) -> Result<Value, CommandError> + Send + Sync>;
type BuiltinFn<C> = fn(&Registry<C>, Value) -> Result<Value, CommandError>;

enum Run<C> {
    Query(QueryFn<C>),
    Mutation(MutationFn<C>),
    Session(SessionFn<C>),
    Builtin(BuiltinFn<C>),
}

pub(crate) struct Entry<C> {
    pub(crate) name: &'static str,
    pub(crate) summary_key: &'static str,
    pub(crate) errors: Vec<&'static str>,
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
        }
    }
}

/// Registre des commandes sur un contexte `C` (le projet ouvert, défini par S01.x).
///
/// `C: Clone` : une commande modifiante ou de session travaille sur une copie du contexte, remise en place
/// seulement si elle réussit (REQ-06). S01.3 pourra remplacer la copie par un journal.
pub struct Registry<C> {
    entries: BTreeMap<&'static str, Entry<C>>,
}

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
        let run: MutationFn<C> = Box::new(move |input, ctx| {
            let input = deserialize::<M::Input>(M::NAME, input)?;
            let done = cmd.run(input, ctx)?;
            Ok((serialize(M::NAME, &done.output)?, done.inverse))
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
        let input_schema = schema::<I::Input>();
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
                let (output, inverse) = run(input, &mut work)?;
                *ctx = work;
                Ok(Outcome {
                    output,
                    inverse: Some(inverse),
                })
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

    /// Exécute l'inverse rendu par une commande modifiante (utilisé par l'historique, S01.3).
    pub fn undo(&self, inverse: &Inverse, ctx: &mut C) -> Result<Outcome, CommandError> {
        self.execute(&inverse.command, inverse.input.clone(), ctx)
    }

    pub(crate) fn entry(&self, name: &str) -> Result<&Entry<C>, CommandError> {
        self.entries
            .get(name)
            .ok_or_else(|| CommandError::new(codes::COMMAND_NOT_FOUND).param("name", name))
    }

    /// Commandes triées par nom.
    pub(crate) fn entries(&self) -> impl Iterator<Item = &Entry<C>> {
        self.entries.values()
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
