//! axyevsi-installer — установщик системы.
//!
//! Каркас: разбор аргументов, каталог доступных DE, генерация плана установки.
//! Дальнейшие шаги (Фаза 3): разметка диска, chroot-bootstrap через `axy`,
//! установка загрузчика, копирование конфигов DE/WM.

use anyhow::Result;
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;

#[derive(Parser)]
#[command(name = "axyevsi-installer", version, about = "Установщик axyevsi Linux")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Показать список доступных окружений рабочего стола / WM.
    Desktops,
    /// Сгенерировать план установки для выбранного DE (без изменений на диске).
    Plan {
        /// Идентификатор DE: hyprland|niri|vxwm|xfce|xyevi
        de: String,
        /// Каталог-корень будущей системы.
        #[arg(long, default_value = "/mnt/axyevsi")]
        root: PathBuf,
    },
    /// Выполнить установку (Фаза 3, каркас: только bootstrap-пакеты).
    Install {
        de: String,
        #[arg(long, default_value = "/mnt/axyevsi")]
        root: PathBuf,
        /// Не задавать вопросы.
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub kind: String, // "compositor" | "wm" | "de"
    pub packages: Vec<String>,
    pub session: Option<String>,
}

pub fn desktops() -> Vec<DesktopEntry> {
    vec![
        DesktopEntry {
            id: "xyevi".into(),
            name: "xyevi (наш WM, X11, 3 режима)".into(),
            kind: "wm".into(),
            packages: vec!["xyevi".into(), "xyevi-shell".into(), "xorg-server".into(), "xorg-xinit".into(), "axyevsi-artwork".into()],
            session: Some("xyevi.desktop".into()),
        },
        DesktopEntry {
            id: "hyprland".into(),
            name: "Hyprland (Wayland, динамический тайлинг)".into(),
            kind: "compositor".into(),
            packages: vec!["hyprland".into(), "wayland".into(), "hyprpaper".into(), "quickshell".into(), "axyevsi-artwork".into()],
            session: Some("hyprland.desktop".into()),
        },
        DesktopEntry {
            id: "niri".into(),
            name: "Niri (Wayland, прокручиваемый тайлинг)".into(),
            kind: "compositor".into(),
            packages: vec!["niri".into(), "wayland".into(), "quickshell".into(), "axyevsi-artwork".into()],
            session: Some("niri.desktop".into()),
        },
        DesktopEntry {
            id: "vxwm".into(),
            name: "vxwm (dwm-форк, X11, бесконечные теги)".into(),
            kind: "wm".into(),
            packages: vec!["vxwm".into(), "xorg-server".into(), "xorg-xinit".into(), "axyevsi-artwork".into()],
            session: Some("vxwm.desktop".into()),
        },
        DesktopEntry {
            id: "xfce".into(),
            name: "XFCE (классический DE, X11)".into(),
            kind: "de".into(),
            packages: vec!["xfce4".into(), "xfce4-goodies".into(), "lightdm".into(), "axyevsi-artwork".into()],
            session: Some("xfce.desktop".into()),
        },
    ]
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Desktops => {
            println!("{:<10} {:<8} {}", "ID", "ТИП", "ОПИСАНИЕ");
            for d in desktops() {
                println!("{:<10} {:<8} {}", d.id, d.kind, d.name);
            }
        }
        Cmd::Plan { de, root } => {
            let entry = desktops()
                .into_iter()
                .find(|d| d.id == de)
                .ok_or_else(|| anyhow::anyhow!("неизвестный DE: {de}"))?;
            let base = vec!["glibc", "systemd", "linux", "axy", "bash", "coreutils"];
            println!("# план установки axyevsi → {}", root.display());
            println!("# DE: {} ({})", entry.name, entry.id);
            println!("# базовые пакеты:");
            for p in &base {
                println!("  + {p}");
            }
            println!("# пакеты DE:");
            for p in &entry.packages {
                println!("  + {p}");
            }
        }
        Cmd::Install { de, root, yes } => {
            let entry = desktops()
                .into_iter()
                .find(|d| d.id == de)
                .ok_or_else(|| anyhow::anyhow!("неизвестный DE: {de}"))?;
            if !yes {
                println!(
                    "Будут установлены DE '{}' и базовые пакеты в {}. Продолжить? [y/N]",
                    entry.id,
                    root.display()
                );
            }
            std::fs::create_dir_all(&root)?;
            // Каркас: вызываем axy с AXY_ROOT=root для установки базового набора.
            let mut pkgs = vec![
                "glibc", "systemd", "linux", "axy", "bash", "coreutils",
            ];
            pkgs.extend(entry.packages.iter().map(String::as_str));
            let status = Command::new("axy")
                .env("AXY_ROOT", &root)
                .arg("install")
                .args(&pkgs)
                .status();
            match status {
                Ok(s) if s.success() => println!("Установка завершена."),
                Ok(_) => anyhow::bail!("axy завершился с ошибкой"),
                Err(e) => anyhow::bail!("не удалось запустить axy: {e}"),
            }
        }
    }
    Ok(())
}
