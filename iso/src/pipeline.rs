//! Конвейер сборки ISO-образа axyevsi.
//!
//! Стадии:
//!   1. `rootfs`   — собрать SquashFS из подготовленного корня системы (`--rootfs`);
//!   2. `live`     — уложить ядро, initramfs и rootfs.squashfs в дерево `live/`;
//!   3. `grub`     — сгенерировать `boot/grub/grub.cfg` и (при наличии) El Torito образ;
//!   4. `iso`      — упаковать дерево в ISO: встроенный Rust-генератор (`rust`) или
//!                   гибридный BIOS+UEFI через `xorriso`.
//!
//! Каждая стадия независима и пропускается флагом `--skip-*`, что позволяет гонять
//! конвейер частично (например, только упаковку уже готового staging-дерева).

use std::path::{Path, PathBuf};

use crate::iso9660::{self, BootSpec, Volume};
use crate::platform;
use crate::xorriso::{self, HybridIsoSpec};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// Встроенный генератор ISO 9660 + El Torito (без внешних утилит).
    Rust,
    /// Гибридный BIOS+UEFI ISO через xorriso (Linux-хост).
    Xorriso,
}

pub struct Config {
    pub work: PathBuf,        // рабочий каталог сборки
    pub out_iso: PathBuf,     // путь к образу
    pub volume_id: String,    // метка тома
    pub rootfs: Option<PathBuf>, // подготовленный корень системы (необязательно)
    /// Готовый El Torito BIOS-образ (копируется в boot/eltorito.img).
    pub eltorito: Option<PathBuf>,
    pub backend: Backend,
    pub skip_rootfs: bool,
    pub skip_iso: bool,
}

/// Точка входа: выполнить все стадии по плану, вернуть путь к образу (если собран).
pub fn run(cfg: &Config) -> Result<PathBuf, String> {
    let staging = cfg.work.join("iso-root");
    let stage_live = staging.join("live");
    let stage_boot_grub = staging.join("boot").join("grub");

    println!("==> axyevsi ISO build");
    println!("    work:     {}", cfg.work.display());
    println!("    staging:  {}", staging.display());
    println!("    out:      {}", cfg.out_iso.display());
    println!("    backend:  {}", match cfg.backend { Backend::Rust => "rust", Backend::Xorriso => "xorriso" });

    platform::fresh_dir(&staging)?;
    std::fs::create_dir_all(&stage_live).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&stage_boot_grub).map_err(|e| e.to_string())?;

    // ---- 1. rootfs -> squashfs ----
    let squash_dst = stage_live.join("rootfs.squashfs");
    if cfg.skip_rootfs {
        println!("--> [skip] rootfs squashfs");
        write_placeholder(&squash_dst, b"AXYEVSI-PLACEHOLDER-SQUASHFS")?;
    } else if let Some(root) = &cfg.rootfs {
        println!("--> squashfs: {}", root.display());
        platform::make_squashfs(root, &squash_dst)?;
    } else {
        println!("--> [warn] --rootfs не задан, кладу заглушку rootfs.squashfs");
        write_placeholder(&squash_dst, b"AXYEVSI-PLACEHOLDER-SQUASHFS")?;
    }

    // ---- 2. ядро и initramfs ----
    stage_kernel(cfg.rootfs.as_deref(), &stage_live)?;

    // ---- 3. grub.cfg ----
    let grub_cfg = stage_boot_grub.join("grub.cfg");
    std::fs::write(&grub_cfg, grub_cfg_text(&cfg.volume_id)).map_err(|e| e.to_string())?;
    println!("--> grub.cfg: {}", grub_cfg.display());

    // El Torito образ (BIOS). Приоритет: --eltorito файл → grub-mkstandalone.
    let eltorito = staging.join("boot").join("eltorito.img");
    if let Some(src) = &cfg.eltorito {
        if let Some(p) = eltorito.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::copy(src, &eltorito)
            .map_err(|e| format!("копирование El Torito {}: {e}", src.display()))?;
        println!("--> El Torito: {} -> {}", src.display(), eltorito.display());
    }
    let have_eltorito = build_eltorito(&staging, &eltorito)?;

    // os-release / метка
    std::fs::write(staging.join("axyevsi-release"), release_text(&cfg.volume_id))
        .map_err(|e| e.to_string())?;

    // ---- 4. ISO ----
    if cfg.skip_iso {
        println!("--> [skip] iso packaging; staging готов: {}", staging.display());
        return Ok(staging);
    }

    if let Some(dir) = cfg.out_iso.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }

    match cfg.backend {
        Backend::Rust => build_iso_rust(&staging, &cfg.out_iso, &cfg.volume_id, have_eltorito.then_some("boot/eltorito.img"))?,
        Backend::Xorriso => {
            let spec = HybridIsoSpec {
                staging: &staging,
                out_iso: &cfg.out_iso,
                volume_id: &cfg.volume_id,
                bios_boot: have_eltorito.then_some("boot/eltorito.img"),
                efi_boot: None,
            };
            xorriso::build_hybrid(&spec)?;
        }
    }

    let sz = std::fs::metadata(&cfg.out_iso).map(|m| m.len()).unwrap_or(0);
    println!("==> готово: {} ({:.1} МиБ)", cfg.out_iso.display(), sz as f64 / 1_048_576.0);
    Ok(cfg.out_iso.clone())
}

fn write_placeholder(path: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::write(path, data).map_err(|e| e.to_string())
}

/// Скопировать ядро и initramfs из rootfs (если есть), иначе заглушки.
fn stage_kernel(rootfs: Option<&Path>, live: &Path) -> Result<(), String> {
    let mut kernel_src = None;
    let mut initrd_src = None;
    if let Some(root) = rootfs {
        let boot = root.join("boot");
        if let Ok(rd) = std::fs::read_dir(&boot) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("vmlinuz") || name == "vmlinux" || name == "bzImage" {
                    kernel_src = Some(e.path());
                }
                if name.starts_with("initramfs") || name.starts_with("initrd") {
                    initrd_src = Some(e.path());
                }
            }
        }
    }

    match kernel_src {
        Some(src) => {
            std::fs::copy(&src, live.join("vmlinuz")).map_err(|e| e.to_string())?;
            println!("--> kernel: {}", src.display());
        }
        None => {
            write_placeholder(&live.join("vmlinuz"), b"AXYEVSI-PLACEHOLDER-VMLINUZ")?;
            println!("--> [warn] ядро не найдено (rootfs/boot/vmlinuz*), заглушка");
        }
    }
    match initrd_src {
        Some(src) => {
            std::fs::copy(&src, live.join("initramfs.img")).map_err(|e| e.to_string())?;
            println!("--> initramfs: {}", src.display());
        }
        None => {
            write_placeholder(&live.join("initramfs.img"), b"AXYEVSI-PLACEHOLDER-INITRAMFS")?;
            println!("--> [warn] initramfs не найден, заглушка");
        }
    }
    Ok(())
}

fn release_text(vol: &str) -> String {
    format!(
        "NAME=\"axyevsi\"\nID=axyevsi\nPRETTY_NAME=\"axyevsi Linux\"\nVERSION=\"0.1 (wine)\"\nHOME_URL=\"https://axyevsi.org\"\nAXY_ISO_LABEL=\"{vol}\"\n"
    )
}

fn grub_cfg_text(vol: &str) -> String {
    format!(
        "set default=0\n\
         set timeout=3\n\
         set gfxmode=auto\n\n\
         menuentry \"axyevsi live ({vol})\" {{\n\
         \x20   linux /live/vmlinuz quiet loglevel=3 rd.systemd.show_status=auto \\\n\
         \x20       rd.live.image root=live:CDLABEL={vol}\n\
         \x20   initrd /live/initramfs.img\n\
         }}\n\n\
         menuentry \"axyevsi live (safe mode)\" {{\n\
         \x20   linux /live/vmlinuz nomodeset \\\n\
         \x20       rd.live.image root=live:CDLABEL={vol}\n\
         \x20   initrd /live/initramfs.img\n\
         }}\n"
    )
}

/// Обеспечить наличие El Torito BIOS-образа. Если файл уже подготовлен в staging —
/// используется как есть; иначе пробуем собрать через grub-mkstandalone.
/// Возвращает true, если образ на месте.
fn build_eltorito(staging: &Path, out: &Path) -> Result<bool, String> {
    if out.exists() {
        println!("--> El Torito: используется подготовленный {}", out.display());
        return Ok(true);
    }
    if !platform::have_cmd("grub-mkstandalone") {
        println!("--> [warn] grub-mkstandalone нет — El Torito образ пропущен (только файловый ISO)");
        return Ok(false);
    }
    let grub_cfg = staging.join("boot").join("grub").join("grub.cfg");
    let embed = format!("boot/grub/grub.cfg={}", grub_cfg.display());
    let out_s = out.to_string_lossy().to_string();
    platform::run(
        "grub-mkstandalone",
        &[
            "-O",
            "i386-pc-eltorito",
            "-o",
            &out_s,
            "--modules=normal iso9660 linux",
            &format!("--install-modules=normal linux iso9660"),
            &embed,
        ],
    )
    .map_err(|e| format!("grub-mkstandalone: {e}"))?;
    Ok(out.exists())
}

/// Упаковать staging-дерево встроенным Rust-генератором ISO 9660 (+ El Torito).
pub fn build_iso_rust(staging: &Path, out_iso: &Path, vol_id: &str, bios: Option<&str>) -> Result<(), String> {
    println!("--> сканирую staging: {}", staging.display());
    let entries = platform::walk_entries(staging)?;
    println!("    файлов: {}", entries.len());

    let boot = bios.map(|p| {
        let size = entries
            .iter()
            .find(|e| e.path.eq_ignore_ascii_case(p))
            .map(|e| e.data.len())
            .unwrap_or(0);
        // Load size El Torito задаётся в 512-байтных секторах; минимум 4.
        let sector_count = ((size + 511) / 512).max(4).min(u16::MAX as usize) as u16;
        BootSpec {
            image_path: p.to_string(),
            load_segment: 0,
            sector_count,
        }
    });

    let volume = Volume {
        id: vol_id.to_string(),
        entries,
        boot,
    };
    let bytes = iso9660::build(&volume)?;
    std::fs::write(out_iso, &bytes).map_err(|e| format!("запись ISO: {e}"))?;
    Ok(())
}
