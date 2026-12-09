//! Ratsch's own English words, by key; the chat panel's come from
//! `murmel_chat::panel::ENGLISH`. A key without a word reads as itself.

pub const ENGLISH: &[(&str, &str)] = &[
    ("ratsch-project-none", "Choose a project folder first"),
    ("ratsch-window", "drives the open window"),
    ("ratsch-headless", "no window open"),
    ("ratsch-ready", "ready"),
    ("ratsch-found", "starts with the first line"),
    ("ratsch-working", "working"),
    ("ratsch-missing", "not installed"),
];

/// The words for `key`: Ratsch's own, then the panel's.
pub fn tr(key: &str) -> String {
    ENGLISH.iter().find(|(k, _)| *k == key).map_or_else(
        || murmel_chat::panel::english(key),
        |(_, v)| (*v).to_string(),
    )
}

#[cfg(test)]
mod tests {
    /// Invariant: every key the window asks for has a word, and Ratsch's
    /// keys never shadow the panel's. Breaks if a key is mistyped in
    /// window.rs (the window would show the key itself).
    #[test]
    fn every_key_has_a_word() {
        let src = include_str!("window.rs");
        for part in src.split("tr(\"").skip(1) {
            let key = part.split('"').next().unwrap_or_default();
            assert_ne!(super::tr(key), key, "no word for {key}");
        }
        for (k, _) in super::ENGLISH {
            assert!(
                murmel_chat::panel::ENGLISH.iter().all(|(p, _)| p != k),
                "{k}"
            );
        }
    }
}
