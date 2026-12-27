//! Identifiants imposés à la création : un seul contrôle pour tout le projet.
//!
//! Une création accepte un identifiant (`wall_ids`, `dormer_id`…) pour être rejouée à l'identique.
//! Chaque commande refuse déjà ceux de sa propre sorte d'objets ; ce contrôle, passé après toute
//! commande modifiante, refuse aussi celui d'un objet d'une autre sorte. Il compte, avant et après,
//! les objets du projet qui portent les identifiants de l'entrée : la commande qui en ajoute un en
//! double est refusée. Un doublon déjà présent dans un ancien projet ne bloque rien.

use std::collections::HashMap;

use plancraft_model::{Project, ProjectId};
use serde::ser::{self, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::wall::invalid;
use crate::CommandError;

/// Identifiants d'une entrée, avec leur chemin JSON.
pub(crate) fn of_input(input: &Value) -> Vec<(String, String)> {
    fn walk(v: &Value, path: &mut String, out: &mut Vec<(String, String)>) {
        let len = path.len();
        match v {
            // Toute écriture d'un identifiant est ramenée à celle du projet.
            Value::String(s) => {
                if let Ok(id) = ProjectId::parse_str(s) {
                    out.push((path.clone(), id.to_string()));
                }
            }
            Value::Array(items) => {
                for (k, x) in items.iter().enumerate() {
                    path.push_str(&format!("/{k}"));
                    walk(x, path, out);
                    path.truncate(len);
                }
            }
            Value::Object(fields) => {
                for (k, x) in fields {
                    path.push('/');
                    path.push_str(k);
                    walk(x, path, out);
                    path.truncate(len);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(input, &mut String::new(), &mut out);
    out
}

/// Refuse la commande si un identifiant de son entrée est porté par un objet de trop.
pub(crate) fn guard(
    command: &str,
    input: &[(String, String)],
    before: &Workspace,
    after: &Workspace,
) -> Result<(), CommandError> {
    if input.is_empty() || after.undoing() {
        return Ok(());
    }
    let ids: Vec<&str> = input.iter().map(|(_, id)| id.as_str()).collect();
    for (name, doc) in &after.docs {
        let Some(old) = before.docs.get(name) else {
            continue;
        };
        let now = count(&doc.project, &ids);
        if now.iter().all(|n| *n < 2) {
            continue;
        }
        let was = count(&old.project, &ids);
        // Répété dans l'entrée, un identifiant est en faute à sa dernière place.
        let twice = (0..ids.len()).rev().find(|&k| now[k] > was[k].max(1));
        if let Some(k) = twice {
            return Err(invalid(command, &input[k].0));
        }
    }
    Ok(())
}

/// Nombre d'objets du projet qui portent chacun des identifiants `ids`.
fn count(p: &Project, ids: &[&str]) -> Vec<usize> {
    let mut found: HashMap<&str, usize> = ids.iter().map(|id| (*id, 0)).collect();
    for v in &p.variants.list {
        if let Some(n) = found.get_mut(v.id.to_string().as_str()) {
            *n += 1;
        }
    }
    let scan = Scan {
        found: &mut found,
        id: false,
        root: true,
    };
    // Le parcours n'écrit rien : il n'échoue pas.
    let _ = p.serialize(scan);
    ids.iter().map(|id| found[id]).collect()
}

/// Parcours du projet par sa sérialisation, sans rien allouer : seuls comptent les textes des
/// champs `id`.
struct Scan<'a, 'i> {
    found: &'a mut HashMap<&'i str, usize>,
    /// Valeur d'un champ `id`.
    id: bool,
    /// Le projet lui-même.
    root: bool,
}

/// Champs du projet où un objet est repris avec son identifiant (états des variantes) ou qui n'en
/// contiennent pas. Les variantes elles-mêmes sont comptées à part.
const SKIPPED: [&str; 3] = ["variants", "assets", "extensions"];

impl<'i> Scan<'_, 'i> {
    fn child(&mut self, id: bool) -> Scan<'_, 'i> {
        Scan {
            found: self.found,
            id,
            root: false,
        }
    }
    fn text(self, s: &str) {
        if self.id {
            if let Some(n) = self.found.get_mut(s) {
                *n += 1;
            }
        }
    }
    fn field<T: Serialize + ?Sized>(&mut self, key: &'static str, v: &T) -> Result<(), Never> {
        if self.root && SKIPPED.contains(&key) {
            return Ok(());
        }
        v.serialize(self.child(key == "id"))
    }
}

#[derive(Debug)]
struct Never;
impl std::fmt::Display for Never {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("parcours")
    }
}
impl std::error::Error for Never {}
impl ser::Error for Never {
    fn custom<T: std::fmt::Display>(_: T) -> Self {
        Self
    }
}

macro_rules! ignored {
    ($($name:ident: $t:ty),*) => {
        $(fn $name(self, _: $t) -> Result<(), Never> { Ok(()) })*
    };
}

impl ser::Serializer for Scan<'_, '_> {
    type Ok = ();
    type Error = Never;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    ignored!(serialize_bool: bool, serialize_i8: i8, serialize_i16: i16, serialize_i32: i32,
        serialize_i64: i64, serialize_u8: u8, serialize_u16: u16, serialize_u32: u32,
        serialize_u64: u64, serialize_f32: f32, serialize_f64: f64, serialize_char: char,
        serialize_bytes: &[u8], serialize_unit_struct: &'static str);

    fn serialize_str(self, s: &str) -> Result<(), Never> {
        self.text(s);
        Ok(())
    }
    fn serialize_none(self) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<(), Never> {
        v.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        v: &T,
    ) -> Result<(), Never> {
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        mut self,
        _: &'static str,
        _: u32,
        _: &'static str,
        v: &T,
    ) -> Result<(), Never> {
        v.serialize(self.child(false))
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self, Never> {
        Ok(self)
    }
    fn serialize_tuple(self, _: usize) -> Result<Self, Never> {
        Ok(self)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Self, Never> {
        Ok(self)
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self, Never> {
        Ok(self)
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self, Never> {
        Ok(self)
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self, Never> {
        Ok(self)
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self, Never> {
        Ok(self)
    }
}

macro_rules! items {
    ($($trait:ident::$method:ident),*) => {
        $(impl ser::$trait for Scan<'_, '_> {
            type Ok = ();
            type Error = Never;
            fn $method<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Never> {
                v.serialize(self.child(false))
            }
            fn end(self) -> Result<(), Never> {
                Ok(())
            }
        })*
    };
}
items!(
    SerializeSeq::serialize_element,
    SerializeTuple::serialize_element,
    SerializeTupleStruct::serialize_field,
    SerializeTupleVariant::serialize_field
);

macro_rules! fields {
    ($($trait:ident),*) => {
        $(impl ser::$trait for Scan<'_, '_> {
            type Ok = ();
            type Error = Never;
            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                key: &'static str,
                v: &T,
            ) -> Result<(), Never> {
                self.field(key, v)
            }
            fn end(self) -> Result<(), Never> {
                Ok(())
            }
        })*
    };
}
fields!(SerializeStruct, SerializeStructVariant);

impl ser::SerializeMap for Scan<'_, '_> {
    type Ok = ();
    type Error = Never;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, _: &T) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), Never> {
        v.serialize(self.child(false))
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}
