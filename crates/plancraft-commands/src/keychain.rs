//! Trousseau du système (S14.13/REQ-11), hors navigateur : Gestionnaire d'identification de
//! Windows, Trousseau de macOS, Secret Service (GNOME, KDE) sous Linux.

use keyring::v1::{Entry, Error};

use crate::project::IoError;

/// Nom de service sous lequel les secrets sont rangés.
const SERVICE: &str = "PlanCraft";

fn error(name: &str, e: &Error) -> IoError {
    // Jamais la valeur : seulement le nom et la nature de l'erreur.
    let detail = match (e, Entry::store_status()) {
        (Error::NoDefaultStore, Err(why)) => why.to_string(),
        (Error::BadEncoding(_), _) => "BadEncoding".to_owned(),
        _ => e.to_string(),
    };
    IoError {
        code: "io_error",
        path: name.to_owned(),
        detail,
    }
}

pub fn get(name: &str) -> Result<Option<String>, IoError> {
    match Entry::new(SERVICE, name).and_then(|e| e.get_password()) {
        Ok(v) => Ok(Some(v)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(error(name, &e)),
    }
}

pub fn set(name: &str, value: &str) -> Result<(), IoError> {
    Entry::new(SERVICE, name)
        .and_then(|e| e.set_password(value))
        .map_err(|e| error(name, &e))
}

pub fn delete(name: &str) -> Result<(), IoError> {
    match Entry::new(SERVICE, name).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(error(name, &e)),
    }
}
