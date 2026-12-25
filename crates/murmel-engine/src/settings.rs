//! The user's settings files: `settings.toml` (theme, mesh colours, view
//! cube placement, whether agents may drive the window, the defaults new
//! items start from, your formulas, the memory budget, your keyboard
//! shortcuts) and
//! `navigation.toml` (mouse bindings), in the MurmelCraft config folder.
//! `MURMEL_CONFIG_DIR` overrides the folder (tests, portable installs).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::calc::Formula;
use crate::cube::CubeSettings;
use crate::defaults::Defaults;
use crate::keys::KeyMap;
use crate::memory::Memory;
use crate::navigation::Navigation;
use crate::spacemouse::SpaceMouse;
use crate::theme::{MeshColors, Theme};

pub const SETTINGS_FORMAT: &str = "murmelcraft.settings";

/// The platform's config folder for MurmelCraft, if one can be found.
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

/// The platform's cache folder for MurmelCraft, if one can be found:
/// `MURMEL_CACHE_DIR`, else `~/Library/Caches/MurmelCraft` on macOS,
/// `%LOCALAPPDATA%\MurmelCraft\cache` on Windows, and
/// `$XDG_CACHE_HOME/murmelcraft` or `~/.cache/murmelcraft` elsewhere.
/// What is kept there can be made again (the preview grids of overviews,
/// [`crate::preview_cache`]).
pub fn cache_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MURMEL_CACHE_DIR") {
        return Some(PathBuf::from(d));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Caches/MurmelCraft"));
    }
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA")
            .map(|a| PathBuf::from(a).join("MurmelCraft").join("cache"));
    }
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".cache")))
        .map(|c| c.join("murmelcraft"))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub format: String,
    #[serde(default)]
    pub theme: Theme,
    /// Mesh colours that replace the built-in tokens.
    #[serde(default)]
    pub colors: MeshColors,
    /// Where the view cube is and whether it hides itself.
    #[serde(default)]
    pub view_cube: CubeSettings,
    /// Whether the window lets agents drive it (the live bridge).
    #[serde(default)]
    pub agents: Agents,
    /// Where new items start (`[defaults.<kind>]`, [`crate::defaults`]).
    #[serde(default, skip_serializing_if = "Defaults::is_empty")]
    pub defaults: Defaults,
    /// Your formulas (`[[formulas]]`, [`crate::calc`]), offered for
    /// every result.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formulas: Vec<Formula>,
    /// Your named export looks (`[export_presets.<name>]`,
    /// [`crate::export_look`]).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub export_presets: crate::export_look::Presets,
    /// The memory budget (`[memory]`, [`crate::memory`]).
    #[serde(default, skip_serializing_if = "Memory::is_default")]
    pub memory: Memory,
    /// Your keyboard shortcuts (`[keys]`, [`crate::keys`]): the keys of
    /// the commands you changed, by command id.
    #[serde(default, skip_serializing_if = "KeyMap::is_empty")]
    pub keys: KeyMap,
    /// The built-in keys each command of `[keys]` had when it was saved
    /// (`[keys_defaults]`): a built-in key it gets later joins your
    /// list, one you took away stays away.
    #[serde(default, skip_serializing_if = "KeyMap::is_empty")]
    pub keys_defaults: KeyMap,
    /// When tips appear (`[help]`).
    #[serde(default, skip_serializing_if = "Help::is_default")]
    pub help: Help,
    /// The printed page and the PDF page (`[page]`).
    #[serde(default, skip_serializing_if = "PageSetup::is_default")]
    pub page: PageSetup,
    /// The SpaceMouse (`[spacemouse]`, [`crate::spacemouse`]).
    #[serde(default, skip_serializing_if = "SpaceMouse::is_default")]
    pub spacemouse: SpaceMouse,
    /// The model tree (`[tree]`): how tall its rows are.
    #[serde(default, skip_serializing_if = "Tree::is_default")]
    pub tree: Tree,
    /// The busy indicator (`[busy]`): the beer glass or a plain ring.
    #[serde(default, skip_serializing_if = "BusySettings::is_default")]
    pub busy: BusySettings,
    /// The chat (`[chat]`): the assistant chosen and whether pictures go
    /// to it.
    #[serde(default, skip_serializing_if = "ChatSettings::is_default")]
    pub chat: ChatSettings,
}

/// `[chat]` in settings.toml.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatSettings {
    /// The assistant new lines go to (`commands`, `claude-code`, …).
    #[serde(default = "commands")]
    pub provider: String,
    /// Send pictures of the view to the assistant (on by default, the
    /// maintainer's card of 2026-12-09).
    #[serde(default = "yes")]
    pub pictures: bool,
    /// Let the assistant search the web with its own search (on by
    /// default, the maintainer's card of 2026-12-23).
    #[serde(default = "yes")]
    pub web: bool,
    /// The Python that runs the assistant's scripts (its full path);
    /// empty: the project's `.venv`, else the first found.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub python: String,
    /// The model chosen for each assistant that has several.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub models: std::collections::BTreeMap<String, String>,
    /// A local server you named (base URL up to `/v1`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub local_url: String,
    /// The most one chat may cost in US dollars with an API key (the
    /// maintainer's card of 2026-12-09: an optional cap); 0: no cap.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cost_cap_usd: f64,
    /// How large the conversation's text is: small, normal or large (the
    /// maintainer's card of 2026-12-09).
    #[serde(default, skip_serializing_if = "murmel_chat::TextSize::is_normal")]
    pub text_size: murmel_chat::TextSize,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn commands() -> String {
    "commands".into()
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            provider: commands(),
            pictures: true,
            web: true,
            python: String::new(),
            models: Default::default(),
            local_url: String::new(),
            cost_cap_usd: 0.0,
            text_size: Default::default(),
        }
    }
}

impl ChatSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// How tall the model tree's rows are (the maintainer's card of
/// 2026-12-08: normal by default, compact and roomy in Settings).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeRows {
    Compact,
    #[default]
    Normal,
    Roomy,
}

impl TreeRows {
    pub const ALL: [TreeRows; 3] = [TreeRows::Compact, TreeRows::Normal, TreeRows::Roomy];

    pub fn key(self) -> &'static str {
        match self {
            TreeRows::Compact => "compact",
            TreeRows::Normal => "normal",
            TreeRows::Roomy => "roomy",
        }
    }
}

/// `[tree]` in settings.toml.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tree {
    #[serde(default)]
    pub rows: TreeRows,
}

impl Tree {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What the window shows while work goes on beside it (the maintainer's
/// cards of 2026-12-25; the ring is the default since the same day, the
/// glass is there for those who ask for it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Indicator {
    /// A plain ring.
    #[default]
    Ring,
    /// A German Maß that fills, with a crown of foam when it is done.
    Beer,
}

impl Indicator {
    pub const ALL: [Indicator; 2] = [Indicator::Ring, Indicator::Beer];

    pub fn key(self) -> &'static str {
        match self {
            Indicator::Beer => "beer",
            Indicator::Ring => "ring",
        }
    }
}

/// `[busy]` in settings.toml.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusySettings {
    #[serde(default)]
    pub indicator: Indicator,
    /// Whether it moves while the progress is not known, bubbles rise and
    /// the foam sways; known progress moves the level anyway.
    #[serde(default = "yes")]
    pub motion: bool,
}

impl Default for BusySettings {
    fn default() -> Self {
        Self {
            indicator: Indicator::default(),
            motion: true,
        }
    }
}

impl BusySettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// `[help]` in settings.toml: how long the pointer rests on a control
/// before its tip appears, and how much longer before the tip shows more
/// (the maintainer's card of 2026-11-25: 250 ms, then 1 s; Shift shows
/// more at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Help {
    #[serde(default = "tip_ms")]
    pub tip_ms: u32,
    #[serde(default = "rich_ms")]
    pub rich_ms: u32,
    /// Whether Tips and tricks shows a trick when the window starts empty.
    #[serde(default = "yes")]
    pub tricks: bool,
    /// The trick the next start shows, counted from 0; past the last one
    /// it begins again.
    #[serde(default)]
    pub next_trick: u32,
}

/// A paper size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    #[default]
    A4,
    A3,
    Letter,
}

impl Paper {
    pub const ALL: [Paper; 3] = [Paper::A4, Paper::A3, Paper::Letter];

    pub fn key(self) -> &'static str {
        match self {
            Paper::A4 => "a4",
            Paper::A3 => "a3",
            Paper::Letter => "letter",
        }
    }

    /// Width and height in points (1/72 inch), portrait.
    pub fn points(self) -> (f64, f64) {
        let mm = 72.0 / 25.4;
        match self {
            Paper::A4 => (210.0 * mm, 297.0 * mm),
            Paper::A3 => (297.0 * mm, 420.0 * mm),
            Paper::Letter => (612.0, 792.0),
        }
    }
}

/// How the page lies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// Wide, as the window is (the default).
    #[default]
    Landscape,
    Portrait,
}

/// `[page]` in settings.toml: the page of export.pdf and of Print (File ▸
/// Page setup; the maintainer's card of 2026-11-25).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageSetup {
    #[serde(default)]
    pub paper: Paper,
    #[serde(default)]
    pub orientation: Orientation,
    /// The margin on every side, in millimetres.
    #[serde(default = "margin_mm")]
    pub margin_mm: u32,
    /// The title and a line naming the file and the date above the view.
    #[serde(default = "yes")]
    pub header: bool,
    /// The picture's resolution.
    #[serde(default = "dpi")]
    pub dpi: u32,
    /// Light by default: dark backgrounds print badly.
    #[serde(default = "light")]
    pub theme: Theme,
}

/// The widest margin and the resolutions a page can have.
pub const MAX_MARGIN_MM: u32 = 50;
pub const DPI: (u32, u32) = (72, 600);

fn margin_mm() -> u32 {
    12
}

fn yes() -> bool {
    true
}

fn dpi() -> u32 {
    200
}

fn light() -> Theme {
    Theme::Light
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            paper: Paper::default(),
            orientation: Orientation::default(),
            margin_mm: margin_mm(),
            header: yes(),
            dpi: dpi(),
            theme: light(),
        }
    }
}

impl PageSetup {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The page's width and height in points.
    pub fn size(&self) -> (f64, f64) {
        let (w, h) = self.paper.points();
        match self.orientation {
            Orientation::Portrait => (w, h),
            Orientation::Landscape => (h, w),
        }
    }
}

/// The longest delay either can have.
pub const MAX_TIP_MS: u32 = 10_000;

fn tip_ms() -> u32 {
    250
}

fn rich_ms() -> u32 {
    1000
}

impl Default for Help {
    fn default() -> Self {
        Self {
            tip_ms: tip_ms(),
            rich_ms: rich_ms(),
            tricks: true,
            next_trick: 0,
        }
    }
}

impl Help {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// `[agents]` in settings.toml: the window listens for `murmel mcp --live`
/// while `enabled` (the default; the maintainer's choice of 2026-11-24).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agents {
    #[serde(default = "yes")]
    pub enabled: bool,
}

impl Default for Agents {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format: SETTINGS_FORMAT.into(),
            theme: Theme::default(),
            colors: MeshColors::default(),
            view_cube: CubeSettings::default(),
            agents: Agents::default(),
            defaults: Defaults::default(),
            formulas: Vec::new(),
            export_presets: Default::default(),
            memory: Memory::default(),
            keys: KeyMap::new(),
            keys_defaults: KeyMap::new(),
            help: Help::default(),
            page: PageSetup::default(),
            spacemouse: SpaceMouse::default(),
            tree: Tree::default(),
            busy: BusySettings::default(),
            chat: ChatSettings::default(),
        }
    }
}

/// Read `settings.toml` and `navigation.toml` from `dir`; a missing file
/// gives the default, a broken one an error naming it.
pub fn load(dir: &Path, macos: bool) -> (Settings, Navigation, Vec<String>) {
    let mut problems = Vec::new();
    let settings = match std::fs::read_to_string(dir.join("settings.toml")) {
        Ok(t) => toml::from_str(&t).unwrap_or_else(|e| {
            problems.push(format!("settings.toml: {e}"));
            Settings::default()
        }),
        Err(_) => Settings::default(),
    };
    let nav = match std::fs::read_to_string(dir.join("navigation.toml")) {
        Ok(t) => Navigation::from_toml(&t).unwrap_or_else(|e| {
            problems.push(format!("navigation.toml: {e}"));
            Navigation::platform_default(macos)
        }),
        Err(_) => Navigation::platform_default(macos),
    };
    (settings, nav, problems)
}

fn write(dir: &Path, name: &str, text: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let p = dir.join(name);
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

pub fn save_settings(dir: &Path, s: &Settings) -> Result<PathBuf, String> {
    let text = toml::to_string_pretty(s).map_err(|e| e.to_string())?;
    write(dir, "settings.toml", &text)
}

pub fn save_navigation(dir: &Path, n: &Navigation) -> Result<PathBuf, String> {
    write(dir, "navigation.toml", &n.to_toml()?)
}
