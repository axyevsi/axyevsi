//! KDL-РєРѕРЅС„РёРіСѓСЂР°С†РёСЏ xyevi (`~/.config/xyevi/config.kdl`).
//!
//! РџРѕР»РЅС‹Р№ РїСЂРёРјРµСЂ:
//! ```kdl
//! mode "tiling"
//!
//! gaps {
//!     inner 8
//!     outer 12
//! }
//! border {
//!     width 2
//!     active   "#D98A9B"
//!     inactive "#4A3A40"
//! }
//! layout {
//!     master_factor 0.6
//!     smart_gaps true
//! }
//! workspaces 9
//!
//! binds {
//!     "Mod+Return" { spawn "alacritty" }
//!     "Mod+Q"      { close-window }
//!     "Mod+J"      { focus-next }
//!     "Mod+K"      { focus-prev }
//!     "Mod+1"      { workspace 1 }
//!     "Mod+Shift+Q" { quit }
//!     "Mod+R"      { mode "tiling" }
//!     "Mod+A"      { mode "canvas" }
//!     "Mod+S"      { mode "scroll" }
//! }
//! ```
//!
//! РњРѕРґРёС„РёРєР°С‚РѕСЂС‹: `Mod` (=Super), `Shift`, `Ctrl`, `Alt`.

use crate::layout::Mode;
use anyhow::Result;
use std::path::PathBuf;

/// Р”РµР№СЃС‚РІРёРµ, РїСЂРёРІСЏР·Р°РЅРЅРѕРµ Рє РєРѕРјР±РёРЅР°С†РёРё РєР»Р°РІРёС€.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Spawn(String),
    CloseWindow,
    FocusNext,
    FocusPrev,
    MoveNext,   // РїРѕРјРµРЅСЏС‚СЊ РѕРєРЅР° РјРµСЃС‚Р°РјРё
    MovePrev,
    Workspace(u32),
    MoveToWorkspace(u32),
    SetMode(Mode),
    Reload,
    Quit,
}

/// РћРґРЅР° РїСЂРёРІСЏР·РєР°: РєРѕРјР±РёРЅР°С†РёСЏ + РґРµР№СЃС‚РІРёРµ.
#[derive(Debug, Clone)]
pub struct Bind {
    pub mods: ModMask,
    pub key: String, // РёРјСЏ keysym, РЅР°РїСЂ. "Return", "Q", "1"
    pub action: Action,
}

/// РќР°Р±РѕСЂ РјРѕРґРёС„РёРєР°С‚РѕСЂРѕРІ (РїСЂРѕСЃС‚Р°СЏ Р±РёС‚РѕРІР°СЏ РјР°СЃРєР°).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModMask(pub u8);

impl ModMask {
    pub const SUPER: ModMask = ModMask(1);
    pub const SHIFT: ModMask = ModMask(2);
    pub const CTRL: ModMask = ModMask(4);
    pub const ALT: ModMask = ModMask(8);

    pub const fn empty() -> Self {
        ModMask(0)
    }
    pub const fn contains(self, other: ModMask) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl std::ops::BitOr for ModMask {
    type Output = ModMask;
    fn bitor(self, rhs: ModMask) -> ModMask {
        ModMask(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for ModMask {
    fn bitor_assign(&mut self, rhs: ModMask) {
        self.0 |= rhs.0;
    }
}

#[derive(Debug, Clone)]
pub struct Colors {
    pub active: String,
    pub inactive: String,
}

impl Default for Colors {
    fn default() -> Self {
        Colors {
            active: "#D98A9B".into(),
            inactive: "#4A3A40".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct XyeviConfig {
    pub mode: Mode,
    pub gaps_inner: u32,
    pub gaps_outer: u32,
    pub border: u32,
    pub master_factor: f64,
    pub smart_gaps: bool,
    pub workspaces: u32,
    pub colors: Colors,
    pub binds: Vec<Bind>,
}

impl Default for XyeviConfig {
    fn default() -> Self {
        let mut binds = Vec::new();
        use Action::*;
        let term = "if command -v xfce4-terminal >/dev/null 2>&1; then exec xfce4-terminal; else exec xterm -bg '#1B0710' -fg '#F2D9E0'; fi";
        let def: &[(&str, Action)] = &[
            ("Mod+T", Spawn(term.into())),
            ("Mod+Return", Spawn(term.into())),
            ("Mod+D", Spawn("xyevi-shell launcher".into())),
            ("Mod+Q", CloseWindow),
            ("Mod+J", FocusNext),
            ("Mod+K", FocusPrev),
            ("Mod+Shift+J", MoveNext),
            ("Mod+Shift+K", MovePrev),
            ("Mod+R", SetMode(Mode::Tiling)),
            ("Mod+A", SetMode(Mode::Canvas)),
            ("Mod+S", SetMode(Mode::Scroll)),
            ("Mod+Shift+R", Reload),
            ("Mod+Shift+E", Quit),
        ];
        for (combo, action) in def {
            if let Some(b) = parse_combo(combo, action.clone()) {
                binds.push(b);
            }
        }
        // Mod+1..9 в†’ workspace N
        for i in 1..=9u32 {
            let combo = format!("Mod+{i}");
            if let Some(b) = parse_combo(&combo, Workspace(i)) {
                binds.push(b);
            }
        }
        XyeviConfig {
            mode: Mode::Tiling,
            gaps_inner: 8,
            gaps_outer: 12,
            border: 2,
            master_factor: 0.6,
            smart_gaps: true,
            workspaces: 9,
            colors: Colors::default(),
            binds,
        }
    }
}

/// Р Р°Р·РѕР±СЂР°С‚СЊ СЃС‚СЂРѕРєСѓ РєРѕРјР±РёРЅР°С†РёРё (`"Mod+Shift+Q"`) РІ Bind СЃ РґРµР№СЃС‚РІРёРµРј.
pub fn parse_combo(combo: &str, action: Action) -> Option<Bind> {
    let mut mods = ModMask::empty();
    let mut key = None;
    for part in combo.split('+') {
        match part.to_ascii_lowercase().as_str() {
            "mod" | "super" | "win" => mods |= ModMask::SUPER,
            "shift" => mods |= ModMask::SHIFT,
            "ctrl" | "control" => mods |= ModMask::CTRL,
            "alt" => mods |= ModMask::ALT,
            _ => key = Some(part.to_string()),
        }
    }
    key.map(|key| Bind { mods, key, action })
}

impl XyeviConfig {
    pub fn path() -> PathBuf {
        let base = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                PathBuf::from(home).join(".config")
            });
        base.join("xyevi").join("config.kdl")
    }

    pub fn load() -> Result<Self> {
        let path = Self::path();
        if path.exists() {
            let text = std::fs::read_to_string(&path)?;
            return Self::parse(&text);
        }
        // Системный конфиг (ставится пакетом xyevi/axyevsi-session) — если нет пользовательского.
        let system = PathBuf::from("/etc/xyevi/config.kdl");
        if system.exists() {
            let text = std::fs::read_to_string(&system)?;
            return Self::parse(&text);
        }
        Ok(Self::default())
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut cfg = Self::default();
        let doc: kdl::KdlDocument = text.parse()?;
        for node in doc.nodes() {
            match node.name().value() {
                "mode" => {
                    if let Some(arg) = node.entries().first() {
                        cfg.mode = parse_mode(arg.value().as_string().unwrap_or("tiling"));
                    }
                }
                "gaps" => {
                    // Р»РёР±Рѕ `gaps 8`, Р»РёР±Рѕ Р±Р»РѕРє { inner N; outer M }
                    if let Some(arg) = node.entries().first() {
                        if let Some(v) = arg.value().as_i64() {
                            cfg.gaps_inner = v as u32;
                            cfg.gaps_outer = v as u32;
                        }
                    }
                    if let Some(ch) = node.children() {
                        for c in ch.nodes() {
                            match c.name().value() {
                                "inner" => {
                                    if let Some(a) = c.entries().first() {
                                        cfg.gaps_inner = a.value().as_i64().unwrap_or(8) as u32;
                                    }
                                }
                                "outer" => {
                                    if let Some(a) = c.entries().first() {
                                        cfg.gaps_outer = a.value().as_i64().unwrap_or(12) as u32;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "border" => {
                    if let Some(arg) = node.entries().first() {
                        if let Some(v) = arg.value().as_i64() {
                            cfg.border = v as u32;
                        }
                    }
                    if let Some(ch) = node.children() {
                        for c in ch.nodes() {
                            match c.name().value() {
                                "width" => {
                                    if let Some(a) = c.entries().first() {
                                        cfg.border = a.value().as_i64().unwrap_or(2) as u32;
                                    }
                                }
                                "active" => {
                                    if let Some(a) = c.entries().first() {
                                        if let Some(s) = a.value().as_string() {
                                            cfg.colors.active = s.to_string();
                                        }
                                    }
                                }
                                "inactive" => {
                                    if let Some(a) = c.entries().first() {
                                        if let Some(s) = a.value().as_string() {
                                            cfg.colors.inactive = s.to_string();
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "layout" => {
                    if let Some(children) = node.children() {
                        for c in children.nodes() {
                            match c.name().value() {
                                "master_factor" => {
                                    if let Some(a) = c.entries().first() {
                                        cfg.master_factor = a.value().as_f64().unwrap_or(0.6);
                                    }
                                }
                                "smart_gaps" => {
                                    if let Some(a) = c.entries().first() {
                                        cfg.smart_gaps = a.value().as_bool().unwrap_or(true);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "workspaces" => {
                    if let Some(arg) = node.entries().first() {
                        cfg.workspaces = arg.value().as_i64().unwrap_or(9) as u32;
                    }
                }
                "binds" => {
                    if let Some(children) = node.children() {
                        cfg.binds.clear();
                        for c in children.nodes() {
                            let combo = c.name().value();
                            // Форма: "Mod+Q" { close-window }
                            if let Some(action) = c
                                .children()
                                .and_then(|ch| ch.nodes().first())
                                .and_then(parse_action)
                            {
                                if let Some(b) = parse_combo(combo, action) {
                                    cfg.binds.push(b);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(cfg)
    }
}

fn parse_mode(s: &str) -> Mode {
    match s {
        "canvas" => Mode::Canvas,
        "scroll" => Mode::Scroll,
        _ => Mode::Tiling,
    }
}

/// Р Р°Р·РѕР±СЂР°С‚СЊ РґРµР№СЃС‚РІРёРµ РёР· СѓР·Р»Р° `binds`.
fn parse_action(node: &kdl::KdlNode) -> Option<Action> {
    let name = node.name().value();
    let first = node.entries().first().and_then(|e| e.value().as_string());
    let first_int = node.entries().first().and_then(|e| e.value().as_i64());
    match name {
        "spawn" => first.map(|s| Action::Spawn(s.to_string())),
        "close-window" => Some(Action::CloseWindow),
        "focus-next" => Some(Action::FocusNext),
        "focus-prev" => Some(Action::FocusPrev),
        "move-next" => Some(Action::MoveNext),
        "move-prev" => Some(Action::MovePrev),
        "workspace" => first_int.map(|i| Action::Workspace(i as u32)),
        "move-to-workspace" => first_int.map(|i| Action::MoveToWorkspace(i as u32)),
        "mode" => first.map(|s| Action::SetMode(parse_mode(s))),
        "reload" => Some(Action::Reload),
        "quit" => Some(Action::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_has_binds_and_nine_workspaces() {
        let c = XyeviConfig::default();
        assert_eq!(c.workspaces, 9);
        // Mod+1..9 + Р±Р°Р·РѕРІС‹Рµ Р±РёРЅРґРѕРІ
        assert!(c.binds.len() >= 9);
        assert!(c
            .binds
            .iter()
            .any(|b| b.action == Action::Workspace(1)));
    }

    #[test]
    fn parse_full_kdl() {
        let text = r##"
            mode "canvas"
            gaps {
                inner 4
                outer 16
            }
            border {
                width 3
                active "#A83D5A"
                inactive "#240A12"
            }
            workspaces 5
            binds {
                "Mod+Return" {
                    spawn "alacritty"
                }
                "Mod+Q" {
                    close-window
                }
                "Mod+Shift+E" {
                    quit
                }
            }
        "##;
        let c = XyeviConfig::parse(text).unwrap();
        assert_eq!(c.mode, Mode::Canvas);
        assert_eq!(c.gaps_inner, 4);
        assert_eq!(c.gaps_outer, 16);
        assert_eq!(c.border, 3);
        assert_eq!(c.colors.active, "#A83D5A");
        assert_eq!(c.workspaces, 5);
        assert_eq!(c.binds.len(), 3);
        assert_eq!(c.binds[1].action, Action::CloseWindow);
        assert!(c.binds[0].mods.contains(ModMask::SUPER));
        assert!(c.binds[2].mods.contains(ModMask::SHIFT));
    }

    #[test]
    fn parse_shipped_config() {
        let text = include_str!("../config.kdl");
        let c = XyeviConfig::parse(text).unwrap_or_else(|e| panic!("{e:#?}"));
        assert_eq!(c.workspaces, 9);
        assert!(c.binds.len() >= 20);
        assert!(c.binds.iter().any(|b| b.action == Action::SetMode(Mode::Canvas)));
        assert!(c.binds.iter().any(|b| b.action == Action::MoveToWorkspace(1)));
        assert!(c.binds.iter().any(|b| matches!(&b.action, Action::Spawn(s) if s.contains("xfce4-terminal"))));
        assert!(c.binds.iter().any(|b| matches!(&b.action, Action::Spawn(s) if s == "xyevi-shell launcher")));
    }

    #[test]
    fn parse_combo_mods() {
        let b = parse_combo("Mod+Shift+Ctrl+Alt+Q", Action::Quit).unwrap();
        assert!(b.mods.contains(ModMask::SUPER));
        assert!(b.mods.contains(ModMask::SHIFT));
        assert!(b.mods.contains(ModMask::CTRL));
        assert!(b.mods.contains(ModMask::ALT));
        assert_eq!(b.key, "Q");
    }
}

