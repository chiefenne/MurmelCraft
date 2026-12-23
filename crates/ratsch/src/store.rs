//! What Ratsch keeps between starts, in MurmelCraft's settings folder:
//! `ratsch.toml` (the assistant, its models, the pictures switch, the cost
//! cap, the project folder, the theme) and `ratsch-chats.json` (the chats
//! of each project folder). API keys never go here: they stay in the
//! system's keychain, shared with MurmelCraft's window.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use murmel_chat::Chat;
use serde::{Deserialize, Serialize};

/// MurmelCraft's settings folder (the same rule as
/// `murmel_engine::settings::config_dir`): `MURMEL_CONFIG_DIR`, else the
/// platform's.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MURMEL_CONFIG_DIR") {
        return Some(PathBuf::from(d));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support/MurmelCraft"));
    }
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("MurmelCraft"));
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))
        .map(|c| c.join("murmelcraft"))
}

pub const SETTINGS_FILE: &str = "ratsch.toml";
pub const CHATS_FILE: &str = "ratsch-chats.json";

/// Ratsch's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The assistant new lines go to.
    pub provider: String,
    /// The model chosen for each assistant that has several.
    pub models: BTreeMap<String, String>,
    /// A local server you named (empty: Ollama, then LM Studio).
    pub local_url: String,
    pub pictures: bool,
    /// Let the assistant search the web.
    pub web: bool,
    /// The Python that runs the scripts (empty: found by itself).
    pub python: String,
    /// The most a chat may cost in US dollars (0: no cap).
    pub cost_cap_usd: f64,
    /// The project folder last used.
    pub project: Option<PathBuf>,
    pub dark: bool,
    /// How large the conversation's text is.
    pub text_size: murmel_chat::TextSize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: "claude-code".into(),
            models: BTreeMap::new(),
            local_url: String::new(),
            pictures: true,
            web: true,
            python: String::new(),
            cost_cap_usd: 0.0,
            project: None,
            dark: true,
            text_size: Default::default(),
        }
    }
}

impl Settings {
    /// The settings in `dir`; the defaults when there are none, and the
    /// defaults with the problem when the file cannot be read.
    pub fn read(dir: &Path) -> (Self, Option<String>) {
        let path = dir.join(SETTINGS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(t) => match toml::from_str(&t) {
                Ok(s) => (s, None),
                Err(e) => (Self::default(), Some(format!("{}: {e}", path.display()))),
            },
            Err(_) => (Self::default(), None),
        }
    }

    pub fn write(&self, dir: &Path) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(SETTINGS_FILE);
        std::fs::write(
            &path,
            format!("# Ratsch, the chat window (docs/chat.md)\n{text}"),
        )
        .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The chats of one project folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectChats {
    pub project: PathBuf,
    pub chats: Vec<Chat>,
}

/// The chats of every project folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chats {
    pub format: String,
    pub projects: Vec<ProjectChats>,
}

pub const CHATS_FORMAT: &str = "ratsch.chats 1";

impl Chats {
    pub fn read(dir: &Path) -> (Self, Option<String>) {
        let path = dir.join(CHATS_FILE);
        match std::fs::read_to_string(&path) {
            Ok(t) => match serde_json::from_str(&t) {
                Ok(c) => (c, None),
                Err(e) => (Self::default(), Some(format!("{}: {e}", path.display()))),
            },
            Err(_) => (Self::default(), None),
        }
    }

    pub fn write(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(CHATS_FILE);
        let mut c = self.clone();
        c.format = CHATS_FORMAT.into();
        let text = serde_json::to_string_pretty(&c).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The chats of `project`.
    pub fn of(&self, project: &Path) -> Vec<Chat> {
        self.projects
            .iter()
            .find(|p| p.project == project)
            .map(|p| p.chats.clone())
            .unwrap_or_default()
    }

    /// Keep `chats` as those of `project` (the chats without a line
    /// typed are left out).
    pub fn keep(&mut self, project: &Path, chats: &[Chat]) {
        let chats: Vec<Chat> = chats
            .iter()
            .filter(|c| !c.entries.is_empty())
            .cloned()
            .collect();
        match self.projects.iter_mut().find(|p| p.project == project) {
            Some(p) => p.chats = chats,
            None => self.projects.push(ProjectChats {
                project: project.to_path_buf(),
                chats,
            }),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Invariant: the settings and each project's chats come back as they
    /// were written, a missing file gives the defaults (Claude Code, dark,
    /// pictures on) and empty chats are not kept. Breaks if a field is
    /// lost on the way or another project's chats show.
    #[test]
    fn settings_and_chats_come_back() {
        let dir = std::env::temp_dir().join(format!("ratsch-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (s, problem) = Settings::read(&dir);
        assert_eq!(s, Settings::default());
        assert!(problem.is_none() && s.dark && s.pictures);
        let mut s = s;
        s.provider = "local".into();
        s.models.insert("local".into(), "qwen3".into());
        s.project = Some(dir.join("p"));
        s.write(&dir).unwrap();
        assert_eq!(Settings::read(&dir).0, s);

        let mut c = Chats::default();
        let mut chat = Chat {
            id: 1,
            title: "hi".into(),
            ..Default::default()
        };
        chat.say("hello");
        let empty = Chat {
            id: 2,
            ..Default::default()
        };
        c.keep(Path::new("/a"), &[chat.clone(), empty]);
        c.keep(Path::new("/b"), &[]);
        c.write(&dir).unwrap();
        let (back, problem) = Chats::read(&dir);
        assert!(problem.is_none());
        assert_eq!(back.of(Path::new("/a")), vec![chat]);
        assert!(back.of(Path::new("/b")).is_empty());
        assert_eq!(back.format, CHATS_FORMAT);
        std::fs::write(dir.join(SETTINGS_FILE), "provider = 3").unwrap();
        assert!(Settings::read(&dir).1.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
