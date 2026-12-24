//! Chaves de API no cofre do sistema: Keychain, Credential Manager ou Secret Service.
use prosa_core::{Error, Result};
use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

const SERVICE: &str = "prosa";

/// Guarda em memória o que já foi lido: o cofre do Linux passa pelo D-Bus e o do macOS pode
/// perguntar a cada leitura.
#[derive(Default)]
pub struct Vault {
    read: Mutex<HashMap<String, Option<String>>>,
}

fn entry(provider: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, provider).map_err(unavailable)
}

/// O texto do erro nunca traz a chave.
fn unavailable(e: keyring::Error) -> Error {
    let why = match e {
        keyring::Error::NoStorageAccess(_) => "está bloqueado ou não respondeu",
        _ => "não está disponível",
    };
    Error::NotConfigured(format!("o cofre de senhas do sistema {why}"))
}

impl Vault {
    pub fn get(&self, provider: &str) -> Result<Option<String>> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = read.get(provider) {
            return Ok(key.clone());
        }
        let key = match entry(provider)?.get_password() {
            Ok(key) => Some(key),
            Err(keyring::Error::NoEntry) => None,
            Err(e) => return Err(unavailable(e)),
        };
        read.insert(provider.into(), key.clone());
        Ok(key)
    }

    /// Chave vazia apaga a guardada.
    pub fn set(&self, provider: &str, key: &str) -> Result<()> {
        let key = Some(key.trim()).filter(|k| !k.is_empty());
        let entry = entry(provider)?;
        match key {
            Some(key) => entry.set_password(key),
            None => match entry.delete_credential() {
                Err(keyring::Error::NoEntry) => Ok(()),
                other => other,
            },
        }
        .map_err(unavailable)?;
        self.read
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(provider.into(), key.map(Into::into));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Usa o cofre real da sessão, com um provedor que não existe.
    #[test]
    #[ignore = "escreve no cofre do sistema"]
    fn live_round_trip() {
        const NAME: &str = "teste-automatico";
        Vault::default().set(NAME, " segredo ").unwrap();
        assert_eq!(
            Vault::default().get(NAME).unwrap().as_deref(),
            Some("segredo")
        );
        let vault = Vault::default();
        vault.set(NAME, "").unwrap();
        assert_eq!(vault.get(NAME).unwrap(), None);
        assert_eq!(Vault::default().get(NAME).unwrap(), None);
        vault.set(NAME, "").unwrap();
    }
}
