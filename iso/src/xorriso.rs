//! Обёртка над `xorriso` для сборки гибридного BIOS+UEFI ISO с El Torito из готового
//! staged-дерева. Используется, когда проект собирается на Linux-хосте (или в build-контейнере),
//! где доступны xorriso, grub-mkstandalone, mtools.

use std::path::Path;

use crate::platform::{have_cmd, run};

pub struct HybridIsoSpec<'a> {
    pub staging: &'a Path,  // дерево файлов ISO (live/, grub/, etc.)
    pub out_iso: &'a Path,  // путь к результирующему .iso
    pub volume_id: &'a str, // метка тома (до 32 символов)
    /// Путь внутри staging к BIOS-boot образу (например `boot/eltorito.img`).
    pub bios_boot: Option<&'a str>,
    /// Путь внутри staging к EFI-boot образу (например `boot/efi.img`).
    pub efi_boot: Option<&'a str>,
}

/// Собрать гибридный ISO через xorriso. Требует xorriso на хосте.
pub fn build_hybrid(spec: &HybridIsoSpec) -> Result<(), String> {
    if !have_cmd("xorriso") {
        return Err("xorriso не найден (пакет xorriso)".into());
    }
    let staging = spec.staging.to_string_lossy().to_string();
    let out = spec.out_iso.to_string_lossy().to_string();

    // Параметры El Torito.
    let mut bootargs = String::new();
    if let Some(b) = spec.bios_boot {
        bootargs.push_str(&format!(
            "-b {} -no-emul-boot -boot-load-size 4 -boot-info-table ",
            b
        ));
    }
    if let Some(e) = spec.efi_boot {
        bootargs.push_str(&format!("-eltorito-alt-boot -e {} -no-emul-boot ", e));
    }

    let mut args: Vec<String> = vec![
        "-as".into(),
        "mkisofs".into(),
        "-o".into(),
        out.clone(),
        "-V".into(),
        spec.volume_id.to_string(),
        "-R".into(),
        "-J".into(),
        "-joliet-long".into(),
    ];
    if !bootargs.is_empty() {
        args.extend(bootargs.split_whitespace().map(|s| s.to_string()));
    }
    if spec.efi_boot.is_some() {
        args.push("-isohybrid-gpt-basdat".into());
    }
    args.push(staging);

    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run("xorriso", &refs)?;
    Ok(())
}

/// Сделать `boot-info-table` (правка El Torito образа) — обычно выполняет xorriso сам,
/// но при ручном пути вызываем явно.
pub fn patch_boot_info(image: &Path) -> Result<(), String> {
    if !have_cmd("xorriso") {
        return Err("xorriso не найден".into());
    }
    let p = image.to_string_lossy().to_string();
    run("xorriso", &["-as", "mkisofs", "-boot-info-table", "-o", &p, &p])
}
