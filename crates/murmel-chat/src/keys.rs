//! API keys for the services that need one (the maintainer's card of
//! 2026-12-09: keys in the system's keychain, and the environment
//! variable wins). A key never goes into a settings or session file, a
//! chat, a log or a tool's result: only whether there is one, where it
//! comes from and its last four characters.

use std::collections::HashMap;
use std::sync::Mutex;

/// The keychain's service name for every key.
pub const SERVICE: &str = "MurmelCraft";

/// Where a key comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The environment variable (it wins over the keychain).
    Env,
    /// The system's keychain (macOS Keychain, Windows Credential
    /// Manager, the Secret Service on Linux).
    Keychain,
    None,
}

impl Source {
    pub fn id(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::Keychain => "keychain",
            Self::None => "none",
        }
    }
}

/// The environment variable of a provider's key.
pub fn env_var(provider: &str) -> Option<&'static str> {
    match provider {
        "anthropic" => Some("ANTHROPIC_API_KEY"),
        "openai" => Some("OPENAI_API_KEY"),
        _ => None,
    }
}

/// Keys kept in memory instead of the keychain (tests, and machines
/// without one when you ask for it).
static MEMORY: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Keep keys in memory from now on, not in the keychain: for tests, which
/// must never touch the real one.
pub fn use_memory_store() {
    if let Ok(mut m) = MEMORY.lock()
        && m.is_none()
    {
        *m = Some(HashMap::new());
    }
}

fn user(provider: &str) -> String {
    format!("{provider}-api-key")
}

fn from_store(provider: &str) -> Result<Option<String>, String> {
    if let Ok(m) = MEMORY.lock()
        && let Some(m) = m.as_ref()
    {
        return Ok(m.get(provider).cloned());
    }
    let e = keyring::Entry::new(SERVICE, &user(provider)).map_err(store_problem)?;
    match e.get_password() {
        Ok(k) => Ok(Some(k)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(store_problem(err)),
    }
}

fn store_problem(e: keyring::Error) -> String {
    format!("the system keychain: {e}")
}

/// The key of `provider` and where it came from: the environment
/// variable first, then the keychain.
pub fn get(provider: &str) -> Result<Option<(String, Source)>, String> {
    if let Some(var) = env_var(provider)
        && let Ok(k) = std::env::var(var)
        && !k.trim().is_empty()
    {
        return Ok(Some((k.trim().to_string(), Source::Env)));
    }
    Ok(from_store(provider)?.map(|k| (k, Source::Keychain)))
}

/// Where the key of `provider` comes from, without reading it out; a
/// keychain that cannot be read counts as none.
pub fn source(provider: &str) -> Source {
    match get(provider) {
        Ok(Some((_, s))) => s,
        _ => Source::None,
    }
}

/// Keep a key in the keychain.
pub fn set(provider: &str, key: &str) -> Result<(), String> {
    if env_var(provider).is_none() {
        return Err(format!("{provider} takes no key"));
    }
    let key = key.trim();
    if key.is_empty() {
        return Err("the key is empty".into());
    }
    if key.chars().any(char::is_whitespace) {
        return Err("a key has no spaces; copy it again".into());
    }
    if let Ok(mut m) = MEMORY.lock()
        && let Some(m) = m.as_mut()
    {
        m.insert(provider.into(), key.into());
        return Ok(());
    }
    keyring::Entry::new(SERVICE, &user(provider))
        .and_then(|e| e.set_password(key))
        .map_err(store_problem)
}

/// Take the key out of the keychain; whether there was one. The
/// environment variable stays (it is yours to unset).
pub fn forget(provider: &str) -> Result<bool, String> {
    if let Ok(mut m) = MEMORY.lock()
        && let Some(m) = m.as_mut()
    {
        return Ok(m.remove(provider).is_some());
    }
    let e = keyring::Entry::new(SERVICE, &user(provider)).map_err(store_problem)?;
    match e.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(err) => Err(store_problem(err)),
    }
}

/// A key as it may be shown: its last four characters.
pub fn masked(key: &str) -> String {
    let n = key.chars().count();
    let tail: String = key.chars().skip(n.saturating_sub(4)).collect();
    format!("…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a key is kept, read back, shown only by its last four
    /// characters and forgotten; a key with spaces or for a provider that
    /// takes none is refused. Breaks when a key could be echoed whole.
    #[test]
    fn keys_are_kept_and_masked() {
        use_memory_store();
        assert!(set("commands", "x").is_err());
        assert!(set("openai", "sk a").is_err());
        set("openai", " sk-test-1234abcd ").unwrap();
        if std::env::var("OPENAI_API_KEY").is_err() {
            assert_eq!(
                get("openai").unwrap(),
                Some(("sk-test-1234abcd".into(), Source::Keychain))
            );
        }
        assert_eq!(masked("sk-test-1234abcd"), "…abcd");
        assert_eq!(masked("ab"), "…ab");
        assert!(forget("openai").unwrap());
        assert!(!forget("openai").unwrap());
    }
}
