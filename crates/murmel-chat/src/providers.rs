//! The assistants ("providers") a chat can talk to, shared by MurmelCraft's
//! window and the standalone chat window: their names, which take a key,
//! their models, why one cannot be used now, and the brain made for one.
//!
//! MurmelCraft adds its offline *Typed commands* assistant on top (it
//! needs MurmelCraft's own command reader, so it lives there).

use serde_json::{Value, json};

use crate::brain::Brain;
use crate::conversation::Conversation;

/// The assistants that understand sentences: id and name.
pub const ASSISTANTS: &[(&str, &str)] = &[
    ("claude-code", "Claude Code"),
    ("local", "Local model (Ollama, LM Studio, …)"),
    ("anthropic", "Claude API (your key)"),
    ("openai", "OpenAI API (your key)"),
    ("codex", "OpenAI Codex"),
];

/// The providers that take an API key.
pub const KEYED: &[&str] = &["anthropic", "openai"];

/// Claude Code's model aliases (code.claude.com, "Model configuration").
pub const CLAUDE_MODELS: &[&str] = &["sonnet", "opus", "haiku", "fable"];

/// The models to choose from for `provider`, and where they came from;
/// the local servers are asked (a quick request on this computer).
pub fn models_of(provider: &str, local_url: &str) -> Value {
    match provider {
        "claude-code" => json!({"models": CLAUDE_MODELS, "servers": []}),
        "anthropic" => json!({"models": crate::anthropic::MODELS, "servers": []}),
        "openai" => json!({"models": crate::responses::MODELS, "servers": []}),
        "local" => {
            let servers = crate::openai::local_servers(Some(local_url));
            json!({
                "models": servers.iter().flat_map(|s| s.models.clone()).collect::<Vec<_>>(),
                "servers": servers.iter().map(|s| json!({"name": s.name, "url": s.base, "models": s.models})).collect::<Vec<_>>(),
            })
        }
        _ => json!({"models": [], "servers": []}),
    }
}

/// The models of `provider` as a list of names.
pub fn model_names(provider: &str, local_url: &str) -> Vec<String> {
    models_of(provider, local_url)["models"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| m.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Why the assistant `id` cannot answer now (not installed, no key);
/// None for an id that is no assistant of this list, which the caller
/// names.
pub fn problem(id: &str) -> Option<String> {
    if id == "claude-code" {
        crate::claude_code::problem()
    } else if id == "codex" {
        crate::codex::problem()
    } else if KEYED.contains(&id) {
        match crate::keys::source(id) {
            crate::keys::Source::None => Some(format!(
                "no API key for {id}: set {} or keep one with chat.set_key (Settings, Chat)",
                crate::keys::env_var(id).unwrap_or_default()
            )),
            _ => None,
        }
    } else {
        None
    }
}

/// Whether `id` is one of [`ASSISTANTS`].
pub fn known(id: &str) -> bool {
    ASSISTANTS.iter().any(|(p, _)| *p == id)
}

/// Why `id` cannot be chosen (not installed); a service without its key
/// yet can be: its key is typed once it is chosen.
pub fn choice_problem(id: &str) -> Option<String> {
    if KEYED.contains(&id) {
        None
    } else {
        problem(id)
    }
}

/// The key of a keyed provider as a panel shows it: its last characters
/// and where it comes from (empty: none yet).
pub fn key_shown(id: &str) -> Option<(String, String)> {
    if !KEYED.contains(&id) {
        return None;
    }
    Some(match crate::keys::get(id) {
        Ok(Some((k, src))) => (crate::keys::masked(&k), src.id().to_string()),
        _ => (String::new(), String::new()),
    })
}

/// Why a brain could not be made: a diagnostic code and its message.
pub type Refusal = (&'static str, String);

/// The brain of the assistant `provider` for the next line of the chat
/// shown in `conv` (its model, local server, pictures switch and the
/// provider's own session of that chat).
pub fn brain(provider: &str, conv: &Conversation) -> Result<Box<dyn Brain>, Refusal> {
    if !known(provider) {
        return Err(("CHAT001", format!("no assistant {provider}")));
    }
    if let Some(m) = problem(provider) {
        return Err(("CHAT001", m));
    }
    let model = conv.models.get(provider).cloned();
    // the chat's own Claude Code session or Codex thread goes on
    let session = conv.chat().map(|c| c.session.clone()).unwrap_or_default();
    match provider {
        "claude-code" => {
            let exe = crate::claude_code::find()
                .ok_or(("CHAT001", "Claude Code is not installed".to_string()))?;
            let mut b = crate::claude_code::ClaudeCode::new(exe, session);
            b.model = model;
            Ok(Box::new(b))
        }
        "codex" => {
            let exe =
                crate::codex::find().ok_or(("CHAT001", "Codex is not installed".to_string()))?;
            let mut b = crate::codex::Codex::new(exe, session);
            b.model = model;
            Ok(Box::new(b))
        }
        "local" => {
            let servers = crate::openai::local_servers(Some(&conv.local_url));
            // the server with the model chosen, else the first that answers
            let server = servers
                .iter()
                .find(|sv| model.as_ref().is_some_and(|m| sv.models.contains(m)))
                .or(servers.first())
                .ok_or((
                    "CHAT006",
                    "no local model server answers: start Ollama (port 11434) or LM Studio's \
                     server (port 1234), or name yours with settings.set_chat local_url"
                        .to_string(),
                ))?;
            let model = model
                .filter(|m| server.models.contains(m))
                .or_else(|| server.models.first().cloned())
                .ok_or_else(|| {
                    (
                        "CHAT006",
                        format!(
                            "{} has no model; download one (ollama pull qwen3)",
                            server.name
                        ),
                    )
                })?;
            Ok(Box::new(crate::openai::ChatCompletions {
                base: server.base.clone(),
                model,
                key: None,
                pictures: conv.pictures,
            }))
        }
        _ => {
            let (key, _) = crate::keys::get(provider)
                .map_err(|m| ("CHAT007", m))?
                .ok_or_else(|| ("CHAT001", format!("no API key for {provider}")))?;
            if provider == "anthropic" {
                Ok(Box::new(crate::anthropic::Messages {
                    key,
                    model: model.unwrap_or_else(|| crate::anthropic::MODELS[0].into()),
                    url: std::env::var("MURMEL_ANTHROPIC_URL")
                        .unwrap_or_else(|_| crate::anthropic::URL.into()),
                }))
            } else {
                Ok(Box::new(crate::responses::Responses {
                    key,
                    model: model.unwrap_or_else(|| crate::responses::MODELS[0].into()),
                    url: std::env::var("MURMEL_OPENAI_URL")
                        .unwrap_or_else(|_| crate::responses::URL.into()),
                    pictures: conv.pictures,
                }))
            }
        }
    }
}

/// Whether each keyed provider has a key, where from and its last four
/// characters; never the key.
pub fn keys_json() -> Value {
    KEYED
        .iter()
        .map(|p| {
            let (source, shown) = match crate::keys::get(p) {
                Ok(Some((k, src))) => (src.id(), crate::keys::masked(&k)),
                Ok(None) => ("none", String::new()),
                Err(_) => ("unreadable", String::new()),
            };
            ((*p).to_string(), json!({"source": source, "key": shown}))
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: an id that is no assistant is refused by name, and an
    /// assistant without its key says which variable or keychain entry
    /// it needs. Breaks if a typo reached a provider.
    #[test]
    fn unknown_and_keyless_assistants_are_refused() {
        crate::keys::use_memory_store();
        let conv = Conversation::default();
        assert!(brain("hal", &conv).is_err_and(|(c, m)| c == "CHAT001" && m.contains("hal")));
        // SAFETY-free: tests only read the variable; none is set in CI
        if std::env::var_os("ANTHROPIC_API_KEY").is_none() {
            assert!(problem("anthropic").is_some_and(|m| m.contains("ANTHROPIC_API_KEY")));
            assert!(choice_problem("anthropic").is_none());
        }
        assert!(known("codex") && !known("commands"));
    }
}
