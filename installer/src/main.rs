//! axyevsi-installer — установщик системы.
//!
//! По умолчанию запускает интерактивный TUI-мастер (ratatui). Также есть
//! неинтерактивные подкоманды для отладки/скриптов.

mod desktops;
mod system;
mod tui;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "axyevsi-installer", version, about = "Установщик axyevsi Linux")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Запустить интерактивный TUI-мастер.
    Tui {
        /// Выполнять реальные операции на диске (нужен root). По умолчанию dry-run.
        #[arg(long)]
        real: bool,
    },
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
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        None | Some(Cmd::Tui { .. }) => {
            let real = match &cli.cmd {
                Some(Cmd::Tui { real }) => *real,
                _ => false,
            };
            tui::run(real)
        }
        Some(Cmd::Desktops) => {
            println!("{:<10} {:<11} {}", "ID", "ТИП", "ОПИСАНИЕ");
            for d in desktops::desktops() {
                println!("{:<10} {:<11} {}", d.id, d.kind, d.summary);
            }
            Ok(())
        }
        Some(Cmd::Plan { de, root }) => {
            let entry = desktops::desktops()
                .into_iter()
                .find(|d| d.id == de)
                .ok_or_else(|| anyhow::anyhow!("неизвестный DE: {de}"))?;
            println!("# план установки axyevsi → {}", root.display());
            println!("# DE: {} ({}) — {}", entry.name, entry.id, entry.summary);
            println!("# базовые пакеты:");
            for p in desktops::base_packages() {
                println!("  + {p}");
            }
            println!("# пакеты DE:");
            for p in &entry.packages {
                println!("  + {p}");
            }
            Ok(())
        }
    }
}
