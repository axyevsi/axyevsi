//! Графический установщик axyevsi (Slint, тема wine).
//! Использует тот же бэкенд `Installer`, что и TUI: dry-run по умолчанию,
//! реальная установка — при `--real` (или переключателе на шаге «Диск»).

use crate::desktops;
use crate::system::{detect_disks_detailed, DryRun, Installer, RealSystem, SystemConfig};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

slint::include_modules!();

#[derive(Clone)]
struct DiskRow {
    id: String,
    size: String,
    model: String,
    selected: bool,
}

#[derive(Clone)]
struct DesktopRow {
    id: String,
    name: String,
    kind: String,
    summary: String,
    packages: usize,
    icon: String,
    selected: bool,
}

#[derive(Clone)]
struct ExtraRow {
    id: String,
    name: String,
    hint: String,
    checked: bool,
}

struct GuiData {
    disks: Vec<DiskRow>,
    desktops: Vec<DesktopRow>,
    extras: Vec<ExtraRow>,
    selected_disk: String,
    selected_de: String,
}

enum Ev {
    Progress(f32, String, String),
    Log(String),
    Done(bool, String),
}

fn load_logo() -> slint::Image {
    for p in [
        "/usr/share/axyevsi/logo.png",
        "/usr/share/axyevsi/icons/axyevsi-app-256.png",
        "/opt/axyroot/usr/share/axyevsi/logo.png",
        "branding/logo.png",
    ] {
        if let Ok(img) = slint::Image::load_from_path(std::path::Path::new(p)) {
            return img;
        }
    }
    slint::Image::default()
}

fn desktop_icon(id: &str) -> &'static str {
    match id {
        "xyevi" => "M 12 3 L 14.5 9.5 L 21 12 L 14.5 14.5 L 12 21 L 9.5 14.5 L 3 12 L 9.5 9.5 Z",
        "hyprland" => "M 12 3 L 21 8 V 16 L 12 21 L 3 16 V 8 Z M 3 8 L 12 13 L 21 8 M 12 13 V 21",
        "niri" => "M 4 6 H 12 V 18 H 4 Z M 15 6 H 20 V 11 H 15 Z M 15 14 H 20 V 18 H 15 Z",
        "vxwm" => "M 3 4 H 10 V 20 H 3 Z M 12 4 H 21 V 12 H 12 Z M 12 14 H 21 V 20 H 12 Z",
        "xfce" => "M 3 5 H 21 V 19 H 3 Z M 3 9 H 21 M 8 19 V 9",
        _ => "M 3 5 H 21 V 19 H 3 Z",
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "wm" => "оконный менеджер",
        "compositor" => "композитор Wayland",
        "de" => "рабочее окружение",
        _ => "окружение",
    }
}

fn disk_rows() -> Vec<DiskRow> {
    let mut rows: Vec<DiskRow> = detect_disks_detailed()
        .into_iter()
        .filter(|(dev, _, _)| {
            let n = dev.trim_start_matches("/dev/");
            !(n.starts_with("sr") || n.starts_with("zram") || n.starts_with("loop"))
        })
        .map(|(dev, gb, model)| DiskRow {
            size: gb
                .map(|g| format!("{g} ГБ"))
                .unwrap_or_else(|| "—".to_string()),
            model: if model.is_empty() {
                "Системный накопитель".to_string()
            } else {
                model
            },
            id: dev,
            selected: false,
        })
        .collect();
    if rows.is_empty() {
        rows.push(DiskRow {
            id: "/dev/sda".into(),
            size: "—".into(),
            model: "Демонстрационный диск (dry-run)".into(),
            selected: false,
        });
    }
    rows
}

fn push_models(ui: &InstallerWindow, data: &GuiData) {
    let disks: Vec<DiskItem> = data
        .disks
        .iter()
        .map(|d| DiskItem {
            id: d.id.clone().into(),
            title: d.id.clone().into(),
            size: d.size.clone().into(),
            model: d.model.clone().into(),
            selected: d.selected,
        })
        .collect();
    ui.set_disks(ModelRc::from(Rc::new(VecModel::from(disks))));

    let desktops: Vec<DesktopItem> = data
        .desktops
        .iter()
        .map(|d| DesktopItem {
            id: d.id.clone().into(),
            name: d.name.clone().into(),
            kind: d.kind.clone().into(),
            summary: d.summary.clone().into(),
            packages: d.packages as i32,
            icon: d.icon.clone().into(),
            selected: d.selected,
        })
        .collect();
    ui.set_desktops(ModelRc::from(Rc::new(VecModel::from(desktops))));

    let extras: Vec<ExtraItem> = data
        .extras
        .iter()
        .map(|e| ExtraItem {
            id: e.id.clone().into(),
            name: e.name.clone().into(),
            hint: e.hint.clone().into(),
            checked: e.checked,
        })
        .collect();
    ui.set_extras(ModelRc::from(Rc::new(VecModel::from(extras))));
}

fn update_package_count(ui: &InstallerWindow, data: &GuiData) {
    let de_pkgs = data
        .desktops
        .iter()
        .find(|d| d.id == data.selected_de)
        .map(|d| d.packages)
        .unwrap_or(0);
    let extra_pkgs: usize = data
        .extras
        .iter()
        .filter(|e| e.checked)
        .map(|e| e.hint.matches(',').count() + 1)
        .sum();
    let g = ui.global::<InstallerState>();
    g.set_package_count((desktops::base_packages().len() + de_pkgs + extra_pkgs) as i32);
}

fn selected_packages(data: &GuiData) -> Vec<String> {
    let mut pkgs = desktops::base_packages();
    if let Some(d) = data.desktops.iter().find(|d| d.id == data.selected_de) {
        if let Some(entry) = desktops::desktops().into_iter().find(|e| e.id == d.id) {
            pkgs.extend(entry.packages.iter().cloned());
        }
    }
    for g in desktops::extra_groups() {
        if data.extras.iter().any(|e| e.id == g.id && e.checked) {
            pkgs.extend(g.packages.iter().cloned());
        }
    }
    pkgs.sort();
    pkgs.dedup();
    pkgs
}

pub fn run(gui_real: bool) -> anyhow::Result<()> {
    let ui = InstallerWindow::new()?;
    ui.set_logo(load_logo());

    let mut disks = disk_rows();
    let first_disk = disks[0].id.clone();
    disks[0].selected = true;

    let extra_defs = desktops::extra_groups();
    let extras: Vec<ExtraRow> = extra_defs
        .iter()
        .map(|g| ExtraRow {
            id: g.id.to_string(),
            name: g.name.to_string(),
            hint: g.packages.join(", "),
            // По умолчанию: сеть, звук и шрифты — разумный минимум для рабочего стола.
            checked: matches!(g.id, "apps" | "net" | "audio" | "fonts"),
        })
        .collect();

    let base_len = desktops::base_packages().len();
    let mut desktop_rows: Vec<DesktopRow> = desktops::desktops()
        .into_iter()
        .map(|d| DesktopRow {
            icon: desktop_icon(&d.id).to_string(),
            selected: d.id == "xyevi",
            kind: kind_label(&d.kind).to_string(),
            packages: base_len + d.packages.len(),
            id: d.id,
            name: d.name,
            summary: d.summary,
        })
        .collect();
    if !desktop_rows.iter().any(|d| d.id == "xyevi") && !desktop_rows.is_empty() {
        desktop_rows[0].selected = true;
    }

    let data = Rc::new(RefCell::new(GuiData {
        selected_disk: first_disk.clone(),
        selected_de: "xyevi".into(),
        disks,
        desktops: desktop_rows,
        extras,
    }));

    {
        let g = ui.global::<InstallerState>();
        g.set_disk(first_disk.into());
        g.set_real_mode(gui_real);
        g.set_real_allowed(gui_real);
        g.set_de("xyevi".into());
        g.set_de_name("xyevi".into());
        g.set_progress_pct("0%".into());
        g.set_status("Готово к установке".into());
    }
    push_models(&ui, &data.borrow());
    update_package_count(&ui, &data.borrow());

    // ---------- навигация ----------
    {
        let weak = ui.as_weak();
        ui.on_next_step(move || {
            if let Some(ui) = weak.upgrade() {
                let g = ui.global::<InstallerState>();
                if g.get_installing() || g.get_done() {
                    return;
                }
                let step = g.get_step();
                if step == 1 && g.get_disk().is_empty() {
                    return;
                }
                if step < 4 {
                    let next = step + 1;
                    g.set_step(next);
                    if next == 4 {
                        g.set_progress(0.0);
                        g.set_progress_pct("0%".into());
                        g.set_done(false);
                        g.set_failed(false);
                        g.set_status("Готово к установке".into());
                    }
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_prev_step(move || {
            if let Some(ui) = weak.upgrade() {
                let g = ui.global::<InstallerState>();
                if g.get_installing() {
                    return;
                }
                let step = g.get_step();
                if step > 0 && !g.get_done() {
                    g.set_step(step - 1);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_goto_step(move |i| {
            if let Some(ui) = weak.upgrade() {
                let g = ui.global::<InstallerState>();
                if !g.get_installing() && !g.get_done() && i >= 0 && i < g.get_step() {
                    g.set_step(i);
                }
            }
        });
    }

    // ---------- выбор параметров ----------
    {
        let weak = ui.as_weak();
        let data = data.clone();
        ui.on_select_disk(move |id| {
            if let Some(ui) = weak.upgrade() {
                if ui.global::<InstallerState>().get_installing() {
                    return;
                }
                let mut d = data.borrow_mut();
                d.selected_disk = id.to_string();
                let sel = d.selected_disk.clone();
                for row in &mut d.disks {
                    row.selected = row.id == sel;
                }
                push_models(&ui, &d);
                ui.global::<InstallerState>().set_disk(SharedString::from(id));
            }
        });
    }
    {
        let weak = ui.as_weak();
        let data = data.clone();
        ui.on_select_de(move |id| {
            if let Some(ui) = weak.upgrade() {
                if ui.global::<InstallerState>().get_installing() {
                    return;
                }
                let mut d = data.borrow_mut();
                d.selected_de = id.to_string();
                let sel = d.selected_de.clone();
                for row in &mut d.desktops {
                    row.selected = row.id == sel;
                }
                let name = d
                    .desktops
                    .iter()
                    .find(|r| r.id == d.selected_de)
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                push_models(&ui, &d);
                let g = ui.global::<InstallerState>();
                g.set_de(SharedString::from(id));
                g.set_de_name(SharedString::from(name));
                update_package_count(&ui, &d);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let data = data.clone();
        ui.on_toggle_extra(move |id| {
            if let Some(ui) = weak.upgrade() {
                if ui.global::<InstallerState>().get_installing() {
                    return;
                }
                let mut d = data.borrow_mut();
                for row in &mut d.extras {
                    if row.id == id.as_str() {
                        row.checked = !row.checked;
                    }
                }
                push_models(&ui, &d);
                update_package_count(&ui, &d);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_set_fs(move |fs| {
            if let Some(ui) = weak.upgrade() {
                let g = ui.global::<InstallerState>();
                if !g.get_installing() {
                    g.set_disk_fs(fs);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_toggle_real(move || {
            if !gui_real {
                return;
            }
            if let Some(ui) = weak.upgrade() {
                let g = ui.global::<InstallerState>();
                if !g.get_installing() && !g.get_done() && g.get_real_allowed() {
                    let v = g.get_real_mode();
                    g.set_real_mode(!v);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_finish(move || {
            let _ = weak.upgrade().map(|ui| {
                let _ = ui.hide();
            });
            let _ = slint::quit_event_loop();
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_reboot(move || {
            if let Some(ui) = weak.upgrade() {
                let g = ui.global::<InstallerState>();
                if g.get_real_mode() {
                    g.set_status("Перезагрузка…".into());
                    // Перезагрузка не должна зависеть от извлечения ISO: eject запускаем
                    // в фоне (может подвиснуть на занятом приводе), затем systemctl reboot,
                    // а если systemd не перезагрузил — принудительный reboot -f / sysrq.
                    std::thread::spawn(|| {
                        use std::process::Command;
                        let _ = Command::new("sh")
                            .arg("-c")
                            .arg("(for d in /dev/sr0 /dev/sr1 /dev/sr2 /dev/cdrom; do [ -e \"$d\" ] || continue; timeout 2 eject \"$d\" >/dev/null 2>&1 || true; done) >/dev/null 2>&1 &")
                            .status();
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        let ok = Command::new("systemctl")
                            .args(["reboot", "--no-block"])
                            .status()
                            .map(|s| s.success())
                            .unwrap_or(false);
                        if !ok {
                            let _ = Command::new("systemctl").arg("reboot").status();
                        }
                        std::thread::sleep(std::time::Duration::from_secs(4));
                        // Последний рубеж: если система всё ещё здесь — жёсткая перезагрузка.
                        let _ = Command::new("sh")
                            .arg("-c")
                            .arg("reboot -f 2>/dev/null || echo b > /proc/sysrq-trigger")
                            .status();
                    });
                }
            }
        });
    }

    // ---------- установка ----------
    let (tx, rx): (Sender<Ev>, Receiver<Ev>) = mpsc::channel();
    let pending: Rc<RefCell<Option<Receiver<Ev>>>> = Rc::new(RefCell::new(None));
    let log_buf: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    {
        let weak = ui.as_weak();
        let data = data.clone();
        let log_buf = log_buf.clone();
        ui.on_start_install(move || {
            let Some(ui) = weak.upgrade() else { return };
            let g = ui.global::<InstallerState>();
            if g.get_installing() || g.get_done() {
                return;
            }
            let real = gui_real && g.get_real_mode();
            let disk = g.get_disk().to_string();
            let fs = g.get_disk_fs().to_string();
            let hostname = g.get_hostname().to_string();
            let username = g.get_username().to_string();
            let password = g.get_password().to_string();
            let timezone = g.get_timezone().to_string();
            let locale = g.get_locale().to_string();
            let keymap = g.get_keymap().to_string();
            let de = data.borrow().selected_de.clone();

            if disk.trim().is_empty() || hostname.trim().is_empty() || username.trim().is_empty() {
                g.set_failed(true);
                g.set_status("Заполните диск, имя компьютера и пользователя".into());
                return;
            }
            if real && password.is_empty() {
                g.set_failed(true);
                g.set_status("Для реальной установки нужен пароль пользователя".into());
                return;
            }

            let packages = selected_packages(&data.borrow());
            let cfg = SystemConfig { hostname, timezone, locale, keymap, desktop: de.clone() };
            let tx = tx.clone();
            g.set_installing(true);
            g.set_done(false);
            g.set_failed(false);
            g.set_progress(0.0);
            g.set_progress_pct("0%".into());
            g.set_status("Подготовка…".into());
            log_buf.borrow_mut().clear();

            std::thread::spawn(move || {
                let say = |tx: &Sender<Ev>, s: String| {
                    let _ = tx.send(Ev::Log(s));
                };
                say(&tx, format!("== Установка axyevsi =="));
                say(&tx, format!("Диск: {disk} ({fs}), окружение: {de}, пакетов: {}", packages.len()));
                say(&tx, format!("Режим: {}", if real { "РЕАЛЬНАЯ УСТАНОВКА" } else { "demo (dry-run)" }));
                say(&tx, format!("Система: {}@{} · {} · {} · {}", username, cfg.hostname, cfg.timezone, cfg.locale, cfg.keymap));

                let repo = std::env::var("AXY_REPO").unwrap_or_else(|_| crate::system::default_repo());
                let mut sys: Box<dyn Installer> = if real {
                    Box::new(RealSystem::new(repo, false))
                } else {
                    Box::new(DryRun::new())
                };

                let step = |pct: f32, title: &str, tx: &Sender<Ev>, f: &mut dyn FnMut() -> anyhow::Result<()>| -> bool {
                    let _ = tx.send(Ev::Progress(pct, title.to_string(), format!("{:.0}%", pct * 100.0)));
                    let _ = tx.send(Ev::Log(format!("→ {title}")));
                    match f() {
                        Ok(()) => {
                            let _ = tx.send(Ev::Log(format!("  ✓ {title}")));
                            true
                        }
                        Err(e) => {
                            let _ = tx.send(Ev::Log(format!("  ✗ {title}: {e}")));
                            let _ = tx.send(Ev::Done(false, format!("Ошибка: {title}: {e}")));
                            false
                        }
                    }
                };

                if !step(0.04, "Разметка и форматирование диска", &tx, &mut || {
                    sys.partition_and_format(&disk, &fs)
                }) { return; }
                if !step(0.16, "Монтирование целевой системы", &tx, &mut || {
                    sys.mount_target(&disk, std::path::Path::new("/mnt/axyevsi"))
                }) { return; }
                if !step(0.70, "Установка пакетов через axy", &tx, &mut || {
                    sys.bootstrap_packages(std::path::Path::new("/mnt/axyevsi"), &packages)
                }) { return; }
                if !step(0.76, "Запись os-release", &tx, &mut || {
                    sys.write_os_release(std::path::Path::new("/mnt/axyevsi"))
                }) { return; }
                if !step(0.84, "Настройка системы (hostname, локаль, время)", &tx, &mut || {
                    sys.configure_system(std::path::Path::new("/mnt/axyevsi"), &cfg)
                }) { return; }
                if !step(0.90, "Создание пользователя", &tx, &mut || {
                    sys.create_user(std::path::Path::new("/mnt/axyevsi"), &username, &password)
                }) { return; }
                if !step(0.96, "Установка загрузчика", &tx, &mut || {
                    sys.install_bootloader(&disk, std::path::Path::new("/mnt/axyevsi"))
                }) { return; }
                if !step(1.0, "Завершение и fstab", &tx, &mut || {
                    sys.finalize(std::path::Path::new("/mnt/axyevsi"))
                }) { return; }

                let _ = tx.send(Ev::Log("== Установка завершена ==".into()));
                if real {
                    let _ = tx.send(Ev::Log("Можно перезагрузить компьютер: systemctl reboot".into()));
                } else {
                    let _ = tx.send(Ev::Log("Demo-режим: диск не изменялся.".into()));
                }
                let _ = tx.send(Ev::Done(true, "Установка завершена".into()));
            });
        });
    }
    *pending.borrow_mut() = Some(rx);

    // таймер: забирает события из канала установки и обновляет UI
    let timer = slint::Timer::default();
    {
        let weak = ui.as_weak();
        let pending = pending.clone();
        let log_buf = log_buf.clone();
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut events = Vec::new();
            if let Some(rx) = pending.borrow().as_ref() {
                while let Ok(ev) = rx.try_recv() {
                    events.push(ev);
                }
            }
            if events.is_empty() {
                return;
            }
            let g = ui.global::<InstallerState>();
            let mut log_changed = false;
            for ev in events {
                match ev {
                    Ev::Log(line) => {
                        log_buf.borrow_mut().push(line);
                        log_changed = true;
                    }
                    Ev::Progress(p, status, pct) => {
                        g.set_progress(p);
                        g.set_status(SharedString::from(status));
                        g.set_progress_pct(SharedString::from(pct));
                    }
                    Ev::Done(ok, msg) => {
                        g.set_installing(false);
                        g.set_done(ok);
                        g.set_failed(!ok);
                        g.set_status(SharedString::from(msg.clone()));
                        if ok {
                            g.set_progress(1.0);
                            g.set_progress_pct("100%".into());
                        }
                        log_buf.borrow_mut().push(msg);
                        log_changed = true;
                    }
                }
            }
            if log_changed {
                let buf = log_buf.borrow();
                let start = buf.len().saturating_sub(400);
                let text = buf[start..].join("\n");
                g.set_log(SharedString::from(text));
            }
        });
    }

    ui.run()?;
    Ok(())
}
