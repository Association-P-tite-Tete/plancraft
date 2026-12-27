//! Trousseau du système (S14.13/REQ-11), hors navigateur : Gestionnaire d'identification de
//! Windows, Trousseau de macOS, Secret Service (GNOME, KDE) sous Linux.

use std::sync::LazyLock;

use keyring_core::{Entry, Error};

use crate::project::IoError;

/// Nom de service sous lequel les secrets sont rangés.
const SERVICE: &str = "PlanCraft";

/// Magasin du système, ouvert au premier appel.
static STORE: LazyLock<Result<(), Error>> = LazyLock::new(|| {
    #[cfg(target_os = "macos")]
    let store = apple_native_keyring_store::keychain::Store::new()?;
    #[cfg(target_os = "windows")]
    let store = windows_native_keyring_store::Store::new()?;
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    let store = zbus_secret_service_keyring_store::Store::new()?;
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    {
        keyring_core::set_default_store(store);
        Ok(())
    }
    #[cfg(any(target_os = "ios", target_os = "android"))]
    Err(Error::NoDefaultStore)
});

fn entry(name: &str) -> Result<Entry, IoError> {
    // Jamais la valeur : seulement le nom et la nature de l'erreur.
    STORE.as_ref().map_err(|e| error(name, e))?;
    Entry::new(SERVICE, name).map_err(|e| error(name, &e))
}

fn error(name: &str, e: &Error) -> IoError {
    let detail = match e {
        Error::BadEncoding(_) => "BadEncoding".to_owned(),
        _ => e.to_string(),
    };
    IoError {
        code: "io_error",
        path: name.to_owned(),
        detail,
    }
}

pub fn get(name: &str) -> Result<Option<String>, IoError> {
    match entry(name)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(error(name, &e)),
    }
}

pub fn set(name: &str, value: &str) -> Result<(), IoError> {
    entry(name)?
        .set_password(value)
        .map_err(|e| error(name, &e))
}

pub fn delete(name: &str) -> Result<(), IoError> {
    match entry(name)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(error(name, &e)),
    }
}
