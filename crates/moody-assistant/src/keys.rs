//! Where a connection's key is kept: the system's keychain, under *Moody* and the
//! connection's id. A test keeps them in memory, so that no test touches the user's
//! keychain.

use std::collections::HashMap;
use std::sync::Mutex;

pub trait Keys: Send + Sync {
    /// The key of the connection `id`; none kept is `Ok(None)`.
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, key: &str) -> Result<(), String>;
    /// Takes it away; none kept is no failure.
    fn remove(&self, id: &str) -> Result<(), String>;
}

/// The system's keychain.
pub struct Keychain;

const SERVICE: &str = "Moody";

fn entry(id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, &format!("assistant {id}")).map_err(|err| format!("The keychain cannot be used: {err}"))
}

impl Keys for Keychain {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        match entry(id)?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(format!("The keychain did not give the key: {err}")),
        }
    }

    fn set(&self, id: &str, key: &str) -> Result<(), String> {
        entry(id)?.set_password(key).map_err(|err| format!("The keychain did not keep the key: {err}"))
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        match entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(format!("The keychain did not let go of the key: {err}")),
        }
    }
}

/// Keys kept for as long as it lives: the tests' keychain.
#[derive(Default)]
pub struct MemoryKeys(Mutex<HashMap<String, String>>);

impl Keys for MemoryKeys {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().map_err(|_| "poisoned")?.get(id).cloned())
    }

    fn set(&self, id: &str, key: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "poisoned")?.insert(id.into(), key.into());
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "poisoned")?.remove(id);
        Ok(())
    }
}

/// A key as it is shown: dots and its last four characters.
pub fn shown(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    let last: String = chars[chars.len().saturating_sub(4)..].iter().collect();
    format!("••••{last}")
}
