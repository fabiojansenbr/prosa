//! Chaves de API no cofre do sistema: Keychain, Credential Manager ou Secret Service.
use prosa_core::{Error, Result};
use prosa_i18n::t;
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
        keyring::Error::NoStorageAccess(_) => t!("está bloqueado ou não respondeu"),
        _ => t!("não está disponível"),
    };
    Error::NotConfigured(t!("o cofre de senhas do sistema {motivo}", motivo = why))
}

impl Vault {
    pub fn get(&self, provider: &str) -> Result<Option<String>> {
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = read.get(provider) {
            return Ok(key.clone());
        }
        if crate::paths::PREVIEW {
            return Ok(None);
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
        if crate::paths::PREVIEW {
            self.read
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(provider.into(), key.map(Into::into));
            return Ok(());
        }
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

/// A chave de um servidor próprio leva junto a origem dele: mudar o endereço não pode mandá-la
/// para outro lugar.
pub fn bind(origin: &str, key: &str) -> String {
    match key.trim() {
        "" => String::new(),
        key => format!("{origin}\n{key}"),
    }
}

/// `None` quando a chave guardada é de outra origem.
pub fn unbind(origin: &str, stored: &str) -> Option<String> {
    let (of, key) = stored.split_once('\n')?;
    (of == origin).then(|| key.into())
}

/// Esquema, servidor e porta do endereço.
pub fn origin(url: &str) -> Option<String> {
    let url = tauri::Url::parse(url.trim()).ok()?;
    let served = matches!(url.scheme(), "http" | "https") && url.has_host();
    served.then(|| url.origin().ascii_serialization())
}

/// Usuário ou senha no endereço disfarçam o servidor de verdade (`http://localhost@evil.com`) e
/// ficariam legíveis no arquivo de preferências.
pub fn refuse_credentials(url: &str) -> Result<()> {
    match tauri::Url::parse(url.trim()) {
        Ok(url) if !url.username().is_empty() || url.password().is_some() => {
            Err(Error::NotConfigured(
                t!("o endereço do servidor, sem usuário nem senha dentro dele").into(),
            ))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_with_credentials_are_refused() {
        for bad in [
            "http://localhost:x@evil.example/v1",
            "http://127.0.0.1:9000@evil.example/v1",
            " https://ana@ia.exemplo.com",
            "https://:senha@ia.exemplo.com",
        ] {
            let e = refuse_credentials(bad).unwrap_err().to_string();
            assert!(!e.contains("evil") && !e.contains("ana"), "{e}");
        }
        for good in ["", "http://localhost:8080", "https://a.b/v1?de=ana@a.b"] {
            assert!(refuse_credentials(good).is_ok(), "{good}");
        }
    }

    #[test]
    fn a_server_key_only_opens_for_its_own_origin() {
        let at = |url: &str| origin(url).unwrap();
        let stored = bind(&at("https://ia.exemplo.com/v1"), " segredo ");
        let read = |url: &str| unbind(&at(url), &stored);
        assert_eq!(
            read("https://IA.exemplo.com:443/v2").as_deref(),
            Some("segredo")
        );
        for other in [
            "http://ia.exemplo.com/v1",
            "https://ia.exemplo.com:8443/v1",
            "https://ia.exemplo.com.evil.com/v1",
            "https://ia.exemplo.com@evil.com/v1",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
        assert_eq!(unbind(&at("https://a.b"), "chave-sem-origem"), None);
        assert_eq!(bind("https://a.b", "  "), "");
        for bad in ["", "ia.exemplo.com", "file:///etc", "ftp://a.b"] {
            assert_eq!(origin(bad), None, "{bad}");
        }
    }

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
