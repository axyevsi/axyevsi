//! axyiso — сборщик ISO-образов для axyevsi Linux.
//!
//! Возможности:
//!   * Встроенный генератор ISO 9660 Level 2 + El Torito (El Torito BIOS) на чистом Rust —
//!     не требует mkisofs/xorriso, полностью тестируем.
//!   * Гибридный BIOS+UEFI образ через xorriso (`--backend xorriso`, Linux-хост).
//!   * Конвейер: rootfs → squashfs → live/ (ядро, initramfs) → grub.cfg → ISO.
//!
//! Примеры:
//!   axyiso build --out out/axyevsi.iso
//!   axyiso build --rootfs /mnt/axyevsi --out out/axyevsi.iso --backend xorriso
//!   axyiso info-format

pub mod iso9660;
pub mod pipeline;
pub mod platform;
pub mod xorriso;

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use pipeline::{Backend, Config};

#[derive(Parser)]
#[command(name = "axyiso", version, about = "Сборщик ISO-образов axyevsi")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Собрать ISO-образ по конвейеру.
    Build {
        /// Рабочий каталог сборки (staging).
        #[arg(long, default_value = "iso/work")]
        work: PathBuf,
        /// Путь к результирующему ISO.
        #[arg(long, default_value = "iso/out/axyevsi.iso")]
        out: PathBuf,
        /// Метка тома ISO.
        #[arg(long, default_value = "AXYEVSI_WINE")]
        label: String,
        /// Готовый корень системы для SquashFS (обычно /mnt/axyevsi после bootstrap).
        #[arg(long)]
        rootfs: Option<PathBuf>,
        /// Готовый El Torito BIOS-образ (grub i386-pc-eltorito) для загрузочного ISO.
        #[arg(long)]
        eltorito: Option<PathBuf>,
        /// Бэкенд упаковки: rust (встроенный) | xorriso (гибрид BIOS+UEFI).
        #[arg(long, default_value = "rust")]
        backend: String,
        /// Не собирать squashfs (использовать заглушку).
        #[arg(long)]
        skip_rootfs: bool,
        /// Только подготовить staging, не упаковывать ISO.
        #[arg(long)]
        skip_iso: bool,
    },
    /// Упаковать готовое staging-дерево встроенным Rust-генератором ISO 9660.
    Pack {
        /// Каталог staging, содержимое которого станет корнем ISO.
        staging: PathBuf,
        /// Путь к результирующему ISO.
        #[arg(long, default_value = "iso/out/axyevsi.iso")]
        out: PathBuf,
        /// Метка тома ISO (ровно до 32 символов, [A-Z0-9_]).
        #[arg(long, default_value = "AXYEVSI_WINE")]
        label: String,
        /// Путь к El Torito BIOS-образу внутри staging (напр. boot/isolinux/isolinux.bin).
        #[arg(long)]
        eltorito: Option<String>,
    },
    /// Показать сведения о формате образа.
    InfoFormat,
}

fn main() {
    let cli = Cli::parse();
    let res = match cli.cmd {
        Cmd::Build {
            work,
            out,
            label,
            rootfs,
            eltorito,
            backend,
            skip_rootfs,
            skip_iso,
        } => {
            let backend = match backend.as_str() {
                "rust" => Backend::Rust,
                "xorriso" => Backend::Xorriso,
                other => {
                    eprintln!("неизвестный бэкенд: {other} (ожидается rust|xorriso)");
                    std::process::exit(2);
                }
            };
            let cfg = Config {
                work,
                out_iso: out,
                volume_id: label,
                rootfs,
                eltorito,
                backend,
                skip_rootfs,
                skip_iso,
            };
            pipeline::run(&cfg).map(|_| ())
        }
        Cmd::Pack {
            staging,
            out,
            label,
            eltorito,
        } => (|| -> Result<(), String> {
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            pipeline::build_iso_rust(&staging, &out, &label, eltorito.as_deref())
        })(),
        Cmd::InfoFormat => {
            print_format_info();
            Ok(())
        }
    };
    if let Err(e) = res {
        eprintln!("ошибка: {e}");
        std::process::exit(1);
    }
}

fn print_format_info() {
    println!("ISO-формат axyevsi (встроенный генератор):");
    println!("  * ISO 9660 Level 2, верхний регистр, таблицы путей L и M");
    println!("  * Основной том (PVD): сектор 16; терминатор: следующий");
    println!("  * El Torito BIOS (no-emulation) при наличии boot/eltorito.img");
    println!("  * Раскладка: 16..N — системная зона, затем path tables, каталоги, файлы");
    println!("  * Лимит: без Rock Ridge/Joliet (совместимо, но имена в верхнем регистре)");
    println!();
    println!("Для гибридного BIOS+UEFI используйте --backend xorriso (Linux-хост).");
}
