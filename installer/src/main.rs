//! axyevsi-installer — установщик системы.
//!
//! По умолчанию запускает интерактивный TUI-мастер (ratatui). Также есть
//! неинтерактивные подкоманды для отладки/скриптов и автоматизации.

mod desktops;
mod gui;
mod system;
mod tui;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use system::{DryRun, Installer, RealSystem, SystemConfig};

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
    /// Запустить графический мастер установки (Slint, X11/Wayland).
    Gui {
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
    /// Неинтерактивная установка из аргументов командной строки.
    Install(InstallArgs),
}

#[derive(clap::Args)]
struct InstallArgs {
    /// Диск для установки, напр. /dev/sda.
    #[arg(long)]
    disk: String,
    /// Идентификатор DE/WM: hyprland|niri|vxwm|xfce|xyevi.
    #[arg(long, default_value = "xyevi")]
    de: String,
    /// Файловая система корня: ext4|xfs|btrfs.
    #[arg(long, default_value = "ext4")]
    fs: String,
    /// Каталог-корень будущей системы (точка монтирования).
    #[arg(long, default_value = "/mnt/axyevsi")]
    root: PathBuf,
    /// Имя пользователя.
    #[arg(long, default_value = "user")]
    user: String,
    /// Пароль пользователя.
    #[arg(long)]
    password: Option<String>,
    /// Имя хоста.
    #[arg(long)]
    hostname: Option<String>,
    /// Часовой пояс (например Europe/Moscow).
    #[arg(long)]
    timezone: Option<String>,
    /// Локаль (например ru_RU.UTF-8).
    #[arg(long)]
    locale: Option<String>,
    /// Раскладка клавиатуры (us, ru).
    #[arg(long)]
    keymap: Option<String>,
    /// Репозиторий axy для установки пакетов (по умолчанию — локальный на ISO или GitHub-релиз).
    #[arg(long, default_value = "")]
    repo: String,
    /// Выполнять реальные операции (нужен root). Иначе dry-run.
    #[arg(long)]
    real: bool,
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
        Some(Cmd::Gui { real }) => gui::run(real),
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
        Some(Cmd::Install(args)) => run_install(args),
    }
}

fn run_install(args: InstallArgs) -> Result<()> {
    let entry = desktops::desktops()
        .into_iter()
        .find(|d| d.id == args.de)
        .ok_or_else(|| anyhow::anyhow!("неизвестный DE: {}", args.de))?;

    let mut packages = desktops::base_packages();
    packages.extend(entry.packages.iter().cloned());

    let cfg = SystemConfig {
        hostname: args.hostname.unwrap_or_else(|| "axyevsi".into()),
        timezone: args.timezone.unwrap_or_else(|| "UTC".into()),
        locale: args.locale.unwrap_or_else(|| "en_US.UTF-8".into()),
        keymap: args.keymap.unwrap_or_else(|| "us".into()),
        desktop: entry.id.clone(),
    };
    let password = args.password.unwrap_or_default();

    println!("== установка axyevsi ==");
    println!("  диск:   {}", args.disk);
    println!("  ФС:     {}", args.fs);
    println!("  DE/WM:  {} ({})", entry.name, entry.id);
    println!("  root:   {}", args.root.display());
    println!("  host:   {}  tz: {}  locale: {}  keymap: {}", cfg.hostname, cfg.timezone, cfg.locale, cfg.keymap);
    println!("  пакетов: {}", packages.len());
    println!("  режим:  {}", if args.real { "РЕАЛЬНО" } else { "dry-run" });

    let mut sys: Box<dyn Installer> = if args.real {
        Box::new(RealSystem::new(args.repo.clone(), false))
    } else {
        Box::new(DryRun::new())
    };

    let root = args.root.clone();
    sys.partition_and_format(&args.disk, &args.fs)?;
    sys.mount_target(&args.disk, &root)?;
    sys.bootstrap_packages(&root, &packages)?;
    sys.write_os_release(&root)?;
    sys.configure_system(&root, &cfg)?;
    sys.create_user(&root, &args.user, &password)?;
    sys.install_bootloader(&args.disk, &root)?;
    sys.finalize(&root)?;

    println!("== готово ==");
    Ok(())
}
