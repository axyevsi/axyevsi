//! KDL-конфигурация xyevi (`~/.config/xyevi/config.kdl`).
//!
//! Пример:
//! ```kdl
//! mode "tiling"
//! gaps 8
//! border 2
//! layout {
//!     master_factor 0.6
//!     smart_gaps true
//! }
//! ```
//!
//! Горячие клавиши (Niri-like) задаются блоком `binds` — разворачивается в Фазе 4.

use crate::layout::Mode;
use anyhow::Result;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct XyeviConfig {
    pub mode: Mode,
    pub gaps: u32,
    pub border: u32,
    pub master_factor: f64,
    pub smart_gaps: bool,
}

impl Default for XyeviConfig {
    fn default() -> Self {
        XyeviConfig {
            mode: Mode::Tiling,
            gaps: 8,
            border: 2,
            master_factor: 0.6,
            smart_gaps: true,
        }
    }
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
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(&path)?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut cfg = Self::default();
        let doc: kdl::KdlDocument = text.parse()?;
        for node in doc.nodes() {
            match node.name().value() {
                "mode" => {
                    if let Some(arg) = node.entries().first() {
                        let v = arg.value().as_string().unwrap_or("tiling");
                        cfg.mode = match v {
                            "canvas" => Mode::Canvas,
                            "scroll" => Mode::Scroll,
                            _ => Mode::Tiling,
                        };
                    }
                }
                "gaps" => {
                    if let Some(arg) = node.entries().first() {
                        cfg.gaps = arg.value().as_i64().unwrap_or(8) as u32;
                    }
                }
                "border" => {
                    if let Some(arg) = node.entries().first() {
                        cfg.border = arg.value().as_i64().unwrap_or(2) as u32;
                    }
                }
                "layout" => {
                    if let Some(children) = node.children() {
                        for c in children.nodes() {
                            match c.name().value() {
                                "master_factor" => {
                                    if let Some(a) = c.entries().first() {
                                        cfg.master_factor =
                                            a.value().as_f64().unwrap_or(0.6);
                                    }
                                }
                                "smart_gaps" => {
                                    if let Some(a) = c.entries().first() {
                                        cfg.smart_gaps =
                                            a.value().as_bool().unwrap_or(true);
                                    }
                                }
                                _ => {}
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
