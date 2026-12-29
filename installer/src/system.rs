//! Системные операции установки. Абстрагированы трейтом, чтобы установщик
//! можно было прогонять в dry-run/тестах без реальных изменений на диске.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Параметры базовой конфигурации системы (шаг «Система» в мастере).
#[derive(Debug, Clone)]
pub struct SystemConfig {
    pub hostname: String,
    pub timezone: String,
    pub locale: String,
    pub keymap: String,
    /// Идентификатор окружения рабочего стола: xyevi|hyprland|niri|xfce.
    pub desktop: String,
}

impl Default for SystemConfig {
    fn default() -> Self {
        SystemConfig {
            hostname: "axyevsi".into(),
            timezone: "UTC".into(),
            locale: "en_US.UTF-8".into(),
            keymap: "us".into(),
            desktop: "xyevi".into(),
        }
    }
}

/// Локальный репозиторий на live-носителе (если есть) или GitHub-релиз.
pub fn default_repo() -> String {
    for cand in [
        "/run/initramfs/live/repo",
        "/run/archiso/bootmnt/repo",
        "/opt/axyevsi-repo",
    ] {
        if Path::new(cand).join("index.json").exists() {
            return format!("file://{cand}");
        }
    }
    "https://github.com/axyevsi/axyevsi-repo/releases/download/rolling".to_string()
}

/// Что установщик умеет делать с системой.
pub trait Installer {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()>;
    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()>;
    fn bootstrap_packages(&mut self, root: &Path, packages: &[String]) -> Result<()>;
    fn write_os_release(&mut self, root: &Path) -> Result<()>;
    fn configure_system(&mut self, root: &Path, cfg: &SystemConfig) -> Result<()>;
    fn create_user(&mut self, root: &Path, username: &str, password: &str) -> Result<()>;
    fn install_bootloader(&mut self, disk: &str, root: &Path) -> Result<()>;
    fn finalize(&mut self, root: &Path) -> Result<()>;
}

/// Раздел-устройство для диска: `/dev/sda` -> `/dev/sda3`, `/dev/nvme0n1` -> `/dev/nvme0n1p3`.
fn part(disk: &str, n: u32) -> String {
    if disk.contains("nvme") || disk.contains("mmcblk") {
        format!("{disk}p{n}")
    } else {
        format!("{disk}{n}")
    }
}

/// Экранирование строки для shell в одинарных кавычках.
fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn is_efi() -> bool {
    Path::new("/sys/firmware/efi").exists()
}

/// Реальная установка (требует root на Linux-хосте/ISO).
pub struct RealSystem {
    pub repo: String,
    pub dry: bool,
}

impl RealSystem {
    pub fn new(repo: String, dry: bool) -> Self {
        let repo = if repo.trim().is_empty() {
            default_repo()
        } else {
            repo
        };
        RealSystem { repo, dry }
    }

    fn sh(&self, cmd: &str) -> Result<()> {
        if self.dry {
            eprintln!("  [dry-run] {cmd}");
            return Ok(());
        }
        eprintln!("  $ {cmd}");
        let status = Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .env(
                "PATH",
                "/usr/local/sbin:/usr/local/bin:/usr/bin:/usr/sbin:/bin:/sbin",
            )
            .status()
            .with_context(|| format!("running: {cmd}"))?;
        if !status.success() {
            anyhow::bail!("command failed ({status}): {cmd}");
        }
        Ok(())
    }

    fn write_file(&self, root: &Path, rel: &str, content: &str) -> Result<()> {
        let path = root.join(rel);
        if self.dry {
            eprintln!("  [dry-run] write {}", path.display());
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let _ = std::fs::remove_file(&path);
        std::fs::write(&path, content).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    fn link(&self, root: &Path, rel: &str, target: &str) -> Result<()> {
        let path = root.join(rel);
        if self.dry {
            eprintln!("  [dry-run] symlink {} -> {}", path.display(), target);
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let _ = std::fs::remove_file(&path);
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, &path)
            .with_context(|| format!("symlink {} -> {}", path.display(), target))?;
        Ok(())
    }

    fn chroot(&self, root: &Path, cmd: &str) -> Result<()> {
        self.sh(&format!(
            "PATH=/usr/local/sbin:/usr/local/bin:/usr/bin:/usr/sbin:/bin:/sbin chroot {} /bin/sh -c {}",
            sq(&root.display().to_string()),
            sq(cmd)
        ))
    }

    /// Bind-монтирование /dev /proc /sys /run в целевой корень для chroot.
    fn bind_chroot(&self, root: &Path) -> Result<()> {
        for d in ["dev", "proc", "sys", "run"] {
            let p = root.join(d);
            if self.dry {
                eprintln!("  [dry-run] bind /{d} -> {}", p.display());
                continue;
            }
            std::fs::create_dir_all(&p)?;
            self.sh(&format!(
                "mountpoint -q {p} || mount --bind /{d} {p}",
                p = sq(&p.display().to_string())
            ))?;
        }
        let pts = root.join("dev/pts");
        if !self.dry {
            std::fs::create_dir_all(&pts)?;
            self.sh(&format!(
                "mountpoint -q {p} || mount --bind /dev/pts {p}",
                p = sq(&pts.display().to_string())
            ))?;
        }
        Ok(())
    }

    fn kernel_version(&self, root: &Path) -> Option<String> {
        let dir = root.join("usr/lib/modules");
        let mut vers: Vec<String> = std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        vers.sort();
        vers.pop()
    }

    fn make_initramfs(&self, root: &Path) -> Result<()> {
        let kver = match self.kernel_version(root) {
            Some(v) => v,
            None => anyhow::bail!("в целевой системе нет /usr/lib/modules/* (пакет linux не установлен)"),
        };
        let out = format!("/boot/initramfs-{kver}.img");
        self.chroot(
            root,
            &format!("dracut --force --kver {kver} {out}"),
        )
        .with_context(|| format!("генерация initramfs для ядра {kver}"))?;
        Ok(())
    }
}

impl Installer for RealSystem {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()> {
        let root_fs = match root_fs {
            "xfs" | "btrfs" => root_fs,
            _ => "ext4",
        };
        let efi = is_efi();
        let _ = self.sh(&format!("swapoff {} 2>/dev/null || true", part(disk, 2)));
        let _ = self.sh(&format!("umount -R /mnt/axyevsi 2>/dev/null || true"));
        self.sh(&format!("wipefs -af {disk}"))?;
        if efi {
            // GPT (UEFI): 1=ESP(512M), 2=swap(4G), 3=root(остальное).
            self.sh(&format!(
                "parted -s {disk} mklabel gpt \
                 mkpart ESP fat32 1MiB 513MiB set 1 esp on \
                 mkpart swap linux-swap 513MiB 4609MiB \
                 mkpart root {root_fs} 4609MiB 100%"
            ))?;
        } else {
            // GPT (BIOS): 1=bios_grub(2M), 2=swap(4G), 3=root(остальное).
            self.sh(&format!(
                "parted -s {disk} mklabel gpt \
                 mkpart bios_boot 1MiB 3MiB set 1 bios_grub on \
                 mkpart swap linux-swap 3MiB 4099MiB \
                 mkpart root {root_fs} 4099MiB 100%"
            ))?;
        }
        let _ = self.sh("partprobe 2>/dev/null || true; udevadm settle 2>/dev/null || true");
        let _ = self.sh("sleep 1");
        if efi {
            self.sh(&format!("mkfs.fat -F32 {}", part(disk, 1)))?;
        }
        self.sh(&format!(
            "mkswap {} && swapon {}",
            part(disk, 2),
            part(disk, 2)
        ))?;
        if root_fs == "xfs" {
            self.sh(&format!("mkfs.xfs -f {}", part(disk, 3)))?;
        } else if root_fs == "btrfs" {
            self.sh(&format!("mkfs.btrfs -f {}", part(disk, 3)))?;
        } else {
            self.sh(&format!("mkfs.ext4 -F -L axyevsi {}", part(disk, 3)))?;
        }
        Ok(())
    }

    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()> {
        let r = sq(&root.display().to_string());
        self.sh(&format!("mkdir -p {r}"))?;
        self.sh(&format!("mount {} {r}", part(disk, 3)))?;
        if is_efi() {
            let esp = sq(&root.join("boot/efi").display().to_string());
            self.sh(&format!("mkdir -p {esp}"))?;
            self.sh(&format!("mount {} {esp}", part(disk, 1)))?;
        }
        Ok(())
    }

    fn bootstrap_packages(&mut self, root: &Path, packages: &[String]) -> Result<()> {
        let r = sq(&root.display().to_string());
        let repo = sq(&self.repo);
        let list = packages.join(" ");
        self.sh(&format!(
            "AXY_ROOT={r} AXY_REPOS={repo} /usr/bin/axy sync"
        ))?;
        self.sh(&format!(
            "AXY_ROOT={r} AXY_REPOS={repo} /usr/bin/axy install {list}"
        ))?;
        Ok(())
    }

    fn write_os_release(&mut self, root: &Path) -> Result<()> {
        let content = "NAME=\"axyevsi\"\nID=axyevsi\nPRETTY_NAME=\"axyevsi Linux\"\nVERSION=\"0.2.1 (wine)\"\nVERSION_ID=\"0.2.1\"\nHOME_URL=\"https://axyevsi.org\"\nANSI_COLOR=\"1;35\"\n";
        self.write_file(root, "etc/os-release", content)
    }

    fn configure_system(&mut self, root: &Path, cfg: &SystemConfig) -> Result<()> {
        self.write_file(root, "etc/hostname", &format!("{}\n", cfg.hostname))?;
        self.write_file(
            root,
            "etc/hosts",
            &format!(
                "127.0.0.1\tlocalhost\n::1\t\tlocalhost\n127.0.1.1\t{}\n",
                cfg.hostname
            ),
        )?;
        self.write_file(root, "etc/locale.conf", &format!("LANG={}\n", cfg.locale))?;
        self.write_file(root, "etc/locale.gen", &format!("{} UTF-8\n", cfg.locale))?;
        self.write_file(
            root,
            "etc/vconsole.conf",
            &format!("KEYMAP={}\n", cfg.keymap),
        )?;
        self.write_file(root, "etc/axyevsi/session", &format!("{}\n", cfg.desktop))?;
        self.write_file(
            root,
            "etc/sudoers.d/10-wheel",
            "%wheel ALL=(ALL:ALL) ALL\n",
        )?;
        self.write_file(
            root,
            "etc/machine-id",
            "0123456789abcdef0123456789abcdef\n",
        )?;
        self.write_file(
            root,
            "etc/default/grub",
            "GRUB_DEFAULT=0\nGRUB_TIMEOUT=3\nGRUB_DISTRIBUTOR=\"axyevsi\"\nGRUB_CMDLINE_LINUX_DEFAULT=\"quiet loglevel=3\"\nGRUB_CMDLINE_LINUX=\"\"\nGRUB_DISABLE_OS_PROBER=true\n",
        )?;
        // Часовой пояс — симлинк на zoneinfo.
        let tz = format!("/usr/share/zoneinfo/{}", cfg.timezone);
        self.link(root, "etc/localtime", &tz)?;

        // Автозапуск графической сессии и отключение getty на tty1.
        self.link(
            root,
            "etc/systemd/system/default.target",
            "/usr/lib/systemd/system/graphical.target",
        )?;
        for want in ["graphical.target.wants", "multi-user.target.wants"] {
            self.link(
                root,
                &format!("etc/systemd/system/{want}/axyevsi-session.service"),
                "/usr/lib/systemd/system/axyevsi-session.service",
            )?;
        }
        self.link(root, "etc/systemd/system/getty@tty1.service", "/dev/null")?;

        self.bind_chroot(root)?;
        let _ = self.chroot(
            root,
            "mkdir -p /etc/ld.so.conf.d; command -v locale-gen >/dev/null 2>&1 && locale-gen || true",
        );
        let _ = self.chroot(root, "ldconfig 2>/dev/null || true");
        self.make_initramfs(root)?;
        Ok(())
    }

    fn create_user(&mut self, root: &Path, username: &str, password: &str) -> Result<()> {
        let u = sq(username);
        self.chroot(
            root,
            &format!(
                "for g in users wheel video audio render input; do getent group $g >/dev/null 2>&1 || groupadd -r $g 2>/dev/null || groupadd $g || true; done; id -u {u} >/dev/null 2>&1 || useradd -m -g users -G wheel,video,audio,render,input -s /usr/bin/bash {u}"
            ),
        )?;
        if !password.is_empty() {
            self.chroot(root, &format!("echo {} | chpasswd", sq(&format!("{username}:{password}"))))?;
        }
        Ok(())
    }

    fn install_bootloader(&mut self, disk: &str, root: &Path) -> Result<()> {
        self.bind_chroot(root)?;
        if is_efi() {
            self.chroot(
                root,
                "grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=axyevsi --recheck",
            )?;
        } else {
            self.chroot(
                root,
                &format!("grub-install --target=i386-pc --recheck {disk}"),
            )?;
        }
        self.chroot(root, "grub-mkconfig -o /boot/grub/grub.cfg")?;
        Ok(())
    }

    fn finalize(&mut self, root: &Path) -> Result<()> {
        let r = sq(&root.display().to_string());
        // fstab по смонтированным FS (генерируем один раз).
        self.sh(&format!(": > {r}/etc/fstab"))?;
        self.sh(&format!("genfstab -U {r} >> {r}/etc/fstab"))?;
        self.sh("sync")?;
        let _ = self.sh(&format!("umount -R {r}"));
        let _ = self.sh("swapoff -a 2>/dev/null || true");
        Ok(())
    }
}

/// Заглушка, которая ничего не делает — для dry-run в TUI по умолчанию.
pub struct DryRun {
    pub log: Vec<String>,
}

impl DryRun {
    pub fn new() -> Self {
        DryRun { log: Vec::new() }
    }
    fn rec(&mut self, s: &str) {
        eprintln!("  [dry-run] {s}");
        self.log.push(s.to_string());
    }
}

impl Default for DryRun {
    fn default() -> Self {
        Self::new()
    }
}

impl Installer for DryRun {
    fn partition_and_format(&mut self, disk: &str, root_fs: &str) -> Result<()> {
        self.rec(&format!("partition+format {disk} ({root_fs})"));
        Ok(())
    }
    fn mount_target(&mut self, disk: &str, root: &Path) -> Result<()> {
        self.rec(&format!("mount {disk} -> {}", root.display()));
        Ok(())
    }
    fn bootstrap_packages(&mut self, root: &Path, packages: &[String]) -> Result<()> {
        self.rec(&format!(
            "axy install {} -> {}",
            packages.join(", "),
            root.display()
        ));
        Ok(())
    }
    fn write_os_release(&mut self, root: &Path) -> Result<()> {
        self.rec(&format!("write {}/etc/os-release", root.display()));
        Ok(())
    }
    fn configure_system(&mut self, root: &Path, cfg: &SystemConfig) -> Result<()> {
        self.rec(&format!(
            "configure {} (host={} tz={} locale={} keymap={} desktop={})",
            root.display(),
            cfg.hostname,
            cfg.timezone,
            cfg.locale,
            cfg.keymap,
            cfg.desktop
        ));
        Ok(())
    }
    fn create_user(&mut self, _root: &Path, user: &str, _pw: &str) -> Result<()> {
        self.rec(&format!("create user {user}"));
        Ok(())
    }
    fn install_bootloader(&mut self, disk: &str, root: &Path) -> Result<()> {
        self.rec(&format!("bootloader on {disk} (root {})", root.display()));
        Ok(())
    }
    fn finalize(&mut self, root: &Path) -> Result<()> {
        self.rec(&format!("fstab + finalize {}", root.display()));
        Ok(())
    }
}

/// Список дисков (Linux): /sys/block, отфильтрованный до реальных устройств.
/// Возвращает (имя, размер_ГБ, модель).
pub fn detect_disks_detailed() -> Vec<(String, Option<u64>, String)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/sys/block") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("loop")
                || name.starts_with("ram")
                || name.starts_with("dm-")
                || name.starts_with("sr")
                || name.starts_with("fd")
                || name.starts_with("zram")
                || name.starts_with("nbd")
            {
                continue;
            }
            // Размер в 512-байтных секторах.
            let size_gb = std::fs::read_to_string(format!("/sys/block/{name}/size"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|sectors| sectors * 512 / 1_000_000_000);
            if size_gb == Some(0) {
                continue;
            }
            let model = std::fs::read_to_string(format!("/sys/block/{name}/device/model"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            out.push((format!("/dev/{name}"), size_gb, model));
        }
    }
    out.sort();
    out
}

/// Упрощённый список дисков (только имена устройств) для TUI-списка.
pub fn detect_disks() -> Vec<String> {
    detect_disks_detailed()
        .into_iter()
        .map(|(dev, _, _)| dev)
        .collect()
}

/// Куда по умолчанию монтировать будущую систему.
pub fn default_root() -> PathBuf {
    PathBuf::from("/mnt/axyevsi")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitions_naming_for_sata_and_nvme() {
        assert_eq!(part("/dev/sda", 3), "/dev/sda3");
        assert_eq!(part("/dev/nvme0n1", 1), "/dev/nvme0n1p1");
        assert_eq!(part("/dev/mmcblk0", 2), "/dev/mmcblk0p2");
    }

    #[test]
    fn dry_run_records_all_steps() {
        let mut d = DryRun::new();
        let root = Path::new("/mnt/axyevsi");
        d.partition_and_format("/dev/sda", "ext4").unwrap();
        d.mount_target("/dev/sda", root).unwrap();
        d.bootstrap_packages(root, &["glibc".into(), "bash".into()]).unwrap();
        d.write_os_release(root).unwrap();
        d.configure_system(root, &SystemConfig::default()).unwrap();
        d.create_user(root, "user", "pw").unwrap();
        d.install_bootloader("/dev/sda", root).unwrap();
        d.finalize(root).unwrap();
        assert_eq!(d.log.len(), 8);
        assert!(d.log[2].contains("glibc"));
    }

    #[test]
    fn default_config_is_sane() {
        let c = SystemConfig::default();
        assert_eq!(c.hostname, "axyevsi");
        assert_eq!(c.locale, "en_US.UTF-8");
        assert!(!c.timezone.is_empty());
        assert!(!c.keymap.is_empty());
        assert_eq!(c.desktop, "xyevi");
    }

    #[test]
    fn shell_quote_escapes() {
        assert_eq!(sq("a'b"), "'a'\\''b'");
    }
}
